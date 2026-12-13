//! Edit view canvas: drawing tools, nodes, handles, metrics and guides.

use super::*;

#[test]
fn right_click_on_a_tool_opens_and_applies_its_alternatives() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    // The pencil and the pixel tool wait behind the pen's button; they have
    // no button of their own while the pen is shown.
    assert!(hits::get("Bleistift (B)").is_none(), "{:?}", hits::keys());
    assert!(hits::get("Pixel (X)").is_none());
    ui.click("Stift (P)");
    assert_eq!(ui.app.editor.tool, Tool::Pen);
    ui.secondary_click("Stift (P)");
    let pencil = format!("tool.alternative.{}", crate::i18n::t("Pencil"));
    let pixel = format!("tool.alternative.{}", crate::i18n::t("Pixel"));
    assert!(
        hits::get(&pencil).is_some() && hits::get(&pixel).is_some(),
        "the pen's secondary click offers the pencil and the pixel tool: {:?}",
        hits::keys()
    );
    // The menu hangs below the toolbar and covers none of its buttons (#42).
    ui.settle();
    let bar = hits::get("edit.toolbar").expect("the toolbar records its area");
    let menu = hits::get("tool.alternatives").expect("the menu records its area");
    assert!(
        menu.top() >= bar.bottom() - 0.5,
        "the menu starts at {} inside the toolbar, which ends at {}",
        menu.top(),
        bar.bottom()
    );
    let pen = hits::get("Stift (P)").unwrap();
    assert!(
        menu.left() <= pen.right() && menu.right() >= pen.left(),
        "{menu:?} {pen:?}"
    );
    // Only tools of the same group: nothing that has its own button.
    let offered: Vec<String> = hits::keys()
        .into_iter()
        .filter(|key| key.starts_with("tool.alternative."))
        .collect();
    assert_eq!(offered.len(), 2, "{offered:?}");
    // The row shows the tool's own icon, like the toolbar does.
    ui.settle();
    assert_eq!(
        ui.icons_before(Tool::Pencil.label()),
        [Tool::Pencil.icon().glyph()]
    );
    ui.click(&pencil);
    assert_eq!(
        ui.app.editor.tool,
        Tool::Pencil,
        "choosing the alternative switches the active tool"
    );
    // The group's button now shows the pencil in place of the pen.
    ui.settle();
    assert!(hits::get("Bleistift (B)").is_some(), "{:?}", hits::keys());
    assert!(hits::get("Stift (P)").is_none());

    // The same path works for the shapes.
    ui.secondary_click("Rechteck (R)");
    let ellipse = format!("tool.alternative.{}", crate::i18n::t("Ellipse"));
    assert!(
        hits::get(&ellipse).is_some(),
        "the rectangle's secondary click offers the ellipse"
    );
    ui.settle();
    assert_eq!(
        ui.icons_before(Tool::Ellipse.label()),
        [Tool::Ellipse.icon().glyph()]
    );
    ui.click(&ellipse);
    assert_eq!(ui.app.editor.tool, Tool::Ellipse);
    ui.settle();
    assert!(hits::get("Ellipse (O)").is_some());

    // A tool without relatives opens no menu.
    ui.secondary_click("Auswahl (V)");
    ui.settle();
    assert!(
        !hits::keys()
            .iter()
            .any(|key| key.starts_with("tool.alternative.")),
        "the select tool has no alternatives"
    );
}

#[test]
fn the_pixel_tool_sets_and_clears_grid_squares() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("space");
    ui.key(Key::X, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Pixel);
    ui.settle();
    assert!(
        hits::get("Pixel (X)").is_some(),
        "the pen group shows the pixel tool"
    );
    let size = ui.app.doc.as_ref().unwrap().font.grid.spacing;
    let (_, view) = ui.canvas_view();
    let at = |x: f64, y: f64| view.to_screen(P::new((x + 0.5) * size, (y + 0.5) * size));
    let before = ui.layer().shapes.len();
    let undo_before = ui.app.doc.as_ref().unwrap().history().1;

    // A click without moving sets one pixel.
    ui.pointer_moved(at(1.0, 2.0));
    ui.pointer_button(at(1.0, 2.0), true, Modifiers::default());
    ui.pointer_button(at(1.0, 2.0), false, Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().shapes.len(), before + 1);
    assert!(crate::pixels::pixel_shape(ui.layer(), (1, 2), size).is_some());

    // A quick drag over five cells sets all of them, without gaps.
    ui.pointer_moved(at(0.0, 5.0));
    ui.pointer_button(at(0.0, 5.0), true, Modifiers::default());
    ui.pointer_moved(at(4.0, 5.0));
    ui.pointer_button(at(4.0, 5.0), false, Modifiers::default());
    ui.frame();
    for column in 0..5 {
        assert!(
            crate::pixels::pixel_shape(ui.layer(), (column, 5), size).is_some(),
            "cell {column} of the stroke"
        );
    }
    assert_eq!(ui.layer().shapes.len(), before + 6);
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(
        doc.history().1,
        undo_before + 2,
        "each gesture is one undo step"
    );

    // Starting on a pixel clears instead.
    ui.pointer_moved(at(1.0, 2.0));
    ui.pointer_button(at(1.0, 2.0), true, Modifiers::default());
    ui.pointer_button(at(1.0, 2.0), false, Modifiers::default());
    ui.frame();
    assert!(crate::pixels::pixel_shape(ui.layer(), (1, 2), size).is_none());
    assert_eq!(ui.layer().shapes.len(), before + 5);

    // Undo takes the clearing back, then the whole stroke at once.
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().shapes.len(), before + 6);
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().shapes.len(), before + 1);
}

#[test]
fn the_pixel_preview_toggles_and_offers_sizes() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    assert_eq!(ui.app.editor.pixel_preview, None);
    ui.click("editor.pixel_preview");
    assert_eq!(ui.app.editor.pixel_preview, Some(16));
    ui.settle();
    assert!(
        hits::get("editor.pixel_size").is_some(),
        "the size picker appears"
    );
    ui.click("editor.pixel_preview");
    assert_eq!(ui.app.editor.pixel_preview, None);
}

#[test]
fn pencil_draws_a_live_preview_and_commits_on_release() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::B, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Pencil);
    let (_, view) = ui.canvas_view();
    let before = ui.layer().shapes.len();
    let start = view.to_screen(P::new(250.0, 250.0));
    ui.pointer_moved(start);
    ui.pointer_button(start, true, Modifiers::default());
    ui.pointer_moved(start + Vec2::new(24.0, 6.0));
    ui.pointer_moved(start + Vec2::new(48.0, 18.0));

    let preview = ui.app.editor.pencil.clone().expect("live pencil stroke");
    assert!(
        preview.len() >= 3,
        "the stroke collects nodes while the pointer is down"
    );
    assert_eq!(
        ui.layer().shapes.len(),
        before,
        "the live stroke must not commit a path before release"
    );

    ui.pointer_button(start + Vec2::new(48.0, 18.0), false, Modifiers::default());
    ui.frame();
    assert!(ui.app.editor.pencil.is_none());
    assert_eq!(
        ui.layer().shapes.len(),
        before + 1,
        "release turns the preview into one editable path"
    );
}

#[test]
fn edit_view_tools_react_to_toolbar_and_letter_shortcuts() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.A");
    assert_eq!(ui.app.mode, Mode::Edit);
    assert_eq!(ui.app.editor.tabs.len(), 1);

    ui.click("Stift (P)");
    assert_eq!(ui.app.editor.tool, Tool::Pen);
    ui.key(Key::B, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Pencil);
    // The shortcut also turns the group's button to the pencil.
    ui.settle();
    ui.click("Bleistift (B)");
    assert_eq!(ui.app.editor.tool, Tool::Pencil);

    ui.key(Key::P, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Pen);

    ui.key(Key::V, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Select);

    ui.key(Key::H, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Hand);

    // Ctrl+S must save, not switch to the Scale tool.
    let save_path = sample_path("shortcut-save.runes");
    ui.app.dialogs.set_save(&save_path);
    ui.key(Key::S, command_shift());
    assert_eq!(ui.app.editor.tool, Tool::Hand);
    assert!(save_path.exists(), "Ctrl+S should write the document");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(save_path.as_path())
    );

    ui.key(Key::Z, command());
    // Nothing to undo yet; the point is only that Ctrl+Z does not pick Zoom.
    assert_ne!(ui.app.editor.tool, Tool::Zoom);
}

#[test]
fn pen_tool_creates_a_closed_contour_with_clicks() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.space");
    assert_eq!(ui.app.mode, Mode::Edit);

    ui.key(Key::P, Modifiers::default());
    let before = ui.layer().shapes.len();
    let (_, view) = ui.canvas_view();

    let points = [
        P::new(80.0, 120.0),
        P::new(220.0, 120.0),
        P::new(150.0, 260.0),
    ];
    for point in points {
        let screen = view.to_screen(point);
        ui.click_at(screen, Modifiers::default());
    }
    let first = view.to_screen(points[0]);
    ui.click_at(first, Modifiers::default());

    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), before + 1, "pen must add one path");
    let crate::model::Shape::Path { path } = &layer.shapes[before] else {
        panic!("pen created a component");
    };
    assert_eq!(path.nodes.len(), 3);
    assert!(path.closed, "clicking the first node closes the contour");
    assert!(!ui.app.editor.pen_path.is_some());
}

#[test]
fn node_drag_moves_geometry_and_undo_redo_restore_it() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.app.editor.snap = false;
    ui.key(Key::V, Modifiers::default());

    let start = ui.node_pos(0, 0);
    let (_, view) = ui.canvas_view();
    let screen = view.to_screen(start);
    let target = Pos2::new(screen.x + 70.0, screen.y + 40.0);

    ui.click_at(screen, Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 0)]);

    let json_before = DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
        .to_json()
        .unwrap();
    ui.drag(screen, target, Modifiers::default());

    let moved = ui.node_pos(0, 0);
    let scale = view.scale as f64;
    assert!(
        (moved.x - (start.x + 70.0 / scale)).abs() < 1.5,
        "{moved:?} vs {start:?}"
    );
    assert!(
        (moved.y - (start.y - 40.0 / scale)).abs() < 1.5,
        "{moved:?} vs {start:?}"
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    let json_after = DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
        .to_json()
        .unwrap();
    assert_ne!(json_before, json_after);

    ui.key(Key::Z, command());
    assert_eq!(ui.node_pos(0, 0), start, "undo restores the exact node");
    assert_eq!(
        DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
            .to_json()
            .unwrap(),
        json_before
    );

    ui.key(Key::Z, command_shift());
    assert_eq!(
        DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
            .to_json()
            .unwrap(),
        json_after,
        "redo restores the moved geometry"
    );
}

#[test]
fn marquee_selects_all_nodes_inside_the_box() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    let mut every_node = ui.layer().full_selection();
    every_node.sort_unstable();

    let (canvas, _) = ui.canvas_view();
    let start = Pos2::new(canvas.left() + 20.0, canvas.top() + 20.0);
    let end = Pos2::new(canvas.right() - 20.0, canvas.bottom() - 20.0);
    ui.drag(start, end, Modifiers::default());

    let mut selected = ui.app.editor.current().unwrap().selection.clone();
    selected.sort_unstable();
    assert_eq!(
        selected, every_node,
        "marquee must select every node, each once"
    );
}

#[test]
fn metric_handles_change_width_and_left_sidebearing() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let width = ui.layer().width;
    let right = view.to_screen(P::new(width, 0.0));
    ui.drag(
        right,
        Pos2::new(right.x + 80.0, right.y),
        Modifiers::default(),
    );
    let new_width = ui.layer().width;
    assert!(
        (new_width - (width + 80.0 / view.scale as f64)).abs() < 1.5,
        "width {} -> {}",
        width,
        new_width
    );

    // Pulling the left edge outwards adds space. The drawing stays where it is
    // on screen and the right sidebearing keeps its value.
    let left = view.to_screen(P::new(0.0, 0.0));
    let (old_lsb, old_width) = (ui.layer().lsb, ui.layer().width);
    let on_screen = view.to_screen(ui.node_pos(0, 0));
    ui.drag(left, Pos2::new(left.x - 40.0, left.y), Modifiers::default());
    let added = ui.layer().lsb - old_lsb;
    assert!(
        (added - 40.0 / view.scale as f64).abs() < 1.5,
        "added {added}"
    );
    assert!((ui.layer().width - old_width - added).abs() < 1e-9);
    let (_, view) = ui.canvas_view();
    assert!(view.to_screen(ui.node_pos(0, 0)).distance(on_screen) < 0.1);
    ui.key(Key::Z, command());
    assert_eq!((ui.layer().lsb, ui.layer().width), (old_lsb, old_width));
}

fn path_of(ui: &Ui, shape: usize) -> crate::model::RPath {
    match &ui.layer().shapes[shape] {
        crate::model::Shape::Path { path } => path.clone(),
        crate::model::Shape::Component { .. } => panic!("component instead of a path"),
    }
}

#[test]
fn every_pen_click_is_one_undo_step_and_escape_ends_the_contour() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.space");
    ui.key(Key::P, Modifiers::default());
    let (_, view) = ui.canvas_view();
    let at = |x: f64, y: f64| view.to_screen(P::new(x, y));
    ui.click_at(at(80.0, 120.0), Modifiers::default());
    // Pressing and dragging sets a smooth node with both handles.
    ui.drag(at(220.0, 120.0), at(260.0, 180.0), Modifiers::default());
    let path = path_of(&ui, 0);
    assert_eq!(path.nodes.len(), 2);
    assert!(path.nodes[1].smooth);
    assert_eq!(path.nodes[1].hout, path.nodes[1].hin.mul(-1.0));
    assert!(path.nodes[1].hout.dist(P::new(40.0, 60.0)) < 2.0);
    // Shift keeps the next node on a multiple of 45 degrees.
    ui.click_at(at(120.0, 124.0), shifted());
    assert_eq!(path_of(&ui, 0).nodes[2].pos.y, path.nodes[1].pos.y);

    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), path, "one step back");
    ui.click_at(at(150.0, 300.0), Modifiers::default());
    assert_eq!(
        path_of(&ui, 0).nodes.len(),
        3,
        "the pen continues after undo"
    );

    ui.key(Key::Escape, Modifiers::default());
    ui.click_at(at(400.0, 300.0), Modifiers::default());
    assert_eq!(ui.layer().shapes.len(), 2, "Escape ends the contour");
    ui.key(Key::Escape, Modifiers::default());
    // Clicking the end of an open contour continues it.
    let end = path_of(&ui, 0).nodes[2].pos;
    ui.click_at(view.to_screen(end), Modifiers::default());
    ui.click_at(at(60.0, 300.0), Modifiers::default());
    assert_eq!(path_of(&ui, 0).nodes.len(), 4);
    // Every step can be undone down to the empty layer.
    for _ in 0..5 {
        ui.key(Key::Z, command());
    }
    assert!(ui.layer().shapes.is_empty());
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn the_pen_inserts_nodes_into_an_outline_without_changing_it() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = path_of(&ui, 0);
    let middle = before.point_at(0, 1, 0.5);
    ui.key(Key::P, Modifiers::default());
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(middle), Modifiers::default());
    let after = path_of(&ui, 0);
    assert_eq!(after.nodes.len(), before.nodes.len() + 1);
    assert_eq!(selection(&ui), [(0, 1)]);
    assert!(after.nodes[1].pos.dist(middle) < 2.0 && after.nodes[1].smooth);
    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), before);
}

#[test]
fn rotating_and_scaling_take_the_handles_along() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = ui.layer().clone();
    let (min, max) = font(&ui).layer_bounds(&before, 0).unwrap();
    let middle = min.lerp(max, 0.5);
    let (_, view) = ui.canvas_view();

    // Nothing is selected, so the whole drawing turns. Shift gives 90 degrees.
    ui.key(Key::T, Modifiers::default());
    let from = view.to_screen(middle.add(P::new(150.0, 0.0)));
    let to = view.to_screen(middle.add(P::new(4.0, 150.0)));
    ui.drag(from, to, shifted());
    let turned = path_of(&ui, 0);
    let crate::model::Shape::Path { path } = &before.shapes[0] else {
        panic!()
    };
    assert!(
        turned.nodes[0]
            .hout
            .dist(path.nodes[0].hout.rotate(std::f64::consts::FRAC_PI_2))
            < 1e-6
    );
    let box_after = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    assert!((box_after.1.x - box_after.0.x - (max.y - min.y)).abs() < 1e-6);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), before);

    // Pulling a side of the box scales one direction only.
    ui.key(Key::S, Modifiers::default());
    let side = view.to_screen(P::new(max.x, middle.y));
    ui.drag(side, side + Vec2::new(50.0, 0.0), Modifiers::default());
    let (low, high) = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    assert!((low.x - min.x).abs() < 1e-6 && (high.y - max.y).abs() < 1e-6);
    assert!((high.x - max.x - 50.0 / view.scale as f64).abs() < 1.5);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), before, "a drag is one undo step");
}

#[test]
fn escape_takes_a_running_drag_back() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let before = ui.layer().clone();
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    ui.pointer_moved(node);
    ui.pointer_button(node, true, Modifiers::default());
    ui.pointer_moved(node + Vec2::new(30.0, 30.0));
    assert_ne!(*ui.layer(), before);
    ui.key(Key::Escape, Modifiers::default());
    assert_eq!(*ui.layer(), before);
    ui.pointer_moved(node + Vec2::new(60.0, 60.0));
    ui.pointer_button(node + Vec2::new(60.0, 60.0), false, Modifiers::default());
    ui.frame();
    assert_eq!(*ui.layer(), before, "the cancelled drag does not continue");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.can_undo() && !doc.dirty);
}

#[test]
fn clicking_an_outline_selects_its_segment_and_a_double_click_the_contour() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let path = path_of(&ui, 0);
    let place = path.point_at(0, 1, 0.5);
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(place), Modifiers::default());
    assert_eq!(selection(&ui), [(0, 0), (0, 1)]);
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::default());
    ui.click_at(view.to_screen(place), Modifiers::default());
    assert_eq!(selection(&ui).len(), path.nodes.len());
    // Alt turns the curve into a line and back into a curve.
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::ALT);
    assert!(path_of(&ui, 0).is_line_segment(0, 1));
    let place = path_of(&ui, 0).point_at(0, 1, 0.4);
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::ALT);
    assert!(!path_of(&ui, 0).is_line_segment(0, 1));
    // A double click on a node changes its type.
    for _ in 0..40 {
        ui.frame();
    }
    let smooth = path.nodes[2].smooth;
    let node = view.to_screen(path.nodes[2].pos);
    ui.click_at(node, Modifiers::default());
    ui.click_at(node, Modifiers::default());
    assert_eq!(path_of(&ui, 0).nodes[2].smooth, !smooth);
}

#[test]
fn components_can_be_selected_moved_and_opened() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let doc = ui.app.doc.as_mut().unwrap();
    doc.edit_layer(rune, layer, |layer| {
        layer.shapes = vec![crate::model::Shape::Component {
            component: crate::model::Component::new("o"),
        }];
    });
    ui.frame();
    let (min, max) = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    let stem = P::new(min.x + 30.0, (min.y + max.y) * 0.5);
    let (_, view) = ui.canvas_view();
    let grip = view.to_screen(stem);
    ui.click_at(grip, Modifiers::default());
    assert_eq!(selection(&ui), [(0, 0)]);
    ui.drag(grip, grip + Vec2::new(40.0, -20.0), Modifiers::default());
    let moved = font(&ui).layer_bounds(ui.layer(), 0).unwrap().0;
    assert!((moved.x - min.x - 40.0 / view.scale as f64).abs() <= 1.0);
    ui.key(Key::ArrowLeft, shifted());
    let nudged = font(&ui).layer_bounds(ui.layer(), 0).unwrap().0;
    assert!((moved.x - nudged.x - 10.0).abs() < 1e-9);
    for _ in 0..40 {
        ui.frame();
    }
    let grip = view.to_screen(P::new(
        nudged.x + 30.0,
        (min.y + max.y) * 0.5 + nudged.y - min.y,
    ));
    ui.click_at(grip, Modifiers::default());
    ui.click_at(grip, Modifiers::default());
    assert_eq!(
        ui.app.active_rune_name(),
        "o",
        "a double click opens the base"
    );
}

#[test]
fn arrow_keys_nudge_wherever_the_pointer_is_but_not_while_typing() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let start = ui.node_pos(0, 0);
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0)];
    ui.pointer_moved(Pos2::new(5.0, 5.0));
    ui.key(Key::ArrowRight, Modifiers::default());
    ui.key(Key::ArrowUp, shifted());
    assert_eq!(ui.node_pos(0, 0), start.add(P::new(1.0, 10.0)));
    ui.key(Key::Z, command());
    assert_eq!(
        ui.node_pos(0, 0),
        start.add(P::new(1.0, 0.0)),
        "each press is a step"
    );
    ui.click("metric.width_key");
    ui.key(Key::ArrowRight, Modifiers::default());
    assert_eq!(ui.node_pos(0, 0), start.add(P::new(1.0, 0.0)));
}

#[test]
fn the_hand_follows_the_pointer_for_the_whole_drag() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::H, Modifiers::default());
    let (canvas, view) = ui.canvas_view();
    let grip = view.to_font(canvas.center());
    ui.drag(
        canvas.center(),
        canvas.center() + Vec2::new(150.0, 90.0),
        Modifiers::default(),
    );
    let (_, view) = ui.canvas_view();
    let now = view.to_screen(grip);
    assert!(
        now.distance(canvas.center() + Vec2::new(150.0, 90.0)) < 1.0,
        "{now:?}"
    );
}

#[test]
fn locked_and_hidden_layers_cannot_be_drawn_on() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    for hide in [false, true] {
        let target = ui.app.doc.as_mut().unwrap().layer_mut(rune, layer).unwrap();
        target.locked = !hide;
        target.visible = !hide;
        let before = ui.layer().clone();
        ui.key(Key::V, Modifiers::default());
        ui.drag(node, node + Vec2::new(40.0, 40.0), Modifiers::default());
        ui.app.editor.current_mut().unwrap().selection = if hide { vec![] } else { vec![(0, 0)] };
        ui.key(Key::ArrowUp, Modifiers::default());
        ui.key(Key::R, Modifiers::default());
        ui.drag(node, node + Vec2::new(40.0, 40.0), Modifiers::default());
        ui.key(Key::P, Modifiers::default());
        ui.click_at(node + Vec2::new(70.0, 0.0), Modifiers::default());
        assert_eq!(*ui.layer(), before, "hidden: {hide}");
        assert!(!ui.app.doc.as_ref().unwrap().can_undo());
    }
}

#[test]
fn select_tool_clears_the_anchor_selection_before_deleting() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click("Anker (A)");
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(P::new(300.0, 300.0)), Modifiers::default());
    ui.frame();
    assert_eq!(ui.app.editor.current().unwrap().anchor, Some(0));

    ui.click("Auswahl (V)");
    ui.click_at(view.to_screen(P::new(10.0, 10.0)), Modifiers::default());
    ui.frame();
    assert!(ui.app.editor.current().unwrap().anchor.is_none());
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(
        ui.layer().anchors.len(),
        1,
        "Delete with the select tool must not remove anchors"
    );
}

#[test]
fn measurement_guides_create_drag_delete_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    // Guides share a button with Measure; the right-click menu reaches them.
    ui.secondary_click(&format!("{} (M)", crate::i18n::t("Measure")));
    ui.click(&format!("tool.alternative.{}", crate::i18n::t("Guides")));
    assert_eq!(ui.app.editor.tool, Tool::Guides);
    ui.settle();
    assert!(hits::get(&format!("{} (G)", crate::i18n::t("Guides"))).is_some());

    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(P::new(280.0, 260.0)), Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().guides.len(), 1);
    let guide = ui.layer().guides[0].clone();
    assert_eq!(guide.axis, crate::model::GuideAxis::Horizontal);
    assert!((guide.pos.y - 260.0).abs() <= 1.0, "created at the click");
    assert_eq!(ui.app.editor.current().unwrap().guide, Some(0));

    // Dragging the line moves it without creating another guide or history step.
    let from = view.to_screen(P::new(120.0, guide.pos.y));
    let to = view.to_screen(P::new(120.0, guide.pos.y + 90.0));
    ui.drag(from, to, Modifiers::default());
    let dragged = ui.layer().guides[0].pos.y;
    assert!(
        (dragged - (guide.pos.y + 90.0)).abs() <= 2.0,
        "dragged to {dragged}"
    );
    assert_eq!(
        ui.layer().guides.len(),
        1,
        "dragging an existing guide creates no duplicate"
    );
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().guides[0].pos.y, guide.pos.y);
    assert_eq!(
        ui.layer().guides.len(),
        1,
        "one undo keeps the newly created guide"
    );

    // Shift-click creates a vertical guide at the click position.
    ui.click_at(view.to_screen(P::new(320.0, 220.0)), shifted());
    ui.frame();
    assert_eq!(ui.layer().guides.len(), 2);
    let vertical = ui.layer().guides[1].clone();
    assert_eq!(vertical.axis, crate::model::GuideAxis::Vertical);
    assert!((vertical.pos.x - 320.0).abs() <= 1.0);

    // The inspector row selects a guide; Delete removes it as one step.
    ui.app.screenshot_scroll_inspector = Some(560.0);
    ui.frame();
    ui.click("guide.0");
    assert_eq!(ui.app.editor.current().unwrap().guide, Some(0));
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(ui.layer().guides.len(), 1);
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().guides.len(), 2, "undo restores the guide");

    // Both guides survive saving and reopening.
    let path = sample_path("guides.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save guides");
    let reopened = Document::open(&path).expect("reopen guides");
    let tab = ui.app.editor.current().unwrap().clone();
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    assert_eq!(layer.guides.len(), 2);
    assert_eq!(layer.guides[0].axis, crate::model::GuideAxis::Horizontal);
    assert_eq!(layer.guides[1].axis, crate::model::GuideAxis::Vertical);

    // Delete with another tool must leave guides untouched.
    ui.click(&format!("{} (V)", crate::i18n::t("Select")));
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(ui.layer().guides.len(), 2);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn vertical_metrics_drag_undo_redo_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    let (_, view) = ui.canvas_view();
    let before = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    let descender_before = ui.app.doc.as_ref().unwrap().font.masters[0].descender;
    let handle = ui.hit("vmetric.ascender").center();
    ui.drag(
        handle,
        Pos2::new(handle.x, handle.y - 40.0),
        Modifiers::default(),
    );
    let after = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    assert!(
        (after - (before + 40.0 / view.scale as f64)).abs() < 2.0,
        "dragging the ascender label updates the master metric: {before} -> {after}"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].descender,
        descender_before,
        "other vertical metrics stay untouched"
    );

    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].ascender,
        before
    );
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters[0].ascender, after);

    let path = sample_path("vertical-metrics.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save vertical metrics");
    let reopened = Document::open(&path).expect("reopen vertical metrics");
    assert_eq!(reopened.font.masters[0].ascender, after);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn node_on_a_metric_label_moves_instead_of_the_metric() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let label = ui.hit("vmetric.ascender").center();
    let (_, view) = ui.canvas_view();
    let spot = view.to_font(label);
    let target = ui.app.doc.as_mut().unwrap().layer_mut(rune, layer).unwrap();
    let crate::model::Shape::Path { path } = &mut target.shapes[0] else {
        panic!("first shape is a path");
    };
    path.nodes[0].pos = spot;
    ui.frame();

    let ascender = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    ui.key(Key::V, Modifiers::default());
    ui.drag(label, label + Vec2::new(0.0, -40.0), Modifiers::default());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].ascender,
        ascender,
        "the metric under the node stays put"
    );
    let moved = ui.node_pos(0, 0);
    assert!(
        (moved.y - (spot.y + 40.0 / view.scale as f64)).abs() < 2.0,
        "the node follows the drag: {spot:?} -> {moved:?}"
    );
}

#[test]
fn a_duplicate_on_top_of_its_original_is_dragged_as_a_whole() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().shapes.clone();
    ui.app.editor.select(vec![(0, 0), (0, 1), (0, 2), (0, 3)]);
    ui.key(Key::D, command());
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    let corners = |ui: &Ui| -> Vec<P> { (0..4).map(|node| ui.node_pos(2, node)).collect() };
    let before = corners(&ui);
    // The copy covers its original exactly; grabbing a node takes the copy.
    let (_, view) = ui.canvas_view();
    let start = view.to_screen(before[0]);
    ui.drag(
        start,
        Pos2::new(start.x + 60.0, start.y),
        Modifiers::default(),
    );
    assert_eq!(&ui.layer().shapes[..2], &original[..], "the original stays");
    let shift = ui.node_pos(2, 0).sub(before[0]);
    assert!(shift.x > 0.0 && shift.y == 0.0, "{shift:?}");
    let moved: Vec<P> = before.iter().map(|pos| pos.add(shift)).collect();
    assert_eq!(corners(&ui), moved, "the copy moves as a whole");
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    ui.key(Key::ArrowRight, Modifiers::default());
    assert_eq!(ui.node_pos(2, 3), moved[3].add(P::new(1.0, 0.0)));
}

#[test]
fn dragging_a_handle_changes_the_handles_of_all_selected_nodes_alike() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = path_of(&ui, 0);
    let count = before.nodes.len();
    assert!(count >= 4, "the o has a round outer contour");
    let opposite = count / 2;
    assert!(!before.nodes[0].hout.is_zero() && !before.nodes[opposite].hout.is_zero());
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (0, opposite)];
    ui.frame();
    let (_, view) = ui.canvas_view();

    // Pull the outgoing handle of the first node to one and a half times
    // its length.
    let node = before.nodes[0].clone();
    let from = view.to_screen(node.pos.add(node.hout));
    let to = view.to_screen(node.pos.add(node.hout.mul(1.5)));
    ui.drag(from, to, Modifiers::default());

    let after = path_of(&ui, 0);
    let grown = after.nodes[0].hout.len() / node.hout.len();
    assert!(
        (grown - 1.5).abs() < 0.05,
        "the dragged handle grew: {grown}"
    );
    // On the far side of the O the incoming handle points the same way as
    // the dragged outgoing one, so that is the one that follows.
    let other = before.nodes[opposite].hin;
    assert!(
        other.dot(node.hout) > 0.0,
        "parallel handles point the same way"
    );
    let followed = after.nodes[opposite].hin;
    assert!(
        (followed.len() / other.len() - grown).abs() < 0.05,
        "the other selected node's handle grew alike"
    );
    assert!(same_direction(followed, other), "its direction stays");
    // Smooth nodes keep their opposite handle in line.
    let outgoing = after.nodes[opposite].hout;
    assert!(outgoing.is_zero() || same_direction(outgoing, followed.mul(-1.0)));
    // Nodes outside the selection keep their handles.
    for index in (1..count).filter(|index| *index != opposite) {
        assert_eq!(after.nodes[index].hout, before.nodes[index].hout);
    }
    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), before, "one undo step");
}

#[test]
fn ctrl_drag_scales_both_handles_of_every_selected_node() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = path_of(&ui, 0);
    let opposite = before.nodes.len() / 2;
    for index in [0, opposite] {
        let node = &before.nodes[index];
        assert!(
            !node.hin.is_zero() && !node.hout.is_zero(),
            "node {index} has two handles"
        );
    }
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (0, opposite)];
    ui.frame();
    let (_, view) = ui.canvas_view();

    let node = before.nodes[0].clone();
    let from = view.to_screen(node.pos.add(node.hout));
    let to = view.to_screen(node.pos.add(node.hout.mul(1.5)));
    ui.drag(from, to, command());

    let after = path_of(&ui, 0);
    let grown = after.nodes[0].hout.len() / node.hout.len();
    assert!(
        (grown - 1.5).abs() < 0.05,
        "the dragged handle grew: {grown}"
    );
    for index in [0, opposite] {
        let (was, now) = (&before.nodes[index], &after.nodes[index]);
        for (side, old, new) in [("in", was.hin, now.hin), ("out", was.hout, now.hout)] {
            let factor = new.len() / old.len();
            assert!(
                (factor - grown).abs() < 0.05,
                "node {index} {side}: {factor} vs {grown}"
            );
            assert!(
                same_direction(new, old),
                "node {index} {side} keeps its direction"
            );
        }
        assert_eq!(now.smooth, was.smooth, "the node type stays");
    }
    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), before, "one undo step");
}

fn same_direction(a: P, b: P) -> bool {
    a.dot(b) / (a.len() * b.len()) > 0.999
}

#[test]
fn parallel_handles_of_selected_nodes_turn_the_same_way() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let opposite = path_of(&ui, 0).nodes.len() / 2;
    // Corner nodes, so each handle moves on its own and the follower's
    // other handle cannot hide which one was turned.
    {
        let tab = ui.app.editor.current_mut().unwrap();
        tab.selection = vec![(0, 0), (0, opposite)];
        let (rune, layer) = (tab.rune_id, tab.layer_id);
        let layer = ui.app.doc.as_mut().unwrap().layer_mut(rune, layer).unwrap();
        let crate::model::Shape::Path { path } = &mut layer.shapes[0] else {
            panic!("the o is a path");
        };
        path.nodes[0].smooth = false;
        path.nodes[opposite].smooth = false;
    }
    let before = path_of(&ui, 0);
    ui.frame();
    let (_, view) = ui.canvas_view();

    // Swing the tip of the first node's outgoing handle sideways.
    let node = before.nodes[0].clone();
    let sideways = P::new(-node.hout.y, node.hout.x).mul(0.3);
    let from = view.to_screen(node.pos.add(node.hout));
    let to = view.to_screen(node.pos.add(node.hout).add(sideways));
    ui.drag(from, to, Modifiers::default());

    let after = path_of(&ui, 0);
    let moved = after.nodes[0].hout.sub(node.hout);
    assert!(moved.dot(sideways) > 0.0, "the dragged tip moved sideways");
    // The parallel handle on the far side swings its tip the same way,
    // not mirrored against it.
    let other = &before.nodes[opposite];
    let (was, now) = if other.hin.dot(node.hout) > 0.0 {
        (other.hin, after.nodes[opposite].hin)
    } else {
        (other.hout, after.nodes[opposite].hout)
    };
    let followed = now.sub(was);
    assert!(
        followed.dot(moved) / (followed.len() * moved.len()) > 0.9,
        "the follower's tip moves with the dragged one: {moved:?} vs {followed:?}"
    );
    assert!(
        same_direction(now, after.nodes[0].hout),
        "the handles stay parallel"
    );
}

#[test]
fn the_corner_tool_rounds_the_corner_it_is_dragged_from() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.app.editor.snap = false;
    ui.click("Ecken runden (C)");
    assert_eq!(ui.app.editor.tool, Tool::Corner);
    ui.key(Key::V, Modifiers::default());
    ui.key(Key::C, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Corner, "C picks the corner tool");

    let before = path_of(&ui, 0);
    assert!(!before.nodes[0].smooth, "the demo A starts with a corner");
    let corner = before.nodes[0].pos;
    let (_, view) = ui.canvas_view();
    let screen = view.to_screen(corner);
    ui.drag(screen, screen + Vec2::new(30.0, 0.0), Modifiers::default());

    let after = path_of(&ui, 0);
    assert_eq!(
        after.nodes.len(),
        before.nodes.len() + 1,
        "one corner became two nodes"
    );
    assert!(after.nodes[0].smooth && after.nodes[1].smooth);
    assert!(
        after.nodes.iter().all(|node| node.pos != corner),
        "the sharp corner is gone"
    );
    let radius = 30.0 / view.scale as f64;
    assert!(
        (after.nodes[1].pos.dist(corner) - radius).abs() < 2.0,
        "the drag sets the radius"
    );
    assert!(ui.app.editor.current().unwrap().selection.is_empty());

    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), before, "one undo step");
}

#[test]
fn the_corner_tool_does_nothing_away_from_nodes() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::C, Modifiers::default());
    let before = ui.layer().clone();
    let (_, view) = ui.canvas_view();
    // Empty canvas: nothing to round.
    let empty = view.to_screen(crate::model::P::new(-400.0, -400.0));
    ui.drag(empty, empty + Vec2::new(30.0, 0.0), Modifiers::default());
    assert_eq!(ui.layer(), &before);
}

#[test]
fn the_serif_tool_hangs_serifs_on_the_nodes_it_clicks() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::F, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Serif, "F picks the serif tool");
    ui.settle();
    assert!(
        hits::get("Serife (F)").is_some(),
        "it takes the corner button"
    );

    let before = ui.layer().clone();
    let corner = |ui: &Ui, node: usize| {
        let (_, view) = ui.canvas_view();
        view.to_screen(ui.node_pos(0, node))
    };
    // Without a serif in the font a click has nothing to attach.
    ui.click_at(corner(&ui, 0), Modifiers::default());
    assert_eq!(ui.layer(), &before);

    ui.click("serif.new");
    ui.settle();
    assert_eq!(ui.app.editor.serif.as_deref(), Some("_corner.serif"));
    ui.click_at(corner(&ui, 0), Modifiers::default());
    let found: Vec<_> = ui
        .layer()
        .serifs()
        .map(|(key, serif)| (key, serif.clone()))
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, (0, 0));
    assert_eq!(found[0].1.base, "_corner.serif");

    // Alt turns it, the Inspector turns it back.
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    ui.click_at(corner(&ui, 0), alt);
    let mirrored = |ui: &Ui| ui.layer().serifs().next().map(|(_, serif)| serif.mirrored);
    assert_eq!(mirrored(&ui), Some(!found[0].1.mirrored));
    ui.settle();
    ui.click("serif.0.0.mirror");
    assert_eq!(mirrored(&ui), Some(found[0].1.mirrored));

    // A second click takes it off, and so does the Inspector.
    ui.click_at(corner(&ui, 0), Modifiers::default());
    assert_eq!(ui.layer(), &before);
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().serifs().count(), 1, "one undo step");
    ui.settle();
    ui.click("serif.0.0.detach");
    assert_eq!(ui.layer(), &before);

    // With several nodes selected, one click serves them all.
    ui.app.editor.select(vec![(0, 0), (0, 1)]);
    ui.settle();
    ui.click_at(corner(&ui, 1), Modifiers::default());
    assert_eq!(ui.layer().serifs().count(), 2);
    ui.key(Key::Z, command());
    assert_eq!(ui.layer(), &before);
    ui.app.editor.select(vec![(0, 0), (0, 1)]);
    ui.settle();
    ui.click("serif.attach");
    assert_eq!(ui.layer().serifs().count(), 2);
}
