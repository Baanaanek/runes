//! Opening and saving: dropped files, round trips, the unsaved-changes
//! guard, the dirty flag and file errors.

use super::*;

#[test]
fn dropped_and_passed_files_open_like_any_other() {
    let mut ui = Ui::new();
    let dir = temp_dir();
    let ttf = dir.join("Dropped.ttf");
    let mut source = crate::demo::build_demo_font();
    source.family_name = "Dropped".to_string();
    std::fs::write(&ttf, crate::opentype::build_ttf(&source, 0).unwrap()).unwrap();
    ui.app.open_path(ttf.clone());
    assert_eq!(font(&ui).family_name, "Dropped");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(
        doc.path.is_none() && doc.dirty,
        "saving must not overwrite the font"
    );
    let _ = std::fs::remove_file(&ttf);
}

#[test]
fn save_and_reload_preserve_geometry_and_metrics() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 2);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 30.0, screen.y - 20.0),
        Modifiers::default(),
    );

    let width_handle = view.to_screen(P::new(ui.layer().width, 0.0));
    ui.drag(
        width_handle,
        Pos2::new(width_handle.x + 50.0, width_handle.y),
        Modifiers::default(),
    );

    let expected_font = ui.app.doc.as_ref().unwrap().font.clone();
    let expected = DocumentFile::wrap(expected_font.clone()).to_json().unwrap();
    let expected_width = ui.layer().width;
    let expected_node = ui.node_pos(0, 2);
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    let path = sample_path("roundtrip.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists(), "Save As should write the new document");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    // Change something after saving, then reload the file.
    let other = ui.node_pos(0, 0);
    let screen = view.to_screen(other);
    ui.drag(
        screen,
        Pos2::new(screen.x - 25.0, screen.y + 15.0),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    ui.click("Verwerfen");

    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.dirty);
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    let got = DocumentFile::wrap(doc.font.clone()).to_json().unwrap();
    // JSON is the interchange; compare after one load/save cycle so that
    // float printing does not turn a 1-ULP parse difference into a failure.
    let expected_after_load = DocumentFile::from_json(&expected).unwrap();
    let expected_text = DocumentFile::wrap(expected_after_load).to_json().unwrap();
    assert_eq!(
        got, expected_text,
        "reloaded font must match the saved font"
    );
    let rune = doc.font.rune_by_name("period").unwrap();
    let layer = doc
        .layer(rune.id, rune.master_layer(0).unwrap().id)
        .unwrap();
    assert!((layer.width - expected_width).abs() < 1e-9);
    let crate::model::Shape::Path { path } = &layer.shapes[0] else {
        panic!("expected path");
    };
    assert!((path.nodes[2].pos.x - expected_node.x).abs() < 1e-9);
    assert!((path.nodes[2].pos.y - expected_node.y).abs() < 1e-9);
}

#[test]
fn project_file_roundtrip_through_the_app_restores_complete_state() {
    let mut ui = Ui::new();
    let mut font = crate::demo::build_demo_font();
    font.note = "complete app roundtrip".to_string();
    font.export_settings.family_name = "App Export".to_string();
    font.features.push(crate::model::FontFeature {
        tag: "liga".to_string(),
        code: "sub f i by fi;".to_string(),
    });
    let bold = font.duplicate_master(0).expect("second master");
    font.masters[bold].name = "Bold".to_string();
    let a = font.rune_by_name("A").expect("A");
    let a_id = a.id;
    font.runes
        .iter_mut()
        .find(|rune| rune.id == a_id)
        .unwrap()
        .tags = vec!["app-roundtrip".to_string()];
    font.runes
        .iter_mut()
        .find(|rune| rune.id == a_id)
        .unwrap()
        .width_key = "=H+20".to_string();
    font.kerning.clear();
    font.kerning
        .push(crate::model::KerningPair::glyph("A", "V", -70.0));

    font.sync_sidebearings();
    let path = sample_path("app-complete.runes");
    let mut doc = Document::new(font.clone());
    doc.active_master = bold;
    doc.save_as(&path).expect("app writes the project");
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["format"], "runes-document");
    assert_eq!(saved["format_version"], 4);
    assert_eq!(saved["active_master"], bold);

    ui.app.open_path(path.clone());
    ui.frame();
    let reopened = ui.app.doc.as_ref().expect("reopened project");
    assert_eq!(reopened.font, font);
    assert_eq!(reopened.active_master, bold);
    assert_eq!(reopened.path.as_deref(), Some(path.as_path()));
    assert!(!reopened.dirty);
    assert_eq!(
        reopened.font.rune_by_name("A").unwrap().tags,
        vec!["app-roundtrip"]
    );
    assert_eq!(reopened.font.kerning.len(), 1);
    let _ = std::fs::remove_file(path);
}

const UNSAVED_NOTE: &str = "unsaved work";

fn note(ui: &Ui) -> &str {
    &ui.app
        .doc
        .as_ref()
        .expect("the document is still open")
        .font
        .note
}

fn a_new_empty_document_opens(ui: &Ui) {
    let created = ui.app.doc.as_ref().expect("new document after discarding");
    assert_eq!(created.font.family_name, "Unbenannt");
    assert!(created.font.note.is_empty());
    assert_eq!(ui.app.mode, Mode::Font);
}

fn the_document_is_closed(ui: &Ui) {
    assert!(ui.app.doc.is_none());
    assert_eq!(ui.app.mode, Mode::Start);
}

fn the_sets_dialog_opens_over_the_old_document(ui: &Ui) {
    assert!(matches!(ui.app.modal, Modal::NewDocument(_)));
    assert_eq!(
        note(ui),
        UNSAVED_NOTE,
        "the old document stays intact until the new one is created"
    );
}

fn push_action(ui: &mut Ui, action: Action) {
    ui.app.actions.push(action);
    ui.frame();
    ui.frame();
}

/// Every command that would replace or close a document with unsaved changes
/// asks first: Cancel keeps everything, Discard carries the command out.
#[test]
fn commands_that_drop_unsaved_work_ask_first() {
    type Trigger = fn(&mut Ui);
    let commands: [(&str, Trigger, &str, Option<fn(&Ui)>); 7] = [
        (
            "Ctrl+N",
            |ui| ui.key(Key::N, command()),
            "NewAscii",
            Some(a_new_empty_document_opens),
        ),
        (
            "Ctrl+Shift+W",
            |ui| ui.key(Key::W, command_shift()),
            "CloseDocument",
            Some(the_document_is_closed),
        ),
        (
            "New from Rune Sets",
            |ui| push_action(ui, Action::NewFromSets),
            "NewFromSets",
            Some(the_sets_dialog_opens_over_the_old_document),
        ),
        (
            "start window",
            |ui| {
                ui.app.mode = Mode::Start;
                ui.frame();
                ui.click(crate::i18n::t("New from Rune Sets…"));
            },
            "NewFromSets",
            None,
        ),
        (
            "Import OpenType",
            |ui| push_action(ui, Action::ImportOpenType),
            "ImportOpenType",
            None,
        ),
        (
            "Import UFO",
            |ui| push_action(ui, Action::ImportUfo),
            "ImportUfo",
            None,
        ),
        (
            "Import Glyphs",
            |ui| push_action(ui, Action::ImportGlyphs),
            "ImportGlyphs",
            None,
        ),
    ];
    for (name, trigger, pending, discarded) in commands {
        // Cancel for every command; Discard where its outcome stays in Runes
        // (the imports go on to a file dialog).
        let mut choices = vec![None];
        choices.extend(discarded.map(Some));
        for choice in choices {
            let mut ui = Ui::new();
            ui.open_demo();
            ui.open_edit("A");
            ui.app.doc.as_mut().unwrap().font.note = UNSAVED_NOTE.to_string();
            ui.app.doc.as_mut().unwrap().touch();

            trigger(&mut ui);
            assert!(matches!(ui.app.modal, Modal::UnsavedChanges), "{name} asks");
            assert_eq!(
                format!("{:?}", ui.app.pending_action),
                format!("Some({pending})"),
                "{name} waits"
            );
            assert_eq!(
                note(&ui),
                UNSAVED_NOTE,
                "{name} keeps the document until a decision"
            );
            match choice {
                Some(outcome) => {
                    ui.click("Verwerfen");
                    assert!(ui.app.pending_action.is_none(), "{name}: discarded");
                    outcome(&ui);
                }
                None => {
                    ui.click("Abbrechen");
                    assert!(matches!(ui.app.modal, Modal::None), "{name}: cancelled");
                    assert!(ui.app.pending_action.is_none(), "{name}: cancelled");
                    assert_eq!(note(&ui), UNSAVED_NOTE, "{name}: cancelled");
                }
            }
        }
    }
}

#[test]
fn unsaved_changes_guard_blocks_the_ui_until_a_choice_is_made() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 30.0, screen.y),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Num1, command());
    assert_eq!(ui.app.mode, Mode::Font);
    ui.click("rune.E");
    let selected = ui.app.font_view.selected.clone();

    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    assert!(ui.app.doc.is_some());
    assert!(!ui.app.forced_quit);

    // Clicks on the dimmed background must not change the selection.
    ui.click("rune.A");
    assert_eq!(ui.app.font_view.selected, selected);

    ui.click("Verwerfen");
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(ui.app.forced_quit);
}

#[test]
fn dirty_flag_follows_saved_state_through_undo_redo_and_save() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    // Scratch a node: dirty.
    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 40.0, screen.y + 20.0),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Undo back to the loaded state: clean again.
    ui.key(Key::Z, command());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    ui.key(Key::Z, command_shift());
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Save, then undo/redo around the saved state.
    let path = sample_path("dirty-tracking.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(
        ui.app.doc.as_ref().unwrap().dirty,
        "undoing past the save must mark the document dirty again"
    );

    ui.key(Key::Num1, command());
    assert_eq!(ui.app.mode, Mode::Font);
    ui.click("rune.E");
    let selected = ui.app.font_view.selected.clone();

    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    ui.click("rune.A");
    assert_eq!(
        ui.app.font_view.selected, selected,
        "the guard blocks clicks"
    );
    ui.click("Abbrechen");
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(!ui.app.forced_quit);

    // Redo restores exactly the saved state: the guard must stay away.
    ui.key(Key::Z, command_shift());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(ui.app.forced_quit);
}

#[test]
fn bundled_example_opens_saves_reloads_and_keeps_contours_selectable() {
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/examples/specimen.runes");
    let original = std::fs::read(&example).expect("bundled example");
    let mut ui = Ui::new();
    ui.app.open_path(example.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert!(ui.app.editor.tabs.is_empty(), "opening clears stale tabs");

    ui.open_edit("A");
    ui.app.screenshot_scroll_inspector = Some(280.0);
    ui.frame();
    ui.click("contour.0");
    let selection = ui.app.editor.current().unwrap().selection.clone();
    assert!(!selection.is_empty());
    assert!(selection.iter().all(|(shape, _)| *shape == 0));

    let font_before = ui.app.doc.as_ref().unwrap().font.clone();
    let copy = sample_path("specimen-reloaded.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&copy)
        .expect("save through the app path");

    ui.app.open_path(copy.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert_eq!(ui.app.doc.as_ref().unwrap().font, font_before);
    ui.open_edit("A");
    ui.click("contour.0");
    assert_eq!(ui.app.editor.current().unwrap().selection, selection);
    assert_eq!(
        std::fs::read(&example).expect("read example"),
        original,
        "opening and selecting never rewrite the bundled example"
    );
    let _ = std::fs::remove_file(copy);
}

#[test]
fn invalid_runes_file_keeps_the_document_and_old_files_still_migrate() {
    let mut ui = Ui::new();
    ui.open_demo();
    let family = ui.app.doc.as_ref().unwrap().font.family_name.clone();

    let corrupt = sample_path("corrupt.runes");
    std::fs::write(&corrupt, "{\"format_version\":3,\"font\":").unwrap();
    ui.app.open_path(corrupt.clone());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        family,
        "a corrupt file must not replace the open document"
    );
    assert!(
        matches!(ui.app.modal, Modal::FileError(_)),
        "a corrupt file opens the file-error dialog"
    );
    ui.frame();
    assert!(hits::get("OK").is_some(), "the error dialog offers OK");
    ui.click("OK");
    assert!(matches!(ui.app.modal, Modal::None));

    let mut old: serde_json::Value = serde_json::from_str(
        &DocumentFile::wrap(crate::demo::build_demo_font())
            .to_json()
            .unwrap(),
    )
    .unwrap();
    old["format_version"] = serde_json::json!(1);
    let font = old["font"].as_object_mut().unwrap();
    font.remove("axes");
    font.remove("instances");
    for master in font["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("custom_axis_values");
    }
    let old_path = sample_path("version-one.runes");
    std::fs::write(&old_path, old.to_string()).unwrap();
    ui.app.open_path(old_path.clone());
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.path.as_deref(), Some(old_path.as_path()));
    assert_eq!(doc.font.family_name, family);
    assert!(doc.font.axes.custom.is_empty());
    assert!(doc.font.instances.is_empty());
    assert_eq!(doc.font.runes.len(), 12);

    let _ = std::fs::remove_file(&corrupt);
    let _ = std::fs::remove_file(&old_path);
}

#[test]
fn file_open_errors_keep_the_document_and_explain_each_case() {
    let mut ui = Ui::new();
    ui.open_demo();
    let original_path = ui.app.doc.as_ref().unwrap().path.clone();
    let family = ui.app.doc.as_ref().unwrap().font.family_name.clone();

    let missing = sample_path("missing-open.runes");
    let damaged = sample_path("damaged-open.runes");
    std::fs::write(
        &damaged,
        "{\"format\":\"runes-document\",\"format_version\":4",
    )
    .unwrap();
    let wrong = sample_path("wrong-open.runes");
    std::fs::write(&wrong, "{\"format\":\"not-runes\",\"format_version\":4}").unwrap();
    let future = sample_path("future-open.runes");
    std::fs::write(
        &future,
        "{\"format\":\"runes-document\",\"format_version\":99}",
    )
    .unwrap();

    let mut messages = std::collections::HashSet::new();
    for path in [&missing, &damaged, &wrong, &future] {
        ui.app.open_path(path.clone());
        // The second frame paints the dialog once it has measured itself.
        ui.frame();
        ui.frame();
        let error = match &ui.app.modal {
            Modal::FileError(error) => error,
            _ => panic!("expected an error dialog for {}", path.display()),
        };
        // Each case has its own explanation, and the dialog shows it.
        let message = error.message();
        assert!(
            messages.insert(message.clone()),
            "{message:?} is shared by two cases"
        );
        assert!(
            ui.texts().iter().any(|text| text.text == message),
            "the dialog shows {message:?}"
        );
        assert_eq!(error.path_label(), path.as_path());
        assert!(hits::get("OK").is_some());
        assert_eq!(
            ui.app.doc.as_ref().unwrap().font.family_name,
            family,
            "a failed open keeps the current project"
        );
        assert_eq!(
            ui.app.doc.as_ref().unwrap().path,
            original_path,
            "a failed open keeps the current file path"
        );
        ui.click("OK");
        assert!(matches!(ui.app.modal, Modal::None));
    }

    for path in [missing, damaged, wrong, future] {
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn file_menu_save_uses_the_existing_path_and_asks_before_replacing_edits() {
    let mut ui = Ui::new();
    ui.open_demo();
    let first_path = sample_path("file-menu-save.runes");
    ui.app.dialogs.set_save(&first_path);
    ui.click("menu.file");
    ui.click("Speichern unter…");
    assert!(first_path.exists());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(first_path.as_path())
    );

    ui.app.doc.as_mut().unwrap().font.note = "saved without a dialog".to_string();
    ui.app.doc.as_mut().unwrap().dirty = true;
    ui.click("menu.file");
    ui.click("Speichern");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    let saved = Document::open(&first_path).expect("saved file reopens");
    assert_eq!(saved.font.note, "saved without a dialog");

    let replacement = sample_path("replacement.runes");
    let mut other = Document::new(crate::demo::build_demo_font());
    other.font.family_name = "Replacement".to_string();
    other.save_as(&replacement).expect("write replacement");
    ui.app.doc.as_mut().unwrap().font.note = "unsaved edit".to_string();
    ui.app.doc.as_mut().unwrap().dirty = true;
    ui.app.dialogs.set_open(&replacement);
    ui.key(Key::O, command());
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    assert!(
        matches!(
            ui.app.pending_action,
            Some(crate::app::PendingAction::Open(ref path))
                if path == replacement.as_path()
        ),
        "opening waits for the unsaved-changes decision"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        "Runes Test",
        "the current project is still open"
    );
    ui.click("Verwerfen");
    assert_eq!(ui.app.doc.as_ref().unwrap().font.family_name, "Replacement");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(replacement.as_path())
    );
    let _ = std::fs::remove_file(first_path);
    let _ = std::fs::remove_file(replacement);
}

#[test]
fn file_save_errors_keep_the_document_dirty_and_the_path_unchanged() {
    let mut ui = Ui::new();
    ui.open_demo();
    let old_path = ui.app.doc.as_ref().unwrap().path.clone();
    ui.app.doc.as_mut().unwrap().dirty = true;
    let blocked = sample_path("blocked.runes");
    std::fs::create_dir_all(&blocked).unwrap();
    ui.app.dialogs.set_save(&blocked);
    ui.key(Key::S, command_shift());
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::FileError(_)));
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    assert_eq!(ui.app.doc.as_ref().unwrap().path, old_path);
    assert!(hits::get("OK").is_some());
    ui.click("OK");
    let _ = std::fs::remove_dir_all(blocked);
}
