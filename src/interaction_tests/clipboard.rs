//! Copy, cut and paste between the editor, the font view and the system.

use super::*;

/// The window turns the clipboard chords into events of their own.
fn window_event(ui: &mut Ui, event: Event) {
    ui.frame_with(vec![event], command(), false);
    ui.frame();
}

#[test]
fn outlines_travel_through_the_system_clipboard() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let ring = ui.layer().shapes.clone();
    ui.key(Key::A, command());
    window_event(&mut ui, Event::Cut);
    assert!(ui.layer().shapes.is_empty());
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().shapes, ring);
    assert_eq!(selection(&ui).len(), 8, "undo brings the selection back");

    ui.open_edit("space");
    let text = ui.app.clipboard.take().unwrap().to_text();
    window_event(&mut ui, Event::Paste(text));
    assert_eq!(ui.layer().shapes, ring);
    assert_eq!(selection(&ui).len(), 8, "what was pasted is selected");
    window_event(&mut ui, Event::Paste("some text".to_string()));
    assert_eq!(ui.layer().shapes, ring, "other text is not an outline");

    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (0, 1), (0, 2), (0, 3)];
    ui.key(Key::D, command());
    assert_eq!(ui.layer().shapes.len(), 3);
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    assert_eq!(ui.app.mode, Mode::Edit);
}

#[test]
fn cutting_in_the_editor_never_touches_the_runes_of_the_font_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    let count = font(&ui).runes.len();
    ui.app.font_view.selected = font(&ui).runes.iter().map(|rune| rune.id).collect();
    ui.open_edit("A");
    for event in [Event::Cut, Event::Copy] {
        window_event(&mut ui, event);
    }
    ui.key(Key::Delete, Modifiers::default());
    ui.app.actions.push(Action::ShowKerning);
    ui.frame();
    window_event(&mut ui, Event::Cut);
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(font(&ui).runes.len(), count);
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn a_component_never_contains_itself_after_pasting() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let shapes = vec![crate::model::Shape::Component {
        component: crate::model::Component::new("o"),
    }];
    let clip = Clip::Outline {
        shapes,
        anchors: Vec::new(),
    };
    let before = ui.layer().clone();
    window_event(&mut ui, Event::Paste(clip.to_text()));
    assert_eq!(*ui.layer(), before);
}

#[test]
fn edit_menu_cut_copies_then_removes_the_selected_rune() {
    let mut ui = Ui::new();
    ui.open_demo();
    let before = ui.app.doc.as_ref().unwrap().font.runes.len();
    let id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .id;
    ui.app.font_view.selected = vec![id];
    ui.frame();
    ui.click("menu.edit");
    ui.click(crate::i18n::t("Cut"));
    let copied = matches!(&ui.app.clipboard, Some(Clip::Runes(runes)) if runes.len() == 1);
    assert!(copied, "Cut fills the clipboard");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(
        doc.font.rune_by_name("A").is_none(),
        "Cut removes the source"
    );
    assert_eq!(doc.font.runes.len(), before - 1);
    assert!(ui.app.font_view.selected.is_empty());
}
