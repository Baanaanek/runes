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

const SIDEBAR: f32 = 240.0;
const INSPECTOR: f32 = 288.0;

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    if app.doc.is_none() {
        return;
    }
    egui::TopBottomPanel::top("fv_toolbar")
        .exact_height(52.0)
        .frame(
            egui::Frame::new()
                .fill(surface::wash())
                .inner_margin(Margin::symmetric(14, 8)),
        )
        .show_inside(ui, |ui| toolbar(app, ui));

    egui::TopBottomPanel::bottom("fv_status")
        .exact_height(26.0)
        .frame(
            egui::Frame::new()
                .fill(surface::wash())
                .inner_margin(Margin::symmetric(14, 4)),
        )
        .show_inside(ui, |ui| status_bar(app, ui));

    if app.show_sidebar {
        egui::SidePanel::left("fv_side")
            .exact_width(SIDEBAR)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(12, 12)),
            )
            .show_inside(ui, |ui| sidebar(app, ui));
    }

    if app.show_inspector {
        egui::SidePanel::right("fv_inspector")
            .exact_width(INSPECTOR)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(14, 12)),
            )
            .show_inside(ui, |ui| {
                crate::ui::inspector::font_panel(app, ui);
            });
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(16, 14)),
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
    let subtitle = master.name.clone();
    let count = font.runes.len();

    ui.horizontal_centered(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                egui::RichText::new(title)
                    .font(theme::font_bold(13.0))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(tr!("{} · {} runes", subtitle, count))
                    .font(theme::font(10.5))
                    .color(ink::faint()),
            );
        });
        ui.add_space(14.0);
        ui.separator();
        ui.add_space(6.0);
        widgets::segmented_icons(
            ui,
            &[(Icon::Grid, t("Grid view")), (Icon::List, t("List view"))],
            &mut app.font_view.grid_mode,
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, t("Edit Rune"), widgets::ButtonKind::Primary).clicked() {
                app.actions.push(Action::ShowEditView);
            }
            ui.add_space(6.0);
            if widgets::icon_button(ui, Icon::Trash, 28.0, t("Delete selected runes")).clicked() {
                app.actions.push(Action::Delete);
            }
            if widgets::icon_button(ui, Icon::Kerning, 28.0, t("Kerning")).clicked() {
                app.actions.push(Action::ShowKerning);
            }
            if widgets::icon_button(ui, Icon::Layers, 28.0, t("Duplicate selected runes")).clicked()
            {
                app.actions.push(Action::Duplicate);
            }
            if widgets::icon_button(ui, Icon::Plus, 28.0, t("Add rune")).clicked() {
                app.actions.push(Action::AddRune);
            }
            ui.add_space(10.0);
            match widgets::zoom_control(ui, app.font_view.zoom) {
                1 => app.font_view.zoom = (app.font_view.zoom * 1.15).min(1.7),
                -1 => app.font_view.zoom = (app.font_view.zoom / 1.15).max(0.7),
                _ => {}
            }
        });
    });
}

fn sidebar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let active_master = doc.active_master;
    ui.add_space(2.0);
    widgets::search_input(
        ui,
        &mut app.font_view.search,
        t("Search runes"),
        SIDEBAR - 24.0,
    );
    ui.add_space(10.0);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let total = font.runes.len();
            if side_row(
                ui,
                t("All"),
                None,
                total,
                app.font_view.category.is_none() && app.font_view.script.is_none(),
                ink::text(),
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
                    category_color(category),
                ) {
                    app.font_view.category = Some(category);
                    app.font_view.script = None;
                }
            }

            ui.add_space(14.0);
            widgets::section_label(ui, t("Scripts"));
            let mut scripts = font.sorted_scripts();
            scripts.sort();
            for script in scripts {
                let count = font.runes.iter().filter(|r| r.script == script).count();
                let active = app.font_view.script.as_deref() == Some(script.as_str());
                if side_row(ui, &script, None, count, active, ink::text()) {
                    app.font_view.script = Some(script.clone());
                    app.font_view.category = None;
                }
            }

            ui.add_space(14.0);
            widgets::section_label(ui, t("Masters"));
            for (index, master) in font.masters.iter().enumerate() {
                let active = active_master == index;
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                if active {
                    ui.painter()
                        .rect_filled(rect, Radius::SM, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                let color = if active {
                    ink::text_strong()
                } else {
                    ink::muted()
                };
                ui.painter().text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &master.name,
                    theme::font(11.5),
                    color,
                );
                ui.painter().circle_stroke(
                    Pos2::new(rect.right() - 14.0, rect.center().y),
                    4.5,
                    Stroke::new(
                        1.2_f32,
                        if active {
                            ink::accent_ink()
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

fn category_color(category: Category) -> Color32 {
    match category {
        Category::Letter => ink::ink_blue(),
        Category::Number => Color32::from_rgb(120, 110, 96),
        Category::Punctuation => Color32::from_rgb(146, 118, 78),
        Category::Symbol => Color32::from_rgb(122, 106, 150),
        Category::Separator => Color32::from_rgb(140, 140, 130),
        Category::Mark => Color32::from_rgb(150, 120, 90),
        Category::Other => ink::muted(),
    }
}

fn side_row(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    count: usize,
    active: bool,
    accent: Color32,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    crate::ui::hits::record(ui, label, rect);
    if active {
        ui.painter()
            .rect_filled(rect, Radius::SM, surface::selected());
    } else if response.hovered() {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let mut text_x = rect.left() + 8.0;
    if let Some(icon) = icon {
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + 15.0, rect.center().y),
                Vec2::splat(13.0),
            ),
            icon,
            if active { accent } else { ink::faint() },
            1.5,
        );
        text_x += 18.0;
    }
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(if active { 11.5 } else { 11.5 }),
        if active {
            ink::text_strong()
        } else {
            ink::muted()
        },
    );
    ui.painter().text(
        Pos2::new(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        count.to_string(),
        theme::font(9.5),
        if active { ink::text() } else { ink::faint() },
    );
    if active {
        widgets::selection_mark(ui.painter(), rect);
    }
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
            .font(theme::font(10.5))
            .color(ink::faint()),
        );
    });
    ui.add_space(6.0);

    if visible.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                egui::RichText::new(t("No runes match this filter"))
                    .font(theme::font(12.0))
                    .color(ink::faint()),
            );
        });
        return;
    }

    let cell = 92.0 * app.font_view.zoom;
    let gap = 8.0;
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
            for (group_label, ids) in groups {
                if !group_label.is_empty() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(group_label.to_uppercase())
                                .font(theme::font_bold(9.0))
                                .color(ink::faint()),
                        );
                        let line_start = ui.cursor().left();
                        let _ = line_start;
                    });
                    ui.add_space(4.0);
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
                                app.font_view.show_empty_cells,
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
    show_empty: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("rune.{}", rune.name), rect);
    let hovered = response.hovered();
    let fill = if selected {
        surface::selected()
    } else if hovered {
        surface::hover()
    } else {
        surface::panel_raised()
    };
    let stroke = if selected {
        Stroke::new(1.5_f32, ink::accent_ink())
    } else if hovered {
        Stroke::new(1.0_f32, surface::border())
    } else {
        Stroke::new(1.0_f32, surface::border_soft())
    };
    ui.painter()
        .rect(rect, Radius::MD, fill, stroke, egui::StrokeKind::Inside);
    if selected {
        // Vivid cap on the selected tile, matching the tab and tool marks.
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 10.0, rect.top() + 1.5),
                Pos2::new(rect.right() - 10.0, rect.top() + 1.5),
            ],
            Stroke::new(2.5_f32, ink::accent()),
        );
    }

    if let Some(color) = (!matches!(rune.color, crate::model::RuneColor::None))
        .then(|| widgets::rune_color(rune.color))
    {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 10.0, rect.top() + 10.0),
            3.5,
            color,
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
            ink::faint(),
            1.4,
        );
    }

    let glyph_area = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 12.0),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 22.0),
    );
    let upem = font.units_per_em as f32;
    let view = render::em_transform(font, master, glyph_area, 2.0);
    let has_shapes = rune
        .master_layer(master)
        .map(|l| !l.shapes.is_empty())
        .unwrap_or(false);
    if has_shapes {
        render::draw_rune(
            ui.painter(),
            font,
            rune,
            master,
            &view,
            if selected {
                ink::text_strong()
            } else {
                ink::text()
            },
        );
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
        Pos2::new(rect.left() + 8.0, rect.top() + 10.0),
        Align2::LEFT_CENTER,
        label,
        theme::font(8.0),
        if selected { ink::muted() } else { ink::faint() },
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        &rune.name,
        theme::font(9.5),
        if selected {
            ink::text_strong()
        } else {
            ink::muted()
        },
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
                .font(theme::font(10.0))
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

    let (header, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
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
        (t("RUN"), x_of(0.0) + 6.0),
        (t("NAME"), x_of(0.10)),
        (t("UNICODE"), x_of(0.46)),
        (t("WIDTH"), x_of(0.64)),
        (t("CATEGORY"), x_of(0.80)),
    ] {
        painter.text(
            Pos2::new(x, header.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::font(8.5),
            ink::faint(),
        );
    }
    let _ = columns;

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for id in visible {
                let Some(rune) = font.runes.iter().find(|r| r.id == id) else {
                    continue;
                };
                let is_selected = selected.contains(&id);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                if is_selected {
                    ui.painter()
                        .rect_filled(rect, Radius::SM, surface::selected());
                    widgets::selection_mark(ui.painter(), rect);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                let glyph_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(22.0),
                );
                let view = render::em_transform(&font, master, glyph_rect, 1.0);
                render::draw_rune(ui.painter(), &font, rune, master, &view, ink::text());
                let painter = ui.painter();
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.10, rect.center().y),
                    Align2::LEFT_CENTER,
                    &rune.name,
                    theme::font(11.5),
                    ink::text(),
                );
                let ch = rune
                    .display_char()
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.46, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}  {}", rune.unicode_string(), ch),
                    theme::font(10.5),
                    ink::muted(),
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
                    theme::font(10.5),
                    ink::muted(),
                );
                painter.text(
                    Pos2::new(rect.left() + rect.width() * 0.80, rect.center().y),
                    Align2::LEFT_CENTER,
                    rune.category.label(),
                    theme::font(10.5),
                    ink::muted(),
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
    let selected = app.font_view.selected.len();
    ui.horizontal_centered(|ui| {
        ui.label(
            egui::RichText::new(tr!(
                "{} of {} {} selected",
                selected,
                total,
                t(tn(total, "rune", "runes"))
            ))
            .font(theme::font(10.5))
            .color(ink::muted()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let modified = if doc.dirty {
                t("Unsaved changes")
            } else {
                t("All changes saved")
            };
            ui.label(
                egui::RichText::new(modified)
                    .font(theme::font(10.0))
                    .color(if doc.dirty {
                        ink::accent_ink()
                    } else {
                        ink::faint()
                    }),
            );
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(t("Double-click a rune to edit"))
                    .font(theme::font(10.0))
                    .color(ink::muted()),
            );
        });
    });
}

#[allow(dead_code)]
fn corner_radius(value: f32) -> CornerRadius {
    CornerRadius::same(value as u8)
}
