//! Start window: new documents from rune sets, opening files, recent
//! documents and the sample font card.

use super::*;

#[test]
fn start_window_creates_document_from_rune_sets() {
    let mut ui = Ui::new();
    assert_eq!(ui.app.mode, Mode::Start);
    assert!(ui.app.doc.is_none());

    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");
    assert!(matches!(ui.app.modal, Modal::NewDocument(_)));

    let greek = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Greek")
        .expect("Greek set");
    // The dialog starts with Basic Latin selected; swap it for Greek.
    let basic = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Basic Latin")
        .expect("Basic Latin set");
    ui.click(&format!("newdoc.set.{}", basic.id));
    let expected = greek.count();
    ui.click("newdoc.script.Greek");
    ui.click(&format!("newdoc.set.{}", greek.id));
    ui.click("Dokument erstellen");

    assert_eq!(ui.app.mode, Mode::Font);
    assert!(matches!(ui.app.modal, Modal::None));
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.font.family_name, "Unbenannt");
    assert_eq!(doc.font.runes.len(), expected);
    assert!(
        doc.font.runes.iter().all(|rune| rune.unicode.is_some()),
        "every rune comes from the Greek set"
    );
}

#[test]
fn new_document_can_start_with_combining_marks() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");

    let basic = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Basic Latin")
        .expect("Basic Latin set");
    ui.click(&format!("newdoc.set.{}", basic.id));
    ui.click("newdoc.script.Common");
    ui.click("newdoc.set.combining");
    ui.click("Dokument erstellen");

    let doc = ui.app.doc.as_ref().expect("document");
    assert_eq!(doc.font.runes.len(), 112);
    let acute = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0x0301))
        .expect("acutecomb");
    assert_eq!(acute.category, crate::model::Category::Mark);
    assert!(acute.script.is_empty());
    let greek = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0x0342))
        .expect("perispomeni");
    assert_eq!(greek.category, crate::model::Category::Mark);
    assert_eq!(greek.script, "Greek");
}

#[test]
fn new_document_can_start_with_latin_extended_d_via_search() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");
    ui.click("newdoc.set.basic-latin");

    ui.click("newdoc.search");
    ui.type_text("Latin Extended-D");
    ui.frame();
    assert!(
        hits::get("newdoc.set.latin-ext-d").is_some(),
        "search finds the set"
    );
    assert!(
        hits::get("newdoc.set.basic-latin").is_none(),
        "non-matching sets are filtered out"
    );

    ui.click("newdoc.set.latin-ext-d");
    ui.click("Dokument erstellen");

    let doc = ui.app.doc.as_ref().expect("document");
    assert_eq!(doc.font.runes.len(), 198);
    let tone = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA720))
        .expect("stress tone letter");
    assert_eq!(tone.name, "stressAndHighTonemod");
    assert_eq!(tone.category, crate::model::Category::Symbol);
    assert!(tone.script.is_empty(), "shared modifier keeps no script");
    assert_eq!(tone.sub_category, "Modifier");
    let gothic = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA762))
        .expect("gothic letter");
    assert_eq!(gothic.name, "Zvisigothic");
    assert_eq!(gothic.script, "Gothic");
    assert_eq!(gothic.sub_category, "");
    let egyptian = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA722))
        .expect("Egyptological alef");
    assert_eq!(egyptian.category, crate::model::Category::Letter);
    assert_eq!(egyptian.script, "Latin");
}

#[test]
fn new_document_set_tiles_do_not_overlap() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The first frame of a window only measures its contents.
    ui.frame();

    let mut tiles: Vec<(String, Rect)> = hits::keys()
        .into_iter()
        .filter(|key| key.starts_with("newdoc.set."))
        .filter_map(|key| hits::get(&key).map(|rect| (key, rect)))
        .collect();
    tiles.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(tiles.len() >= 5, "the picker shows multiple set tiles");
    for (index, (name, rect)) in tiles.iter().enumerate() {
        for (other_name, other) in tiles.iter().skip(index + 1) {
            assert!(!rect.intersects(*other), "{name} overlaps {other_name}");
        }
    }
}

#[test]
fn opens_existing_runes_from_the_start_window() {
    let mut ui = Ui::new();
    let path = sample_path("external.runes");
    let mut doc = Document::new(crate::demo::build_demo_font());
    doc.save_as(&path).expect("write sample");

    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());

    assert_eq!(ui.app.mode, Mode::Font);
    let loaded = ui.app.doc.as_ref().expect("document");
    assert_eq!(loaded.font.family_name, "Runes Test");
    assert_eq!(loaded.path.as_deref(), Some(path.as_path()));
    assert!(!loaded.dirty);
}

#[test]
fn sample_font_card_can_be_removed_and_brought_back() {
    let mut ui = Ui::new();
    assert!(hits::get("start.sample").is_some());
    ui.click("start.sample.remove");
    assert!(ui.app.doc.is_none(), "removing the card opens nothing");
    assert!(!ui.app.prefs.show_sample);
    ui.frame();
    assert!(hits::get("start.sample").is_none(), "the card is gone");
    assert!(hits::get("start.new").is_some());

    ui.click("menu.file");
    assert!(
        ui.texts()
            .iter()
            .all(|painted| !painted.text.contains("Beispielschrift")),
        "the File menu does not offer the sample font"
    );
    ui.key(Key::Escape, Modifiers::default());

    ui.app.modal = Modal::Preferences;
    ui.frame();
    ui.click("prefs.show_sample");
    assert!(ui.app.prefs.show_sample);
    ui.app.modal = Modal::None;
    ui.frame();
    ui.click("start.sample");
    assert!(ui.app.doc.is_some(), "the card opens the sample font again");
}

#[test]
fn recent_documents_survive_a_restart_open_from_the_start_window_and_drop_missing_files() {
    let dir = std::env::temp_dir().join(format!(
        "runes-recent-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let profile = dir.join("profile");
    let file = dir.join("Recent Probe.runes");
    let mut font = crate::demo::build_demo_font();
    font.family_name = "Recent Probe".to_string();
    Document::new(font.clone()).save_as(&file).unwrap();
    font.family_name = "Recent Source".to_string();
    let ufo = crate::ufo::export(&font, &dir).unwrap();

    // First session: open a Runes file and import a UFO.
    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&profile);
    ui.app.open_path(file.clone());
    ui.app.open_path(ufo.clone());
    let names: Vec<String> = ui
        .app
        .prefs
        .recent
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    assert_eq!(
        names,
        ["Recent Source", "Recent Probe"],
        "imports are recent documents too"
    );

    // Second session: both tiles are on the start window and open on click.
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, Preferences::load_from(&profile));
    let mut ui = Ui {
        ctx,
        app,
        time: 1.0,
        screen: SCREEN,
        shapes: Vec::new(),
    };
    ui.app.prefs.persist = true;
    ui.frame();
    assert!(hits::get("start.recent.Recent Source").is_some());
    ui.click("start.recent.Recent Probe");
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("the recent document opened");
    assert_eq!(doc.path.as_deref(), Some(file.as_path()));
    assert_eq!(doc.font.family_name, "Recent Probe");

    // A file that was deleted in the meantime leaves the list when clicked.
    ui.app.doc = None;
    ui.app.mode = Mode::Start;
    std::fs::remove_file(&file).unwrap();
    ui.app.recent_fonts.clear();
    ui.frame();
    ui.click("start.recent.Recent Probe");
    ui.frame();
    assert!(
        matches!(ui.app.modal, Modal::FileError(_)),
        "the missing file is explained"
    );
    let names: Vec<String> = Preferences::load_from(&profile)
        .recent
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    assert_eq!(names, ["Recent Source"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_menu_switches_between_recent_projects_and_clears_the_list() {
    let dir = std::env::temp_dir().join(format!(
        "runes-recent-menu-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut paths = Vec::new();
    for name in ["Menu First", "Menu Second"] {
        let path = dir.join(format!("{name}.runes"));
        let mut font = crate::demo::build_demo_font();
        font.family_name = name.to_string();
        Document::new(font).save_as(&path).unwrap();
        paths.push(path);
    }

    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&dir.join("profile"));
    ui.app.open_path(paths[0].clone());
    ui.app.open_path(paths[1].clone());
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().font.family_name, "Menu Second");

    ui.click("menu.file");
    ui.click("menu.recent");
    ui.click("menu.recent.Menu First");
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("a project is open");
    assert_eq!(
        doc.font.family_name, "Menu First",
        "the menu switches projects"
    );
    assert_eq!(doc.path.as_deref(), Some(paths[0].as_path()));

    ui.click("menu.file");
    ui.click("menu.recent");
    ui.click(crate::i18n::t("Clear Menu"));
    assert!(ui.app.prefs.recent.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
