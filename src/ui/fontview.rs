//! Font View: overview of all runes with filtering and selection.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, ScrollArea, Sense,
    Stroke, Ui, Vec2,
};

use crate::app::{Action, FontViewState, RunesApp};
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::{Category, Font, Rune};
use crate::render;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    if app.doc.is_none() {
        return;
    }
    let metrics = theme::Theme::default();
    egui::TopBottomPanel::top("fv_toolbar")
        .exact_height(metrics.fontview_header)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::MD as i8)),
        )
        .show_inside(ui, |ui| toolbar(app, ui));

    egui::TopBottomPanel::bottom("fv_status")
        .exact_height(metrics.fontview_footer)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, 3)),
        )
        .show_inside(ui, |ui| status_bar(app, ui));

    if app.show_sidebar {
        egui::SidePanel::left("fv_side")
            .exact_width(metrics.sidebar_width)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(
                        theme::space::XL as i8,
                        theme::space::LG as i8,
                    )),
            )
            .show_inside(ui, |ui| sidebar(app, ui));
    }

    if app.show_inspector {
        egui::SidePanel::right("fv_inspector")
            .exact_width(metrics.inspector_width)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(
                        theme::space::XL as i8,
                        theme::space::LG as i8,
                    )),
            )
            .show_inside(ui, |ui| {
                crate::ui::inspector::font_panel(app, ui);
            });
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XXL as i8,
                    theme::space::XL as i8,
                )),
        )
        .show_inside(ui, |ui| {
            let mode = app.font_view.grid_mode;
            if mode == 0 {
                grid(app, ui);
            } else {
                list(app, ui);
            }
        });
}

fn toolbar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = &doc.font;
    let master = font.master_at(doc.active_master);
    let title = font.family_name.clone();
    let lite = app.workspace_lite();
    let subtitle = if lite {
        t("Runes Lite").to_string()
    } else {
        master.name.clone()
    };
    let count = font.runes.len();
    let active_master = doc.active_master;
    let master_names: Vec<String> = font.masters.iter().map(|m| m.name.clone()).collect();

    ui.horizontal_centered(|ui| {
        if widgets::toggle_icon_button(
            ui,
            Icon::PanelLeft,
            32.0,
            app.show_sidebar,
            t("Toggle Sidebar"),
        )
        .clicked()
        {
            app.show_sidebar = !app.show_sidebar;
        }
        ui.add_space(theme::space::XS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            ui.label(
                egui::RichText::new(title)
                    .font(theme::font_bold(theme::type_scale::TITLE))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(tr!("{} · {} runes", subtitle, count))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
        });
        ui.add_space(theme::space::LG);
        if !lite {
            let mut chosen_master = active_master;
            ui.scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(theme::space::LG, theme::space::SM);
                egui::ComboBox::from_id_salt("fv-master-switch")
                    .selected_text(
                        master_names
                            .get(active_master)
                            .cloned()
                            .unwrap_or_default(),
                    )
                    .width(112.0)
                    .show_ui(ui, |ui| {
                        for (index, name) in master_names.iter().enumerate() {
                            ui.selectable_value(&mut chosen_master, index, name);
                        }
                    });
            });
            if chosen_master != active_master {
                if let Some(doc) = app.doc.as_mut() {
                    doc.active_master = chosen_master;
                }
            }
        }
        ui.add_space(theme::space::SM);
        widgets::segmented_icons(
            ui,
            &[(Icon::Grid, t("Grid view")), (Icon::List, t("List view"))],
            &mut app.font_view.grid_mode,
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::toggle_icon_button(
                ui,
                Icon::PanelRight,
                32.0,
                app.show_inspector,
                t("Toggle Inspector"),
            )
            .clicked()
            {
                app.show_inspector = !app.show_inspector;
            }
            if widgets::button(ui, t("Edit Rune"), widgets::ButtonKind::Primary).clicked() {
                app.actions.push(Action::ShowEditView);
            }
            ui.add_space(theme::space::SM);
            if widgets::icon_button(ui, Icon::Trash, 30.0, t("Delete selected runes")).clicked() {
                app.actions.push(Action::Delete);
            }
            if widgets::icon_button(ui, Icon::Kerning, 30.0, t("Kerning")).clicked() {
                app.actions.push(Action::ShowKerning);
            }
            if widgets::icon_button(ui, Icon::Layers, 30.0, t("Duplicate selected runes")).clicked()
            {
                app.actions.push(Action::Duplicate);
            }
            if widgets::icon_button(ui, Icon::Plus, 30.0, t("Add rune")).clicked() {
                app.actions.push(Action::AddRune);
            }
        });
    });
}

fn sidebar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let active_master = doc.active_master;
    let width = ui.available_width();
    widgets::search_input(ui, &mut app.font_view.search, t("Search runes"), width);
    ui.add_space(theme::space::LG);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            let total = font.runes.len();
            if side_row(
                ui,
                t("All"),
                None,
                total,
                app.font_view.category.is_none() && app.font_view.script.is_none(),
            ) {
                app.font_view.category = None;
                app.font_view.script = None;
            }
            for category in Category::ALL {
                let count = font.count_category(category);
                if count == 0 {
                    continue;
                }
                let active =
                    app.font_view.category == Some(category) && app.font_view.script.is_none();
                if side_row(
                    ui,
                    category.plural(),
                    Some(category_icon(category)),
                    count,
                    active,
                ) {
                    app.font_view.category = Some(category);
                    app.font_view.script = None;
                }
            }

            ui.add_space(theme::space::XL);
            widgets::section_label(ui, t("Scripts"));
            let mut scripts = font.sorted_scripts();
            scripts.sort();
            for script in scripts {
                let count = font.runes.iter().filter(|r| r.script == script).count();
                let active = app.font_view.script.as_deref() == Some(script.as_str());
                if side_row(ui, &script, None, count, active) {
                    app.font_view.script = Some(script.clone());
                    app.font_view.category = None;
                }
            }

            if !app.workspace_lite() {
                ui.add_space(theme::space::XL);
                widgets::section_label(ui, t("Masters"));
                for (index, master) in font.masters.iter().enumerate() {
                let active = active_master == index;
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), theme::Theme::default().row_height),
                    Sense::click(),
                );
                if active {
                    ui.painter()
                        .rect_filled(rect, Radius::MD, ink::accent_dark());
                } else if response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, Radius::MD, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::MD, surface::hover());
                }
                let color = if active {
                    ink::on_accent()
                } else if response.has_focus() {
                    ink::text_strong()
                } else {
                    ink::muted()
                };
                ui.painter().text(
                    Pos2::new(rect.left() + theme::space::MD, rect.center().y),
                    Align2::LEFT_CENTER,
                    &master.name,
                    theme::font_medium(theme::type_scale::LABEL),
                    color,
                );
                ui.painter().circle_stroke(
                    Pos2::new(rect.right() - theme::space::LG, rect.center().y),
                    4.5,
                    Stroke::new(
                        1.2_f32,
                        if active {
                            ink::icon_light()
                        } else {
                            surface::border()
                        },
                    ),
                );
                    if response.clicked() {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.active_master = index;
                        }
                    }
                }
            }
        });
}

fn category_icon(category: Category) -> Icon {
    match category {
        Category::Letter => Icon::Text,
        Category::Number => Icon::Dot,
        Category::Punctuation => Icon::Dot,
        Category::Symbol => Icon::Sparkle,
        Category::Separator => Icon::Minus,
        Category::Mark => Icon::Anchor,
        Category::Other => Icon::Circle,
    }
}

fn side_row(ui: &mut Ui, label: &str, icon: Option<Icon>, count: usize, active: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), theme::Theme::default().row_height),
        Sense::click(),
    );
    crate::ui::hits::record(ui, label, rect);
    let fill = if active {
        ink::accent_dark()
    } else if response.has_focus() {
        surface::selected()
    } else if response.hovered() {
        surface::hover()
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Radius::MD, fill);
    }
    let mut text_x = rect.left() + theme::space::MD;
    if let Some(icon) = icon {
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + theme::space::LG, rect.center().y),
                Vec2::splat(14.0),
            ),
            icon,
            if active {
                ink::on_accent()
            } else if response.has_focus() || response.hovered() {
                ink::text_strong()
            } else {
                ink::icon_muted()
            },
            1.5,
        );
        text_x += 20.0;
    }
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_medium(theme::type_scale::LABEL),
        if active {
            ink::on_accent()
        } else if response.has_focus() {
            ink::text_strong()
        } else {
            ink::muted()
        },
    );
    let count_galley = ui.painter().layout_no_wrap(
        count.to_string(),
        theme::font(theme::type_scale::MICRO),
        if active { ink::on_accent() } else { ink::faint() },
    );
    let capsule = Rect::from_center_size(
        Pos2::new(rect.right() - theme::space::MD - 12.0, rect.center().y),
        Vec2::new(24.0, 16.0),
    );
    ui.painter().rect_filled(
        capsule,
        Radius::FULL,
        if active {
            surface::overlay(30)
        } else {
            surface::field()
        },
    );
    ui.painter().galley(
        Pos2::new(
            capsule.center().x - count_galley.size().x / 2.0,
            capsule.center().y - count_galley.size().y / 2.0,
        ),
        count_galley,
        if active { ink::on_accent() } else { ink::faint() },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Filtered and ordered rune ids for the current view.
fn visible_runes(font: &Font, view: &FontViewState) -> Vec<u64> {
    let query = view.search.trim().to_lowercase();
    font.runes
        .iter()
        .filter(|rune| {
            if let Some(category) = view.category {
                if rune.category != category {
                    return false;
                }
            }
            if let Some(script) = &view.script {
                if &rune.script != script {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            if let Some(rest) = query.strip_prefix('u') {
                if let Some(hex) = rest.strip_prefix('+') {
                    if let Some(cp) = u32::from_str_radix(hex, 16).ok() {
                        return rune.unicode == Some(cp);
                    }
                }
            }
            if let Some(cp) = u32::from_str_radix(query.trim_start_matches("0x"), 16).ok() {
                if let Some(codepoint) = rune.unicode {
                    if codepoint == cp {
                        return true;
                    }
                }
            }
            rune.name.to_lowercase().contains(&query)
                || rune
                    .unicode
                    .map(|cp| format!("{:04x}", cp).contains(&query))
                    .unwrap_or(false)
                || rune.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .map(|r| r.id)
        .collect()
}

fn grid(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let master = doc.active_master;
    let visible = visible_runes(&font, &app.font_view);
    let selected: std::collections::HashSet<u64> = app.font_view.selected.iter().copied().collect();

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(match (&app.font_view.search, &app.font_view.script) {
                (q, _) if !q.is_empty() => tr!("{} results", visible.len()),
                (_, Some(script)) => format!("{} · {}", script, visible.len()),
                _ => tr!("{} runes", visible.len()),
            })
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
    });
    ui.add_space(theme::space::SM);

    if visible.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(theme::space::XXXL);
            let empty = ui.label(
                egui::RichText::new(t("No runes match this filter"))
                    .font(theme::font(theme::type_scale::BODY))
                    .color(ink::faint()),
            );
            crate::ui::hits::record(ui, "fontview.empty", empty.rect);
        });
        return;
    }

    let metrics = theme::Theme::default();
    let cell = metrics.grid_cell * app.font_view.zoom;
    let gap = metrics.grid_gap;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Group by script when unfiltered to keep the overview readable.
            let mut groups: Vec<(String, Vec<u64>)> = Vec::new();
            for id in &visible {
                let Some(rune) = font.runes.iter().find(|r| r.id == *id) else {
                    continue;
                };
                let label = if app.font_view.script.is_some() || rune.script.is_empty() {
                    String::new()
                } else {
                    rune.script.clone()
                };
                match groups.last_mut() {
                    Some((name, ids)) if *name == label => ids.push(*id),
                    _ => groups.push((label, vec![*id])),
                }
            }

            let mut clicked_cell: Option<(u64, egui::Response, bool)> = None;
            let multi = app.font_view.selected.len() > 1;
            for (group_label, ids) in groups {
                if !group_label.is_empty() {
                    ui.add_space(theme::space::XL);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&group_label)
                                .font(theme::font_bold(theme::type_scale::HEADING))
                                .color(ink::text_strong()),
                        );
                        ui.label(
                            egui::RichText::new(ids.len().to_string())
                                .font(theme::font(theme::type_scale::CAPTION))
                                .color(ink::faint()),
                        );
                    });
                    ui.add_space(theme::space::MD);
                }
                let columns = ((ui.available_width() - 4.0 + gap) / (cell + gap))
                    .floor()
                    .max(1.0) as usize;
                egui::Grid::new(("rune_grid", &group_label))
                    .num_columns(columns)
                    .spacing(Vec2::new(gap, gap))
                    .show(ui, |ui| {
                        for (index, id) in ids.iter().enumerate() {
                            if index > 0 && index % columns == 0 {
                                ui.end_row();
                            }
                            let Some(rune) = font.runes.iter().find(|r| r.id == *id) else {
                                continue;
                            };
                            let response = cell_widget(
                                ui,
                                &font,
                                rune,
                                master,
                                Vec2::splat(cell),
                                selected.contains(id),
                                multi && selected.contains(id),
                                app.font_view.show_empty_cells,
                                app.workspace_lite(),
                            );
                            if response.double_clicked() {
                                clicked_cell = Some((*id, response.clone(), true));
                            } else if response.clicked() {
                                clicked_cell = Some((*id, response.clone(), false));
                            }
                        }
                    });
            }

            if let Some((id, response, double)) = clicked_cell {
                if double {
                    app.open_in_editor(id);
                    return;
                }
                let modifiers = ui.input(|i| i.modifiers);
                if modifiers.command || modifiers.shift {
                    if app.font_view.selected.contains(&id) {
                        if modifiers.command {
                            app.font_view.selected.retain(|x| *x != id);
                        }
                    } else {
                        app.font_view.selected.push(id);
                    }
                } else {
                    app.font_view.selected = vec![id];
                }
                let _ = response;
            }
        });
}

fn cell_widget(
    ui: &mut Ui,
    font: &Font,
    rune: &Rune,
    master: usize,
    size: Vec2,
    selected: bool,
    multi: bool,
    show_empty: bool,
    lite: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("rune.{}", rune.name), rect);
    let hovered = response.hovered();
    let has_shapes = rune
        .master_layer(master)
        .map(|l| !l.shapes.is_empty())
        .unwrap_or(false);
    let fill = if selected && multi {
        ink::multi_select()
    } else if selected {
        ink::accent_dark()
    } else if response.has_focus() {
        surface::selected()
    } else if hovered {
        surface::hover()
    } else if !has_shapes && show_empty {
        surface::field()
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Radius::MD, fill);
    }

    let on_fill = if selected && multi {
        ink::text_strong()
    } else if selected {
        ink::on_accent()
    } else if response.has_focus() {
        ink::text_strong()
    } else {
        ink::text()
    };
    if let Some(color) = (!matches!(rune.color, crate::model::RuneColor::None))
        .then(|| widgets::rune_color(rune.color))
    {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 10.0, rect.top() + 10.0),
            3.5,
            if selected {
                ink::multi_select_dot()
            } else {
                color
            },
        );
    }
    if rune.locked {
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + 12.0, rect.top() + 11.0),
                Vec2::splat(9.0),
            ),
            Icon::Lock,
            if selected { on_fill } else { ink::faint() },
            1.4,
        );
    }

    let glyph_area = Rect::from_min_max(
        Pos2::new(rect.left() + theme::space::SM, rect.top() + theme::space::LG),
        Pos2::new(
            rect.right() - theme::space::SM,
            rect.bottom() - theme::space::XXL,
        ),
    );
    let upem = font.units_per_em as f32;
    let view = render::em_transform(font, master, glyph_area, 2.0);
    if has_shapes {
        if lite {
            render::draw_rune_master(ui.painter(), font, rune, master, &view, on_fill);
        } else {
            render::draw_rune(ui.painter(), font, rune, master, &view, on_fill);
        }
    } else if show_empty {
        let baseline_y = view.to_screen(crate::model::P::new(0.0, 0.0)).y;
        ui.painter().line_segment(
            [
                Pos2::new(glyph_area.left() + 8.0, baseline_y),
                Pos2::new(glyph_area.right() - 8.0, baseline_y),
            ],
            Stroke::new(1.0_f32, surface::border()),
        );
        let _ = upem;
    }

    let label = rune.unicode_string();
    ui.painter().text(
        Pos2::new(rect.left() + theme::space::MD, rect.top() + theme::space::SM + 2.0),
        Align2::LEFT_CENTER,
        label,
        theme::font(theme::type_scale::MICRO),
        if selected { on_fill } else { ink::faint() },
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - theme::space::LG),
        Align2::CENTER_CENTER,
        &rune.name,
        theme::font_medium(theme::type_scale::CAPTION),
        if selected { on_fill } else { ink::muted() },
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.label(widgets::tooltip_text(&format!(
                "{} · {}",
                rune.name,
                rune.unicode_string()
            )));
            let size = rune.master_layer(master).map(|l| l.width).unwrap_or(0.0);
            let points = rune
                .master_layer(master)
                .map(|l| l.point_count())
                .unwrap_or(0);
            ui.label(
                egui::RichText::new(tr!(
                    "{} {} · {} {}",
                    points,
                    t(tn(points, "point", "points")),
                    t("width"),
                    size.round()
                ))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::muted()),
            );
        })
}

fn list(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let master = doc.active_master;
    let visible = visible_runes(&font, &app.font_view);
    let selected: std::collections::HashSet<u64> = app.font_view.selected.iter().copied().collect();

    let (header, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
    let columns = [
        (0.0, 46.0),
        (46.0, 0.36),
        (0.42, 0.18),
        (0.62, 0.14),
        (0.78, 0.2),
    ];
    let x_of = |frac: f32| header.left() + header.width() * frac;
    let painter = ui.painter();
    for (label, x) in [
        (t("Rune"), x_of(0.0) + theme::space::SM),
        (t("Name"), x_of(0.10)),
        (t("Unicode"), x_of(0.46)),
        (t("Width"), x_of(0.64)),
        (t("Category"), x_of(0.80)),
    ] {
        painter.text(
            Pos2::new(x, header.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::font_bold(theme::type_scale::CAPTION),
            ink::faint(),
        );
    }
    let _ = columns;

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let multi = app.font_view.selected.len() > 1;
            for id in visible {
                let Some(rune) = font.runes.iter().find(|r| r.id == id) else {
                    continue;
                };
                let is_selected = selected.contains(&id);
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 32.0),
                    Sense::click(),
                );
                let muted = if is_selected && multi {
                    ink::text_strong()
                } else if is_selected {
                    ink::on_accent()
                } else {
                    ink::muted()
                };
                if is_selected {
                    ui.painter().rect_filled(
                        rect,
                        Radius::MD,
                        if multi {
                            ink::multi_select()
                        } else {
                            ink::accent_dark()
                        },
                    );
                } else if response.has_focus() {
                    ui.painter().rect_filled(rect, Radius::MD, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::MD, surface::hover());
                }
                let glyph_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(22.0),
                );
                let view = render::em_transform(&font, master, glyph_rect, 1.0);
                if app.workspace_lite() {
                    render::draw_rune_master(ui.painter(), &font, rune, master, &view, muted);
                } else {
                    render::draw_rune(ui.painter(), &font, rune, master, &view, muted);
                }
                let painter = ui.painter();
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.10, rect.center().y),
                    Align2::LEFT_CENTER,
                    &rune.name,
                    theme::font_medium(theme::type_scale::LABEL),
                    if is_selected { muted } else { ink::text() },
                );
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.46, rect.center().y),
                    Align2::LEFT_CENTER,
                    rune.unicode_string(),
                    theme::font(theme::type_scale::CAPTION),
                    muted,
                );
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.64, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!(
                        "{}",
                        rune.master_layer(master)
                            .map(|l| l.width.round())
                            .unwrap_or(0.0)
                    ),
                    theme::font(theme::type_scale::CAPTION),
                    muted,
                );
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.80, rect.center().y),
                    Align2::LEFT_CENTER,
                    rune.category.label(),
                    theme::font(theme::type_scale::CAPTION),
                    muted,
                );

                if response.clicked() {
                    let modifiers = ui.input(|i| i.modifiers);
                    if modifiers.command || modifiers.shift {
                        if app.font_view.selected.contains(&id) {
                            if modifiers.command {
                                app.font_view.selected.retain(|x| *x != id);
                            }
                        } else {
                            app.font_view.selected.push(id);
                        }
                    } else {
                        app.font_view.selected = vec![id];
                    }
                } else if response.double_clicked() {
                    app.open_in_editor(id);
                    return;
                }
            }
        });
}

fn status_bar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let total = doc.font.runes.len();
    let dirty = doc.dirty;
    let selected = app.font_view.selected.len();
    ui.horizontal_centered(|ui| {
        ui.label(
            egui::RichText::new(tr!(
                "{} of {} {} selected",
                selected,
                total,
                t(tn(total, "rune", "runes"))
            ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(if selected > 0 {
                ink::text_strong()
            } else {
                ink::muted()
            }),
        );
        ui.label(
            egui::RichText::new(tr!("Double-click a rune to edit"))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            match widgets::zoom_control(ui, app.font_view.zoom) {
                1 => app.font_view.zoom = (app.font_view.zoom * 1.15).min(1.7),
                -1 => app.font_view.zoom = (app.font_view.zoom / 1.15).max(0.7),
                _ => {}
            }
            ui.add_space(theme::space::LG);
            let modified = if dirty {
                t("Unsaved changes")
            } else {
                t("All changes saved")
            };
            let saved = ui.label(
                egui::RichText::new(modified)
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(if dirty { ink::accent_ink() } else { ink::faint() }),
            );
            ui.painter().circle_filled(
                Pos2::new(saved.rect.left() - 8.0, saved.rect.center().y),
                3.0,
                if dirty { ink::accent() } else { ink::icon_muted() },
            );
        });
    });
}

#[allow(dead_code)]
fn corner_radius(value: f32) -> CornerRadius {
    CornerRadius::same(value as u8)
}
