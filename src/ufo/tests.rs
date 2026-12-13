use std::path::PathBuf;

use super::*;
use crate::demo::build_demo_font;
use crate::model::{
    Affine, Anchor, Category, ComponentSemantic, CustomParameter, Guide, GuideAxis, RPath,
    RuneColor, Shape, P,
};

/// A folder that disappears with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("runes-ufo-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn round_trip(font: &Font) -> Font {
    let folder = Folder::new();
    let target = export(font, &folder.0.join("Test.ufo")).unwrap();
    import(&target).unwrap()
}

fn rune<'a>(font: &'a mut Font, name: &str) -> &'a mut Rune {
    font.runes
        .iter_mut()
        .find(|rune| rune.name == name)
        .unwrap()
}

fn same_outline(a: &crate::model::Layer, b: &crate::model::Layer) -> bool {
    let points = |layer: &crate::model::Layer| -> Vec<(P, bool)> {
        let paths = layer.shapes.iter().filter_map(|shape| match shape {
            Shape::Path { path } => Some(&path.nodes),
            Shape::Component { .. } => None,
        });
        paths
            .flatten()
            .flat_map(|node| [node.pos, node.hin, node.hout].map(|point| (point, node.smooth)))
            .collect()
    };
    let (a, b) = (points(a), points(b));
    a.len() == b.len()
        && a.iter()
            .zip(&b)
            .all(|(a, b)| a.0.dist(b.0) < 1e-5 && a.1 == b.1)
}

#[test]
fn outlines_metrics_and_names_survive() {
    let mut font = build_demo_font();
    font.designer = "Müller & Söhne".to_string();
    font.version_minor = 7;
    font.masters[0].italic_angle = -12.5;
    font.masters[0].weight = 350.0;
    font.custom_parameters.push(CustomParameter {
        name: "typoLineGap".to_string(),
        value: "90".to_string(),
    });
    font.custom_parameters.push(CustomParameter {
        name: "fsType".to_string(),
        value: "260".to_string(),
    });
    let copy = round_trip(&font);
    assert_eq!(copy.family_name, font.export_settings.family(&font));
    assert_eq!(
        (copy.designer.as_str(), copy.version_minor),
        (font.designer.as_str(), 7)
    );
    assert_eq!(copy.custom_parameters, font.custom_parameters);
    let (a, b) = (&copy.masters[0], &font.masters[0]);
    assert_eq!(
        (a.italic_angle, a.weight, a.x_height),
        (b.italic_angle, b.weight, b.x_height)
    );
    assert_eq!(copy.runes.len(), font.runes.len());
    for (copy, rune) in copy.runes.iter().zip(font.runes.iter()) {
        assert_eq!((&copy.name, copy.unicode), (&rune.name, rune.unicode));
        assert_eq!(
            (copy.category, &copy.script),
            (rune.category, &rune.script),
            "{}",
            rune.name
        );
        let (copy, layer) = (copy.master_layer(0).unwrap(), rune.master_layer(0).unwrap());
        assert_eq!(copy.width, layer.width, "{}", rune.name);
        // Files keep six decimals.
        assert!(same_outline(copy, layer), "{}", rune.name);
    }
}

#[test]
fn details_of_a_rune_survive() {
    let mut font = build_demo_font();
    let a = rune(&mut font, "A");
    a.extra_unicodes = vec![0x391, 0x410];
    a.color = RuneColor::Purple;
    a.note = "Spitze prüfen".to_string();
    a.tags = vec!["fertig".to_string()];
    a.alt_names = vec!["A.alt".to_string(), "uni0041".to_string()];
    a.lsb_key = "=H".to_string();
    a.production_name = "Alpha".to_string();
    a.export = false;
    a.category = Category::Symbol;
    let layer = a.master_layer_mut(0).unwrap();
    layer.anchors = vec![Anchor {
        name: "top".to_string(),
        pos: P::new(250.5, 700.0),
    }];
    layer.guides = vec![Guide {
        pos: P::new(0.0, 320.0),
        angle: 0.0,
        axis: GuideAxis::Horizontal,
        name: "Querstrich".to_string(),
        global: false,
        locked: false,
    }];
    let (copy, a) = (round_trip(&font), font.rune_by_name("A").unwrap().clone());
    let copy = copy.rune_by_name("A").unwrap();
    assert_eq!(copy.extra_unicodes, a.extra_unicodes);
    assert_eq!(copy.alt_names, a.alt_names);
    assert_eq!(
        (copy.color, &copy.note, &copy.tags),
        (a.color, &a.note, &a.tags)
    );
    assert_eq!(
        (&copy.lsb_key, &copy.production_name),
        (&a.lsb_key, &a.production_name)
    );
    assert_eq!((copy.export, copy.category), (false, Category::Symbol));
    let (copy, layer) = (copy.master_layer(0).unwrap(), a.master_layer(0).unwrap());
    assert_eq!(
        (&copy.anchors, &copy.guides),
        (&layer.anchors, &layer.guides)
    );
}

#[test]
fn names_that_only_differ_in_case_get_their_own_files() {
    let mut font = Font::new("Case");
    for (name, width) in [
        ("A", 100.0),
        ("a", 200.0),
        ("AE", 300.0),
        ("ae", 400.0),
        ("con", 500.0),
    ] {
        let id = font.take_id();
        font.add_rune(Rune::new(id, name, None));
        font.runes
            .last_mut()
            .unwrap()
            .master_layer_mut(0)
            .unwrap()
            .width = width;
    }
    let copy = round_trip(&font);
    let widths = |font: &Font| -> Vec<(String, f64)> {
        font.runes
            .iter()
            .map(|rune| (rune.name.clone(), rune.master_layer(0).unwrap().width))
            .collect()
    };
    assert_eq!(widths(&copy), widths(&font));
}

#[test]
fn kerning_keeps_groups_and_fractions() {
    let mut font = build_demo_font();
    rune(&mut font, "A").left_group = "A".to_string();
    rune(&mut font, "o").right_group = "round".to_string();
    font.kerning.clear();
    for (left, right, value, left_is_group, right_is_group) in [
        ("A", "round", -40.5, true, true),
        ("T", "o", -60.0, false, false),
        ("A", "T", 0.0, false, false),
    ] {
        font.kerning.push(KerningPair {
            left: left.to_string(),
            right: right.to_string(),
            value,
            left_is_group,
            right_is_group,
        });
    }
    let folder = Folder::new();
    let target = export(&font, &folder.0.join("Kerning.ufo")).unwrap();
    let text = std::fs::read_to_string(target.join("kerning.plist")).unwrap();
    assert!(
        text.contains("<real>-40.5</real>") && text.contains("<integer>-60</integer>"),
        "{text}"
    );
    let copy = import(&target).unwrap();
    for pair in font.kerning.iter() {
        assert!(copy.kerning.contains(pair), "{pair:?}");
    }
    assert_eq!(copy.rune_by_name("A").unwrap().left_group, "A");
    assert_eq!(copy.rune_by_name("o").unwrap().right_group, "round");
}

#[test]
fn default_kerning_travels_in_the_lib() {
    let mut font = build_demo_font();
    let folder = Folder::new();
    let target = export(&font, &folder.0.join("Plain.ufo")).unwrap();
    let lib = std::fs::read_to_string(target.join("lib.plist")).unwrap();
    assert!(!lib.contains("com.runes.defaultKerning"), "{lib}");
    assert_eq!(import(&target).unwrap().default_kerning, 0.0);

    font.default_kerning = -12.0;
    let target = export(&font, &folder.0.join("Default.ufo")).unwrap();
    let lib = std::fs::read_to_string(target.join("lib.plist")).unwrap();
    assert!(lib.contains("com.runes.defaultKerning"), "{lib}");
    assert_eq!(import(&target).unwrap().default_kerning, -12.0);
}

#[test]
fn smart_components_keep_their_meaning_and_look_right_elsewhere() {
    let mut font = build_demo_font();
    if let Shape::Component { component } =
        &mut rune(&mut font, "colon").master_layer_mut(0).unwrap().shapes[0]
    {
        component.semantic = ComponentSemantic::Cap;
        component.anchor = "top".to_string();
        component.transform = Affine::scale(2.0, 1.0);
    }
    let folder = Folder::new();
    let target = export(&font, &folder.0.join("Smart.ufo")).unwrap();
    let copy = import(&target).unwrap();
    assert_eq!(
        copy.rune_by_name("colon")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .shapes,
        font.rune_by_name("colon")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .shapes
    );
    // Without the private data the component is drawn without distortion.
    let file = target.join("glyphs").join("colon.glif");
    let text = std::fs::read_to_string(&file).unwrap();
    let (before, rest) = text.split_once("  <lib>").unwrap();
    let after = rest.split_once("</lib>").unwrap().1;
    std::fs::write(&file, format!("{before}{after}")).unwrap();
    let plain = import(&target).unwrap();
    let bounds = |font: &Font| {
        let layer = font.rune_by_name("colon").unwrap().master_layer(0).unwrap();
        font.layer_bounds(layer, 0).unwrap()
    };
    let ((low, high), (wanted_low, wanted_high)) = (bounds(&plain), bounds(&font));
    assert!(low.sub(wanted_low).len() < 0.01 && high.sub(wanted_high).len() < 0.01);
}

#[test]
fn masks_and_hidden_layers_are_resolved() {
    let mut font = build_demo_font();
    let id = font.take_id();
    let mut mask = Layer::new_master(id, "Mask", 0, 600.0);
    mask.mask = true;
    mask.shapes = vec![Shape::Path {
        path: RPath::rectangle(100.0, 100.0, 200.0, 200.0),
    }];
    rune(&mut font, "A").layers.push(mask);
    rune(&mut font, "H").master_layer_mut(0).unwrap().visible = false;
    let copy = round_trip(&font);
    let (low, high) = copy
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .bbox()
        .unwrap();
    assert!(low.x >= 99.9 && low.y >= 99.9 && high.x <= 300.1 && high.y <= 300.1);
    assert!(copy
        .rune_by_name("H")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .shapes
        .is_empty());
}

#[test]
fn features_are_split_into_entries_and_generated_ones_left_out() {
    let mut font = build_demo_font();
    for name in ["H_I", "o.ss01"] {
        let id = font.take_id();
        font.add_rune(Rune::new(id, name, None));
    }
    font.features = vec![
        FontFeature {
            tag: "calt".to_string(),
            code: "sub A' H by E;".to_string(),
        },
        FontFeature {
            tag: "smcp".to_string(),
            code: "@low = [n o];\nfeature smcp {\n  sub @low by A;\n} smcp;".to_string(),
        },
    ];
    let folder = Folder::new();
    let target = export(&font, &folder.0.join("Features.ufo")).unwrap();
    let text = std::fs::read_to_string(target.join("features.fea")).unwrap();
    assert!(
        text.contains("sub H I by H_I;"),
        "other programs need the rules: {text}"
    );
    let copy = import(&target).unwrap();
    let tags: Vec<&str> = copy
        .features
        .iter()
        .map(|feature| feature.tag.as_str())
        .collect();
    assert_eq!(tags, ["calt", "smcp"]);
    assert!(copy.features[1].code.starts_with("@low"));
    assert_eq!(
        crate::opentype::feature_report(&copy).unwrap(),
        crate::opentype::feature_report(&font).unwrap()
    );
}

/// The UFO gets the same generated rules as a font Runes builds itself: an
/// empty feature does not hold them back, and manual code that asks for the
/// automatic code keeps it.
#[test]
fn generated_ligatures_reach_the_ufo_like_the_font() {
    let mut font = build_demo_font();
    for name in ["H_I", "H_O", "o.ss01"] {
        let id = font.take_id();
        font.add_rune(Rune::new(id, name, None));
    }
    for code in [
        String::new(),
        format!(
            "sub H H by H_O;\n{}",
            crate::opentype::AUTOMATIC_CODE_MARKER
        ),
    ] {
        font.features = vec![FontFeature {
            tag: "liga".to_string(),
            code,
        }];
        let folder = Folder::new();
        let target = export(&font, &folder.0.join("Features.ufo")).unwrap();
        let text = std::fs::read_to_string(target.join("features.fea")).unwrap();
        assert!(text.contains("sub H I by H_I;"), "{text}");
        let copy = import(&target).unwrap();
        assert_eq!(
            crate::opentype::feature_report(&copy).unwrap(),
            crate::opentype::feature_report(&font).unwrap(),
            "{text}"
        );
    }
}

#[test]
fn families_become_a_designspace_and_come_back() {
    let mut font = build_demo_font();
    font.axes.weight = true;
    font.masters[0].name = "Regular".to_string();
    font.masters[0].weight = 400.0;
    let axis = font.add_custom_axis();
    font.axes.custom[axis].tag = "SOFT".to_string();
    font.axes.custom[axis].name = "Softness".to_string();
    (
        font.axes.custom[axis].min,
        font.axes.custom[axis].default,
        font.axes.custom[axis].max,
    ) = (0.0, 0.0, 100.0);
    font.masters[0].custom_axis_values = vec![0.0];
    let bold = font.duplicate_master(0).unwrap();
    font.masters[bold].name = "Bold".to_string();
    font.masters[bold].weight = 800.0;
    font.masters[bold].custom_axis_values = vec![100.0];
    rune(&mut font, "A").master_layer_mut(bold).unwrap().width = 777.0;
    let instance = font.add_instance();
    font.instances[instance].name = "Semibold".to_string();
    font.instances[instance].weight = 600.0;
    font.instances[instance].axes = vec![50.0];

    let folder = Folder::new();
    let file = export(&font, &folder.0).unwrap();
    assert!(file.extension().unwrap() == "designspace" && file.is_file());
    assert!(
        export(&font, &folder.0).is_err(),
        "existing files are never replaced"
    );
    for path in [file.as_path(), folder.0.as_path()] {
        let copy = import(path).unwrap();
        let masters = |font: &Font| -> Vec<(String, f64, Vec<f64>)> {
            font.masters
                .iter()
                .map(|master| {
                    (
                        master.name.clone(),
                        master.weight,
                        master.custom_axis_values.clone(),
                    )
                })
                .collect()
        };
        assert_eq!(masters(&copy), masters(&font));
        assert_eq!(copy.axes.custom, font.axes.custom);
        assert_eq!(
            copy.rune_by_name("A")
                .unwrap()
                .master_layer(1)
                .unwrap()
                .width,
            777.0
        );
        assert_eq!(
            (copy.instances[0].weight, copy.instances[0].axes[0]),
            (600.0, 50.0)
        );
        assert!(crate::opentype::build_variable_ttf(&copy).is_ok());
    }
}

#[test]
fn design_coordinates_are_translated() {
    let folder = Folder::new();
    for (name, width) in [("Light", 300.0), ("Bold", 500.0)] {
        let mut font = build_demo_font();
        rune(&mut font, "A").master_layer_mut(0).unwrap().width = width;
        export(&font, &folder.0.join(format!("{name}.ufo"))).unwrap();
    }
    folder.write(
        "F.designspace",
        "<designspace format='5.0'><axes><axis tag='wght' name='Weight' minimum='100' maximum='900' \
         default='100'><map input='100' output='20'/><map input='900' output='180'/></axis></axes>\
         <sources><source filename='Light.ufo'><location><dimension name='Weight' xvalue='20'/></location></source>\
         <source filename='Bold.ufo'><location><dimension name='Weight' xvalue='180'/></location></source></sources>\
         <instances><instance stylename='Medium'><location><dimension name='Weight' xvalue='100'/>\
         </location></instance></instances></designspace>",
    );
    let font = import(&folder.0.join("F.designspace")).unwrap();
    assert_eq!(
        (font.masters[0].weight, font.masters[1].weight),
        (100.0, 900.0)
    );
    assert_eq!(font.instances[0].weight, 500.0);
}

#[test]
fn packages_of_other_programs_are_understood() {
    let folder = Folder::new();
    folder.write(
        "fontinfo.plist",
        "<plist><dict><key>familyName</key><string>Alt &amp; Neu</string><key>unitsPerEm</key><integer>2048</integer></dict></plist>",
    );
    folder.write(
        "groups.plist",
        "<plist><dict><key>@MMK_L_A</key><array><string>A</string></array><key>irgendwas</key><array><string>A</string></array></dict></plist>",
    );
    folder.write(
        "kerning.plist",
        "<plist><dict><key>@MMK_L_A</key><dict><key>V</key><real>-12.5</real></dict></dict></plist>",
    );
    // No contents.plist: the names come from the files.
    folder.write(
        "glyphs/A_.glif",
        "<glyph name='A'><advance width='600'/><outline><contour><point x='0' y='0' type='line'/>\
         <point x='600' y='0' type='line'/><point x='300' y='700' type='line'/></contour></outline></glyph>",
    );
    let font = import(&folder.0).unwrap();
    assert_eq!(
        (font.family_name.as_str(), font.units_per_em),
        ("Alt & Neu", 2048.0)
    );
    assert_eq!(font.rune_by_name("A").unwrap().left_group, "A");
    assert_eq!(
        (font.kerning[0].value, font.kerning[0].left_is_group),
        (-12.5, true)
    );
    assert_eq!(
        font.rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .shapes
            .len(),
        1
    );
}

#[test]
fn damaged_packages_are_reported_instead_of_losing_data() {
    let font = build_demo_font();
    for (file, text) in [
        ("kerning.plist", "<plist><dict>"),
        ("glyphs/contents.plist", "nichts"),
        ("glyphs/A_.glif", "<glyph name='A'>"),
        (
            "metainfo.plist",
            "<plist><dict><key>formatVersion</key><integer>9</integer></dict></plist>",
        ),
    ] {
        let folder = Folder::new();
        export(&font, &folder.0).unwrap();
        assert!(import(&folder.0).is_ok());
        folder.write(file, text);
        assert!(import(&folder.0).is_err(), "{file}");
    }
    let empty = Folder::new();
    assert!(import(&empty.0).is_err());
}

#[test]
fn exports_go_into_a_package_inside_a_used_folder() {
    let font = build_demo_font();
    let folder = Folder::new();
    folder.write("keep.txt", "keep");
    let target = export(&font, &folder.0).unwrap();
    assert!(target.starts_with(&folder.0) && target != folder.0);
    assert!(import(&target).is_ok());
    assert!(
        export(&font, &folder.0).is_err(),
        "the package already exists"
    );
    assert_eq!(
        std::fs::read_to_string(folder.0.join("keep.txt")).unwrap(),
        "keep"
    );
}

/// A write that fails halfway leaves no partial package behind, so the next
/// export into the same place succeeds (#41).
#[test]
fn failed_exports_leave_nothing_behind() {
    let single = build_demo_font();
    let mut family = build_demo_font();
    family.duplicate_master(0).unwrap();
    family.masters[1].name = "Bold".to_string();
    family.axes.weight = true;
    family.masters[1].weight = 700.0;
    for (font, fail_at) in [(&single, 5), (&family, 3), (&family, usize::MAX - 1)] {
        let folder = Folder::new();
        let target = folder.0.join("Test.ufo");
        let mut count = 0usize;
        let total = std::cell::Cell::new(0usize);
        // Count first, so the last write (the designspace) can fail too.
        let scratch = Folder::new();
        let counted = export_with(font, &scratch.0, |_, _| {
            total.set(total.get() + 1);
            Ok(())
        });
        assert!(total.get() > 1, "{counted:?}");
        let fail_at = fail_at.min(total.get() - 1);
        let result = export_with(font, &target, |path, bytes| {
            count += 1;
            if count > fail_at {
                return Err(std::io::Error::other("disk full"));
            }
            write_atomically(path, bytes)
        });
        assert!(result.is_err());
        let left: Vec<_> = std::fs::read_dir(&folder.0)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert!(
            left.is_empty() || left == [std::ffi::OsString::from("Test.ufo")],
            "{left:?}"
        );
        assert!(std::fs::read_dir(&target).map_or(true, |mut entries| entries.next().is_none()));
        let written = export(font, &target).expect("the next export is not blocked");
        assert!(import(&written).is_ok());
    }
}

/// Glyph names are unique in a UFO; a second glyph of the same name is an
/// error instead of being dropped without a word (#39).
#[test]
fn duplicate_glyph_names_are_reported() {
    let folder = Folder::new();
    let glyph = "<glyph name='A'><advance width='600'/></glyph>";
    folder.write("glyphs/A_.glif", glyph);
    folder.write("glyphs/A_copy.glif", glyph);
    let error = import(&folder.0).unwrap_err();
    assert!(error.contains("A"), "{error}");
}

/// A glyph in two kerning groups of one side keeps the first group of
/// `groups.plist`, and the import says so (#40).
#[test]
fn glyphs_in_two_kerning_groups_are_reported() {
    let folder = Folder::new();
    folder.write(
        "groups.plist",
        "<plist><dict>\
         <key>public.kern1.round</key><array><string>O</string><string>C</string></array>\
         <key>public.kern1.other</key><array><string>O</string></array>\
         <key>public.kern2.round</key><array><string>O</string></array>\
         </dict></plist>",
    );
    folder.write(
        "kerning.plist",
        "<plist><dict><key>public.kern1.round</key><dict><key>V</key><integer>-30</integer></dict>\
         <key>public.kern1.other</key><dict><key>V</key><integer>-90</integer></dict></dict></plist>",
    );
    for name in ["O", "C", "V"] {
        folder.write(
            &format!("glyphs/{name}_.glif"),
            &format!("<glyph name='{name}'><advance width='600'/></glyph>"),
        );
    }
    let (font, warnings) = import_reporting(&folder.0).unwrap();
    assert_eq!(font.rune_by_name("O").unwrap().left_group, "round");
    assert_eq!(font.rune_by_name("O").unwrap().right_group, "round");
    assert_eq!(font.kerning_value("O", "V"), -30.0);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("public.kern1.other"), "{warnings:?}");
}

/// Random groups, exceptions and default kerning come back from a UFO with
/// the same value for every pair.
#[test]
fn random_kerning_survives_a_ufo() {
    let names = ["H", "I", "O", "n", "o", "space"];
    let mut seed = 0x51_7cc1_b727_220au64;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for round in 0..12 {
        let mut font = build_demo_font();
        font.kerning.clear();
        for rune in font.runes.iter_mut() {
            let group = |pick: usize| ["", "a", "b"][pick].to_string();
            rune.left_group = if names.contains(&rune.name.as_str()) {
                group(random(3))
            } else {
                String::new()
            };
            rune.right_group = if names.contains(&rune.name.as_str()) {
                group(random(3))
            } else {
                String::new()
            };
        }
        for _ in 0..random(10) {
            let (left_is_group, right_is_group) = (random(2) == 0, random(2) == 0);
            let side = |is_group: bool, pick: usize| {
                if is_group {
                    ["a", "b"][pick % 2]
                } else {
                    names[pick % names.len()]
                }
                .to_string()
            };
            let entry = crate::model::KerningPair {
                left: side(left_is_group, random(names.len())),
                right: side(right_is_group, random(names.len())),
                value: [0.0, -40.0, 25.0][random(3)],
                left_is_group,
                right_is_group,
            };
            if !font.kerning.iter().any(|pair| pair.same_key(&entry)) {
                font.kerning.push(entry);
            }
        }
        font.default_kerning = [0.0, -15.0][random(2)];
        let copy = round_trip(&font);
        for left in names {
            for right in names {
                assert_eq!(
                    copy.kerning_value(left, right),
                    font.kerning_value(left, right),
                    "round {round}: {left} {right}"
                );
            }
        }
    }
}

/// Roadmap 8: alignment zones set by hand travel as PostScript blue values;
/// automatic ones are not written and stay automatic.
#[test]
fn alignment_zones_travel_as_blue_values() {
    let mut font = build_demo_font();
    assert!(round_trip(&font).masters[0].alignment_zones.is_empty());
    let zones = vec![
        crate::model::AlignmentZone {
            position: -220.0,
            size: -14.0,
        },
        crate::model::AlignmentZone {
            position: 0.0,
            size: -12.0,
        },
        crate::model::AlignmentZone {
            position: 520.0,
            size: 14.0,
        },
        crate::model::AlignmentZone {
            position: 700.0,
            size: 16.0,
        },
    ];
    font.masters[0].alignment_zones = zones.clone();
    assert_eq!(
        round_trip(&font).masters[0].alignment_zones.len(),
        zones.len()
    );
    let mut back = round_trip(&font).masters[0].alignment_zones.clone();
    back.sort_by(|a, b| a.position.total_cmp(&b.position));
    assert_eq!(back, zones);
}

#[test]
fn serifs_on_nodes_survive_a_ufo_and_are_drawn_in_it() {
    let mut font = build_demo_font();
    let mut doc = crate::document::Document::new(font);
    let serif = doc.add_serif_rune();
    let (id, layer) = {
        let rune = doc.font.rune_by_name("A").unwrap();
        (rune.id, rune.layers[0].id)
    };
    assert_eq!(doc.attach_serif(id, layer, &[(0, 1), (0, 2)], &serif), 2);
    assert!(doc.scale_serifs(id, layer, &[(0, 1)], 0.7));
    font = doc.font;

    let folder = Folder::new();
    let target = export(&font, &folder.0.join("Test.ufo")).unwrap();
    let back = import(&target).unwrap();
    let (a, b) = (
        &font.rune_by_name("A").unwrap().layers[0],
        &back.rune_by_name("A").unwrap().layers[0],
    );
    assert!(same_outline(a, b));
    let serifs = |layer: &crate::model::Layer| -> Vec<_> {
        layer
            .serifs()
            .map(|(key, serif)| (key, serif.clone()))
            .collect()
    };
    assert_eq!(serifs(a), serifs(b));

    // Another program moved a point: its outline wins, without the serifs.
    let file = std::fs::read_dir(target.join("glyphs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.file_name().unwrap().to_string_lossy() == "A_.glif")
        .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let start = text.find("<point x=\"").unwrap() + "<point x=\"".len();
    let end = start + text[start..].find('"').unwrap();
    let moved = format!("{}1234{}", &text[..start], &text[end..]);
    std::fs::write(&file, moved).unwrap();
    let back = import(&target).unwrap();
    let edited = &back.rune_by_name("A").unwrap().layers[0];
    assert_eq!(edited.serifs().count(), 0);
    let nodes = |layer: &crate::model::Layer| match &layer.shapes[0] {
        Shape::Path { path } => path.nodes.len(),
        Shape::Component { .. } => 0,
    };
    assert!(nodes(edited) > nodes(a), "the drawn serifs stay as nodes");
}
