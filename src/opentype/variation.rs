//! Tables that make a font variable: `fvar`, `gvar`, `HVAR`, `MVAR` and `STAT`.

use std::collections::HashMap;

use crate::designspace::{DesignSpace, Support, VariationModel};
use crate::i18n::t;
use crate::model::Font;
use crate::tr;

use super::glyphs::{Glyph, GlyphSet};
use super::tables::Names;
use super::write::{pad, small, Bytes};

/// Deltas of one value, reduced to the regions where something changes.
pub type Deltas = Vec<(Support, i32)>;

/// Deltas of several values that share their sources. The first entry of every
/// list in `values` belongs to the default source.
pub fn deltas(locations: &[Vec<f64>], values: &[Vec<f64>]) -> Result<Vec<Deltas>, String> {
    let model = VariationModel::new(locations)?;
    Ok(values
        .iter()
        .map(|values| {
            let rounded: Vec<f64> = values.iter().map(|value| value.round()).collect();
            model
                .supports
                .iter()
                .cloned()
                .zip(model.deltas(&rounded))
                .skip(1)
                .map(|(support, delta)| (support, delta.round() as i32))
                .filter(|(_, delta)| *delta != 0)
                .collect()
        })
        .collect())
}

/// An item variation store. Values with the same regions share a block.
#[derive(Default)]
pub struct Store {
    axis_count: usize,
    regions: Vec<Support>,
    /// Region indices and one row of deltas per item.
    blocks: Vec<(Vec<u16>, Vec<Vec<i32>>)>,
    known: HashMap<(usize, Vec<i32>), u16>,
}

impl Store {
    pub fn new(axis_count: usize) -> Self {
        Self {
            axis_count,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Stores the deltas and returns their outer and inner index.
    pub fn add(&mut self, deltas: &Deltas) -> Result<(u16, u16), String> {
        let mut regions = Vec::with_capacity(deltas.len());
        for (support, _) in deltas {
            let index = match self.regions.iter().position(|region| region == support) {
                Some(index) => index,
                None => {
                    self.regions.push(support.clone());
                    self.regions.len() - 1
                }
            };
            regions.push(small(index)?);
        }
        let row: Vec<i32> = deltas.iter().map(|(_, delta)| *delta).collect();
        // A block holds at most 65,535 rows; equal regions may need another one.
        let block = match self
            .blocks
            .iter()
            .position(|(known, rows)| *known == regions && rows.len() < 0xFFFF)
        {
            Some(index) => index,
            None => {
                self.blocks.push((regions, Vec::new()));
                self.blocks.len() - 1
            }
        };
        if let Some(inner) = self.known.get(&(block, row.clone())) {
            return Ok((small(block)?, *inner));
        }
        let rows = &mut self.blocks[block].1;
        let inner = small(rows.len())?;
        rows.push(row.clone());
        self.known.insert((block, row), inner);
        Ok((small(block)?, inner))
    }

    pub fn build(&self) -> Result<Vec<u8>, String> {
        let mut region_list = Vec::new();
        region_list
            .u16(small(self.axis_count)?)
            .u16(small(self.regions.len())?);
        for region in &self.regions {
            for (start, peak, end) in region {
                region_list.f2dot14(*start).f2dot14(*peak).f2dot14(*end);
            }
        }
        let mut blocks = Vec::new();
        for (regions, rows) in &self.blocks {
            let mut block = Vec::new();
            let wide = rows
                .iter()
                .flatten()
                .any(|delta| i8::try_from(*delta).is_err());
            block
                .u16(small(rows.len())?)
                .u16(if wide { small(regions.len())? } else { 0 })
                .u16(small(regions.len())?);
            for region in regions {
                block.u16(*region);
            }
            for delta in rows.iter().flatten() {
                if wide {
                    block.i16(i16::try_from(*delta).map_err(|_| too_far())?);
                } else {
                    block.u8(*delta as i8 as u8);
                }
            }
            blocks.push(block);
        }
        let header = 8 + blocks.len() * 4;
        let mut out = Vec::new();
        out.u16(1).u32(header as u32).u16(small(blocks.len())?);
        let mut offset = header + region_list.len();
        for block in &blocks {
            out.u32(offset as u32);
            offset += block.len();
        }
        out.raw(&region_list);
        for block in blocks {
            out.raw(&block);
        }
        Ok(out)
    }
}

fn too_far() -> String {
    t("Two masters are too far apart to be stored in a variable font.").to_string()
}

/// A named position of the design space.
pub struct NamedInstance {
    pub name: String,
    pub location: Vec<f64>,
}

/// Active instances of the document, or the masters when there are none.
pub fn named_instances(font: &Font, space: &DesignSpace) -> Result<Vec<NamedInstance>, String> {
    let mut result = Vec::new();
    for (index, instance) in font.instances.iter().enumerate() {
        if !instance.active {
            continue;
        }
        let location = font.instance_location(space, index);
        for (axis, value) in space.axes.iter().zip(&location) {
            if !(axis.min - 1e-6..=axis.max + 1e-6).contains(value) {
                return Err(tr!(
                    "Instance {} lies outside the {} axis ({} to {}).",
                    instance.name,
                    axis.name,
                    axis.min,
                    axis.max
                ));
            }
        }
        let name = match instance.name.trim() {
            "" => format!("Instance {}", index + 1),
            name => name.to_string(),
        };
        result.push(NamedInstance { name, location });
    }
    if result.is_empty() {
        result = font
            .masters
            .iter()
            .zip(&space.masters)
            .map(|(master, location)| NamedInstance {
                name: master.name.clone(),
                location: location.clone(),
            })
            .collect();
    }
    Ok(result)
}

pub fn fvar(
    space: &DesignSpace,
    axis_names: &[u16],
    instances: &[NamedInstance],
    family: &str,
    names: &mut Names,
) -> Result<Vec<u8>, String> {
    let axis_count = small(space.axes.len())?;
    let mut out = Vec::new();
    out.u16(1).u16(0).u16(16).u16(2).u16(axis_count).u16(20);
    out.u16(small(instances.len())?).u16(axis_count * 4 + 6);
    for (axis, name) in space.axes.iter().zip(axis_names) {
        out.raw(&axis.tag);
        out.fixed(axis.min).fixed(axis.default).fixed(axis.max);
        out.u16(0).u16(*name);
    }
    for instance in instances {
        out.u16(names.add(&instance.name)?).u16(0);
        for value in &instance.location {
            out.fixed(*value);
        }
        out.u16(names.add(&super::tables::postscript_name(family, &instance.name))?);
    }
    Ok(out)
}

/// Outline deltas. Every glyph carries its own regions, so runes with
/// intermediate layers do not burden the others.
pub fn gvar(set: &GlyphSet, axis_count: usize) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let mut offsets = vec![0usize];
    for glyph in &set.glyphs {
        data.extend(glyph_variations(glyph)?);
        pad(&mut data, 2);
        offsets.push(data.len());
    }
    let long = data.len() > 2 * 0xFFFF;
    let header = 20 + offsets.len() * if long { 4 } else { 2 };
    let mut out = Vec::new();
    out.u16(1).u16(0).u16(small(axis_count)?).u16(0);
    out.u32(header as u32);
    out.u16(small(set.glyphs.len())?).u16(u16::from(long));
    out.u32(header as u32);
    for offset in offsets {
        if long {
            out.u32(offset as u32);
        } else {
            out.u16((offset / 2) as u16);
        }
    }
    out.raw(&data);
    Ok(out)
}

fn glyph_variations(glyph: &Glyph) -> Result<Vec<u8>, String> {
    if glyph.sources.len() < 2 {
        return Ok(Vec::new());
    }
    let locations: Vec<Vec<f64>> = glyph.sources.iter().map(|s| s.location.clone()).collect();
    let model = VariationModel::new(&locations)?;
    // All outline points, then the four phantom points. Only the second one
    // moves: it is the right edge of the advance.
    let count: usize = glyph.quadratics[0].iter().map(Vec::len).sum();
    let coordinate = |source: usize, index: usize| -> (f64, f64) {
        match glyph.quadratics[source].iter().flatten().nth(index) {
            Some(point) => (f64::from(point.x), f64::from(point.y)),
            None if index == count + 1 => (glyph.sources[source].advance, 0.0),
            None => (0.0, 0.0),
        }
    };
    let sources: Vec<Vec<(f64, f64)>> = (0..glyph.sources.len())
        .map(|source| {
            let mut points: Vec<(f64, f64)> = glyph.quadratics[source]
                .iter()
                .flatten()
                .map(|point| (f64::from(point.x), f64::from(point.y)))
                .collect();
            points.extend((count..count + 4).map(|index| coordinate(source, index)));
            points
        })
        .collect();
    let mut columns: Vec<(Vec<i32>, Vec<i32>)> =
        vec![(Vec::new(), Vec::new()); model.supports.len()];
    for index in 0..count + 4 {
        let xs: Vec<f64> = sources.iter().map(|source| source[index].0).collect();
        let ys: Vec<f64> = sources.iter().map(|source| source[index].1).collect();
        for ((x, y), column) in model
            .deltas(&xs)
            .into_iter()
            .zip(model.deltas(&ys))
            .zip(&mut columns)
        {
            column.0.push(x.round() as i32);
            column.1.push(y.round() as i32);
        }
    }
    let mut headers = Vec::new();
    let mut bodies = Vec::new();
    let mut tuples = 0usize;
    for (support, (xs, ys)) in model.supports.iter().zip(&columns).skip(1) {
        if xs.iter().chain(ys).all(|delta| *delta == 0) {
            continue;
        }
        tuples += 1;
        // Point number count zero means that every point has a delta.
        let mut body = vec![0u8];
        pack_deltas(xs, &mut body)?;
        pack_deltas(ys, &mut body)?;
        let implied = support
            .iter()
            .all(|(start, peak, end)| *start == peak.min(0.0) && *end == peak.max(0.0));
        headers.u16(small(body.len())?);
        headers.u16(0x8000 | 0x2000 | if implied { 0 } else { 0x4000 });
        for (_, peak, _) in support {
            headers.f2dot14(*peak);
        }
        if !implied {
            for (start, _, _) in support {
                headers.f2dot14(*start);
            }
            for (_, _, end) in support {
                headers.f2dot14(*end);
            }
        }
        bodies.extend(body);
    }
    if tuples == 0 {
        return Ok(Vec::new());
    }
    if tuples > 0x0FFF {
        return Err(tr!("{}: too many intermediate layers", glyph.name));
    }
    let mut out = Vec::new();
    out.u16(tuples as u16).u16(small(4 + headers.len())?);
    out.raw(&headers).raw(&bodies);
    Ok(out)
}

/// Run-length encoding of deltas: zeros, bytes and words.
pub fn pack_deltas(values: &[i32], out: &mut Vec<u8>) -> Result<(), String> {
    let class = |value: i32| {
        if value == 0 {
            0
        } else if i8::try_from(value).is_ok() {
            1
        } else {
            2
        }
    };
    let mut index = 0;
    while index < values.len() {
        let kind = class(values[index]);
        let run = values[index..]
            .iter()
            .take(64)
            .take_while(|value| class(**value) == kind)
            .count();
        let control = (run - 1) as u8;
        match kind {
            0 => {
                out.push(0x80 | control);
            }
            1 => {
                out.push(control);
                out.extend(
                    values[index..index + run]
                        .iter()
                        .map(|value| *value as i8 as u8),
                );
            }
            _ => {
                out.push(0x40 | control);
                for value in &values[index..index + run] {
                    out.i16(i16::try_from(*value).map_err(|_| too_far())?);
                }
            }
        }
        index += run;
    }
    Ok(())
}

pub fn hvar(set: &GlyphSet, axis_count: usize) -> Result<Vec<u8>, String> {
    let mut store = Store::new(axis_count);
    // Row zero stands for "does not change" and keeps every index valid.
    store.add(&Vec::new())?;
    let mut map = Vec::new();
    for glyph in &set.glyphs {
        let locations: Vec<Vec<f64>> = glyph.sources.iter().map(|s| s.location.clone()).collect();
        let advances: Vec<f64> = glyph.sources.iter().map(|source| source.advance).collect();
        let deltas = deltas(&locations, &[advances])?.remove(0);
        map.push(store.add(&deltas)?);
    }
    let store = store.build()?;
    let mut out = Vec::new();
    out.u16(1)
        .u16(0)
        .u32(20)
        .u32(20 + store.len() as u32)
        .u32(0)
        .u32(0);
    out.raw(&store);
    out.u8(0).u8(0x3F).u16(small(map.len())?);
    for (outer, inner) in map {
        out.u16(outer).u16(inner);
    }
    Ok(out)
}

/// Font-wide metrics that differ between the masters.
pub fn mvar(font: &Font, space: &DesignSpace) -> Result<Option<Vec<u8>>, String> {
    let default = space.default_master;
    let order: Vec<usize> = std::iter::once(default)
        .chain((0..space.masters.len()).filter(|index| *index != default))
        .collect();
    let locations: Vec<Vec<f64>> = order
        .iter()
        .map(|index| space.normalize(&space.masters[*index]))
        .collect();
    let metrics: [(&[u8; 4], fn(&crate::model::Master) -> f64); 4] = [
        (b"cpht", |master| master.cap_height),
        (b"hasc", |master| master.ascender),
        (b"hdsc", |master| master.descender),
        (b"xhgt", |master| master.x_height),
    ];
    let mut store = Store::new(space.axes.len());
    let mut records = Vec::new();
    for (tag, value) in metrics {
        let values: Vec<f64> = order
            .iter()
            .map(|index| value(&font.masters[*index]))
            .collect();
        let deltas = deltas(&locations, &[values])?.remove(0);
        if !deltas.is_empty() {
            let (outer, inner) = store.add(&deltas)?;
            records.raw(tag).u16(outer).u16(inner);
        }
    }
    if records.is_empty() {
        return Ok(None);
    }
    let mut out = Vec::new();
    out.u16(1).u16(0).u16(0).u16(8);
    out.u16(small(records.len() / 8)?)
        .u16(small(12 + records.len())?);
    out.raw(&records).raw(&store.build()?);
    Ok(Some(out))
}

/// Names for the positions on each axis, so menus can build style names.
pub fn stat(
    space: &DesignSpace,
    axis_names: &[u16],
    instances: &[NamedInstance],
    names: &mut Names,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut values: Vec<Vec<u8>> = Vec::new();
    for (index, axis) in space.axes.iter().enumerate() {
        let mut positions: Vec<f64> = instances
            .iter()
            .filter_map(|instance| instance.location.get(index).copied())
            .chain([axis.default])
            .collect();
        positions.sort_by(f64::total_cmp);
        positions.dedup();
        for position in positions {
            let regular = match &axis.tag {
                b"wght" => position == 400.0,
                b"wdth" => position == 100.0,
                _ => position == axis.default,
            };
            let name = match &axis.tag {
                b"wght" => weight_name(position),
                b"wdth" => width_name(position),
                _ if regular => "Regular".to_string(),
                _ => format!(
                    "{} {}",
                    axis.name,
                    crate::ui::widgets::format_number(position)
                ),
            };
            let mut value = Vec::new();
            // Regular and Bold are linked, so the bold button works.
            let bold = axis.tag == *b"wght" && position == 400.0 && axis.max >= 700.0;
            value.u16(if bold { 3 } else { 1 }).u16(index as u16);
            value
                .u16(if regular { 2 } else { 0 })
                .u16(names.add(&name)?);
            value.fixed(position);
            if bold {
                value.fixed(700.0);
            }
            values.push(value);
        }
    }
    let axes_size = space.axes.len() * 8;
    let offsets_size = values.len() * 2;
    out.u16(1)
        .u16(2)
        .u16(8)
        .u16(small(space.axes.len())?)
        .u32(20);
    out.u16(small(values.len())?)
        .u32((20 + axes_size) as u32)
        .u16(2);
    for (index, (axis, name)) in space.axes.iter().zip(axis_names).enumerate() {
        out.raw(&axis.tag).u16(*name).u16(index as u16);
    }
    let mut offset = offsets_size;
    for value in &values {
        out.u16(small(offset)?);
        offset += value.len();
    }
    for value in values {
        out.raw(&value);
    }
    Ok(out)
}

fn weight_name(weight: f64) -> String {
    const NAMES: [(f64, &str); 10] = [
        (100.0, "Thin"),
        (200.0, "ExtraLight"),
        (300.0, "Light"),
        (400.0, "Regular"),
        (500.0, "Medium"),
        (600.0, "SemiBold"),
        (700.0, "Bold"),
        (800.0, "ExtraBold"),
        (900.0, "Black"),
        (950.0, "ExtraBlack"),
    ];
    named_position(weight, &NAMES, "Weight")
}

fn width_name(width: f64) -> String {
    const NAMES: [(f64, &str); 9] = [
        (50.0, "UltraCondensed"),
        (62.5, "ExtraCondensed"),
        (75.0, "Condensed"),
        (87.5, "SemiCondensed"),
        (100.0, "Normal"),
        (112.5, "SemiExpanded"),
        (125.0, "Expanded"),
        (150.0, "ExtraExpanded"),
        (200.0, "UltraExpanded"),
    ];
    named_position(width, &NAMES, "Width")
}

fn named_position(value: f64, names: &[(f64, &str)], axis: &str) -> String {
    names
        .iter()
        .find(|(position, _)| (position - value).abs() < 0.5)
        .map(|(_, name)| name.to_string())
        .unwrap_or_else(|| format!("{axis} {}", crate::ui::widgets::format_number(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_are_packed_in_runs() {
        let mut out = Vec::new();
        pack_deltas(&[0, 0, 0, 5, -6, 300, 0], &mut out).unwrap();
        assert_eq!(out, [0x82, 0x01, 5, 0xFA, 0x40, 0x01, 0x2C, 0x80]);
        let mut out = Vec::new();
        pack_deltas(&vec![0; 130], &mut out).unwrap();
        assert_eq!(out, [0xBF, 0xBF, 0x81]);
        assert!(pack_deltas(&[40_000], &mut Vec::new()).is_err());
    }

    #[test]
    fn equal_rows_share_one_entry_in_the_store() {
        let region: Support = vec![(0.0, 1.0, 1.0)];
        let mut store = Store::new(1);
        let a = store.add(&vec![(region.clone(), 10)]).unwrap();
        let b = store.add(&vec![(region.clone(), 20)]).unwrap();
        assert_eq!(a, store.add(&vec![(region, 10)]).unwrap());
        assert_eq!((a, b), ((0, 0), (0, 1)));
    }
}
