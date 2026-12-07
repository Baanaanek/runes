//! Checks finished fonts with independent readers: `ttf-parser` for the tables
//! and `rustybuzz`, a port of HarfBuzz, for shaped text.

use rustybuzz::{Face, UnicodeBuffer};
use ttf_parser::{GlyphId, OutlineBuilder, Tag};

use super::*;
use crate::demo::build_demo_font;
use crate::model::{
    Affine, AlignmentZone, Anchor, Category, Component, CustomParameter, FontFeature, Hint,
    HintAxis, KerningPair, Layer, LayerKind, RPath, Rune, Shape, P,
};

// ---------------------------------------------------------------------------
// Fonts and readers
// ---------------------------------------------------------------------------

/// A font with one stem per rune; the stem is as wide as half the advance.
fn stem_font(runes: &[(&str, Option<u32>, f64)]) -> Font {
    let mut font = Font::new("Aster");
    for (name, code, width) in runes {
        let id = font.take_id();
        font.add_rune(Rune::new(id, *name, *code));
        let layer = font.runes.last_mut().unwrap().master_layer_mut(0).unwrap();
        layer.width = *width;
        layer.shapes = vec![stem(width / 4.0, width / 2.0)];
    }
    font
}

fn stem(x: f64, width: f64) -> Shape {
    Shape::Path {
        path: RPath::rectangle(x, 0.0, width, 700.0),
    }
}

fn layer<'a>(font: &'a mut Font, name: &str, master: usize) -> &'a mut Layer {
    font.runes
        .iter_mut()
        .find(|rune| rune.name == name)
        .unwrap()
        .master_layer_mut(master)
        .unwrap()
}

fn rune<'a>(font: &'a mut Font, name: &str) -> &'a mut Rune {
    font.runes
        .iter_mut()
        .find(|rune| rune.name == name)
        .unwrap()
}

fn anchor(name: &str, x: f64, y: f64) -> Anchor {
    Anchor {
        name: name.to_string(),
        pos: P::new(x, y),
    }
}

fn feature(font: &mut Font, tag: &str, code: &str) {
    font.features.push(FontFeature {
        tag: tag.to_string(),
        code: code.to_string(),
    });
}

fn parameter(font: &mut Font, name: &str, value: &str) {
    font.custom_parameters.push(CustomParameter {
        name: name.to_string(),
        value: value.to_string(),
    });
}

fn pair(
    left: &str,
    right: &str,
    value: f64,
    left_is_group: bool,
    right_is_group: bool,
) -> KerningPair {
    KerningPair {
        left: left.to_string(),
        right: right.to_string(),
        value,
        left_is_group,
        right_is_group,
    }
}

/// A light and a bold master; the stems of the bold one are 100 units wider.
fn two_masters(mut font: Font) -> Font {
    font.masters[0].name = "Regular".to_string();
    font.masters[0].weight = 400.0;
    font.axes.weight = true;
    font.axes.width = false;
    let bold = font.duplicate_master(0).unwrap();
    font.masters[bold].name = "Bold".to_string();
    font.masters[bold].weight = 800.0;
    for rune in font.runes.iter_mut() {
        let layer = rune.master_layer_mut(bold).unwrap();
        layer.width += 100.0;
        for shape in &mut layer.shapes {
            if let Shape::Path { path } = shape {
                for node in &mut path.nodes {
                    if node.pos.x > layer.width / 2.0 - 50.0 {
                        node.pos.x += 100.0;
                    }
                }
            }
        }
    }
    font
}

struct Bounds(f32, f32, f32, f32);

impl OutlineBuilder for Bounds {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0 = self.0.min(x);
        self.1 = self.1.min(y);
        self.2 = self.2.max(x);
        self.3 = self.3.max(y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.move_to(x, y);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.move_to(x, y);
    }
    fn close(&mut self) {}
}

fn bounds(face: &ttf_parser::Face, glyph: GlyphId) -> Option<(f32, f32, f32, f32)> {
    let mut bounds = Bounds(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    face.outline_glyph(glyph, &mut bounds)?;
    (bounds.0 <= bounds.2).then_some((bounds.0, bounds.1, bounds.2, bounds.3))
}

fn table<'a>(bytes: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let face = ttf_parser::RawFace::parse(bytes, 0).unwrap();
    face.table(Tag::from_bytes(tag))
}

fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn name(face: &ttf_parser::Face, id: u16) -> Option<String> {
    face.names()
        .into_iter()
        .find(|name| name.name_id == id)
        .and_then(|name| name.to_string())
}

/// Glyph names, advances and offsets of a shaped text.
fn shape(bytes: &[u8], text: &str, variations: &[(&[u8; 4], f32)]) -> Vec<(String, i32, i32, i32)> {
    let mut face = Face::from_slice(bytes, 0).expect("shaper accepts the font");
    let variations: Vec<rustybuzz::Variation> = variations
        .iter()
        .map(|(tag, value)| rustybuzz::Variation {
            tag: Tag::from_bytes(tag),
            value: *value,
        })
        .collect();
    face.set_variations(&variations);
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&face, &[], buffer);
    shaped
        .glyph_infos()
        .iter()
        .zip(shaped.glyph_positions())
        .map(|(info, position)| {
            (
                face.glyph_name(GlyphId(info.glyph_id as u16))
                    .unwrap_or("?")
                    .to_string(),
                position.x_advance,
                position.x_offset,
                position.y_offset,
            )
        })
        .collect()
}

fn shaped_names(bytes: &[u8], text: &str) -> String {
    let names: Vec<String> = shape(bytes, text, &[])
        .into_iter()
        .map(|glyph| glyph.0)
        .collect();
    names.join(" ")
}

fn advances(bytes: &[u8], text: &str) -> Vec<i32> {
    shape(bytes, text, &[])
        .into_iter()
        .map(|glyph| glyph.1)
        .collect()
}

// ---------------------------------------------------------------------------
// Basic tables
// ---------------------------------------------------------------------------

#[test]
fn both_flavours_are_complete_and_checksummed() {
    let font = build_demo_font();
    for (bytes, outlines) in [
        (build_ttf(&font, 0).unwrap(), b"glyf"),
        (build_otf(&font, 0).unwrap(), b"CFF "),
    ] {
        assert_eq!(checksum(&bytes), CHECKSUM_MAGIC);
        for tag in [
            b"OS/2", b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"post", outlines,
        ] {
            assert!(
                table(&bytes, tag).is_some(),
                "{}",
                String::from_utf8_lossy(tag)
            );
        }
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        assert_eq!(f64::from(face.units_per_em()), font.units_per_em);
        for rune in font.runes.iter().filter(|rune| rune.export) {
            let code = char::from_u32(rune.unicode.unwrap()).unwrap();
            let glyph = face.glyph_index(code).unwrap_or_else(|| panic!("{code}"));
            assert_eq!(face.glyph_name(glyph), Some(rune.name.as_str()));
            assert_eq!(
                f64::from(face.glyph_hor_advance(glyph).unwrap()),
                rune.master_layer(0).unwrap().width.round()
            );
        }
    }
}

#[test]
fn outlines_match_the_document_in_both_flavours() {
    let font = build_demo_font();
    let ttf = build_ttf(&font, 0).unwrap();
    let otf = build_otf(&font, 0).unwrap();
    let (ttf, otf) = (
        ttf_parser::Face::parse(&ttf, 0).unwrap(),
        ttf_parser::Face::parse(&otf, 0).unwrap(),
    );
    for rune in font.runes.iter() {
        let layer = rune.master_layer(0).unwrap();
        let Some((low, high)) = font.layer_bounds(layer, 0) else {
            continue;
        };
        let code = char::from_u32(rune.unicode.unwrap()).unwrap();
        for face in [&ttf, &otf] {
            let (x_min, y_min, x_max, y_max) =
                bounds(face, face.glyph_index(code).unwrap()).unwrap();
            for (value, wanted) in [
                (x_min, low.x),
                (y_min, low.y),
                (x_max, high.x),
                (y_max, high.y),
            ] {
                assert!(
                    (f64::from(value) - wanted).abs() <= 1.5,
                    "{}: {value} {wanted}",
                    rune.name
                );
            }
        }
    }
}

#[test]
fn every_code_point_of_a_rune_is_mapped() {
    let mut font = stem_font(&[("A", Some(0x41), 500.0), ("smile", Some(0x1F600), 500.0)]);
    rune(&mut font, "A").extra_unicodes = vec![0x391, 0x410];
    let bytes = build_ttf(&font, 0).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let a = face.glyph_index('A').unwrap();
    assert_eq!(face.glyph_index('Α'), Some(a));
    assert_eq!(face.glyph_index('А'), Some(a));
    assert!(face.glyph_index('\u{1F600}').is_some());
    assert_eq!(face.glyph_index('B'), None);
}

#[test]
fn italic_angles_keep_their_fraction() {
    let mut font = stem_font(&[("A", Some(0x41), 500.0)]);
    font.masters[0].italic_angle = -12.5;
    for bytes in [build_ttf(&font, 0).unwrap(), build_otf(&font, 0).unwrap()] {
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        assert!(
            (face.italic_angle() + 12.5).abs() < 0.001,
            "{}",
            face.italic_angle()
        );
        let hhea = table(&bytes, b"hhea").unwrap();
        let slope = f64::from(word(hhea, 20)) / f64::from(word(hhea, 18));
        assert!(
            (slope - 12.5f64.to_radians().tan()).abs() < 0.001,
            "{slope}"
        );
    }
}

#[test]
fn the_version_is_the_same_in_all_tables() {
    let mut font = stem_font(&[("A", Some(0x41), 500.0)]);
    font.version_major = 2;
    font.version_minor = 3;
    let bytes = build_ttf(&font, 0).unwrap();
    let head = table(&bytes, b"head").unwrap();
    let revision = f64::from(u32::from_be_bytes(head[4..8].try_into().unwrap())) / 65_536.0;
    assert_eq!(format!("{revision:.3}"), "2.003");
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert_eq!(name(&face, 5).unwrap(), "Version 2.003");
    assert!(name(&face, 3).unwrap().starts_with("2.003;"));
}

#[test]
fn announced_scripts_follow_the_characters() {
    let font = stem_font(&[("alpha", Some(0x3B1), 500.0), ("beta", Some(0x3B2), 500.0)]);
    let bytes = build_ttf(&font, 0).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let ranges = face.tables().os2.unwrap().unicode_ranges();
    assert!(ranges.contains_char('α'));
    assert!(!ranges.contains_char('A'));
    let os2 = table(&bytes, b"OS/2").unwrap();
    assert_eq!(
        os2[78..86],
        [0, 0, 0, 8, 0, 0, 0, 0],
        "Greek code page only"
    );
}

#[test]
fn names_group_styles_into_families() {
    let font = two_masters(stem_font(&[("A", Some(0x41), 500.0)]));
    let mut light = font.clone();
    light.masters[0].name = "Light Italic".to_string();
    let bytes = build_ttf(&light, 0).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    for (id, wanted) in [
        (1, "Aster Light"),
        (2, "Italic"),
        (4, "Aster Light Italic"),
        (6, "Aster-LightItalic"),
        (16, "Aster"),
        (17, "Light Italic"),
    ] {
        assert_eq!(name(&face, id).as_deref(), Some(wanted), "{id}");
    }
    assert!(face.is_italic() && !face.is_bold());
    let bytes = build_otf(&font, 1).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert!(face.is_bold());
    assert_eq!(
        name(&face, 16),
        None,
        "Regular and Bold need no extra names"
    );
    assert_eq!(face.weight().to_number(), 800);
}

#[test]
fn metadata_can_be_left_out() {
    let mut font = build_demo_font();
    font.designer = "Somebody".to_string();
    let bytes = build_ttf(&font, 0).unwrap();
    assert!(name(&ttf_parser::Face::parse(&bytes, 0).unwrap(), 9).is_some());
    font.export_settings.include_metadata = false;
    let bytes = build_ttf(&font, 0).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert!(name(&face, 9).is_none() && name(&face, 1).is_some());
}

#[test]
fn custom_parameters_reach_the_font() {
    let mut font = stem_font(&[("A", Some(0x41), 500.0)]);
    parameter(&mut font, "vendorID", "ABC");
    parameter(&mut font, "typoLineGap", "123");
    parameter(&mut font, "winAscent", "1111");
    parameter(&mut font, "underlineThickness", "40");
    parameter(&mut font, "trademark", "Aster ist eine Marke");
    let bytes = build_ttf(&font, 0).unwrap();
    let os2 = table(&bytes, b"OS/2").unwrap();
    assert_eq!(&os2[58..62], b"ABC ");
    assert_eq!((word(os2, 72), word(os2, 74)), (123, 1111));
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert_eq!(face.underline_metrics().unwrap().thickness, 40);
    assert_eq!(name(&face, 7).as_deref(), Some("Aster ist eine Marke"));
    parameter(&mut font, "hheaAscender", "hoch");
    assert!(build_ttf(&font, 0).unwrap_err().contains("hheaAscender"));
}

#[test]
fn unusable_documents_are_refused() {
    let mut font = stem_font(&[("A", Some(0x41), 500.0)]);
    font.units_per_em = 20_000.0;
    assert!(build_ttf(&font, 0).is_err());
    font.masters.clear();
    assert!(build_otf(&font, 0).is_err());
}

#[test]
fn hints_become_instructions_and_stems() {
    let mut font = stem_font(&[("H", Some(0x48), 500.0)]);
    let plain = build_ttf(&font, 0).unwrap();
    layer(&mut font, "H", 0).hints = vec![
        Hint::new(HintAxis::Vertical, 125.0, 250.0),
        Hint::new(HintAxis::Horizontal, 0.0, 0.0),
    ];
    let hinted = build_ttf(&font, 0).unwrap();
    assert_eq!(word(table(&plain, b"maxp").unwrap(), 26), 0);
    // Two points per edge: align the baseline, then both sides of the stem.
    let code = [
        0x00, 0xB0, 0, 0x2F, 0xB0, 3, 0x3C, 0x30, 0x01, 0xB0, 0, 0x2F, 0xB0, 1, 0x3C, 0xB0, 2,
        0xDC, 0xB0, 3, 0x3C, 0x31,
    ];
    let glyf = table(&hinted, b"glyf").unwrap();
    assert!(
        usize::from(word(table(&hinted, b"maxp").unwrap(), 26)) == code.len(),
        "{:?}",
        &glyf[glyf.len() - 60..]
    );
    let face = ttf_parser::Face::parse(&hinted, 0).unwrap();
    let glyph = face.glyph_index('H').unwrap();
    assert_eq!(bounds(&face, glyph), Some((125.0, 0.0, 375.0, 700.0)));
    let otf = build_otf(&font, 0).unwrap();
    let face = ttf_parser::Face::parse(&otf, 0).unwrap();
    assert_eq!(bounds(&face, glyph), Some((125.0, 0.0, 375.0, 700.0)));
    assert_eq!(face.glyph_hor_advance(glyph), Some(500));
}

// ---------------------------------------------------------------------------
// Layers
// ---------------------------------------------------------------------------

#[test]
fn masks_clip_and_hidden_layers_stay_empty() {
    let mut font = stem_font(&[("A", Some(0x41), 600.0)]);
    let id = font.take_id();
    let mut mask = Layer::new_master(id, "Mask", 0, 600.0);
    mask.mask = true;
    mask.shapes = vec![Shape::Path {
        path: RPath::rectangle(200.0, 100.0, 100.0, 100.0),
    }];
    rune(&mut font, "A").layers.push(mask);
    let drawn = |font: &Font| -> Vec<Option<(f32, f32, f32, f32)>> {
        [build_ttf(font, 0).unwrap(), build_otf(font, 0).unwrap()]
            .iter()
            .map(|bytes| {
                let face = ttf_parser::Face::parse(bytes, 0).unwrap();
                let glyph = face.glyph_index('A').unwrap();
                assert_eq!(face.glyph_hor_advance(glyph), Some(600));
                bounds(&face, glyph)
            })
            .collect()
    };
    assert_eq!(drawn(&font), [Some((200.0, 100.0, 300.0, 200.0)); 2]);
    rune(&mut font, "A")
        .layers
        .last_mut()
        .unwrap()
        .shapes
        .clear();
    assert_eq!(drawn(&font), [None; 2], "an empty mask hides everything");
    rune(&mut font, "A").layers.pop();
    layer(&mut font, "A", 0).visible = false;
    assert_eq!(drawn(&font), [None; 2], "a hidden layer is not exported");
}

#[test]
fn color_layers_keep_the_drawing_in_the_text_color() {
    let mut font = stem_font(&[("A", Some(0x41), 600.0)]);
    rune(&mut font, "A").color = crate::model::RuneColor::Red;
    let plain = build_ttf(&font, 0).unwrap();
    assert!(
        table(&plain, b"COLR").is_none(),
        "labels are not colours of the font"
    );
    let id = font.take_id();
    let mut color = layer(&mut font, "A", 0).clone();
    color.id = id;
    color.kind = LayerKind::Color;
    color.color = Some("#1ab84e".to_string());
    rune(&mut font, "A").layers.push(color);
    let bytes = build_ttf(&font, 0).unwrap();
    let colr = table(&bytes, b"COLR").unwrap();
    assert_eq!(
        (word(colr, 2), word(colr, 12)),
        (1, 2),
        "one glyph with two layers"
    );
    let a = word(colr, 14);
    assert_eq!((word(colr, 20), word(colr, 22)), (a, 0xFFFF));
    assert_eq!(
        table(&bytes, b"CPAL").unwrap()[14..],
        [0x4E, 0xB8, 0x1A, 255]
    );
}

// ---------------------------------------------------------------------------
// Features
// ---------------------------------------------------------------------------

#[test]
fn feature_reports_count_rules_and_reject_mistakes() {
    let mut font = build_demo_font();
    for code in [
        "feature liga { sub H I by A; sub H by I; } liga;",
        "sub H I by A; sub H by I;",
    ] {
        font.features.clear();
        feature(&mut font, "liga", code);
        let report = feature_report(&font).unwrap();
        assert_eq!(
            (
                report.features,
                report.single_substitutions,
                report.ligatures
            ),
            (1, 1, 1)
        );
        assert_eq!(report.tags, ["liga"]);
    }
    for code in ["sub Missing by H;", "sub H I by A"] {
        font.features[0].code = code.to_string();
        assert!(feature_report(&font).is_err(), "{code}");
        assert!(build_ttf(&font, 0).is_err(), "{code}");
    }
}

#[test]
fn names_turn_into_features() {
    let mut font = stem_font(&[
        ("f", Some(0x66), 300.0),
        ("i", Some(0x69), 200.0),
        ("f_i", None, 450.0),
        ("f_f_i", None, 700.0),
        ("f.ss01", None, 310.0),
    ]);
    for bytes in [build_ttf(&font, 0).unwrap(), build_otf(&font, 0).unwrap()] {
        assert_eq!(shaped_names(&bytes, "fi ffi"), "f_i .notdef f_f_i");
    }
    assert_eq!(feature_report(&font).unwrap().automatic, ["liga", "ss01"]);
    // Manual code replaces the generated one.
    feature(&mut font, "liga", "sub f f by f.ss01;");
    let bytes = build_ttf(&font, 0).unwrap();
    assert_eq!(shaped_names(&bytes, "ffi"), "f.ss01 i");
    font.features[0].code += "\n# Automatic Code";
    let bytes = build_ttf(&font, 0).unwrap();
    assert_eq!(shaped_names(&bytes, "fi"), "f_i");
}

#[test]
fn runes_that_are_not_exported_do_not_break_the_generated_features() {
    let mut font = stem_font(&[
        ("f", Some(0x66), 300.0),
        ("i", Some(0x69), 200.0),
        ("f_i", None, 450.0),
    ]);
    rune(&mut font, "i").export = false;
    let bytes = build_ttf(&font, 0).unwrap();
    assert!(table(&bytes, b"GSUB").is_none());
}

#[test]
fn contextual_rules_shape_text() {
    let mut font = stem_font(&[
        ("a", Some(0x61), 300.0),
        ("b", Some(0x62), 300.0),
        ("c", Some(0x63), 300.0),
        ("a.alt", None, 350.0),
    ]);
    feature(
        &mut font,
        "calt",
        "ignore sub c a' b; sub [a b] a' [b c] by a.alt; sub b' c a by c;",
    );
    let bytes = build_ttf(&font, 0).unwrap();
    assert_eq!(shaped_names(&bytes, "babcab"), "b a.alt c c a b");
}

#[test]
fn kerning_prefers_the_more_specific_pair() {
    let mut font = stem_font(&[
        ("A", Some(0x41), 600.0),
        ("T", Some(0x54), 500.0),
        ("V", Some(0x56), 550.0),
        ("o", Some(0x6F), 400.0),
        ("e", Some(0x65), 400.0),
    ]);
    for name in ["T", "V"] {
        rune(&mut font, name).left_group = "T".to_string();
    }
    for name in ["o", "e"] {
        rune(&mut font, name).right_group = "o".to_string();
    }
    for entry in [
        pair("T", "o", -80.0, true, true),
        pair("V", "o", -50.0, false, true),
        pair("V", "e", 0.0, false, false),
        pair("A", "V", -30.0, false, false),
    ] {
        font.kerning.push(entry);
    }
    for (left, right) in [
        ("T", "o"),
        ("T", "e"),
        ("V", "o"),
        ("V", "e"),
        ("A", "V"),
        ("A", "T"),
    ] {
        let wanted = font.kerning_value(left, right);
        for bytes in [build_ttf(&font, 0).unwrap(), build_otf(&font, 0).unwrap()] {
            let width = font.rune_by_name(left).unwrap().base_width(0);
            let advance = f64::from(advances(&bytes, &format!("{left}{right}"))[0]);
            assert_eq!(advance, width + wanted, "{left}{right}");
        }
    }
}

#[test]
fn default_kerning_reaches_every_pair_without_a_rule() {
    let mut font = stem_font(&[
        ("A", Some(0x41), 600.0),
        ("T", Some(0x54), 500.0),
        ("V", Some(0x56), 550.0),
        ("o", Some(0x6F), 400.0),
        ("e", Some(0x65), 400.0),
        ("n", Some(0x6E), 400.0),
        ("space", Some(0x20), 250.0),
        // Private-use code points keep the shaper from treating these two
        // by their Unicode properties; only the document decides.
        ("acutecomb", Some(0xE001), 200.0),
        ("zero", Some(0xE000), 0.0),
    ]);
    rune(&mut font, "space").category = Category::Separator;
    rune(&mut font, "acutecomb").category = Category::Mark;
    layer(&mut font, "zero", 0).shapes.clear();
    for name in ["T", "V"] {
        rune(&mut font, name).left_group = "T".to_string();
    }
    for name in ["o", "e"] {
        rune(&mut font, name).right_group = "o".to_string();
    }
    for entry in [
        pair("T", "o", -80.0, true, true),
        pair("V", "o", -50.0, false, true),
        pair("V", "e", 0.0, false, false),
        pair("A", "V", -30.0, false, false),
        pair("n", "n", 0.0, false, false),
    ] {
        font.kerning.push(entry);
    }
    font.default_kerning = -15.0;

    assert_eq!(font.kerning_value("o", "A"), -15.0, "no rule: the default");
    assert_eq!(font.kerning_value("V", "e"), 0.0, "an explicit zero wins");
    assert_eq!(font.kerning_value("n", "n"), 0.0, "an explicit zero wins");
    assert_eq!(font.kerning_value("T", "o"), -80.0, "the group wins");
    let names = ["A", "T", "V", "o", "e", "n", "space", "acutecomb", "zero"];
    let text = |name: &str| match name {
        "space" => " ".to_string(),
        "acutecomb" => "\u{E001}".to_string(),
        "zero" => "\u{E000}".to_string(),
        other => other.to_string(),
    };
    for bytes in [build_ttf(&font, 0).unwrap(), build_otf(&font, 0).unwrap()] {
        for left in names {
            for right in names {
                let wanted = font.kerning_value(left, right);
                let width = font.rune_by_name(left).unwrap().base_width(0);
                let advance =
                    f64::from(advances(&bytes, &format!("{}{}", text(left), text(right)))[0]);
                assert_eq!(advance, width + wanted, "{left} {right}");
            }
        }
    }

    // Without a default the export is unchanged.
    font.default_kerning = 0.0;
    let bytes = build_ttf(&font, 0).unwrap();
    assert_eq!(advances(&bytes, "oA")[0], 400);
}

/// Random kerning, groups and default kerning: the exported font kerns every
/// pair exactly as the document does.
#[test]
fn exported_kerning_matches_the_document_for_random_setups() {
    // Private-use code points keep the shaper from treating the glyphs by
    // their Unicode properties.
    let names = ["A", "B", "C", "D", "E", "F", "space", "mark", "empty"];
    let code = |index: usize| 0xE000 + index as u32;
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for round in 0..300 {
        let runes: Vec<(&str, Option<u32>, f64)> = names
            .iter()
            .enumerate()
            .map(|(index, name)| (*name, Some(code(index)), 400.0 + 10.0 * index as f64))
            .collect();
        let mut font = stem_font(&runes);
        rune(&mut font, "space").category = Category::Separator;
        rune(&mut font, "mark").category = Category::Mark;
        layer(&mut font, "empty", 0).width = 0.0;
        layer(&mut font, "empty", 0).shapes.clear();
        let groups = ["", "", "g1", "g2"];
        for name in names {
            let left = groups[random(groups.len())].to_string();
            let right = groups[random(groups.len())].to_string();
            let entry = rune(&mut font, name);
            entry.left_group = left;
            entry.right_group = right;
        }
        for _ in 0..random(12) {
            let (left_is_group, right_is_group) = (random(2) == 0, random(2) == 0);
            let side = |is_group: bool, pick: usize| {
                if is_group {
                    ["g1", "g2"][pick % 2].to_string()
                } else {
                    names[pick % names.len()].to_string()
                }
            };
            let entry = pair(
                &side(left_is_group, random(names.len())),
                &side(right_is_group, random(names.len())),
                [0.0, -40.0, 25.0, -70.0][random(4)],
                left_is_group,
                right_is_group,
            );
            if !font.kerning.iter().any(|pair| pair.same_key(&entry)) {
                font.kerning.push(entry);
            }
        }
        font.default_kerning = [0.0, 0.0, -15.0][random(3)];
        for (flavour, bytes) in [
            ("ttf", build_ttf(&font, 0).unwrap()),
            ("otf", build_otf(&font, 0).unwrap()),
        ] {
            for (a, left) in names.iter().enumerate() {
                for (b, right) in names.iter().enumerate() {
                    let wanted = font.kerning_value(left, right);
                    let width = font.rune_by_name(left).unwrap().base_width(0);
                    let text: String = [code(a), code(b)]
                        .iter()
                        .filter_map(|c| char::from_u32(*c))
                        .collect();
                    let advance = f64::from(advances(&bytes, &text)[0]);
                    assert_eq!(
                        advance,
                        width + wanted,
                        "round {round} {flavour}: {left} {right}\nkerning {:?}\ndefault {}\ngroups {:?}",
                        font.kerning,
                        font.default_kerning,
                        font.runes
                            .iter()
                            .map(|rune| (&rune.name, &rune.left_group, &rune.right_group))
                            .collect::<Vec<_>>(),
                    );
                }
            }
        }
    }
}

#[test]
fn marks_attach_to_letters_ligatures_and_other_marks() {
    let mut font = stem_font(&[
        ("a", Some(0x61), 400.0),
        ("b", Some(0x62), 400.0),
        ("a_b", None, 800.0),
        ("gravecomb", Some(0x300), 200.0),
        ("adieresis", Some(0xE4), 400.0),
        ("dieresiscomb", Some(0x308), 300.0),
    ]);
    for name in ["gravecomb", "dieresiscomb"] {
        rune(&mut font, name).category = Category::Mark;
        layer(&mut font, name, 0).anchors =
            vec![anchor("_top", 100.0, 500.0), anchor("top", 100.0, 700.0)];
    }
    layer(&mut font, "a", 0).anchors = vec![anchor("top", 200.0, 520.0)];
    layer(&mut font, "a_b", 0).anchors =
        vec![anchor("top_1", 200.0, 520.0), anchor("top_2", 600.0, 720.0)];
    let mut mark = Component::new("dieresiscomb");
    mark.transform = Affine::translate(100.0, 20.0);
    layer(&mut font, "adieresis", 0).shapes = vec![
        Shape::Component {
            component: Component::new("a"),
        },
        Shape::Component { component: mark },
    ];
    let bytes = build_ttf(&font, 0).unwrap();
    // The offset starts behind the letter, whose advance has to be undone.
    let text = shape(&bytes, "a\u{300}", &[]);
    assert_eq!(text[1].0, "gravecomb");
    assert_eq!((text[1].2, text[1].3), (200 - 100 - 400, 20));
    let text = shape(&bytes, "a\u{308}\u{300}", &[]);
    assert_eq!(text[0].0, "adieresis");
    assert_eq!(text[1].3, 220, "sits on the dieresis inside the composite");
    let text = shape(&bytes, "ab\u{300}", &[]);
    assert_eq!(text[0].0, "a_b");
    assert_eq!((text[1].2, text[1].3), (600 - 100 - 800, 220));
    let text = shape(&bytes, "b\u{300}\u{300}", &[]);
    assert_eq!(text[2].3 - text[1].3, 200, "stacked marks");
}

/// Imported fonts keep their mark, mark-to-mark and ligature anchors, so a
/// re-exported font places marks where the original did (#38).
#[test]
fn imported_fonts_keep_their_anchors() {
    let mut font = stem_font(&[
        ("a", Some(0x61), 400.0),
        ("b", Some(0x62), 400.0),
        ("a_b", None, 800.0),
        ("gravecomb", Some(0x300), 200.0),
        ("dieresiscomb", Some(0x308), 300.0),
        ("cedillacomb", Some(0x327), 200.0),
        // Unencoded: only GDEF and the mark lookups say it is a mark.
        ("gravecomb.case", None, 200.0),
    ]);
    for name in ["gravecomb", "dieresiscomb", "gravecomb.case"] {
        rune(&mut font, name).category = Category::Mark;
        layer(&mut font, name, 0).anchors =
            vec![anchor("_top", 100.0, 500.0), anchor("top", 100.0, 700.0)];
    }
    rune(&mut font, "cedillacomb").category = Category::Mark;
    layer(&mut font, "cedillacomb", 0).anchors = vec![anchor("_bottom", 100.0, 0.0)];
    layer(&mut font, "a", 0).anchors =
        vec![anchor("top", 200.0, 520.0), anchor("bottom", 210.0, 0.0)];
    layer(&mut font, "b", 0).anchors = vec![anchor("top", 180.0, 700.0)];
    layer(&mut font, "a_b", 0).anchors =
        vec![anchor("top_1", 200.0, 520.0), anchor("top_2", 600.0, 720.0)];
    let texts = [
        "a\u{300}",
        "b\u{308}\u{300}",
        "ab\u{300}",
        "a\u{327}\u{300}",
        "b\u{300}\u{300}",
    ];
    for bytes in [build_ttf(&font, 0).unwrap(), build_otf(&font, 0).unwrap()] {
        let imported = crate::fontimport::import_bytes(&bytes, "Marks").unwrap();
        let anchors = |name: &str| -> Vec<(String, f64, f64)> {
            let mut anchors: Vec<_> = imported
                .rune_by_name(name)
                .unwrap()
                .master_layer(0)
                .unwrap()
                .anchors
                .iter()
                .map(|anchor| (anchor.name.clone(), anchor.pos.x, anchor.pos.y))
                .collect();
            anchors.sort_by(|a, b| a.0.cmp(&b.0));
            anchors
        };
        let named = |name: &str, x: f64, y: f64| (name.to_string(), x, y);
        assert_eq!(
            anchors("a"),
            vec![named("bottom", 210.0, 0.0), named("top", 200.0, 520.0)]
        );
        assert_eq!(
            anchors("gravecomb"),
            vec![named("_top", 100.0, 500.0), named("top", 100.0, 700.0)]
        );
        assert_eq!(anchors("cedillacomb"), vec![named("_bottom", 100.0, 0.0)]);
        assert_eq!(
            anchors("a_b"),
            vec![named("top_1", 200.0, 520.0), named("top_2", 600.0, 720.0)]
        );
        assert_eq!(
            imported.rune_by_name("gravecomb").unwrap().category,
            Category::Mark
        );
        let case = imported.rune_by_name("gravecomb.case").unwrap();
        assert_eq!(case.unicode, None);
        assert_eq!(
            case.category,
            Category::Mark,
            "the mark lookups make it a mark"
        );
        assert_eq!(anchors("gravecomb.case")[0], named("_top", 100.0, 500.0));
        let again = build_ttf(&imported, 0).unwrap();
        for text in texts {
            assert_eq!(
                shape(&bytes, text, &[]),
                shape(&again, text, &[]),
                "{text:?}"
            );
        }
    }
}

#[test]
fn stylistic_sets_carry_their_name() {
    let mut font = stem_font(&[("a", Some(0x61), 300.0), ("a.ss01", None, 350.0)]);
    feature(
        &mut font,
        "ss01",
        "featureNames { name \"Einstöckiges a\"; }; sub a by a.ss01;",
    );
    let bytes = build_ttf(&font, 0).unwrap();
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert_eq!(name(&face, 256).as_deref(), Some("Einstöckiges a"));
}

// ---------------------------------------------------------------------------
// Variable fonts and instances
// ---------------------------------------------------------------------------

#[test]
fn variable_fonts_reproduce_the_masters_and_everything_between() {
    let font = two_masters(stem_font(&[
        ("A", Some(0x41), 500.0),
        ("o", Some(0x6F), 400.0),
    ]));
    let bytes = build_variable_ttf(&font).unwrap();
    assert_eq!(checksum(&bytes), CHECKSUM_MAGIC);
    let mut face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let axis = face.variation_axes().get(0).unwrap();
    assert_eq!(
        (axis.min_value, axis.def_value, axis.max_value),
        (400.0, 400.0, 800.0)
    );
    let glyph = face.glyph_index('A').unwrap();
    for (weight, advance, right) in [
        (400.0, 500, 375.0),
        (600.0, 550, 425.0),
        (800.0, 600, 475.0),
    ] {
        face.set_variation(Tag::from_bytes(b"wght"), weight)
            .unwrap();
        assert_eq!(face.glyph_hor_advance(glyph), Some(advance), "{weight}");
        assert_eq!(bounds(&face, glyph).unwrap().2, right, "{weight}");
    }
    for tag in [b"STAT", b"HVAR", b"gvar", b"fvar"] {
        assert!(table(&bytes, tag).is_some());
    }
}

#[test]
fn intermediate_layers_bend_the_interpolation() {
    let mut font = two_masters(stem_font(&[
        ("A", Some(0x41), 500.0),
        ("B", Some(0x42), 500.0),
    ]));
    let id = font.take_id();
    let mut middle = layer(&mut font, "A", 0).clone();
    middle.id = id;
    middle.kind = LayerKind::Intermediate;
    middle.condition = "{600}".to_string();
    middle.width = 900.0;
    rune(&mut font, "A").layers.push(middle);
    let bytes = build_variable_ttf(&font).unwrap();
    let mut face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let (a, b) = (
        face.glyph_index('A').unwrap(),
        face.glyph_index('B').unwrap(),
    );
    for (weight, wide, plain) in [
        (400.0, 500, 500),
        (500.0, 700, 525),
        (600.0, 900, 550),
        (800.0, 600, 600),
    ] {
        face.set_variation(Tag::from_bytes(b"wght"), weight)
            .unwrap();
        assert_eq!(face.glyph_hor_advance(a), Some(wide), "{weight}");
        assert_eq!(face.glyph_hor_advance(b), Some(plain), "{weight}");
    }
}

#[test]
fn alternate_layers_replace_the_glyph_inside_their_range() {
    let mut font = two_masters(stem_font(&[
        ("dollar", Some(0x24), 500.0),
        ("f", Some(0x66), 300.0),
    ]));
    for master in 0..2 {
        let id = font.take_id();
        let mut alternate = layer(&mut font, "dollar", master).clone();
        alternate.id = id;
        alternate.kind = LayerKind::Alternate;
        alternate.condition = "[wght>=700]".to_string();
        alternate.width = 999.0;
        rune(&mut font, "dollar").layers.push(alternate);
    }
    let bytes = build_variable_ttf(&font).unwrap();
    let advance = |weight: f32| shape(&bytes, "$", &[(b"wght", weight)])[0].1;
    assert_eq!(advance(400.0), 500);
    assert_eq!(advance(699.0), 575);
    assert_eq!(advance(700.0), 999);
    assert_eq!(advance(800.0), 999);
}

#[test]
fn anchors_move_with_the_design_space() {
    let mut font = stem_font(&[("a", Some(0x61), 400.0), ("gravecomb", Some(0x300), 200.0)]);
    rune(&mut font, "gravecomb").category = Category::Mark;
    layer(&mut font, "gravecomb", 0).anchors = vec![anchor("_top", 100.0, 500.0)];
    layer(&mut font, "a", 0).anchors = vec![anchor("top", 200.0, 500.0)];
    let mut font = two_masters(font);
    layer(&mut font, "a", 1).anchors[0].pos.y = 600.0;
    let bytes = build_variable_ttf(&font).unwrap();
    for (weight, offset) in [(400.0, 0), (600.0, 50), (800.0, 100)] {
        assert_eq!(
            shape(&bytes, "a\u{300}", &[(b"wght", weight)])[1].3,
            offset,
            "{weight}"
        );
    }
}

#[test]
fn vertical_metrics_vary_with_the_masters() {
    let mut font = two_masters(stem_font(&[("x", Some(0x78), 500.0)]));
    font.masters[1].x_height = font.masters[0].x_height + 40.0;
    let bytes = build_variable_ttf(&font).unwrap();
    let mut face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let regular = face.x_height().unwrap();
    face.set_variation(Tag::from_bytes(b"wght"), 800.0).unwrap();
    assert_eq!(face.x_height(), Some(regular + 40));
}

#[test]
fn incompatible_masters_are_named() {
    let mut font = two_masters(stem_font(&[("A", Some(0x41), 500.0)]));
    layer(&mut font, "A", 1).shapes.push(stem(0.0, 10.0));
    assert!(build_variable_ttf(&font).unwrap_err().contains('A'));
    let single = stem_font(&[("A", Some(0x41), 500.0)]);
    assert!(build_variable_ttf(&single).is_err());
}

#[test]
fn instances_are_exported_as_static_fonts() {
    let mut font = two_masters(stem_font(&[("A", Some(0x41), 500.0)]));
    let index = font.add_instance();
    font.instances[index].name = "Semibold".to_string();
    font.instances[index].weight = 600.0;
    for flavour in [Flavour::TrueType, Flavour::Cff] {
        let bytes = build_instance(&font, index, flavour).unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        let glyph = face.glyph_index('A').unwrap();
        assert_eq!(face.glyph_hor_advance(glyph), Some(550));
        assert_eq!(bounds(&face, glyph).unwrap().2, 425.0);
        assert_eq!(face.weight().to_number(), 600);
        assert_eq!(name(&face, 17).as_deref(), Some("Semibold"));
        assert!(!face.is_variable());
    }
    // The variable font offers the same instance.
    let bytes = build_variable_ttf(&font).unwrap();
    let fvar = table(&bytes, b"fvar").unwrap();
    assert_eq!(word(fvar, 12), 1);
    let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
    assert_eq!(name(&face, word(fvar, 36)).as_deref(), Some("Semibold"));
    assert_eq!(
        name(&face, word(fvar, 44)).as_deref(),
        Some("Aster-Semibold")
    );
    font.instances[index].weight = 900.0;
    assert!(build_variable_ttf(&font).unwrap_err().contains("Semibold"));
}

/// Skips a CFF INDEX and returns its items.
fn cff_index(data: &[u8], at: usize) -> (Vec<&[u8]>, usize) {
    let count = usize::from(word(data, at));
    if count == 0 {
        return (Vec::new(), at + 2);
    }
    let size = usize::from(data[at + 2]);
    let offset = |i: usize| {
        let start = at + 3 + i * size;
        data[start..start + size]
            .iter()
            .fold(0usize, |value, byte| value << 8 | usize::from(*byte))
    };
    let base = at + 3 + (count + 1) * size - 1;
    let items = (0..count)
        .map(|i| &data[base + offset(i)..base + offset(i + 1)])
        .collect();
    (items, base + offset(count))
}

/// The operands of each operator of a CFF DICT (integers only, reals as 0).
fn cff_dict(data: &[u8]) -> Vec<(u16, Vec<i32>)> {
    let (mut out, mut operands, mut at) = (Vec::new(), Vec::new(), 0);
    while at < data.len() {
        let byte = data[at];
        match byte {
            0..=21 => {
                let operator = if byte == 12 {
                    at += 1;
                    1200 + u16::from(data[at])
                } else {
                    u16::from(byte)
                };
                out.push((operator, std::mem::take(&mut operands)));
                at += 1;
            }
            28 => {
                operands.push(i32::from(i16::from_be_bytes([data[at + 1], data[at + 2]])));
                at += 3;
            }
            29 => {
                operands.push(i32::from_be_bytes([
                    data[at + 1],
                    data[at + 2],
                    data[at + 3],
                    data[at + 4],
                ]));
                at += 5;
            }
            30 => {
                while data[at] & 0x0F != 0x0F && data[at] >> 4 != 0x0F {
                    at += 1;
                }
                operands.push(0);
                at += 1;
            }
            32..=246 => {
                operands.push(i32::from(byte) - 139);
                at += 1;
            }
            247..=250 => {
                operands.push((i32::from(byte) - 247) * 256 + i32::from(data[at + 1]) + 108);
                at += 2;
            }
            _ => {
                operands.push(-(i32::from(byte) - 251) * 256 - i32::from(data[at + 1]) - 108);
                at += 2;
            }
        }
    }
    out
}

/// BlueValues and OtherBlues of an exported CFF font, as absolute edges.
fn blues(bytes: &[u8]) -> (Vec<i32>, Vec<i32>) {
    let cff = table(bytes, b"CFF ").unwrap();
    let (_, after_names) = cff_index(cff, usize::from(cff[2]));
    let (top, _) = cff_index(cff, after_names);
    let top = cff_dict(top[0]);
    let private = &top.iter().find(|(operator, _)| *operator == 18).unwrap().1;
    let (size, offset) = (private[0] as usize, private[1] as usize);
    let private = cff_dict(&cff[offset..offset + size]);
    let absolute = |operator: u16| -> Vec<i32> {
        let deltas = private
            .iter()
            .find(|(op, _)| *op == operator)
            .map_or(Vec::new(), |(_, v)| v.clone());
        deltas
            .iter()
            .scan(0, |sum, delta| {
                *sum += delta;
                Some(*sum)
            })
            .collect()
    };
    (absolute(6), absolute(7))
}

/// Roadmap 8: CFF fonts carry alignment zones, automatic ones from the
/// vertical metrics or those set by hand, and overlapping zones are left out.
#[test]
fn cff_fonts_carry_alignment_zones() {
    let mut font = stem_font(&[("H", Some(0x48), 600.0)]);
    let master = &mut font.masters[0];
    (
        master.descender,
        master.x_height,
        master.cap_height,
        master.ascender,
    ) = (-250.0, 500.0, 700.0, 750.0);
    let bytes = build_otf(&font, 0).unwrap();
    assert_eq!(
        blues(&bytes),
        (vec![-16, 0, 500, 516, 700, 716, 750, 766], vec![-266, -250])
    );
    font.masters[0].alignment_zones = vec![
        AlignmentZone {
            position: 0.0,
            size: -12.0,
        },
        AlignmentZone {
            position: 520.0,
            size: 14.0,
        },
        // Overlaps the zone below and is dropped.
        AlignmentZone {
            position: 530.0,
            size: 10.0,
        },
        AlignmentZone {
            position: -200.0,
            size: -12.0,
        },
        AlignmentZone {
            position: 690.0,
            size: 40.0,
        },
    ];
    let bytes = build_otf(&font, 0).unwrap();
    assert_eq!(
        blues(&bytes),
        (vec![-12, 0, 520, 534, 690, 730], vec![-212, -200])
    );
    // The tall zone needs a smaller BlueScale than the default.
    let cff = table(&bytes, b"CFF ").unwrap();
    assert!(cff.windows(2).any(|pair| pair == [12, 9]));
}
