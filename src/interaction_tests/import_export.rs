//! Font export and import through the real dialogs: OpenType, CFF, UFO,
//! Glyphs sources and variable fonts.

use super::*;

#[test]
fn release_audit_full_journey_survives_restart_and_exports() {
    use ttf_parser::Face;

    fn collect_diffs(
        a: &serde_json::Value,
        b: &serde_json::Value,
        path: &str,
        out: &mut Vec<String>,
    ) {
        if out.len() >= 6 || a == b {
            return;
        }
        match (a, b) {
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                for (key, value) in a {
                    match b.get(key) {
                        Some(other) => collect_diffs(value, other, &format!("{path}.{key}"), out),
                        None => out.push(format!("{path}.{key}: only in saved model")),
                    }
                }
                for key in b.keys() {
                    if !a.contains_key(key) {
                        out.push(format!("{path}.{key}: only in reopened model"));
                    }
                }
            }
            (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
                if a.len() != b.len() {
                    out.push(format!("{path}: lengths {} != {}", a.len(), b.len()));
                }
                for (index, (value, other)) in a.iter().zip(b).enumerate() {
                    collect_diffs(value, other, &format!("{path}[{index}]"), out);
                }
            }
            _ => out.push(format!("{path}: {a} != {b}")),
        }
    }

    let project = sample_path("release-audit.runes");
    let exported = sample_path("release-audit.ttf");

    // First session: create from the start window, add a rune, edit geometry,
    // undo/redo, and save through the real shortcuts.
    let mut first = Ui::new();
    first.click("Neu aus Runensätzen…");
    assert!(matches!(first.app.modal, Modal::NewDocument(_)));
    first.click("Dokument erstellen");
    assert_eq!(first.app.mode, Mode::Font);
    let initial_count = first.app.doc.as_ref().unwrap().font.runes.len();

    first.click("menu.rune");
    first.click("Rune hinzufügen");
    first.frame();
    assert_eq!(
        first.app.doc.as_ref().unwrap().font.runes.len(),
        initial_count + 1,
        "the Rune menu adds a glyph"
    );

    first.double_click("rune.period");
    first.key(Key::R, Modifiers::default());
    let (_, view) = first.canvas_view();
    first.drag(
        view.to_screen(P::new(80.0, 0.0)),
        view.to_screen(P::new(400.0, 560.0)),
        Modifiers::default(),
    );
    first.key(Key::V, Modifiers::default());
    let before = first.node_pos(0, 0);
    let from = view.to_screen(before);
    first.drag(
        from,
        Pos2::new(from.x + 24.0, from.y - 18.0),
        Modifiers::default(),
    );
    let edited = first.node_pos(0, 0);
    assert!((edited.x - before.x).abs() > 1.0, "the node moved");

    first.key(Key::Z, command());
    assert!((first.node_pos(0, 0).x - before.x).abs() < 1e-9);
    first.key(Key::Z, command_shift());
    assert!((first.node_pos(0, 0).x - edited.x).abs() < 1e-9);

    first.app.dialogs.set_save(&project);
    first.key(Key::S, command_shift());
    assert!(project.exists(), "Save As writes the project");
    assert!(!first.app.doc.as_ref().unwrap().dirty);
    first.app.doc.as_mut().unwrap().font.sync_sidebearings();
    let expected_font = first.app.doc.as_ref().unwrap().font.clone();
    drop(first);

    // Second session: the application is gone. Open the project again through
    // the real Ctrl+O path and verify that every persisted field comes back.
    let mut second = Ui::new();
    second.app.dialogs.set_open(&project);
    second.key(Key::O, command());
    assert_eq!(second.app.mode, Mode::Font);
    let reopened = second.app.doc.as_ref().unwrap();
    if reopened.font != expected_font {
        let mut diffs = Vec::new();
        collect_diffs(
            &serde_json::to_value(&expected_font).unwrap(),
            &serde_json::to_value(&reopened.font).unwrap(),
            "font",
            &mut diffs,
        );
        panic!("reopened font differs: {diffs:#?}");
    }
    assert_eq!(reopened.path.as_deref(), Some(project.as_path()));
    assert!(!reopened.dirty);
    assert!(second.app.editor.tabs.is_empty(), "stale tabs were cleared");
    assert!(
        second.app.font_view.selected.is_empty(),
        "old selection was cleared"
    );

    second.open_edit("period");
    assert!((second.node_pos(0, 0).x - edited.x).abs() < 1e-9);
    assert!((second.node_pos(0, 0).y - edited.y).abs() < 1e-9);

    // Export the restored project through the real export dialog.
    second.app.actions.push(Action::ExportFont);
    second.frame();
    second.frame();
    second.app.dialogs.set_save(&exported);
    second.click("export.ttf");
    assert!(matches!(second.app.modal, Modal::None));
    let bytes = std::fs::read(&exported).expect("exported TTF exists");
    let face = Face::parse(&bytes, 0).expect("ttf-parser reads the export");
    assert_eq!(
        face.units_per_em() as f64,
        expected_font.units_per_em.round()
    );
    let gid = face.glyph_index('A').expect("A is in cmap");
    let width = second
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .expect("A master layer")
        .width;
    assert_eq!(
        face.glyph_hor_advance(gid).unwrap() as f64,
        width.round(),
        "exported advance matches the restored layer width"
    );
    assert!(
        !second.app.doc.as_ref().unwrap().dirty,
        "export is read-only"
    );

    let _ = std::fs::remove_file(project);
    let _ = std::fs::remove_file(exported);
}

#[test]
fn open_type_export_dialog_writes_a_static_ttf_and_document_roundtrips() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));
    ui.click("fontinfo.tab.exports");
    ui.click("fontinfo.export.metadata");
    ui.click(crate::i18n::t("Done"));
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .export_settings
            .include_metadata
    );

    ui.key(Key::Z, command());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .export_settings
            .include_metadata
    );
    ui.key(Key::Z, command_shift());
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .export_settings
            .include_metadata
    );

    let document_path = sample_path("open-type-export.runes");
    ui.app.dialogs.set_save(&document_path);
    ui.key(Key::S, command_shift());
    assert!(document_path.exists(), "Save As writes the document");
    ui.app.open_path(document_path.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .export_settings
            .include_metadata
    );

    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::ExportFont(_)));
    ui.frame();
    let ttf_path = sample_path("Runes-Test.ttf");
    ui.app.dialogs.set_save(&ttf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&ttf_path).expect("exported TTF");
    assert_eq!(&bytes[..4], &[0, 1, 0, 0], "TrueType scaler type");
    for tag in [b"head", b"glyf", b"loca", b"cmap", b"name"] {
        assert!(
            bytes.windows(4).any(|window| window == tag),
            "missing {} table",
            String::from_utf8_lossy(tag)
        );
    }
    assert!(!ui.app.doc.as_ref().unwrap().dirty, "export is read-only");

    let _ = std::fs::remove_file(&ttf_path);
    let _ = std::fs::remove_file(&document_path);
}

#[test]
fn cff_export_and_open_type_import_work_through_the_real_dialogs() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    ui.click("export.format.cff");
    assert!(matches!(
        ui.app.modal,
        Modal::ExportFont(ref state)
            if state.request.flavour == crate::opentype::Flavour::Cff
                && matches!(state.request.scope, crate::fontexport::Scope::Master(_))
    ));
    let otf_path = sample_path("Runes-Test.otf");
    ui.app.dialogs.set_save(&otf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&otf_path).expect("exported OTF");
    assert_eq!(&bytes[..4], b"OTTO", "OpenType/CFF scaler type");
    assert!(bytes.windows(4).any(|window| window == b"CFF "));
    assert!(!bytes.windows(4).any(|window| window == b"glyf"));

    ui.app.dialogs.set_open(&otf_path);
    ui.app.actions.push(Action::ImportOpenType);
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported document");
    assert!(doc.dirty, "an imported font is unsaved");
    assert!(doc.font.rune_by_name("A").is_some());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .shapes
            .len()
            > 0
    );
    let _ = std::fs::remove_file(&otf_path);
}

#[test]
fn ufo_export_and_import_work_through_the_real_dialogs() {
    let mut ui = Ui::new();
    ui.open_demo();
    let ufo = sample_path("Runes-Test.ufo");
    let _ = std::fs::remove_dir_all(&ufo);
    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ExportUfo);
    ui.frame();
    assert!(ufo.join("metainfo.plist").exists());
    assert!(ufo.join("glyphs").join("contents.plist").exists());

    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ImportUfo);
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported UFO");
    assert!(doc.dirty);
    assert!(doc.font.rune_by_name("A").is_some());
    let _ = std::fs::remove_dir_all(&ufo);
}

#[test]
fn glyphs_sources_open_as_unsaved_documents() {
    const SOURCE: &str = r#"{
.formatVersion = 3;
axes = ({name = Weight; tag = wght;});
familyName = "Moved \"Over\"";
fontMaster = (
{axesValues = (300); id = m1; name = Light;},
{axesValues = (700); id = m2; name = Bold;}
);
glyphs = (
{glyphname = H; unicode = 72; layers = (
{layerId = m1; width = 600; shapes = ({closed = 1; nodes = ((500,0,l),(500,700,l),(100,700,l),(100,0,l));});},
{layerId = m2; width = 640; shapes = ({closed = 1; nodes = ((540,0,l),(540,700,l),(100,700,l),(100,0,l));});}
);},
{glyphname = Hbar; layers = ({layerId = m1; width = 600; shapes = ({ref = H;});});}
);
}"#;
    let mut ui = Ui::new();
    ui.open_demo();
    let path = sample_path("Runes-Interaction.glyphs");
    std::fs::write(&path, SOURCE).unwrap();
    ui.app.open_path(path.clone());
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported Glyphs source");
    assert!(doc.dirty, "an imported source is unsaved");
    assert!(doc.path.is_none(), "saving must not overwrite the source");
    assert_eq!(doc.font.family_name, "Moved \"Over\"");
    assert_eq!(doc.font.masters.len(), 2);
    let names: Vec<&str> = doc
        .font
        .runes
        .iter()
        .map(|rune| rune.name.as_str())
        .collect();
    assert_eq!(names, ["H", "Hbar"]);
    let h = doc.font.rune_by_name("H").unwrap();
    assert_eq!(h.unicode, Some(0x48));
    assert_eq!((h.base_width(0), h.base_width(1)), (600.0, 640.0));
    assert_eq!(ui.app.mode, Mode::Font);

    // A broken source leaves the open document alone and says why.
    std::fs::write(&path, "{ familyName = ;").unwrap();
    ui.app.open_path(path.clone());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        "Moved \"Over\""
    );
    assert!(ui
        .app
        .toast
        .as_ref()
        .is_some_and(|(text, _)| text.contains("Zeile 1")));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runes_document_roundtrips_after_cff_and_ufo_exports() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.frame();
    ui.scroll_into_view("Sicherungsebene hinzufügen");
    ui.click("Sicherungsebene hinzufügen");
    let rune_id = ui.app.editor.current().unwrap().rune_id;
    let backup_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .rune(rune_id)
        .unwrap()
        .layers
        .iter()
        .find(|layer| layer.kind == crate::model::LayerKind::Backup)
        .map(|layer| layer.id)
        .expect("backup layer");
    ui.click(&format!("layer.mask.{backup_id}"));

    let expected_font = ui.app.doc.as_ref().unwrap().font.clone();
    let dirty_before = ui.app.doc.as_ref().unwrap().dirty;
    let expected = DocumentFile::wrap(expected_font.clone())
        .to_json()
        .expect("serialize before export");

    let otf = sample_path("after-exports.otf");
    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    ui.click("export.format.cff");
    ui.app.dialogs.set_save(&otf);
    ui.click("export.ttf");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().dirty,
        dirty_before,
        "CFF export does not change the dirty state"
    );

    let ufo = sample_path("After-Exports.ufo");
    let _ = std::fs::remove_dir_all(&ufo);
    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ExportUfo);
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().dirty,
        dirty_before,
        "UFO export does not change the dirty state"
    );
    assert_eq!(expected_font, ui.app.doc.as_ref().unwrap().font);

    let runes_path = sample_path("after-exports.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&runes_path)
        .expect("save after exports");
    let reopened = Document::open(&runes_path).expect("reopen after exports");
    assert_eq!(
        DocumentFile::wrap(reopened.font.clone()).to_json().unwrap(),
        expected,
        "the .runes document round-trips unchanged after CFF and UFO export"
    );
    let layer = reopened.layer(rune_id, backup_id).expect("mask layer");
    assert!(layer.mask, "the mask survives the round-trip");

    let _ = std::fs::remove_file(&otf);
    let _ = std::fs::remove_dir_all(&ufo);
    let _ = std::fs::remove_file(&runes_path);
}

#[test]
fn variable_export_dialog_writes_fvar_gvar_and_document_roundtrips() {
    let mut ui = Ui::new();
    ui.open_demo();

    // Create a second master and a custom axis through the real Font Info UI.
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.duplicate");
    ui.frame();
    ui.click(crate::i18n::t("Done"));
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    ui.key(Key::I, command());
    ui.click("fontinfo.tab.variable");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 3) {
        ui.click("fontinfo.tab.variable");
        ui.frame();
    }
    ui.click("fontinfo.variable.axis.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Bold");
    ui.click(crate::i18n::t("Done"));
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.axes.custom.len(), 1);
        assert_eq!(doc.font.instances.len(), 1);
        assert_eq!(doc.font.instances[0].name, "Bold");
    }

    // The variable edits are one undo step; redo restores them.
    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.axes.custom.is_empty());
    assert!(ui.app.doc.as_ref().unwrap().font.instances.is_empty());
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.axes.custom.len(), 1);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.instances.len(), 1);

    // Give the second master a real design-space position and a different outline.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font.masters[1].name = "Bold".to_string();
        doc.font.masters[1].weight = 700.0;
        doc.font.masters[1].width = 125.0;
        doc.font.masters[1].custom_axis_values[0] = 1.0;
        doc.font.instances[0].weight = 700.0;
        doc.font.instances[0].width = 125.0;
        doc.font.instances[0].axes[0] = 1.0;
        let rune = doc
            .font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .expect("demo A");
        let layer = rune.master_layer_mut(1).expect("bold A layer");
        layer.width += 40.0;
        if let Some(crate::model::Shape::Path { path }) = layer.shapes.first_mut() {
            for node in &mut path.nodes {
                node.pos.x += 110.0;
            }
        }
        doc.dirty = true;
    }

    let document_path = sample_path("variable-export.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&document_path)
        .expect("save variable document");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    assert!(matches!(
        &ui.app.modal,
        Modal::ExportFont(state) if state.request.scope == crate::fontexport::Scope::Variable
    ));
    let ttf_path = sample_path("Runes-Variable.ttf");
    ui.app.dialogs.set_save(&ttf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&ttf_path).expect("variable TTF");
    assert_eq!(&bytes[..4], &[0, 1, 0, 0]);
    for tag in [b"fvar", b"gvar", b"HVAR", b"glyf", b"loca", b"head"] {
        assert!(
            bytes.windows(4).any(|window| window == tag),
            "missing {} table",
            String::from_utf8_lossy(tag)
        );
    }
    let mut face = ttf_parser::Face::parse(&bytes, 0).expect("variable font parses");
    let axes: Vec<String> = face
        .variation_axes()
        .into_iter()
        .map(|axis| axis.tag.to_string())
        .collect();
    assert_eq!(axes, ["wght", "wdth", "CSTM"]);
    let glyph = face.glyph_index('A').expect("A mapping");
    let regular = face.glyph_hor_advance(glyph).unwrap();
    let outline = face.glyph_bounding_box(glyph).unwrap();
    for (tag, value) in [(b"wght", 700.0), (b"wdth", 125.0), (b"CSTM", 1.0)] {
        face.set_variation(ttf_parser::Tag::from_bytes(tag), value)
            .unwrap();
    }
    assert_eq!(face.glyph_hor_advance(glyph), Some(regular + 40));
    assert_eq!(
        face.glyph_bounding_box(glyph).unwrap().x_min,
        outline.x_min + 110
    );
    assert!(!ui.app.doc.as_ref().unwrap().dirty, "export is read-only");

    let reopened = Document::open(&document_path).expect("reopen variable document");
    assert_eq!(reopened.font.axes.custom[0].tag, "CSTM");
    assert_eq!(reopened.font.masters[1].custom_axis_values, vec![1.0]);
    assert_eq!(reopened.font.instances[0].axes, vec![1.0]);
    assert_eq!(reopened.font.instances[0].weight, 700.0);

    let _ = std::fs::remove_file(&ttf_path);
    let _ = std::fs::remove_file(&document_path);
}
