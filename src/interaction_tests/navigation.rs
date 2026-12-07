//! Zooming, panning, editor tabs, the canvas menu and keyboard focus.

use super::*;

fn secondary_click(ui: &mut Ui, pos: Pos2) {
    ui.time += 0.5;
    ui.pointer_moved(pos);
    for pressed in [true, false] {
        ui.frame_with(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::default(),
            }],
            Modifiers::default(),
            false,
        );
    }
    ui.frame();
}

#[test]
fn the_canvas_menu_acts_on_what_was_right_clicked() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    ui.app.editor.select(Vec::new());
    ui.frame();
    let (_, view) = ui.canvas_view();
    let area = |ui: &Ui| match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.signed_area(),
        _ => panic!("not a path"),
    };
    let before = area(&ui);

    // The node under the pointer becomes the selection, and the menu opens.
    let node = view.to_screen(ui.node_pos(0, 1));
    secondary_click(&mut ui, node);
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 1)]);
    ui.click("canvas.menu.reverse_direction");
    assert!(
        (area(&ui) + before).abs() < 1e-6,
        "the contour turned around"
    );
    assert!(
        hits::get("canvas.menu.reverse_direction").is_none(),
        "the menu closed"
    );
    // Reversing renumbers the nodes; the selection follows its node.
    let selection = ui.app.editor.current().unwrap().selection.clone();
    assert_eq!(selection.len(), 1);

    // Empty space keeps the selection, so the menu acts on it.
    let (canvas, _) = ui.canvas_view();
    secondary_click(&mut ui, canvas.left_top() + Vec2::splat(20.0));
    assert_eq!(ui.app.editor.current().unwrap().selection, selection);
    ui.click("canvas.menu.delete");
    let nodes = match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => panic!("not a path"),
    };
    let original = crate::demo::build_demo_font();
    let h = original.rune_by_name("H").unwrap().master_layer(0).unwrap();
    let crate::model::Shape::Path { path } = &h.shapes[0] else {
        panic!("not a path")
    };
    assert_eq!(nodes, path.nodes.len() - 1);
}

#[test]
fn a_long_tab_strip_scrolls_and_keeps_the_active_tab_in_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    let doc = ui.app.doc.as_mut().unwrap();
    let mut ids = Vec::new();
    for number in 0..30 {
        let id = doc.font.take_id();
        let mut rune = crate::model::Rune::new(id, format!("extra{number:02}"), None);
        rune.layers.push(crate::model::Layer::new_master(
            doc.font.take_id(),
            "Regular",
            0,
            500.0,
        ));
        doc.font.runes.push(rune);
        ids.push(id);
    }
    for id in ids {
        ui.app.open_in_editor(id);
    }
    for _ in 0..40 {
        ui.frame();
    }
    let last = format!("tab.{}", ui.app.editor.tabs.len() - 1);
    let strip = hits::clip(&last).unwrap();
    assert!(strip.right() < SCREEN.x, "the add button keeps its place");
    assert!(
        strip.contains(ui.hit(&last).center()),
        "the active tab is in view"
    );
    assert!(!strip.contains(ui.hit("tab.0").center()));

    // The ordinary wheel scrolls the strip back to the first tab.
    ui.pointer_moved(strip.center());
    ui.frame_with(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, 10_000.0),
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    for _ in 0..40 {
        ui.frame();
    }
    assert!(strip.contains(ui.hit("tab.0").center()));
    ui.click("tab.0");
    assert_eq!(ui.app.editor.active, 0);

    // A middle click closes a tab.
    let count = ui.app.editor.tabs.len();
    let pos = ui.hit("tab.1").center();
    ui.time += 0.5;
    for pressed in [true, false] {
        ui.frame_with(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Middle,
                pressed,
                modifiers: Modifiers::default(),
            }],
            Modifiers::default(),
            false,
        );
    }
    ui.frame();
    assert_eq!(ui.app.editor.tabs.len(), count - 1);
}

#[test]
fn control_tab_walks_through_the_tabs_both_ways() {
    let mut ui = Ui::new();
    ui.open_demo();
    for rune in ["A", "H", "o"] {
        ui.open_edit(rune);
    }
    let backwards = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    for (modifiers, name) in [(Modifiers::CTRL, "A"), (backwards, "o"), (backwards, "H")] {
        ui.key(Key::Tab, modifiers);
        assert_eq!(ui.app.active_rune_name(), name);
    }
}

#[test]
fn undo_closes_tabs_of_runes_that_no_longer_exist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let id = ui.app.doc.as_mut().unwrap().add_rune("new", None);
    ui.app.open_in_editor(id);
    ui.frame();
    assert_eq!(ui.app.editor.tabs.len(), 2);
    ui.key(Key::Z, command());
    assert_eq!(ui.app.editor.tabs.len(), 1);
    assert_eq!(ui.app.active_rune_name(), "A");
}

#[test]
fn focused_text_fields_keep_editing_shortcuts_from_reaching_the_canvas() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.click("rune.A");

    ui.click("inspector.rune_name");
    ui.frame();
    assert!(
        ui.ctx.wants_keyboard_input(),
        "the name field owns the keyboard"
    );

    let runes = ui.app.doc.as_ref().unwrap().font.runes.len();
    let selected = ui.app.font_view.selected.len();
    let font = ui.app.doc.as_ref().unwrap().font.clone();

    ui.key(Key::A, command());
    ui.key(Key::Delete, Modifiers::default());
    ui.key(Key::Z, command());

    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.runes.len(),
        runes,
        "Delete edits the text, not the glyph"
    );
    assert_eq!(
        ui.app.font_view.selected.len(),
        selected,
        "Ctrl+A stays inside the text field"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font,
        font,
        "Ctrl+Z stays inside the text field"
    );
}

#[test]
fn wheel_zoom_changes_scale_and_hit_testing_stays_consistent() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    let (_canvas, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    ui.pointer_moved(view.to_screen(node));

    // Plain wheel pans, it does not zoom.
    let zoom_before = ui.app.editor.current().unwrap().zoom;
    let center_before = ui.app.editor.current().unwrap().center;
    ui.frame_with(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, 40.0),
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.frame();
    let after_plain = ui.app.editor.current().unwrap();
    assert_eq!(after_plain.zoom, zoom_before, "wheel without modifier pans");
    assert!(
        after_plain.center.y > center_before.y,
        "scrolling up shows what is above"
    );

    // Ctrl+wheel zooms around the pointer.
    for _ in 0..6 {
        ui.frame_with(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 60.0),
                modifiers: Modifiers::COMMAND,
            }],
            Modifiers::COMMAND,
            false,
        );
    }
    for _ in 0..8 {
        ui.frame();
    }
    let zoom_after = ui.app.editor.current().unwrap().zoom;
    assert!(
        (zoom_after - zoom_before).abs() > 0.01,
        "Ctrl+wheel must change the zoom: {zoom_before} -> {zoom_after}"
    );

    // A click at the glyph's new screen position still hits its node.
    let (_, view_after) = ui.canvas_view();
    let node_screen = view_after.to_screen(node);
    ui.click_at(node_screen, Modifiers::default());
    assert_eq!(
        ui.app.editor.current().unwrap().selection,
        vec![(0, 0)],
        "hit testing must follow the zoomed transform"
    );
}

#[test]
fn middle_drag_pans_the_canvas_and_pen_uses_document_coordinates() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("space");
    ui.key(Key::V, Modifiers::default());

    let (canvas, _view) = ui.canvas_view();
    let start = canvas.center();
    let end = Pos2::new(start.x + 120.0, start.y + 60.0);
    let (zoom, center_before) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.zoom, tab.center)
    };

    ui.pointer_moved(start);
    ui.frame_with(
        vec![Event::PointerButton {
            pos: start,
            button: PointerButton::Middle,
            pressed: true,
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.pointer_moved(Pos2::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5));
    ui.pointer_moved(end);
    ui.frame_with(
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Middle,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.frame();

    let center_after = ui.app.editor.current().unwrap().center;
    assert!(
        (center_after.x - (center_before.x - 120.0 / zoom as f64)).abs() < 0.5,
        "pan x: {} -> {}",
        center_before.x,
        center_after.x
    );
    assert!(
        (center_after.y - (center_before.y + 60.0 / zoom as f64)).abs() < 0.5,
        "pan y: {} -> {}",
        center_before.y,
        center_after.y
    );

    let (_, view_after) = ui.canvas_view();
    let target = Pos2::new(canvas.center().x + 40.0, canvas.center().y + 30.0);
    let expected = view_after.to_font(target);
    let before_target = {
        let tab = ui.app.editor.current().unwrap();
        build_view(
            canvas,
            &ViewTab {
                rune_id: tab.rune_id,
                layer_id: tab.layer_id,
                zoom: tab.zoom,
                center: center_before,
                selection: vec![],
                anchor: None,
                guide: None,
            },
        )
        .to_font(target)
    };
    assert_ne!(expected, before_target);

    ui.key(Key::P, Modifiers::default());
    let shapes_before = ui.layer().shapes.len();
    ui.click_at(target, Modifiers::default());
    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), shapes_before + 1);
    let crate::model::Shape::Path { path } = &layer.shapes[shapes_before] else {
        panic!("pen must add a path");
    };
    let placed = path.nodes[0].pos;
    assert!(
        (placed.x - expected.x).abs() < 0.5 && (placed.y - expected.y).abs() < 0.5,
        "pen click must land at the document coordinate {expected:?}, got {placed:?}"
    );
}
