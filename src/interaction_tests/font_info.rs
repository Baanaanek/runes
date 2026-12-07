//! Font-wide settings: font info, masters, interpolation, axes,
//! kerning and the text preview.

use super::*;

#[test]
fn the_text_preview_follows_the_drawing_and_the_design_space() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        font.axes.weight = true;
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].weight = 800.0;
        font.masters[bold].name = "Heavy".to_string();
    }
    ui.key(Key::T, command_shift());
    ui.frame();
    assert!(ui.app.proof.open && ui.app.mode == Mode::Font);
    ui.click("proof.text");
    ui.key(Key::A, command());
    ui.type_text("HoH/A q");
    assert_eq!(ui.app.proof.text, "HoH/A q");
    assert_eq!(ui.app.proof.location, [400.0]);
    ui.click("proof.place.Heavy");
    assert_eq!(ui.app.proof.location, [800.0]);
    let axis = ui.hit("proof.axis.wght");
    ui.click_at(
        Pos2::new(axis.left() + 3.0, axis.center().y),
        Modifiers::default(),
    );
    assert!(
        ui.app.proof.location[0] < 500.0,
        "{:?}",
        ui.app.proof.location
    );

    // A master that does not fit is named, and the preview goes on.
    let font = &mut ui.app.doc.as_mut().unwrap().font;
    let rune = font.runes.iter_mut().find(|rune| rune.name == "o").unwrap();
    rune.master_layer_mut(1).unwrap().shapes.pop();
    ui.frame();
    ui.frame();
    assert!(hits::get("proof.paper").is_some());

    // The window belongs to the document and makes room for dialogs.
    ui.app.actions.push(Action::FontInfo);
    ui.frame();
    ui.frame();
    assert!(hits::get("proof.paper").is_none());
    ui.key(Key::Escape, Modifiers::default());
    ui.frame();
    assert!(hits::get("proof.paper").is_some());
}

#[test]
fn a_new_em_square_scales_the_drawings_when_wanted() {
    for scale in [true, false] {
        let mut ui = Ui::new();
        ui.open_demo();
        let before = font(&ui).clone();
        ui.app.actions.push(Action::FontInfo);
        ui.frame();
        ui.frame();
        assert!(hits::get("fontinfo.scale").is_none());
        type_number(&mut ui, "fontinfo.units", &["2", "0", "0", "0"]);
        if !scale {
            ui.click("fontinfo.scale");
        }
        ui.click("Fertig");
        let factor = if scale { 2.0 } else { 1.0 };
        assert_eq!(font(&ui).units_per_em, 2000.0);
        let width = |font: &crate::model::Font| font.rune_by_name("H").unwrap().layers[0].width;
        assert_eq!(width(font(&ui)), width(&before) * factor);
        ui.key(Key::Z, command());
        assert_eq!(*font(&ui), before);
    }
}

#[test]
fn kerning_window_edits_groups_exceptions_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    let t_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("T")
        .unwrap()
        .id;
    let o_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("o")
        .unwrap()
        .id;
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == t_id)
            .unwrap()
            .left_group = "Round".to_string();
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == o_id)
            .unwrap()
            .right_group = "Round".to_string();
        doc.dirty = false;
    }
    ui.frame();

    ui.click(crate::i18n::t("Kerning"));
    assert_eq!(ui.app.mode, Mode::Kerning);
    let index = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .kerning
        .iter()
        .position(|pair| pair.left == "T" && pair.right == "o" && !pair.is_group())
        .unwrap();
    ui.click(&format!("kerning.entry.{index}"));
    assert_eq!(ui.app.kerning.left, Some(t_id));
    assert_eq!(ui.app.kerning.right, Some(o_id));

    let before = ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o");
    assert_eq!(before, -60.0);
    ui.click(crate::i18n::t("Increase kerning"));
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        before + 10.0
    );
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        before
    );

    // Group mode creates a group pair; the glyph exception still wins.
    ui.click(crate::i18n::t("Group"));
    assert!(ui.app.kerning.group_mode);
    ui.click(crate::i18n::t("Increase kerning"));
    let group = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .kerning_entry("Round", "Round", true, true)
        .cloned()
        .expect("group pair created");
    assert_eq!(group.value, 10.0);
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        -60.0,
        "the exception still overrides the group pair"
    );

    // Group names are editable in the window and undoable.
    ui.click("kerning.left_group");
    for _ in 0..5 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Top");
    ui.key(Key::Tab, Modifiers::default());
    let left_group = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .runes
        .iter()
        .find(|rune| rune.id == t_id)
        .unwrap()
        .left_group
        .clone();
    assert_eq!(left_group, "Top");
    // Leave the text field so Ctrl+Z targets the document, not the field.
    ui.click(&format!("kerning.entry.{index}"));
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .runes
            .iter()
            .find(|rune| rune.id == t_id)
            .unwrap()
            .left_group,
        "Round"
    );

    // Removing the exception falls back to the group pair; undo restores it.
    ui.click(crate::i18n::t("Pair"));
    ui.click(crate::i18n::t("Delete entry"));
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        10.0
    );
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        -60.0
    );

    // Both the exception and the group pair survive save and reopen.
    let path = sample_path("kerning.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save kerning");
    let reopened = Document::open(&path).expect("reopen kerning");
    assert_eq!(
        reopened
            .font
            .kerning_entry("T", "o", false, false)
            .unwrap()
            .value,
        -60.0
    );
    assert_eq!(
        reopened
            .font
            .kerning_entry("Round", "Round", true, true)
            .unwrap()
            .value,
        10.0
    );
    assert_eq!(reopened.font.rune_by_name("T").unwrap().left_group, "Round");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn font_info_features_are_transactional_undoable_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));

    ui.click("fontinfo.tab.features");
    ui.click("fontinfo.feature.add");
    assert!(
        ui.app.doc.as_ref().unwrap().font.features.is_empty(),
        "the draft is not written before Done"
    );
    ui.click("fontinfo.feature.0.code");
    ui.type_text("sub f i by fi;");
    ui.click(crate::i18n::t("Done"));

    let font = &ui.app.doc.as_ref().unwrap().font;
    assert_eq!(font.features.len(), 1);
    assert_eq!(font.features[0].tag, "liga");
    assert_eq!(font.features[0].code, "sub f i by fi;");
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.features.is_empty());
    ui.key(Key::Z, command_shift());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.features[0].code,
        "sub f i by fi;"
    );

    let path = sample_path("font-info-features.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save font info features");
    let reopened = Document::open(&path).expect("reopen font info features");
    assert_eq!(reopened.font.features.len(), 1);
    assert_eq!(reopened.font.features[0].tag, "liga");
    assert_eq!(reopened.font.features[0].code, "sub f i by fi;");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn font_info_exports_and_parameters_commit_as_one_undo_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());

    ui.click("fontinfo.tab.exports");
    ui.click("fontinfo.export.metadata");
    ui.click("fontinfo.tab.parameters");
    ui.click("fontinfo.parameter.add");
    ui.click("fontinfo.parameter.0.name");
    ui.type_text("vendorID");
    ui.click("fontinfo.parameter.0.value");
    ui.type_text("RNES");
    ui.click(crate::i18n::t("Done"));

    let font = &ui.app.doc.as_ref().unwrap().font;
    assert!(!font.export_settings.include_metadata);
    assert_eq!(font.custom_parameters.len(), 1);
    assert_eq!(font.custom_parameters[0].name, "vendorID");
    assert_eq!(font.custom_parameters[0].value, "RNES");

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
    assert!(ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .custom_parameters
        .is_empty());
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
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.custom_parameters[0].name,
        "vendorID"
    );

    let path = sample_path("font-info-parameters.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save font info parameters");
    let reopened = Document::open(&path).expect("reopen font info parameters");
    assert!(!reopened.font.export_settings.include_metadata);
    assert_eq!(reopened.font.custom_parameters[0].value, "RNES");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn master_management_adds_a_master_with_layers_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));

    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.add");
    // The dialog rebuilds its layout after the master list grows; let it settle
    // before pressing the new master's name field.
    ui.frame();
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters.len(),
        1,
        "the master stays in the dialog draft until Done"
    );

    ui.click("fontinfo.master.name");
    for _ in 0..6 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Bold");
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 2);
        assert_eq!(doc.font.masters[1].name, "Bold");
        assert_eq!(doc.font.master_order.len(), 2);
        for rune in &doc.font.runes {
            let layer = rune
                .master_layer(1)
                .unwrap_or_else(|| panic!("missing master layer for {}", rune.name));
            assert_eq!(layer.name, "Bold");
        }
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 1);
        assert!(doc.font.runes.iter().all(|rune| {
            rune.layers
                .iter()
                .filter(|layer| layer.kind == crate::model::LayerKind::Master)
                .count()
                == 1
        }));
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    let path = sample_path("master-management.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save master management");
    let reopened = Document::open(&path).expect("reopen master management");
    assert_eq!(reopened.font.masters.len(), 2);
    assert_eq!(reopened.font.masters[1].name, "Bold");
    assert!(reopened
        .font
        .runes
        .iter()
        .all(|rune| rune.master_layer(1).is_some()));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn interpolation_creates_a_master_with_preview_and_persists_through_undo_redo() {
    let mut ui = Ui::new();
    ui.open_demo();

    // Create the second master through the real Font Info controls.
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.duplicate");
    ui.frame();
    ui.click(crate::i18n::t("Done"));
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    // Give the copy a different shape and metrics so interpolation is visible.
    let (source_x, source_width, source_ascender) = {
        let doc = ui.app.doc.as_ref().unwrap();
        let layer = doc.font.rune_by_name("A").unwrap().master_layer(0).unwrap();
        let x = match &layer.shapes[0] {
            crate::model::Shape::Path { path } => path.nodes[0].pos.x,
            crate::model::Shape::Component { .. } => panic!("demo A starts with a path"),
        };
        (x, layer.width, doc.font.masters[0].ascender)
    };
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font.masters[1].weight = 700.0;
        doc.font.masters[1].ascender = 800.0;
        let layer = doc
            .font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(1))
            .expect("duplicated A layer");
        layer.width = source_width + 40.0;
        if let Some(crate::model::Shape::Path { path }) = layer.shapes.first_mut() {
            for node in &mut path.nodes {
                node.pos.x += 100.0;
            }
        }
        doc.dirty = true;
    }

    ui.key(Key::I, command());
    ui.click("fontinfo.tab.interpolation");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 2) {
        // The window settles its height after the first hover frame.
        ui.click("fontinfo.tab.interpolation");
        ui.frame();
    }
    if let Modal::FontInfo(state) = &ui.app.modal {
        assert_eq!(state.tab, 2, "interpolation tab must be selected");
    } else {
        panic!("font info closed unexpectedly");
    }
    ui.click("fontinfo.interpolate.name");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Semi Bold");
    ui.click("fontinfo.interpolate.create");
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters.len(),
        2,
        "the interpolated master stays in the dialog draft until Done"
    );
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 3);
        assert_eq!(doc.font.masters[2].name, "Semi Bold");
        assert_eq!(doc.font.masters[2].weight, 550.0);
        assert_eq!(
            doc.font.masters[2].ascender,
            (source_ascender + 800.0) * 0.5
        );
        let layer = doc
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(2)
            .expect("interpolated A layer");
        assert_eq!(layer.width, source_width + 20.0);
        match &layer.shapes[0] {
            crate::model::Shape::Path { path } => {
                assert_eq!(path.nodes[0].pos.x, source_x + 50.0)
            }
            crate::model::Shape::Component { .. } => panic!("expected path"),
        }
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 3);

    let path = sample_path("interpolation.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save interpolation");
    let reopened = Document::open(&path).expect("reopen interpolation");
    assert_eq!(reopened.font.masters.len(), 3);
    let layer = reopened
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(2)
        .expect("reopened interpolated A layer");
    assert_eq!(layer.width, source_width + 20.0);
    assert_eq!(layer.name, "Semi Bold");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn variable_axes_and_instances_are_editable_undoable_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.variable");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 3) {
        // The dialog settles its height after the first hover frame.
        ui.click("fontinfo.tab.variable");
        ui.frame();
    }
    if let Modal::FontInfo(state) = &ui.app.modal {
        assert_eq!(state.tab, 3, "variable tab must be selected");
    } else {
        panic!("font info closed unexpectedly");
    }

    ui.click("fontinfo.variable.instance.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Display");

    ui.click("fontinfo.variable.axis.add");
    ui.frame();
    ui.click("fontinfo.variable.axis.tag.0");
    for _ in 0..8 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("opsz");
    ui.click("fontinfo.variable.axis.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Optical size");
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.axes.custom.len(), 1);
        assert_eq!(doc.font.axes.custom[0].tag, "opsz");
        assert_eq!(doc.font.axes.custom[0].name, "Optical size");
        assert_eq!(doc.font.instances.len(), 1);
        assert_eq!(doc.font.instances[0].name, "Display");
        assert_eq!(doc.font.instances[0].axes, vec![0.0]);
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert!(doc.font.axes.custom.is_empty());
        assert!(doc.font.instances.is_empty());
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.instances.len(), 1);

    let path = sample_path("variable.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save variable space");
    let reopened = Document::open(&path).expect("reopen variable space");
    assert_eq!(reopened.font.axes.custom.len(), 1);
    assert_eq!(reopened.font.axes.custom[0].tag, "opsz");
    assert_eq!(reopened.font.instances.len(), 1);
    assert_eq!(reopened.font.instances[0].name, "Display");
    assert_eq!(reopened.font.instances[0].axes, vec![0.0]);

    let _ = std::fs::remove_file(&path);
}

/// The group of a rune on the left side of the group view, which is the
/// group it uses on the right of a pair.
fn left_side_group(ui: &Ui, name: &str) -> String {
    font(ui).rune_by_name(name).unwrap().right_group.clone()
}

#[test]
fn kerning_groups_are_built_by_dragging_tiles_and_undo_in_one_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::K, command());
    assert_eq!(ui.app.mode, Mode::Kerning);
    ui.click("kerning.tab.groups");
    assert!(hits::get("kerning.groups.empty").is_some(), "no groups yet");
    ui.click("kerning.filter.all");

    // A tile dropped on the dotted field starts a group named after it.
    let from = ui.hit("kerning.shelf.H").center();
    let to = ui.hit("kerning.newgroup").center();
    ui.drag(from, to, Modifiers::default());
    assert_eq!(left_side_group(&ui, "H"), "H");
    assert!(
        hits::get("kerning.tile.H").is_some(),
        "H is shown in its group card"
    );

    // Ctrl-click selects several; dragging one moves all selected.
    ui.click("kerning.shelf.I");
    ui.click_mod("kerning.shelf.L", command());
    assert_eq!(ui.app.kerning.picked.len(), 2);
    let from = ui.hit("kerning.shelf.I").center();
    let to = ui.hit("kerning.group.H").center();
    ui.drag(from, to, Modifiers::default());
    assert_eq!(left_side_group(&ui, "I"), "H");
    assert_eq!(left_side_group(&ui, "L"), "H");
    ui.key(Key::Z, command());
    assert_eq!(left_side_group(&ui, "I"), "", "one undo takes both back");
    assert_eq!(left_side_group(&ui, "L"), "");
    assert_eq!(left_side_group(&ui, "H"), "H");
    ui.key(Key::Z, command_shift());
    assert_eq!(left_side_group(&ui, "L"), "H");

    // Out of a card and back onto the shelf leaves the group.
    ui.click("kerning.tile.L");
    let from = ui.hit("kerning.tile.L").center();
    let to = ui.hit("kerning.shelf.A").center();
    ui.drag(from, to, Modifiers::default());
    assert_eq!(left_side_group(&ui, "L"), "");
    assert_eq!(left_side_group(&ui, "I"), "H");

    // "Unassigned" hides glyphs that have a group on this side.
    ui.click("kerning.filter.unassigned");
    assert!(hits::get("kerning.shelf.I").is_none());
    assert!(hits::get("kerning.shelf.L").is_some());

    // The right side is the group a glyph uses on the left of a pair.
    ui.click("kerning.side.right");
    let from = ui.hit("kerning.shelf.o").center();
    let to = ui.hit("kerning.newgroup").center();
    ui.drag(from, to, Modifiers::default());
    assert_eq!(font(&ui).rune_by_name("o").unwrap().left_group, "o");
    assert_eq!(left_side_group(&ui, "o"), "");
}

#[test]
fn kerning_auto_groups_accented_letters_with_their_base() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let doc = ui.app.doc.as_mut().unwrap();
        for (name, code) in [("a", 0x61), ("acutecomb", 0x301), ("aacute", 0xE1)] {
            doc.add_rune(name, Some(code));
        }
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "acutecomb")
            .unwrap()
            .category = crate::model::Category::Mark;
    }
    ui.key(Key::K, command());
    ui.click("kerning.tab.groups");
    ui.click("kerning.auto");
    assert_eq!(left_side_group(&ui, "aacute"), "a");
    assert_eq!(left_side_group(&ui, "a"), "a");
    assert_eq!(
        left_side_group(&ui, "H"),
        "",
        "letters without a base stay as they are"
    );
    assert!(hits::get("kerning.group.a").is_some());
    ui.key(Key::Z, command());
    assert_eq!(left_side_group(&ui, "aacute"), "");
    assert_eq!(left_side_group(&ui, "a"), "", "Auto is a single undo step");
}

#[test]
fn ligatures_are_built_from_picked_characters_listed_and_undone() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.add_rune("f", Some(0x66));
        doc.add_rune("i", Some(0x69));
    }
    ui.key(Key::L, command());
    assert_eq!(ui.app.mode, Mode::Ligatures);
    assert!(hits::get("ligatures.empty").is_some(), "no ligatures yet");

    // The picker fills one slot after the other.
    ui.click("ligature.pick.f");
    ui.click("ligature.pick.i");
    ui.click("ligature.create");
    let (ligature, width) = {
        let font = font(&ui);
        let width = |name: &str| font.rune_by_name(name).unwrap().base_width(0);
        (
            font.rune_by_name("f_i").cloned().expect("f_i created"),
            width("f") + width("i"),
        )
    };
    let layer = ligature.master_layer(0).unwrap();
    let bases: Vec<&str> = layer
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            crate::model::Shape::Component { component } => Some(component.base.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(bases, ["f", "i"]);
    assert_eq!(layer.width, width, "the advance is the sum of the parts");
    assert_eq!(
        ui.app.mode,
        Mode::Edit,
        "the new ligature opens for drawing"
    );

    // Three characters and another feature give f_f_i.dlig.
    ui.key(Key::L, command());
    assert!(
        hits::get("ligature.row.f_i").is_some(),
        "the list shows f_i"
    );
    ui.click("ligature.add_part");
    ui.click("ligature.slot.0");
    for name in ["f", "f", "i"] {
        ui.click(&format!("ligature.pick.{name}"));
    }
    ui.click("ligature.tag.dlig");
    ui.click("ligature.create");
    assert!(font(&ui).rune_by_name("f_f_i.dlig").is_some());
    ui.key(Key::Z, command());
    assert!(
        font(&ui).rune_by_name("f_f_i.dlig").is_none(),
        "creating is one undo step"
    );

    // Delete from the list, and undo.
    ui.key(Key::L, command());
    ui.click("ligature.delete.f_i");
    assert!(font(&ui).rune_by_name("f_i").is_none());
    ui.key(Key::Z, command());
    assert!(font(&ui).rune_by_name("f_i").is_some());

    // The Text Preview sets the ligature, unless it is switched off.
    ui.key(Key::T, command_shift());
    assert!(ui.app.proof.ligatures, "ligatures are on by default");
    assert!(hits::get("proof.ligatures").is_some());
    let doc = ui.app.doc.as_ref().unwrap();
    let ligature = doc
        .font
        .runes
        .iter()
        .position(|rune| rune.name == "f_i")
        .unwrap();
    let set = crate::proof::set_text(&doc.font, 0, "fi", false, true, 1e9);
    assert_eq!(
        set.lines[0]
            .runes
            .iter()
            .map(|placed| placed.rune)
            .collect::<Vec<_>>(),
        [ligature]
    );
}

#[test]
fn default_kerning_is_set_in_the_kerning_window_and_undone_in_one_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::K, command());
    ui.click("kerning.slot.left");
    ui.click("kerning.pick.H");
    ui.click("kerning.pick.I");
    let rule = |ui: &Ui| {
        ui.texts()
            .into_iter()
            .find(|text| text.text.starts_with("H I · "))
            .expect("the status line names the rule of the pair")
            .text
    };
    assert!(
        rule(&ui).contains(crate::i18n::t("No entry")),
        "{}",
        rule(&ui)
    );
    assert!(hits::get("kerning.default").is_some());

    ui.click(crate::i18n::t("Decrease default kerning"));
    let value = |ui: &Ui, left: &str, right: &str| font(ui).kerning_value(left, right);
    assert_eq!(font(&ui).default_kerning, -10.0);
    assert_eq!(
        value(&ui, "H", "I"),
        -10.0,
        "a pair without a rule takes the default"
    );
    assert_eq!(value(&ui, "T", "o"), -60.0, "the exception still wins");
    assert_eq!(value(&ui, "H", "space"), 0.0, "the space keeps 0");
    assert!(
        rule(&ui).contains(crate::i18n::t("Default kerning")),
        "{}",
        rule(&ui)
    );

    ui.click(crate::i18n::t("Decrease default kerning"));
    assert_eq!(font(&ui).default_kerning, -20.0);
    ui.key(Key::Z, command());
    assert_eq!(
        font(&ui).default_kerning,
        -10.0,
        "each click is one undo step"
    );
    ui.key(Key::Z, command());
    assert_eq!(font(&ui).default_kerning, 0.0);
    assert_eq!(value(&ui, "H", "I"), 0.0);
}

#[test]
fn kerning_pair_glyphs_are_chosen_from_the_tile_picker() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::K, command());
    let id = |ui: &Ui, name: &str| font(ui).rune_by_name(name).unwrap().id;
    ui.click("kerning.slot.left");
    ui.click("kerning.pick.T");
    assert_eq!(ui.app.kerning.left, Some(id(&ui, "T")));
    assert_eq!(
        ui.app.kerning.slot,
        crate::app::PairSlot::Right,
        "after the left glyph the picker fills the right one"
    );
    ui.click("kerning.pick.o");
    assert_eq!(ui.app.kerning.right, Some(id(&ui, "o")));
    let rule = ui
        .texts()
        .into_iter()
        .find(|text| text.text.starts_with("T o · "))
        .expect("the status line names the rule of the pair");
    assert!(
        rule.text.contains(crate::i18n::t("Exception")),
        "{}",
        rule.text
    );

    // The search finds characters and Unicode values.
    ui.app.kerning.pick_search = "0041".to_string();
    ui.frame();
    assert!(hits::get("kerning.pick.A").is_some());
    assert!(hits::get("kerning.pick.T").is_none());
}

/// Roadmap 8: Font Info shows the automatic alignment zones, turns them into
/// zones set by hand, edits, adds and removes them, and Done stores them.
#[test]
fn alignment_zones_are_edited_in_the_masters_tab() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.masters");
    ui.scroll_into_view("fontinfo.zones.edit");
    ui.click("fontinfo.zones.edit");
    ui.settle();
    let automatic = font(&ui).masters[0].zones(font(&ui).units_per_em);
    ui.scroll_into_view("fontinfo.zone.0.size");
    ui.click("fontinfo.zone.0.size");
    ui.key(Key::A, command());
    ui.type_text("-20");
    ui.key(Key::Enter, Modifiers::default());
    ui.settle();
    ui.scroll_into_view("fontinfo.zones.add");
    ui.click("fontinfo.zones.add");
    ui.settle();
    ui.scroll_into_view("fontinfo.zone.1.remove");
    ui.click("fontinfo.zone.1.remove");
    ui.settle();
    assert!(
        font(&ui).masters[0].alignment_zones.is_empty(),
        "the draft waits for Done"
    );
    ui.click(crate::i18n::t("Done"));
    ui.settle();
    let zones = &font(&ui).masters[0].alignment_zones;
    assert_eq!(zones.len(), automatic.len(), "one added, one removed");
    assert_eq!(
        (zones[0].position, zones[0].size),
        (automatic[0].position, -20.0)
    );
    assert!(
        !zones.iter().any(|zone| *zone == automatic[1]),
        "the second zone is gone"
    );
}
