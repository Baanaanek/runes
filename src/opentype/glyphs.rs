//! Collects what the font tables need to know about every exported rune.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::designspace::{alternate_layer, parse_position, parse_range, AxisRange, DesignSpace};
use crate::i18n::t;
use crate::model::{Anchor, Category, Font, Hint, Layer, LayerKind, RPath, Rune, Shape};
use crate::outline::is_drawn;
use crate::tr;

use super::quadratic::{self, Contour};

/// The drawing of a glyph at one position of the design space.
#[derive(Clone, Debug, Default)]
pub struct Source {
    /// Normalized position; empty in static fonts.
    pub location: Vec<f64>,
    pub advance: f64,
    pub paths: Vec<RPath>,
    pub anchors: Vec<Anchor>,
    pub hints: Vec<Hint>,
}

#[derive(Clone, Debug)]
pub struct Glyph {
    /// Rune name, as used by features and kerning.
    pub name: String,
    /// Name written into the font.
    pub export_name: String,
    pub unicodes: Vec<u32>,
    pub category: Category,
    pub script: String,
    pub left_group: String,
    pub right_group: String,
    /// The default source comes first.
    pub sources: Vec<Source>,
    /// Quadratic contours per source; empty for CFF fonts.
    pub quadratics: Vec<Vec<Contour>>,
    /// Colour layer of another glyph: its name and the fill.
    pub color: Option<(String, [u8; 3])>,
    /// Number of colour layers below the uncoloured drawing of this glyph.
    pub uncolored_at: Option<usize>,
}

impl Glyph {
    pub fn default_source(&self) -> &Source {
        &self.sources[0]
    }

    pub fn is_mark(&self) -> bool {
        self.category == Category::Mark
            && self
                .default_source()
                .anchors
                .iter()
                .any(|anchor| anchor.name.starts_with('_'))
    }

    pub fn is_ligature(&self) -> bool {
        !self.is_mark() && ligature_parts(&self.name).is_some()
    }
}

/// `f_f_i.alt` → `f`, `f`, `i`. Names that merely start or end with an
/// underscore are not ligatures.
pub fn ligature_parts(name: &str) -> Option<Vec<&str>> {
    let stem = name.split('.').next().unwrap_or(name);
    let parts: Vec<&str> = stem.split('_').collect();
    (parts.len() > 1 && parts.iter().all(|part| !part.is_empty())).then_some(parts)
}

/// Replacement of glyphs inside a part of the design space.
#[derive(Clone, Debug)]
pub struct Alternate {
    pub ranges: Vec<AxisRange>,
    /// Glyph names before and after.
    pub pairs: Vec<(String, String)>,
}

pub struct GlyphSet {
    pub glyphs: Vec<Glyph>,
    pub alternates: Vec<Alternate>,
}

impl GlyphSet {
    pub fn ids(&self) -> BTreeMap<&str, u16> {
        self.glyphs
            .iter()
            .enumerate()
            .map(|(index, glyph)| (glyph.name.as_str(), index as u16))
            .collect()
    }

    pub fn character_map(&self) -> BTreeMap<u32, u16> {
        let mut map = BTreeMap::new();
        for (index, glyph) in self.glyphs.iter().enumerate() {
            for code in &glyph.unicodes {
                map.entry(*code).or_insert(index as u16);
            }
        }
        map
    }
}

/// Whether the target stores quadratic outlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outlines {
    Quadratic,
    Cubic,
}

/// Glyphs of one master.
pub fn collect_static(font: &Font, master: usize, outlines: Outlines) -> Result<GlyphSet, String> {
    let mut builder = Builder::new(font, outlines);
    for rune in builder.exported() {
        let source = source(font, rune, master, Vec::new());
        let mut plain = glyph(rune, vec![source]);
        plain.uncolored_at = uncolored_position(rune, master);
        builder.push(plain)?;
        for (index, (paths, rgb)) in color_layers(font, rune, master).into_iter().enumerate() {
            let color = color_glyph(
                rune,
                index,
                rgb,
                vec![color_source(paths, rune, master, Vec::new())],
            );
            builder.push(color)?;
        }
    }
    builder.finish(None, Vec::new(), master)
}

/// Glyphs of the whole design space with all their sources.
pub fn collect_variable(font: &Font, space: &DesignSpace) -> Result<GlyphSet, String> {
    let mut builder = Builder::new(font, Outlines::Quadratic);
    let conditions = alternate_conditions(font, space)?;
    let mut alternates: Vec<Alternate> = conditions
        .iter()
        .map(|(_, ranges)| Alternate {
            ranges: ranges.clone(),
            pairs: Vec::new(),
        })
        .collect();
    let replaced: Vec<Font> = conditions
        .iter()
        .map(|(condition, _)| with_alternates(font, condition))
        .collect();
    let order = master_order(space);

    for rune in builder.exported() {
        let used = font.with_components(&[rune.name.as_str()]);
        let mut sources: Vec<Source> = order
            .iter()
            .map(|index| source(font, rune, *index, space.normalize(&space.masters[*index])))
            .collect();
        // Intermediate layers of the rune and of everything it is built from.
        for location in intermediate_locations(font, space, &used)? {
            let normalized = space.normalize(&location);
            if sources.iter().any(|source| source.location == normalized) {
                continue;
            }
            let at = font.at_location(space, &location, Some(&[rune.name.as_str()]))?;
            if let Some(copy) = at.rune_by_name(&rune.name) {
                sources.push(source(&at, copy, 0, normalized));
            }
        }
        let mut plain = glyph(rune, sources);
        plain.uncolored_at = uncolored_position(rune, space.default_master);
        builder.push(plain)?;

        let layers: Vec<Vec<(Vec<RPath>, [u8; 3])>> = order
            .iter()
            .map(|index| color_layers(font, rune, *index))
            .collect();
        for index in 0..layers[0].len() {
            // A colour layer varies when every master has its counterpart.
            let complete = layers.iter().all(|master| master.len() == layers[0].len());
            let sources = order
                .iter()
                .zip(&layers)
                .take(if complete { order.len() } else { 1 })
                .map(|(master, layers)| {
                    color_source(
                        layers[index].0.clone(),
                        rune,
                        *master,
                        space.normalize(&space.masters[*master]),
                    )
                })
                .collect();
            builder.push(color_glyph(rune, index, layers[0][index].1, sources))?;
        }

        for (index, (condition, _)) in conditions.iter().enumerate() {
            let affected = font
                .runes
                .iter()
                .filter(|other| used.contains(other.name.as_str()))
                .any(|other| has_alternate(other, condition));
            if !affected {
                continue;
            }
            let font = &replaced[index];
            let Some(copy) = font.rune_by_name(&rune.name) else {
                continue;
            };
            let sources = order
                .iter()
                .map(|master| {
                    source(
                        font,
                        copy,
                        *master,
                        space.normalize(&space.masters[*master]),
                    )
                })
                .collect();
            let mut alternate = glyph(rune, sources);
            alternate.name = format!("{}.rvrn{}", rune.name, index + 1);
            alternate.export_name = alternate.name.clone();
            alternate.unicodes.clear();
            alternates[index]
                .pairs
                .push((rune.name.clone(), alternate.name.clone()));
            builder.push(alternate)?;
        }
    }
    alternates.retain(|alternate| !alternate.pairs.is_empty());
    builder.finish(Some(space), alternates, space.default_master)
}

/// Masters with the default one first.
fn master_order(space: &DesignSpace) -> Vec<usize> {
    let mut order = vec![space.default_master];
    order.extend((0..space.masters.len()).filter(|index| *index != space.default_master));
    order
}

fn intermediate_locations(
    font: &Font,
    space: &DesignSpace,
    names: &BTreeSet<&str>,
) -> Result<Vec<Vec<f64>>, String> {
    let mut locations: Vec<Vec<f64>> = Vec::new();
    for rune in font
        .runes
        .iter()
        .filter(|rune| names.contains(rune.name.as_str()))
    {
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
            if !locations.contains(&location) {
                locations.push(location);
            }
        }
    }
    Ok(locations)
}

fn has_alternate(rune: &Rune, condition: &str) -> bool {
    rune.layers
        .iter()
        .any(|layer| layer.kind == LayerKind::Alternate && layer.condition.trim() == condition)
}

/// All distinct conditions of alternate layers in the font.
fn alternate_conditions(
    font: &Font,
    space: &DesignSpace,
) -> Result<Vec<(String, Vec<AxisRange>)>, String> {
    let mut conditions: Vec<(String, Vec<AxisRange>)> = Vec::new();
    for rune in font.runes.iter().filter(|rune| rune.export) {
        for layer in &rune.layers {
            let condition = layer.condition.trim();
            if layer.kind != LayerKind::Alternate
                || conditions.iter().any(|(known, _)| known == condition)
            {
                continue;
            }
            let ranges = parse_range(condition, space)
                .ok_or_else(|| tr!("{}: the range {} is not valid", rune.name, condition))?;
            conditions.push((condition.to_string(), ranges));
        }
    }
    Ok(conditions)
}

/// A copy of the font in which the alternate layers of one condition are the
/// master layers, so composites pick them up as well.
fn with_alternates(font: &Font, condition: &str) -> Font {
    let mut copy = font.clone();
    for index in 0..copy.runes.len() {
        if !has_alternate(&copy.runes[index], condition) {
            continue;
        }
        for master in 0..copy.masters.len() {
            let Some(alternate) = alternate_layer(&copy.runes[index], condition, master).cloned()
            else {
                continue;
            };
            if let Some(layer) = copy.runes[index].master_layer_mut(master) {
                layer.width = alternate.width;
                layer.shapes = alternate.shapes;
                layer.anchors = alternate.anchors;
                layer.hints = alternate.hints;
            }
        }
    }
    copy
}

fn glyph(rune: &Rune, sources: Vec<Source>) -> Glyph {
    Glyph {
        name: rune.name.clone(),
        export_name: rune.production_name.clone(),
        unicodes: rune.codepoints().collect(),
        category: rune.category,
        script: rune.script.clone(),
        left_group: rune.left_group.clone(),
        right_group: rune.right_group.clone(),
        sources,
        quadratics: Vec::new(),
        color: None,
        uncolored_at: None,
    }
}

fn color_glyph(rune: &Rune, index: usize, rgb: [u8; 3], sources: Vec<Source>) -> Glyph {
    Glyph {
        name: format!("{}.color{}", rune.name, index + 1),
        export_name: String::new(),
        unicodes: Vec::new(),
        category: Category::Other,
        script: String::new(),
        left_group: String::new(),
        right_group: String::new(),
        sources,
        quadratics: Vec::new(),
        color: Some((rune.name.clone(), rgb)),
        uncolored_at: None,
    }
}

fn color_source(paths: Vec<RPath>, rune: &Rune, master: usize, location: Vec<f64>) -> Source {
    Source {
        location,
        advance: rune.base_width(master),
        paths,
        ..Source::default()
    }
}

/// The master layer as it is exported. A hidden layer keeps its advance but
/// has no outline, exactly as on the canvas and in SVG.
fn source(font: &Font, rune: &Rune, master: usize, location: Vec<f64>) -> Source {
    let Some(index) = rune
        .layers
        .iter()
        .position(|layer| layer.kind == LayerKind::Master && layer.master == master)
    else {
        return Source {
            location,
            advance: font.default_width(),
            ..Source::default()
        };
    };
    let layer = &rune.layers[index];
    Source {
        location,
        advance: layer.width.round().clamp(0.0, 65_535.0),
        paths: layer_paths(font, rune, index, master),
        anchors: exported_anchors(font, layer, master, 0),
        hints: layer.hints.clone(),
    }
}

/// Names and anchors without outlines, enough to compile features.
pub fn collect_names(font: &Font) -> GlyphSet {
    let mut glyphs = vec![glyph(
        &Rune::new(0, ".notdef", None),
        vec![Source::default()],
    )];
    for rune in Builder::new(font, Outlines::Cubic).exported() {
        let anchors = rune
            .master_layer(0)
            .map(|layer| exported_anchors(font, layer, 0, 0))
            .unwrap_or_default();
        let source = Source {
            anchors,
            ..Source::default()
        };
        glyphs.push(glyph(rune, vec![source]));
    }
    GlyphSet {
        glyphs,
        alternates: Vec::new(),
    }
}

/// Fills of the visible colour layers, bottom to top.
fn color_layers(font: &Font, rune: &Rune, master: usize) -> Vec<(Vec<RPath>, [u8; 3])> {
    rune.layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| is_drawn(layer, master) && !layer.mask)
        .filter_map(|(index, layer)| {
            let rgb = layer.fill_rgb()?;
            let paths = layer_paths(font, rune, index, master);
            (!paths.is_empty()).then_some((paths, rgb))
        })
        .collect()
}

/// How many colour layers lie below the master layer, when that one is drawn
/// in the text colour.
fn uncolored_position(rune: &Rune, master: usize) -> Option<usize> {
    let drawn = |layer: &&Layer| is_drawn(layer, master) && !layer.mask;
    let layers: Vec<&Layer> = rune.layers.iter().filter(drawn).collect();
    let position = layers.iter().position(|layer| {
        layer.kind == LayerKind::Master && layer.fill_rgb().is_none() && !layer.shapes.is_empty()
    })?;
    Some(
        layers[..position]
            .iter()
            .filter(|layer| layer.fill_rgb().is_some())
            .count(),
    )
}

/// Anchors of a layer. Composites take over the anchors of their parts, and a
/// mark that sits on another glyph carries the next one: `top` of `adieresis`
/// is the `top` of its dieresis.
fn exported_anchors(font: &Font, layer: &Layer, master: usize, depth: usize) -> Vec<Anchor> {
    let mut result: Vec<Anchor> = Vec::new();
    let mut set = |anchor: Anchor| match result.iter_mut().find(|known| known.name == anchor.name) {
        Some(known) => *known = anchor,
        None => result.push(anchor),
    };
    let components = layer.shapes.iter().filter_map(|shape| match shape {
        Shape::Component { component } => Some(component),
        Shape::Path { .. } => None,
    });
    for (index, component) in components.enumerate() {
        let base = font
            .rune_by_name(&component.base)
            .and_then(|rune| rune.master_layer(master));
        let transform = component.resolved_transform_in(font, layer, master);
        let (Some(base), Some(transform), true) = (base, transform, depth < 8) else {
            continue;
        };
        let anchors = exported_anchors(font, base, master, depth + 1);
        let names: Vec<String> = anchors.iter().map(|anchor| anchor.name.clone()).collect();
        for mut anchor in anchors {
            anchor.pos = transform.apply(anchor.pos);
            let attached = names
                .iter()
                .any(|name| name.strip_prefix('_') == Some(anchor.name.as_str()));
            // Only the first part stands on the line or attaches to a letter.
            if index == 0 || attached {
                set(anchor);
            }
        }
    }
    for anchor in &layer.anchors {
        set(anchor.clone());
    }
    result
}

/// The master layer of a rune with components expanded and masks applied.
/// The document itself is never modified.
pub fn resolved_rune_paths(font: &Font, rune: &Rune, master: usize) -> Vec<RPath> {
    rune.layers
        .iter()
        .position(|layer| layer.kind == LayerKind::Master && layer.master == master)
        .map(|index| layer_paths(font, rune, index, master))
        .unwrap_or_default()
}

/// Closed outlines of one layer. A mask clips every layer below it, several
/// masks intersect and an empty mask hides everything.
fn layer_paths(font: &Font, rune: &Rune, index: usize, master: usize) -> Vec<RPath> {
    let layer = &rune.layers[index];
    if layer.mask || !layer.visible {
        return Vec::new();
    }
    let outlines = |layer| -> Vec<RPath> {
        font.placed_paths(layer, master)
            .into_iter()
            .map(|placed| placed.path)
            .filter(RPath::is_fillable)
            .collect()
    };
    let mut paths = outlines(layer);
    for mask in rune.layers[index + 1..]
        .iter()
        .filter(|layer| layer.mask && is_drawn(layer, master))
    {
        if paths.is_empty() {
            break;
        }
        paths = crate::boolean::intersect_shapes(&paths, &outlines(mask), font.units_per_em);
    }
    paths
}

struct Builder<'a> {
    font: &'a Font,
    outlines: Outlines,
    glyphs: Vec<Glyph>,
}

impl<'a> Builder<'a> {
    fn new(font: &'a Font, outlines: Outlines) -> Self {
        Self {
            font,
            outlines,
            glyphs: Vec::new(),
        }
    }

    /// Encoded runes in code point order, then the others by name.
    fn exported(&self) -> Vec<&'a Rune> {
        let mut runes: Vec<&Rune> = self
            .font
            .runes
            .iter()
            .filter(|rune| rune.export && rune.name != ".notdef")
            .collect();
        runes.sort_by(|a, b| {
            let key = |rune: &Rune| {
                (
                    rune.codepoints().min().unwrap_or(u32::MAX),
                    rune.unicode.is_none(),
                )
            };
            key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
        });
        runes
    }

    fn push(&mut self, mut glyph: Glyph) -> Result<(), String> {
        if self.outlines == Outlines::Quadratic {
            glyph.quadratics = quadratics(&glyph, self.font.units_per_em)?;
        }
        self.glyphs.push(glyph);
        Ok(())
    }

    fn finish(
        mut self,
        space: Option<&DesignSpace>,
        alternates: Vec<Alternate>,
        master: usize,
    ) -> Result<GlyphSet, String> {
        let font = self.font;
        let locations: Vec<(usize, Vec<f64>)> = match space {
            Some(space) => master_order(space)
                .into_iter()
                .map(|index| (index, space.normalize(&space.masters[index])))
                .collect(),
            None => vec![(master, Vec::new())],
        };
        let mut notdef = match font.rune_by_name(".notdef") {
            Some(rune) => {
                let sources = locations
                    .iter()
                    .map(|(index, location)| source(font, rune, *index, location.clone()))
                    .collect();
                glyph(rune, sources)
            }
            None => default_notdef(font, master, locations[0].1.clone()),
        };
        notdef.unicodes.clear();
        let glyphs = std::mem::take(&mut self.glyphs);
        self.push(notdef)?;
        self.glyphs.extend(glyphs);
        if self.glyphs.len() > 65_535 {
            return Err(t("The font has more than 65,535 glyphs.").to_string());
        }
        assign_export_names(&mut self.glyphs);
        Ok(GlyphSet {
            glyphs: self.glyphs,
            alternates,
        })
    }
}

fn quadratics(glyph: &Glyph, units_per_em: f64) -> Result<Vec<Vec<Contour>>, String> {
    let incompatible = || {
        tr!(
            "{}: the masters are not compatible, so the rune cannot vary",
            glyph.name
        )
    };
    let count = glyph.sources[0].paths.len();
    if glyph
        .sources
        .iter()
        .any(|source| source.paths.len() != count)
    {
        return Err(incompatible());
    }
    let mut result: Vec<Vec<Contour>> = vec![Vec::new(); glyph.sources.len()];
    for index in 0..count {
        let paths: Vec<&RPath> = glyph
            .sources
            .iter()
            .map(|source| &source.paths[index])
            .collect();
        let contours = quadratic::convert(&paths, units_per_em * 0.001).ok_or_else(incompatible)?;
        for (target, mut contour) in result.iter_mut().zip(contours) {
            // TrueType fills clockwise outlines. Keep the start point.
            contour[1..].reverse();
            target.push(contour);
        }
    }
    Ok(result)
}

/// The box that stands for missing characters.
fn default_notdef(font: &Font, master: usize, location: Vec<f64>) -> Glyph {
    let upem = font.units_per_em;
    let width = font.default_width();
    let height = font.master_at(master).cap_height.max(upem * 0.4).round();
    let side = (upem * 0.05).round();
    let line = (upem * 0.04).round().max(1.0);
    let outer = RPath::rectangle(side, 0.0, width - 2.0 * side, height);
    let mut inner = RPath::rectangle(
        side + line,
        line,
        width - 2.0 * (side + line),
        height - 2.0 * line,
    );
    inner.reverse_direction();
    let mut rune = Rune::new(0, ".notdef", None);
    rune.category = Category::Other;
    glyph(
        &rune,
        vec![Source {
            location,
            advance: width,
            paths: vec![outer, inner],
            ..Source::default()
        }],
    )
}

/// PostScript glyph names: ASCII letters, digits, dot and underscore, at most
/// 63 characters, unique and not starting with a digit.
fn assign_export_names(glyphs: &mut [Glyph]) {
    let mut used: HashSet<String> = HashSet::new();
    for (index, glyph) in glyphs.iter_mut().enumerate() {
        if index == 0 {
            glyph.export_name = ".notdef".to_string();
            used.insert(glyph.export_name.clone());
            continue;
        }
        let wanted = match glyph.export_name.trim() {
            "" => glyph.name.as_str(),
            name => name,
        };
        let mut name: String = wanted
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
            .take(63)
            .collect();
        if name.is_empty() || name == ".notdef" {
            name = match glyph.unicodes.first() {
                Some(code) if *code <= 0xFFFF => format!("uni{code:04X}"),
                Some(code) => format!("u{code:05X}"),
                None => format!("glyph{index:05}"),
            };
        }
        if name.starts_with(|ch: char| ch.is_ascii_digit() || ch == '-') {
            name.insert(0, '_');
        }
        let base = name.clone();
        let mut number = 1;
        while !used.insert(name.clone()) {
            let suffix = format!(".{number}");
            name = base.chars().take(63 - suffix.len()).collect::<String>() + &suffix;
            number += 1;
        }
        glyph.export_name = name;
    }
}

/// Whether a mask clips the drawing of a rune.
pub fn is_masked(rune: &Rune, master: usize) -> bool {
    rune.layers
        .iter()
        .any(|layer| layer.mask && is_drawn(layer, master))
}
