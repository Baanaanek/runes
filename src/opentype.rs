//! TrueType export for one master or for the whole variable design space.
//!
//! Static export writes quadratic `glyf` contours with `cmap`, metrics and
//! naming tables. Variable export keeps the default master as the `glyf` base
//! and adds `fvar`, `gvar` and `HVAR` so instances interpolate in a real font
//! engine.
//! Components are decomposed so the result is self-contained.

use std::collections::{BTreeMap, HashSet};

use crate::model::{Affine, Font, Hint, HintAxis, Layer, RPath, Shape, P};

const HEADER_SIZE: usize = 12;
const TABLE_RECORD_SIZE: usize = 16;
const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TtfPoint {
    x: i16,
    y: i16,
    on_curve: bool,
}

#[derive(Clone, Debug)]
struct Glyph {
    name: String,
    unicode: Option<u32>,
    advance: u16,
    lsb: i16,
    /// Editable cubic paths. TrueType derives quadratic contours from these;
    /// CFF writes them directly into Type 2 charstrings.
    paths: Vec<RPath>,
    contours: Vec<Vec<TtfPoint>>,
    bbox: (i16, i16, i16, i16),
    hints: Vec<Hint>,
    /// Set on the generated copy that a COLR base glyph paints.
    color_base: Option<String>,
    color: Option<[u8; 3]>,
}

#[derive(Clone, Debug)]
struct VariableAxis {
    tag: [u8; 4],
    min: f64,
    default: f64,
    max: f64,
    name_id: u16,
}

#[derive(Clone, Debug)]
struct VariableInstance {
    coords: Vec<f64>,
    name_id: u16,
}

#[derive(Clone, Debug)]
struct VariationMaster {
    index: usize,
    peak: Vec<i16>,
}

#[derive(Clone, Debug)]
struct VariablePlan {
    axes: Vec<VariableAxis>,
    default_master: usize,
    masters: Vec<VariationMaster>,
    instances: Vec<VariableInstance>,
    extra_names: Vec<(u16, String)>,
}

impl Glyph {
    fn empty(name: impl Into<String>, unicode: Option<u32>, advance: u16) -> Self {
        Self {
            name: name.into(),
            unicode,
            advance,
            lsb: 0,
            paths: Vec::new(),
            contours: Vec::new(),
            bbox: (0, 0, 0, 0),
            hints: Vec::new(),
            color_base: None,
            color: None,
        }
    }

    fn point_count(&self) -> usize {
        self.contours.iter().map(Vec::len).sum()
    }
}

/// Builds a static TrueType font for `master_index`.
pub fn build_ttf(font: &Font, master_index: usize) -> Result<Vec<u8>, String> {
    build_ttf_impl(font, master_index, None)
}

/// Builds a variable TrueType font from the current design space. The default
/// master supplies `glyf`, `hmtx` and `head`; every other master contributes a
/// `gvar` tuple with deltas for the same outline points.
pub fn build_variable_ttf(font: &Font) -> Result<Vec<u8>, String> {
    let plan = variable_plan(font)?;
    build_ttf_impl(font, plan.default_master, Some(&plan))
}

/// Builds a static CFF-flavoured OpenType font (`.otf`) for one master. CFF
/// keeps the original cubic outlines, so it is the lossless companion to the
/// quadratic TrueType exporter. Masks are resolved before writing.
pub fn build_otf(font: &Font, master_index: usize) -> Result<Vec<u8>, String> {
    if font.masters.is_empty() {
        return Err("The font has no master.".to_string());
    }
    let master_index = master_index.min(font.masters.len() - 1);
    let master = font.master_at(master_index);
    let units_per_em = font.units_per_em.round().clamp(16.0, 16_384.0) as u16;
    let glyphs = collect_glyphs(font, master_index, units_per_em)?;
    let glyph_count = u16::try_from(glyphs.len())
        .map_err(|_| "The font has more than 65,535 glyphs.".to_string())?;

    let mut bbox = (0i16, 0i16, 0i16, 0i16);
    let mut first_bbox = true;
    let mut advance_max = 0u16;
    let mut min_lsb = i16::MAX;
    let mut min_rsb = i16::MAX;
    let mut max_extent = i16::MIN;
    for glyph in &glyphs {
        advance_max = advance_max.max(glyph.advance);
        if !glyph.contours.is_empty() {
            let (x_min, y_min, x_max, y_max) = glyph.bbox;
            bbox = if first_bbox {
                first_bbox = false;
                (x_min, y_min, x_max, y_max)
            } else {
                (
                    bbox.0.min(x_min),
                    bbox.1.min(y_min),
                    bbox.2.max(x_max),
                    bbox.3.max(y_max),
                )
            };
            min_lsb = min_lsb.min(glyph.lsb);
            let width = i32::from(x_max) - i32::from(x_min);
            let rsb = (i32::from(glyph.advance) - i32::from(glyph.lsb) - width)
                .clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            min_rsb = min_rsb.min(rsb);
            max_extent = max_extent
                .max((i32::from(glyph.lsb) + width).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
        }
    }
    if first_bbox {
        bbox = (0, 0, 0, 0);
    }
    if min_lsb == i16::MAX {
        min_lsb = 0;
    }
    if min_rsb == i16::MAX {
        min_rsb = 0;
    }
    if max_extent == i16::MIN {
        max_extent = 0;
    }

    let mut cmap_map = BTreeMap::new();
    for (index, glyph) in glyphs.iter().enumerate().skip(1) {
        if let (Some(cp), Ok(gid)) = (glyph.unicode, u16::try_from(index)) {
            cmap_map.entry(cp).or_insert(gid);
        }
    }

    let family = font.export_settings.family(font).to_string();
    let style = font.export_settings.style().to_string();
    let version = format!("{}.{}", font.version_major, font.version_minor);
    let mut head = head_table(font, units_per_em, bbox, &style);
    // CFF has no loca table; head must advertise short offsets (zero).
    head[50..52].copy_from_slice(&0u16.to_be_bytes());
    let hhea = hhea_table(
        master.ascender.round() as i16,
        master.descender.round() as i16,
        advance_max,
        min_lsb,
        min_rsb,
        max_extent,
        glyph_count,
    );
    let maxp = maxp_table_cff(glyph_count);
    let hmtx = hmtx_table(&glyphs);
    let cmap = cmap_table(&cmap_map)?;
    let name = name_table_with_extras(font, &family, &style, &version, &[])?;
    let os2 = os2_table(
        font,
        master_index,
        units_per_em,
        advance_max,
        bbox,
        &style,
        &cmap_map,
    );
    let post = post_table(master.italic_angle);
    let cff_glyphs: Vec<crate::cff::CffGlyph> = glyphs
        .iter()
        .map(|glyph| crate::cff::CffGlyph {
            name: &glyph.name,
            advance: glyph.advance,
            paths: &glyph.paths,
        })
        .collect();
    let cff = crate::cff::cff_table(&cff_glyphs, f64::from(units_per_em), &family)?;

    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"CFF ", cff),
        (*b"OS/2", os2),
        (*b"cmap", cmap),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"maxp", maxp),
        (*b"name", name),
        (*b"post", post),
    ];
    if let Some(gsub) = gsub_table(font, &glyphs)? {
        tables.push((*b"GSUB", gsub));
    }
    if let Some((colr, cpal)) = colr_table(&glyphs) {
        tables.push((*b"COLR", colr));
        tables.push((*b"CPAL", cpal));
    }
    tables.sort_by_key(|(tag, _)| *tag);
    let mut bytes = assemble_font(tables)?;
    // CFF outlines use the OpenType scaler tag; the table directory and head
    // checksum adjustment are independent of the sfnt version field.
    bytes[..4].copy_from_slice(b"OTTO");
    Ok(bytes)
}

fn maxp_table_cff(glyph_count: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(6);
    push_u32(&mut out, 0x0000_5000);
    push_u16(&mut out, glyph_count);
    out
}

fn build_ttf_impl(
    font: &Font,
    master_index: usize,
    variable: Option<&VariablePlan>,
) -> Result<Vec<u8>, String> {
    if font.masters.is_empty() {
        return Err("The font has no master.".to_string());
    }
    let master_index = master_index.min(font.masters.len() - 1);
    let master = font.master_at(master_index);
    let units_per_em = font.units_per_em.round().clamp(16.0, 16_384.0) as u16;
    let glyphs = collect_glyphs(font, master_index, units_per_em)?;
    let glyph_count = u16::try_from(glyphs.len())
        .map_err(|_| "The font has more than 65,535 glyphs.".to_string())?;

    let mut glyf = Vec::new();
    let mut loca = Vec::with_capacity(glyphs.len() + 1);
    for glyph in &glyphs {
        loca.push(u32::try_from(glyf.len()).map_err(|_| "The glyph data is too large.")?);
        let data = glyph_data(glyph)?;
        glyf.extend_from_slice(&data);
        if glyf.len() % 2 == 1 {
            glyf.push(0);
        }
    }
    loca.push(u32::try_from(glyf.len()).map_err(|_| "The glyph data is too large.")?);

    let mut max_points = 0u16;
    let mut max_contours = 0u16;
    let mut max_instructions = 0u16;
    let mut bbox = (0i16, 0i16, 0i16, 0i16);
    let mut first_bbox = true;
    let mut advance_max = 0u16;
    let mut min_lsb = i16::MAX;
    let mut min_rsb = i16::MAX;
    let mut max_extent = i16::MIN;
    for glyph in &glyphs {
        max_points = max_points.max(glyph.point_count().min(u16::MAX as usize) as u16);
        max_contours = max_contours.max(glyph.contours.len().min(u16::MAX as usize) as u16);
        max_instructions = max_instructions.max(
            hint_instructions(glyph)
                .map(|instructions| instructions.len().min(u16::MAX as usize) as u16)
                .unwrap_or(0),
        );
        advance_max = advance_max.max(glyph.advance);
        if !glyph.contours.is_empty() {
            let (x_min, y_min, x_max, y_max) = glyph.bbox;
            bbox = if first_bbox {
                first_bbox = false;
                (x_min, y_min, x_max, y_max)
            } else {
                (
                    bbox.0.min(x_min),
                    bbox.1.min(y_min),
                    bbox.2.max(x_max),
                    bbox.3.max(y_max),
                )
            };
            min_lsb = min_lsb.min(glyph.lsb);
            let width = i32::from(x_max) - i32::from(x_min);
            let rsb = (i32::from(glyph.advance) - i32::from(glyph.lsb) - width)
                .clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            min_rsb = min_rsb.min(rsb);
            max_extent = max_extent
                .max((i32::from(glyph.lsb) + width).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
        }
    }
    if first_bbox {
        bbox = (0, 0, 0, 0);
    }
    if min_lsb == i16::MAX {
        min_lsb = 0;
    }
    if min_rsb == i16::MAX {
        min_rsb = 0;
    }
    if max_extent == i16::MIN {
        max_extent = 0;
    }

    let mut cmap_map = BTreeMap::new();
    for (index, glyph) in glyphs.iter().enumerate().skip(1) {
        if let (Some(cp), Ok(gid)) = (glyph.unicode, u16::try_from(index)) {
            cmap_map.entry(cp).or_insert(gid);
        }
    }

    let family = font.export_settings.family(font).to_string();
    let style = font.export_settings.style().to_string();
    let version = format!("{}.{}", font.version_major, font.version_minor);
    let head = head_table(font, units_per_em, bbox, &style);
    let hhea = hhea_table(
        master.ascender.round() as i16,
        master.descender.round() as i16,
        advance_max,
        min_lsb,
        min_rsb,
        max_extent,
        glyph_count,
    );
    let maxp = maxp_table(glyph_count, max_points, max_contours, max_instructions);
    let hmtx = hmtx_table(&glyphs);
    let cmap = cmap_table(&cmap_map)?;
    let extra_names = variable.map(|plan| plan.extra_names.as_slice()).unwrap_or(&[]);
    let name = name_table_with_extras(font, &family, &style, &version, extra_names)?;
    let os2 = os2_table(
        font,
        master_index,
        units_per_em,
        advance_max,
        bbox,
        &style,
        &cmap_map,
    );
    let post = post_table(master.italic_angle);
    let loca_table = loca
        .iter()
        .flat_map(|offset| offset.to_be_bytes())
        .collect();

    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"OS/2", os2),
        (*b"cmap", cmap),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"loca", loca_table),
        (*b"maxp", maxp),
        (*b"name", name),
        (*b"post", post),
    ];
    if let Some(plan) = variable {
        let glyph_tuples = variation_glyph_tuples(font, &glyphs, plan, units_per_em)?;
        tables.push((*b"fvar", fvar_table(plan)?));
        tables.push((*b"gvar", gvar_table(&glyph_tuples, plan)?));
        tables.push((*b"HVAR", hvar_table(&glyph_tuples, plan)?));
    }
    if let Some(gsub) = gsub_table(font, &glyphs)? {
        tables.push((*b"GSUB", gsub));
    }
    if let Some((colr, cpal)) = colr_table(&glyphs) {
        tables.push((*b"COLR", colr));
        tables.push((*b"CPAL", cpal));
    }
    tables.sort_by_key(|(tag, _)| *tag);
    assemble_font(tables)
}

fn collect_glyphs(font: &Font, master: usize, units_per_em: u16) -> Result<Vec<Glyph>, String> {
    let mut glyphs = Vec::new();
    glyphs.push(Glyph::empty(".notdef", None, units_per_em / 2));
    let mut runes: Vec<_> = font
        .runes
        .iter()
        .filter(|rune| rune.export && rune.master_layer(master).is_some())
        .collect();
    runes.sort_by(|a, b| {
        a.unicode
            .is_none()
            .cmp(&b.unicode.is_none())
            .then_with(|| {
                a.unicode
                    .unwrap_or(u32::MAX)
                    .cmp(&b.unicode.unwrap_or(u32::MAX))
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    for rune in runes {
        let Some(layer) = rune.master_layer(master) else {
            continue;
        };
        let layer_index = rune
            .layers
            .iter()
            .position(|candidate| candidate.id == layer.id)
            .ok_or_else(|| format!("Rune {} has an inconsistent master layer.", rune.name))?;
        let paths = resolved_layer_paths(font, rune, layer_index, master, units_per_em);
        let advance = layer.width.round().clamp(0.0, u16::MAX as f64) as u16;
        let mut glyph = Glyph::empty(rune.name.clone(), rune.unicode, advance);
        glyph.paths = paths;
        glyph.contours = contours_from_paths(&glyph.paths);
        glyph.hints = layer.hints.clone();
        if let Some(bbox) = outline_bbox(&glyph.contours) {
            glyph.bbox = bbox;
            glyph.lsb = bbox.0;
        }
        let base_name = glyph.name.clone();
        glyphs.push(glyph);
        if rune.color.rgb().is_some() {
            let mut color = glyphs.last().cloned().expect("base glyph was just pushed");
            color.name = format!("{base_name}.color");
            color.unicode = None;
            color.color_base = Some(base_name.clone());
            color.color = rune.color.rgb();
            glyphs.push(color);
        }
        for (layer_index, layer) in rune.layers.iter().enumerate() {
            if layer.kind != crate::model::LayerKind::Color || !layer.visible {
                continue;
            }
            if layer.master != master || layer.shapes.is_empty() {
                continue;
            }
            let Some(color) = layer.color.as_deref().and_then(hex_rgb) else {
                continue;
            };
            let paths = resolved_layer_paths(font, rune, layer_index, master, units_per_em);
            if paths.is_empty() {
                continue;
            }
            let mut glyph = Glyph::empty(
                format!("{base_name}.layer.{}", layer.id),
                None,
                (layer.width.round().clamp(0.0, u16::MAX as f64)) as u16,
            );
            glyph.paths = paths;
            glyph.contours = contours_from_paths(&glyph.paths);
            glyph.hints = layer.hints.clone();
            if let Some(bbox) = outline_bbox(&glyph.contours) {
                glyph.bbox = bbox;
                glyph.lsb = bbox.0;
            }
            glyph.color_base = Some(base_name.clone());
            glyph.color = Some(color);
            glyphs.push(glyph);
        }
    }
    Ok(glyphs)
}

/// Public wrapper used by UFO export: the active master layer with all masks
/// resolved. The document itself is never modified.
pub fn resolved_rune_paths(font: &Font, rune: &crate::model::Rune, master: usize) -> Vec<RPath> {
    let Some(layer) = rune.master_layer(master) else {
        return Vec::new();
    };
    let Some(layer_index) = rune
        .layers
        .iter()
        .position(|candidate| candidate.id == layer.id)
    else {
        return Vec::new();
    };
    let upem = font.units_per_em.round().clamp(16.0, 16_384.0) as u16;
    resolved_layer_paths(font, rune, layer_index, master, upem)
}

/// Returns a layer's cubic paths with every visible mask above it resolved.
/// Masks clip every layer below them, so a mask below the layer has no effect.
/// An empty mask hides the layer completely; nested masks intersect.
fn resolved_layer_paths(
    font: &Font,
    rune: &crate::model::Rune,
    layer_index: usize,
    master: usize,
    units_per_em: u16,
) -> Vec<RPath> {
    let Some(layer) = rune.layers.get(layer_index) else {
        return Vec::new();
    };
    if layer.mask {
        return Vec::new();
    }
    let mut paths = Vec::new();
    collect_layer_paths(font, layer, master, Affine::IDENTITY, 0, &mut paths);
    for mask in rune.layers[layer_index + 1..]
        .iter()
        .filter(|layer| layer.master == master && layer.visible && layer.mask)
    {
        if paths.is_empty() {
            break;
        }
        let mut mask_paths = Vec::new();
        collect_layer_paths(font, mask, master, Affine::IDENTITY, 0, &mut mask_paths);
        paths = crate::boolean::intersect_shapes(
            &paths,
            &mask_paths,
            f64::from(units_per_em),
        );
    }
    paths
}

fn collect_layer_paths(
    font: &Font,
    layer: &Layer,
    master: usize,
    transform: Affine,
    depth: usize,
    out: &mut Vec<RPath>,
) {
    if depth > 8 {
        return;
    }
    for shape in &layer.shapes {
        match shape {
            Shape::Path { path } => {
                let mut path = path.clone();
                if !transform.is_identity() {
                    path.transform(transform);
                }
                out.push(path);
            }
            Shape::Component { component } => {
                let Some(base) = font.rune_by_name(&component.base) else {
                    continue;
                };
                let Some(base_layer) = base.master_layer(master) else {
                    continue;
                };
                let Some(resolved) = component.resolved_transform_in(font, layer, master) else {
                    continue;
                };
                collect_layer_paths(
                    font,
                    base_layer,
                    master,
                    transform.mul(resolved),
                    depth + 1,
                    out,
                );
            }
        }
    }
}

fn contours_from_paths(paths: &[RPath]) -> Vec<Vec<TtfPoint>> {
    let mut contours = Vec::new();
    for path in paths {
        if let Some(points) = contour_from_path(path, Affine::IDENTITY) {
            if points.len() >= 2 {
                contours.push(points);
            }
        }
    }
    contours
}

fn contour_from_path(path: &RPath, transform: Affine) -> Option<Vec<TtfPoint>> {
    if path.nodes.len() < 2 {
        return None;
    }
    let first = transform.apply(path.nodes[0].pos);
    let mut points = vec![point(first, true)];
    for (from, to) in path.segments() {
        let [p0, p1, p2, p3] = path.segment_points(from, to);
        let end = transform.apply(p3);
        if path.is_line_segment(from, to) {
            push_point(&mut points, point(end, true));
        } else {
            // TrueType only has quadratic curves. Splitting the cubic in half
            // before matching the end tangents keeps the approximation close
            // without flattening the outline into line segments.
            let p01 = midpoint(p0, p1);
            let p12 = midpoint(p1, p2);
            let p23 = midpoint(p2, p3);
            let p012 = midpoint(p01, p12);
            let p123 = midpoint(p12, p23);
            let middle = midpoint(p012, p123);
            for (start, control1, control2, finish) in
                [(p0, p01, p012, middle), (middle, p123, p23, p3)]
            {
                let control = quadratic_control(start, control1, control2, finish);
                push_point(&mut points, point(transform.apply(control), false));
                push_point(&mut points, point(transform.apply(finish), true));
            }
        }
    }
    if path.closed {
        if points.len() > 1 {
            let last = *points.last().unwrap();
            if last.on_curve && last.x == points[0].x && last.y == points[0].y {
                points.pop();
            }
        }
    } else {
        push_point(&mut points, point(first, true));
    }
    (points.len() >= 2).then_some(points)
}

fn point(p: P, on_curve: bool) -> TtfPoint {
    TtfPoint {
        x: p.x.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16,
        y: p.y.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16,
        on_curve,
    }
}

fn midpoint(a: P, b: P) -> P {
    P::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

fn quadratic_control(start: P, control1: P, control2: P, end: P) -> P {
    P::new(
        (3.0 * control1.x + 3.0 * control2.x - start.x - end.x) / 4.0,
        (3.0 * control1.y + 3.0 * control2.y - start.y - end.y) / 4.0,
    )
}

fn push_point(points: &mut Vec<TtfPoint>, point: TtfPoint) {
    if points.last() == Some(&point) {
        return;
    }
    points.push(point);
}

fn outline_bbox(contours: &[Vec<TtfPoint>]) -> Option<(i16, i16, i16, i16)> {
    let mut points = contours.iter().flatten();
    let first = *points.next()?;
    let mut bbox = (first.x, first.y, first.x, first.y);
    for point in points {
        bbox.0 = bbox.0.min(point.x);
        bbox.1 = bbox.1.min(point.y);
        bbox.2 = bbox.2.max(point.x);
        bbox.3 = bbox.3.max(point.y);
    }
    Some(bbox)
}

fn glyph_data(glyph: &Glyph) -> Result<Vec<u8>, String> {
    if glyph.contours.is_empty() {
        return Ok(Vec::new());
    }
    let point_count = glyph.point_count();
    if point_count > u16::MAX as usize {
        return Err(format!("Glyph {} has too many points.", glyph.name));
    }
    let mut out = Vec::new();
    push_i16(&mut out, glyph.contours.len().min(i16::MAX as usize) as i16);
    push_i16(&mut out, glyph.bbox.0);
    push_i16(&mut out, glyph.bbox.1);
    push_i16(&mut out, glyph.bbox.2);
    push_i16(&mut out, glyph.bbox.3);
    let mut end = 0u16;
    for contour in &glyph.contours {
        end = end.saturating_add(contour.len() as u16);
        push_u16(&mut out, end.saturating_sub(1));
    }
    let instructions = hint_instructions(glyph)?;
    push_u16(&mut out, instructions.len() as u16);
    out.extend_from_slice(&instructions);
    for contour in &glyph.contours {
        for point in contour {
            out.push(if point.on_curve { 0x01 } else { 0x00 });
        }
    }
    let mut previous = (0i16, 0i16);
    for contour in &glyph.contours {
        for point in contour {
            push_i16(
                &mut out,
                coordinate_delta(point.x, previous.0, &glyph.name)?,
            );
            previous.0 = point.x;
        }
    }
    previous = (0, 0);
    for contour in &glyph.contours {
        for point in contour {
            push_i16(
                &mut out,
                coordinate_delta(point.y, previous.1, &glyph.name)?,
            );
            previous.1 = point.y;
        }
    }
    Ok(out)
}

/// Builds a small, valid TrueType instruction stream: every manual hint snaps
/// its two edges to the pixel grid with `MDAP[1]`. The closest outline point to
/// each edge is used, so hints survive normal outline edits.
fn hint_instructions(glyph: &Glyph) -> Result<Vec<u8>, String> {
    if glyph.hints.is_empty() || glyph.contours.is_empty() {
        return Ok(Vec::new());
    }
    let points: Vec<TtfPoint> = glyph.contours.iter().flatten().copied().collect();
    let mut out = Vec::new();
    let mut used = HashSet::new();
    for hint in &glyph.hints {
        let targets = if hint.width > 0.0 {
            vec![hint.position, hint.position + hint.width]
        } else {
            vec![hint.position]
        };
        for target in targets {
            let mut best: Option<(usize, i32)> = None;
            for (index, point) in points.iter().enumerate() {
                let coordinate = match hint.axis {
                    HintAxis::Horizontal => point.y,
                    HintAxis::Vertical => point.x,
                };
                let distance = (f64::from(coordinate) - target).abs().round() as i32;
                if best.map(|(_, current)| distance < current).unwrap_or(true) {
                    best = Some((index, distance));
                }
            }
            let Some((index, _)) = best else {
                continue;
            };
            if !used.insert(index) {
                continue;
            }
            let index = u16::try_from(index)
                .map_err(|_| format!("Glyph {} has too many points for hints.", glyph.name))?;
            // PUSHW[0] pushes a 16-bit point index; MDAP[1] aligns it to the grid.
            out.extend_from_slice(&[0xB8, (index >> 8) as u8, index as u8, 0x2F]);
            if out.len() > u16::MAX as usize {
                return Err(format!("Glyph {} has too many hints.", glyph.name));
            }
        }
    }
    Ok(out)
}

fn coordinate_delta(value: i16, previous: i16, glyph: &str) -> Result<i16, String> {
    i16::try_from(i32::from(value) - i32::from(previous))
        .map_err(|_| format!("Glyph {glyph} has a coordinate delta outside the TrueType range."))
}

fn head_table(font: &Font, units_per_em: u16, bbox: (i16, i16, i16, i16), style: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(54);
    push_u32(&mut out, 0x0001_0000);
    let revision = (font.version_major as f64 + font.version_minor as f64 / 1000.0) * 65_536.0;
    push_i32(&mut out, revision.round() as i32);
    push_u32(&mut out, 0); // checkSumAdjustment
    push_u32(&mut out, 0x5F0F_3CF5);
    push_u16(&mut out, 0x000B);
    push_u16(&mut out, units_per_em);
    let now = seconds_since_1904();
    push_u64(&mut out, now);
    push_u64(&mut out, now);
    push_i16(&mut out, bbox.0);
    push_i16(&mut out, bbox.1);
    push_i16(&mut out, bbox.2);
    push_i16(&mut out, bbox.3);
    let mut mac_style = 0u16;
    if style.to_ascii_lowercase().contains("bold") {
        mac_style |= 1;
    }
    if style.to_ascii_lowercase().contains("italic")
        || style.to_ascii_lowercase().contains("oblique")
    {
        mac_style |= 2;
    }
    push_u16(&mut out, mac_style);
    push_u16(&mut out, 8);
    push_i16(&mut out, 2);
    push_i16(&mut out, 1); // long loca
    push_i16(&mut out, 0);
    out
}

fn hhea_table(
    ascender: i16,
    descender: i16,
    advance_max: u16,
    min_lsb: i16,
    min_rsb: i16,
    max_extent: i16,
    glyph_count: u16,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(36);
    push_u32(&mut out, 0x0001_0000);
    push_i16(&mut out, ascender);
    push_i16(&mut out, descender);
    push_i16(&mut out, 0);
    push_u16(&mut out, advance_max);
    push_i16(&mut out, min_lsb);
    push_i16(&mut out, min_rsb);
    push_i16(&mut out, max_extent);
    push_i16(&mut out, 1);
    push_i16(&mut out, 0);
    push_i16(&mut out, 0);
    for _ in 0..4 {
        push_i16(&mut out, 0);
    }
    push_i16(&mut out, 0);
    push_u16(&mut out, glyph_count);
    out
}

fn maxp_table(
    glyph_count: u16,
    max_points: u16,
    max_contours: u16,
    max_instructions: u16,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    push_u32(&mut out, 0x0001_0000);
    push_u16(&mut out, glyph_count);
    push_u16(&mut out, max_points);
    push_u16(&mut out, max_contours);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, 2);
    for _ in 0..4 {
        push_u16(&mut out, 0);
    }
    push_u16(&mut out, 8);
    push_u16(&mut out, max_instructions);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    out
}

fn hmtx_table(glyphs: &[Glyph]) -> Vec<u8> {
    let mut out = Vec::with_capacity(glyphs.len() * 4);
    for glyph in glyphs {
        push_u16(&mut out, glyph.advance);
        push_i16(&mut out, glyph.lsb);
    }
    out
}

fn cmap_table(map: &BTreeMap<u32, u16>) -> Result<Vec<u8>, String> {
    let bmp: Vec<(u16, u16)> = map
        .iter()
        .filter(|(cp, _)| **cp <= 0xFFFF)
        .map(|(cp, gid)| (*cp as u16, *gid))
        .collect();
    let has_supplementary = map.keys().any(|cp| *cp > 0xFFFF);
    let format4 = format4_subtable(&bmp)?;
    let format12 = has_supplementary.then(|| format12_subtable(map));
    let count = if format12.is_some() { 2 } else { 1 };
    let header_len = 4 + count * 8;
    let mut out = Vec::new();
    push_u16(&mut out, 0);
    push_u16(&mut out, count as u16);
    push_u16(&mut out, 3);
    push_u16(&mut out, 1);
    push_u32(&mut out, header_len as u32);
    if format12.is_some() {
        push_u16(&mut out, 3);
        push_u16(&mut out, 10);
        push_u32(&mut out, (header_len + format4.len()) as u32);
    }
    out.extend_from_slice(&format4);
    if let Some(format12) = format12 {
        out.extend_from_slice(&format12);
    }
    Ok(out)
}

fn format4_subtable(bmp: &[(u16, u16)]) -> Result<Vec<u8>, String> {
    let mut segments: Vec<(u16, u16, u16)> = Vec::new();
    for &(cp, gid) in bmp {
        if let Some(last) = segments.last_mut() {
            let expected = last.1.saturating_add(1);
            let expected_gid = last
                .2
                .wrapping_add(last.1.wrapping_sub(last.0).wrapping_add(1));
            if cp == expected && gid == expected_gid {
                last.1 = cp;
                continue;
            }
        }
        segments.push((cp, cp, gid));
    }
    if segments.last().map(|s| s.1) != Some(0xFFFF) {
        segments.push((0xFFFF, 0xFFFF, 0));
    }
    let count = segments.len();
    if count * 8 + 16 > u16::MAX as usize {
        return Err("Too many character-map segments.".to_string());
    }
    let mut out = Vec::new();
    push_u16(&mut out, 4);
    push_u16(&mut out, (16 + count * 8) as u16);
    push_u16(&mut out, 0);
    push_u16(&mut out, (count * 2) as u16);
    let mut power = 1usize;
    let mut selector = 0usize;
    while power * 2 <= count {
        power *= 2;
        selector += 1;
    }
    push_u16(&mut out, (power * 2) as u16);
    push_u16(&mut out, selector as u16);
    push_u16(&mut out, ((count - power) * 2) as u16);
    for (_, end, _) in &segments {
        push_u16(&mut out, *end);
    }
    push_u16(&mut out, 0);
    for (start, _, _) in &segments {
        push_u16(&mut out, *start);
    }
    for (start, _, gid) in &segments {
        push_u16(&mut out, gid.wrapping_sub(*start));
    }
    for _ in &segments {
        push_u16(&mut out, 0);
    }
    Ok(out)
}

fn format12_subtable(map: &BTreeMap<u32, u16>) -> Vec<u8> {
    let mut groups: Vec<(u32, u32, u16)> = Vec::new();
    for (&cp, &gid) in map {
        if let Some(last) = groups.last_mut() {
            if cp == last.1 + 1 && gid == last.2.wrapping_add((cp - last.0) as u16) {
                last.1 = cp;
                continue;
            }
        }
        groups.push((cp, cp, gid));
    }
    let mut out = Vec::new();
    push_u16(&mut out, 12);
    push_u16(&mut out, 0);
    push_u32(&mut out, (16 + groups.len() * 12) as u32);
    push_u32(&mut out, 0);
    push_u32(&mut out, groups.len() as u32);
    for (start, end, gid) in groups {
        push_u32(&mut out, start);
        push_u32(&mut out, end);
        push_u32(&mut out, gid as u32);
    }
    out
}

fn variable_plan(font: &Font) -> Result<VariablePlan, String> {
    if !font.has_variable_axes() {
        return Err("This font has no variable axes.".to_string());
    }
    if font.masters.len() < 2 {
        return Err("Variable export needs at least two masters.".to_string());
    }
    for (index, axis) in font.axes.custom.iter().enumerate() {
        if !axis.is_valid_tag() {
            return Err(format!(
                "Invalid axis tag \"{}\": use one to four ASCII letters or digits.",
                axis.tag.trim()
            ));
        }
        if !axis.is_valid() {
            return Err(format!(
                "Custom axis {} has an invalid tag, name or range. Use one to four letters or digits without duplicates.",
                index + 1
            ));
        }
    }

    let default_master = default_master_index(font)?;
    let default = font.master_at(default_master);
    let mut used_tags = HashSet::new();
    let mut used_names = Vec::new();
    let mut next_name_id = 256u16;
    let mut axes = Vec::new();

    if font.axes.weight {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for master in &font.masters {
            if !master.weight.is_finite() {
                return Err(format!("Master {} has an invalid weight.", master.name));
            }
            min = min.min(master.weight);
            max = max.max(master.weight);
        }
        let tag = *b"wght";
        used_tags.insert(tag);
        let name_id = allocate_name_id(&mut next_name_id)?;
        used_names.push((name_id, "Weight".to_string()));
        axes.push(VariableAxis {
            tag,
            min,
            default: default.weight,
            max,
            name_id,
        });
    }
    if font.axes.width {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for master in &font.masters {
            if !master.width.is_finite() {
                return Err(format!("Master {} has an invalid width.", master.name));
            }
            min = min.min(master.width);
            max = max.max(master.width);
        }
        let tag = *b"wdth";
        if !used_tags.insert(tag) {
            return Err("The width axis collides with another axis tag.".to_string());
        }
        let name_id = allocate_name_id(&mut next_name_id)?;
        used_names.push((name_id, "Width".to_string()));
        axes.push(VariableAxis {
            tag,
            min,
            default: default.width,
            max,
            name_id,
        });
    }
    for axis in &font.axes.custom {
        let tag = axis_tag_bytes(&axis.tag)?;
        if !used_tags.insert(tag) {
            return Err(format!(
                "Axis tag {} is used more than once.",
                String::from_utf8_lossy(&tag).trim()
            ));
        }
        let name = if axis.name.trim().is_empty() {
            String::from_utf8_lossy(&tag).trim().to_string()
        } else {
            axis.name.trim().to_string()
        };
        let name_id = allocate_name_id(&mut next_name_id)?;
        used_names.push((name_id, name.clone()));
        axes.push(VariableAxis {
            tag,
            min: axis.min,
            default: axis.default,
            max: axis.max,
            name_id,
        });
    }

    let mut instances = Vec::new();
    for instance in &font.instances {
        let mut coords = Vec::with_capacity(axes.len());
        let mut axis_index = 0usize;
        if font.axes.weight {
            coords.push(instance.weight);
            check_axis_value(&axes[axis_index], instance.weight, &instance.name)?;
            axis_index += 1;
        }
        if font.axes.width {
            coords.push(instance.width);
            check_axis_value(&axes[axis_index], instance.width, &instance.name)?;
            axis_index += 1;
        }
        for (custom_index, axis) in font.axes.custom.iter().enumerate() {
            let value = instance
                .axes
                .get(custom_index)
                .copied()
                .unwrap_or(axis.default);
            check_axis_value(&axes[axis_index], value, &instance.name)?;
            coords.push(value);
            axis_index += 1;
        }
        let name = if instance.name.trim().is_empty() {
            format!("Instance {}", instances.len() + 1)
        } else {
            instance.name.trim().to_string()
        };
        let name_id = allocate_name_id(&mut next_name_id)?;
        used_names.push((name_id, name.clone()));
        instances.push(VariableInstance {
            coords,
            name_id,
        });
    }

    let mut masters = Vec::new();
    let mut used_peaks: HashSet<Vec<i16>> = HashSet::new();
    for (index, master) in font.masters.iter().enumerate() {
        let mut coords = Vec::with_capacity(axes.len());
        let mut axis_index = 0usize;
        if font.axes.weight {
            coords.push(master.weight);
            check_axis_value(&axes[axis_index], master.weight, &master.name)?;
            axis_index += 1;
        }
        if font.axes.width {
            coords.push(master.width);
            check_axis_value(&axes[axis_index], master.width, &master.name)?;
            axis_index += 1;
        }
        for (custom_index, axis) in font.axes.custom.iter().enumerate() {
            let value = master
                .custom_axis_values
                .get(custom_index)
                .copied()
                .unwrap_or(axis.default);
            check_axis_value(&axes[axis_index], value, &master.name)?;
            coords.push(value);
            axis_index += 1;
        }
        let peak: Vec<i16> = axes
            .iter()
            .zip(&coords)
            .map(|(axis, value)| normalize_peak(*value, axis))
            .collect();
        if index == default_master {
            continue;
        }
        if peak.iter().all(|value| *value == 0) {
            return Err(format!(
                "Master {} sits at the default coordinates. Move it on at least one axis before variable export.",
                master.name
            ));
        }
        if !used_peaks.insert(peak.clone()) {
            return Err(format!(
                "Master {} has the same design-space position as another master. Move it on at least one axis.",
                master.name
            ));
        }
        masters.push(VariationMaster {
            index,
            peak,
        });
    }
    if masters.is_empty() {
        return Err("The design space has no variation masters.".to_string());
    }

    Ok(VariablePlan {
        axes,
        default_master,
        masters,
        instances,
        extra_names: used_names,
    })
}

fn default_master_index(font: &Font) -> Result<usize, String> {
    let mut candidates: Vec<usize> = (0..font.masters.len())
        .filter(|index| {
            let master = font.master_at(*index);
            font.axes.custom.iter().enumerate().all(|(axis, spec)| {
                let value = master
                    .custom_axis_values
                    .get(axis)
                    .copied()
                    .unwrap_or(spec.default);
                (value - spec.default).abs() <= 0.001
            })
        })
        .collect();
    if candidates.is_empty() {
        return Err(
            "No master sits at the default custom axis coordinates. Set one master to each axis default before variable export."
                .to_string(),
        );
    }
    candidates.sort_by(|a, b| {
        let a = font.master_at(*a);
        let b = font.master_at(*b);
        let score = |master: &crate::model::Master| {
            (master.weight - 400.0).abs() + (master.width - 100.0).abs() * 2.0
        };
        score(a).total_cmp(&score(b))
    });
    Ok(candidates[0])
}

fn allocate_name_id(next: &mut u16) -> Result<u16, String> {
    let id = *next;
    *next = next
        .checked_add(1)
        .ok_or_else(|| "The variable font needs too many name records.".to_string())?;
    Ok(id)
}

fn axis_tag_bytes(tag: &str) -> Result<[u8; 4], String> {
    let tag = tag.trim();
    if tag.is_empty() || tag.len() > 4 || !tag.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return Err(format!(
            "Invalid axis tag \"{}\": use one to four ASCII letters or digits.",
            tag
        ));
    }
    let mut bytes = [b' '; 4];
    bytes[..tag.len()].copy_from_slice(tag.as_bytes());
    Ok(bytes)
}

fn check_axis_value(axis: &VariableAxis, value: f64, label: &str) -> Result<(), String> {
    if !value.is_finite() || value < axis.min - 0.001 || value > axis.max + 0.001 {
        return Err(format!(
            "{} uses {:.3} outside the {} axis range {:.3}–{:.3}.",
            label,
            value,
            String::from_utf8_lossy(&axis.tag).trim(),
            axis.min,
            axis.max
        ));
    }
    Ok(())
}

fn normalize_peak(value: f64, axis: &VariableAxis) -> i16 {
    let normalized = if value < axis.default {
        if axis.default > axis.min {
            (value - axis.default) / (axis.default - axis.min)
        } else {
            0.0
        }
    } else if value > axis.default {
        if axis.max > axis.default {
            (value - axis.default) / (axis.max - axis.default)
        } else {
            0.0
        }
    } else {
        0.0
    };
    (normalized.clamp(-1.0, 1.0) * 16_384.0).round() as i16
}

fn fvar_table(plan: &VariablePlan) -> Result<Vec<u8>, String> {
    let axis_count = u16::try_from(plan.axes.len())
        .map_err(|_| "The font has too many variation axes.".to_string())?;
    let instance_count = u16::try_from(plan.instances.len())
        .map_err(|_| "The font has too many named instances.".to_string())?;
    let instance_size = 4u16
        .checked_add(
            axis_count
                .checked_mul(4)
                .ok_or_else(|| "The fvar instance record is too large.".to_string())?,
        )
        .ok_or_else(|| "The fvar instance record is too large.".to_string())?;
    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, 0);
    push_u16(&mut out, 16);
    push_u16(&mut out, 2);
    push_u16(&mut out, axis_count);
    push_u16(&mut out, 20);
    push_u16(&mut out, instance_count);
    push_u16(&mut out, instance_size);
    for axis in &plan.axes {
        out.extend_from_slice(&axis.tag);
        push_i32(&mut out, fixed(axis.min));
        push_i32(&mut out, fixed(axis.default));
        push_i32(&mut out, fixed(axis.max));
        push_u16(&mut out, 0);
        push_u16(&mut out, axis.name_id);
    }
    for instance in &plan.instances {
        push_u16(&mut out, instance.name_id);
        push_u16(&mut out, 0);
        for coordinate in &instance.coords {
            push_i32(&mut out, fixed(*coordinate));
        }
    }
    Ok(out)
}

fn fixed(value: f64) -> i32 {
    (value * 65_536.0)
        .round()
        .clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

type GlyphVariationTuples = Vec<(Vec<i16>, Vec<(i16, i16)>)>;

fn variation_glyph_tuples(
    font: &Font,
    default_glyphs: &[Glyph],
    plan: &VariablePlan,
    units_per_em: u16,
) -> Result<Vec<GlyphVariationTuples>, String> {
    let mut master_glyphs = Vec::with_capacity(plan.masters.len());
    for master in &plan.masters {
        let glyphs = collect_glyphs(font, master.index, units_per_em)?;
        if glyphs.len() != default_glyphs.len() {
            return Err(format!(
                "Master {} does not contain the same exported runes as the default master.",
                font.master_at(master.index).name
            ));
        }
        master_glyphs.push(glyphs);
    }

    let mut glyph_tuples = Vec::with_capacity(default_glyphs.len());
    for (glyph_index, base) in default_glyphs.iter().enumerate() {
        let mut tuples: GlyphVariationTuples = Vec::new();
        for (master_index, master) in plan.masters.iter().enumerate() {
            let other = &master_glyphs[master_index][glyph_index];
            ensure_compatible_outlines(base, other, &font.master_at(master.index).name)?;
            let deltas = glyph_deltas(base, other, &base.name)?;
            if deltas.iter().any(|(x, y)| *x != 0 || *y != 0) {
                tuples.push((master.peak.clone(), deltas));
            }
        }
        glyph_tuples.push(tuples);
    }
    Ok(glyph_tuples)
}

fn gvar_table(
    glyph_tuples: &[GlyphVariationTuples],
    plan: &VariablePlan,
) -> Result<Vec<u8>, String> {
    let glyph_data: Vec<Vec<u8>> = glyph_tuples
        .iter()
        .map(|tuples| glyph_variation_data(tuples))
        .collect::<Result<_, _>>()?;

    let glyph_count = u16::try_from(glyph_tuples.len())
        .map_err(|_| "The font has too many glyphs for gvar.".to_string())?;
    let mut data = Vec::new();
    let mut offsets = Vec::with_capacity(glyph_tuples.len() + 1);
    offsets.push(0u32);
    for glyph in &glyph_data {
        data.extend_from_slice(glyph);
        if data.len() % 2 != 0 {
            data.push(0);
        }
        let offset = u32::try_from(data.len())
            .map_err(|_| "The gvar data is too large.".to_string())?;
        offsets.push(offset);
    }
    let short_offsets = offsets
        .iter()
        .all(|offset| offset % 2 == 0 && offset / 2 <= u32::from(u16::MAX));
    let offset_array_length = (glyph_tuples.len() + 1)
        .checked_mul(if short_offsets { 2 } else { 4 })
        .ok_or_else(|| "The gvar offset array is too large.".to_string())?;
    let data_start = 20usize
        .checked_add(offset_array_length)
        .ok_or_else(|| "The gvar table is too large.".to_string())?;
    let data_start = u32::try_from(data_start)
        .map_err(|_| "The gvar table is too large.".to_string())?;
    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, 0);
    push_u16(
        &mut out,
        u16::try_from(plan.axes.len())
            .map_err(|_| "The font has too many variation axes.".to_string())?,
    );
    push_u16(&mut out, 0);
    push_u32(&mut out, 0);
    push_u16(&mut out, glyph_count);
    push_u16(&mut out, if short_offsets { 0 } else { 1 });
    push_u32(&mut out, data_start);
    for offset in offsets {
        if short_offsets {
            push_u16(&mut out, (offset / 2) as u16);
        } else {
            push_u32(&mut out, offset);
        }
    }
    out.extend_from_slice(&data);
    Ok(out)
}

fn hvar_table(
    glyph_tuples: &[GlyphVariationTuples],
    plan: &VariablePlan,
) -> Result<Vec<u8>, String> {
    let mut regions: Vec<Vec<i16>> = Vec::new();
    for master in &plan.masters {
        if !regions.contains(&master.peak) {
            regions.push(master.peak.clone());
        }
    }
    if regions.is_empty() {
        return Err("Variable metrics need at least one variation region.".to_string());
    }
    let axis_count = u16::try_from(plan.axes.len())
        .map_err(|_| "The font has too many variation axes.".to_string())?;
    let glyph_count = u16::try_from(glyph_tuples.len())
        .map_err(|_| "The font has too many glyphs for HVAR.".to_string())?;
    let region_count = u16::try_from(regions.len())
        .map_err(|_| "The font has too many variation regions.".to_string())?;
    if region_count > 0x7FFF {
        return Err("The font has too many variation regions for HVAR.".to_string());
    }

    let mut deltas = Vec::with_capacity(glyph_tuples.len() * regions.len());
    for tuples in glyph_tuples {
        for peak in &regions {
            let advance_delta = tuples
                .iter()
                .find(|(tuple_peak, _)| tuple_peak == peak)
                .map(|(_, glyph_deltas)| {
                    let phantom = glyph_deltas.len() - 4;
                    i32::from(glyph_deltas[phantom + 1].0) - i32::from(glyph_deltas[phantom].0)
                })
                .unwrap_or(0);
            deltas.push(i16::try_from(advance_delta).map_err(|_| {
                "A glyph has an advance variation outside the TrueType range.".to_string()
            })?);
        }
    }

    let region_list_offset = 12u32;
    let region_list_size = 4usize
        .checked_add(regions.len() * plan.axes.len() * 6)
        .ok_or_else(|| "The HVAR region list is too large.".to_string())?;
    let item_data_offset = u32::try_from(region_list_offset as usize + region_list_size)
        .map_err(|_| "The HVAR item variation data is too large.".to_string())?;

    let mut item_data = Vec::new();
    push_u16(&mut item_data, glyph_count);
    push_u16(&mut item_data, region_count);
    push_u16(&mut item_data, region_count);
    for region in 0..region_count {
        push_u16(&mut item_data, region);
    }
    for delta in deltas {
        push_i16(&mut item_data, delta);
    }

    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, 0);
    push_u32(&mut out, 20);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);

    push_u16(&mut out, 1);
    push_u32(&mut out, region_list_offset);
    push_u16(&mut out, 1);
    push_u32(&mut out, item_data_offset);
    push_u16(&mut out, axis_count);
    push_u16(&mut out, region_count);
    for peak in &regions {
        for value in peak {
            let (start, end) = if *value >= 0 { (0, *value) } else { (*value, 0) };
            push_i16(&mut out, start);
            push_i16(&mut out, *value);
            push_i16(&mut out, end);
        }
    }
    out.extend_from_slice(&item_data);
    Ok(out)
}

fn ensure_compatible_outlines(base: &Glyph, other: &Glyph, master: &str) -> Result<(), String> {
    if base.contours.len() != other.contours.len() {
        return Err(format!(
            "Master {} has an incompatible contour count for glyph {}.",
            master, base.name
        ));
    }
    for (base_contour, other_contour) in base.contours.iter().zip(&other.contours) {
        if base_contour.len() != other_contour.len()
            || base_contour
                .iter()
                .zip(other_contour)
                .any(|(a, b)| a.on_curve != b.on_curve)
        {
            return Err(format!(
                "Master {} has an incompatible outline for glyph {}. Keep the same nodes and on-curve flags across masters.",
                master, base.name
            ));
        }
    }
    Ok(())
}

fn glyph_deltas(base: &Glyph, other: &Glyph, name: &str) -> Result<Vec<(i16, i16)>, String> {
    let mut deltas = Vec::with_capacity(base.point_count() + 4);
    for (base_contour, other_contour) in base.contours.iter().zip(&other.contours) {
        for (a, b) in base_contour.iter().zip(other_contour) {
            deltas.push((delta_i16(b.x, a.x, name)?, delta_i16(b.y, a.y, name)?));
        }
    }
    deltas.push((
        delta_i32(i32::from(other.lsb), i32::from(base.lsb), name)?,
        0,
    ));
    deltas.push((
        delta_i32(
            i32::from(other.lsb) + i32::from(other.advance),
            i32::from(base.lsb) + i32::from(base.advance),
            name,
        )?,
        0,
    ));
    deltas.push((0, 0));
    deltas.push((0, 0));
    Ok(deltas)
}

fn delta_i16(value: i16, base: i16, name: &str) -> Result<i16, String> {
    delta_i32(i32::from(value), i32::from(base), name)
}

fn delta_i32(value: i32, base: i32, name: &str) -> Result<i16, String> {
    i16::try_from(value - base).map_err(|_| {
        format!("Glyph {name} has a variation delta outside the TrueType range.")
    })
}

fn glyph_variation_data(
    tuples: &[(Vec<i16>, Vec<(i16, i16)>)],
) -> Result<Vec<u8>, String> {
    if tuples.is_empty() {
        return Ok(Vec::new());
    }
    if tuples.len() > 0x0FFF {
        return Err("Too many variation tuples for one glyph.".to_string());
    }
    let mut headers = Vec::new();
    let mut payload = Vec::new();
    for (peak, deltas) in tuples {
        let mut serialized = Vec::new();
        serialized.extend_from_slice(&packed_point_numbers(deltas.len()));
        let xs: Vec<i16> = deltas.iter().map(|(x, _)| *x).collect();
        let ys: Vec<i16> = deltas.iter().map(|(_, y)| *y).collect();
        serialized.extend_from_slice(&packed_deltas(&xs));
        serialized.extend_from_slice(&packed_deltas(&ys));
        let size = u16::try_from(serialized.len())
            .map_err(|_| "A variation tuple is too large.".to_string())?;
        push_u16(&mut headers, size);
        push_u16(&mut headers, 0x8000 | 0x2000);
        for value in peak {
            push_i16(&mut headers, *value);
        }
        payload.extend_from_slice(&serialized);
    }
    let data_offset = 4usize
        .checked_add(headers.len())
        .ok_or_else(|| "A variation tuple is too large.".to_string())?;
    let data_offset = u16::try_from(data_offset)
        .map_err(|_| "A variation tuple is too large.".to_string())?;
    let mut out = Vec::with_capacity(4 + headers.len() + payload.len());
    push_u16(&mut out, tuples.len() as u16);
    push_u16(&mut out, data_offset);
    out.extend_from_slice(&headers);
    out.extend_from_slice(&payload);
    Ok(out)
}

fn packed_deltas(values: &[i16]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < values.len() {
        if values[index] == 0 {
            let mut count = 1usize;
            while count < 128 && index + count < values.len() && values[index + count] == 0 {
                count += 1;
            }
            out.push(0x80 | (count - 1) as u8);
            index += count;
            continue;
        }
        let mut count = 1usize;
        while count < 64 && index + count < values.len() && values[index + count] != 0 {
            count += 1;
        }
        out.push(0x40 | (count - 1) as u8);
        for value in &values[index..index + count] {
            push_i16(&mut out, *value);
        }
        index += count;
    }
    out
}

fn packed_point_numbers(count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    if count < 0x80 {
        out.push(count as u8);
    } else {
        out.push(((count >> 8) as u8) | 0x80);
        out.push((count & 0xFF) as u8);
    }
    let mut index = 0usize;
    let mut previous = 0usize;
    while index < count {
        let run = (count - index).min(128);
        out.push(0x00 | (run - 1) as u8);
        for point in index..index + run {
            out.push((point - previous) as u8);
            previous = point;
        }
        index += run;
    }
    out
}

fn name_table_with_extras(
    font: &Font,
    family: &str,
    style: &str,
    version: &str,
    extra: &[(u16, String)],
) -> Result<Vec<u8>, String> {
    let mut entries: Vec<(u16, String)> = Vec::new();
    if font.export_settings.include_metadata {
        if !font.copyright.trim().is_empty() {
            entries.push((0, font.copyright.trim().to_string()));
        }
        if !font.designer.trim().is_empty() {
            entries.push((9, font.designer.trim().to_string()));
        }
        if !font.license.trim().is_empty() {
            entries.push((13, font.license.trim().to_string()));
        }
    }
    entries.push((1, family.to_string()));
    entries.push((2, style.to_string()));
    entries.push((3, format!("Runes: {family} {style} {version}")));
    entries.push((
        4,
        if style == "Regular" {
            family.to_string()
        } else {
            format!("{family} {style}")
        },
    ));
    entries.push((5, format!("Version {version}")));
    entries.push((6, postscript_name(family, style)));
    if font.export_settings.include_metadata && !font.designer_url.trim().is_empty() {
        entries.push((11, font.designer_url.trim().to_string()));
    }
    for (id, value) in extra {
        entries.push((*id, value.clone()));
    }

    let mut records = Vec::new();
    let mut strings = Vec::new();
    let mut offset = 0u16;
    for (id, value) in &entries {
        let bytes: Vec<u8> = value
            .encode_utf16()
            .flat_map(|unit| unit.to_be_bytes())
            .collect();
        let length = u16::try_from(bytes.len()).map_err(|_| "A name-table string is too long.")?;
        records.push((*id, length, offset));
        strings.extend_from_slice(&bytes);
        offset = offset
            .checked_add(length)
            .ok_or_else(|| "The name table is too large.".to_string())?;
    }
    let mut out = Vec::new();
    push_u16(&mut out, 0);
    push_u16(&mut out, records.len() as u16);
    push_u16(&mut out, (6 + records.len() * 12) as u16);
    for (id, length, string_offset) in records {
        push_u16(&mut out, 3);
        push_u16(&mut out, 1);
        push_u16(&mut out, 0x0409);
        push_u16(&mut out, id);
        push_u16(&mut out, length);
        push_u16(&mut out, string_offset);
    }
    out.extend_from_slice(&strings);
    Ok(out)
}

fn postscript_name(family: &str, style: &str) -> String {
    let mut name: String = format!("{family}{style}")
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
        .collect();
    if name.is_empty() {
        name.push_str("Runes");
    }
    name.truncate(63);
    name
}

fn os2_table(
    font: &Font,
    master_index: usize,
    units_per_em: u16,
    advance_max: u16,
    bbox: (i16, i16, i16, i16),
    style: &str,
    cmap: &BTreeMap<u32, u16>,
) -> Vec<u8> {
    let master = font.master_at(master_index);
    let mut out = Vec::with_capacity(96);
    push_u16(&mut out, 4);
    push_i16(&mut out, advance_max as i16);
    push_u16(&mut out, master.weight.round().clamp(1.0, 1000.0) as u16);
    push_u16(&mut out, width_class(master.width));
    push_u16(&mut out, 0);
    for value in [650i16, 600, 0, 75, 650, 600, 0, 350, 50, 250] {
        push_i16(&mut out, value);
    }
    push_i16(&mut out, 0);
    out.extend_from_slice(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    push_u32(&mut out, 0);
    out.extend_from_slice(b"RNES");
    let lower = style.to_ascii_lowercase();
    let italic = lower.contains("italic") || lower.contains("oblique");
    let bold = lower.contains("bold") || master.weight >= 700.0;
    let mut selection = 0u16;
    if italic {
        selection |= 1;
    }
    if bold {
        selection |= 0x20;
    }
    if !italic && !bold {
        selection |= 0x40;
    }
    push_u16(&mut out, selection);
    let (first, last) = if cmap.is_empty() {
        (0u16, 0xFFFFu16)
    } else {
        (
            cmap.keys().next().copied().unwrap_or(0).min(0xFFFF) as u16,
            cmap.keys().next_back().copied().unwrap_or(0).min(0xFFFF) as u16,
        )
    };
    push_u16(&mut out, first);
    push_u16(&mut out, last);
    let ascender = master
        .ascender
        .round()
        .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    let descender = master
        .descender
        .round()
        .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    push_i16(&mut out, ascender);
    push_i16(&mut out, descender);
    push_i16(&mut out, 0);
    push_u16(&mut out, ascender.max(bbox.3).max(0) as u16);
    push_u16(&mut out, (-descender).max(-bbox.1).max(0) as u16);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    push_i16(&mut out, master.x_height.round() as i16);
    push_i16(&mut out, master.cap_height.round() as i16);
    push_u16(&mut out, 0);
    push_u16(&mut out, 32);
    push_u16(&mut out, 1);
    let _ = units_per_em;
    out
}

fn width_class(width: f64) -> u16 {
    const BREAKS: [f64; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
    let mut best = 5usize;
    let mut distance = f64::INFINITY;
    for (index, value) in BREAKS.iter().enumerate() {
        let current = (width - value).abs();
        if current < distance {
            distance = current;
            best = index;
        }
    }
    (best + 1) as u16
}

fn post_table(italic_angle: f64) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    push_u32(&mut out, 0x0003_0000);
    push_i32(&mut out, ((italic_angle as f64).round() * 65_536.0) as i32);
    push_i16(&mut out, -100);
    push_i16(&mut out, 50);
    push_u32(&mut out, 0);
    for _ in 0..4 {
        push_u32(&mut out, 0);
    }
    out
}

fn assemble_font(tables: Vec<([u8; 4], Vec<u8>)>) -> Result<Vec<u8>, String> {
    let count = tables.len();
    let mut offset = HEADER_SIZE + count * TABLE_RECORD_SIZE;
    let mut entries = Vec::with_capacity(count);
    for (tag, data) in &tables {
        while offset % 4 != 0 {
            offset += 1;
        }
        entries.push((*tag, checksum(data), offset, data.len()));
        offset += data.len();
    }
    while offset % 4 != 0 {
        offset += 1;
    }
    let mut out = Vec::with_capacity(offset);
    push_u32(&mut out, 0x0001_0000);
    push_u16(&mut out, count as u16);
    let mut power = 1usize;
    let mut selector = 0usize;
    while power * 2 <= count {
        power *= 2;
        selector += 1;
    }
    push_u16(&mut out, (power * 16) as u16);
    push_u16(&mut out, selector as u16);
    push_u16(&mut out, ((count - power) * 16) as u16);
    for (tag, sum, table_offset, length) in &entries {
        out.extend_from_slice(tag);
        push_u32(&mut out, *sum);
        push_u32(&mut out, *table_offset as u32);
        push_u32(&mut out, *length as u32);
    }
    for ((_, data), (_, _, table_offset, _)) in tables.iter().zip(&entries) {
        while out.len() < *table_offset {
            out.push(0);
        }
        out.extend_from_slice(data);
    }
    while out.len() < offset {
        out.push(0);
    }
    let sum = checksum(&out);
    let adjustment = CHECKSUM_MAGIC.wrapping_sub(sum);
    if let Some((_, _, head_offset, _)) = entries.iter().find(|(tag, _, _, _)| tag == b"head") {
        let at = *head_offset + 8;
        if at + 4 <= out.len() {
            out[at..at + 4].copy_from_slice(&adjustment.to_be_bytes());
        }
    }
    Ok(out)
}

fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.chunks(4) {
        let mut bytes = [0u8; 4];
        bytes[..chunk.len()].copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(bytes));
    }
    sum
}

/// Human-readable result of compiling the project's OpenType feature code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureReport {
    pub features: usize,
    pub single_substitutions: usize,
    pub ligatures: usize,
    pub tags: Vec<String>,
}

/// Validates the feature code without building a font. The Font Info dialog
/// uses this for its live status line.
pub fn feature_report(font: &Font) -> Result<FeatureReport, String> {
    let units_per_em = font.units_per_em.round().clamp(16.0, 16_384.0) as u16;
    let glyphs = collect_glyphs(font, 0, units_per_em)?;
    let names = feature_names(&glyphs);
    let compiled = compile_features(font, &names)?;
    Ok(FeatureReport {
        features: compiled.len(),
        single_substitutions: compiled.iter().map(|f| f.singles.len()).sum(),
        ligatures: compiled.iter().map(|f| f.ligatures.len()).sum(),
        tags: compiled.iter().map(|f| f.tag_string()).collect(),
    })
}

#[derive(Clone, Debug, Default)]
struct FeatureRules {
    tag: [u8; 4],
    singles: Vec<(u16, u16)>,
    ligatures: Vec<(Vec<u16>, u16)>,
}

impl FeatureRules {
    fn tag_string(&self) -> String {
        String::from_utf8_lossy(&self.tag).trim_end().to_string()
    }
}

fn feature_names(glyphs: &[Glyph]) -> BTreeMap<&str, u16> {
    glyphs
        .iter()
        .enumerate()
        .map(|(index, glyph)| (glyph.name.as_str(), index as u16))
        .collect()
}

fn compile_features(
    font: &Font,
    names: &BTreeMap<&str, u16>,
) -> Result<Vec<FeatureRules>, String> {
    if font.features.is_empty() {
        return Ok(Vec::new());
    }
    let mut compiled: Vec<FeatureRules> = Vec::new();
    for feature in &font.features {
        if !feature.is_valid_tag() {
            return Err(format!(
                "Feature tag \"{}\" must be one to four ASCII letters or digits.",
                feature.tag.trim()
            ));
        }
        let tag = feature_tag_bytes(&feature.tag)?;
        let mut rules = FeatureRules {
            tag,
            ..FeatureRules::default()
        };
        let mut tokens = tokenize_feature_code(&feature.code)?;
        // Early projects stored bare `sub` rules without a feature block. Use
        // the feature record's tag as the wrapper so those documents keep
        // exporting unchanged.
        if !tokens.iter().any(|token| token == "feature") && !tokens.is_empty() {
            let tag = feature.tag.trim().to_string();
            tokens.insert(0, tag.clone());
            tokens.insert(0, "feature".to_string());
            tokens.insert(2, "{".to_string());
            tokens.push("}".to_string());
            tokens.push(tag);
            tokens.push(";".to_string());
        }
        parse_feature_tokens(&tokens, names, &mut rules)?;
        if let Some(existing) = compiled.iter_mut().find(|item| item.tag == tag) {
            existing.singles.extend(rules.singles);
            existing.ligatures.extend(rules.ligatures);
        } else {
            compiled.push(rules);
        }
    }
    compiled.retain(|feature| !feature.singles.is_empty() || !feature.ligatures.is_empty());
    compiled.sort_by_key(|feature| feature.tag);
    Ok(compiled)
}

fn feature_tag_bytes(tag: &str) -> Result<[u8; 4], String> {
    let tag = tag.trim();
    if !(1..=4).contains(&tag.len()) || !tag.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!("Invalid feature tag \"{tag}\"."));
    }
    let mut bytes = [b' '; 4];
    bytes[..tag.len()].copy_from_slice(tag.as_bytes());
    Ok(bytes)
}

fn tokenize_feature_code(code: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    for line in code.lines() {
        let line = line.split('#').next().unwrap_or("");
        for ch in line.chars() {
            if ch == '{' || ch == '}' || ch == ';' {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
                tokens.push(ch.to_string());
            } else if ch.is_whitespace() {
                if !word.is_empty() {
                    tokens.push(std::mem::take(&mut word));
                }
            } else {
                word.push(ch);
            }
        }
        if !word.is_empty() {
            tokens.push(std::mem::take(&mut word));
        }
    }
    Ok(tokens)
}

fn parse_feature_tokens(
    tokens: &[String],
    names: &BTreeMap<&str, u16>,
    rules: &mut FeatureRules,
) -> Result<(), String> {
    let mut index = 0usize;
    while index < tokens.len() {
        match tokens[index].as_str() {
            "feature" => {
                if index + 2 >= tokens.len() || tokens[index + 2] != "{" {
                    return Err("Expected \"feature tag {\".".to_string());
                }
                let block_tag = tokens[index + 1].clone();
                index += 3;
                while index < tokens.len() && tokens[index] != "}" {
                    if tokens[index] != "sub" {
                        return Err(format!(
                            "Unsupported feature statement \"{}\". This exporter supports sub rules.",
                            tokens[index]
                        ));
                    }
                    index += 1;
                    let start = index;
                    while index < tokens.len() && tokens[index] != "by" {
                        index += 1;
                    }
                    if index == start || index >= tokens.len() {
                        return Err("A sub rule needs glyph names before and after \"by\".".into());
                    }
                    let left: Vec<u16> = tokens[start..index]
                        .iter()
                        .map(|name| glyph_id(name, names))
                        .collect::<Result<_, _>>()?;
                    index += 1;
                    let target_start = index;
                    while index < tokens.len() && tokens[index] != ";" {
                        index += 1;
                    }
                    if index == target_start || index >= tokens.len() {
                        return Err("A sub rule must end with a semicolon.".to_string());
                    }
                    let right: Vec<u16> = tokens[target_start..index]
                        .iter()
                        .map(|name| glyph_id(name, names))
                        .collect::<Result<_, _>>()?;
                    index += 1;
                    if left.len() == 1 && right.len() == 1 {
                        if rules.singles.iter().any(|(from, _)| *from == left[0]) {
                            return Err(format!(
                                "Glyph {} is substituted twice in feature {}.",
                                tokens[start],
                                rules.tag_string()
                            ));
                        }
                        rules.singles.push((left[0], right[0]));
                    } else if left.len() >= 2 && right.len() == 1 {
                        rules.ligatures.push((left, right[0]));
                    } else {
                        return Err(
                            "Only single substitutions and ligatures are supported in sub rules."
                                .to_string(),
                        );
                    }
                }
                if index >= tokens.len() {
                    return Err("A feature block is missing its closing brace.".to_string());
                }
                index += 1;
                // The closing tag after `}` is optional.
                if index < tokens.len() && tokens[index] == block_tag {
                    index += 1;
                }
                if index < tokens.len() && tokens[index] == ";" {
                    index += 1;
                }
            }
            "languagesystem" => {
                while index < tokens.len() && tokens[index] != ";" {
                    index += 1;
                }
                index += 1;
            }
            other => {
                return Err(format!(
                    "Unexpected feature code \"{other}\". Wrap rules in feature blocks."
                ));
            }
        }
    }
    Ok(())
}

fn glyph_id(name: &str, names: &BTreeMap<&str, u16>) -> Result<u16, String> {
    names
        .get(name)
        .copied()
        .ok_or_else(|| format!("Unknown glyph \"{name}\" in feature code."))
}

fn gsub_table(font: &Font, glyphs: &[Glyph]) -> Result<Option<Vec<u8>>, String> {
    let names = feature_names(glyphs);
    let features = compile_features(font, &names)?;
    if features.is_empty() {
        return Ok(None);
    }
    let mut lookups: Vec<Vec<u8>> = Vec::new();
    let mut feature_lookups: Vec<Vec<u16>> = Vec::new();
    for feature in &features {
        let mut indices = Vec::new();
        if !feature.singles.is_empty() {
            indices.push(lookups.len() as u16);
            lookups.push(lookup_table(1, single_subst_table(&feature.singles)?));
        }
        if !feature.ligatures.is_empty() {
            indices.push(lookups.len() as u16);
            lookups.push(lookup_table(4, ligature_subst_table(&feature.ligatures)?));
        }
        feature_lookups.push(indices);
    }

    let mut script = Vec::new();
    push_u16(&mut script, 0); // lookupOrder
    push_u16(&mut script, 0xFFFF);
    push_u16(&mut script, features.len() as u16);
    for index in 0..features.len() {
        push_u16(&mut script, index as u16);
    }
    let mut script_table = Vec::new();
    push_u16(&mut script_table, 4);
    push_u16(&mut script_table, 0);
    script_table.extend_from_slice(&script);
    let mut script_list = Vec::new();
    push_u16(&mut script_list, 1);
    script_list.extend_from_slice(b"DFLT");
    push_u16(&mut script_list, 8);
    script_list.extend_from_slice(&script_table);

    let mut feature_tables = Vec::new();
    for indices in &feature_lookups {
        let mut table = Vec::new();
        push_u16(&mut table, 0);
        push_u16(&mut table, indices.len() as u16);
        for index in indices {
            push_u16(&mut table, *index);
        }
        feature_tables.push(table);
    }
    let mut feature_list = Vec::new();
    push_u16(&mut feature_list, features.len() as u16);
    let mut offset = 2 + features.len() * 6;
    for (feature, table) in features.iter().zip(&feature_tables) {
        feature_list.extend_from_slice(&feature.tag);
        push_u16(&mut feature_list, offset as u16);
        offset += table.len();
    }
    for table in feature_tables {
        feature_list.extend_from_slice(&table);
    }

    let mut lookup_list = Vec::new();
    push_u16(&mut lookup_list, lookups.len() as u16);
    let mut lookup_offset = 2 + lookups.len() * 2;
    for lookup in &lookups {
        push_u16(&mut lookup_list, lookup_offset as u16);
        lookup_offset += lookup.len();
    }
    for lookup in &lookups {
        lookup_list.extend_from_slice(lookup);
    }

    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, 0);
    let script_offset = 10usize;
    let feature_offset = script_offset + script_list.len();
    let lookup_offset = feature_offset + feature_list.len();
    push_u16(&mut out, script_offset as u16);
    push_u16(&mut out, feature_offset as u16);
    push_u16(&mut out, lookup_offset as u16);
    out.extend_from_slice(&script_list);
    out.extend_from_slice(&feature_list);
    out.extend_from_slice(&lookup_list);
    Ok(Some(out))
}

fn lookup_table(kind: u16, subtable: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    push_u16(&mut out, kind);
    push_u16(&mut out, 0);
    push_u16(&mut out, 1);
    push_u16(&mut out, 8);
    out.extend_from_slice(&subtable);
    out
}

fn coverage_table(glyphs: &[u16]) -> Vec<u8> {
    let mut sorted = glyphs.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, sorted.len() as u16);
    for glyph in sorted {
        push_u16(&mut out, glyph);
    }
    out
}

fn single_subst_table(pairs: &[(u16, u16)]) -> Result<Vec<u8>, String> {
    let mut pairs = pairs.to_vec();
    pairs.sort_unstable();
    pairs.dedup();
    let coverage = coverage_table(&pairs.iter().map(|(from, _)| *from).collect::<Vec<_>>());
    let mut out = Vec::new();
    push_u16(&mut out, 2);
    push_u16(&mut out, (6 + pairs.len() * 2) as u16);
    push_u16(&mut out, pairs.len() as u16);
    for (_, to) in &pairs {
        push_u16(&mut out, *to);
    }
    out.extend_from_slice(&coverage);
    Ok(out)
}

fn ligature_subst_table(rules: &[(Vec<u16>, u16)]) -> Result<Vec<u8>, String> {
    let mut groups: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
    for (components, ligature) in rules {
        if components.len() < 2 {
            continue;
        }
        groups
            .entry(components[0])
            .or_default()
            .push((components[1..].to_vec(), *ligature));
    }
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let coverage = coverage_table(&groups.keys().copied().collect::<Vec<_>>());
    let header = 6 + groups.len() * 2;
    let coverage_offset = header;
    let mut set_data = Vec::new();
    for (_, ligatures) in &groups {
        let mut set = Vec::new();
        push_u16(&mut set, ligatures.len() as u16);
        let mut ligature_offset = 2 + ligatures.len() * 2;
        for (components, ligature) in ligatures {
            push_u16(&mut set, ligature_offset as u16);
            ligature_offset += 4 + components.len() * 2;
            push_u16(&mut set, *ligature);
            push_u16(&mut set, (components.len() + 1) as u16);
            for component in components {
                push_u16(&mut set, *component);
            }
        }
        set_data.push(set);
    }
    let sets_start = coverage_offset + coverage.len();
    let mut out = Vec::new();
    push_u16(&mut out, 1);
    push_u16(&mut out, coverage_offset as u16);
    push_u16(&mut out, groups.len() as u16);
    let mut offset = sets_start;
    for set in &set_data {
        push_u16(&mut out, offset as u16);
        offset += set.len();
    }
    out.extend_from_slice(&coverage);
    for set in set_data {
        out.extend_from_slice(&set);
    }
    Ok(out)
}

fn hex_rgb(color: &str) -> Option<[u8; 3]> {
    if color.len() != 7 || !color.starts_with('#') {
        return None;
    }
    Some([
        u8::from_str_radix(&color[1..3], 16).ok()?,
        u8::from_str_radix(&color[3..5], 16).ok()?,
        u8::from_str_radix(&color[5..7], 16).ok()?,
    ])
}

fn colr_table(glyphs: &[Glyph]) -> Option<(Vec<u8>, Vec<u8>)> {
    let ids: BTreeMap<&str, u16> = glyphs
        .iter()
        .enumerate()
        .map(|(index, glyph)| (glyph.name.as_str(), index as u16))
        .collect();
    let mut records: Vec<(u16, u16, [u8; 3])> = glyphs
        .iter()
        .filter_map(|glyph| {
            let base = glyph.color_base.as_deref()?;
            Some((
                *ids.get(base)?,
                *ids.get(glyph.name.as_str())?,
                glyph.color?,
            ))
        })
        .collect();
    if records.is_empty() {
        return None;
    }
    records.sort_by_key(|record| record.0);
    let mut colors: Vec<[u8; 3]> = Vec::new();
    let mut color_indexes: BTreeMap<[u8; 3], u16> = BTreeMap::new();
    let mut layers = Vec::new();
    let mut bases = Vec::new();
    let mut index = 0usize;
    while index < records.len() {
        let base = records[index].0;
        let mut count = 0usize;
        while index < records.len() && records[index].0 == base {
            let color = records[index].2;
            let palette = *color_indexes.entry(color).or_insert_with(|| {
                colors.push(color);
                (colors.len() - 1) as u16
            });
            layers.push((records[index].1, palette));
            count += 1;
            index += 1;
        }
        bases.push((base, (layers.len() - count) as u16, count as u16));
    }
    let base_offset = 14u32;
    let layer_offset = base_offset + (bases.len() as u32) * 6;
    let mut out = Vec::new();
    push_u16(&mut out, 0);
    push_u16(&mut out, bases.len() as u16);
    push_u32(&mut out, base_offset);
    push_u32(&mut out, layer_offset);
    push_u16(&mut out, layers.len() as u16);
    for (glyph, first, count) in bases {
        push_u16(&mut out, glyph);
        push_u16(&mut out, first);
        push_u16(&mut out, count);
    }
    for (glyph, palette) in layers {
        push_u16(&mut out, glyph);
        push_u16(&mut out, palette);
    }
    Some((out, cpal_table(&colors)))
}

fn cpal_table(colors: &[[u8; 3]]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u16(&mut out, 0);
    push_u16(&mut out, colors.len() as u16);
    push_u16(&mut out, 1);
    push_u16(&mut out, colors.len() as u16);
    push_u32(&mut out, 14);
    push_u16(&mut out, 0);
    for &[r, g, b] in colors {
        out.push(b);
        out.push(g);
        out.push(r);
        out.push(255);
    }
    out
}

fn seconds_since_1904() -> u64 {
    const OFFSET: u64 = 2_082_844_800;
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs().saturating_add(OFFSET))
        .unwrap_or(OFFSET)
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn push_i16(out: &mut Vec<u8>, value: i16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn push_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn push_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;
    use crate::model::{FontFeature, LayerKind};

    fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> &'a [u8] {
        let count = u16::from_be_bytes([font[4], font[5]]) as usize;
        for index in 0..count {
            let at = HEADER_SIZE + index * TABLE_RECORD_SIZE;
            if &font[at..at + 4] == tag {
                let offset = u32::from_be_bytes(font[at + 8..at + 12].try_into().unwrap()) as usize;
                let length =
                    u32::from_be_bytes(font[at + 12..at + 16].try_into().unwrap()) as usize;
                return &font[offset..offset + length];
            }
        }
        panic!("missing table {:?}", std::str::from_utf8(tag));
    }

    fn u16_at(data: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([data[at], data[at + 1]])
    }

    fn u32_at(data: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    }

    fn skip_packed_points(data: &[u8], cursor: &mut usize) -> usize {
        let first = data[*cursor];
        *cursor += 1;
        let count = if first & 0x80 != 0 {
            let high = (first & 0x7f) as usize;
            let low = data[*cursor] as usize;
            *cursor += 1;
            high << 8 | low
        } else {
            first as usize
        };
        let mut seen = 0usize;
        while seen < count {
            let header = data[*cursor];
            *cursor += 1;
            let run = (header & 0x7f) as usize + 1;
            *cursor += if header & 0x80 != 0 { run * 2 } else { run };
            seen += run;
        }
        count
    }

    fn variable_demo_font() -> Font {
        let mut font = build_demo_font();
        let axis = font.add_custom_axis();
        font.axes.custom[axis].tag = "opsz".to_string();
        font.axes.custom[axis].name = "Optical size".to_string();
        font.axes.custom[axis].min = 0.0;
        font.axes.custom[axis].default = 0.0;
        font.axes.custom[axis].max = 1.0;
        let bold = font.duplicate_master(0).expect("second master");
        font.masters[bold].name = "Bold".to_string();
        font.masters[bold].weight = 700.0;
        font.masters[bold].width = 125.0;
        font.masters[bold].custom_axis_values[axis] = 1.0;
        if let Some(rune) = font.runes.iter_mut().find(|rune| rune.name == "A") {
            if let Some(layer) = rune.layers.iter_mut().find(|layer| layer.master == bold) {
                if let Some(Shape::Path { path }) = layer.shapes.first_mut() {
                    if let Some(node) = path.nodes.first_mut() {
                        node.pos.x += 120.0;
                    }
                }
            }
        }
        font.normalize_variable_space();
        let instance = font.add_instance();
        font.instances[instance].name = "Bold".to_string();
        font.instances[instance].weight = 700.0;
        font.instances[instance].width = 125.0;
        font.instances[instance].axes[axis] = 1.0;
        font
    }

    fn decode_packed_deltas(data: &[u8], cursor: &mut usize, count: usize) -> Vec<i16> {
        let mut values = Vec::with_capacity(count);
        while values.len() < count {
            let control = *data.get(*cursor).expect("delta control") as usize;
            *cursor += 1;
            if control & 0x80 != 0 {
                let count = (control & 0x7f) + 1;
                values.extend(std::iter::repeat(0).take(count));
            } else if control & 0x40 != 0 {
                let run = (control & 0x3f) + 1;
                for _ in 0..run {
                    let at = *cursor;
                    values.push(i16::from_be_bytes([data[at], data[at + 1]]));
                    *cursor += 2;
                }
            } else {
                let run = (control & 0x3f) + 1;
                for _ in 0..run {
                    let value = *data.get(*cursor).expect("delta byte") as i8;
                    *cursor += 1;
                    values.push(i16::from(value));
                }
            }
        }
        values
    }

    fn cmap_glyph(cmap: &[u8], wanted: u16) -> Option<u16> {
        let count = u16_at(cmap, 2) as usize;
        let mut subtable = None;
        for index in 0..count {
            let at = 4 + index * 8;
            let platform = u16_at(cmap, at);
            let encoding = u16_at(cmap, at + 2);
            if platform == 3 && encoding == 1 {
                subtable = Some(u32_at(cmap, at + 4) as usize);
            }
        }
        let at = subtable?;
        let seg_count = u16_at(cmap, at + 6) as usize / 2;
        let end_at = at + 14;
        let start_at = end_at + seg_count * 2 + 2;
        let delta_at = start_at + seg_count * 2;
        let range_at = delta_at + seg_count * 2;
        for index in 0..seg_count {
            let start = u16_at(cmap, start_at + index * 2);
            let end = u16_at(cmap, end_at + index * 2);
            if (start..=end).contains(&wanted) {
                let delta = u16_at(cmap, delta_at + index * 2);
                let range_offset = u16_at(cmap, range_at + index * 2);
                if range_offset == 0 {
                    return Some(wanted.wrapping_add(delta));
                }
            }
        }
        None
    }

    fn glyph_id(font: &[u8], codepoint: u16) -> u16 {
        cmap_glyph(table(font, b"cmap"), codepoint).expect("encoded glyph")
    }

    fn glyph_instruction_len(font: &[u8], gid: u16) -> usize {
        let loca = table(font, b"loca");
        let glyf = table(font, b"glyf");
        let at = gid as usize * 4;
        let start = u32_at(loca, at) as usize;
        let data = &glyf[start..];
        let contours = i16::from_be_bytes([data[0], data[1]]);
        assert!(contours > 0, "simple glyph expected");
        let at = 10 + contours as usize * 2;
        u16_at(data, at) as usize
    }

    #[test]
    fn advanced_export_writes_gsub_hints_and_color_tables() {
        let mut font = build_demo_font();
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: "feature liga { sub H I by A; sub H by I; } liga;".to_string(),
        });
        let h = font.runes.iter().find(|r| r.name == "H").unwrap().id;
        let h_layer = font
            .runes
            .iter()
            .find(|r| r.id == h)
            .unwrap()
            .master_layer(0)
            .unwrap()
            .id;
        font.runes
            .iter_mut()
            .find(|r| r.id == h)
            .unwrap()
            .layers
            .iter_mut()
            .find(|layer| layer.id == h_layer)
            .unwrap()
            .hints
            .push(Hint::new(HintAxis::Vertical, 50.0, 82.0));

        let a = font.runes.iter().find(|r| r.name == "A").unwrap().id;
        font.runes
            .iter_mut()
            .find(|r| r.id == a)
            .unwrap()
            .color = crate::model::RuneColor::Red;
        let layer_id = font.take_id();
        let mut color_layer = font
            .runes
            .iter()
            .find(|r| r.id == a)
            .unwrap()
            .master_layer(0)
            .unwrap()
            .clone();
        color_layer.id = layer_id;
        color_layer.kind = LayerKind::Color;
        color_layer.color = Some("#1ab84e".to_string());
        font.runes
            .iter_mut()
            .find(|r| r.id == a)
            .unwrap()
            .layers
            .push(color_layer);

        let bytes = build_ttf(&font, 0).expect("advanced font");
        let gsub = table(&bytes, b"GSUB");
        assert_eq!(u16_at(gsub, 0), 1);
        let feature_list = &gsub[u16_at(gsub, 6) as usize..];
        assert_eq!(u16_at(feature_list, 0), 1);
        assert_eq!(&feature_list[2..6], b"liga");
        let lookup_list = &gsub[u16_at(gsub, 8) as usize..];
        assert_eq!(u16_at(lookup_list, 0), 2, "single and ligature lookup");

        let h_gid = glyph_id(&bytes, 0x48);
        assert_eq!(glyph_instruction_len(&bytes, h_gid), 8);
        assert!(u16_at(table(&bytes, b"maxp"), 26) >= 8);

        let colr = table(&bytes, b"COLR");
        assert_eq!(u16_at(colr, 0), 0);
        assert_eq!(u16_at(colr, 2), 1, "one base glyph");
        let cpal = table(&bytes, b"CPAL");
        assert_eq!(u16_at(cpal, 2), 2, "rune tint plus color layer");
        assert_eq!(cpal[17], 255, "CPAL colors must be opaque");
    }

    fn masked_test_font(with_mask_shape: bool) -> (Font, u64) {
        let mut font = Font::new("Mask Test");
        let rune_id = font.take_id();
        let mut rune = crate::model::Rune::new(rune_id, "A", Some(0x41));
        let layer_id = font.take_id();
        let mut layer = Layer::new_master(layer_id, "Regular", 0, 600.0);
        layer.shapes.push(Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 400.0, 400.0),
        });
        rune.layers.push(layer);
        let mask_id = font.take_id();
        let mut mask = Layer::new_master(mask_id, "Mask", 0, 600.0);
        mask.mask = true;
        if with_mask_shape {
            mask.shapes.push(Shape::Path {
                path: RPath::rectangle(100.0, 100.0, 100.0, 100.0),
            });
        }
        rune.layers.push(mask);
        font.runes.push(rune);
        (font, rune_id)
    }

    fn outline_bbox(bytes: &[u8], codepoint: char) -> Option<(f32, f32, f32, f32)> {
        use ttf_parser::{Face, OutlineBuilder};
        struct Bounds(Option<(f32, f32, f32, f32)>);
        impl OutlineBuilder for Bounds {
            fn move_to(&mut self, x: f32, y: f32) {
                self.include(x, y);
            }
            fn line_to(&mut self, x: f32, y: f32) {
                self.include(x, y);
            }
            fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
                self.include(x, y);
            }
            fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
                self.include(x, y);
            }
            fn close(&mut self) {}
        }
        impl Bounds {
            fn include(&mut self, x: f32, y: f32) {
                self.0 = Some(match self.0 {
                    None => (x, y, x, y),
                    Some((min_x, min_y, max_x, max_y)) => (
                        min_x.min(x),
                        min_y.min(y),
                        max_x.max(x),
                        max_y.max(y),
                    ),
                });
            }
        }
        let face = Face::parse(bytes, 0).ok()?;
        let gid = face.glyph_index(codepoint)?;
        let mut bounds = Bounds(None);
        // CFF outlines are emitted through the builder but return no glyf bbox.
        let _ = face.outline_glyph(gid, &mut bounds);
        bounds.0
    }

    #[test]
    fn masked_exports_clip_outlines_and_empty_masks_hide_layers() {
        let (font, rune_id) = masked_test_font(true);
        let rune = font.runes.iter().find(|rune| rune.id == rune_id).unwrap();
        let paths = crate::opentype::resolved_rune_paths(&font, rune, 0);
        let bbox = paths
            .iter()
            .filter_map(RPath::bbox)
            .fold(None, |acc: Option<(P, P)>, (min, max)| {
            Some(match acc {
                None => (min, max),
                Some((amin, amax)) => (
                    P::new(amin.x.min(min.x), amin.y.min(min.y)),
                    P::new(amax.x.max(max.x), amax.y.max(max.y)),
                ),
            })
        });
        let (min, max) = bbox.unwrap();
        assert!((min.x - 100.0).abs() < 0.1 && (min.y - 100.0).abs() < 0.1, "{min:?}");
        assert!((max.x - 200.0).abs() < 0.1 && (max.y - 200.0).abs() < 0.1, "{max:?}");

        let ttf = build_ttf(&font, 0).unwrap();
        let bbox = outline_bbox(&ttf, 'A').unwrap();
        assert!((bbox.0 - 100.0).abs() < 1.0 && (bbox.2 - 200.0).abs() < 1.0, "{bbox:?}");
        let otf = build_otf(&font, 0).unwrap();
        let bbox = outline_bbox(&otf, 'A').unwrap();
        assert!((bbox.0 - 100.0).abs() < 1.0 && (bbox.2 - 200.0).abs() < 1.0, "{bbox:?}");

        let (font, _) = masked_test_font(false);
        assert!(crate::opentype::resolved_rune_paths(
            &font,
            font.rune_by_name("A").unwrap(),
            0
        )
        .is_empty());
        assert!(outline_bbox(&build_ttf(&font, 0).unwrap(), 'A').is_none());
        assert!(outline_bbox(&build_otf(&font, 0).unwrap(), 'A').is_none());
    }

    #[test]
    fn cff_export_has_charstrings_and_preserves_unicode() {
        let font = build_demo_font();
        let bytes = build_otf(&font, 0).unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).expect("OTF parses");
        assert!(face.tables().cff.is_some(), "CFF table missing");
        assert!(face.tables().glyf.is_none(), "OTF must not contain glyf");
        assert!(face.glyph_index('A').is_some());
        let bbox = outline_bbox(&bytes, 'A').expect("CFF outline");
        assert!((bbox.0 - 100.0).abs() < 1.0, "{bbox:?}");
        assert!((bbox.1 - 0.0).abs() < 1.0, "{bbox:?}");
        assert!((bbox.2 - 480.0).abs() < 1.0, "{bbox:?}");
        assert!((bbox.3 - 700.0).abs() < 1.0, "{bbox:?}");
        assert!(face.number_of_glyphs() > 8);
    }

    #[test]
    fn feature_compiler_reports_rules_and_rejects_bad_glyphs() {
        let mut font = build_demo_font();
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: "feature liga { sub H I by A; sub H by I; } liga;".to_string(),
        });
        let report = feature_report(&font).expect("valid feature code");
        assert_eq!(report.features, 1);
        assert_eq!(report.single_substitutions, 1);
        assert_eq!(report.ligatures, 1);
        assert_eq!(report.tags, vec!["liga"]);

        font.features[0].code = "sub H I by A; sub H by I;".to_string();
        let report = feature_report(&font).expect("legacy bare rules");
        assert_eq!(report.features, 1);
        assert_eq!(report.single_substitutions, 1);
        assert_eq!(report.ligatures, 1);

        font.features[0].code = "feature liga { sub Missing by H; } liga;".to_string();
        let error = feature_report(&font).expect_err("unknown glyph");
        assert!(error.contains("Unknown glyph"), "{error}");
        assert!(build_ttf(&font, 0).is_err());

        font.features[0].code = "feature liga { sub H I by A }".to_string();
        let error = feature_report(&font).expect_err("missing semicolon");
        assert!(error.contains("semicolon"), "{error}");
    }

    #[test]
    fn builds_a_checksummed_truetype_with_expected_tables() {
        let font = build_demo_font();
        let bytes = build_ttf(&font, 0).expect("build TTF");
        assert_eq!(u32_at(&bytes, 0), 0x0001_0000);
        let count = u16_at(&bytes, 4) as usize;
        for tag in [
            b"head", b"hhea", b"maxp", b"hmtx", b"cmap", b"glyf", b"loca", b"name", b"OS/2",
            b"post",
        ] {
            assert!((0..count).any(|index| &bytes
                [HEADER_SIZE + index * 16..HEADER_SIZE + index * 16 + 4]
                == tag));
        }
        assert_eq!(checksum(&bytes), CHECKSUM_MAGIC);
        let head = table(&bytes, b"head");
        assert_eq!(u16_at(head, 18), font.units_per_em as u16);
        assert_eq!(u16_at(head, 50), 1, "long loca offsets");
        let maxp = table(&bytes, b"maxp");
        let glyph_count = u16_at(maxp, 4);
        assert!(glyph_count > 2);
        let loca = table(&bytes, b"loca");
        assert_eq!(loca.len(), (glyph_count as usize + 1) * 4);
        let glyf = table(&bytes, b"glyf");
        assert_eq!(u32_at(loca, loca.len() - 4) as usize, glyf.len());
        let cmap = table(&bytes, b"cmap");
        let a = cmap_glyph(cmap, b'A' as u16).expect("A mapping");
        assert!(a > 0);
        let a_offset = u32_at(loca, a as usize * 4) as usize;
        assert!(i16::from_be_bytes([glyf[a_offset], glyf[a_offset + 1]]) > 0);
    }

    #[test]
    fn component_glyphs_are_decomposed_and_cubics_become_quadratics() {
        let font = build_demo_font();
        let bytes = build_ttf(&font, 0).expect("build TTF");
        let cmap = table(&bytes, b"cmap");
        let loca = table(&bytes, b"loca");
        let glyf = table(&bytes, b"glyf");
        let colon = cmap_glyph(cmap, b':' as u16).expect("colon mapping");
        let offset = u32_at(loca, colon as usize * 4) as usize;
        assert_eq!(i16::from_be_bytes([glyf[offset], glyf[offset + 1]]), 2);
        let o = cmap_glyph(cmap, b'o' as u16).expect("o mapping");
        let offset = u32_at(loca, o as usize * 4) as usize;
        let contours = i16::from_be_bytes([glyf[offset], glyf[offset + 1]]) as usize;
        assert!(contours > 0);
    }

    #[test]
    fn metadata_toggle_controls_name_records() {
        let mut font = build_demo_font();
        font.export_settings.include_metadata = false;
        let bytes = build_ttf(&font, 0).expect("build TTF");
        let name = table(&bytes, b"name");
        let count = u16_at(name, 2) as usize;
        let mut ids = Vec::new();
        for index in 0..count {
            ids.push(u16_at(name, 6 + index * 12 + 6));
        }
        assert!(!ids.contains(&9));
        assert!(ids.contains(&1));
        assert!(ids.contains(&6));
    }

    #[test]
    fn supplementary_codepoints_use_a_format_12_cmap() {
        let mut font = build_demo_font();
        let mut rune = font.rune_by_name("A").expect("demo A").clone();
        rune.name = "smile".to_string();
        rune.unicode = Some(0x1F600);
        font.runes.push(rune);
        let bytes = build_ttf(&font, 0).expect("build TTF");
        let cmap = table(&bytes, b"cmap");
        let count = u16_at(cmap, 2) as usize;
        let mut format12 = None;
        for index in 0..count {
            let at = 4 + index * 8;
            if u16_at(cmap, at) == 3 && u16_at(cmap, at + 2) == 10 {
                format12 = Some(u32_at(cmap, at + 4) as usize);
            }
        }
        let at = format12.expect("format 12 encoding record");
        assert_eq!(u16_at(cmap, at), 12);
        let groups = u32_at(cmap, at + 12) as usize;
        assert!(groups > 0);
        let mut found = false;
        for index in 0..groups {
            let group = at + 16 + index * 12;
            let start = u32_at(cmap, group);
            let end = u32_at(cmap, group + 4);
            if (start..=end).contains(&0x1F600) {
                found = u32_at(cmap, group + 8) > 0;
            }
        }
        assert!(found, "supplementary mapping");
    }

    #[test]
    fn variable_export_writes_fvar_axes_and_instances() {
        let font = variable_demo_font();
        let bytes = build_variable_ttf(&font).expect("variable TTF");
        assert_eq!(checksum(&bytes), CHECKSUM_MAGIC);
        let fvar = table(&bytes, b"fvar");
        assert_eq!(u16_at(fvar, 0), 1);
        assert_eq!(u16_at(fvar, 8), 3, "wght, wdth and opsz");
        assert_eq!(u16_at(fvar, 10), 20);
        assert_eq!(u16_at(fvar, 12), 1, "one named instance");
        let axis_at = 16;
        assert_eq!(&fvar[axis_at..axis_at + 4], b"wght");
        assert_eq!(&fvar[axis_at + 20..axis_at + 24], b"wdth");
        assert_eq!(&fvar[axis_at + 40..axis_at + 44], b"opsz");
        let instance_at = axis_at + 3 * 20;
        assert_eq!(u16_at(fvar, instance_at), 259, "instance name ID");
        assert_eq!(
            u32_at(fvar, instance_at + 4),
            700 * 65_536,
            "instance weight"
        );
        assert_eq!(
            u32_at(fvar, instance_at + 8),
            125 * 65_536,
            "instance width"
        );
        assert_eq!(u32_at(fvar, instance_at + 12), 65_536, "instance opsz");
    }

    #[test]
    fn variable_export_writes_decodable_gvar_for_all_glyf_points() {
        let font = variable_demo_font();
        let bytes = build_variable_ttf(&font).expect("variable TTF");
        let gvar = table(&bytes, b"gvar");
        assert_eq!(u16_at(gvar, 4), 3, "gvar axis count");
        assert_eq!(u16_at(gvar, 12), u16_at(table(&bytes, b"maxp"), 4));
        assert_eq!(u16_at(gvar, 14), 0, "short glyph offsets");
        let glyph_count = u16_at(gvar, 12) as usize;
        let data_start = u32_at(gvar, 16) as usize;
        let cmap = table(&bytes, b"cmap");
        let glyf = table(&bytes, b"glyf");
        let loca = table(&bytes, b"loca");
        let a = cmap_glyph(cmap, b'A' as u16).expect("A mapping") as usize;
        let glyph_start = u32_at(loca, a * 4) as usize;
        let contours = i16::from_be_bytes([glyf[glyph_start], glyf[glyph_start + 1]]) as usize;
        let points = if contours == 0 {
            0
        } else {
            let end = glyph_start + 10 + (contours - 1) * 2;
            u16_at(glyf, end) as usize + 1
        };
        assert!(points > 0);
        let long_offsets = u16_at(gvar, 14) & 1 != 0;
        let gvar_offset = |index: usize| -> usize {
            if long_offsets {
                u32_at(gvar, 20 + index * 4) as usize
            } else {
                u16_at(gvar, 20 + index * 2) as usize * 2
            }
        };
        let glyph_data_start = data_start + gvar_offset(a);
        let glyph_data_end = data_start + gvar_offset(a + 1);
        let glyph_data = &gvar[glyph_data_start..glyph_data_end];
        assert!(!glyph_data.is_empty(), "A must vary");
        let tuples = u16_at(glyph_data, 0) as usize & 0x0fff;
        let tuple_data_start = u16_at(glyph_data, 2) as usize;
        assert!(tuples > 0);
        let mut data_cursor = tuple_data_start;
        let mut saw_delta = false;
        for index in 0..tuples {
            let header = 4 + index * (4 + 2 * 3);
            let size = u16_at(glyph_data, header) as usize;
            let tuple_index = u16_at(glyph_data, header + 2);
            assert_eq!(tuple_index & 0x8000, 0x8000, "embedded peak tuple");
            let tuple_end = data_cursor + size;
            let mut cursor = data_cursor;
            assert_eq!(skip_packed_points(&glyph_data[..tuple_end], &mut cursor), points + 4);
            let xs = decode_packed_deltas(&glyph_data[..tuple_end], &mut cursor, points + 4);
            let ys = decode_packed_deltas(&glyph_data[..tuple_end], &mut cursor, points + 4);
            assert_eq!(xs.len(), points + 4);
            assert_eq!(ys.len(), points + 4);
            assert_eq!(cursor, tuple_end, "tuple consumes exactly its data");
            saw_delta |= xs.iter().any(|value| *value != 0) || ys.iter().any(|value| *value != 0);
            data_cursor = tuple_end;
        }
        assert!(saw_delta, "gvar contains real point deltas");
        let _ = glyph_count;
    }

    #[test]
    fn variable_export_rejects_invalid_or_colliding_axis_tags() {
        let mut font = variable_demo_font();
        font.axes.custom[0].tag = "wght".to_string();
        let error = build_variable_ttf(&font).expect_err("collision");
        assert!(error.contains("used more than once"), "{error}");

        font.axes.custom[0].tag = "!!".to_string();
        let error = build_variable_ttf(&font).expect_err("invalid tag");
        assert!(error.contains("Invalid axis tag"), "{error}");
    }

    #[test]
    fn glyph_deltas_include_phantom_advance_points() {
        let base = Glyph {
            name: "A".to_string(),
            unicode: Some(65),
            advance: 500,
            lsb: 10,
            contours: vec![vec![TtfPoint {
                x: 10,
                y: 20,
                on_curve: true,
            }]],
            bbox: (10, 20, 10, 20),
            ..Glyph::empty("A", Some(65), 500)
        };
        let other = Glyph {
            advance: 620,
            lsb: 30,
            contours: vec![vec![TtfPoint {
                x: 40,
                y: 25,
                on_curve: true,
            }]],
            ..base.clone()
        };
        let deltas = glyph_deltas(&base, &other, "A").expect("deltas");
        assert_eq!(deltas.len(), 5);
        assert_eq!(deltas[0], (30, 5));
        assert_eq!(deltas[1], (20, 0), "left phantom point");
        assert_eq!(deltas[2].0, 140, "right phantom advances by 120");
        assert_eq!(deltas[3], (0, 0));
        assert_eq!(deltas[4], (0, 0));
    }
}
