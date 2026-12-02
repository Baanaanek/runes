//! Import an existing OpenType font (CFF or TrueType outlines) as a new Runes
//! document. The parser handles charstring and glyf outlines, cmap mappings and
//! horizontal metrics; the result is a normal single-master font.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use ttf_parser::{name_id, Face, GlyphId, OutlineBuilder};

use crate::i18n::t;
use crate::model::{handles_are_collinear, Font, Layer, Node, RPath, Rune, Shape, P};
use crate::tr;

#[derive(Default)]
struct Builder {
    paths: Vec<RPath>,
    nodes: Vec<Node>,
}

impl Builder {
    fn finish(&mut self, closed: bool) {
        let mut nodes = std::mem::take(&mut self.nodes);
        if closed && nodes.len() > 1 {
            // Formats without an implicit closing segment repeat the first
            // point. Its incoming handle belongs to the curve that closes the
            // contour and must survive the merge.
            let first = nodes[0].pos;
            if nodes.last().is_some_and(|last| last.pos.dist(first) < 1e-6) {
                if let Some(last) = nodes.pop() {
                    nodes[0].hin = last.hin;
                }
            }
        }
        if nodes.len() < 2 {
            return;
        }
        for node in &mut nodes {
            node.smooth = handles_are_collinear(node.hin, node.hout);
        }
        self.paths.push(RPath::new(nodes, closed));
    }

    fn current(&self) -> P {
        self.nodes.last().map(|node| node.pos).unwrap_or(P::ZERO)
    }

    fn cubic(&mut self, c1: P, c2: P, end: P) {
        if let Some(last) = self.nodes.last_mut() {
            last.hout = c1.sub(last.pos);
        }
        self.nodes.push(Node::curve(end, c2.sub(end), P::ZERO));
    }
}

fn point(x: f32, y: f32) -> P {
    P::new(f64::from(x), f64::from(y))
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish(false);
        self.nodes.push(Node::corner(f64::from(x), f64::from(y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.nodes.push(Node::corner(f64::from(x), f64::from(y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (start, control, end) = (self.current(), point(x1, y1), point(x, y));
        self.cubic(
            start.lerp(control, 2.0 / 3.0),
            end.lerp(control, 2.0 / 3.0),
            end,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.cubic(point(x1, y1), point(x2, y2), point(x, y));
    }

    fn close(&mut self) {
        self.finish(true);
    }
}

/// The best text for one of the given name ids, tried in order. English wins
/// over other languages, because it is the one every font carries.
fn face_name(face: &Face, wanted: &[u16]) -> Option<String> {
    wanted.iter().find_map(|id| {
        let names: Vec<_> = face
            .names()
            .into_iter()
            .filter(|name| name.name_id == *id)
            .collect();
        names
            .iter()
            .filter(|name| name.language_id == 0x0409)
            .chain(names.iter())
            .filter_map(|name| name.to_string())
            .map(|text| text.trim().to_string())
            .find(|text| !text.is_empty())
    })
}

fn outlines(face: &Face, glyph: GlyphId) -> Vec<Shape> {
    let mut builder = Builder::default();
    let _ = face.outline_glyph(glyph, &mut builder);
    builder.finish(false);
    builder
        .paths
        .into_iter()
        .map(|path| Shape::Path { path })
        .collect()
}

/// Imports a `.otf`, `.ttf` or `.ttc` face. CFF, CFF2 and TrueType outlines
/// are all supported because ttf-parser expands them through one builder.
pub fn import_font(path: &Path) -> Result<Font, String> {
    let data = std::fs::read(path).map_err(|error| {
        tr!(
            "Could not read {}: {}",
            path.display().to_string(),
            error.to_string()
        )
    })?;
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| t("Imported font").to_string());
    import_bytes(&data, &stem)
}

/// Imports font data that is already in memory.
pub fn import_bytes(data: &[u8], fallback_name: &str) -> Result<Font, String> {
    let face = Face::parse(data, 0)
        .map_err(|error| tr!("Not a readable OpenType font: {}", error.to_string()))?;
    if face.number_of_glyphs() == 0 {
        return Err(t("The font has no glyphs.").to_string());
    }
    let mut font = Font::new(fallback_name);
    import_metadata(&face, &mut font);
    let style = font.masters[0].name.clone();

    let mut unicodes: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
    for subtable in face.tables().cmap.iter().flat_map(|cmap| cmap.subtables) {
        if !subtable.is_unicode() {
            continue;
        }
        subtable.codepoints(|code| {
            if char::from_u32(code).is_none() {
                return;
            }
            if let Some(glyph) = subtable.glyph_index(code).filter(|glyph| glyph.0 != 0) {
                let codes = unicodes.entry(glyph.0).or_default();
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
        });
    }

    let mut used_names = HashSet::new();
    for gid in 0..face.number_of_glyphs() {
        let glyph = GlyphId(gid);
        let shapes = outlines(&face, glyph);
        if gid == 0 && shapes.is_empty() {
            continue;
        }
        let mut codes = unicodes.remove(&gid).unwrap_or_default();
        codes.sort_unstable();
        let stored = face.glyph_name(glyph).filter(|name| !name.is_empty());
        let base = match (gid, stored, codes.first()) {
            (0, ..) => ".notdef".to_string(),
            (_, Some(name), _) if name != ".notdef" => name.to_string(),
            (_, _, Some(code)) => crate::glyphsets::name_for(*code),
            _ => format!("glyph{gid:05}"),
        };
        let mut name = base.clone();
        let mut number = 1;
        while !used_names.insert(name.clone()) {
            name = format!("{base}.{number:03}");
            number += 1;
        }
        let mut codes = codes.into_iter();
        let mut rune = Rune::new(font.take_id(), name, codes.next());
        rune.extra_unicodes = codes.collect();
        crate::glyphsets::assign_unicode_info(&mut rune);
        let advance = face
            .glyph_hor_advance(glyph)
            .map(f64::from)
            .unwrap_or_else(|| font.default_width());
        let mut layer = Layer::new_master(font.take_id(), &style, 0, advance);
        layer.shapes = shapes;
        rune.layers.push(layer);
        font.runes.push(rune);
    }
    if font.runes.iter().all(|rune| rune.name == ".notdef") {
        return Err(t("The font contains only .notdef.").to_string());
    }
    font.master_order = font.masters.iter().map(|master| master.id).collect();
    font.sync_sidebearings();
    Ok(font)
}

fn import_metadata(face: &Face, font: &mut Font) {
    if let Some(family) = face_name(face, &[name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]) {
        font.family_name = family;
    }
    let style = face_name(face, &[name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY])
        .unwrap_or_else(|| "Regular".to_string());
    font.units_per_em = f64::from(face.units_per_em().max(16));
    font.export_settings.family_name = font.family_name.clone();
    font.export_settings.style_name = style.clone();
    for (ids, target) in [
        (name_id::COPYRIGHT_NOTICE, &mut font.copyright),
        (name_id::DESIGNER, &mut font.designer),
        (name_id::DESIGNER_URL, &mut font.designer_url),
        (name_id::LICENSE, &mut font.license),
        (name_id::DESCRIPTION, &mut font.note),
    ] {
        if let Some(text) = face_name(face, &[ids]) {
            *target = text;
        }
    }
    if let Some((major, minor)) =
        face_name(face, &[name_id::VERSION]).and_then(|text| parse_version(&text))
    {
        font.version_major = major;
        font.version_minor = minor;
    }
    let master = &mut font.masters[0];
    master.name = style;
    master.weight = f64::from(face.weight().to_number());
    master.width = match face.width().to_number() {
        1 => 50.0,
        2 => 62.5,
        3 => 75.0,
        4 => 87.5,
        6 => 112.5,
        7 => 125.0,
        8 => 150.0,
        9 => 200.0,
        _ => 100.0,
    };
    master.ascender = f64::from(face.ascender());
    master.descender = f64::from(face.descender());
    let positive = |value: Option<i16>| value.filter(|value| *value > 0).map(f64::from);
    master.cap_height =
        positive(face.capital_height()).unwrap_or((master.ascender * 0.9).round());
    master.x_height = positive(face.x_height()).unwrap_or((master.cap_height * 0.7).round());
    master.italic_angle = f64::from(face.italic_angle());
}

/// `Version 2.005;hotconv 1.0` → 2 and 5.
fn parse_version(text: &str) -> Option<(u32, u32)> {
    let start = text.find(|ch: char| ch.is_ascii_digit())?;
    let number: String = text[start..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    let mut parts = number.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts
        .next()
        .map(|digits| format!("{digits:0<3}"))
        .and_then(|digits| digits[..3].parse().ok())
        .unwrap_or(0);
    Some((major, minor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("runes-import-{stamp}-{name}"))
    }

    #[test]
    fn closing_curves_keep_their_incoming_handle() {
        // A circle written the way fonts do: the last curve ends on the start.
        let k = 55.228_f32;
        let mut builder = Builder::default();
        builder.move_to(100.0, 0.0);
        builder.curve_to(100.0, k, k, 100.0, 0.0, 100.0);
        builder.curve_to(-k, 100.0, -100.0, k, -100.0, 0.0);
        builder.curve_to(-100.0, -k, -k, -100.0, 0.0, -100.0);
        builder.curve_to(k, -100.0, 100.0, -k, 100.0, 0.0);
        builder.close();
        let path = &builder.paths[0];
        assert_eq!(path.nodes.len(), 4);
        assert!((path.nodes[0].hin.y + f64::from(k)).abs() < 1e-3);
        assert!(path.nodes.iter().all(|node| node.smooth));
        let (min, max) = path.bbox().unwrap();
        assert!((min.x + 100.0).abs() < 0.1 && (max.y - 100.0).abs() < 0.1);
    }

    #[test]
    fn version_texts_are_read_in_thousandths() {
        assert_eq!(parse_version("Version 2.005;hotconv"), Some((2, 5)));
        assert_eq!(parse_version("1.1"), Some((1, 100)));
        assert_eq!(parse_version("Version 3"), Some((3, 0)));
        assert_eq!(parse_version("none"), None);
    }

    #[test]
    fn outlines_survive_export_and_import() {
        let font = build_demo_font();
        for bytes in [
            crate::opentype::build_otf(&font, 0).unwrap(),
            crate::opentype::build_ttf(&font, 0).unwrap(),
        ] {
            let imported = import_bytes(&bytes, "Roundtrip").unwrap();
            for rune in font.runes.iter().filter(|rune| rune.export) {
                let Some(copy) = rune.unicode.and_then(|code| imported.rune_by_unicode(code))
                else {
                    continue;
                };
                let area = |font: &Font, rune: &Rune| -> f64 {
                    font.placed_paths(rune.master_layer(0).unwrap(), 0)
                        .iter()
                        .map(|placed| placed.path.signed_area())
                        .sum::<f64>()
                        .abs()
                };
                let (before, after) = (area(&font, rune), area(&imported, copy));
                assert!(
                    (before - after).abs() <= before * 0.01 + 50.0,
                    "{}: {before} → {after}",
                    rune.name
                );
            }
        }
    }

    #[test]
    fn imports_cff_outlines_and_unicode() {
        let font = build_demo_font();
        let bytes = crate::opentype::build_otf(&font, 0).unwrap();
        let path = temp_path("outlines.otf");
        std::fs::write(&path, bytes).unwrap();
        let imported = import_font(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(imported.runes.len() >= 8);
        let a = imported.rune_by_name("A").expect("A was imported");
        assert_eq!(a.unicode, Some(0x41));
        assert_eq!(a.category, crate::model::Category::Letter);
        assert_eq!(a.script, "Latin");
        let layer = a.master_layer(0).unwrap();
        assert!(!layer.shapes.is_empty());
        assert!(layer.width > 0.0);
    }
}
