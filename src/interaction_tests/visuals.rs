//! What the frames look like: menu icons and widths, theme fills,
//! contrast, the tool chip and the inspector layout.

use super::*;

#[test]
fn menu_hover_and_disabled_rows_do_not_trigger_actions() {
    let mut ui = Ui::new();
    ui.click("menu.edit");
    let undo = ui.settled_hit(crate::i18n::t("Undo"));
    ui.pointer_moved(undo.center());
    assert!(ui.app.doc.is_none(), "hover must not invoke Undo");
    assert!(
        hits::get(crate::i18n::t("Undo")).is_some(),
        "the disabled row is still laid out"
    );

    ui.click(crate::i18n::t("Undo"));
    assert!(ui.app.doc.is_none(), "a disabled menu row stays inert");
    assert!(ui.app.actions.is_empty(), "a disabled row queues no action");
    ui.key(Key::Escape, Modifiers::default());
}

// -- what the interface paints ----------------------------------------------
//
// These tests read the shapes of a real frame instead of the source code, so
// they hold for any implementation that shows the same thing.

/// The visible part of a menu text, without the shortcut column.
fn row_label(text: &'static str) -> &'static str {
    let text = crate::i18n::t(text);
    text.split('\t').next().unwrap_or(text)
}

#[test]
fn menu_rows_show_their_semantic_icons() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (menu, label, icon) in [
        ("menu.runes", "Quit Runes", Icon::Power),
        ("menu.file", "New from Rune Sets…", Icon::RuneSet),
        ("menu.file", "Import", Icon::Import),
        ("menu.file", "Save\tCtrl+S", Icon::Save),
        ("menu.file", "Font Info…\tCtrl+I", Icon::FontFile),
        ("menu.edit", "Duplicate\tCtrl+D", Icon::Duplicate),
        ("menu.edit", "Select All\tCtrl+A", Icon::SelectAll),
        ("menu.view", "Zoom In\tCtrl++", Icon::ZoomIn),
        ("menu.view", "Zoom Out\tCtrl+-", Icon::ZoomOut),
        ("menu.view", "Zoom to Fit\tCtrl+0", Icon::Fit),
        ("menu.rune", "Duplicate Rune", Icon::Duplicate),
        (
            "menu.rune",
            "Create Component from Selection",
            Icon::Component,
        ),
        ("menu.layer", "Add Backup Layer", Icon::Duplicate),
        ("menu.layer", "Add Color Layer", Icon::Palette),
        ("menu.path", "Make Node First", Icon::StartNode),
        ("menu.path", "Decompose Components", Icon::Decompose),
        ("menu.path", "Close Open Paths", Icon::ClosePath),
        ("menu.filter", "Offset Curve…", Icon::Sparkle),
        ("menu.filter", "Round Corners…", Icon::RoundCorner),
        ("menu.filter", "Simplify…", Icon::Tidy),
        ("menu.filter", "Slant…", Icon::Rotate),
        ("menu.filter", "Stroke…", Icon::LineCapRound),
        ("menu.window", "Start Window", Icon::Home),
        ("menu.help", "Handbook", Icon::Book),
        ("menu.help", "Keyboard Shortcuts", Icon::Keyboard),
    ] {
        ui.open_menu(menu);
        let label = row_label(label);
        assert_eq!(ui.icons_before(label), [icon.glyph()], "{menu}: {label}");
        ui.close_menu();
    }

    // The Import submenu opens on hover and keeps the icons of its rows.
    ui.open_menu("menu.file");
    let import = ui.text(row_label("Import")).rect.center();
    ui.pointer_moved(import);
    ui.settle();
    assert_eq!(
        ui.icons_before(row_label("OpenType Font…")),
        [Icon::FontFile.glyph()]
    );
    ui.close_menu();
}

#[test]
fn every_menu_row_has_an_icon_and_the_shared_menu_width() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let menus: Vec<String> = hits::keys()
        .into_iter()
        .filter(|key| key.starts_with("menu."))
        .collect();
    assert_eq!(menus.len(), 10, "the menu bar: {menus:?}");
    let margin = crate::theme::shadow::menu_margin().sum().x;
    for menu in &menus {
        ui.open_menu(menu);
        let popups = ui.popups();
        let [popup] = popups[..] else {
            panic!("{menu} opens one popup: {popups:?}");
        };
        assert!(
            (popup.width() - crate::theme::menu_width() - margin).abs() <= 2.0, // plus the frame stroke
            "{menu} is {} wide",
            popup.width()
        );
        // Every label in the row font is a row with an icon; headings use
        // another font, and shortcuts sit in the right column.
        let labels: Vec<PaintedText> = ui
            .texts()
            .into_iter()
            .filter(|text| {
                popup.contains(text.rect.center())
                    && !ui.is_covered(text)
                    && text.rect.left() < popup.center().x
                    && icon_of(&text.text).is_none()
                    && text.font == crate::theme::font_medium(crate::theme::type_scale::BODY)
            })
            .collect();
        let expected = if *menu == "menu.filter" { 5 } else { 3 };
        assert!(
            labels.len() >= expected,
            "{menu} lists its rows: {labels:?}"
        );
        for label in labels {
            assert_eq!(
                ui.icons_before(&label.text).len(),
                1,
                "{menu}: {:?} shows one icon",
                label.text
            );
        }
        ui.close_menu();
    }
}

#[test]
fn hovered_and_pressed_controls_use_the_theme_fills() {
    use crate::theme::surface;
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    // A menu row, then an icon button of the toolbar.
    ui.open_menu("menu.view");
    let label = row_label("Show Grid");
    let resting = ui.background_of(&ui.text(label));
    assert!(
        resting != surface::field() && resting != surface::selected(),
        "resting menu row"
    );
    let row = ui.text(label).rect.center();
    ui.pointer_moved(row);
    assert_eq!(
        ui.background_of(&ui.text(label)),
        surface::field(),
        "hovered menu row"
    );
    ui.pointer_button(row, true, Modifiers::default());
    assert_eq!(
        ui.background_of(&ui.text(label)),
        surface::selected(),
        "pressed menu row"
    );
    // Released beside the row, so nothing is toggled.
    let beside = Pos2::new(SCREEN.x - 20.0, SCREEN.y - 20.0);
    ui.pointer_moved(beside);
    ui.pointer_button(beside, false, Modifiers::default());
    ui.close_menu();
    assert!(
        !ui.app.editor.show_grid,
        "releasing beside the row does not toggle it"
    );

    let undo = ui.settled_hit(crate::i18n::t("Undo (Ctrl+Z)"));
    assert!(
        ui.fills_over(undo).contains(&surface::field()),
        "hovered icon button"
    );
    ui.pointer_button(undo.center(), true, Modifiers::default());
    assert!(
        ui.fills_over(undo).contains(&surface::selected()),
        "pressed icon button"
    );
    let beside = undo.center() + Vec2::new(0.0, 200.0);
    ui.pointer_moved(beside);
    ui.pointer_button(beside, false, Modifiers::default());
}

#[test]
fn inspector_sections_show_their_icons() {
    let t = crate::i18n::t;
    let mut ui = Ui::new();
    ui.open_demo();

    // One rune selected in the font view.
    let a = font(&ui).rune_by_name("A").unwrap().id;
    ui.app.font_view.selected = vec![a];
    ui.frame();
    for (label, icon) in [
        (t("Paths & layers"), Icon::Layers),
        (t("Note"), Icon::Document),
        (t("Category"), Icon::Tag),
        (t("Components"), Icon::Component),
        (t("Colour"), Icon::Palette),
    ] {
        assert!(
            ui.icons_before(label).contains(&icon.glyph()),
            "font view: {label} → {icon:?}"
        );
    }

    // Several runes selected.
    let b = font(&ui).runes.iter().find(|r| r.id != a).unwrap().id;
    ui.app.font_view.selected = vec![a, b];
    ui.frame();
    for (label, icon) in [(t("Batch metrics"), Icon::Width), (t("Glyphs"), Icon::Grid)] {
        assert!(
            ui.icons_before(label).contains(&icon.glyph()),
            "selection: {label} → {icon:?}"
        );
    }

    // The editor with a selection and a colour layer.
    ui.open_edit("A");
    ui.app.actions.push(Action::AddColorLayer);
    ui.frame();
    ui.app.actions.push(Action::SelectAll);
    ui.frame();
    ui.frame();
    for (label, icon) in [
        (t("Metrics"), Icon::Ruler),
        (t("Selection"), Icon::Cursor),
        (t("Path Operations"), Icon::Node),
        (t("Anchors"), Icon::Anchor),
        (t("Layers"), Icon::Layers),
        (t("Contours"), Icon::Node),
        (t("Hinting"), Icon::Hinting),
        (t("Background image"), Icon::Image),
        (t("Metric keys"), Icon::MetricKey),
        (t("Vertical metrics"), Icon::VerticalMetrics),
        (t("Guides"), Icon::Guides),
        (t("Fill"), Icon::Palette),
    ] {
        assert!(
            ui.icons_before(label).contains(&icon.glyph()),
            "editor: {label} → {icon:?}"
        );
    }
}

#[test]
fn the_active_tool_sits_on_a_round_chip() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (tool, key) in ui.tool_buttons() {
        ui.click(&key);
        // Away from the button, so only the active state paints a chip.
        ui.pointer_moved(Pos2::new(SCREEN.x * 0.5, SCREEN.y * 0.6));
        ui.settle();
        assert_eq!(ui.app.editor.tool, tool);
        let button = ui.hit(&key);
        let chips: Vec<_> = ui
            .rects_over(button)
            .into_iter()
            .filter(|rect| rect.fill == crate::theme::ink::accent_soft())
            .collect();
        let [chip] = &chips[..] else {
            panic!("{tool:?}: one active chip, found {chips:?}");
        };
        let radius = chip.corner_radius;
        let smallest = radius.nw.min(radius.ne).min(radius.sw).min(radius.se) as f32;
        assert!(
            smallest >= button.height() * 0.5 - 0.5,
            "{tool:?}: the chip is round, corner radius {radius:?} for {button:?}"
        );
    }
}

// -- visible mistakes nobody caught before ------------------------------------

impl Ui {
    /// The texts painted inside a recorded widget area.
    fn texts_in(&self, hit: &str) -> Vec<PaintedText> {
        let area = self.hit(hit);
        self.texts()
            .into_iter()
            .filter(|text| text.visible.is_positive() && area.contains(text.visible.center()))
            .filter(|text| icon_of(&text.text).is_none())
            .collect()
    }

    /// WCAG contrast of a text against what is painted under it.
    fn contrast_of(&self, text: &PaintedText) -> f32 {
        let background = self.background_of(text);
        contrast(over(text.color, background), background)
    }
}

/// Toasts and the hints of empty views must stay readable: WCAG asks for at
/// least 4.5:1 for normal text, in the light and in the dark palette.
#[test]
fn toast_and_hint_texts_reach_wcag_contrast_in_light_and_dark() {
    use crate::theme::Appearance;
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut ui = Ui::new();
        ui.app.prefs.appearance = appearance;
        ui.settle();
        let mut texts = ui.texts_in("start.empty");

        ui.open_demo();
        ui.app.font_view.search = "no-such-rune".to_string();
        ui.frame();
        texts.extend(ui.texts_in("fontview.empty"));
        ui.app.font_view.search.clear();

        ui.app.editor.tabs.clear();
        ui.app.mode = Mode::Edit;
        ui.frame();
        texts.extend(ui.texts_in("editview.empty"));
        texts.extend(ui.texts_in("inspector.empty"));
        assert!(
            texts.len() >= 4,
            "{appearance:?}: the empty states show hints"
        );
        let mut low: Vec<String> = texts
            .iter()
            .map(|text| (text, ui.contrast_of(text)))
            .filter(|(_, ratio)| *ratio < 4.5)
            .map(|(text, ratio)| format!("{:?} {ratio:.2}:1", text.text))
            .collect();

        let message = "Outline copied";
        ui.app.notify(message);
        ui.frame();
        let toast = ui.text(message);
        let ratio = ui.contrast_of(&toast);
        if ratio < 4.5 {
            low.push(format!("toast {ratio:.2}:1"));
        }
        assert!(
            low.is_empty(),
            "{appearance:?}: too little contrast: {low:?}"
        );
    }
}

/// The scroll bar of the inspector has a lane of its own: no row, field,
/// text or line of the content reaches under the handle, wherever it scrolls.
#[test]
fn inspector_content_keeps_clear_of_the_scroll_bar() {
    let mut ui = Ui::new();
    ui.open_demo();
    let a = font(&ui).rune_by_name("A").unwrap().id;
    let b = font(&ui).runes.iter().find(|r| r.id != a).unwrap().id;
    let scenes: [(&str, fn(&mut Ui, u64, u64)); 3] = [
        ("font view, one rune", |ui, a, _| {
            ui.app.font_view.selected = vec![a]
        }),
        ("font view, two runes", |ui, a, b| {
            ui.app.font_view.selected = vec![a, b]
        }),
        ("editor with selection", |ui, _, _| {
            ui.open_edit("A");
            ui.app.actions.push(Action::SelectAll);
        }),
    ];
    for (scene, prepare) in scenes {
        prepare(&mut ui, a, b);
        ui.settle();
        let id = if ui.app.mode == Mode::Edit {
            "ev_inspector"
        } else {
            "fv_inspector"
        };
        let panel = egui::containers::panel::PanelState::load(&ui.ctx, egui::Id::new(id))
            .unwrap_or_else(|| panic!("{scene}: no inspector"))
            .rect;
        let style = ui.ctx.style().spacing.scroll;
        let painted = ui.painted();
        // The handle: the last slim, tall rectangle at the right of the panel.
        let (handle_order, handle) = painted
            .iter()
            .enumerate()
            .filter_map(|(order, (_, shape))| match shape {
                egui::Shape::Rect(rect)
                    if rect.rect.width() <= style.bar_width + 0.5
                        && rect.rect.height() >= style.handle_min_length
                        && rect.rect.left() > panel.center().x
                        && panel.contains_rect(rect.rect) =>
                {
                    Some((order, rect.rect))
                }
                _ => None,
            })
            .last()
            .unwrap_or_else(|| panic!("{scene}: the inspector shows its scroll bar"));
        // The content: everything clipped to the scroll area, which ends
        // just right of the scroll lane, painted before the handle.
        let mut checked = 0;
        for (order, (clip, shape)) in painted.iter().enumerate().take(handle_order) {
            if !(panel.contains_rect(*clip)
                && clip.right() < handle.right() + style.floating_allocated_width)
            {
                continue;
            }
            if matches!(shape, egui::Shape::Rect(rect) if rect.blur_width > 0.0) {
                continue;
            }
            let bounds = shape.visual_bounding_rect();
            if !bounds.is_positive() {
                continue;
            }
            checked += 1;
            assert!(
                bounds.right() <= handle.left() - 1.0,
                "{scene}: shape {order} {bounds:?} reaches under the scroll bar at {handle:?}: {shape:?}"
            );
        }
        assert!(
            checked >= 5,
            "{scene}: the inspector content was found ({checked} shapes)"
        );
    }
}

/// A point is inside a rounded rectangle (radius clamped like egui does).
fn inside_rounded(point: Pos2, rect: Rect, radius: f32) -> bool {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let half = rect.size() * 0.5 - Vec2::splat(radius);
    let q = (point - rect.center()).abs() - half;
    Vec2::new(q.x.max(0.0), q.y.max(0.0)).length() <= radius + 0.5
}

/// The outline of a rounded rectangle, sampled along its corner arcs.
fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let inner = rect.shrink(radius);
    let corners = [
        (inner.right_top(), 0.0_f32),
        (inner.left_top(), 90.0),
        (inner.left_bottom(), 180.0),
        (inner.right_bottom(), 270.0),
    ];
    let mut points = Vec::new();
    for (center, start) in corners {
        for step in 0..=8 {
            let angle = (start + step as f32 * 90.0 / 8.0).to_radians();
            points.push(center + Vec2::new(angle.cos(), -angle.sin()) * radius);
        }
    }
    points
}

/// The chip of the active tool lies inside the capsule of the toolbar, also
/// at both rounded ends, for every tool.
#[test]
fn the_active_tool_chip_stays_inside_the_capsule() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (tool, key) in ui.tool_buttons() {
        ui.click(&key);
        ui.pointer_moved(Pos2::new(SCREEN.x * 0.5, SCREEN.y * 0.6));
        ui.settle();
        let button = ui.hit(&key);
        let chip = ui
            .rects_over(button)
            .into_iter()
            .find(|rect| rect.fill == crate::theme::ink::accent_soft())
            .unwrap_or_else(|| panic!("{tool:?} shows its chip"));
        let chip_radius = chip.corner_radius.nw as f32;
        // The capsule: the smallest field-coloured shape around the chip.
        let capsule = ui
            .painted()
            .into_iter()
            .filter_map(|(_, shape)| match shape {
                egui::Shape::Rect(rect)
                    if rect.fill == crate::theme::surface::field()
                        && rect.rect.contains(chip.rect.center())
                        && rect.rect.width() > rect.rect.height() =>
                {
                    Some(rect.clone())
                }
                _ => None,
            })
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .unwrap_or_else(|| panic!("{tool:?}: the toolbar capsule is painted"));
        let capsule_radius = capsule.corner_radius.nw as f32;
        for point in rounded_outline(chip.rect, chip_radius) {
            assert!(
                inside_rounded(point, capsule.rect, capsule_radius),
                "{tool:?}: the chip {:?} pokes out of the capsule {:?} at {point:?}",
                chip.rect,
                capsule.rect
            );
        }
    }
}

/// A short status toast stays on one line; it used to be squeezed into a
/// blob with one syllable per line.
#[test]
fn a_status_toast_keeps_a_short_message_on_one_line() {
    let mut ui = Ui::new();
    ui.open_demo();
    let message = "1 Rune kopiert";
    ui.app.notify(message);
    ui.frame();
    let text = ui.text(message);
    assert!(
        text.rect.height() < text.font.size * 1.8,
        "one line: {:?} for a font of {}",
        text.rect,
        text.font.size
    );
    assert!(
        text.rect.width() > text.rect.height() * 3.0,
        "laid out side by side"
    );

    let long = "A much longer message that names a file and explains what went wrong while it was being saved to the disk";
    ui.app.notify(long);
    ui.frame();
    let text = ui.text(long);
    assert!(
        text.rect.width() <= 521.0,
        "long messages wrap: {:?}",
        text.rect
    );
}

/// The buttons of the unsaved-changes dialog stand side by side and never on
/// top of each other, for every reason the dialog asks and in both languages.
#[test]
fn unsaved_changes_buttons_stand_apart_in_one_row() {
    use crate::app::PendingAction;
    use crate::i18n::{set_lang, t, Lang};
    for lang in [Lang::De, Lang::En] {
        for quitting in [true, false] {
            set_lang(lang);
            let mut ui = Ui::new();
            set_lang(lang);
            ui.open_demo();
            ui.app.doc.as_mut().unwrap().touch();
            ui.app.pending_action = Some(if quitting {
                PendingAction::Quit
            } else {
                PendingAction::CloseDocument
            });
            ui.app.modal = Modal::UnsavedChanges;
            ui.settle();
            let save = ui.hit(t(if quitting {
                "Save and Quit"
            } else {
                "Save and Continue"
            }));
            let discard = ui.hit(t("Discard"));
            let cancel = ui.hit(t("Cancel"));
            let rects = [save, discard, cancel];
            for (index, a) in rects.iter().enumerate() {
                for b in &rects[index + 1..] {
                    assert!(
                        !a.intersects(b.shrink(0.5)),
                        "{lang:?}: {a:?} overlaps {b:?}"
                    );
                    assert!(
                        (a.center().y - b.center().y).abs() < 1.0,
                        "{lang:?}: one row {a:?} {b:?}"
                    );
                }
            }
            assert!(save.right() < discard.left() && discard.right() < cancel.left());
        }
    }
    set_lang(Lang::De);
}

/// No dialog lays texts or buttons on top of each other, in German, whose
/// labels run longest, and in a small window as well as a large one.
#[test]
fn dialog_texts_never_lie_on_top_of_each_other() {
    let dialogs: [(&str, Action); 7] = [
        ("font info", Action::FontInfo),
        ("export", Action::ExportFont),
        ("preferences", Action::Preferences),
        ("plug-ins", Action::Plugins),
        ("handbook", Action::Handbook),
        ("about", Action::About),
        ("shortcuts", Action::Shortcuts),
    ];
    let mut problems = Vec::new();
    for screen in [SCREEN, Vec2::new(1024.0, 680.0)] {
        for (name, action) in dialogs.clone() {
            let mut ui = Ui::new();
            ui.screen = screen;
            ui.open_demo();
            ui.settle();
            let behind: Vec<(String, Rect)> = ui
                .texts()
                .into_iter()
                .map(|text| (text.text, text.rect))
                .collect();
            ui.app.actions.push(action);
            ui.settle();
            let texts: Vec<PaintedText> = ui
                .texts()
                .into_iter()
                .filter(|text| text.visible.is_positive() && !text.text.trim().is_empty())
                .filter(|text| !behind.contains(&(text.text.clone(), text.rect)))
                .collect();
            assert!(texts.len() > 3, "{name}: the dialog shows its texts");
            for (index, a) in texts.iter().enumerate() {
                for b in &texts[index + 1..] {
                    if a.visible.shrink(1.0).intersects(b.visible.shrink(1.0)) {
                        problems.push(format!(
                            "{name} at {screen:?}: {:?} {:?} / {:?} {:?}",
                            a.text, a.visible, b.text, b.visible
                        ));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Roadmap 38: in the search field the magnifier and the text sit on one
/// line, at every interface scale, with and without typed text.
#[test]
fn the_search_magnifier_lines_up_with_the_text() {
    for zoom in [1.0_f32, 1.25, 1.5] {
        let mut ui = Ui::new();
        ui.ctx.set_zoom_factor(zoom);
        ui.open_demo();
        ui.settle();
        let hint = crate::i18n::t("Search runes");
        for typed in ["", "HT"] {
            if !typed.is_empty() {
                ui.click(hint);
                ui.type_text(typed);
                ui.settle();
            }
            let shown = if typed.is_empty() { hint } else { typed };
            let text = ui
                .texts()
                .into_iter()
                .filter(|painted| painted.text == shown)
                .min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
                .unwrap_or_else(|| panic!("{shown:?} is painted"));
            let magnifier = ui
                .texts()
                .into_iter()
                .filter(|painted| painted.text == Icon::Search.glyph().to_string())
                .min_by(|a, b| {
                    (a.rect.center().y - text.rect.center().y)
                        .abs()
                        .total_cmp(&(b.rect.center().y - text.rect.center().y).abs())
                })
                .expect("the magnifier is painted");
            // The capitals' middle: the glyphs of "Runen suchen" and "HT"
            // reach from the baseline to the capital height.
            let field = hits::get(&format!("search.text.{hint}")).unwrap();
            let row = (field.center().y - magnifier.rect.center().y).abs();
            assert!(
                row <= 0.5,
                "zoom {zoom}, {typed:?}: magnifier {} vs row {}",
                magnifier.rect.center().y,
                field.center().y
            );
            let field = hits::get(hint).unwrap();
            assert!(
                (field.center().y - magnifier.rect.center().y).abs() <= 0.5,
                "zoom {zoom}: the text row is centred in the field"
            );
            let optical = text.rect.center().y - magnifier.rect.center().y;
            assert!(
                optical.abs() <= 0.75,
                "zoom {zoom}, {typed:?}: text is {optical} below the magnifier"
            );
        }
    }
}
