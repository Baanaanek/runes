//! Secondary windows: handbook, history, plugins and empty states.

use super::*;

#[test]
fn plugins_dialog_lists_scripts_and_explains_its_folder() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.actions.push(Action::Plugins);
    ui.frame();
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::Plugins(_)));
    ui.hit("plugins.reload");
    ui.hit("plugins.run");
}

#[test]
fn empty_states_have_explicit_copy_in_each_redesigned_view() {
    let mut ui = Ui::new();
    assert!(hits::get("start.empty").is_some(), "empty recent documents");

    ui.open_demo();
    ui.app.font_view.search = "no-such-rune".to_string();
    ui.frame();
    assert!(hits::get("fontview.empty").is_some(), "empty search result");

    ui.app.font_view.search.clear();
    ui.app.doc.as_mut().unwrap().font.kerning.clear();
    ui.app.actions.push(Action::ShowKerning);
    ui.frame();
    ui.frame();
    assert!(hits::get("kerning.empty").is_some(), "empty kerning list");

    ui.app.editor.tabs.clear();
    ui.app.mode = crate::app::Mode::Edit;
    ui.frame();
    assert!(hits::get("editview.empty").is_some(), "empty editor canvas");
    assert!(
        hits::get("inspector.empty").is_some(),
        "empty inspector sidebar"
    );
}

#[test]
fn handbook_opens_contextual_guides_and_switches_between_them() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    ui.open_demo();
    ui.click("menu.help");
    assert!(
        hits::get(crate::i18n::t("Handbook")).is_some(),
        "Help offers the handbook"
    );
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(ref state) if state.guide == HandbookGuide::Runes
    ));
    assert!(hits::get("handbook.step.runes.0").is_some());
    assert!(hits::get("handbook.step.lite.0").is_none());

    ui.click("handbook.tab.lite");
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(ref state) if state.guide == HandbookGuide::Lite
    ));
    assert!(hits::get("handbook.step.lite.0").is_some());
    assert!(hits::get("handbook.step.runes.0").is_none());

    let runes = HandbookGuide::Runes.steps();
    let lite = HandbookGuide::Lite.steps();
    // Every step says something, and no title appears twice in one guide.
    for steps in [&runes, &lite] {
        let mut titles = std::collections::HashSet::new();
        for step in steps.iter() {
            assert!(
                !step.title.trim().is_empty() && !step.body.trim().is_empty(),
                "{:?}",
                step.title
            );
            assert!(titles.insert(step.title), "{:?} appears twice", step.title);
        }
    }
    assert!(
        runes.iter().any(|step| step.section == "First steps")
            && runes.iter().any(|step| step.section == "Production")
            && runes.iter().any(|step| step.section == "Reference"),
        "the Runes handbook is grouped into readable chapters"
    );
    assert!(runes.iter().all(|step| {
        !crate::i18n::t(step.title).is_empty() && !crate::i18n::t(step.body).is_empty()
    }));
    assert!(lite.iter().all(|step| {
        !crate::i18n::t(step.title).is_empty() && !crate::i18n::t(step.body).is_empty()
    }));
    assert_ne!(runes[0].body, lite[0].body);
    assert!(runes.iter().any(|step| step.title.contains("masters")));
    assert!(lite
        .iter()
        .any(|step| step.title == "Return to the complete editor"));

    ui.click("handbook.close");
    assert!(matches!(ui.app.modal, Modal::None));

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    ui.click("menu.help");
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(
        matches!(ui.app.modal, Modal::Handbook(ref state) if state.guide == HandbookGuide::Lite),
        "Lite opens its own guide first"
    );
    ui.key(Key::Escape, Modifiers::default());
    assert!(matches!(ui.app.modal, Modal::None));
}

#[test]
fn handbook_is_available_without_an_open_document() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    assert!(ui.app.doc.is_none());
    ui.click("menu.help");
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(ref state) if state.guide == HandbookGuide::Runes
    ));
    assert!(hits::get("handbook.step.runes.0").is_some());
    assert!(hits::get("handbook.tab.runes").is_some());
    assert!(hits::get("handbook.tab.lite").is_some());
    ui.click("handbook.close");
    assert!(matches!(ui.app.modal, Modal::None));
}

#[test]
fn handbook_and_shortcuts_stay_inside_a_small_window() {
    use crate::ui::dialogs::HandbookGuide;

    use crate::ui::dialogs::HandbookState;

    let mut ui = Ui::new();
    ui.screen = Vec2::new(760.0, 520.0);
    let screen = Rect::from_min_size(Pos2::ZERO, ui.screen);
    let mut searching = HandbookState::new(HandbookGuide::Runes);
    searching.query = "kontur".to_string();
    searching.both = true;
    let mut opened = searching.clone();
    opened.opened = Some(HandbookGuide::Runes.steps().len() - 1);
    opened.reveal = true;
    for (modal, id) in [
        (Modal::Shortcuts, "shortcuts"),
        (
            Modal::Handbook(HandbookState::new(HandbookGuide::Runes)),
            "handbook",
        ),
        (Modal::Handbook(searching), "handbook"),
        (Modal::Handbook(opened), "handbook"),
    ] {
        ui.app.modal = modal;
        for _ in 0..3 {
            ui.frame();
        }
        let rect = ui
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::new(id)))
            .expect("dialog is shown");
        assert!(
            screen.contains_rect(rect),
            "{id} fits the window: {rect:?} in {screen:?}"
        );
        if id == "handbook" {
            let close = ui.hit("handbook.close");
            assert!(
                rect.contains_rect(close),
                "the close button stays reachable: {close:?}"
            );
        }
        ui.app.modal = Modal::None;
        ui.frame();
    }
}

/// Painted texts that carry a hit marked on the light green of hits, and
/// that are not scrolled out of view.
fn marked_hits(ui: &Ui) -> Vec<String> {
    let green = crate::theme::ink::multi_select();
    ui.painted()
        .into_iter()
        .filter_map(|(clip, shape)| {
            let egui::Shape::Text(text) = shape else {
                return None;
            };
            let galley = &text.galley;
            let visible = text.visual_bounding_rect().intersect(clip).is_positive();
            let marked: String = galley
                .job
                .sections
                .iter()
                .filter(|section| section.format.background == green)
                .map(|section| &galley.job.text[section.byte_range.clone()])
                .collect::<Vec<_>>()
                .join("|");
            (visible && !marked.is_empty()).then_some(marked)
        })
        .collect()
}

fn handbook_state(ui: &Ui) -> crate::ui::dialogs::HandbookState {
    match &ui.app.modal {
        Modal::Handbook(state) => state.clone(),
        _ => panic!("the handbook is not open"),
    }
}

#[test]
fn handbook_search_lists_matching_steps_and_opens_them_with_marked_hits() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    ui.click("menu.help");
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(
        hits::get("handbook.search").is_some(),
        "the search sits in the handbook"
    );

    // Ctrl+F puts the cursor into the search; case and umlauts do not matter.
    ui.key(Key::F, command());
    ui.type_text("UBERLAPPUNGEN entfernen");
    ui.frame();
    assert_eq!(handbook_state(&ui).query, "UBERLAPPUNGEN entfernen");
    let steps = HandbookGuide::Runes.steps();
    let target = steps
        .iter()
        .position(|step| step.title == "Remove overlap and fit curves")
        .unwrap();
    let result = format!("handbook.result.runes.{target}");
    assert!(
        hits::get(&result).is_some(),
        "the overlap step is listed: {:?}",
        hits::keys()
    );
    assert!(
        hits::get("handbook.step.runes.0").is_none(),
        "results replace the steps"
    );
    let marked = marked_hits(&ui);
    assert!(
        marked.iter().any(|text| text.contains("Überlappungen")),
        "the hit is marked in the result: {marked:?}"
    );
    assert!(marked.iter().any(|text| text.contains("entfernen")));

    // A click opens the step in the guide, scrolled into view, hits still marked.
    ui.click(&result);
    // The layout settles over a few frames.
    for _ in 0..6 {
        ui.frame();
    }
    let state = handbook_state(&ui);
    assert_eq!(state.opened, Some(target));
    let step = format!("handbook.step.runes.{target}");
    let rect = ui.hit(&step);
    let clip = hits::clip(&step).unwrap();
    assert!(
        clip.contains(rect.center()),
        "the opened step is in view: {rect:?} in {clip:?}"
    );
    assert!(
        marked_hits(&ui)
            .iter()
            .any(|text| text.contains("Überlappungen")),
        "the hits stay marked in the opened step"
    );
    assert!(hits::get("handbook.search.back").is_some());
    ui.click("handbook.search.back");
    assert!(hits::get(&result).is_some(), "back to the results");

    // A quoted phrase must occur as written.
    ui.click("handbook.search");
    ui.key(Key::A, command());
    ui.type_text("\"entfernen Überlappungen\"");
    ui.frame();
    assert!(hits::get(&result).is_none());
    assert!(
        hits::get("handbook.results.empty").is_some(),
        "a friendly hint instead of nothing"
    );

    // Esc clears the search and keeps the handbook open; the next one closes it.
    ui.key(Key::Escape, Modifiers::default());
    assert_eq!(handbook_state(&ui).query, "");
    assert!(hits::get("handbook.step.runes.0").is_some());
    assert!(marked_hits(&ui).is_empty(), "no marks without a search");

    // Both handbooks: results are labelled by guide.
    ui.click("handbook.search");
    ui.type_text("arbeitsumgebung");
    ui.frame();
    assert!(!hits::keys()
        .iter()
        .any(|key| key.starts_with("handbook.result.lite.")));
    ui.click("handbook.search.both");
    assert!(handbook_state(&ui).both);
    assert!(hits::keys()
        .iter()
        .any(|key| key.starts_with("handbook.result.runes.")));
    let lite = hits::keys()
        .into_iter()
        .find(|key| key.starts_with("handbook.result.lite."))
        .expect("the Lite guide is searched too");
    assert!(
        ui.texts()
            .iter()
            .any(|text| text.text == crate::i18n::t("Runes Lite")),
        "results name their handbook"
    );
    ui.click(&lite);
    let state = handbook_state(&ui);
    assert_eq!(
        state.guide,
        HandbookGuide::Lite,
        "a Lite result opens the Lite guide"
    );
    assert!(state.opened.is_some());

    ui.key(Key::Escape, Modifiers::default());
    assert!(matches!(ui.app.modal, Modal::Handbook(_)));
    ui.key(Key::Escape, Modifiers::default());
    assert!(matches!(ui.app.modal, Modal::None));
}

/// Opens H and changes it four times through the canvas and the menus.
/// Returns the font after each state, starting with the opened one.
fn edited_for_history() -> (Ui, Vec<crate::model::Font>) {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let mut states = vec![font(&ui).clone()];
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    ui.drag(node, node + Vec2::new(30.0, -20.0), Modifiers::default());
    states.push(font(&ui).clone());
    ui.key(Key::P, Modifiers::default());
    ui.click_at(view.to_screen(P::new(-150.0, 300.0)), Modifiers::default());
    ui.key(Key::Escape, Modifiers::default());
    ui.key(Key::V, Modifiers::default());
    states.push(font(&ui).clone());
    ui.key(Key::A, command());
    ui.app.actions.push(Action::ReverseDirection);
    ui.frame();
    states.push(font(&ui).clone());
    // Far from the last click, so it is no double click that smooths the node.
    ui.time += 1.0;
    ui.click_at(view.to_screen(ui.node_pos(0, 1)), Modifiers::default());
    ui.key(Key::Delete, Modifiers::default());
    states.push(font(&ui).clone());
    for pair in states.windows(2) {
        assert_ne!(pair[0], pair[1], "every edit changes the font");
    }
    (ui, states)
}

#[test]
fn history_window_jumps_to_the_state_of_a_row() {
    // The twin that undoes from the keyboard; it goes first because both
    // share the hit list of the thread.
    let (mut undone, _) = edited_for_history();
    for _ in 0..3 {
        undone.key(Key::Z, command());
    }
    let (mut ui, states) = edited_for_history();
    let steps = |ui: &Ui| {
        let (steps, done) = ui.app.doc.as_ref().unwrap().history();
        (
            steps.iter().map(|step| step.key()).collect::<Vec<_>>(),
            done,
        )
    };
    assert_eq!(
        steps(&ui),
        (vec!["Move", "Draw Path", "Reverse Direction", "Delete"], 4)
    );

    ui.click("menu.window");
    ui.click(crate::i18n::t("History"));
    assert!(ui.app.history.open);
    for row in 0..=4 {
        assert!(hits::get(&format!("history.{row}")).is_some(), "row {row}");
    }
    assert!(hits::get("history.5").is_none());

    // A click on a row is the same as pressing undo until it is reached.
    ui.click("history.1");
    assert_eq!(*font(&ui), states[1]);
    assert_eq!(*font(&ui), *font(&undone));
    assert_eq!(selection(&ui), selection(&undone));
    let layer = |ui: &Ui| ui.app.editor.current().unwrap().layer_id;
    assert_eq!(layer(&ui), layer(&undone));
    assert_eq!(steps(&ui), steps(&undone));
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Undone rows stay and lead forward again.
    assert!(hits::get("history.4").is_some());
    ui.click("history.3");
    assert_eq!(*font(&ui), states[3]);
    assert_eq!(steps(&ui).1, 3);

    // Back at the opened state the document is clean.
    ui.click("history.0");
    assert_eq!(*font(&ui), states[0]);
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.dirty && !doc.title().contains('•'));
    ui.click("history.4");
    assert_eq!(*font(&ui), states[4]);
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // A new edit drops the rows that were undone.
    ui.click("history.2");
    ui.app.actions.push(Action::SelectAll);
    ui.app.actions.push(Action::Delete);
    ui.frame();
    assert_eq!(steps(&ui), (vec!["Move", "Draw Path", "Delete"], 3));
    ui.frame();
    assert!(hits::get("history.4").is_none());

    // The history never reaches the file.
    let path = sample_path("history.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("Draw Path") && !text.contains("history"));

    ui.app.actions.push(Action::ShowHistory);
    ui.frame();
    assert!(!ui.app.history.open);
    ui.frame();
    assert!(hits::get("history.0").is_none());
}

#[test]
fn history_window_keeps_the_current_step_in_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let opened = font(&ui).clone();
    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    for step in 0..60 {
        let guide = crate::model::Guide::horizontal(f64::from(step));
        doc.add_guide(tab.rune_id, tab.layer_id, guide);
    }
    ui.app.actions.push(Action::ShowHistory);
    for _ in 0..30 {
        ui.frame();
    }
    let visible = |ui: &Ui, row: usize| {
        let name = format!("history.{row}");
        hits::clip(&name).unwrap().contains(ui.hit(&name).center())
    };
    assert!(
        visible(&ui, 60),
        "the newest step shows when the window opens"
    );
    assert!(!visible(&ui, 0), "the list is longer than the window");

    ui.click("history.0");
    assert_eq!(ui.app.doc.as_ref().unwrap().history().1, 0);
    assert_eq!(*font(&ui), opened);
    assert!(visible(&ui, 0));
    ui.app.actions.push(Action::JumpInHistory(60));
    for _ in 0..30 {
        ui.frame();
    }
    assert!(visible(&ui, 60));
    // Undo from the keyboard moves the list along.
    ui.key(Key::Z, command());
    for _ in 0..30 {
        ui.frame();
    }
    assert!(visible(&ui, 59));
}

/// The text preview sets the first line as a waterfall of sizes and, in a
/// family, once per style, lightest first, to judge the styles side by side.
#[test]
fn text_preview_shows_a_waterfall_and_every_style() {
    use crate::ui::windows::ProofLayout;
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
    ui.app.proof.open = true;
    ui.app.proof.text = "HoH\nLine two".to_string();
    ui.settle();

    ui.click("proof.layout.waterfall");
    ui.frame();
    assert_eq!(ui.app.proof.layout, ProofLayout::Waterfall);
    for size in ["10 px", "48 px", "96 px"] {
        ui.text(size);
    }
    assert!(hits::get("proof.paper").is_some());

    ui.click("proof.layout.styles");
    ui.frame();
    assert_eq!(ui.app.proof.layout, ProofLayout::Styles);
    let regular = ui.text("Regular").rect;
    let heavy = ui.text("Heavy").rect;
    assert!(regular.top() < heavy.top(), "lightest first");

    // A font with one master has no styles to compare.
    let mut single = Ui::new();
    single.open_demo();
    single.app.proof.open = true;
    single.app.proof.layout = ProofLayout::Styles;
    single.settle();
    assert_eq!(single.app.proof.layout, ProofLayout::Text);
    assert!(hits::get("proof.layout.styles").is_none());
}

/// Roadmap 23: a dialog's Handbook button opens the guide at the step that
/// explains it, and closing the handbook returns to the dialog with its
/// unsaved draft intact.
#[test]
fn dialogs_jump_into_the_handbook_and_back() {
    use crate::ui::dialogs::{HandbookGuide, HandbookState};

    let step = |guide: HandbookGuide, title: &str| {
        guide
            .steps()
            .iter()
            .position(|step| step.title == title)
            .unwrap()
    };
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.actions.push(Action::FontInfo);
    ui.frame();
    ui.frame();
    ui.click("fontinfo.tab.masters");
    if let Modal::FontInfo(state) = &mut ui.app.modal {
        state.draft.family_name = "Draft Family".to_string();
    }
    ui.settle();
    ui.click("dialog.help");
    ui.settle();
    match &ui.app.modal {
        Modal::Handbook(state) => {
            assert_eq!(state.guide, HandbookGuide::Runes);
            assert_eq!(
                state.opened,
                Some(step(HandbookGuide::Runes, "Add and manage masters"))
            );
        }
        _ => panic!("the help button opens the handbook"),
    }
    // Esc closes the handbook and brings the dialog back as it was.
    ui.key(egui::Key::Escape, Modifiers::default());
    ui.settle();
    match &ui.app.modal {
        Modal::FontInfo(state) => {
            assert_eq!(state.tab, 1);
            assert_eq!(
                state.draft.family_name, "Draft Family",
                "the draft survives"
            );
        }
        _ => panic!("the font info dialog comes back"),
    }

    // The export dialog points to the export step; the window's own close
    // button also returns.
    ui.key(egui::Key::Escape, Modifiers::default());
    ui.settle();
    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::ExportFont(_)));
    ui.click("dialog.help");
    ui.settle();
    assert!(matches!(
        &ui.app.modal,
        Modal::Handbook(state)
            if state.opened == Some(step(HandbookGuide::Runes, "Export a static TrueType or CFF font"))
    ));
    ui.click("handbook.close");
    ui.settle();
    assert!(
        matches!(ui.app.modal, Modal::ExportFont(_)),
        "back to the export dialog"
    );

    // A title the guide lacks opens it at the start instead of failing.
    let state = HandbookState::at_step(HandbookGuide::Lite, "no such step");
    assert_eq!(state.opened, None);
}
