//! Compiles the document into OpenType fonts.
//!
//! `glyphs` collects the drawings, the other modules turn them into tables.
//! Static fonts use quadratic (`glyf`) or cubic (`CFF `) outlines; variable
//! fonts always use quadratic ones.

use std::collections::BTreeMap;

use crate::designspace::DesignSpace;
use crate::i18n::t;
use crate::model::{Font, Master};

mod automatic;
mod cff;
mod features;
mod glyphs;
mod layout;
mod quadratic;
mod tables;
mod variation;
mod write;

pub use automatic::{
    generates as generates_code, ligature_rule, EARLY_FEATURES, LIGATURE_TAGS,
    MARKER as AUTOMATIC_CODE_MARKER,
};
pub use cff::blue_values;
pub use glyphs::{is_masked, resolved_rune_paths};
pub use tables::{postscript_name, version_text, Style};

use glyphs::{GlyphSet, Outlines};
use layout::Rules;
use write::{pad, Bytes};

const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;

/// How the outlines of a static font are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    TrueType,
    Cff,
}

impl Flavour {
    pub fn extension(self) -> &'static str {
        match self {
            Flavour::TrueType => "ttf",
            Flavour::Cff => "otf",
        }
    }
}

/// Builds a static TrueType font for one master.
pub fn build_ttf(font: &Font, master: usize) -> Result<Vec<u8>, String> {
    build_static(font, master, &master_style(font, master), Flavour::TrueType)
}

/// Builds a static OpenType font with cubic outlines for one master.
pub fn build_otf(font: &Font, master: usize) -> Result<Vec<u8>, String> {
    build_static(font, master, &master_style(font, master), Flavour::Cff)
}

/// The style a master is exported as. With several masters each one needs its
/// own name; a single one uses the name from the export settings.
pub fn master_style(font: &Font, master: usize) -> Style {
    let name = if font.masters.len() > 1 {
        font.masters
            .get(master)
            .map_or("", |master| master.name.as_str())
    } else {
        font.export_settings.style()
    };
    Style::new(font.export_settings.family(font), name)
}

/// The style a named instance is exported as.
pub fn instance_style(font: &Font, instance: usize) -> Style {
    let Some(instance) = font.instances.get(instance) else {
        return master_style(font, 0);
    };
    let mut style = Style::new(font.export_settings.family(font), &instance.name);
    style.bold |= instance.is_bold;
    style.italic |= instance.is_italic;
    style.linked_to = instance.link_style.clone();
    style
}

/// Builds a static font at the position of a named instance.
pub fn build_instance(font: &Font, instance: usize, flavour: Flavour) -> Result<Vec<u8>, String> {
    if instance >= font.instances.len() {
        return Err(t("The instance no longer exists.").to_string());
    }
    let style = instance_style(font, instance);
    if font.masters.len() < 2 {
        return build_static(font, 0, &style, flavour);
    }
    let space = font.design_space()?;
    let location = font.instance_location(&space, instance);
    let drawn = font.at_location(&space, &location, None)?;
    build_static(&drawn, 0, &style, flavour)
}

fn build_static(
    font: &Font,
    master: usize,
    style: &Style,
    flavour: Flavour,
) -> Result<Vec<u8>, String> {
    check(font)?;
    let master = master.min(font.masters.len() - 1);
    let outlines = match flavour {
        Flavour::TrueType => Outlines::Quadratic,
        Flavour::Cff => Outlines::Cubic,
    };
    let set = glyphs::collect_static(font, master, outlines)?;
    build(font, font.master_at(master), style, &set, None, flavour)
}

/// Builds a variable TrueType font from all masters and their intermediate and
/// alternate layers.
pub fn build_variable_ttf(font: &Font) -> Result<Vec<u8>, String> {
    check(font)?;
    let space = font.design_space()?;
    let set = glyphs::collect_variable(font, &space)?;
    let style = master_style(font, space.default_master);
    let master = font.master_at(space.default_master);
    build(font, master, &style, &set, Some(&space), Flavour::TrueType)
}

fn check(font: &Font) -> Result<(), String> {
    if font.masters.is_empty() {
        return Err(t("The font has no master.").to_string());
    }
    if !(16.0..=16_384.0).contains(&font.units_per_em) {
        return Err(t("The units per em must be between 16 and 16,384.").to_string());
    }
    Ok(())
}

fn build(
    font: &Font,
    master: &Master,
    style: &Style,
    set: &GlyphSet,
    space: Option<&DesignSpace>,
    flavour: Flavour,
) -> Result<Vec<u8>, String> {
    let extents = tables::Extents::new(set);
    let vertical = tables::Vertical::new(font, master, extents.all)?;
    let map = set.character_map();
    let mut names = tables::names(font, style)?;
    let layout = automatic::tables(font, set, space, &mut names)?;
    let (hmtx, metrics) = tables::hmtx(set, &extents);

    let mut result: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
    let mut long_loca = false;
    match flavour {
        Flavour::TrueType => {
            let outlines = tables::truetype(set, &extents)?;
            let (gasp, prep) = tables::gasp_and_prep();
            long_loca = outlines.long_loca;
            result.insert(*b"glyf", outlines.glyf);
            result.insert(*b"loca", outlines.loca);
            result.insert(*b"maxp", outlines.maxp);
            result.insert(*b"gasp", gasp);
            result.insert(*b"prep", prep);
        }
        Flavour::Cff => {
            let name = names.get(6).unwrap_or_default();
            let zones = master.zones(font.units_per_em);
            result.insert(
                *b"CFF ",
                cff::cff(set, &extents, font.units_per_em.round(), &name, &zones)?,
            );
            result.insert(*b"maxp", tables::maxp_cff(set)?);
        }
    }
    if let Some(space) = space {
        let axis_names = space
            .axes
            .iter()
            .map(|axis| names.add(&axis.name))
            .collect::<Result<Vec<u16>, String>>()?;
        let instances = variation::named_instances(font, space)?;
        let fvar = variation::fvar(space, &axis_names, &instances, &style.family, &mut names)?;
        result.insert(*b"fvar", fvar);
        result.insert(
            *b"STAT",
            variation::stat(space, &axis_names, &instances, &mut names)?,
        );
        result.insert(*b"gvar", variation::gvar(set, space.axes.len())?);
        result.insert(*b"HVAR", variation::hvar(set, space.axes.len())?);
        if let Some(mvar) = variation::mvar(font, space)? {
            result.insert(*b"MVAR", mvar);
        }
    }
    result.insert(*b"head", tables::head(font, style, &extents, long_loca));
    result.insert(
        *b"hhea",
        tables::hhea(font, master, &vertical, &extents, metrics)?,
    );
    result.insert(*b"hmtx", hmtx);
    result.insert(*b"cmap", tables::cmap(&map)?);
    result.insert(*b"name", names.build()?);
    let os2 = tables::os2(font, master, style, &vertical, set, &map, layout.context)?;
    result.insert(*b"OS/2", os2);
    let with_names = flavour == Flavour::TrueType;
    result.insert(*b"post", tables::post(set, master, &vertical, with_names)?);
    for (tag, table) in [
        (b"GSUB", layout.gsub),
        (b"GPOS", layout.gpos),
        (b"GDEF", layout.gdef),
    ] {
        if let Some(table) = table {
            result.insert(*tag, table);
        }
    }
    if let Some((colr, cpal)) = color_tables(set)? {
        result.insert(*b"COLR", colr);
        result.insert(*b"CPAL", cpal);
    }
    Ok(assemble(flavour, &result))
}

/// Stacks of coloured glyphs. The uncoloured drawing takes the text colour.
fn color_tables(set: &GlyphSet) -> Result<Option<(Vec<u8>, Vec<u8>)>, String> {
    const TEXT_COLOR: u16 = 0xFFFF;
    let ids = set.ids();
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut stacks: BTreeMap<u16, Vec<(u16, u16)>> = BTreeMap::new();
    for (index, glyph) in set.glyphs.iter().enumerate() {
        let Some((base, rgb)) = &glyph.color else {
            continue;
        };
        let Some(base) = ids.get(base.as_str()) else {
            continue;
        };
        let color = match palette.iter().position(|known| known == rgb) {
            Some(color) => color,
            None => {
                palette.push(*rgb);
                palette.len() - 1
            }
        };
        stacks
            .entry(*base)
            .or_default()
            .push((index as u16, write::small(color)?));
    }
    if stacks.is_empty() {
        return Ok(None);
    }
    for (base, stack) in &mut stacks {
        if let Some(position) = set.glyphs[usize::from(*base)].uncolored_at {
            stack.insert(position.min(stack.len()), (*base, TEXT_COLOR));
        }
    }
    let mut colr = Vec::new();
    let mut layers = Vec::new();
    let layers_at = 14 + stacks.len() * 6;
    colr.u16(0)
        .u16(write::small(stacks.len())?)
        .u32(14)
        .u32(layers_at as u32);
    colr.u16(write::small(stacks.values().map(Vec::len).sum())?);
    for (base, stack) in &stacks {
        colr.u16(*base)
            .u16((layers.len() / 4) as u16)
            .u16(stack.len() as u16);
        for (glyph, color) in stack {
            layers.u16(*glyph).u16(*color);
        }
    }
    colr.raw(&layers);
    let count = write::small(palette.len())?;
    let mut cpal = Vec::new();
    cpal.u16(0).u16(count).u16(1).u16(count).u32(14).u16(0);
    for [r, g, b] in palette {
        cpal.raw(&[b, g, r, 255]);
    }
    Ok(Some((colr, cpal)))
}

fn assemble(flavour: Flavour, tables: &BTreeMap<[u8; 4], Vec<u8>>) -> Vec<u8> {
    let count = tables.len();
    let (range, selector, shift) = tables::search_header(count, 16);
    let mut out = Vec::new();
    match flavour {
        Flavour::TrueType => out.u32(0x0001_0000),
        Flavour::Cff => out.raw(b"OTTO"),
    };
    out.u16(count as u16).u16(range).u16(selector).u16(shift);
    let mut offset = 12 + count * 16;
    let mut head_at = None;
    for (tag, data) in tables {
        if tag == b"head" {
            head_at = Some(offset);
        }
        out.raw(tag)
            .u32(checksum(data))
            .u32(offset as u32)
            .u32(data.len() as u32);
        offset += data.len().next_multiple_of(4);
    }
    for data in tables.values() {
        out.raw(data);
        pad(&mut out, 4);
    }
    if let Some(at) = head_at {
        let adjustment = CHECKSUM_MAGIC.wrapping_sub(checksum(&out));
        out[at + 8..at + 12].copy_from_slice(&adjustment.to_be_bytes());
    }
    out
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// Result of checking the feature code of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureReport {
    pub features: usize,
    pub single_substitutions: usize,
    pub ligatures: usize,
    /// Features with code in the document.
    pub tags: Vec<String>,
    /// Features that follow from names, kerning and anchors.
    pub automatic: Vec<String>,
}

/// Checks the feature code without building a font. The Font Info dialog uses
/// this for its live status line.
pub fn feature_report(font: &Font) -> Result<FeatureReport, String> {
    let set = glyphs::collect_names(font);
    let compiled = automatic::compile(font, &set, &mut variation::Store::default())?;
    let mut report = FeatureReport {
        automatic: compiled.automatic,
        ..FeatureReport::default()
    };
    for lookup in &compiled.substitutions.lookups {
        match &lookup.rules {
            Rules::Single(map) => report.single_substitutions += map.len(),
            Rules::Ligature(map) => report.ligatures += map.len(),
            _ => {}
        }
    }
    let systems = compiled
        .substitutions
        .systems
        .values()
        .chain(compiled.positions.systems.values());
    report.tags = systems
        .flat_map(|features| features.keys())
        .map(|tag| String::from_utf8_lossy(tag).trim_end().to_string())
        .filter(|tag| !report.automatic.contains(tag))
        .collect();
    report.tags.sort();
    report.tags.dedup();
    report.features = report.tags.len();
    Ok(report)
}

/// The code Runes generates from the names of the runes, by feature.
pub fn automatic_code(font: &Font) -> Vec<(String, String)> {
    automatic::substitutions(&glyphs::collect_names(font).glyphs)
}

#[cfg(test)]
mod tests;
