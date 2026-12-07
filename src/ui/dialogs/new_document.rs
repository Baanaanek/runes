//! The new-document dialog with the rune set picker.

use super::*;

/// The new-document dialog and what it creates or adds.
pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context, mut state: NewDocumentState) {
    let mut open = true;
    let response = new_document_window(app, ctx, &mut state, &mut open);
    if !open || response.closed {
        return;
    }
    if response.created && state.extend {
        let ids: Vec<String> = state.selected.iter().cloned().collect();
        let created = app
            .doc
            .as_mut()
            .map(|doc| doc.add_sets(&ids))
            .unwrap_or_default();
        let count = created.len();
        app.notify(tr!("{} {} added", count, t(tn(count, "rune", "runes"))));
        if count > 0 {
            app.mode = crate::app::Mode::Font;
            app.font_view.show_all();
            app.font_view.scroll_to = created.first().copied();
            app.font_view.selected = created;
        }
        return;
    }
    if response.created {
        let mut font = Font::new(state.name.trim());
        let ids: Vec<String> = state.selected.iter().cloned().collect();
        glyphsets::apply_sets(&mut font, &ids);
        font.repair_layers();
        app.adopt(Document::new(font));
        app.notify(t("New document created"));
        return;
    }
    app.modal = Modal::NewDocument(state);
}

struct DialogResult {
    created: bool,
    closed: bool,
}

fn new_document_window(
    app: &mut RunesApp,
    ctx: &egui::Context,
    state: &mut NewDocumentState,
    open: &mut bool,
) -> DialogResult {
    let mut created = false;
    let mut closed = false;
    let title = if state.extend {
        t("Add Rune Sets")
    } else {
        t("New Document")
    };
    let taken: HashSet<u32> = match &app.doc {
        Some(doc) if state.extend => doc
            .font
            .runes
            .iter()
            .flat_map(|rune| rune.codepoints())
            .collect(),
        _ => HashSet::new(),
    };
    egui::Window::new(title)
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(820.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(t("Choose rune sets"))
                        .font(theme::font_bold(theme::type_scale::BODY))
                        .color(ink::text_strong()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let search = widgets::search_input(ui, &mut state.search, t("Search sets"), 170.0);
                    crate::ui::hits::record(ui, "newdoc.search", search.rect);
                });
            });
            ui.label(
                egui::RichText::new(
                    t("Runes creates an empty rune for every character in the selected sets. Add more later from the Font View."),
                )
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
            );
            ui.add_space(theme::space::LG);

            let sets = glyphsets::all_sets();
            let query = state.search.trim().to_lowercase();
            let scripts = ["Latin", "Greek", "Cyrillic", "Common", "Emoji"];
            let matches = |set: &glyphsets::RuneSet| {
                query.is_empty()
                    || set.name.to_lowercase().contains(&query)
                    || set.description.to_lowercase().contains(&query)
                    || crate::i18n::script_label(set.script)
                        .to_lowercase()
                        .contains(&query)
            };

            // Scripts on the left, their sets on the right, like the Glyphs
            // start window. Searching looks across all scripts and labels the
            // groups so nothing stays hidden behind a script selection.
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(168.0, 330.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        egui::Frame::new()
                            .fill(surface::panel_raised())
                            .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                            .corner_radius(Radius::MD)
                            .inner_margin(Margin::same(theme::space::XS as i8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for script in scripts {
                                    let set_count =
                                        sets.iter().filter(|set| set.script == script).count();
                                    if set_count == 0 {
                                        continue;
                                    }
                                    let active = state.script == script && query.is_empty();
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 36.0),
                                        Sense::click(),
                                    );
                                    crate::ui::hits::record(
                                        ui,
                                        format!("newdoc.script.{script}"),
                                        rect,
                                    );
                                    if active {
                                        ui.painter().rect_filled(
                                            rect,
                                            Radius::SM,
                                            ink::multi_select(),
                                        );
                                    } else if response.hovered() {
                                        ui.painter()
                                            .rect_filled(rect, Radius::SM, surface::hover());
                                    }
                                    let (glyph, glyph_font) = match script {
                                        "Latin" => ('A', theme::font(theme::type_scale::BODY)),
                                        "Greek" => ('Ω', theme::font(theme::type_scale::BODY)),
                                        "Cyrillic" => ('Я', theme::font(theme::type_scale::BODY)),
                                        "Emoji" => ('😀', theme::font_emoji(theme::type_scale::BODY)),
                                        _ => ('¶', theme::font(theme::type_scale::BODY)),
                                    };
                                    let colour = if active { ink::text_strong() } else { ink::text() };
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 20.0, rect.center().y),
                                        Align2::CENTER_CENTER,
                                        glyph,
                                        glyph_font,
                                        colour,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 38.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        crate::i18n::script_label(script),
                                        theme::font_bold(theme::type_scale::LABEL),
                                        colour,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.right() - 8.0, rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        set_count.to_string(),
                                        theme::font(theme::type_scale::TINY),
                                        if active { ink::muted() } else { ink::faint() },
                                    );
                                    if response.clicked() {
                                        state.script = script.to_string();
                                    }
                                }
                            });
                    },
                );
                ui.add_space(theme::space::MD);
                ScrollArea::vertical()
                    .id_salt("newdoc-sets")
                    .max_height(330.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let tile_width = 158.0;
                        let columns = ((ui.available_width() + 10.0) / (tile_width + 10.0))
                            .floor()
                            .max(1.0) as usize;
                        let groups: Vec<String> = if query.is_empty() {
                            vec![state.script.clone()]
                        } else {
                            scripts.iter().map(|script| script.to_string()).collect()
                        };
                        for script in groups {
                            let group: Vec<&glyphsets::RuneSet> = sets
                                .iter()
                                .filter(|set| set.script == script && matches(set))
                                .collect();
                            if group.is_empty() {
                                continue;
                            }
                            if !query.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        crate::i18n::script_label(&script).to_uppercase(),
                                    )
                                    .font(theme::font_bold(theme::type_scale::TINY))
                                    .color(ink::faint()),
                                );
                                ui.add_space(theme::space::XS);
                            }
                            egui::Grid::new(format!("rune-set-grid-{script}"))
                                .num_columns(columns)
                                .spacing(Vec2::new(10.0, 10.0))
                                .show(ui, |ui| {
                                    for (index, set) in group.iter().enumerate() {
                                        if index % columns == 0 && index > 0 {
                                            ui.end_row();
                                        }
                                        let selected = state.selected.contains(set.id);
                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(tile_width, 96.0),
                                            Sense::click(),
                                        );
                                        crate::ui::hits::record(
                                            ui,
                                            format!("newdoc.set.{}", set.id),
                                            rect,
                                        );
                                        let fill = if selected {
                                            ink::multi_select()
                                        } else if response.hovered() {
                                            surface::hover()
                                        } else {
                                            surface::panel_raised()
                                        };
                                        if selected {
                                            ui.painter().rect_filled(rect, Radius::MD, fill);
                                        } else {
                                            ui.painter().rect(
                                                rect,
                                                Radius::MD,
                                                fill,
                                                Stroke::new(
                                                    if response.has_focus() {
                                                        1.5_f32
                                                    } else {
                                                        1.0_f32
                                                    },
                                                    if response.has_focus() {
                                                        ink::accent_ink()
                                                    } else {
                                                        surface::border_soft()
                                                    },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let font = if set.script == "Emoji" {
                                            theme::font_emoji(theme::type_scale::HERO)
                                        } else {
                                            theme::font(theme::type_scale::HERO)
                                        };
                                        // Characters the interface font
                                        // lacks would show as boxes.
                                        let mut sample: String = ui.fonts(|fonts| {
                                            let shown = set.sample_chars().into_iter();
                                            shown.filter(|ch| fonts.has_glyph(&font, *ch)).collect()
                                        });
                                        if let (true, Some(first)) = (sample.is_empty(), set.entries.first()) {
                                            sample = format!("{:04X}", first.cp);
                                        }
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.top() + 34.0),
                                            Align2::CENTER_CENTER,
                                            sample,
                                            font,
                                            ink::text(),
                                        );
                                        let name_size = if set.name.chars().count() > 22 {
                                            theme::type_scale::TINY
                                        } else {
                                            theme::type_scale::CAPTION
                                        };
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.bottom() - 24.0),
                                            Align2::CENTER_CENTER,
                                            set.name,
                                            theme::font(name_size),
                                            ink::text(),
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.bottom() - 11.0),
                                            Align2::CENTER_CENTER,
                                            tr!("{} characters", set.count()),
                                            theme::font(theme::type_scale::TINY),
                                            if selected { ink::muted() } else { ink::faint() },
                                        );
                                        if selected {
                                            let check = Rect::from_center_size(
                                                Pos2::new(
                                                    rect.right() - 14.0,
                                                    rect.top() + 14.0,
                                                ),
                                                Vec2::splat(16.0),
                                            );
                                            ui.painter().circle_filled(
                                                check.center(),
                                                8.0,
                                                ink::multi_select_dot(),
                                            );
                                            icons::paint(
                                                ui.painter(),
                                                check.shrink(3.0),
                                                Icon::Check,
                                                ink::on_accent(),
                                                2.0,
                                            );
                                        }
                                        if response.clicked() {
                                            if selected {
                                                state.selected.remove(set.id);
                                            } else {
                                                state.selected.insert(set.id.to_string());
                                            }
                                        }
                                    }
                                });
                            ui.add_space(theme::space::MD);
                        }
                    });
            });

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            // Sets overlap, and the font may have some of the characters.
            let total = sets
                .iter()
                .filter(|set| state.selected.contains(set.id))
                .flat_map(|set| set.entries.iter().map(|entry| entry.cp))
                .filter(|code| !taken.contains(code))
                .collect::<HashSet<u32>>()
                .len();
            ui.horizontal(|ui| {
                if !state.extend {
                    widgets::field_label(ui, t("Font name"));
                    widgets::text_input(ui, &mut state.name, t("Untitled"), 170.0);
                    ui.add_space(theme::space::LG);
                }
                ui.label(
                    egui::RichText::new(tr!(
                        "{} {} · {} sets",
                        total,
                        t(tn(total, "rune", "runes")),
                        state.selected.len()
                    ))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_enabled(
                        ui,
                        if state.extend { t("Add Runes") } else { t("Create Document") },
                        widgets::ButtonKind::Primary,
                        total > 0,
                    )
                    .clicked()
                    {
                        created = true;
                    }
                    if widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary).clicked() {
                        closed = true;
                    }
                });
            });
        });
    DialogResult {
        created: created || closed,
        closed,
    }
}
