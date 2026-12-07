//! Font View: overview of all runes with filtering and selection.
//!
//! The sidebar follows the familiar two-level outline of professional font
//! editors: categories first, writing systems second. Each row opens to show
//! the other axis, so a category can be narrowed to one script and the other
//! way round. The grid draws undrawn runes as ghost letters from the bundled
//! sans-serif UI face, and emoji from the bundled Noto Emoji face.

use std::collections::{BTreeMap, HashMap, HashSet};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, ScrollArea, Sense,
    Stroke, Ui, Vec2,
};

use eframe::egui::scroll_area::ScrollBarVisibility;

use crate::app::{Action, FontViewState, RunesApp};
use crate::i18n::{script_label, sub_category_label, t, tn};
use crate::icons::{self, Icon};
use crate::model::{Category, Font, LayerKind, Rune};
use crate::render;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

/// Space kept clear on the right of a scrolling inspector/sidebar so the bar
/// never paints over counts or labels.
pub const SCROLLBAR_RESERVE: f32 = 6.0;

/// Width available to content inside a scrolling column.
pub fn content_width(available: f32) -> f32 {
    (available - SCROLLBAR_RESERVE).max(80.0)
}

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
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::MD as i8,
                )),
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
    let title = font.family_name.clone();
    let lite = app.workspace_lite();
    // The window title already names the file and the sidebar lists the
    // masters, so the header only adds what neither shows: the rune count.
    let subtitle = if lite {
        tr!("{} · {} runes", t("Runes Lite"), font.runes.len())
    } else {
        tr!("{} runes", font.runes.len())
    };
    let active_master = doc.active_master;
    let master_names: Vec<String> = font.masters.iter().map(|m| m.name.clone()).collect();
    let selected = app.font_view.selected.len();

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::SM;
        if widgets::panel_toggle(ui, Icon::PanelLeft, app.show_sidebar, t("Toggle Sidebar"))
            .clicked()
        {
            app.show_sidebar = !app.show_sidebar;
        }
        ui.add_space(theme::space::XS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                egui::RichText::new(title)
                    .font(theme::font_bold(theme::type_scale::LARGE))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(subtitle)
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::section()),
            );
        });
        ui.add_space(theme::space::XL);
        widgets::segmented_icons(
            ui,
            &[(Icon::Grid, t("Grid view")), (Icon::List, t("List view"))],
            &mut app.font_view.grid_mode,
        );
        // With a single master there is nothing to switch.
        if !lite && master_names.len() > 1 {
            let label = master_names.get(active_master).cloned().unwrap_or_default();
            let response = widgets::pill_dropdown(ui, Icon::Master, &label, t("Master"));
            let mut chosen_master = active_master;
            egui::Popup::menu(&response)
                .id(egui::Id::new("fv-master-switch"))
                .show(|ui| {
                    ui.set_min_width(response.rect.width().max(160.0));
                    for (index, name) in master_names.iter().enumerate() {
                        if ui.selectable_label(chosen_master == index, name).clicked() {
                            chosen_master = index;
                            ui.close();
                        }
                    }
                });
            if chosen_master != active_master {
                if let Some(doc) = app.doc.as_mut() {
                    doc.active_master = chosen_master;
                }
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::space::SM;
            if widgets::panel_toggle(
                ui,
                Icon::PanelRight,
                app.show_inspector,
                t("Toggle Inspector"),
            )
            .clicked()
            {
                app.show_inspector = !app.show_inspector;
            }
            ui.add_space(theme::space::XS);
            if widgets::button(ui, t("Edit Rune"), widgets::ButtonKind::Primary).clicked() {
                app.actions.push(Action::ShowEditView);
            }
            ui.add_space(theme::space::XS);
            // Right to left: the destructive action sits apart at the end.
            widgets::toolbar_group(ui, |ui| {
                if widgets::group_icon_button(
                    ui,
                    Icon::Trash,
                    t("Delete selected runes"),
                    selected > 0,
                )
                .clicked()
                {
                    app.actions.push(Action::Delete);
                }
                widgets::group_divider(ui);
                if widgets::group_icon_button(ui, Icon::Kerning, t("Kerning"), true).clicked() {
                    app.actions.push(Action::ShowKerning);
                }
                if widgets::group_icon_button(
                    ui,
                    Icon::Duplicate,
                    t("Duplicate selected runes"),
                    selected > 0,
                )
                .clicked()
                {
                    app.actions.push(Action::Duplicate);
                }
                if widgets::group_icon_button(ui, Icon::Plus, t("Add rune"), true).clicked() {
                    app.actions.push(Action::AddRune);
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Sidebar

fn sidebar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let active_master = doc.active_master;
    let width = ui.available_width();
    widgets::search_input(ui, &mut app.font_view.search, t("Search runes"), width);
    ui.add_space(theme::space::MD);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(content_width(ui.available_width()));
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            let total = font.runes.len();
            let all_active = app.font_view.category.is_none()
                && app.font_view.sub_category.is_none()
                && app.font_view.script.is_none()
                && app.font_view.status.is_none()
                && app.font_view.tag.is_none();
            section_header(ui, t("Categories"));
            if side_row(
                ui,
                "sidebar.all",
                t("All runes"),
                RowStyle {
                    active: all_active,
                    count: Some(total),
                    ..RowStyle::default()
                },
            )
            .0
            {
                let search = std::mem::take(&mut app.font_view.search);
                app.font_view.show_all();
                app.font_view.search = search;
            }

            for category in Category::ALL {
                let count = font.count_category(category);
                let key = format!("category.{}", category.key());
                let open = app.font_view.expanded.contains(&key);
                let active = app.font_view.category == Some(category)
                    && app.font_view.sub_category.is_none()
                    && app.font_view.script.is_none();
                let (clicked, chevron) = side_row(
                    ui,
                    &format!("sidebar.category.{}", category.key()),
                    category.plural(),
                    RowStyle {
                        icon: Some(category_icon(category)),
                        count: Some(count),
                        active,
                        expandable: Some(open),
                        ..RowStyle::default()
                    },
                );
                if chevron {
                    toggle_expanded(app, &key);
                }
                if clicked {
                    app.font_view.category = Some(category);
                    app.font_view.sub_category = None;
                    app.font_view.script = None;
                }
                if open {
                    let mut subcategories: Vec<(String, usize)> = Vec::new();
                    for rune in &font.runes {
                        if rune.category != category || rune.sub_category.is_empty() {
                            continue;
                        }
                        match subcategories
                            .iter_mut()
                            .find(|(name, _)| name == &rune.sub_category)
                        {
                            Some((_, count)) => *count += 1,
                            None => subcategories.push((rune.sub_category.clone(), 1)),
                        }
                    }
                    subcategories.sort_by_key(|(name, _)| sub_category_label(name).to_lowercase());
                    let has_subcategories = !subcategories.is_empty();
                    if has_subcategories {
                        subsection_header(ui, t("Subcategories"));
                    }
                    for (sub_category, count) in subcategories {
                        let active = app.font_view.category == Some(category)
                            && app.font_view.sub_category.as_deref() == Some(sub_category.as_str());
                        if side_row(
                            ui,
                            &format!("sidebar.category.{}.sub.{}", category.key(), sub_category),
                            &sub_category_label(&sub_category),
                            RowStyle {
                                indent: true,
                                count: Some(count),
                                active,
                                ..RowStyle::default()
                            },
                        )
                        .0
                        {
                            app.font_view.category = Some(category);
                            app.font_view.sub_category =
                                if active { None } else { Some(sub_category) };
                            // A language filter stays in place so the two axes
                            // intersect in either click order, as in Glyphs.
                        }
                    }

                    let mut scripts: Vec<(String, usize)> = font
                        .sorted_scripts()
                        .into_iter()
                        .map(|script| {
                            let count = font
                                .runes
                                .iter()
                                .filter(|r| r.script == script && r.category == category)
                                .count();
                            (script, count)
                        })
                        .filter(|(_, count)| *count > 0)
                        .collect();
                    scripts.sort_by(|a, b| a.0.cmp(&b.0));
                    if !scripts.is_empty() && has_subcategories {
                        subsection_header(ui, t("Languages"));
                    }
                    for (script, count) in scripts {
                        let active = app.font_view.category == Some(category)
                            && app.font_view.script.as_deref() == Some(script.as_str());
                        if side_row(
                            ui,
                            &format!("sidebar.category.{}.{}", category.key(), script),
                            &script_label(&script),
                            RowStyle {
                                indent: true,
                                count: Some(count),
                                active,
                                ..RowStyle::default()
                            },
                        )
                        .0
                        {
                            app.font_view.category = Some(category);
                            // The language intersects with an active
                            // subcategory instead of discarding it.
                            app.font_view.script = if active { None } else { Some(script) };
                        }
                    }
                }
            }

            ui.add_space(theme::space::LG);
            section_header(ui, t("Languages"));
            let mut scripts = font.sorted_scripts();
            scripts.sort_by_key(|script| script_label(script).to_lowercase());
            for script in scripts {
                let count = font.runes.iter().filter(|r| r.script == script).count();
                let key = format!("script.{script}");
                let open = app.font_view.expanded.contains(&key);
                let active = app.font_view.script.as_deref() == Some(script.as_str());
                let glyph = script_glyph(&script);
                let (clicked, chevron) = side_row(
                    ui,
                    &format!("sidebar.script.{script}"),
                    &script_label(&script),
                    RowStyle {
                        glyph: Some(glyph),
                        count: Some(count),
                        active,
                        expandable: Some(open),
                        ..RowStyle::default()
                    },
                );
                if chevron {
                    toggle_expanded(app, &key);
                }
                if clicked {
                    app.font_view.script = if active { None } else { Some(script.clone()) };
                }
                if open {
                    let mut categories: Vec<(Category, usize)> = Category::ALL
                        .iter()
                        .map(|category| {
                            (
                                *category,
                                font.runes
                                    .iter()
                                    .filter(|r| r.script == script && r.category == *category)
                                    .count(),
                            )
                        })
                        .filter(|(_, count)| *count > 0)
                        .collect();
                    categories.sort_by_key(|(category, _)| *category as usize);
                    for (category, count) in categories {
                        let active = app.font_view.script.as_deref() == Some(script.as_str())
                            && app.font_view.category == Some(category);
                        if side_row(
                            ui,
                            &format!("sidebar.script.{}.{}", script, category.key()),
                            category.plural(),
                            RowStyle {
                                indent: true,
                                count: Some(count),
                                active,
                                icon: Some(category_icon(category)),
                                ..RowStyle::default()
                            },
                        )
                        .0
                        {
                            let category_changed = app.font_view.category != Some(category);
                            app.font_view.script = if active { None } else { Some(script.clone()) };
                            app.font_view.category = Some(category);
                            if category_changed {
                                app.font_view.sub_category = None;
                            }
                        }
                    }
                }
            }

            let incompatible = incompatible_runes(&font);
            ui.add_space(theme::space::LG);
            section_header(ui, t("Status"));
            for status in Status::ALL {
                let count = font
                    .runes
                    .iter()
                    .filter(|rune| status.matches(rune, &incompatible))
                    .count();
                let active = app.font_view.status == Some(status);
                if count == 0 && !active {
                    continue;
                }
                let style = RowStyle {
                    icon: Some(status.icon()),
                    count: Some(count),
                    active,
                    ..RowStyle::default()
                };
                if side_row(
                    ui,
                    &format!("sidebar.status.{status:?}"),
                    status.label(),
                    style,
                )
                .0
                {
                    app.font_view.status = (!active).then_some(status);
                }
            }
            let tags = tags(&font);
            // A filter whose last rune lost the tag would hide everything.
            if app
                .font_view
                .tag
                .as_ref()
                .is_some_and(|tag| !tags.contains_key(tag.as_str()))
            {
                app.font_view.tag = None;
            }
            if !tags.is_empty() {
                ui.add_space(theme::space::LG);
                section_header(ui, t("Tags"));
            }
            for (tag, count) in tags {
                let active = app.font_view.tag.as_deref() == Some(tag);
                let style = RowStyle {
                    icon: Some(Icon::Tag),
                    count: Some(count),
                    active,
                    ..RowStyle::default()
                };
                if side_row(ui, &format!("sidebar.tag.{tag}"), tag, style).0 {
                    app.font_view.tag = (!active).then(|| tag.to_string());
                }
            }

            if !app.workspace_lite() {
                ui.add_space(theme::space::LG);
                section_header(ui, t("Masters"));
                for (index, master) in font.masters.iter().enumerate() {
                    let active = active_master == index;
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), theme::Theme::default().row_height),
                        Sense::click(),
                    );
                    crate::ui::hits::record(ui, format!("sidebar.master.{}", master.name), rect);
                    if active {
                        ui.painter()
                            .rect_filled(rect, Radius::MD, ink::accent_highlight());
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
                        Pos2::new(rect.left() + 22.0, rect.center().y),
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
            ui.add_space(theme::space::MD);
        });
}

fn toggle_expanded(app: &mut RunesApp, key: &str) {
    if let Some(index) = app.font_view.expanded.iter().position(|k| k == key) {
        app.font_view.expanded.remove(index);
    } else {
        app.font_view.expanded.push(key.to_string());
    }
}

fn subsection_header(ui: &mut Ui, label: &str) {
    ui.add_space(theme::space::XS);
    ui.horizontal(|ui| {
        ui.add_space(theme::space::XXXL + theme::space::XS);
        ui.label(
            egui::RichText::new(label)
                .font(theme::font_bold(theme::type_scale::MICRO))
                .color(ink::faint()),
        );
    });
    ui.add_space(theme::space::XXS);
}

fn section_header(ui: &mut Ui, label: &str) {
    ui.add_space(theme::space::MD);
    ui.label(
        egui::RichText::new(label)
            .font(theme::font_bold(theme::type_scale::CAPTION))
            .color(ink::section()),
    );
    ui.add_space(theme::space::XS);
}

fn category_icon(category: Category) -> Icon {
    match category {
        Category::Letter => Icon::CategoryLetter,
        Category::Number => Icon::CategoryFigures,
        Category::Separator => Icon::CategorySeparator,
        Category::Punctuation => Icon::CategoryPunctuation,
        Category::Symbol => Icon::CategorySymbol,
        Category::Mark => Icon::CategoryMark,
        Category::Other => Icon::Dot,
    }
}

/// A small representative character for the script, matching the way font
/// editors label writing systems with one of their own letters.
fn script_glyph(script: &str) -> char {
    match script {
        "Latin" => 'A',
        "Greek" => 'Ω',
        "Cyrillic" => 'Я',
        "Common" => '¶',
        _ => script.chars().next().unwrap_or('•'),
    }
}

#[derive(Default, Clone, Copy)]
struct RowStyle {
    active: bool,
    indent: bool,
    icon: Option<Icon>,
    glyph: Option<char>,
    count: Option<usize>,
    expandable: Option<bool>,
}

/// Draws one sidebar row. Returns `(row clicked, chevron clicked)`.
fn side_row(ui: &mut Ui, hit: &str, label: &str, style: RowStyle) -> (bool, bool) {
    let height = theme::Theme::default().row_height;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    crate::ui::hits::record(ui, hit, rect);
    let fill = if style.active {
        ink::accent_highlight()
    } else if response.has_focus() {
        surface::selected()
    } else if response.hovered() {
        surface::hover()
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Radius::SM, fill);
    }
    let foreground = if style.active {
        ink::on_accent()
    } else if response.has_focus() || response.hovered() {
        ink::text_strong()
    } else {
        ink::muted()
    };

    let mut chevron_clicked = false;
    if let Some(open) = style.expandable {
        let chevron_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 10.0, rect.center().y),
            Vec2::splat(18.0),
        );
        let chevron = ui.interact(
            chevron_rect,
            egui::Id::new(("sidebar-expand", hit)),
            Sense::click(),
        );
        crate::ui::hits::record(ui, &format!("{hit}.expand"), chevron_rect);
        icons::paint(
            ui.painter(),
            chevron_rect.shrink(4.0),
            if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            },
            if style.active {
                ink::on_accent()
            } else if chevron.hovered() {
                ink::text_strong()
            } else {
                ink::faint()
            },
            1.5,
        );
        chevron_clicked = chevron.clicked();
    }

    let base = if style.indent {
        rect.left() + 36.0
    } else {
        rect.left() + 22.0
    };
    let mut text_x = base;
    if let Some(icon) = style.icon {
        // Category marks carry the row, so they are drawn one step larger and
        // heavier than a decorative icon.
        icons::paint(
            ui.painter(),
            Rect::from_center_size(Pos2::new(base + 8.0, rect.center().y), Vec2::splat(16.0)),
            icon,
            foreground,
            2.0,
        );
        text_x = base + 21.0;
    } else if let Some(glyph) = style.glyph {
        ui.painter().text(
            Pos2::new(base + 7.0, rect.center().y),
            Align2::CENTER_CENTER,
            glyph.to_string(),
            theme::font_bold(theme::type_scale::SMALL),
            foreground,
        );
        text_x = base + 19.0;
    }

    let count_space = if style.count.is_some() { 34.0 } else { 0.0 };
    let available = (rect.right() - theme::space::MD - count_space - text_x).max(10.0);
    let font = if style.indent {
        theme::font_medium(theme::type_scale::LABEL)
    } else {
        theme::font_bold(theme::type_scale::BODY)
    };
    let galley = ui
        .painter()
        .layout(label.to_string(), font, foreground, available);
    ui.painter().galley(
        Pos2::new(text_x, rect.center().y - galley.size().y * 0.5),
        galley,
        foreground,
    );

    if let Some(count) = style.count.filter(|_| !style.active) {
        let text = count.to_string();
        let galley = ui.painter().layout_no_wrap(
            text,
            theme::font(theme::type_scale::MICRO),
            if style.active {
                ink::on_accent()
            } else {
                ink::faint()
            },
        );
        let width = (galley.size().x + 14.0).max(22.0);
        let capsule = Rect::from_center_size(
            Pos2::new(
                rect.right() - theme::space::MD - width * 0.5,
                rect.center().y,
            ),
            Vec2::new(width, 16.0),
        );
        ui.painter().rect_filled(
            capsule,
            Radius::FULL,
            if style.active {
                surface::overlay(34)
            } else {
                surface::field()
            },
        );
        ui.painter().galley(
            Pos2::new(
                capsule.center().x - galley.size().x * 0.5,
                capsule.center().y - galley.size().y * 0.5,
            ),
            galley,
            if style.active {
                ink::on_accent()
            } else {
                ink::faint()
            },
        );
    }

    let row_clicked = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    (row_clicked, chevron_clicked)
}

// ---------------------------------------------------------------------------
// Filtering

/// Title of the current grid filter, e.g. `Letter, Latin` or
/// `Marks · Spacing, Latin`.
pub fn filter_title(
    category: Option<Category>,
    sub_category: Option<&str>,
    script: Option<&str>,
) -> String {
    match (category, sub_category, script) {
        (Some(category), Some(sub_category), Some(script)) => format!(
            "{} · {}, {}",
            category.plural(),
            sub_category_label(sub_category),
            script_label(script)
        ),
        (Some(category), Some(sub_category), None) => format!(
            "{} · {}",
            category.plural(),
            sub_category_label(sub_category)
        ),
        (Some(category), None, Some(script)) => {
            format!("{}, {}", category.plural(), script_label(script))
        }
        (Some(category), None, None) => category.plural().to_string(),
        (None, Some(sub_category), Some(script)) => {
            format!(
                "{}, {}",
                sub_category_label(sub_category),
                script_label(script)
            )
        }
        (None, Some(sub_category), None) => sub_category_label(sub_category),
        (None, None, Some(script)) => script_label(script),
        (None, None, None) => t("All runes").to_string(),
    }
}

/// The character drawn in an empty cell as a ghost preview.
pub fn ghost_char(name: &str, unicode: Option<u32>) -> Option<char> {
    unicode
        .and_then(char::from_u32)
        .or_else(|| name.chars().find(|c| !c.is_whitespace()))
}

/// Whether a rune is an emoji and its ghost uses the Noto Emoji face.
pub fn is_emoji_rune(rune: &Rune) -> bool {
    rune.sub_category == crate::glyphsets::EMOJI
        || rune.unicode.is_some_and(crate::glyphsets::is_emoji)
}

/// The face for a ghost letter: Noto Emoji for emoji runes, the interface
/// face for everything else. Emoji newer than the bundled face get no ghost
/// instead of a replacement box.
pub(crate) fn ghost_font(ui: &Ui, rune: &Rune, ghost: char, size: f32) -> Option<egui::FontId> {
    if !is_emoji_rune(rune) {
        return Some(theme::font(size));
    }
    let font = theme::font_emoji(size);
    ui.fonts(|fonts| fonts.has_glyph(&font, ghost))
        .then_some(font)
}

/// Filtered and ordered rune ids for the current view.
/// How far a rune is, for the filter in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Drawn,
    NotDrawn,
    Incompatible,
    NotExported,
    Uppercase,
    Lowercase,
}

impl Status {
    pub const ALL: [Status; 6] = [
        Status::Drawn,
        Status::NotDrawn,
        Status::Incompatible,
        Status::NotExported,
        Status::Uppercase,
        Status::Lowercase,
    ];

    fn label(self) -> &'static str {
        match self {
            Status::Drawn => t("Drawn"),
            Status::NotDrawn => t("Not drawn"),
            Status::Incompatible => t("Masters do not fit"),
            Status::NotExported => t("Not exported"),
            Status::Uppercase => t("Uppercase"),
            Status::Lowercase => t("Lowercase"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Status::Drawn => Icon::Check,
            Status::NotDrawn => Icon::Dot,
            Status::Incompatible => Icon::Warning,
            Status::NotExported => Icon::EyeOff,
            Status::Uppercase => Icon::CategoryUppercase,
            Status::Lowercase => Icon::CategoryLowercase,
        }
    }

    fn matches(self, rune: &Rune, incompatible: &HashSet<u64>) -> bool {
        let drawn = || {
            let mut layers = rune.layers.iter();
            layers.any(|layer| layer.kind == LayerKind::Master && !layer.shapes.is_empty())
        };
        let mut character = rune.codepoints().filter_map(char::from_u32);
        match self {
            Status::Drawn => drawn(),
            // A space is finished without a drawing.
            Status::NotDrawn => !drawn() && rune.category != Category::Separator,
            Status::Incompatible => incompatible.contains(&rune.id),
            Status::NotExported => !rune.export,
            Status::Uppercase => character.any(char::is_uppercase),
            Status::Lowercase => character.any(char::is_lowercase),
        }
    }
}

fn incompatible_runes(font: &Font) -> HashSet<u64> {
    if font.masters.len() < 2 {
        return HashSet::new();
    }
    font.compatibility_issues()
        .into_iter()
        .map(|(rune, _)| rune)
        .collect()
}

/// Tags in use, with the number of runes that carry them.
fn tags(font: &Font) -> BTreeMap<&str, usize> {
    let mut tags = BTreeMap::new();
    for tag in font.runes.iter().flat_map(|rune| &rune.tags) {
        *tags.entry(tag.as_str()).or_insert(0) += 1;
    }
    tags
}

pub fn visible_runes(font: &Font, view: &FontViewState) -> Vec<u64> {
    let incompatible = match view.status {
        Some(Status::Incompatible) => incompatible_runes(font),
        _ => HashSet::new(),
    };
    let query = view.search.trim().to_lowercase();
    // A single character finds the rune that shows it.
    let character = {
        let mut characters = view.search.trim().chars();
        characters.next().filter(|_| characters.next().is_none())
    };
    font.runes
        .iter()
        .filter(|rune| {
            if let Some(category) = view.category {
                if rune.category != category {
                    return false;
                }
            }
            if let Some(sub_category) = &view.sub_category {
                if &rune.sub_category != sub_category {
                    return false;
                }
            }
            if let Some(script) = &view.script {
                if &rune.script != script {
                    return false;
                }
            }
            if view
                .status
                .is_some_and(|status| !status.matches(rune, &incompatible))
            {
                return false;
            }
            if view
                .tag
                .as_ref()
                .is_some_and(|tag| !rune.tags.contains(tag))
            {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            if character
                .is_some_and(|character| rune.codepoints().any(|code| code == character as u32))
            {
                return true;
            }
            if let Some(rest) = query.strip_prefix('u') {
                if let Some(hex) = rest.strip_prefix('+') {
                    if let Ok(cp) = u32::from_str_radix(hex, 16) {
                        return rune.codepoints().any(|code| code == cp);
                    }
                }
            }
            let hex = query.trim_start_matches("0x");
            rune.name.to_lowercase().contains(&query)
                // The readable name the grid shows finds the rune, too.
                || crate::i18n::rune_label(&rune.name).to_lowercase().contains(&query)
                || rune.codepoints().any(|code| format!("{code:04x}").contains(hex))
                || rune.tags.iter().any(|t| t.to_lowercase().contains(&query))
                || rune.alt_names.iter().any(|name| name.to_lowercase().contains(&query))
        })
        .map(|r| r.id)
        .collect()
}

// ---------------------------------------------------------------------------
// Grid

fn grid(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let master = doc.active_master;
    let visible = visible_runes(&font, &app.font_view);
    let runes: HashMap<u64, &Rune> = font.runes.iter().map(|rune| (rune.id, rune)).collect();
    let selected = app.font_view.selection_set();

    ui.horizontal(|ui| {
        let title_icon = app
            .font_view
            .category
            .map(category_icon)
            .unwrap_or(Icon::Grid);
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        icons::paint(ui.painter(), icon_rect, title_icon, ink::icon_muted(), 1.5);
        ui.add_space(theme::space::XS);
        ui.label(
            egui::RichText::new(filter_title(
                app.font_view.category,
                app.font_view.sub_category.as_deref(),
                app.font_view.script.as_deref(),
            ))
            .font(theme::font_bold(theme::type_scale::HEADING))
            .color(ink::text_strong()),
        );
        ui.add_space(theme::space::SM);
        ui.label(
            egui::RichText::new(visible.len().to_string())
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
    });
    ui.add_space(theme::space::MD);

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
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(content_width(ui.available_width()) - 6.0);
            // Group by script when unfiltered to keep the overview readable.
            let mut groups: Vec<(String, Vec<u64>)> = Vec::new();
            for id in &visible {
                let Some(rune) = runes.get(id) else {
                    continue;
                };
                let label = if app.font_view.script.is_some() || rune.script.is_empty() {
                    String::new()
                } else {
                    script_label(&rune.script)
                };
                match groups.last_mut() {
                    Some((name, ids)) if *name == label => ids.push(*id),
                    _ => groups.push((label, vec![*id])),
                }
            }

            let mut clicked_cell: Option<(u64, bool)> = None;
            let multi = app.font_view.selected.len() > 1;
            for (group_label, ids) in groups {
                if !group_label.is_empty() {
                    ui.add_space(theme::space::XL);
                    ui.horizontal(|ui| {
                        // The script mark is a real character, not an icon: it
                        // names the writing system more directly than a symbol.
                        let script = ids.first().and_then(|id| runes.get(id));
                        let mark = script_glyph(script.map_or("", |rune| &rune.script));
                        let (mark_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                        ui.painter()
                            .rect_filled(mark_rect, Radius::SM, surface::field());
                        ui.painter().text(
                            mark_rect.center(),
                            Align2::CENTER_CENTER,
                            mark,
                            theme::font_medium(theme::type_scale::CAPTION),
                            ink::muted(),
                        );
                        ui.add_space(theme::space::XS);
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
                    ui.add_space(theme::space::SM);
                }
                let columns = ((ui.available_width() + gap) / (cell + gap))
                    .floor()
                    .max(1.0) as usize;
                // Every group needs its own id: repeated script labels (for
                // example several runs of shared glyphs) would otherwise share
                // layout state and overlap their cells.
                let grid_id = ids.first().copied().unwrap_or(0);
                egui::Grid::new(("rune_grid", grid_id))
                    .num_columns(columns)
                    .spacing(Vec2::new(gap, gap))
                    .show(ui, |ui| {
                        for (index, id) in ids.iter().enumerate() {
                            if index > 0 && index % columns == 0 {
                                ui.end_row();
                            }
                            let Some(rune) = runes.get(id) else {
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
                                app.workspace_lite(),
                            );
                            if app.font_view.scroll_to == Some(*id) {
                                app.font_view.scroll_to = None;
                                response.scroll_to_me(Some(Align::Center));
                            }
                            if response.double_clicked() {
                                clicked_cell = Some((*id, true));
                            } else if response.clicked() {
                                clicked_cell = Some((*id, false));
                            }
                        }
                    });
            }

            if let Some((id, double)) = clicked_cell {
                if double {
                    app.open_in_editor(id);
                    return;
                }
                let modifiers = ui.input(|i| i.modifiers);
                app.font_view.click(id, modifiers, &visible);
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
    lite: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("rune.{}", rune.name), rect);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered();
    let has_shapes = rune
        .master_layer(master)
        .map(|l| !l.shapes.is_empty())
        .unwrap_or(false);
    let fill = if selected && multi {
        ink::multi_select()
    } else if selected {
        ink::accent_highlight()
    } else if response.has_focus() || hovered {
        surface::grid_tile_hover()
    } else {
        surface::grid_tile()
    };
    ui.painter().rect_filled(rect, Radius::MD, fill);

    let on_fill = if selected && multi {
        ink::text_strong()
    } else if selected {
        ink::on_accent()
    } else {
        ink::text_strong()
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
        Pos2::new(
            rect.left() + theme::space::XS,
            rect.top() + theme::space::MD,
        ),
        Pos2::new(
            rect.right() - theme::space::XS,
            rect.bottom() - theme::space::XXL,
        ),
    );
    if has_shapes {
        let view = render::rune_transform(font, rune, master, glyph_area, 3.0);
        if lite {
            render::draw_rune_master(ui.painter(), font, rune, master, &view, on_fill);
        } else {
            render::draw_rune(ui.painter(), font, rune, master, &view, on_fill);
        }
    } else if let Some((ghost, font)) = ghost_char(&rune.name, rune.unicode).and_then(|ghost| {
        let ghost_size = (size.y * 0.42).clamp(14.0, 42.0);
        ghost_font(ui, rune, ghost, ghost_size).map(|font| (ghost, font))
    }) {
        // Undrawn runes show the letter from the bundled sans-serif UI face,
        // emoji from Noto Emoji, very light, so the grid still reads as an
        // alphabet.
        ui.painter().text(
            glyph_area.center() + Vec2::new(0.0, 2.0),
            Align2::CENTER_CENTER,
            ghost.to_string(),
            font,
            if selected {
                surface::overlay(120)
            } else {
                ink::grid_ghost()
            },
        );
    }

    // Long names, such as most emoji, end in an ellipsis inside the tile
    // instead of running into the neighbours; the tooltip shows them whole.
    // A German or Dutch interface shows readable names such as "a Trema";
    // the tooltip keeps the real glyph name.
    let label = crate::i18n::rune_label(&rune.name);
    let name = name_galley(
        ui,
        &label,
        rect.width() - 2.0 * theme::space::XS,
        if selected { on_fill } else { ink::muted() },
    );
    ui.painter().galley(
        Pos2::new(rect.center().x, rect.bottom() - theme::space::MD) - name.size() * 0.5,
        name,
        ink::muted(),
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            if label != rune.name {
                ui.label(widgets::tooltip_text(&label));
            }
            ui.label(widgets::tooltip_text(&format!(
                "{} · {}",
                rune.name,
                rune.unicode_string()
            )));
            if !has_shapes {
                ui.label(
                    egui::RichText::new(t("Draw a rune to fill this cell"))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::muted()),
                );
            }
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

/// A rune name on one line, cut with an ellipsis where it would be wider
/// than `width`.
fn name_galley(ui: &Ui, name: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    truncated_galley(
        ui,
        name,
        theme::font_medium(theme::type_scale::CAPTION),
        width,
        color,
    )
}

/// One line of text in `font`, cut with an ellipsis beyond `width`.
fn truncated_galley(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    width: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.fonts(|fonts| fonts.layout_job(job))
}

// ---------------------------------------------------------------------------
// List view

fn list(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let master = doc.active_master;
    let visible = visible_runes(&font, &app.font_view);
    let runes: HashMap<u64, &Rune> = font.runes.iter().map(|rune| (rune.id, rune)).collect();
    let selected = app.font_view.selection_set();

    let (header, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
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

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(content_width(ui.available_width()));
            let multi = app.font_view.selected.len() > 1;
            for &id in &visible {
                let Some(rune) = runes.get(&id) else {
                    continue;
                };
                let is_selected = selected.contains(&id);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                crate::ui::hits::record(ui, format!("row.{}", rune.name), rect);
                if app.font_view.scroll_to == Some(id) {
                    app.font_view.scroll_to = None;
                    response.scroll_to_me(Some(Align::Center));
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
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
                            ink::accent_highlight()
                        },
                    );
                } else if response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, Radius::MD, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::MD, surface::hover());
                }
                let glyph_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(22.0),
                );
                if rune
                    .master_layer(master)
                    .map(|l| l.shapes.is_empty())
                    .unwrap_or(true)
                {
                    let ghost = ghost_char(&rune.name, rune.unicode).and_then(|ghost| {
                        ghost_font(ui, rune, ghost, 14.0).map(|font| (ghost, font))
                    });
                    if let Some((ghost, font)) = ghost {
                        ui.painter().text(
                            glyph_rect.center(),
                            Align2::CENTER_CENTER,
                            ghost.to_string(),
                            font,
                            if is_selected {
                                muted
                            } else {
                                ink::grid_ghost()
                            },
                        );
                    }
                } else {
                    let view = render::rune_transform(&font, rune, master, glyph_rect, 1.0);
                    if app.workspace_lite() {
                        render::draw_rune_master(ui.painter(), &font, rune, master, &view, muted);
                    } else {
                        render::draw_rune(ui.painter(), &font, rune, master, &view, muted);
                    }
                }
                // The readable name in German or Dutch; the real one shows
                // on hover. Long names end before the Unicode column.
                let label = crate::i18n::rune_label(&rune.name);
                let name = truncated_galley(
                    ui,
                    &label,
                    theme::font_medium(theme::type_scale::LABEL),
                    rect.width() * 0.34,
                    if is_selected { muted } else { ink::text() },
                );
                let painter = ui.painter();
                painter.galley(
                    Pos2::new(
                        rect.left() + rect.width() * 0.10,
                        rect.center().y - name.size().y * 0.5,
                    ),
                    name,
                    ink::text(),
                );
                let response = if label != rune.name {
                    response.on_hover_text(rune.name.as_str())
                } else {
                    response
                };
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

                // The second click of a double click counts as a click, too.
                if response.double_clicked() {
                    app.open_in_editor(id);
                    return;
                }
                if response.clicked() {
                    let modifiers = ui.input(|i| i.modifiers);
                    app.font_view.click(id, modifiers, &visible);
                }
            }
        });
}

// ---------------------------------------------------------------------------
// Footer

fn status_bar(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = &app.doc else { return };
    let total = doc.font.runes.len();
    let visible = visible_runes(&doc.font, &app.font_view).len();
    let dirty = doc.dirty;
    let selected = app.font_view.selected.len();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        if widgets::icon_button(ui, Icon::Minus, 22.0, t("Zoom out")).clicked() {
            app.font_view.zoom = (app.font_view.zoom / 1.15).max(0.7);
        }
        if widgets::icon_button(ui, Icon::Plus, 22.0, t("Zoom in")).clicked() {
            app.font_view.zoom = (app.font_view.zoom * 1.15).min(1.7);
        }
        ui.add_space(theme::space::SM);
        ui.label(
            egui::RichText::new(tr!("{} selected", selected))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(if selected > 0 {
                    ink::text_strong()
                } else {
                    ink::muted()
                }),
        );
        ui.label(
            egui::RichText::new("·")
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        ui.label(
            egui::RichText::new(tr!("{} of {} glyphs", visible, total))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            zoom_slider(ui, &mut app.font_view.zoom);
            ui.add_space(theme::space::LG);
            let modified = if dirty {
                t("Unsaved changes")
            } else {
                t("All changes saved")
            };
            let saved = ui.label(
                egui::RichText::new(modified)
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(if dirty {
                        ink::accent_ink()
                    } else {
                        ink::faint()
                    }),
            );
            icons::paint(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(saved.rect.left() - 10.0, saved.rect.center().y),
                    Vec2::splat(10.0),
                ),
                if dirty { Icon::Dot } else { Icon::Check },
                if dirty {
                    ink::accent()
                } else {
                    ink::icon_muted()
                },
                1.5,
            );
        });
    });
}

/// Compact glyph-grid zoom slider: a hairline track and a small knob, without
/// the large recessed field of egui's default slider.
fn zoom_slider(ui: &mut Ui, zoom: &mut f32) {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(112.0, 20.0), Sense::click_and_drag());
    crate::ui::hits::record(ui, "fontview.zoom_slider", rect);
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 12.0, 3.0));
    ui.painter()
        .rect_filled(track, Radius::FULL, surface::field());
    let t = ((*zoom - 0.7) / 1.0).clamp(0.0, 1.0);
    let knob = Pos2::new(track.left() + track.width() * t, track.center().y);
    ui.painter().rect_filled(
        Rect::from_min_max(track.min, Pos2::new(knob.x, track.bottom())),
        Radius::FULL,
        ink::accent_dark(),
    );
    ui.painter().circle_filled(knob, 6.5, Color32::WHITE);
    ui.painter().circle_stroke(
        knob,
        6.5,
        Stroke::new(
            1.0_f32,
            if response.hovered() {
                ink::text()
            } else {
                surface::border()
            },
        ),
    );
    if let Some(pos) = response.interact_pointer_pos() {
        if response.clicked() || response.dragged() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            *zoom = 0.7 + t;
            response.mark_changed();
        }
    }
}

#[allow(dead_code)]
fn corner_radius(value: f32) -> CornerRadius {
    CornerRadius::same(value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_titles_name_both_axes() {
        assert_eq!(
            filter_title(Some(Category::Letter), None, Some("Latin")),
            format!("{}, {}", Category::Letter.plural(), script_label("Latin"))
        );
        assert_eq!(
            filter_title(Some(Category::Number), None, None),
            Category::Number.plural()
        );
        assert_eq!(filter_title(None, None, None), t("All runes"));
    }

    #[test]
    fn filter_titles_name_subcategories_and_scripts() {
        assert_eq!(
            filter_title(Some(Category::Mark), Some("Spacing"), None),
            format!(
                "{} · {}",
                Category::Mark.plural(),
                sub_category_label("Spacing")
            )
        );
        assert_eq!(
            filter_title(Some(Category::Mark), Some("Spacing"), Some("Latin")),
            format!(
                "{} · {}, {}",
                Category::Mark.plural(),
                sub_category_label("Spacing"),
                script_label("Latin")
            )
        );
    }

    #[test]
    fn visible_runes_filter_by_subcategory_and_script() {
        use crate::glyphsets::apply_sets;

        let mut font = Font::new("Subsets");
        apply_sets(
            &mut font,
            &[
                "combining".to_string(),
                "spacing-mod".to_string(),
                "latin-ext-c".to_string(),
            ],
        );
        assert_eq!(font.runes.len(), 112 + 80 + 32);

        let mut view = FontViewState::default();
        view.category = Some(Category::Mark);
        view.sub_category = Some("Spacing".to_string());
        let visible = visible_runes(&font, &view);
        let expected: Vec<u64> = font
            .runes
            .iter()
            .filter(|rune| rune.category == Category::Mark && rune.sub_category == "Spacing")
            .map(|rune| rune.id)
            .collect();
        assert_eq!(visible, expected);
        assert_eq!(
            font.rune_by_name("circumflex")
                .map(|rune| visible.contains(&rune.id)),
            Some(true)
        );

        view.sub_category = Some("Modifier".to_string());
        view.script = Some("Latin".to_string());
        let visible = visible_runes(&font, &view);
        let expected: Vec<u64> = font
            .runes
            .iter()
            .filter(|rune| {
                rune.category == Category::Mark
                    && rune.sub_category == "Modifier"
                    && rune.script == "Latin"
            })
            .map(|rune| rune.id)
            .collect();
        assert_eq!(visible, expected);
        assert_eq!(
            font.rune_by_name("Vmod")
                .map(|rune| visible.contains(&rune.id)),
            Some(true)
        );
    }

    #[test]
    fn ghost_glyphs_prefer_the_encoded_character() {
        assert_eq!(ghost_char("A", Some(0x41)), Some('A'));
        assert_eq!(ghost_char("Omega", Some(0x03A9)), Some('Ω'));
        assert_eq!(ghost_char("A.sc", None), Some('A'));
        assert_eq!(ghost_char("", None), None);
    }

    #[test]
    fn scrolling_content_keeps_clear_of_the_bar() {
        assert_eq!(content_width(248.0), 248.0 - SCROLLBAR_RESERVE);
        assert_eq!(content_width(40.0), 80.0);
    }

    #[test]
    fn every_script_has_a_distinct_real_letter_mark() {
        let scripts = [
            "Latin",
            "Greek",
            "Cyrillic",
            "Common",
            "Gothic",
            "Black Letter",
        ];
        let marks: Vec<char> = scripts.iter().map(|script| script_glyph(script)).collect();
        assert!(marks.iter().all(|mark| *mark != '•'));
        let unique: std::collections::HashSet<char> = marks.iter().copied().collect();
        assert_eq!(unique.len(), scripts.len());
        assert_eq!(script_glyph("Greek"), 'Ω');
    }

    #[test]
    fn every_category_uses_a_distinct_row_icon() {
        let mut icons = std::collections::HashSet::new();
        for category in Category::ALL {
            icons.insert(category_icon(category).name());
        }
        assert_eq!(icons.len(), Category::ALL.len());
        assert_ne!(category_icon(Category::Letter), Icon::Text);
    }

    #[test]
    fn uppercase_and_lowercase_filters_have_their_own_icons() {
        assert_eq!(Status::Uppercase.icon(), Icon::CategoryUppercase);
        assert_eq!(Status::Lowercase.icon(), Icon::CategoryLowercase);
        assert_ne!(
            Status::Uppercase.icon().glyph(),
            Status::Lowercase.icon().glyph()
        );
    }

    #[test]
    fn search_finds_runes_by_their_readable_name() {
        use crate::glyphsets::apply_sets;
        use crate::i18n::{rune_label, set_lang, set_localized_rune_names, Lang};

        let mut font = Font::new("Names");
        apply_sets(
            &mut font,
            &["basic-latin".to_string(), "latin-1".to_string()],
        );
        let id = |name: &str| font.rune_by_name(name).unwrap().id;
        let mut view = FontViewState::default();
        let search = |view: &mut FontViewState, query: &str| {
            view.search = query.to_string();
            visible_runes(&font, view)
        };

        set_lang(Lang::De);
        assert_eq!(rune_label("adieresis"), "a Trema");
        assert!(search(&mut view, "a trema").contains(&id("adieresis")));
        assert!(search(&mut view, "Eszett").contains(&id("germandbls")));
        // The real name still finds it.
        assert!(search(&mut view, "adieresis").contains(&id("adieresis")));

        set_lang(Lang::Nl);
        assert_eq!(rune_label("comma"), "komma");
        assert!(search(&mut view, "ringel-s").contains(&id("germandbls")));

        // Production names only, when the preference says so.
        set_localized_rune_names(false);
        assert_eq!(rune_label("comma"), "comma");
        assert!(!search(&mut view, "ringel-s").contains(&id("germandbls")));
        set_localized_rune_names(true);

        set_lang(Lang::En);
        assert_eq!(rune_label("adieresis"), "adieresis");
        set_lang(Lang::De);
    }

    #[test]
    fn long_rune_names_end_inside_their_tile() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let long = name_galley(ui, "leftArrowCurvingRight", 60.0, Color32::BLACK);
                assert!(long.size().x <= 60.0, "{}", long.size().x);
                let last = long.rows[0].glyphs.last().map(|glyph| glyph.chr);
                assert_eq!(last, Some('…'));
                let short = name_galley(ui, "A", 60.0, Color32::BLACK);
                assert_eq!(short.rows[0].glyphs.len(), 1);
            });
        });
    }
}
