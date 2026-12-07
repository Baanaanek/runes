//! Path menu commands, boolean operations, filters and findings.

use super::*;

#[test]
fn filters_apply_to_the_selection_with_one_undo_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    ui.click("menu.filter");
    ui.click("menu.filter.stroke");
    assert!(matches!(ui.app.modal, Modal::Stroke(_)));
    ui.click("stroke.apply");
    assert!(matches!(ui.app.modal, Modal::None));
    assert_ne!(*ui.layer(), original, "stroke changes the outline");
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);

    ui.open_edit("H");
    let corners = ui.layer().shapes.iter().map(|shape| match shape {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => 0,
    });
    let corners: usize = corners.sum();
    ui.app.editor.select(vec![(0, 0)]);
    ui.frame();
    ui.click("menu.filter");
    ui.click("menu.filter.round_corners");
    assert!(matches!(ui.app.modal, Modal::RoundCorners(_)));
    ui.click("round_corners.apply");
    let nodes = ui.layer().full_selection().len();
    assert_eq!(nodes, corners + 1, "one corner became two nodes");
}

#[test]
fn offset_curve_dialog_applies_as_one_undo_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    let paths = original
        .shapes
        .iter()
        .filter(|shape| matches!(shape, crate::model::Shape::Path { .. }))
        .count();

    ui.click("menu.filter");
    ui.click("menu.filter.offset_curve");
    assert!(matches!(ui.app.modal, Modal::OffsetCurve(_)));
    ui.click("offset_curve.make_stroke");
    ui.click("offset_curve.apply");
    assert!(matches!(ui.app.modal, Modal::None));

    let after = ui
        .layer()
        .shapes
        .iter()
        .filter(|shape| matches!(shape, crate::model::Shape::Path { .. }))
        .count();
    assert_eq!(after, paths * 2, "every contour became a stroke ring");

    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);
}

#[test]
fn every_filter_opens_its_dialog_from_the_filter_menu() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    for (row, kind) in [
        ("menu.filter.offset_curve", "Offset Curve"),
        ("menu.filter.round_corners", "Round Corners"),
        ("menu.filter.simplify", "Simplify"),
        ("menu.filter.slant", "Slant"),
        ("menu.filter.stroke", "Stroke"),
    ] {
        ui.click("menu.filter");
        ui.click(row);
        let opened = match &ui.app.modal {
            Modal::OffsetCurve(_) => "Offset Curve",
            Modal::RoundCorners(_) => "Round Corners",
            Modal::Simplify(_) => "Simplify",
            Modal::Slant(_) => "Slant",
            Modal::Stroke(_) => "Stroke",
            _ => "",
        };
        assert_eq!(opened, kind, "{row} opens its dialog");
        ui.key(Key::Escape, Modifiers::default());
        assert!(matches!(ui.app.modal, Modal::None), "{row} cancels");
    }
}

#[test]
fn findings_lead_to_the_contour_and_can_be_fixed() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        let rune = font.runes.iter_mut().find(|rune| rune.name == "H").unwrap();
        let open = crate::model::RPath::new(
            vec![
                crate::model::Node::corner(0.0, 0.0),
                crate::model::Node::corner(90.0, 0.0),
                crate::model::Node::corner(90.0, 90.0),
            ],
            false,
        );
        if let crate::model::Shape::Path { path } = &mut rune.layers[0].shapes[0] {
            path.reverse_direction();
        }
        rune.layers[0]
            .shapes
            .push(crate::model::Shape::Path { path: open });
    }
    ui.app.actions.push(Action::CheckFont);
    ui.frame();
    ui.frame();
    ui.click("check.OpenContour");
    ui.click("check.OpenContour.0");
    assert_eq!(
        (ui.app.mode, ui.app.active_rune_name()),
        (Mode::Edit, "H".to_string())
    );
    let last = ui.layer().shapes.len() - 1;
    assert_eq!(selection(&ui), [(last, 0), (last, 1), (last, 2)]);

    ui.click("check.fix.Direction");
    assert!(
        hits::get("check.Direction").is_none(),
        "the list is up to date"
    );
    ui.key(Key::Z, command());
    ui.frame();
    assert!(hits::get("check.Direction").is_some());
}

/// The shapes of the layer in the editor, to compare whole states.
fn shapes(ui: &Ui) -> Vec<crate::model::Shape> {
    ui.layer().shapes.clone()
}

fn first_path_nodes(ui: &Ui) -> Vec<crate::model::Node> {
    match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.nodes.clone(),
        _ => panic!("expected a path"),
    }
}

/// After a command: one undo brings `before` back, one redo the result, and
/// the result survives Save As and a reopen as a clean document.
/// `clean_before` says whether the document was saved before the command.
fn assert_undo_redo_and_reload<T: PartialEq + std::fmt::Debug>(
    ui: &mut Ui,
    file: &str,
    rune: &str,
    observe: impl Fn(&Ui) -> T,
    before: T,
    clean_before: bool,
) {
    let after = observe(ui);
    assert_ne!(after, before, "the command changes the drawing");
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert_eq!(observe(ui), before, "one undo restores the state before");
    if clean_before {
        assert!(
            !ui.app.doc.as_ref().unwrap().dirty,
            "undo returns to the saved state"
        );
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(observe(ui), after, "redo brings the result back");

    let path = sample_path(file);
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists());
    ui.app.open_path(path);
    ui.frame();
    ui.open_edit(rune);
    assert_eq!(observe(ui), after, "the result survives save and reload");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
}

#[test]
fn add_extremes_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");

    // Turned, the curves have their extremes between the nodes.
    let (rune, id) = (ui.app.editor.current().unwrap().rune_id, ui.layer().id);
    let layer = ui.app.doc.as_mut().unwrap().layer_mut(rune, id).unwrap();
    let all = layer.full_selection();
    layer.transform_selection(&all, crate::drawing::rotation(0.4));
    let before = shapes(&ui);
    let nodes = first_path_nodes(&ui).len();
    ui.click("menu.path");
    ui.click("path.add_extremes");
    assert!(
        first_path_nodes(&ui).len() > nodes,
        "extreme nodes are inserted into the curved contours"
    );
    assert_undo_redo_and_reload(&mut ui, "extremes.runes", "n", shapes, before, false);
}

#[test]
fn force_extremes_splits_short_segments_via_alt_click() {
    let mut ui = Ui::new();
    ui.open_demo();

    // A deliberately tiny curved segment: regular Add Extremes skips it,
    // Force Extremes must split it. Build it through the document API, save it
    // clean and reopen it so the test starts from a saved state.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let id = doc.add_rune("tiny", None);
        let rune = doc.font.runes.iter_mut().find(|r| r.id == id).unwrap();
        rune.layers.first_mut().unwrap().shapes = vec![crate::model::Shape::Path {
            path: crate::model::RPath::new(
                vec![
                    crate::model::Node::curve(P::new(100.0, 100.0), P::ZERO, P::new(0.0, 0.3)),
                    crate::model::Node::curve(P::new(100.6, 100.0), P::new(0.0, 0.3), P::ZERO),
                ],
                false,
            ),
        }];
    }
    let path = sample_path("force-extremes-start.runes");
    ui.app.doc.as_mut().unwrap().save_as(&path).unwrap();
    ui.app.open_path(path);
    ui.frame();
    ui.open_edit("tiny");

    let before = shapes(&ui);
    assert_eq!(first_path_nodes(&ui).len(), 2);
    ui.click("menu.path");
    ui.click("path.add_extremes");
    assert_eq!(
        shapes(&ui),
        before,
        "regular Add Extremes skips short segments"
    );
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.click("menu.path");
    ui.click_mod("path.add_extremes", Modifiers::ALT);
    assert_eq!(first_path_nodes(&ui).len(), 3, "Alt-click forces the split");
    assert_undo_redo_and_reload(
        &mut ui,
        "force-extremes.runes",
        "tiny",
        shapes,
        before,
        true,
    );
}

#[test]
fn make_node_first_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(ui.node_pos(0, 3)), Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 3)]);
    let before: Vec<P> = first_path_nodes(&ui).iter().map(|n| n.pos).collect();
    assert!(before.len() > 3 && before[3] != before[0]);

    ui.click("menu.path");
    ui.click("path.make_node_first");

    let order: Vec<P> = first_path_nodes(&ui).iter().map(|n| n.pos).collect();
    assert_eq!(
        order[0], before[3],
        "the clicked node becomes the start node"
    );
    assert_eq!(
        &order[..before.len() - 3],
        &before[3..],
        "the contour is only rotated"
    );
    assert_eq!(&order[before.len() - 3..], &before[..3]);
    assert_eq!(
        ui.app.editor.current().unwrap().selection,
        vec![(0, 0)],
        "the selection follows the node"
    );
    let positions = |ui: &Ui| {
        first_path_nodes(ui)
            .iter()
            .map(|n| n.pos)
            .collect::<Vec<P>>()
    };
    assert_undo_redo_and_reload(&mut ui, "make-first.runes", "n", positions, before, true);
    assert!(matches!(&ui.layer().shapes[0], crate::model::Shape::Path { path } if path.closed));
}

#[test]
fn decompose_components_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");
    let before = shapes(&ui);
    assert_eq!(
        before
            .iter()
            .filter(|s| matches!(s, crate::model::Shape::Component { .. }))
            .count(),
        2
    );

    ui.click("menu.path");
    ui.click("path.decompose");

    let starts: Vec<P> = ui
        .layer()
        .shapes
        .iter()
        .map(|shape| match shape {
            crate::model::Shape::Path { path } => path.nodes[0].pos,
            _ => panic!("every colon component should become a path"),
        })
        .collect();
    assert_eq!(starts, vec![P::new(60.0, 0.0), P::new(60.0, 260.0)]);
    assert_undo_redo_and_reload(&mut ui, "decompose.runes", "colon", shapes, before, true);
}

#[test]
fn create_component_from_selection_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");
    ui.key(Key::V, Modifiers::default());

    let nodes = first_path_nodes(&ui);
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(nodes[3].pos), Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 3)]);
    // The drawing of n and the rune the component points to, if any.
    let observe = |ui: &Ui| {
        let base = font(ui)
            .rune_by_name("n.part")
            .map(|rune| (rune.export, rune.master_layer(0).unwrap().shapes.clone()));
        (shapes(ui), base)
    };
    let before = observe(&ui);
    assert!(before.1.is_none());

    ui.click("menu.rune");
    ui.click("rune.create_component");

    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), 1);
    let crate::model::Shape::Component { component } = &layer.shapes[0] else {
        panic!("the selected path should become a component");
    };
    assert_eq!(component.base, "n.part");
    assert!(component.transform.is_identity());
    assert!(ui.app.editor.current().unwrap().selection.is_empty());
    let (export, base_shapes) = observe(&ui).1.expect("the base rune exists");
    assert!(!export, "the base rune is not exported on its own");
    assert!(
        matches!(&base_shapes[..], [crate::model::Shape::Path { path }] if path.nodes == nodes),
        "the base rune owns the path"
    );
    assert_undo_redo_and_reload(
        &mut ui,
        "create-component.runes",
        "n",
        observe,
        before,
        true,
    );
}

/// Adds a rectangle that overlaps the first contour of A and returns the
/// selection of both.
fn with_overlapping_rectangle(ui: &mut Ui) -> Vec<(usize, usize)> {
    let added = ui.layer().shapes.len();
    let tab = ui.app.editor.current().unwrap().clone();
    ui.app.doc.as_mut().unwrap().add_rectangle(
        tab.rune_id,
        tab.layer_id,
        250.0,
        100.0,
        300.0,
        300.0,
    );
    vec![(0, 0), (added, 0)]
}

fn first_segment(_: &mut Ui) -> Vec<(usize, usize)> {
    vec![(0, 0), (0, 1)]
}

fn first_path(layer: &crate::model::Layer) -> &crate::model::RPath {
    match &layer.shapes[0] {
        crate::model::Shape::Path { path } => path,
        _ => panic!("expected the outline of A"),
    }
}

fn the_result_stays_selected(ui: &mut Ui, _: &crate::model::Layer) {
    let layer = ui.layer();
    let selected = &ui.app.editor.current().unwrap().selection;
    assert!(!selected.is_empty(), "the result stays selected");
    for (shape, _) in selected {
        assert!(
            matches!(layer.shapes.get(*shape), Some(crate::model::Shape::Path { path }) if path.closed),
            "the selection points at closed result paths"
        );
    }
}

fn overlap_is_merged(ui: &mut Ui, before: &crate::model::Layer) {
    assert!(
        ui.layer().shapes.len() < before.shapes.len(),
        "the overlapping contours became one"
    );
    the_result_stays_selected(ui, before);
}

fn curve_is_fitted(ui: &mut Ui, before: &crate::model::Layer) {
    let (path, old) = (first_path(ui.layer()), first_path(before));
    assert!(!path.nodes[0].hout.is_zero(), "the start handle was fitted");
    assert!(!path.nodes[1].hin.is_zero(), "the end handle was fitted");
    let positions =
        |path: &crate::model::RPath| path.nodes.iter().map(|n| n.pos).collect::<Vec<_>>();
    assert_eq!(positions(path), positions(old), "on-curve points stay put");
    assert!(path.closed);
    assert!(
        ui.app.fit_curve_ready(),
        "an already smooth selection can be refitted"
    );
}

fn direction_is_reversed(ui: &mut Ui, before: &crate::model::Layer) {
    let (path, old) = (first_path(ui.layer()), first_path(before));
    let last = old.nodes.len() - 1;
    assert_eq!(
        (path.nodes.len(), path.closed),
        (old.nodes.len(), old.closed)
    );
    assert_eq!(path.nodes[0].pos, old.nodes[0].pos);
    assert_eq!(path.nodes[1].pos, old.nodes[last].pos);
    assert_eq!(path.nodes[last].pos, old.nodes[1].pos);
    assert!(
        path.signed_area() * old.signed_area() < 0.0,
        "the contour now runs the other way"
    );
    assert_eq!(
        ui.app.editor.current().unwrap().selection,
        vec![(0, 0), (0, last)],
        "the selected nodes keep their identity"
    );
}

/// A command on the contours of A, from the inspector or the Path menu.
struct PathCommand {
    clicks: &'static [&'static str],
    /// Prepares the layer and returns the selection the command acts on.
    select: fn(&mut Ui) -> Vec<(usize, usize)>,
    /// Selections that are not enough for the command.
    too_little: &'static [&'static [(usize, usize)]],
    ready: fn(&RunesApp) -> bool,
    /// Checks the result against the layer before the command.
    check: fn(&mut Ui, &crate::model::Layer),
}

/// Each command acts on the selection, leaves a sensible selection, and is
/// one undo step that brings back the drawing and the selection; redo brings
/// back the result. With too little selected it is unavailable and inert.
#[test]
fn path_commands_are_one_undo_step_that_restores_the_selection() {
    let booleans = |hit| PathCommand {
        clicks: hit,
        select: with_overlapping_rectangle,
        too_little: &[&[], &[(0, 0)]],
        ready: RunesApp::boolean_ready,
        check: the_result_stays_selected,
    };
    let commands = [
        booleans(&["boolean.union"]),
        booleans(&["boolean.subtract"]),
        booleans(&["boolean.intersect"]),
        booleans(&["boolean.exclude"]),
        PathCommand {
            clicks: &["boolean.remove_overlap"],
            select: with_overlapping_rectangle,
            // Without a selection it cleans the whole layer.
            too_little: &[],
            ready: RunesApp::remove_overlap_ready,
            check: overlap_is_merged,
        },
        PathCommand {
            clicks: &["boolean.fit_curve"],
            select: first_segment,
            too_little: &[&[], &[(0, 0)]],
            ready: RunesApp::fit_curve_ready,
            check: curve_is_fitted,
        },
        PathCommand {
            clicks: &["boolean.reverse_direction"],
            select: first_segment,
            too_little: &[&[]],
            ready: RunesApp::path_direction_ready,
            check: direction_is_reversed,
        },
        PathCommand {
            clicks: &["menu.path", "path.reverse_direction"],
            select: first_segment,
            too_little: &[&[]],
            ready: RunesApp::path_direction_ready,
            check: direction_is_reversed,
        },
    ];
    for command_under_test in commands {
        let name = command_under_test.clicks.join(" → ");
        let mut ui = Ui::new();
        ui.open_demo();
        ui.open_edit("A");
        let selection = (command_under_test.select)(&mut ui);
        ui.app.editor.current_mut().unwrap().selection = selection.clone();
        ui.frame();
        assert!((command_under_test.ready)(&ui.app), "{name} is ready");
        let before = ui.layer().clone();
        let font_before = font(&ui).clone();

        for hit in command_under_test.clicks {
            ui.click(hit);
        }
        assert!(ui.app.doc.as_ref().unwrap().dirty, "{name} edits the font");
        (command_under_test.check)(&mut ui, &before);
        let font_after = font(&ui).clone();

        ui.key(Key::Z, command());
        assert_eq!(
            font(&ui),
            &font_before,
            "{name}: one undo restores the drawing"
        );
        assert_eq!(
            ui.app.editor.current().unwrap().selection,
            selection,
            "{name}: undo restores the selection"
        );
        ui.key(Key::Y, command());
        assert_eq!(font(&ui), &font_after, "{name}: redo restores the result");
        assert!(!ui.app.editor.current().unwrap().selection.is_empty());
        ui.key(Key::Z, command());

        for too_little in command_under_test.too_little {
            ui.app.editor.current_mut().unwrap().selection = too_little.to_vec();
            ui.frame();
            assert!(
                !(command_under_test.ready)(&ui.app),
                "{name} needs more than {too_little:?}"
            );
            for hit in command_under_test.clicks {
                ui.click(hit);
            }
            ui.close_menu();
            assert_eq!(
                font(&ui),
                &font_before,
                "{name}: a disabled command changes nothing"
            );
        }
    }
}

#[test]
fn booleans_apply_the_frontmost_path_and_results_stay_draggable() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let both = with_overlapping_rectangle(&mut ui);
    let rectangle = both[1].0;
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    for selection in [vec![(rectangle, 0), (0, 0)], both.clone()] {
        let (base, operand) = ui
            .app
            .doc
            .as_ref()
            .unwrap()
            .boolean_operands(rune, layer, &[selection[0].0, selection[1].0])
            .unwrap();
        assert_eq!(
            operand.0, rectangle,
            "the path drawn last acts, whatever the order"
        );
        assert_eq!(
            base.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            vec![0]
        );
    }

    ui.app.editor.current_mut().unwrap().selection = both;
    ui.frame();
    ui.click("boolean.union");
    let (shape, node) = ui.app.editor.current().unwrap().selection[0];
    let before = ui.node_pos(shape, node);
    let (_, view) = ui.canvas_view();
    let from = view.to_screen(before);
    ui.drag(from, from + Vec2::new(12.0, -8.0), Modifiers::default());
    assert_ne!(
        ui.node_pos(shape, node),
        before,
        "a result node can be dragged"
    );
}

#[test]
fn subtract_cuts_only_where_the_frontmost_path_overlaps() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    // A separate contour beside the outline, like the dot of an i.
    let dot = doc
        .add_path(
            tab.rune_id,
            tab.layer_id,
            crate::model::RPath::rectangle(700.0, 600.0, 80.0, 80.0),
        )
        .unwrap();
    let cutter = doc
        .add_path(
            tab.rune_id,
            tab.layer_id,
            crate::model::RPath::rectangle(250.0, 100.0, 300.0, 300.0),
        )
        .unwrap();
    let dot_path = ui.layer().shapes[dot].clone();
    let shapes_before = ui.layer().shapes.len();
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (dot, 0), (cutter, 0)];
    ui.frame();
    ui.click("boolean.subtract");

    let layer = ui.layer();
    assert!(
        layer.shapes.iter().any(|shape| *shape == dot_path),
        "the contour the cut does not reach keeps its nodes"
    );
    assert!(
        layer.shapes.len() < shapes_before + 2,
        "the cutter is consumed and nothing else is added beyond the cut outline"
    );
    let result = &ui.app.editor.current().unwrap().selection;
    assert!(result
        .iter()
        .all(|(shape, _)| layer.shapes[*shape] != dot_path));
}

#[test]
fn resting_on_a_boolean_button_previews_without_changing_the_outline() {
    use crate::boolean::BooleanOp;

    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let both = with_overlapping_rectangle(&mut ui);
    ui.app.editor.current_mut().unwrap().selection = both;
    ui.frame();
    ui.scroll_into_view("boolean.subtract");
    let preview = crate::theme::ink::alpha(crate::theme::ink::accent_ink(), 150);
    let previewed = |ui: &Ui| {
        ui.painted().iter().any(|(_, shape)| {
            matches!(shape, egui::Shape::Mesh(mesh)
                if mesh.vertices.first().is_some_and(|vertex| vertex.color == preview))
        })
    };
    let (canvas, _) = ui.canvas_view();
    let away = canvas.left_top() + Vec2::new(20.0, 20.0);
    ui.pointer_moved(away);
    ui.frame();
    assert!(!previewed(&ui));
    let before = ui.layer().clone();

    let button = ui.hit("boolean.subtract").center();
    ui.pointer_moved(button);
    ui.frame();
    assert_eq!(
        ui.app.editor.boolean_preview(&ui.ctx),
        Some(BooleanOp::Subtract)
    );
    assert!(previewed(&ui), "the canvas paints the result");
    assert_eq!(*ui.layer(), before, "a preview changes nothing");

    ui.pointer_moved(away);
    ui.frame();
    ui.frame();
    assert_eq!(
        ui.app.editor.boolean_preview(&ui.ctx),
        None,
        "the preview leaves with the pointer"
    );
    assert!(!previewed(&ui));
}

#[test]
fn a_boolean_without_overlap_changes_nothing_and_says_why() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let away = ui
        .app
        .doc
        .as_mut()
        .unwrap()
        .add_path(
            tab.rune_id,
            tab.layer_id,
            crate::model::RPath::rectangle(2000.0, 0.0, 50.0, 50.0),
        )
        .unwrap();
    let before = ui.layer().clone();
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (away, 0)];
    ui.frame();
    ui.click("boolean.subtract");
    assert_eq!(*ui.layer(), before);
    assert!(ui
        .app
        .toast
        .as_ref()
        .is_some_and(|(text, _)| text.contains("überlappt")));
}
