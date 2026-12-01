//! Static TrueType export of one master.
//!
//! This is the first, deliberately bounded OpenType export step: outlines are
//! written as quadratic `glyf` contours with `cmap`, metrics and naming tables.
//! Components are decomposed so the result is a self-contained font. Variation
//! tables and OpenType layout are not written yet.

use std::collections::BTreeMap;

use crate::model::{Affine, Font, Layer, RPath, Shape, P};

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
    contours: Vec<Vec<TtfPoint>>,
    bbox: (i16, i16, i16, i16),
}

impl Glyph {
    fn empty(name: impl Into<String>, unicode: Option<u32>, advance: u16) -> Self {
        Self {
            name: name.into(),
            unicode,
            advance,
            lsb: 0,
            contours: Vec::new(),
            bbox: (0, 0, 0, 0),
        }
    }

    fn point_count(&self) -> usize {
        self.contours.iter().map(Vec::len).sum()
    }
}

/// Builds a static TrueType font for `master_index`.
pub fn build_ttf(font: &Font, master_index: usize) -> Result<Vec<u8>, String> {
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
    let mut bbox = (0i16, 0i16, 0i16, 0i16);
    let mut first_bbox = true;
    let mut advance_max = 0u16;
    let mut min_lsb = i16::MAX;
    let mut min_rsb = i16::MAX;
    let mut max_extent = i16::MIN;
    for glyph in &glyphs {
        max_points = max_points.max(glyph.point_count().min(u16::MAX as usize) as u16);
        max_contours = max_contours.max(glyph.contours.len().min(u16::MAX as usize) as u16);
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
    let maxp = maxp_table(glyph_count, max_points, max_contours);
    let hmtx = hmtx_table(&glyphs);
    let cmap = cmap_table(&cmap_map)?;
    let name = name_table(font, &family, &style, &version)?;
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
        if rune
            .layers
            .iter()
            .any(|layer| layer.master == master && layer.mask && layer.visible)
        {
            return Err(format!(
                "Rune {} uses a mask layer; masked TrueType export is not supported yet.",
                rune.name
            ));
        }
        let mut contours = Vec::new();
        collect_layer(font, layer, master, Affine::IDENTITY, 0, &mut contours);
        contours.retain(|points| points.len() >= 2);
        let advance = layer.width.round().clamp(0.0, u16::MAX as f64) as u16;
        let mut glyph = Glyph::empty(rune.name.clone(), rune.unicode, advance);
        glyph.contours = contours;
        if let Some(bbox) = outline_bbox(&glyph.contours) {
            glyph.bbox = bbox;
            glyph.lsb = bbox.0;
        }
        glyphs.push(glyph);
    }
    Ok(glyphs)
}

fn collect_layer(
    font: &Font,
    layer: &Layer,
    master: usize,
    transform: Affine,
    depth: usize,
    out: &mut Vec<Vec<TtfPoint>>,
) {
    if depth > 8 || layer.mask {
        return;
    }
    for shape in &layer.shapes {
        match shape {
            Shape::Path { path } => {
                if let Some(points) = contour_from_path(path, transform) {
                    out.push(points);
                }
            }
            Shape::Component { component } => {
                let Some(base) = font.rune_by_name(&component.base) else {
                    continue;
                };
                let Some(base_layer) = base.master_layer(master) else {
                    continue;
                };
                collect_layer(
                    font,
                    base_layer,
                    master,
                    transform.mul(component.transform),
                    depth + 1,
                    out,
                );
            }
        }
    }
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
    push_u16(&mut out, 0);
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

fn maxp_table(glyph_count: u16, max_points: u16, max_contours: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    push_u32(&mut out, 0x0001_0000);
    push_u16(&mut out, glyph_count);
    push_u16(&mut out, max_points);
    push_u16(&mut out, max_contours);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, 2);
    for _ in 0..8 {
        push_u16(&mut out, 0);
    }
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

fn name_table(font: &Font, family: &str, style: &str, version: &str) -> Result<Vec<u8>, String> {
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
}
