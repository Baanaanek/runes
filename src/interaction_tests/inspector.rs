//! Inspector: transform fields, layers, components, anchors, hints,
//! masks, background images, metric keys and automatic alignment.

use super::*;

#[test]
fn layer_eye_toggles_visibility_and_is_undoable() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.A");
    assert_eq!(ui.app.mode, Mode::Edit);
    let layer_id = ui.layer().id;
    assert!(ui.layer().visible);
    ui.app.screenshot_scroll_inspector = Some(300.0);
    ui.frame();

    ui.click(&format!("layer.visible.{layer_id}"));
    assert!(!ui.layer().visible, "the eye hides the layer");
    assert!(ui.layer().visible == false);

    ui.click(&format!("layer.visible.{layer_id}"));
    assert!(ui.layer().visible, "the eye shows the layer again");
}

#[test]
fn component_semantics_are_editable_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");

    assert!(
        hits::get("inspector.component.0.semantic.cap").is_some(),
        "the inspector exposes the component semantic: {:?}",
        hits::keys()
    );
    ui.click("inspector.component.0.semantic.cap");
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.semantic, crate::model::ComponentSemantic::Cap);
    assert!(hits::get("inspector.component.0.anchor").is_some());

    ui.click("inspector.component.0.anchor");
    ui.type_text("cap");
    ui.key(Key::Tab, Modifiers::default());
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.anchor, "cap");

    ui.click("inspector.component.0.parent_anchor");
    ui.type_text("top");
    ui.key(Key::Tab, Modifiers::default());
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.parent_anchor, "top");

    // The marker uses the resolved attachment instead of the raw transform.
    let doc = ui.app.doc.as_ref().unwrap();
    let rune = doc.font.rune_by_name("colon").unwrap();
    let layer = rune.master_layer(doc.active_master).unwrap();
    let crate::model::Shape::Component { component } = &layer.shapes[0] else {
        panic!("colon component missing");
    };
    assert!(
        component
            .placed_anchor(&doc.font, layer, doc.active_master)
            .is_some(),
        "cap marker must resolve to a position"
    );
}

#[test]
fn the_inspector_moves_resizes_turns_and_aligns() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    let (min, _) = drawn_box(&ui);
    type_number(&mut ui, "selection.width", &["2", "0", "0"]);
    let (low, high) = drawn_box(&ui);
    assert!((high.x - low.x - 200.0).abs() < 1e-6 && (low.x - min.x).abs() < 1e-6);
    type_number(&mut ui, "selection.width", &["0"]);
    assert_eq!(drawn_box(&ui), (low, high), "a width of zero is ignored");
    type_number(&mut ui, "selection.y", &["-", "5"]);
    assert!((drawn_box(&ui).0.y + 5.0).abs() < 1e-6);
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);

    ui.open_edit("A");
    let letter = ui.layer().clone();
    for name in ["rotate_left", "rotate_right", "flip_vertical"] {
        ui.click(&format!("selection.{name}"));
        assert_ne!(*ui.layer(), letter, "{name}");
        if name != "rotate_left" {
            ui.key(Key::Z, command());
        }
        if name == "rotate_right" {
            ui.key(Key::Z, command());
        }
    }
    assert_eq!(*ui.layer(), letter);

    ui.open_edit("o");
    ui.click("contour.1");
    let (inner, _) = ui.layer().shapes[1].bbox().unwrap();
    type_number(&mut ui, "selection.x", &["0"]);
    assert_eq!(ui.layer().shapes[1].bbox().unwrap().0.x, 0.0);
    assert_eq!(
        ui.layer().shapes[0],
        original.shapes[0],
        "only the selection moves"
    );
    assert!(inner.x > 0.0);
    ui.app.editor.select(ui.layer().full_selection());
    ui.frame();
    ui.click("selection.align_center");
    let middle = |index: usize| {
        let (low, high) = ui.layer().shapes[index].bbox().unwrap();
        low.x + high.x
    };
    assert!((middle(0) - middle(1)).abs() <= 1.0);
}

#[test]
fn components_are_found_added_and_placed_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let shapes = ui.layer().shapes.len();
    ui.click("component.add");
    ui.click("component.search");
    ui.type_text("o");
    ui.frame();
    assert!(
        hits::get("component.pick.A").is_none(),
        "A cannot contain itself"
    );
    ui.click("component.pick.o");
    assert_eq!(ui.layer().shapes.len(), shapes + 1);
    assert_eq!(selection(&ui), [(shapes, 0)]);
    type_number(&mut ui, &format!("component.{shapes}.x"), &["4", "0"]);
    type_number(&mut ui, &format!("component.{shapes}.width"), &["5", "0"]);
    let placed = |ui: &Ui| match &ui.layer().shapes[shapes] {
        crate::model::Shape::Component { component } => component.transform,
        _ => panic!("no component"),
    };
    assert_eq!(
        (placed(&ui).tx, placed(&ui).a, placed(&ui).d),
        (40.0, 0.5, 1.0)
    );
    ui.key(Key::Z, command());
    assert_eq!((placed(&ui).tx, placed(&ui).a), (40.0, 1.0));
}

#[test]
fn layers_between_the_masters_are_added_and_moved() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    assert!(
        hits::get("layer.add_intermediate").is_none(),
        "one master has no between"
    );
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        font.axes.weight = true;
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].weight = 800.0;
    }
    ui.frame();
    ui.click("layer.add_intermediate");
    assert_eq!(ui.layer().condition, "{600}");
    ui.click("layer.condition");
    ui.key(Key::A, command());
    ui.type_text("500");
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().condition, "{500}");
    ui.click("layer.add_alternate");
    assert_eq!(ui.layer().condition, "[wght>=600]");
    ui.click("layer.name");
    ui.key(Key::A, command());
    ui.type_text("Open");
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().name, "Open");
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(
        ui.layer().kind,
        crate::model::LayerKind::Master,
        "the tab finds another layer"
    );
}

#[test]
fn anchor_editor_places_moves_deletes_and_persists_anchors() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click("Anker (A)");
    assert_eq!(ui.app.editor.tool, Tool::Anchor);

    let (_, view) = ui.canvas_view();
    let target = P::new(140.4, 320.6);
    ui.click_at(view.to_screen(target), Modifiers::default());
    ui.frame();

    let anchors = ui.layer().anchors.clone();
    assert_eq!(anchors.len(), 1, "one click places one anchor");
    assert_eq!(
        anchors[0].pos,
        P::new(140.0, 321.0),
        "anchor snaps to integers"
    );
    assert_eq!(ui.app.editor.current().unwrap().anchor, Some(0));

    // Clicking the same anchor selects it instead of adding another.
    ui.click_at(view.to_screen(anchors[0].pos), Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().anchors.len(), 1);

    // Drag it 40 units up.
    let from = view.to_screen(ui.layer().anchors[0].pos);
    let to = from - Vec2::new(0.0, 40.0 * view.scale);
    ui.drag(from, to, Modifiers::default());
    ui.frame();
    assert_eq!(
        ui.layer().anchors[0].pos,
        P::new(140.0, 361.0),
        "anchor follows the pointer"
    );

    // Undo restores the previous position.
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors[0].pos, P::new(140.0, 321.0));

    // Delete removes the selected anchor; undo brings it back.
    ui.key(Key::Delete, Modifiers::default());
    assert!(ui.layer().anchors.is_empty());
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);

    // Backspace and Ctrl+X must remove an anchor just like Delete. These
    // shortcuts were dead in Edit View before Phase 14.
    ui.click_at(
        view.to_screen(ui.layer().anchors[0].pos),
        Modifiers::default(),
    );
    ui.frame();
    ui.key(Key::Backspace, Modifiers::default());
    assert!(
        ui.layer().anchors.is_empty(),
        "Backspace removes the anchor"
    );
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);
    ui.click_at(
        view.to_screen(ui.layer().anchors[0].pos),
        Modifiers::default(),
    );
    ui.frame();
    ui.key(Key::X, command());
    assert!(ui.layer().anchors.is_empty(), "Ctrl+X removes the anchor");
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);

    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    assert!(doc.rename_anchor(tab.rune_id, tab.layer_id, 0, "top"));
    let path = sample_path("anchors.runes");
    doc.save_as(&path).expect("save anchors");
    let reopened = Document::open(&path).expect("reopen anchors");
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    assert_eq!(layer.anchors.len(), 1);
    assert_eq!(layer.anchors[0].name, "top");
    assert_eq!(layer.anchors[0].pos, P::new(140.0, 321.0));
}

#[test]
fn contour_rows_select_paths_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    if let Some(tab) = ui.app.editor.current_mut() {
        tab.selection.clear();
    }
    // The contour list sits below the metric-key fields in the inspector.
    ui.app.screenshot_scroll_inspector = Some(230.0);
    ui.frame();
    ui.click("contour.1");
    let tab = ui.app.editor.current().unwrap();
    let layer = ui.layer();
    let nodes = match &layer.shapes[1] {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => panic!("expected a path"),
    };
    assert_eq!(
        tab.selection,
        (0..nodes).map(|node| (1, node)).collect::<Vec<_>>()
    );
    assert!(
        !ui.app.doc.as_ref().unwrap().dirty,
        "selection is not an edit"
    );
}

#[test]
fn hints_and_color_layers_are_editable_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let rune_id = ui.app.editor.current().unwrap().rune_id;
    ui.frame();
    ui.scroll_into_view("inspector.hint.add_v");

    assert!(ui.layer().hints.is_empty());
    ui.click("inspector.hint.add_v");
    ui.click("inspector.hint.add_h");
    assert_eq!(ui.layer().hints.len(), 2);
    assert_eq!(ui.layer().hints[0].axis, crate::model::HintAxis::Vertical);
    ui.click("inspector.hint.remove.0");
    assert_eq!(ui.layer().hints.len(), 1);
    assert!(ui.app.doc.as_mut().unwrap().undo());
    assert_eq!(ui.layer().hints.len(), 2);

    ui.app.actions.push(Action::AddColorLayer);
    ui.frame();
    let color_layer = ui.layer().id;
    assert_eq!(ui.layer().kind, crate::model::LayerKind::Color);
    ui.app.screenshot_scroll_inspector = Some(240.0);
    ui.frame();
    ui.click("inspector.color.#e04b4b");
    assert_eq!(ui.layer().color.as_deref(), Some("#e04b4b"));
    assert!(ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .layer(rune_id, color_layer)
        .is_some());

    let path = sample_path("hints-and-color.runes");
    ui.app.doc.as_mut().unwrap().save_as(&path).unwrap();
    ui.app.open_path(path);
    ui.frame();
    let loaded = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .layer(rune_id, color_layer)
        .expect("color layer survives reload");
    assert_eq!(loaded.color.as_deref(), Some("#e04b4b"));
}

#[test]
fn layer_mask_toggles_clips_undoes_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let rune_id = tab.rune_id;

    ui.frame();
    ui.scroll_into_view("Sicherungsebene hinzufügen");
    ui.click("Sicherungsebene hinzufügen");
    let backup_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .rune(rune_id)
        .unwrap()
        .layers
        .iter()
        .find(|l| l.kind == crate::model::LayerKind::Backup)
        .map(|l| l.id)
        .expect("backup layer");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .add_ellipse(rune_id, backup_id, 310.0, 360.0, 175.0, 320.0);
    ui.frame();
    let active_before = ui.app.editor.current().unwrap().layer_id;

    ui.click(&format!("layer.mask.{backup_id}"));
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    assert_eq!(
        ui.app.editor.current().unwrap().layer_id,
        active_before,
        "toggling the mask does not change the edited layer"
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    ui.key(Key::Y, command());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );

    // Clicking the same button again removes the mask; undo restores it.
    ui.click(&format!("layer.mask.{backup_id}"));
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    ui.key(Key::Z, command());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );

    let path = sample_path("masks.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save mask");
    let reopened = Document::open(&path).expect("reopen mask");
    let layer = reopened.layer(rune_id, backup_id).expect("mask layer");
    assert!(layer.mask, "mask survives save and reload");
    let rune = reopened.font.rune_by_name("A").unwrap();
    let svg = crate::export::rune_svg(&reopened.font, rune, 0);
    assert!(svg.contains("clipPath"), "export applies the mask: {svg}");
}

#[test]
fn background_image_loads_toggles_removes_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    // The image controls live at the end of the inspector.
    ui.frame();
    ui.scroll_into_view(crate::i18n::t("Load image…"));

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let image_path = std::env::temp_dir().join(format!("runes-bg-{stamp}.png"));
    image::RgbaImage::from_pixel(64, 48, image::Rgba([40, 90, 120, 255]))
        .save(&image_path)
        .expect("write reference image");

    ui.app.dialogs.set_image(&image_path);
    ui.click(crate::i18n::t("Load image…"));
    let image = ui.layer().background.clone().expect("image is loaded");
    assert_eq!(image.path, image_path.to_string_lossy());
    assert_eq!(image.opacity, 0.4);
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    assert!(ui.app.background_images.get(&ui.ctx, &image.path).is_ok());

    ui.click(crate::i18n::t("Show image"));
    assert!(!ui.layer().background.as_ref().unwrap().visible);

    // Saving keeps the path and placement; reopening restores them.
    let document_path = sample_path("background.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&document_path)
        .expect("save background document");
    let reopened = Document::open(&document_path).expect("reopen background document");
    let tab = ui.app.editor.current().unwrap().clone();
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    let stored = layer.background.as_ref().expect("stored image");
    assert_eq!(stored.path, image_path.to_string_lossy());
    assert_eq!(stored.scale, image.scale);
    assert!(!stored.visible);

    ui.click(crate::i18n::t("Remove image"));
    assert!(ui.layer().background.is_none());
    assert!(ui.app.background_images.get(&ui.ctx, &image.path).is_ok());
    ui.key(Key::Z, command());
    assert!(
        ui.layer().background.is_some(),
        "undo restores the removed image"
    );

    let _ = std::fs::remove_file(&image_path);
    let _ = std::fs::remove_file(&document_path);
}

#[test]
fn automatic_alignment_tracks_a_dragged_source_and_locks_keyed_handles() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    ui.click("metric.width_key");
    ui.type_text("=H");
    ui.key(Key::Tab, Modifiers::default());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        580.0
    );

    // Drag the source edge: the keyed A follows in the same undo step.
    ui.open_edit("H");
    let (_, view) = ui.canvas_view();
    let source_width = ui.layer().width;
    let right = view.to_screen(P::new(source_width, 0.0));
    ui.drag(
        right,
        Pos2::new(right.x + 40.0, right.y),
        Modifiers::default(),
    );
    let followed = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .width;
    assert!((followed - (source_width + 40.0 / view.scale as f64)).abs() < 1.5);
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("H")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        followed
    );

    ui.key(Key::Z, command());
    assert!(
        (ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width
            - source_width)
            .abs()
            < 1e-9
    );
    ui.key(Key::Z, command_shift());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        followed
    );

    // A keyed metric edge is locked: dragging it must not change width.
    ui.open_edit("A");
    let (_, view) = ui.canvas_view();
    let locked = view.to_screen(P::new(followed, 0.0));
    ui.drag(
        locked,
        Pos2::new(locked.x + 60.0, locked.y),
        Modifiers::default(),
    );
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        followed
    );
}

fn sidebearing(ui: &Ui, name: &str) -> f64 {
    let font = &ui.app.doc.as_ref().unwrap().font;
    font.sidebearings(font.rune_by_name(name).unwrap().master_layer(0).unwrap(), 0)
        .0
}

#[test]
fn inspector_fields_commit_and_survive_a_changed_selection() {
    let mut ui = Ui::new();
    ui.open_demo();
    let id = |ui: &Ui, name: &str| {
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name(name)
            .unwrap()
            .id
    };
    let (a, h) = (id(&ui, "A"), id(&ui, "H"));
    ui.app.font_view.selected = vec![a];
    ui.frame();

    // Enter commits the name.
    ui.click("inspector.rune_name");
    ui.key(Key::A, command());
    ui.type_text("Alpha");
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "A");
    ui.key(Key::Enter, Modifiers::default());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "Alpha");

    // Escape drops the text.
    ui.click("inspector.rune_name");
    ui.type_text("X");
    ui.key(Key::Escape, Modifiers::default());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "Alpha");

    // Selecting another rune keeps what was typed.
    ui.click("inspector.unicode");
    ui.key(Key::A, command());
    ui.type_text("0041 0391");
    ui.app.font_view.selected = vec![h];
    ui.pointer_moved(Pos2::new(700.0, 890.0));
    ui.ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
    });
    ui.frame();
    let rune = ui.app.doc.as_ref().unwrap().rune(a).unwrap().clone();
    assert_eq!(rune.unicode, Some(0x41));
    assert_eq!(rune.extra_unicodes, vec![0x391]);
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "A");
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn number_fields_accept_signs_and_count_as_one_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    let h = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("H")
        .unwrap()
        .id;
    ui.app.font_view.selected = vec![h];
    ui.frame();
    let before = sidebearing(&ui, "H");
    ui.click("metric.lsb");
    ui.key(Key::A, command());
    for text in ["-", "1", "2"] {
        ui.type_text(text);
    }
    assert_eq!(sidebearing(&ui, "H"), -12.0);
    ui.key(Key::ArrowUp, Modifiers::default());
    assert_eq!(sidebearing(&ui, "H"), -11.0);
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    ui.key(Key::Z, command());
    assert_eq!(sidebearing(&ui, "H"), before);
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn metric_keys_edit_apply_undo_and_persist_through_the_ui() {
    let mut ui = Ui::new();
    ui.open_demo();
    let h_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("H")
        .unwrap()
        .id;
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let layer = doc.active_layer_id(h_id).unwrap();
        doc.font.set_layer_lsb(h_id, layer, 40.0);
        doc.dirty = false;
    }
    ui.frame();
    ui.open_edit("A");

    // Width key with an offset: A follows I's 182 plus 20.
    ui.click("metric.width_key");
    ui.type_text("=I+20");
    ui.key(Key::Tab, Modifiers::default());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        let a = doc.font.rune_by_name("A").unwrap();
        assert_eq!(a.width_key, "=I+20");
        assert_eq!(a.master_layer(0).unwrap().width, 202.0);
        assert!(doc.dirty);
    }

    // LSB key: A copies H's 40.
    ui.click("metric.lsb_key");
    ui.type_text("=H");
    ui.key(Key::Tab, Modifiers::default());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        let a = doc.font.rune_by_name("A").unwrap();
        assert_eq!(a.lsb_key, "=H");
        assert_eq!(sidebearing(&ui, "A"), 40.0);
    }

    // Each commit is one undo step; redo puts keys and values back.
    // Tab committed the field but may have focused the next text input, so
    // explicitly return to the canvas before testing document undo.
    ui.click("Auswahl (V)");
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .lsb_key,
        ""
    );
    assert_ne!(sidebearing(&ui, "A"), 40.0);
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        600.0
    );
    ui.key(Key::Z, command_shift());
    ui.key(Key::Z, command_shift());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        202.0
    );
    assert_eq!(sidebearing(&ui, "A"), 40.0);

    // A source edit is picked up by the explicit apply button, as one undo step.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let i_id = doc.font.rune_by_name("I").unwrap().id;
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == i_id)
            .unwrap()
            .master_layer_mut(0)
            .unwrap()
            .width = 500.0;
    }
    ui.click(crate::i18n::t("Align keys"));
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        520.0
    );
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        202.0
    );
    ui.key(Key::Z, command_shift());

    // Saving and reopening keeps keys and resolved metrics.
    let path = sample_path("metric-keys.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists(), "Save As writes the document");
    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());
    let doc = ui.app.doc.as_ref().unwrap();
    let a = doc.font.rune_by_name("A").unwrap();
    assert_eq!(a.width_key, "=I+20");
    assert_eq!(a.lsb_key, "=H");
    assert_eq!(a.master_layer(0).unwrap().width, 520.0);
    assert_eq!(sidebearing(&ui, "A"), 40.0);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_single_contour_aligns_with_the_rune_from_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    ui.click("contour.1");
    let (low, high) = ui.layer().shapes[1].bbox().unwrap();
    ui.click("selection.align_left");
    let (left, right) = ui.layer().shapes[1].bbox().unwrap();
    assert_eq!(
        left.x, 0.0,
        "the counter moves to the left edge of the rune"
    );
    assert!((right.x - left.x - (high.x - low.x)).abs() < 1e-9 && left.y == low.y);
    assert_eq!(ui.layer().shapes[0], original.shapes[0]);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original, "aligning is one step");
}

#[test]
fn automatic_alignment_is_switched_per_component_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");
    let offset = |ui: &Ui, index: usize| {
        let crate::model::Shape::Component { component } = &ui.layer().shapes[index] else {
            panic!("colon is made of components");
        };
        (
            component.automatic,
            component.transform.tx,
            component.transform.ty,
        )
    };
    assert_eq!(offset(&ui, 1), (false, 0.0, 260.0));

    // Switched on, the upper dot follows the advance of the one before it,
    // which the anchorless period leaves at the origin.
    ui.click("inspector.component.1.automatic");
    assert_eq!(offset(&ui, 1), (true, 0.0, 0.0));
    ui.key(Key::Z, command());
    assert_eq!(offset(&ui, 1), (false, 0.0, 260.0), "switching is one step");
}

#[test]
fn the_node_type_of_several_nodes_switches_at_once_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    let nodes = |layer: &crate::model::Layer| match &layer.shapes[0] {
        crate::model::Shape::Path { path } => path.nodes.clone(),
        _ => panic!("the o is a path"),
    };
    let count = nodes(&original).len();
    assert!(
        nodes(&original).iter().all(|node| node.smooth),
        "the o is round"
    );
    let chosen: Vec<usize> = (0..count).step_by(2).collect();
    ui.app
        .editor
        .select(chosen.iter().map(|node| (0, *node)).collect());
    ui.frame();

    ui.click("selection.node_corner");
    let after = nodes(ui.layer());
    for (index, node) in after.iter().enumerate() {
        assert_eq!(node.smooth, !chosen.contains(&index), "node {index}");
    }
    ui.click("selection.node_smooth");
    assert_eq!(
        *ui.layer(),
        original,
        "smooth again with the handles they had"
    );
    ui.key(Key::Z, command());
    assert!(
        chosen.iter().all(|index| !nodes(ui.layer())[*index].smooth),
        "one undo step each"
    );
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);
}

/// Roadmap 19: every layer has its own note in the Inspector; it is stored
/// on the layer, not the rune, and is one undo step.
#[test]
fn each_layer_keeps_its_own_note() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    ui.scroll_into_view("layer.note");
    ui.click("layer.note");
    ui.type_text("Overshoot checked");
    // Leaving the field stores the text.
    let (canvas, _) = ui.canvas_view();
    ui.click_at(canvas.center(), Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().note, "Overshoot checked");
    let rune = font(&ui).rune_by_name("o").unwrap();
    assert!(rune.note.is_empty(), "the rune's own note is untouched");
    ui.key(Key::Z, command());
    ui.frame();
    assert!(ui.layer().note.is_empty(), "one undo step takes it back");
}

/// Issue #52: a long label of the inspector's field column ended under its
/// field ("Weitere Namen" was cut off by the input). Every label of that
/// column must end before its field starts and stay unclipped.
#[test]
fn long_inspector_labels_stay_before_their_fields() {
    let mut ui = Ui::new();
    ui.open_demo();
    let id = font(&ui).rune_by_name("A").unwrap().id;
    ui.app.font_view.selected = vec![id];
    ui.settle();
    for (label, hit) in [
        ("Tags", "inspector.tags"),
        ("PS-Name", "inspector.production_name"),
        ("Weitere Namen", "inspector.alt_names"),
    ] {
        ui.scroll_into_view(hit);
        ui.frame();
        let painted = ui
            .top_text(label)
            .unwrap_or_else(|| panic!("{label:?} is not painted"));
        let field = hits::get(hit).unwrap_or_else(|| panic!("{hit} has no field"));
        assert!(
            painted.rect.right() <= field.left() - 0.5,
            "{label:?} ends at {} while its field starts at {}",
            painted.rect.right(),
            field.left()
        );
        assert!(
            painted.visible.width() + 1.0 >= painted.rect.width(),
            "{label:?} is clipped: {} of {} wide",
            painted.visible.width(),
            painted.rect.width()
        );
    }
}

/// Other names are typed into the Inspector like tags; the rune's own name
/// and repeats are dropped, and the font view search finds the rune by them.
#[test]
fn other_names_are_edited_and_found_by_the_search() {
    let mut ui = Ui::new();
    ui.open_demo();
    let id = font(&ui).rune_by_name("A").unwrap().id;
    ui.app.font_view.selected = vec![id];
    ui.settle();
    ui.scroll_into_view("inspector.alt_names");
    ui.click("inspector.alt_names");
    ui.type_text("Alpha, A uni0041, Alpha");
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    let rune = font(&ui).rune_by_name("A").unwrap();
    assert_eq!(rune.alt_names, ["Alpha", "uni0041"]);
    ui.app.font_view.search = "uni0041".to_string();
    ui.frame();
    let found = crate::ui::fontview::visible_runes(font(&ui), &ui.app.font_view);
    assert_eq!(found, [id]);
}
