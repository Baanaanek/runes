//! Font view: selection, the sidebar filters, rune sets and masters.

use super::*;

#[test]
fn font_view_selects_filters_switches_views_and_zooms() {
    let mut ui = Ui::new();
    ui.open_demo();
    assert_eq!(ui.app.mode, Mode::Font);

    ui.click("rune.A");
    let a_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .id;
    assert_eq!(ui.app.font_view.selected, vec![a_id]);

    ui.click_mod("rune.E", shifted());
    assert_eq!(ui.app.font_view.selected.len(), 2);
    assert!(ui.app.font_view.selected.contains(&a_id));

    ui.click("Runen suchen");
    ui.type_text("period");
    assert_eq!(ui.app.font_view.search, "period");
    assert!(
        hits::get("rune.A").is_none(),
        "filtered glyphs must not render"
    );
    assert!(hits::get("rune.period").is_some());

    ui.app.font_view.search.clear();
    ui.frame();
    ui.click("sidebar.category.letter");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
    assert!(hits::get("rune.A").is_some());
    assert!(
        hits::get("rune.period").is_none(),
        "punctuation is filtered out"
    );
    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());

    ui.click("Listenansicht");
    assert_eq!(ui.app.font_view.grid_mode, 1);
    ui.click("Rasteransicht");
    assert_eq!(ui.app.font_view.grid_mode, 0);

    let zoom = ui.app.font_view.zoom;
    ui.click("Vergrößern");
    assert!(ui.app.font_view.zoom > zoom);
}

#[test]
fn sidebar_outline_nests_categories_and_scripts() {
    let mut ui = Ui::new();
    ui.open_demo();

    ui.click("sidebar.category.letter.expand");
    assert!(ui
        .app
        .font_view
        .expanded
        .contains(&"category.letter".to_string()));
    assert!(
        hits::get("sidebar.category.letter.Latin").is_some(),
        "an open category lists its scripts"
    );
    ui.click("sidebar.category.letter.Latin");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert!(hits::get("rune.A").is_some());
    assert!(hits::get("rune.period").is_none());

    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());
    assert!(ui.app.font_view.script.is_none());

    ui.click("sidebar.script.Latin.expand");
    assert!(ui
        .app
        .font_view
        .expanded
        .contains(&"script.Latin".to_string()));
    assert!(
        hits::get("sidebar.script.Latin.letter").is_some(),
        "an open writing system lists its categories"
    );
    ui.click("sidebar.script.Latin.letter");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
}

#[test]
fn sidebar_filters_by_subcategory_and_combines_with_language() {
    let mut ui = Ui::new();
    ui.open_sets(
        "sidebar-subcategory.runes",
        &["combining", "spacing-mod", "latin-ext-c"],
    );

    ui.click("sidebar.category.mark.expand");
    assert!(
        hits::get("sidebar.category.mark.sub.Nonspacing").is_some(),
        "open categories list their reference subcategories"
    );
    assert!(hits::get("sidebar.category.mark.sub.Spacing").is_some());
    assert!(hits::get("sidebar.category.mark.sub.Modifier").is_some());

    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert!(ui.app.font_view.script.is_none());
    assert!(hits::get("rune.Vmod").is_some());
    assert!(
        hits::get("rune.circumflex").is_none(),
        "Spacing marks belong to another subcategory"
    );

    // A language click inside the category intersects with the active
    // subcategory; a second click clears only the language.
    ui.click("sidebar.category.mark.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert!(hits::get("rune.Vmod").is_some());
    assert!(
        hits::get("rune.primemod").is_none(),
        "scriptless modifier is outside the Latin filter"
    );
    ui.click("sidebar.category.mark.Latin");
    assert!(ui.app.font_view.script.is_none());
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    ui.click("sidebar.category.mark.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));

    // Collapse the category to reach the global Languages tree. Its rows also
    // toggle, and selecting one again combines it with the subcategory.
    ui.click("sidebar.category.mark.expand");
    assert!(!ui
        .app
        .font_view
        .expanded
        .contains(&"category.mark".to_string()));
    ui.click("sidebar.script.Latin");
    assert!(ui.app.font_view.script.is_none());
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    ui.click("sidebar.script.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));

    // Clicking the active subcategory again clears only that level, keeping
    // the language.
    ui.click("sidebar.category.mark.expand");
    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert!(ui.app.font_view.sub_category.is_none());
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));

    // The reverse order combines too: language first, then subcategory.
    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert!(hits::get("rune.Vmod").is_some());
    assert!(hits::get("rune.primemod").is_none());

    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());
    assert!(ui.app.font_view.sub_category.is_none());
    assert!(ui.app.font_view.script.is_none());
}

#[test]
fn select_all_and_ranges_follow_the_filter() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.font_view.search = "period".to_string();
    ui.frame();
    ui.key(Key::A, command());
    let names: Vec<String> = {
        let font = font(&ui);
        let selected = &ui.app.font_view.selected;
        let chosen = font.runes.iter().filter(|rune| selected.contains(&rune.id));
        chosen.map(|rune| rune.name.clone()).collect()
    };
    assert!(
        !names.is_empty() && names.iter().all(|name| name.contains("period")),
        "{names:?}"
    );

    let visible = [1, 2, 3, 4, 5, 6];
    let mut view = crate::app::FontViewState::new();
    let plain = Modifiers::default();
    view.click(2, plain, &visible);
    view.click(5, shifted(), &visible);
    view.click(3, shifted(), &visible);
    let mut selected = view.selected.clone();
    selected.sort_unstable();
    assert_eq!(selected, [2, 3, 4, 5]);
    view.click(6, command(), &visible);
    view.click(3, command(), &visible);
    assert!(view.selected.contains(&6) && !view.selected.contains(&3));
    view.click(1, plain, &visible);
    assert_eq!(view.selected, [1]);
}

#[test]
fn a_double_click_opens_exactly_the_clicked_rune_in_grid_and_list() {
    for (view, select, open) in [(0, "rune.A", "rune.period"), (1, "row.A", "row.period")] {
        let mut ui = Ui::new();
        ui.open_demo();
        ui.app.font_view.grid_mode = view;
        ui.frame();
        // Another rune is selected first; the double click opens its own.
        ui.click(select);
        ui.double_click(open);
        assert_eq!(ui.app.mode, Mode::Edit, "view {view}");
        let tab = ui.app.editor.current().unwrap();
        let opened = font(&ui)
            .runes
            .iter()
            .find(|r| r.id == tab.rune_id)
            .unwrap();
        assert_eq!(
            (opened.name.as_str(), opened.unicode),
            ("period", Some(0x2E)),
            "view {view}"
        );
    }
}

#[test]
fn accented_letters_are_built_with_a_shortcut() {
    let mut ui = Ui::new();
    ui.open_demo();
    let ids: Vec<u64> = {
        let doc = ui.app.doc.as_mut().unwrap();
        let mark = doc.add_rune("dieresiscomb", Some(0x308));
        let layer = doc.rune(mark).unwrap().layers[0].id;
        doc.add_rectangle(mark, layer, 0.0, 560.0, 80.0, 80.0);
        vec![
            doc.add_rune("odieresis", Some(0xF6)),
            doc.add_rune("Adieresis", Some(0xC4)),
        ]
    };
    ui.app.font_view.selected = ids.clone();
    ui.frame();
    ui.key(Key::D, command_shift());
    let built = |id: &u64| {
        font(&ui)
            .runes
            .iter()
            .find(|rune| rune.id == *id)
            .unwrap()
            .layers[0]
            .shapes
            .len()
    };
    assert_eq!(ids.iter().map(built).collect::<Vec<_>>(), [2, 2]);
    assert_eq!(font(&ui).runes.len(), 15, "nothing was duplicated");
}

#[test]
fn rune_sets_are_added_to_an_open_font_without_repeating_characters() {
    let mut ui = Ui::new();
    ui.open_demo();
    let known = font(&ui).runes.len();
    ui.app.font_view.status = Some(crate::ui::fontview::Status::Drawn);
    ui.app.actions.push(Action::AddSets);
    ui.frame();
    ui.frame();
    ui.click("newdoc.set.basic-latin");
    ui.click("Runen hinzufügen");
    assert_eq!(
        font(&ui).runes.len(),
        95,
        "A, H, o and the others are there already"
    );
    assert_eq!(ui.app.font_view.selected.len(), 95 - known);
    assert_eq!(ui.app.font_view.status, None, "the new runes are visible");
    ui.key(Key::Z, command());
    assert_eq!(font(&ui).runes.len(), known);
}

#[test]
fn the_sidebar_filters_by_status_and_tag() {
    use crate::ui::fontview::{visible_runes, Status};
    let mut ui = Ui::new();
    ui.open_demo();
    let empty = {
        let doc = ui.app.doc.as_mut().unwrap();
        let empty = doc.add_rune("B", Some(0x42));
        doc.edit_rune(empty, |rune| rune.tags = vec!["todo".to_string()]);
        empty
    };
    ui.frame();
    let shown = |ui: &Ui| visible_runes(font(ui), &ui.app.font_view);
    ui.click("sidebar.status.NotDrawn");
    assert_eq!(shown(&ui), [empty], "the space counts as finished");
    ui.click("sidebar.status.NotDrawn");
    assert_eq!(shown(&ui).len(), font(&ui).runes.len());
    assert!(hits::get("sidebar.status.Incompatible").is_none());
    ui.click("sidebar.tag.todo");
    assert_eq!(shown(&ui), [empty]);
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .edit_rune(empty, |rune| rune.tags.clear());
    ui.frame();
    assert_eq!(ui.app.font_view.tag, None);
    ui.app.font_view.status = Some(Status::Uppercase);
    let names: Vec<&str> = shown(&ui)
        .into_iter()
        .filter_map(|id| font(&ui).runes.iter().find(|rune| rune.id == id))
        .map(|rune| rune.name.as_str())
        .collect();
    assert!(names.contains(&"A") && !names.contains(&"o") && !names.contains(&"period"));
}

#[test]
fn the_font_view_header_duplicates_and_switches_masters() {
    let mut ui = Ui::new();
    ui.open_demo();
    let duplicate = crate::i18n::t("Duplicate selected runes");
    assert_eq!(ui.icons_in(ui.hit(duplicate)), [Icon::Duplicate.glyph()]);
    let a = font(&ui).rune_by_name("A").unwrap().id;
    let before = font(&ui).runes.len();
    ui.app.font_view.selected = vec![a];
    ui.frame();
    ui.click(duplicate);
    assert_eq!(
        font(&ui).runes.len(),
        before + 1,
        "the header button duplicates"
    );

    // With a second master the header offers a switch between them.
    let doc = ui.app.doc.as_mut().unwrap();
    let bold = doc.font.duplicate_master(0).expect("second master");
    doc.font.masters[bold].name = "Bold".to_string();
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, 0);
    let switch = crate::i18n::t("Master");
    assert!(ui.icons_in(ui.hit(switch)).contains(&Icon::Master.glyph()));
    ui.click(switch);
    let second = ui.text("Bold").rect.center();
    ui.time += 0.5;
    ui.click_at(second, Modifiers::default());
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, bold);
}
