//! Import an existing OpenType font (CFF or TrueType outlines) as a new Runes
//! document. The parser handles charstring and glyf outlines, cmap mappings and
//! horizontal metrics; the result is a normal single-master font.

use std::collections::BTreeMap;
use std::path::Path;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::model::{Font, Layer, Node, RPath, Rune, Shape, P};

struct Builder {
    paths: Vec<RPath>,
    nodes: Vec<Node>,
    closed: bool,
    current: P,
}

impl Builder {
    fn new() -> Self {
        Self {
            paths: Vec::new(),
            nodes: Vec::new(),
            closed: false,
            current: P::ZERO,
        }
    }

    fn finish(&mut self) {
        if self.nodes.len() >= 2 {
            if self.closed {
                let first = self.nodes[0].pos;
                if self
                    .nodes
                    .last()
                    .map(|node| node.pos.sub(first).len() < 1e-6)
                    .unwrap_or(false)
                {
                    self.nodes.pop();
                }
            }
            if self.nodes.len() >= 2 {
                self.paths
                    .push(RPath::new(std::mem::take(&mut self.nodes), self.closed));
            }
        }
        self.nodes.clear();
        self.closed = false;
    }
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish();
        self.current = P::new(f64::from(x), f64::from(y));
        self.nodes.push(Node::corner(self.current.x, self.current.y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = P::new(f64::from(x), f64::from(y));
        if let Some(last) = self.nodes.last_mut() {
            last.hout = P::ZERO;
        }
        self.nodes.push(Node::corner(point.x, point.y));
        self.current = point;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let control = P::new(f64::from(x1), f64::from(y1));
        let end = P::new(f64::from(x), f64::from(y));
        let c1 = self.current.add(control.sub(self.current).mul(2.0 / 3.0));
        let c2 = end.add(control.sub(end).mul(2.0 / 3.0));
        self.cubic_to(
            c1.x as f32,
            c1.y as f32,
            c2.x as f32,
            c2.y as f32,
            x,
            y,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.closed = true;
        self.finish();
    }
}

impl Builder {
    fn cubic_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let c1 = P::new(f64::from(x1), f64::from(y1));
        let c2 = P::new(f64::from(x2), f64::from(y2));
        let end = P::new(f64::from(x), f64::from(y));
        if let Some(last) = self.nodes.last_mut() {
            last.hout = c1.sub(last.pos);
        }
        let mut node = Node::corner(end.x, end.y);
        node.hin = c2.sub(end);
        node.smooth = true;
        self.nodes.push(node);
        self.current = end;
    }
}

fn face_name(face: &Face, wanted: u16) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|name| name.name_id == wanted)
        .filter_map(|name| name.to_string())
        .find(|text| !text.trim().is_empty())
}

/// Import a `.otf`, `.ttf` or `.ttc` face. CFF, CFF2 and TrueType outlines are
/// all supported because ttf-parser expands them through the same builder.
pub fn import_font(path: &Path) -> Result<Font, String> {
    let data = std::fs::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let face = Face::parse(&data, 0)
        .map_err(|error| format!("Not a readable OpenType font: {error}"))?;
    if face.number_of_glyphs() == 0 {
        return Err("The font has no glyphs.".to_string());
    }
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported Font".to_string());
    let family = face_name(&face, 1).unwrap_or(stem);
    let style = face_name(&face, 2).unwrap_or_else(|| "Regular".to_string());

    let mut font = Font::new(&family);
    font.units_per_em = f64::from(face.units_per_em().max(16));
    font.export_settings.style_name = style.clone();
    font.export_settings.family_name = family.clone();
    if let Some(copyright) = face_name(&face, 0) {
        font.copyright = copyright;
    }
    if let Some(designer) = face_name(&face, 9) {
        font.designer = designer;
    }
    if let Some(license) = face_name(&face, 13) {
        font.license = license;
    }
    {
        let master = &mut font.masters[0];
        master.name = style.clone();
        master.ascender = f64::from(face.ascender());
        master.descender = f64::from(face.descender());
        master.cap_height = face
            .capital_height()
            .map(f64::from)
            .unwrap_or(master.ascender * 0.7);
        master.x_height = face
            .x_height()
            .map(f64::from)
            .unwrap_or(master.ascender * 0.52);
        master.italic_angle = f64::from(face.italic_angle());
    }

    // Scan the Unicode cmap once and keep the first code point per glyph.
    let mut unicodes: BTreeMap<u16, u32> = BTreeMap::new();
    for cp in 0..=0x10FFFFu32 {
        let Some(ch) = char::from_u32(cp) else {
            continue;
        };
        if let Some(gid) = face.glyph_index(ch) {
            unicodes.entry(gid.0).or_insert(cp);
        }
    }

    let mut used_names = std::collections::HashSet::new();
    for gid in 1..face.number_of_glyphs() {
        let glyph = GlyphId(gid);
        let mut builder = Builder::new();
        if face.outline_glyph(glyph, &mut builder).is_none() {
            builder.finish();
        }
        builder.finish();
        let paths: Vec<RPath> = builder
            .paths
            .into_iter()
            .filter(|path| path.nodes.len() >= 2)
            .collect();
        let mut name = face
            .glyph_name(glyph)
            .filter(|name| !name.is_empty() && *name != ".notdef")
            .map(str::to_string)
            .unwrap_or_else(|| format!("glyph{gid}"));
        while !used_names.insert(name.clone()) {
            name.push('_');
        }
        let advance = face
            .glyph_hor_advance(glyph)
            .map(f64::from)
            .unwrap_or(font.units_per_em * 0.5);
        let bbox = face.glyph_bounding_box(glyph);
        let mut rune = Rune::new(font.take_id(), name, unicodes.get(&gid).copied());
        crate::glyphsets::assign_unicode_info(&mut rune);
        let mut layer = Layer::new_master(
            font.take_id(),
            &style,
            0,
            advance.max(0.0),
        );
        layer.lsb = bbox.map(|box_| f64::from(box_.x_min)).unwrap_or(0.0);
        layer.shapes = paths
            .into_iter()
            .map(|path| Shape::Path { path })
            .collect();
        rune.layers.push(layer);
        font.runes.push(rune);
    }
    if font.runes.is_empty() {
        return Err("The font contains only .notdef.".to_string());
    }
    font.master_order = font.masters.iter().map(|master| master.id).collect();
    Ok(font)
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
