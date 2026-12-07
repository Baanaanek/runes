//! Preferences: palette, appearance, Runes Lite and panels that
//! survive a restart.

use super::*;

#[test]
fn the_palette_starts_light_and_is_switched_in_the_preferences() {
    let mut ui = Ui::new();
    // The light palette is installed before the first frame.
    let light = crate::theme::surface::paper();
    assert_eq!(ui.ctx.style().visuals.panel_fill, light);
    assert!(!ui.ctx.style().visuals.dark_mode && !crate::theme::is_dark());

    ui.open_demo();
    ui.app.actions.push(Action::Preferences);
    ui.frame();
    ui.frame();
    ui.click("prefs.appearance.Dark");
    assert!(crate::theme::is_dark() && ui.ctx.style().visuals.dark_mode);
    assert_ne!(ui.ctx.style().visuals.panel_fill, light);
    ui.click("prefs.appearance.Light");
    assert!(!crate::theme::is_dark() && !ui.ctx.style().visuals.dark_mode);
    assert_eq!(ui.ctx.style().visuals.panel_fill, light);
}

#[test]
fn runes_lite_switches_the_workspace_and_preserves_every_hidden_document_field() {
    let mut ui = Ui::new();
    ui.open_demo();
    let path = sample_path("runes-lite-roundtrip.runes");
    let a_id = ui
        .app
        .doc
        .as_ref()
        .and_then(|doc| doc.font.rune_by_name("A"))
        .map(|rune| rune.id)
        .expect("A");
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let second = doc.font.duplicate_master(0).expect("second master");
        doc.font.masters[second].name = "Bold".to_string();
        doc.font.features.push(crate::model::FontFeature {
            tag: "liga".to_string(),
            code: "sub f i by fi;".to_string(),
        });
        doc.font
            .custom_parameters
            .push(crate::model::CustomParameter {
                name: "Test parameter".to_string(),
                value: "kept".to_string(),
            });
        doc.font
            .kerning
            .push(crate::model::KerningPair::group_pair("A", "V", -40.0));
        let backup = doc.add_backup_layer(a_id).expect("backup layer");
        doc.add_hint(
            a_id,
            backup,
            crate::model::Hint::new(crate::model::HintAxis::Vertical, 50.0, 60.0),
        );
        doc.add_color_layer(a_id).expect("color layer");
        doc.active_master = second;
        doc.save_as(&path).expect("write project");
    }

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    assert!(ui.app.workspace_lite());
    assert!(
        hits::get("workspace.lite").is_none(),
        "the workspace switch must not return to the title bar"
    );
    assert_eq!(
        ui.app.prefs.workspace,
        crate::store::WorkspaceMode::Lite,
        "the workspace choice is a persisted preference"
    );
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, 0);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.features.len(), 1);
    assert!(hits::get("menu.layer").is_none(), "Lite hides layers");

    ui.open_edit("A");
    assert_eq!(ui.layer().kind, crate::model::LayerKind::Master);
    assert!(
        hits::keys()
            .iter()
            .all(|name| !name.starts_with("layer.mask.")),
        "Lite has no layer rows"
    );
    assert!(
        hits::get("inspector.hint.add_h").is_none(),
        "Lite hides hinting controls"
    );
    assert!(
        hits::get("menu.filter").is_none(),
        "Lite hides the outline filters"
    );
    assert!(!ui.app.filter_ready(), "no filter dialog opens in Lite");
    ui.key(Key::Num1, command());

    ui.click("menu.file");
    assert!(hits::get(crate::i18n::t("Export UFO…")).is_none());
    assert!(hits::get(crate::i18n::t("UFO Package…")).is_none());
    assert!(hits::get(crate::i18n::t("Export as OpenType…")).is_some());
    ui.click(crate::i18n::t("Export as OpenType…"));
    ui.frame();
    assert!(hits::get("export.format.ttf").is_none());
    assert!(hits::get("export.master").is_none());
    assert!(hits::get("export.ttf").is_some());
    ui.click(crate::i18n::t("Cancel"));

    ui.click("menu.window");
    assert!(hits::get(crate::i18n::t("Plugins…")).is_none());
    assert!(hits::get(crate::i18n::t("Preferences…")).is_some());
    ui.click("menu.window");

    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));
    ui.frame();
    assert!(hits::get("fontinfo.tab.masters").is_none());
    assert!(hits::get("fontinfo.tab.variable").is_none());
    assert!(hits::get("fontinfo.tab.features").is_none());
    assert!(hits::get("fontinfo.tab.parameters").is_none());
    assert!(hits::get("fontinfo.tab.exports").is_some());
    ui.click(crate::i18n::t("Done"));

    ui.key(Key::K, command());
    ui.frame();
    assert!(hits::get("kerning.mode.group").is_none());
    assert!(
        hits::get("kerning.tab.groups").is_none(),
        "Lite has no group view"
    );
    assert!(hits::get("kerning.mode.pair").is_some());
    ui.key(Key::Num1, command());

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.runes");
    ui.key(Key::Escape, Modifiers::default());
    assert!(!ui.app.workspace_lite());
    assert!(hits::get("menu.layer").is_some(), "Runes restores layers");
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    ui.key(Key::I, command());
    ui.frame();
    assert!(
        hits::get("fontinfo.tab.masters").is_some(),
        "Runes restores the full Font Info tab set"
    );
    ui.click(crate::i18n::t("Done"));

    // A full project keeps every hidden field while Lite is active, and a
    // reopen clamps the active master without dropping any of them.
    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    ui.app.open_path(path.clone());
    ui.frame();
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.active_master, 0);
    assert_eq!(doc.font.masters.len(), 2);
    assert_eq!(doc.font.features.len(), 1);
    assert_eq!(doc.font.custom_parameters.len(), 1);
    assert_eq!(
        doc.font
            .kerning
            .iter()
            .filter(|pair| pair.is_group())
            .count(),
        1
    );
    assert_eq!(
        doc.font
            .rune_by_name("A")
            .unwrap()
            .layers
            .iter()
            .filter(|layer| layer.kind != crate::model::LayerKind::Master)
            .count(),
        2
    );
    assert_eq!(
        doc.font
            .rune_by_name("A")
            .unwrap()
            .layers
            .iter()
            .map(|layer| layer.hints.len())
            .sum::<usize>(),
        1
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn appearance_and_workspace_chosen_in_the_preferences_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!(
        "runes-prefs-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut ui = Ui::new();
    // The user's own preferences, but in a scratch folder.
    ui.app.prefs = Preferences::load_from(&dir);
    ui.app.actions.push(Action::Preferences);
    ui.frame();
    ui.frame();
    ui.click("prefs.appearance.Dark");
    ui.click("prefs.workspace.lite");

    let restarted = Preferences::load_from(&dir);
    assert_eq!(restarted.appearance, crate::theme::Appearance::Dark);
    assert_eq!(restarted.workspace, crate::store::WorkspaceMode::Lite);

    // The next start paints dark from its first frame.
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, restarted);
    let mut ui = Ui {
        ctx,
        app,
        time: 1.0,
        screen: SCREEN,
        shapes: Vec::new(),
    };
    ui.frame();
    assert!(crate::theme::is_dark() && ui.ctx.style().visuals.dark_mode);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hidden_panels_stay_hidden_after_a_restart() {
    let dir = std::env::temp_dir().join(format!(
        "runes-panels-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&dir);
    ui.open_demo();
    ui.click(crate::i18n::t("Toggle Sidebar"));
    ui.click(crate::i18n::t("Toggle Inspector"));
    assert!(!ui.app.show_sidebar && !ui.app.show_inspector);

    let restarted = Preferences::load_from(&dir);
    assert!(!restarted.show_sidebar && !restarted.show_inspector);
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, restarted);
    assert!(!app.show_sidebar && !app.show_inspector);
    let _ = std::fs::remove_dir_all(&dir);
}
