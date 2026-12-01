//! Kerning window: pair list, live preview, exceptions and group pairs.

use eframe::egui::{
    self, Align2, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{Font, KerningPair, Rune};
use crate::render::{self, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    let metrics = theme::Theme::default();
    app.ensure_kerning_selection();
    let Some(doc) = &app.doc else { return };
    let title = doc.font.family_name.clone();
    let master = doc.font.master_at(doc.active_master).name.clone();
    let subtitle = if app.workspace_lite() {
        t("Runes Lite").to_string()
    } else {
        master
    };

    egui::TopBottomPanel::top("kern_toolbar")
        .exact_height(metrics.kerning_toolbar)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::MD as i8)),
        )
        .show_inside(ui, |ui| toolbar(app, ui, &title, &subtitle));

    egui::TopBottomPanel::bottom("kern_status")
        .exact_height(metrics.statusbar_height)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::XS as i8)),
        )
        .show_inside(ui, |ui| status_bar(app, ui));

    egui::SidePanel::left("kern_pairs")
        .exact_width(metrics.kerning_pairs)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(surface::panel())
                .inner_margin(Margin::symmetric(theme::space::LG as i8, theme::space::LG as i8)),
        )
        .show_inside(ui, |ui| pairs_panel(app, ui));

    egui::SidePanel::right("kern_controls")
        .exact_width(metrics.kerning_controls)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(surface::panel())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::LG as i8)),
        )
        .show_inside(ui, |ui| controls(app, ui));

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::XL as i8)),
        )
        .show_inside(ui, |ui| {
            let font = app
                .doc
                .as_ref()
                .map(|doc| doc.font.clone())
                .unwrap_or_default();
            let master = app.doc.as_ref().map(|doc| doc.active_master).unwrap_or(0);
            preview(app, ui, &font, master);
        });
}

fn toolbar(app: &mut RunesApp, ui: &mut Ui, title: &str, master: &str) {
    ui.horizontal_centered(|ui| {
        if widgets::icon_button(ui, Icon::ChevronLeft, 30.0, t("Back to Font View")).clicked() {
            app.actions.push(Action::ShowFontView);
        }
        ui.add_space(theme::space::MD);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::hover());
        icons::paint(ui.painter(), rect, Icon::Kerning, ink::accent_ink(), 1.5);
        ui.add_space(theme::space::XXS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            ui.label(
                egui::RichText::new(t("Kerning"))
                    .font(theme::font_bold(theme::type_scale::TITLE))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(format!("{title} · {master}"))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
        });
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Redo, 28.0, t("Redo (Ctrl+Shift+Z)")).clicked() {
                app.actions.push(Action::Redo);
            }
            if widgets::icon_button(ui, Icon::Undo, 28.0, t("Undo (Ctrl+Z)")).clicked() {
                app.actions.push(Action::Undo);
            }
        });
    });
}

fn status_bar(app: &RunesApp, ui: &mut Ui) {
    let Some(font) = app.doc.as_ref().map(|doc| &doc.font) else {
        return;
    };
    if app.workspace_lite() {
        let pairs = font.kerning.iter().filter(|pair| !pair.is_group()).count();
        ui.horizontal_centered(|ui| {
            ui.label(
                egui::RichText::new(tr!("{} Kerning pairs", pairs))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(t("Select a pair in the list or set a value for the current glyphs."))
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::faint()),
                );
            });
        });
        return;
    }
    let groups = font.kerning.iter().filter(|pair| pair.is_group()).count();
    let exceptions = font.kerning.len() - groups;
    let group_label = if groups == 1 {
        t("Group pair")
    } else {
        t("Group pairs")
    };
    let exception_label = if exceptions == 1 {
        t("Exception")
    } else {
        t("Exceptions")
    };
    ui.horizontal_centered(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{} · {} · {}",
                format!("{} {}", font.kerning.len(), t("Kerning pairs")),
                format!("{groups} {group_label}"),
                format!("{exceptions} {exception_label}")
            ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(t(
                    "Select a pair in the list or set a value for the current glyphs.",
                ))
                .font(theme::font(theme::type_scale::MICRO))
                .color(ink::faint()),
            );
        });
    });
}

fn pairs_panel(app: &mut RunesApp, ui: &mut Ui) {
    let Some(font) = app.doc.as_ref().map(|doc| doc.font.clone()) else {
        return;
    };
    ui.add_space(theme::space::XXS);
    widgets::search_input(
        ui,
        &mut app.kerning.filter,
        t("Search pairs"),
        ui.available_width(),
    );
    ui.add_space(theme::space::LG);
    let selected = app.kerning.selected;
    let lite = app.workspace_lite();
    let mut remove_selected = false;
    ui.horizontal(|ui| {
        widgets::section_label(ui, t("Kerning pairs"));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if selected.is_some()
                && widgets::icon_button(ui, Icon::Trash, 22.0, t("Delete entry")).clicked()
            {
                remove_selected = true;
            }
            ui.label(
                egui::RichText::new(format!("{}", font.kerning.len()))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        });
    });
    if remove_selected {
        if let (Some(index), Some(doc)) = (selected, app.doc.as_mut()) {
            doc.remove_kerning_entry(index);
        }
        app.kerning.selected = None;
        return;
    }

    let filter = app.kerning.filter.trim().to_lowercase();
    let mut clicked = None;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            let visible: Vec<(usize, KerningPair)> = font
                .kerning
                .iter()
                .enumerate()
                .filter(|(_, pair)| {
                    (!lite || !pair.is_group())
                        && (filter.is_empty()
                            || pair_label(pair).to_lowercase().contains(&filter))
                })
                .map(|(index, pair)| (index, pair.clone()))
                .collect();
            if visible.is_empty() {
                ui.add_space(theme::space::XS);
                let empty = ui.label(
                    egui::RichText::new(if font.kerning.is_empty() {
                        t("No kerning entries yet. Choose two glyphs and set a value.")
                    } else {
                        t("No matches")
                    })
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                crate::ui::hits::record(ui, "kerning.empty", empty.rect);
                return;
            }
            for (index, pair) in visible {
                let active = selected == Some(index);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                crate::ui::hits::record(ui, format!("kerning.entry.{index}"), rect);
                if active {
                    ui.painter()
                        .rect_filled(rect, Radius::MD, ink::accent_dark());
                } else if response.has_focus() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                let label = pair_label(&pair);
                ui.painter().text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &label,
                    theme::font(theme::type_scale::CAPTION),
                    if active {
                        ink::on_accent()
                    } else if response.has_focus() {
                        ink::text_strong()
                    } else if pair.is_group() {
                        ink::muted()
                    } else {
                        ink::text()
                    },
                );
                ui.painter().text(
                    Pos2::new(rect.right() - 6.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    value_label(pair.value),
                    theme::font(theme::type_scale::MICRO),
                    if active { ink::on_accent() } else { ink::faint() },
                );
                if response.clicked() {
                    clicked = Some((index, pair));
                }
            }
        });

    if let Some((index, pair)) = clicked {
        app.kerning.selected = Some(index);
        app.kerning.group_mode = !lite && pair.is_group();
        if let Some(id) = pair_side_rune(&font, &pair, true) {
            app.kerning.left = Some(id);
        }
        if let Some(id) = pair_side_rune(&font, &pair, false) {
            app.kerning.right = Some(id);
        }
    }

}

fn controls(app: &mut RunesApp, ui: &mut Ui) {
    let Some(font) = app.doc.as_ref().map(|doc| doc.font.clone()) else {
        return;
    };
    if font.runes.is_empty() {
        ui.label(
            egui::RichText::new(t("Add runes to kern them."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        return;
    }

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            widgets::section_label(ui, t("Pair"));

            let mut left_id = app.kerning.left;
            let mut right_id = app.kerning.right;
            ui.horizontal(|ui| {
                if let Some(id) = rune_picker(ui, "kern-left", &font, left_id, t("Left glyph")) {
                    if Some(id) != left_id {
                        left_id = Some(id);
                        app.kerning.left = Some(id);
                        app.kerning.selected = None;
                    }
                }
                if widgets::icon_button(ui, Icon::ReverseDirection, 26.0, t("Swap glyphs"))
                    .clicked()
                {
                    app.kerning.left = right_id;
                    app.kerning.right = left_id;
                    app.kerning.selected = None;
                    left_id = app.kerning.left;
                    right_id = app.kerning.right;
                }
                if let Some(id) = rune_picker(ui, "kern-right", &font, right_id, t("Right glyph")) {
                    if Some(id) != right_id {
                        right_id = Some(id);
                        app.kerning.right = Some(id);
                        app.kerning.selected = None;
                    }
                }
            });
            let Some(left) = left_id.and_then(|id| font.runes.iter().find(|r| r.id == id).cloned())
            else {
                return;
            };
            let Some(right) = right_id.and_then(|id| font.runes.iter().find(|r| r.id == id).cloned())
            else {
                return;
            };
            let pair_name = format!("{}  {}", left.name, right.name);
            ui.add_space(theme::space::XXS);
            ui.label(
                egui::RichText::new(pair_name)
                    .font(theme::font_bold(theme::type_scale::SMALL))
                    .color(ink::text_strong()),
            );

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::XS);
            widgets::section_label(ui, t("Kerning value"));

            let lite = app.workspace_lite();
            let mut group_mode = app.kerning.group_mode && !lite;
            if lite {
                app.kerning.group_mode = false;
            }
            ui.horizontal(|ui| {
                let pair_kind = if group_mode {
                    widgets::ButtonKind::Secondary
                } else {
                    widgets::ButtonKind::Primary
                };
                let pair = widgets::button(ui, t("Pair"), pair_kind);
                crate::ui::hits::record(ui, "kerning.mode.pair", pair.rect);
                if pair.clicked() {
                    group_mode = false;
                    app.kerning.group_mode = false;
                }
                if !lite {
                    let group_kind = if group_mode {
                        widgets::ButtonKind::Primary
                    } else {
                        widgets::ButtonKind::Secondary
                    };
                    let group = widgets::button(ui, t("Group"), group_kind);
                    crate::ui::hits::record(ui, "kerning.mode.group", group.rect);
                    if group.clicked() {
                        group_mode = true;
                        app.kerning.group_mode = true;
                    }
                }
            });
            ui.add_space(theme::space::SM);

            let left_group = left.left_group.trim().to_string();
            let right_group = right.right_group.trim().to_string();
            let groups_ready = !left_group.is_empty() && !right_group.is_empty();
            let (entry_left, entry_right, entry_lgroup, entry_rgroup) = if group_mode {
                (
                    left_group.clone(),
                    right_group.clone(),
                    true,
                    true,
                )
            } else {
                (left.name.clone(), right.name.clone(), false, false)
            };
            let entry = font.kerning_entry(&entry_left, &entry_right, entry_lgroup, entry_rgroup).cloned();
            let value = entry.as_ref().map(|pair| pair.value).unwrap_or(0.0);
            let mut edited = value;

            if group_mode && !groups_ready {
                ui.label(
                    egui::RichText::new(t("Set groups on both glyphs to edit a group pair."))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::accent_ink()),
                );
            }

            let mut apply = None;
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!group_mode || groups_ready, |ui| {
                    if widgets::icon_button(ui, Icon::Minus, 26.0, t("Decrease kerning"))
                        .clicked()
                    {
                        apply = Some(value - 10.0);
                    }
                    if widgets::number_input(ui, &mut edited, t("units"), 118.0).changed() {
                        apply = Some(edited);
                    }
                    if widgets::icon_button(ui, Icon::Plus, 26.0, t("Increase kerning")).clicked() {
                        apply = Some(value + 10.0);
                    }
                });
            });

            if let Some(new_value) = apply {
                if let Some(doc) = app.doc.as_mut() {
                    let entry = KerningPair {
                        left: entry_left.clone(),
                        right: entry_right.clone(),
                        value: new_value,
                        left_is_group: entry_lgroup,
                        right_is_group: entry_rgroup,
                    };
                    doc.set_kerning_entry(entry);
                }
            }

            ui.add_space(theme::space::XS);
            if group_mode {
                if groups_ready {
                    let applies = font.kerning_entry_for(&left.name, &right.name);
                    let exception = font
                        .kerning_entry(&left.name, &right.name, false, false)
                        .map(|pair| pair.value);
                    if let Some(exception) = exception {
                        widgets::badge(
                            ui,
                            &tr!(
                                "{} overrides the group pair ({})",
                                t("Exception"),
                                value_label(exception)
                            ),
                            ink::accent_ink(),
                        );
                    } else if applies.is_some_and(|pair| pair.is_group()) {
                        ui.label(
                            egui::RichText::new(t("Group pair is active."))
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::faint()),
                        );
                    }
                }
            } else if let Some(applies) = font.kerning_entry_for(&left.name, &right.name) {
                if applies.is_group() {
                    widgets::badge(
                        ui,
                        &tr!(
                            "{} {} applies",
                            t("Group pair"),
                            value_label(applies.value)
                        ),
                        ink::muted(),
                    );
                    ui.label(
                        egui::RichText::new(t("Exception overrides the group pair"))
                            .font(theme::font(theme::type_scale::MICRO))
                            .color(ink::faint()),
                    );
                }
            } else if entry.is_none() {
                ui.label(
                    egui::RichText::new(t("No entry"))
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::faint()),
                );
            }

            ui.add_space(theme::space::MD);
            let delete_index = entry.as_ref().and_then(|entry| {
                font.kerning.iter().position(|pair| {
                    pair.left == entry.left
                        && pair.right == entry.right
                        && pair.left_is_group == entry.left_is_group
                        && pair.right_is_group == entry.right_is_group
                })
            });
            if widgets::button_enabled(
                ui,
                t("Delete entry"),
                widgets::ButtonKind::Ghost,
                delete_index.is_some(),
            )
            .clicked()
            {
                if let (Some(index), Some(doc)) = (delete_index, app.doc.as_mut()) {
                    doc.remove_kerning_entry(index);
                }
                app.kerning.selected = None;
            }

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::XS);
            widgets::section_label(ui, t("Groups"));

            if app.kerning.group_key != Some((left.id, right.id)) {
                app.kerning.group_key = Some((left.id, right.id));
                app.kerning.group_left = left.left_group.clone();
                app.kerning.group_right = right.right_group.clone();
            }
            commit_group_field(app, ui, &left, true, &right);
            commit_group_field(app, ui, &right, false, &left);
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(t("Groups belong to the glyph and apply in every pair."))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        });
}

fn commit_group_field(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune: &Rune,
    left_side: bool,
    other: &Rune,
) {
    let stored = if left_side {
        rune.left_group.clone()
    } else {
        rune.right_group.clone()
    };
    let id = ui.make_persistent_id(("kern-group", rune.id, left_side));
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    // While the field is focused its local buffer must survive frames; when it
    // loses focus (or undo replaces the font) the stored value wins again.
    let mut name = if focused {
        if left_side {
            app.kerning.group_left.clone()
        } else {
            app.kerning.group_right.clone()
        }
    } else {
        stored.clone()
    };
    let label = if left_side {
        t("Left group")
    } else {
        t("Right group")
    };
    let response = ui.horizontal(|ui| {
        widgets::field_label(ui, label);
        widgets::text_input_with_id(ui, &mut name, "Round", 130.0, id)
    });
    let response = response.inner;
    if left_side {
        app.kerning.group_left = name.clone();
    } else {
        app.kerning.group_right = name.clone();
    }
    crate::ui::hits::record(
        ui,
        if left_side {
            "kerning.left_group"
        } else {
            "kerning.right_group"
        },
        response.rect,
    );
    if response.lost_focus() {
        let trimmed = name.trim().to_string();
        let (left_group, right_group) = if left_side {
            (trimmed, other.right_group.clone())
        } else {
            (rune.left_group.clone(), trimmed)
        };
        if left_group != rune.left_group || right_group != rune.right_group {
            if let Some(doc) = app.doc.as_mut() {
                doc.set_rune_groups(rune.id, &left_group, &right_group);
            }
        }
    }
}

fn preview(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    let left = app
        .kerning
        .left
        .and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    let right = app
        .kerning
        .right
        .and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    let (Some(left), Some(right)) = (left, right) else {
        ui.label(
            egui::RichText::new(t("Choose two glyphs to preview their kerning."))
                .font(theme::font(theme::type_scale::LABEL))
                .color(ink::faint()),
        );
        return;
    };

    let kerning = font.kerning_value(&left.name, &right.name);
    let entry = font.kerning_entry_for(&left.name, &right.name);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height().max(320.0)),
        Sense::hover(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, Radius::LG, surface::panel_raised());

    let inner = rect.shrink2(Vec2::new(28.0, 34.0));
    let fit = render::em_transform(font, master, inner, 12.0);
    let scale = fit.scale;
    let advance = left.base_width(master) + kerning;
    let total = advance + right.base_width(master);
    let origin_x = inner.center().x - (total as f32 * scale) * 0.5;
    let baseline = fit.origin.y;
    let left_view = ViewTransform::new(Pos2::new(origin_x, baseline), scale);
    let right_view =
        ViewTransform::new(Pos2::new(origin_x + advance as f32 * scale, baseline), scale);

    painter.line_segment(
        [
            Pos2::new(inner.left(), baseline),
            Pos2::new(inner.right(), baseline),
        ],
        Stroke::new(1.0_f32, surface::border_soft()),
    );
    if app.workspace_lite() {
        render::draw_rune_master(painter, font, left, master, &left_view, ink::text_strong());
        render::draw_rune_master(painter, font, right, master, &right_view, ink::text_strong());
    } else {
        render::draw_rune(painter, font, left, master, &left_view, ink::text_strong());
        render::draw_rune(painter, font, right, master, &right_view, ink::text_strong());
    }

    if kerning != 0.0 {
        let start = left_view.to_screen(crate::model::P::new(left.base_width(master), 0.0));
        let end = right_view.to_screen(crate::model::P::new(0.0, 0.0));
        let y = (baseline - 12.0).max(inner.top() + 10.0);
        painter.line_segment(
            [Pos2::new(start.x, y), Pos2::new(end.x, y)],
            Stroke::new(1.2_f32, ink::accent_ink()),
        );
        painter.line_segment(
            [Pos2::new(start.x, y - 4.0), Pos2::new(start.x, y + 4.0)],
            Stroke::new(1.2_f32, ink::accent_ink()),
        );
        painter.line_segment(
            [Pos2::new(end.x, y - 4.0), Pos2::new(end.x, y + 4.0)],
            Stroke::new(1.2_f32, ink::accent_ink()),
        );
    }

    let badge = if let Some(entry) = entry {
        if entry.is_group() {
            format!("{} {}", t("Group pair"), value_label(entry.value))
        } else {
            format!("{} {}", t("Exception"), value_label(entry.value))
        }
    } else {
        t("No entry").to_string()
    };
    let badge_width = badge.chars().count() as f32 * 7.0 + 18.0;
    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.right() - badge_width - 12.0, rect.top() + 12.0),
        Vec2::new(badge_width, 22.0),
    );
    painter.rect_filled(badge_rect, Radius::FULL, surface::panel());
    painter.rect_stroke(
        badge_rect,
        Radius::FULL,
        Stroke::new(1.0_f32, surface::border()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        badge,
        theme::font(theme::type_scale::MICRO),
        ink::muted(),
    );

    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 12.0),
        Align2::LEFT_CENTER,
        format!(
            "{:.0} {:+.0} + {:.0} = {:.0} {}",
            left.base_width(master),
            kerning,
            right.base_width(master),
            total,
            t("units")
        ),
        theme::font(theme::type_scale::MICRO),
        ink::faint(),
    );
}

fn rune_picker(
    ui: &mut Ui,
    id: &str,
    font: &Font,
    current: Option<u64>,
    label: &str,
) -> Option<u64> {
    let mut choice = current;
    let selected = current
        .and_then(|id| font.runes.iter().find(|rune| rune.id == id))
        .map(|rune| rune.name.clone())
        .unwrap_or_else(|| t("No entry").to_string());
    ui.allocate_ui_with_layout(
        Vec2::new(112.0, 46.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
            egui::ComboBox::from_id_salt(id)
                .selected_text(selected)
                .width(108.0)
                .show_ui(ui, |ui| {
                    for rune in &font.runes {
                        ui.selectable_value(&mut choice, Some(rune.id), rune.name.clone());
                    }
                });
        },
    );
    choice
}

fn pair_label(pair: &KerningPair) -> String {
    let side = |name: &str, group: bool| {
        if group {
            format!("@{name}")
        } else {
            name.to_string()
        }
    };
    format!(
        "{} → {}",
        side(&pair.left, pair.left_is_group),
        side(&pair.right, pair.right_is_group)
    )
}

fn value_label(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round())
    } else {
        format!("{value:.1}")
    }
}

fn pair_side_rune(font: &Font, pair: &KerningPair, left: bool) -> Option<u64> {
    let name = if left { &pair.left } else { &pair.right };
    let is_group = if left {
        pair.left_is_group
    } else {
        pair.right_is_group
    };
    if is_group {
        font.runes
            .iter()
            .find(|rune| {
                if left {
                    rune.left_group == *name
                } else {
                    rune.right_group == *name
                }
            })
            .map(|rune| rune.id)
    } else {
        font.rune_by_name(name).map(|rune| rune.id)
    }
}
