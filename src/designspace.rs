//! The design space: axes, the interpolation model and fonts at any location.
//!
//! The model follows the one that OpenType variation tables imply. Every source
//! contributes a delta inside its region of influence, so corner masters,
//! intermediate masters and per-rune intermediate layers interpolate in the
//! editor exactly as they do in an exported variable font.

use std::collections::{BTreeSet, HashMap};

use crate::i18n::t;
use crate::model::{
    Anchor, Font, HintAxis, Layer, LayerKind, Master, Node, RPath, Rune, Serif, Shape, P,
};
use crate::tr;

/// One axis that really varies between the masters of a font.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub tag: [u8; 4],
    pub name: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

impl Axis {
    pub fn tag_text(&self) -> &str {
        std::str::from_utf8(&self.tag).unwrap_or("????").trim_end()
    }

    /// Maps a user coordinate to -1…0…1 with the precision fonts store.
    pub fn normalize(&self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        let normalized = if value < self.default {
            (value - self.default) / (self.default - self.min)
        } else if value > self.default {
            (value - self.default) / (self.max - self.default)
        } else {
            0.0
        };
        (normalized * 16_384.0).round() / 16_384.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DesignSpace {
    pub axes: Vec<Axis>,
    /// The master every other source is stored relative to.
    pub default_master: usize,
    /// User coordinates of all masters.
    pub masters: Vec<Vec<f64>>,
}

/// Where a coordinate of the design space comes from.
#[derive(Clone, Copy)]
enum Source {
    Weight,
    Width,
    Custom(usize),
}

impl DesignSpace {
    pub fn normalize(&self, location: &[f64]) -> Vec<f64> {
        self.axes
            .iter()
            .enumerate()
            .map(|(index, axis)| {
                axis.normalize(location.get(index).copied().unwrap_or(axis.default))
            })
            .collect()
    }

    pub fn default_location(&self) -> Vec<f64> {
        self.axes.iter().map(|axis| axis.default).collect()
    }

    /// The master that sits exactly at a location.
    pub fn master_at(&self, location: &[f64]) -> Option<usize> {
        let wanted = self.normalize(location);
        self.masters
            .iter()
            .position(|master| self.normalize(master) == wanted)
    }
}

// ---------------------------------------------------------------------------
// Variation model
// ---------------------------------------------------------------------------

/// Start, peak and end of a region on one axis. Axes with a zero peak do not
/// take part.
pub type Support = Vec<(f64, f64, f64)>;

/// Splits source values into deltas with regions of influence.
#[derive(Clone, Debug)]
pub struct VariationModel {
    /// Source index for every position in model order.
    order: Vec<usize>,
    /// Regions in model order; the first one is the default source.
    pub supports: Vec<Support>,
    weights: Vec<Vec<(usize, f64)>>,
}

impl VariationModel {
    /// `locations` are normalized and contain the origin exactly once.
    pub fn new(locations: &[Vec<f64>]) -> Result<Self, String> {
        let axis_count = locations.first().map(Vec::len).unwrap_or(0);
        for (index, location) in locations.iter().enumerate() {
            if locations[..index].contains(location) {
                return Err(t("Two sources share the same design space position.").to_string());
            }
        }
        if !locations.iter().any(|l| l.iter().all(|v| *v == 0.0)) {
            return Err(t("The design space has no default source.").to_string());
        }
        // Values that occur on an axis alone are "on-axis points". Sources that
        // combine such points come before others of the same rank.
        let mut axis_points: Vec<Vec<f64>> = vec![vec![0.0]; axis_count];
        for location in locations {
            let active: Vec<usize> = (0..axis_count).filter(|i| location[*i] != 0.0).collect();
            if let [axis] = active[..] {
                axis_points[axis].push(location[axis]);
            }
        }
        let key = |location: &Vec<f64>| {
            let active: Vec<usize> = (0..axis_count).filter(|i| location[*i] != 0.0).collect();
            let on_point = active
                .iter()
                .filter(|axis| axis_points[**axis].contains(&location[**axis]))
                .count();
            let signs: Vec<i8> = active
                .iter()
                .map(|axis| if location[*axis] < 0.0 { -1 } else { 1 })
                .collect();
            let sizes: Vec<i64> = active
                .iter()
                .map(|axis| (location[*axis].abs() * 16_384.0).round() as i64)
                .collect();
            (
                active.len(),
                std::cmp::Reverse(on_point),
                active,
                signs,
                sizes,
            )
        };
        let mut order: Vec<usize> = (0..locations.len()).collect();
        order.sort_by_cached_key(|index| key(&locations[*index]));
        let sorted: Vec<&Vec<f64>> = order.iter().map(|index| &locations[*index]).collect();

        let supports = supports(&sorted, axis_count);
        let weights = sorted
            .iter()
            .enumerate()
            .map(|(index, location)| {
                supports[..index]
                    .iter()
                    .enumerate()
                    .map(|(other, support)| (other, scalar(location, support)))
                    .filter(|(_, scalar)| *scalar != 0.0)
                    .collect()
            })
            .collect();
        Ok(Self {
            order,
            supports,
            weights,
        })
    }

    /// Deltas in model order for one value per source. The first delta is the
    /// value of the default source itself.
    pub fn deltas(&self, values: &[f64]) -> Vec<f64> {
        let mut deltas: Vec<f64> = Vec::with_capacity(values.len());
        for (position, source) in self.order.iter().enumerate() {
            let mut delta = values[*source];
            for (other, weight) in &self.weights[position] {
                delta -= deltas[*other] * weight;
            }
            deltas.push(delta);
        }
        deltas
    }

    /// How much every source contributes at a normalized location. Blending
    /// the sources with these factors equals applying the deltas.
    pub fn contributions(&self, location: &[f64]) -> Vec<f64> {
        let mut factors: Vec<f64> = self
            .supports
            .iter()
            .map(|support| scalar(location, support))
            .collect();
        for position in (0..factors.len()).rev() {
            for (other, weight) in &self.weights[position] {
                factors[*other] -= factors[position] * weight;
            }
        }
        let mut result = vec![0.0; factors.len()];
        for (position, source) in self.order.iter().enumerate() {
            result[*source] = factors[position];
        }
        result
    }
}

fn supports(locations: &[&Vec<f64>], axis_count: usize) -> Vec<Support> {
    let extent = |axis: usize| {
        locations.iter().fold((0.0f64, 0.0f64), |(low, high), l| {
            (low.min(l[axis]), high.max(l[axis]))
        })
    };
    let extents: Vec<(f64, f64)> = (0..axis_count).map(extent).collect();
    let mut result: Vec<Support> = Vec::new();
    for location in locations {
        let mut region: Support = location
            .iter()
            .enumerate()
            .map(|(axis, value)| {
                if *value > 0.0 {
                    (0.0, *value, extents[axis].1)
                } else if *value < 0.0 {
                    (extents[axis].0, *value, 0.0)
                } else {
                    (0.0, 0.0, 0.0)
                }
            })
            .collect();
        for previous in &result {
            let same_axes = (0..axis_count).all(|i| (previous[i].1 != 0.0) == (region[i].1 != 0.0));
            let relevant = same_axes
                && (0..axis_count).filter(|i| region[*i].1 != 0.0).all(|i| {
                    let (lower, peak, upper) = region[i];
                    previous[i].1 == peak || (lower < previous[i].1 && previous[i].1 < upper)
                });
            if !relevant {
                continue;
            }
            // Split where the earlier source takes the largest share.
            let mut best: Vec<(usize, (f64, f64, f64))> = Vec::new();
            let mut best_ratio = -1.0;
            for axis in (0..axis_count).filter(|i| region[*i].1 != 0.0) {
                let value = previous[axis].1;
                let (lower, peak, upper) = region[axis];
                let (split, ratio) = if value < peak {
                    ((value, peak, upper), (value - peak) / (lower - peak))
                } else if value > peak {
                    ((lower, peak, value), (value - peak) / (upper - peak))
                } else {
                    continue;
                };
                if ratio > best_ratio {
                    best.clear();
                    best_ratio = ratio;
                }
                if ratio == best_ratio {
                    best.push((axis, split));
                }
            }
            for (axis, split) in best {
                region[axis] = split;
            }
        }
        result.push(region);
    }
    result
}

/// How strongly a region applies at a location.
fn scalar(location: &[f64], support: &Support) -> f64 {
    let mut scalar = 1.0;
    for (value, (lower, peak, upper)) in location.iter().zip(support) {
        if *peak == 0.0 || value == peak {
            continue;
        }
        if value <= lower || value >= upper {
            return 0.0;
        }
        scalar *= if value < peak {
            (value - lower) / (peak - lower)
        } else {
            (value - upper) / (peak - upper)
        };
    }
    scalar
}

// ---------------------------------------------------------------------------
// Layer conditions
// ---------------------------------------------------------------------------

/// Range in which an alternate layer replaces the master layer. `None` bounds
/// are open; the lower bound is part of the range, the upper one is not.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisRange {
    pub axis: usize,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Coordinates of an intermediate layer: `{700}` or `{700, 100}`. Missing
/// values stay at the default.
pub fn parse_position(text: &str, space: &DesignSpace) -> Option<Vec<f64>> {
    let body = text.trim().trim_start_matches('{').trim_end_matches('}');
    let mut location = space.default_location();
    let parts: Vec<&str> = body.split([',', ';']).map(str::trim).collect();
    if parts.len() > location.len() || parts.iter().all(|part| part.is_empty()) {
        return None;
    }
    for (slot, part) in location.iter_mut().zip(&parts) {
        if part.is_empty() {
            continue;
        }
        let value: f64 = part.parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        *slot = value;
    }
    Some(location)
}

/// Range of an alternate layer: `[wght>=600]`, `[400<=wght<700, wdth<90]` or
/// the short form `[600]` for the first axis.
pub fn parse_range(text: &str, space: &DesignSpace) -> Option<Vec<AxisRange>> {
    let text = text.trim();
    let reversed = text.starts_with(']');
    let body = text.trim_matches(['[', ']']);
    let mut ranges: Vec<AxisRange> = Vec::new();
    for part in body
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let mut range = AxisRange {
            axis: 0,
            min: None,
            max: None,
        };
        if let Ok(value) = part.parse::<f64>() {
            if reversed {
                range.max = Some(value);
            } else {
                range.min = Some(value);
            }
            ranges.push(range);
            continue;
        }
        // Split into operands and comparison signs; `≤`, `‹` and `<=` all mean
        // the same here because the upper bound is never included.
        let plain = part
            .replace(['≤', '‹'], "<")
            .replace(['≥', '›'], ">")
            .replace('=', "");
        let signs: Vec<char> = plain.chars().filter(|ch| matches!(ch, '<' | '>')).collect();
        let operands: Vec<&str> = plain.split(['<', '>']).map(str::trim).collect();
        let axis_at = operands.iter().position(|operand| {
            space.axes.iter().any(|axis| {
                axis.tag_text().eq_ignore_ascii_case(operand)
                    || axis.name.eq_ignore_ascii_case(operand)
            })
        })?;
        range.axis = space.axes.iter().position(|axis| {
            axis.tag_text().eq_ignore_ascii_case(operands[axis_at])
                || axis.name.eq_ignore_ascii_case(operands[axis_at])
        })?;
        if signs.is_empty() || operands.len() > 3 {
            return None;
        }
        for (index, operand) in operands.iter().enumerate() {
            if index == axis_at {
                continue;
            }
            let value: f64 = operand.parse().ok()?;
            // The sign between the number and the axis name, seen from the axis.
            let sign = if index < axis_at {
                signs[index]
            } else {
                signs[index - 1]
            };
            let number_below = (index < axis_at) == (sign == '<');
            if number_below {
                range.min = Some(value);
            } else {
                range.max = Some(value);
            }
        }
        ranges.push(range);
    }
    (!ranges.is_empty()).then_some(ranges)
}

pub fn range_contains(ranges: &[AxisRange], location: &[f64]) -> bool {
    ranges.iter().all(|range| {
        let value = location.get(range.axis).copied().unwrap_or(0.0);
        range.min.is_none_or(|min| value >= min) && range.max.is_none_or(|max| value < max)
    })
}

// ---------------------------------------------------------------------------
// Blending layers
// ---------------------------------------------------------------------------

/// Blends compatible layers. The factors sum up to one.
fn blend(layers: &[(&Layer, f64)]) -> Result<Layer, &'static str> {
    let (first, _) = layers.first().ok_or("missing master layer")?;
    let mix = |value: &dyn Fn(&Layer) -> f64| -> f64 {
        layers
            .iter()
            .map(|(layer, factor)| value(layer) * factor)
            .sum()
    };
    let mut result = (*first).clone();
    result.width = mix(&|layer| layer.width).max(0.0);
    result.lsb = mix(&|layer| layer.lsb);
    for (layer, _) in layers {
        check_compatible(first, layer)?;
    }
    for (index, shape) in result.shapes.iter_mut().enumerate() {
        match shape {
            Shape::Path { path } => {
                let sources: Vec<(&RPath, f64)> = layers
                    .iter()
                    .filter_map(|(layer, factor)| match &layer.shapes[index] {
                        Shape::Path { path } => Some((path, *factor)),
                        Shape::Component { .. } => None,
                    })
                    .collect();
                blend_path(path, &sources);
            }
            Shape::Component { component } => {
                let part = |value: &dyn Fn(&crate::model::Affine) -> f64| -> f64 {
                    layers
                        .iter()
                        .filter_map(|(layer, factor)| match &layer.shapes[index] {
                            Shape::Component { component } => {
                                Some(value(&component.transform) * factor)
                            }
                            Shape::Path { .. } => None,
                        })
                        .sum()
                };
                component.transform = crate::model::Affine {
                    a: part(&|m| m.a),
                    b: part(&|m| m.b),
                    c: part(&|m| m.c),
                    d: part(&|m| m.d),
                    tx: part(&|m| m.tx),
                    ty: part(&|m| m.ty),
                };
            }
        }
    }
    result.anchors = first
        .anchors
        .iter()
        .filter_map(|anchor| {
            let mut pos = P::ZERO;
            for (layer, factor) in layers {
                let other = layer
                    .anchors
                    .iter()
                    .find(|other| other.name == anchor.name)?;
                pos = pos.add(other.pos.mul(*factor));
            }
            Some(Anchor {
                name: anchor.name.clone(),
                pos,
            })
        })
        .collect();
    let same_hints = |axes: Vec<HintAxis>| {
        layers.iter().all(|(layer, _)| {
            layer
                .hints
                .iter()
                .map(|hint| hint.axis)
                .eq(axes.iter().copied())
        })
    };
    if same_hints(first.hints.iter().map(|hint| hint.axis).collect()) {
        for (index, hint) in result.hints.iter_mut().enumerate() {
            hint.position = mix(&|layer| layer.hints[index].position);
            hint.width = mix(&|layer| layer.hints[index].width).max(0.0);
        }
    }
    result.background = None;
    Ok(result)
}

fn blend_path(target: &mut RPath, sources: &[(&RPath, f64)]) {
    for (index, node) in target.nodes.iter_mut().enumerate() {
        let sum = |value: &dyn Fn(&Node) -> P| {
            sources.iter().fold(P::ZERO, |sum, (path, factor)| {
                sum.add(value(&path.nodes[index]).mul(*factor))
            })
        };
        node.pos = sum(&|node| node.pos);
        node.hin = sum(&|node| node.hin);
        node.hout = sum(&|node| node.hout);
        if let Some(serif) = &mut node.serif {
            serif.scale = sources
                .iter()
                .filter_map(|(path, factor)| Some(path.nodes[index].serif.as_ref()?.scale * factor))
                .sum();
        }
    }
}

/// Why two layers cannot interpolate, as an i18n key.
pub fn check_compatible(a: &Layer, b: &Layer) -> Result<(), &'static str> {
    check_structure(a, b)?;
    let same = |(a, b): (&Shape, &Shape)| match (a, b) {
        (Shape::Path { path: a }, Shape::Path { path: b }) => a
            .nodes
            .iter()
            .zip(&b.nodes)
            .all(|(a, b)| Serif::same_drawing(a.serif.as_ref(), b.serif.as_ref())),
        _ => true,
    };
    if a.shapes.iter().zip(&b.shapes).all(same) {
        Ok(())
    } else {
        Err("serifs differ")
    }
}

/// Like [`check_compatible`], without looking at the serifs on the nodes.
pub fn check_structure(a: &Layer, b: &Layer) -> Result<(), &'static str> {
    if a.shapes.len() != b.shapes.len() {
        return Err("shapes are not interpolation-compatible");
    }
    for (a, b) in a.shapes.iter().zip(&b.shapes) {
        match (a, b) {
            (Shape::Path { path: a }, Shape::Path { path: b }) => {
                if a.nodes.len() != b.nodes.len() {
                    return Err("path node counts differ");
                }
                if a.closed != b.closed {
                    return Err("path open/closed state differs");
                }
            }
            (Shape::Component { component: a }, Shape::Component { component: b }) => {
                if a.base != b.base
                    || a.semantic != b.semantic
                    || a.anchor != b.anchor
                    || a.parent_anchor != b.parent_anchor
                {
                    return Err("component bases differ");
                }
            }
            _ => return Err("shapes are not interpolation-compatible"),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Fonts at a location
// ---------------------------------------------------------------------------

impl Font {
    /// The axes the masters really span. Fails when nothing varies or when the
    /// definition could not be written into a font.
    pub fn design_space(&self) -> Result<DesignSpace, String> {
        if self.masters.len() < 2 {
            return Err(t("Variable export needs at least two masters.").to_string());
        }
        let mut sources: Vec<(Source, [u8; 4], String)> = Vec::new();
        if self.axes.weight {
            sources.push((Source::Weight, *b"wght", "Weight".to_string()));
        }
        if self.axes.width {
            sources.push((Source::Width, *b"wdth", "Width".to_string()));
        }
        for (index, axis) in self.axes.custom.iter().enumerate() {
            if !axis.is_valid_tag() {
                return Err(tr!(
                    "Invalid axis tag \"{}\": use one to four ASCII letters or digits.",
                    axis.tag.trim()
                ));
            }
            let mut tag = [b' '; 4];
            for (slot, byte) in tag.iter_mut().zip(axis.tag.trim().bytes()) {
                *slot = byte;
            }
            if sources.iter().any(|(_, used, _)| *used == tag) {
                return Err(tr!("Axis tag {} is used more than once.", axis.tag.trim()));
            }
            let name = match axis.name.trim() {
                "" => axis.tag.trim().to_string(),
                name => name.to_string(),
            };
            sources.push((Source::Custom(index), tag, name));
        }
        let value = |master: &Master, source: Source| match source {
            Source::Weight => master.weight,
            Source::Width => master.width,
            Source::Custom(index) => master
                .custom_axis_values
                .get(index)
                .copied()
                .unwrap_or(self.axes.custom[index].default),
        };
        for master in &self.masters {
            if sources
                .iter()
                .any(|(source, ..)| !value(master, *source).is_finite())
            {
                return Err(tr!("Master {} has an invalid axis position.", master.name));
            }
        }
        let default_master = self.default_master();
        let mut axes = Vec::new();
        let mut kept = Vec::new();
        for (source, tag, name) in sources {
            let values = self.masters.iter().map(|master| value(master, source));
            let (min, max) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            });
            if max - min > 1e-9 {
                axes.push(Axis {
                    tag,
                    name,
                    min,
                    default: value(&self.masters[default_master], source),
                    max,
                });
                kept.push(source);
            }
        }
        if axes.is_empty() {
            return Err(
                t("All masters share the same position. Move them on at least one axis.")
                    .to_string(),
            );
        }
        let masters: Vec<Vec<f64>> = self
            .masters
            .iter()
            .map(|master| kept.iter().map(|source| value(master, *source)).collect())
            .collect();
        for (index, location) in masters.iter().enumerate() {
            if masters[..index].contains(location) {
                return Err(tr!(
                    "Master {} has the same design space position as another master.",
                    self.masters[index].name
                ));
            }
        }
        Ok(DesignSpace {
            axes,
            default_master,
            masters,
        })
    }

    /// The master other masters are stored relative to: the most regular one
    /// among those at the default of every custom axis.
    pub fn default_master(&self) -> usize {
        let distance = |master: &Master| {
            let custom: f64 = self
                .axes
                .custom
                .iter()
                .zip(&master.custom_axis_values)
                .map(|(axis, value)| (value - axis.default).abs() / (axis.max - axis.min).max(1e-9))
                .sum();
            let italic = if master.italic_angle != 0.0 { 1.0 } else { 0.0 };
            custom * 1e6
                + italic * 1e5
                + (master.weight - 400.0).abs()
                + (master.width - 100.0).abs()
        };
        (0..self.masters.len())
            .min_by(|a, b| distance(&self.masters[*a]).total_cmp(&distance(&self.masters[*b])))
            .unwrap_or(0)
    }

    /// User coordinates of a named instance on the axes of `space`.
    pub fn instance_location(&self, space: &DesignSpace, instance: usize) -> Vec<f64> {
        let Some(instance) = self.instances.get(instance) else {
            return space.default_location();
        };
        space
            .axes
            .iter()
            .map(|axis| match &axis.tag {
                b"wght" if self.axes.weight => instance.weight,
                b"wdth" if self.axes.width => instance.width,
                _ => self
                    .axes
                    .custom
                    .iter()
                    .position(|custom| custom.tag.trim() == axis.tag_text())
                    .and_then(|index| instance.axes.get(index).copied())
                    .unwrap_or(axis.default),
            })
            .collect()
    }

    /// Sources of one rune: all master layers and its intermediate layers, with
    /// user coordinates.
    pub fn rune_sources<'a>(
        &self,
        space: &DesignSpace,
        rune: &'a Rune,
    ) -> Result<Vec<(Vec<f64>, &'a Layer)>, String> {
        let mut sources = Vec::new();
        for (index, location) in space.masters.iter().enumerate() {
            let layer = rune
                .master_layer(index)
                .ok_or_else(|| format!("{}: {}", rune.name, t("missing master layer")))?;
            sources.push((location.clone(), layer));
        }
        for layer in &rune.layers {
            if layer.kind != LayerKind::Intermediate {
                continue;
            }
            let location = parse_position(&layer.condition, space).ok_or_else(|| {
                tr!(
                    "{}: the position {} is not valid",
                    rune.name,
                    layer.condition
                )
            })?;
            let normalized = space.normalize(&location);
            // An intermediate layer exactly on a master has nothing to add.
            if sources
                .iter()
                .all(|(other, _)| space.normalize(other) != normalized)
            {
                sources.push((location, layer));
            }
        }
        Ok(sources)
    }

    /// The drawing of one rune at any location, including alternate layers.
    pub fn layer_at(
        &self,
        space: &DesignSpace,
        rune: &Rune,
        location: &[f64],
    ) -> Result<Layer, String> {
        let incompatible = |reason: &'static str| format!("{}: {}", rune.name, t(reason));
        let wanted = space.normalize(location);
        let alternate = rune
            .layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Alternate)
            .find(|layer| {
                parse_range(&layer.condition, space)
                    .is_some_and(|ranges| range_contains(&ranges, location))
            });
        let sources: Vec<(Vec<f64>, &Layer)> = match alternate {
            Some(alternate) => space
                .masters
                .iter()
                .enumerate()
                .filter_map(|(index, location)| {
                    let layer = alternate_layer(rune, &alternate.condition, index)
                        .or_else(|| rune.master_layer(index))?;
                    Some((location.clone(), layer))
                })
                .collect(),
            None => self.rune_sources(space, rune)?,
        };
        if let Some((_, layer)) = sources
            .iter()
            .find(|(location, _)| space.normalize(location) == wanted)
        {
            return Ok((*layer).clone());
        }
        let locations: Vec<Vec<f64>> = sources
            .iter()
            .map(|(location, _)| space.normalize(location))
            .collect();
        let model = VariationModel::new(&locations)?;
        let weighted: Vec<(&Layer, f64)> = sources
            .iter()
            .map(|(_, layer)| *layer)
            .zip(model.contributions(&wanted))
            .collect();
        blend(&weighted).map_err(incompatible)
    }

    /// A static font at a location. `only` limits the result to some runes and
    /// everything they use as components. Colour and mask layers come from the
    /// nearest master, because they carry no interpolation rules of their own.
    pub fn at_location(
        &self,
        space: &DesignSpace,
        location: &[f64],
        only: Option<&[&str]>,
    ) -> Result<Font, String> {
        let wanted = space.normalize(location);
        let locations: Vec<Vec<f64>> = space.masters.iter().map(|l| space.normalize(l)).collect();
        let contributions = VariationModel::new(&locations)?.contributions(&wanted);
        let nearest = (0..self.masters.len())
            .min_by(|a, b| {
                let distance = |index: usize| -> f64 {
                    locations[index]
                        .iter()
                        .zip(&wanted)
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum()
                };
                distance(*a).total_cmp(&distance(*b))
            })
            .unwrap_or(0);
        let needed = only.map(|names| self.with_components(names));

        let mut result = self.clone();
        let mut master = self.masters[nearest].clone();
        let mix = |value: &dyn Fn(&Master) -> f64| -> f64 {
            self.masters
                .iter()
                .zip(&contributions)
                .map(|(master, factor)| value(master) * factor)
                .sum()
        };
        master.ascender = mix(&|m| m.ascender);
        master.cap_height = mix(&|m| m.cap_height);
        master.x_height = mix(&|m| m.x_height);
        master.descender = mix(&|m| m.descender);
        master.italic_angle = mix(&|m| m.italic_angle);
        master.weight = mix(&|m| m.weight);
        master.width = mix(&|m| m.width);
        for (index, value) in master.custom_axis_values.iter_mut().enumerate() {
            *value = mix(&|m| m.custom_axis_values.get(index).copied().unwrap_or(0.0));
        }
        result.master_order = vec![master.id];
        result.masters = vec![master];
        result.instances.clear();
        result.runes = self
            .runes
            .iter()
            .filter(|rune| {
                needed
                    .as_ref()
                    .is_none_or(|names| names.contains(rune.name.as_str()))
            })
            .map(|rune| {
                let mut layer = self.layer_at(space, rune, location)?;
                layer.master = 0;
                layer.kind = LayerKind::Master;
                layer.visible = rune.master_layer(nearest).is_none_or(|layer| layer.visible);
                let mut copy = rune.clone();
                copy.layers = std::iter::once(layer)
                    .chain(
                        rune.layers
                            .iter()
                            .filter(|layer| {
                                layer.master == nearest
                                    && (layer.kind == LayerKind::Color || layer.mask)
                                    && layer.kind != LayerKind::Master
                            })
                            .cloned()
                            .map(|mut layer| {
                                layer.master = 0;
                                layer
                            }),
                    )
                    .collect();
                Ok(copy)
            })
            .collect::<Result<_, String>>()?;
        Ok(result)
    }

    /// The given names and every rune they reference as a component.
    pub fn with_components<'a>(&'a self, names: &[&str]) -> BTreeSet<&'a str> {
        let by_name: HashMap<&str, &Rune> = self
            .runes
            .iter()
            .map(|rune| (rune.name.as_str(), rune))
            .collect();
        let mut result = BTreeSet::new();
        let mut open: Vec<&Rune> = names
            .iter()
            .filter_map(|n| by_name.get(n).copied())
            .collect();
        while let Some(rune) = open.pop() {
            if !result.insert(rune.name.as_str()) {
                continue;
            }
            for shape in rune.layers.iter().flat_map(|layer| &layer.shapes) {
                match shape {
                    Shape::Component { component } => {
                        open.extend(by_name.get(component.base.as_str()).copied());
                    }
                    Shape::Path { path } => {
                        let bases = path.serifs().map(|(_, serif)| serif.base.as_str());
                        open.extend(bases.filter_map(|base| by_name.get(base).copied()));
                    }
                }
            }
        }
        result
    }

    /// Runes whose sources do not fit together, with a translated reason.
    pub fn compatibility_issues(&self) -> Vec<(u64, String)> {
        let mut issues = Vec::new();
        for rune in self.runes.iter().filter(|rune| rune.export) {
            let Some(first) = rune.master_layer(0) else {
                issues.push((rune.id, t("missing master layer").to_string()));
                continue;
            };
            let problem = rune
                .layers
                .iter()
                .filter(|layer| matches!(layer.kind, LayerKind::Master | LayerKind::Intermediate))
                .find_map(|layer| {
                    let reason = check_compatible(first, layer).err()?;
                    Some(format!("{}: {}", layer.name, t(reason)))
                });
            if let Some(problem) = problem {
                issues.push((rune.id, problem));
            }
        }
        issues
    }
}

/// The alternate layer of a master that shares a condition.
pub fn alternate_layer<'a>(rune: &'a Rune, condition: &str, master: usize) -> Option<&'a Layer> {
    rune.layers.iter().find(|layer| {
        layer.kind == LayerKind::Alternate
            && layer.master == master
            && layer.condition.trim() == condition.trim()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CustomAxis;

    fn two_axis_font(corner: bool) -> Font {
        let mut font = Font::new("Space");
        let id = font.take_id();
        font.add_rune(Rune::new(id, "I", Some(0x49)));
        font.runes[0].layers[0].shapes.push(Shape::Path {
            path: RPath::rectangle(50.0, 0.0, 100.0, 700.0),
        });
        font.masters[0].weight = 400.0;
        font.masters[0].width = 100.0;
        for (weight, width, advance) in [(700.0, 100.0, 600.0), (400.0, 75.0, 400.0)] {
            let index = font.duplicate_master(0).unwrap();
            font.masters[index].weight = weight;
            font.masters[index].width = width;
            font.runes[0].master_layer_mut(index).unwrap().width = advance;
        }
        if corner {
            let index = font.duplicate_master(0).unwrap();
            font.masters[index].weight = 700.0;
            font.masters[index].width = 75.0;
            font.runes[0].master_layer_mut(index).unwrap().width = 450.0;
        }
        font
    }

    fn advance(font: &Font, location: &[f64]) -> f64 {
        let space = font.design_space().unwrap();
        font.layer_at(&space, &font.runes[0], location)
            .unwrap()
            .width
    }

    #[test]
    fn three_masters_add_up_at_the_missing_corner() {
        let font = two_axis_font(false);
        assert_eq!(advance(&font, &[400.0, 100.0]), 500.0);
        assert_eq!(advance(&font, &[700.0, 100.0]), 600.0);
        assert!((advance(&font, &[550.0, 100.0]) - 550.0).abs() < 1e-6);
        assert!((advance(&font, &[700.0, 75.0]) - 500.0).abs() < 1e-6);
    }

    #[test]
    fn a_corner_master_is_reached_exactly() {
        let font = two_axis_font(true);
        assert!((advance(&font, &[700.0, 75.0]) - 450.0).abs() < 1e-6);
        assert!((advance(&font, &[550.0, 87.5]) - 487.5).abs() < 0.1);
    }

    #[test]
    fn deltas_and_contributions_describe_the_same_surface() {
        let locations = [
            vec![0.0, 0.0],
            vec![1.0, 0.0],
            vec![0.5, 0.0],
            vec![0.0, 1.0],
            vec![1.0, 1.0],
            vec![-1.0, 0.0],
        ];
        let values = [10.0, 40.0, 12.0, 70.0, 5.0, -3.0];
        let model = VariationModel::new(&locations).unwrap();
        let deltas = model.deltas(&values);
        for (location, value) in locations.iter().zip(values) {
            let sum: f64 = model
                .supports
                .iter()
                .zip(&deltas)
                .map(|(support, delta)| scalar(location, support) * delta)
                .sum();
            assert!((sum - value).abs() < 1e-9, "{location:?}");
        }
        for point in [[0.25, 0.5], [0.75, 0.1], [-0.4, 0.9]] {
            let by_delta: f64 = model
                .supports
                .iter()
                .zip(&deltas)
                .map(|(support, delta)| scalar(&point, support) * delta)
                .sum();
            let by_source: f64 = model
                .contributions(&point)
                .iter()
                .zip(values)
                .map(|(factor, value)| factor * value)
                .sum();
            assert!((by_delta - by_source).abs() < 1e-9, "{point:?}");
        }
    }

    #[test]
    fn intermediate_layers_bend_the_interpolation_of_one_rune() {
        let mut font = two_axis_font(false);
        let mut brace = font.runes[0].layers[0].clone();
        brace.id = font.take_id();
        brace.kind = LayerKind::Intermediate;
        brace.condition = "{550}".to_string();
        brace.width = 520.0;
        font.runes[0].layers.push(brace);
        assert!((advance(&font, &[550.0, 100.0]) - 520.0).abs() < 1e-6);
        assert!((advance(&font, &[625.0, 100.0]) - 560.0).abs() < 0.1);
    }

    #[test]
    fn alternate_layers_replace_the_drawing_in_their_range() {
        let mut font = two_axis_font(false);
        for master in 0..3 {
            let mut alternate = font.runes[0].master_layer(master).unwrap().clone();
            alternate.id = font.take_id();
            alternate.kind = LayerKind::Alternate;
            alternate.condition = "[wght>=600]".to_string();
            alternate.width = 1000.0;
            font.runes[0].layers.push(alternate);
        }
        assert!((advance(&font, &[599.0, 100.0]) - 566.3).abs() < 0.2);
        assert!((advance(&font, &[600.0, 100.0]) - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn conditions_accept_the_common_notations() {
        let space = two_axis_font(false).design_space().unwrap();
        let range = |axis, min, max| AxisRange { axis, min, max };
        assert_eq!(
            parse_range("[600]", &space),
            Some(vec![range(0, Some(600.0), None)])
        );
        assert_eq!(
            parse_range("]600]", &space),
            Some(vec![range(0, None, Some(600.0))])
        );
        assert_eq!(
            parse_range("[400<=wght<700, wdth<90]", &space),
            Some(vec![
                range(0, Some(400.0), Some(700.0)),
                range(1, None, Some(90.0))
            ])
        );
        assert_eq!(
            parse_range("[wdth≥80]", &space),
            Some(vec![range(1, Some(80.0), None)])
        );
        assert_eq!(
            parse_range("[700>wght]", &space),
            Some(vec![range(0, None, Some(700.0))])
        );
        assert_eq!(parse_range("[opsz>12]", &space), None);
        assert_eq!(parse_position("{550, 90}", &space), Some(vec![550.0, 90.0]));
        assert_eq!(parse_position("{, 90}", &space), Some(vec![400.0, 90.0]));
        assert_eq!(parse_position("{1,2,3}", &space), None);
    }

    #[test]
    fn the_space_covers_only_what_the_masters_span() {
        let mut font = two_axis_font(false);
        font.axes.custom.push(CustomAxis {
            tag: "opsz".into(),
            name: "Optical size".into(),
            min: 6.0,
            default: 12.0,
            max: 72.0,
        });
        for master in &mut font.masters {
            master.custom_axis_values = vec![12.0];
        }
        let space = font.design_space().unwrap();
        assert_eq!(space.axes.len(), 2, "an axis without extent is left out");
        assert_eq!((space.axes[1].min, space.axes[1].default), (75.0, 100.0));
        assert_eq!(space.default_master, 0);
        font.masters[1].weight = 400.0;
        assert!(font.design_space().is_err(), "two masters at one position");
    }

    #[test]
    fn a_font_at_a_location_is_static_and_keeps_components_connected() {
        let mut font = two_axis_font(false);
        let id = font.take_id();
        font.add_rune(Rune::new(id, "II", None));
        for layer in &mut font.runes[1].layers {
            for x in [0.0, 200.0] {
                layer.shapes.push(Shape::Component {
                    component: crate::model::Component {
                        base: "I".into(),
                        transform: crate::model::Affine::translate(x, 0.0),
                        ..Default::default()
                    },
                });
            }
        }
        let space = font.design_space().unwrap();
        let at = font
            .at_location(&space, &[550.0, 100.0], Some(&["II"]))
            .unwrap();
        assert_eq!(at.masters.len(), 1);
        assert_eq!(at.masters[0].weight, 550.0);
        assert_eq!(at.runes.len(), 2);
        let double = at.rune_by_name("II").unwrap();
        assert_eq!(at.placed_paths(&double.layers[0], 0).len(), 2);
    }
}
