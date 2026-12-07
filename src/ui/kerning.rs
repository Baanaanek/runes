//! Kerning window. "Pairs" shows a large preview of one pair, a glyph picker
//! for both sides, the value with its exceptions and the list of entries.
//! "Groups" arranges glyphs visually: every kerning group of one side is a
//! card of glyph tiles, and glyphs are dragged from the shelf into groups.

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Layout, Margin, Modifiers, Pos2, Rect, ScrollArea, Sense,
    Shape, Stroke, Ui, Vec2,
};

use crate::app::{Action, GroupSide, KerningTab, PairSlot, RunesApp};
use crate::composites::{self, Recipe};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{Category, Font, KerningPair, Rune, Shape as OutlineShape};
use crate::render::{self, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::hits;
use crate::ui::widgets;

/// Glyph tiles of the group view and its shelf.
const TILE: Vec2 = Vec2::new(72.0, 80.0);
/// Glyph tiles of the pair picker.
const PICK_TILE: Vec2 = Vec2::new(60.0, 68.0);
const GAP: f32 = 6.0;
/// Three shelf tiles side by side, with room for the scroll bar.
const SHELF_WIDTH: f32 = 3.0 * 72.0 + 2.0 * GAP + 2.0 * theme::space::LG + 14.0;

/// Where dragged glyphs can be dropped in the group view.
#[derive(Clone, Debug, PartialEq)]
enum DropTarget {
    Group(String),
    NewGroup,
    Shelf,
}

type Targets = Vec<(Rect, DropTarget)>;

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    let metrics = theme::Theme::default();
    app.ensure_kerning_selection();
    let lite = app.workspace_lite();
    if lite {
        app.kerning.tab = KerningTab::Pairs;
    }
    let Some(doc) = &app.doc else { return };
    let title = doc.font.family_name.clone();
    let master = doc.font.master_at(doc.active_master).name.clone();
    let subtitle = if lite {
        t("Runes Lite").to_string()
    } else {
        master
    };

    egui::TopBottomPanel::top("kern_toolbar")
        .exact_height(metrics.kerning_toolbar)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::MD as i8,
                )),
        )
        .show_inside(ui, |ui| toolbar(app, ui, &title, &subtitle));

    egui::TopBottomPanel::bottom("kern_status")
        .exact_height(metrics.statusbar_height)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::XS as i8,
                )),
        )
        .show_inside(ui, |ui| status_bar(app, ui));

    let font = app
        .doc
        .as_ref()
        .map(|doc| doc.font.clone())
        .unwrap_or_default();
    let master = app.doc.as_ref().map(|doc| doc.active_master).unwrap_or(0);

    if app.kerning.tab == KerningTab::Groups {
        let mut targets = Targets::new();
        egui::SidePanel::right("kern_shelf")
            .exact_width(SHELF_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(
                        theme::space::LG as i8,
                        theme::space::LG as i8,
                    )),
            )
            .show_inside(ui, |ui| shelf(app, ui, &font, master, &mut targets));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(surface::paper())
                    .inner_margin(Margin::symmetric(
                        theme::space::XL as i8,
                        theme::space::LG as i8,
                    )),
            )
            .show_inside(ui, |ui| groups_view(app, ui, &font, master, &mut targets));
        drag_ghost(app, ui.ctx(), &font, master);
        finish_drag(app, ui.ctx(), &font, &targets);
        return;
    }
    app.kerning.dragging.clear();

    egui::SidePanel::left("kern_pairs")
        .exact_width(metrics.kerning_pairs)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(surface::panel())
                .inner_margin(Margin::symmetric(
                    theme::space::LG as i8,
                    theme::space::LG as i8,
                )),
        )
        .show_inside(ui, |ui| pairs_panel(app, ui));

    egui::SidePanel::right("kern_controls")
        .exact_width(metrics.kerning_controls)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(surface::panel())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::LG as i8,
                )),
        )
        .show_inside(ui, |ui| controls(app, ui));

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::LG as i8,
                )),
        )
        .show_inside(ui, |ui| pairs_center(app, ui, &font, master));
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
        if !app.workspace_lite() {
            ui.add_space(theme::space::XXL);
            let tab = app.kerning.tab;
            if let Some(index) = segment(
                ui,
                &[
                    (t("Pairs"), "kerning.tab.pairs", tab == KerningTab::Pairs),
                    (t("Groups"), "kerning.tab.groups", tab == KerningTab::Groups),
                ],
            ) {
                app.kerning.tab = if index == 0 {
                    KerningTab::Pairs
                } else {
                    KerningTab::Groups
                };
                app.kerning.dragging.clear();
            }
        }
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

/// A capsule of text segments; returns the clicked one.
pub(crate) fn segment(ui: &mut Ui, options: &[(&str, &str, bool)]) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::new()
        .fill(surface::panel())
        .stroke(Stroke::new(1.0_f32, surface::border_soft()))
        .corner_radius(Radius::FULL)
        .inner_margin(Margin::same(theme::space::XXS as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (index, (label, hit, chosen)) in options.iter().enumerate() {
                    let font = theme::font_medium(theme::type_scale::LABEL);
                    let galley =
                        ui.painter()
                            .layout_no_wrap(label.to_string(), font.clone(), ink::text());
                    let size = galley.size() + Vec2::new(22.0, 10.0);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                    hits::record(ui, *hit, rect);
                    let (fill, color) = if *chosen {
                        (ink::accent_soft(), ink::accent_ink())
                    } else if response.has_focus() {
                        (surface::selected(), ink::text_strong())
                    } else if response.hovered() {
                        (surface::hover(), ink::text())
                    } else {
                        (Color32::TRANSPARENT, ink::muted())
                    };
                    ui.painter().rect_filled(rect, Radius::FULL, fill);
                    ui.painter()
                        .text(rect.center(), Align2::CENTER_CENTER, *label, font, color);
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

pub(crate) fn caption(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
    )
}

// ---------------------------------------------------------------------------
// Status line

/// The rule that sets the kerning of a glyph pair, in words.
fn rule_text(font: &Font, left: &Rune, right: &Rune) -> String {
    let rule = match font.kerning_entry_for(&left.name, &right.name) {
        Some(entry) if entry.is_group() => format!(
            "{} {} · {}",
            t("Group pair"),
            pair_label(entry),
            value_label(entry.value)
        ),
        Some(entry) => format!("{} · {}", t("Exception"), value_label(entry.value)),
        None => {
            let value = font.kerning_value(&left.name, &right.name);
            if value == 0.0 {
                t("No entry").to_string()
            } else {
                format!("{} · {}", t("Default kerning"), value_label(value))
            }
        }
    };
    format!("{} {} · {}", left.name, right.name, rule)
}

fn status_bar(app: &RunesApp, ui: &mut Ui) {
    let Some(font) = app.doc.as_ref().map(|doc| &doc.font) else {
        return;
    };
    let summary = if app.workspace_lite() {
        let pairs = font.kerning.iter().filter(|pair| !pair.is_group()).count();
        tr!("{} Kerning pairs", pairs)
    } else {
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
        format!(
            "{} {} · {groups} {group_label} · {exceptions} {exception_label}",
            font.kerning.len(),
            t("Kerning pairs"),
        )
    };
    let rune = |id: Option<u64>| id.and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    let hint = if app.kerning.tab == KerningTab::Groups {
        t("Drag glyphs onto a group. Ctrl- or Shift-click selects several.").to_string()
    } else if let (Some(left), Some(right)) = (rune(app.kerning.left), rune(app.kerning.right)) {
        rule_text(font, left, right)
    } else {
        t("Select a pair in the list or set a value for the current glyphs.").to_string()
    };
    ui.horizontal_centered(|ui| {
        ui.label(
            egui::RichText::new(summary)
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let response = ui.label(
                egui::RichText::new(hint)
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::muted()),
            );
            hits::record(ui, "kerning.rule", response.rect);
        });
    });
}

// ---------------------------------------------------------------------------
// Pairs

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
        .id_salt("kern-pair-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            let visible: Vec<(usize, KerningPair)> = font
                .kerning
                .iter()
                .enumerate()
                .filter(|(_, pair)| {
                    (!lite || !pair.is_group())
                        && (filter.is_empty() || pair_label(pair).to_lowercase().contains(&filter))
                })
                .map(|(index, pair)| (index, pair.clone()))
                .collect();
            if visible.is_empty() {
                ui.add_space(theme::space::XS);
                let empty = caption(
                    ui,
                    if font.kerning.is_empty() {
                        t("No kerning entries yet. Choose two glyphs and set a value.")
                    } else {
                        t("No matches")
                    },
                );
                hits::record(ui, "kerning.empty", empty.rect);
                return;
            }
            for (index, pair) in visible {
                let active = selected == Some(index);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                hits::record(ui, format!("kerning.entry.{index}"), rect);
                if active {
                    ui.painter()
                        .rect_filled(rect, Radius::MD, ink::accent_highlight());
                } else if response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, Radius::SM, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                ui.painter().text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    pair_label(&pair),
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
                    if active {
                        ink::on_accent()
                    } else {
                        ink::faint()
                    },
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
        caption(ui, t("Add runes to kern them."));
        return;
    }

    ScrollArea::vertical()
        .id_salt("kern-controls")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            default_kerning(app, ui, &font);
            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::XS);

            let rune =
                |id: Option<u64>| id.and_then(|id| font.runes.iter().find(|r| r.id == id).cloned());
            let (Some(left), Some(right)) = (rune(app.kerning.left), rune(app.kerning.right))
            else {
                return;
            };
            widgets::section_label(ui, t("Pair"));
            ui.label(
                egui::RichText::new(format!("{}  {}", left.name, right.name))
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
                hits::record(ui, "kerning.mode.pair", pair.rect);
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
                    hits::record(ui, "kerning.mode.group", group.rect);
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
            let (entry_left, entry_right, entry_groups) = if group_mode {
                (left_group.clone(), right_group.clone(), true)
            } else {
                (left.name.clone(), right.name.clone(), false)
            };
            let entry = font
                .kerning_entry(&entry_left, &entry_right, entry_groups, entry_groups)
                .cloned();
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
                    if widgets::icon_button(ui, Icon::Minus, 26.0, t("Decrease kerning")).clicked()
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
                    doc.set_kerning_entry(KerningPair {
                        left: entry_left.clone(),
                        right: entry_right.clone(),
                        value: new_value,
                        left_is_group: entry_groups,
                        right_is_group: entry_groups,
                    });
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
                        &tr!("{} {} applies", t("Group pair"), value_label(applies.value)),
                        ink::muted(),
                    );
                    ui.label(
                        egui::RichText::new(t("Exception overrides the group pair"))
                            .font(theme::font(theme::type_scale::MICRO))
                            .color(ink::faint()),
                    );
                }
            } else if entry.is_none() {
                let fallback = font.kerning_value(&left.name, &right.name);
                if fallback != 0.0 {
                    widgets::badge(
                        ui,
                        &tr!("{} {} applies", t("Default kerning"), value_label(fallback)),
                        ink::muted(),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(t("No entry"))
                            .font(theme::font(theme::type_scale::MICRO))
                            .color(ink::faint()),
                    );
                }
            }

            ui.add_space(theme::space::MD);
            let delete_index = entry
                .as_ref()
                .and_then(|entry| font.kerning.iter().position(|pair| pair.same_key(entry)));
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

            if lite {
                return;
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

/// The font-wide value for every pair without its own pair or group value.
fn default_kerning(app: &mut RunesApp, ui: &mut Ui, font: &Font) {
    widgets::section_label(ui, t("Default kerning"));
    let value = font.default_kerning;
    let mut edited = value;
    let mut apply = None;
    ui.horizontal(|ui| {
        if widgets::icon_button(ui, Icon::Minus, 26.0, t("Decrease default kerning")).clicked() {
            apply = Some(value - 10.0);
        }
        let field = widgets::number_input(ui, &mut edited, t("units"), 118.0);
        hits::record(ui, "kerning.default", field.rect);
        if field.changed() {
            apply = Some(edited);
        }
        if widgets::icon_button(ui, Icon::Plus, 26.0, t("Increase default kerning")).clicked() {
            apply = Some(value + 10.0);
        }
    });
    if let (Some(value), Some(doc)) = (apply, app.doc.as_mut()) {
        doc.set_default_kerning(value);
    }
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t(
            "Applies to every pair without a pair or group value. Marks such as accents, spaces and glyphs without width keep 0.",
        ))
        .font(theme::font(theme::type_scale::MICRO))
        .color(ink::faint()),
    );
}

fn commit_group_field(app: &mut RunesApp, ui: &mut Ui, rune: &Rune, left_side: bool, other: &Rune) {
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
    hits::record(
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

/// Preview on top, then the two glyphs of the pair and a picker to replace
/// them.
fn pairs_center(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    if font.runes.is_empty() {
        caption(ui, t("Add runes to kern them."));
        return;
    }
    let height = (ui.available_height() * 0.5).clamp(170.0, 460.0);
    preview(app, ui, font, master, height);
    ui.add_space(theme::space::LG);
    slot_row(app, ui, font, master);
    ui.add_space(theme::space::MD);
    picker(app, ui, font, master);
}

fn slot_row(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    let lite = app.workspace_lite();
    let rune = |id: Option<u64>| id.and_then(|id| font.runes.iter().find(|r| r.id == id));
    ui.horizontal(|ui| {
        for (slot, label, hit) in [
            (PairSlot::Left, t("Left glyph"), "kerning.slot.left"),
            (PairSlot::Right, t("Right glyph"), "kerning.slot.right"),
        ] {
            let current = match slot {
                PairSlot::Left => app.kerning.left,
                PairSlot::Right => app.kerning.right,
            };
            let (rect, response) = ui.allocate_exact_size(Vec2::new(150.0, 52.0), Sense::click());
            hits::record(ui, hit, rect);
            let active = app.kerning.slot == slot;
            let fill = if active {
                ink::accent_soft()
            } else if response.hovered() || response.has_focus() {
                surface::hover()
            } else {
                surface::panel_raised()
            };
            ui.painter().rect_filled(rect, Radius::MD, fill);
            if let Some(rune) = rune(current) {
                let glyph = Rect::from_min_size(rect.min + Vec2::splat(4.0), Vec2::splat(44.0));
                paint_glyph(ui, glyph, font, rune, master, ink::text_strong(), lite);
                ui.painter().text(
                    Pos2::new(glyph.right() + 8.0, rect.top() + 16.0),
                    Align2::LEFT_CENTER,
                    label,
                    theme::font(theme::type_scale::MICRO),
                    if active {
                        ink::accent_ink()
                    } else {
                        ink::faint()
                    },
                );
                let name = middle_ellipsis(
                    ui,
                    &rune.name,
                    rect.right() - glyph.right() - 14.0,
                    &theme::font_medium(theme::type_scale::SMALL),
                );
                ui.painter().text(
                    Pos2::new(glyph.right() + 8.0, rect.top() + 34.0),
                    Align2::LEFT_CENTER,
                    name,
                    theme::font_medium(theme::type_scale::SMALL),
                    ink::text_strong(),
                );
            }
            if response
                .on_hover_text(t("Click, then choose a glyph below"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.kerning.slot = slot;
            }
            if slot == PairSlot::Left
                && widgets::icon_button(ui, Icon::Swap, 26.0, t("Swap glyphs")).clicked()
            {
                std::mem::swap(&mut app.kerning.left, &mut app.kerning.right);
                app.kerning.selected = None;
            }
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let width = (ui.available_width() - theme::space::MD).clamp(120.0, 240.0);
            widgets::search_input(ui, &mut app.kerning.pick_search, t("Search glyphs"), width);
        });
    });
}

fn picker(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    let lite = app.workspace_lite();
    let query = app.kerning.pick_search.clone();
    let runes: Vec<&Rune> = font
        .runes
        .iter()
        .filter(|rune| matches_search(rune, &query))
        .collect();
    let (chosen, other) = match app.kerning.slot {
        PairSlot::Left => (app.kerning.left, app.kerning.right),
        PairSlot::Right => (app.kerning.right, app.kerning.left),
    };
    let mut picked = None;
    ScrollArea::vertical()
        .id_salt("kern-picker")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if runes.is_empty() {
                caption(ui, t("No matches"));
                return;
            }
            let rects = tile_rects(ui, runes.len(), PICK_TILE);
            for (rune, rect) in runes.iter().zip(rects) {
                let response = ui.interact(rect, Id::new(("kern-pick", rune.id)), Sense::click());
                hits::record(ui, format!("kerning.pick.{}", rune.name), rect);
                let look = if chosen == Some(rune.id) {
                    Look::Selected
                } else if other == Some(rune.id) {
                    Look::Marked
                } else {
                    Look::Plain
                };
                paint_tile(ui, rect, &response, font, rune, master, look, lite);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    picked = Some(rune.id);
                }
            }
        });
    if let Some(id) = picked {
        match app.kerning.slot {
            PairSlot::Left => {
                app.kerning.left = Some(id);
                app.kerning.slot = PairSlot::Right;
            }
            PairSlot::Right => app.kerning.right = Some(id),
        }
        app.kerning.selected = None;
    }
}

fn preview(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize, height: f32) {
    let left = app
        .kerning
        .left
        .and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    let right = app
        .kerning
        .right
        .and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    hits::record(ui, "kerning.preview", rect);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Radius::LG, surface::panel_raised());
    let (Some(left), Some(right)) = (left, right) else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            t("Choose two glyphs to preview their kerning."),
            theme::font(theme::type_scale::LABEL),
            ink::faint(),
        );
        return;
    };

    let kerning = font.kerning_value(&left.name, &right.name);
    let entry = font.kerning_entry_for(&left.name, &right.name);
    let inner = rect.shrink2(Vec2::new(28.0, 30.0));
    let mut fit = render::em_transform(font, master, inner, 6.0);
    let advance = left.base_width(master) + kerning;
    let total = advance + right.base_width(master);
    // Wide pairs shrink to the width of the card.
    if total as f32 * fit.scale > inner.width() && total > 0.0 {
        let scale = inner.width() / total as f32;
        let baseline = inner.center().y + (fit.origin.y - inner.center().y) * scale / fit.scale;
        fit = ViewTransform::new(Pos2::new(fit.origin.x, baseline), scale);
    }
    let scale = fit.scale;
    let origin_x = inner.center().x - (total as f32 * scale) * 0.5;
    let baseline = fit.origin.y;
    let left_view = ViewTransform::new(Pos2::new(origin_x, baseline), scale);
    let right_view = ViewTransform::new(
        Pos2::new(origin_x + advance as f32 * scale, baseline),
        scale,
    );

    painter.line_segment(
        [
            Pos2::new(inner.left(), baseline),
            Pos2::new(inner.right(), baseline),
        ],
        Stroke::new(1.0_f32, surface::border_soft()),
    );
    if app.workspace_lite() {
        render::draw_rune_master(&painter, font, left, master, &left_view, ink::text_strong());
        render::draw_rune_master(
            &painter,
            font,
            right,
            master,
            &right_view,
            ink::text_strong(),
        );
    } else {
        render::draw_rune(&painter, font, left, master, &left_view, ink::text_strong());
        render::draw_rune(
            &painter,
            font,
            right,
            master,
            &right_view,
            ink::text_strong(),
        );
    }

    if kerning != 0.0 {
        let start = left_view.to_screen(crate::model::P::new(left.base_width(master), 0.0));
        let end = right_view.to_screen(crate::model::P::new(0.0, 0.0));
        let y = (baseline + 14.0).min(rect.bottom() - 26.0);
        let stroke = Stroke::new(1.2_f32, ink::accent_ink());
        painter.line_segment([Pos2::new(start.x, y), Pos2::new(end.x, y)], stroke);
        painter.line_segment(
            [Pos2::new(start.x, y - 4.0), Pos2::new(start.x, y + 4.0)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(end.x, y - 4.0), Pos2::new(end.x, y + 4.0)],
            stroke,
        );
    }

    let badge = match entry {
        Some(entry) if entry.is_group() => {
            format!("{} {}", t("Group pair"), value_label(entry.value))
        }
        Some(entry) => format!("{} {}", t("Exception"), value_label(entry.value)),
        None if kerning != 0.0 => format!("{} {}", t("Default kerning"), value_label(kerning)),
        None => t("No entry").to_string(),
    };
    let galley = painter.layout_no_wrap(
        badge.clone(),
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
    );
    let badge_rect = Rect::from_min_size(
        Pos2::new(
            rect.right() - galley.size().x - 18.0 - 12.0,
            rect.top() + 12.0,
        ),
        Vec2::new(galley.size().x + 18.0, 22.0),
    );
    painter.rect_filled(badge_rect, Radius::FULL, surface::panel());
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        badge,
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
    );
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 23.0),
        Align2::LEFT_CENTER,
        format!("{}  {}", left.name, right.name),
        theme::font_medium(theme::type_scale::LABEL),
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

// ---------------------------------------------------------------------------
// Groups

/// The group a rune has on one side of the group view.
fn side_group(rune: &Rune, side: GroupSide) -> &str {
    match side {
        GroupSide::Left => rune.right_group.trim(),
        GroupSide::Right => rune.left_group.trim(),
    }
}

/// Whether the side's groups are stored as left groups of pairs.
fn pair_left(side: GroupSide) -> bool {
    side == GroupSide::Right
}

/// Group names of one side in the order their first glyph has in the font.
fn group_names(font: &Font, side: GroupSide) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for rune in font.runes.iter() {
        let group = side_group(rune, side);
        if !group.is_empty() && !names.iter().any(|name| name == group) {
            names.push(group.to_string());
        }
    }
    names
}

fn groups_view(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize, targets: &mut Targets) {
    let side = app.kerning.side;
    ui.horizontal(|ui| {
        if let Some(index) = segment(
            ui,
            &[
                (t("Left side"), "kerning.side.left", side == GroupSide::Left),
                (
                    t("Right side"),
                    "kerning.side.right",
                    side == GroupSide::Right,
                ),
            ],
        ) {
            app.kerning.side = if index == 0 {
                GroupSide::Left
            } else {
                GroupSide::Right
            };
            app.kerning.picked.clear();
        }
        ui.add_space(theme::space::MD);
        caption(
            ui,
            match side {
                GroupSide::Left => t("How a glyph kerns against the glyph before it."),
                GroupSide::Right => t("How a glyph kerns against the glyph after it."),
            },
        );
    });
    ui.add_space(theme::space::MD);
    let side = app.kerning.side;
    let pointer = ui.ctx().pointer_latest_pos();
    let dragging = !app.kerning.dragging.is_empty();
    let lite = app.workspace_lite();
    let mut events = Vec::new();
    ScrollArea::vertical()
        .id_salt("kern-groups")
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        })
        .show(ui, |ui| {
            let names = group_names(font, side);
            if names.is_empty() {
                let empty = caption(
                    ui,
                    t("No groups on this side yet. Drag glyphs from the shelf or press Auto."),
                );
                hits::record(ui, "kerning.groups.empty", empty.rect);
                ui.add_space(theme::space::MD);
            }
            for name in names {
                let members: Vec<&Rune> = font
                    .runes
                    .iter()
                    .filter(|rune| side_group(rune, side) == name)
                    .collect();
                let background = ui.painter().add(Shape::Noop);
                let card = egui::Frame::new()
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(&name)
                                    .font(theme::font_bold(theme::type_scale::LARGE))
                                    .color(ink::text_strong()),
                            );
                            ui.label(
                                egui::RichText::new(format!("{}", members.len()))
                                    .font(theme::font(theme::type_scale::MICRO))
                                    .color(ink::faint()),
                            );
                        });
                        ui.add_space(theme::space::XS);
                        let order: Vec<u64> = members.iter().map(|rune| rune.id).collect();
                        let rects = tile_rects(ui, members.len(), TILE);
                        for (rune, rect) in members.iter().zip(rects) {
                            let response = ui.interact(
                                rect,
                                Id::new(("kern-group-tile", rune.id)),
                                Sense::click_and_drag(),
                            );
                            hits::record(ui, format!("kerning.tile.{}", rune.name), rect);
                            let look = tile_look(app, rune.id);
                            paint_tile(ui, rect, &response, font, rune, master, look, lite);
                            events.push(tile_event(&response, rune.id, &order));
                        }
                    })
                    .response;
                let rect = card.rect;
                hits::record(ui, format!("kerning.group.{name}"), rect);
                let over = dragging && pointer.is_some_and(|pos| rect.contains(pos));
                ui.painter().set(
                    background,
                    Shape::Rect(egui::epaint::RectShape::new(
                        rect,
                        Radius::LG,
                        if over {
                            ink::accent_soft()
                        } else {
                            surface::panel_raised()
                        },
                        if over {
                            Stroke::new(1.5_f32, ink::accent())
                        } else {
                            Stroke::NONE
                        },
                        egui::StrokeKind::Inside,
                    )),
                );
                targets.push((rect.intersect(ui.clip_rect()), DropTarget::Group(name)));
                ui.add_space(theme::space::MD);
            }

            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::hover());
            hits::record(ui, "kerning.newgroup", rect);
            let over = dragging && pointer.is_some_and(|pos| rect.contains(pos));
            if over {
                ui.painter()
                    .rect_filled(rect, Radius::LG, ink::accent_soft());
            }
            for dots in Shape::dotted_line(
                &rounded_outline(rect.shrink(1.5), 18.0),
                ink::accent(),
                7.0,
                1.3,
            ) {
                ui.painter().add(dots);
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                t("Drag glyphs here to make a new group"),
                theme::font_medium(theme::type_scale::LARGE),
                ink::accent_ink(),
            );
            targets.push((rect.intersect(ui.clip_rect()), DropTarget::NewGroup));
        });
    let modifiers = ui.input(|input| input.modifiers);
    for event in events {
        apply_tile_event(app, event, modifiers);
    }
}

fn shelf(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize, targets: &mut Targets) {
    targets.push((ui.max_rect(), DropTarget::Shelf));
    let side = app.kerning.side;
    ui.horizontal(|ui| {
        let unassigned = app.kerning.unassigned_only;
        if let Some(index) = segment(
            ui,
            &[
                (t("All"), "kerning.filter.all", !unassigned),
                (t("Unassigned"), "kerning.filter.unassigned", unassigned),
            ],
        ) {
            app.kerning.unassigned_only = index == 1;
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let auto = widgets::button(ui, t("Auto"), widgets::ButtonKind::Secondary)
                .on_hover_text(t("Propose groups for glyphs without one, from their base letter: aacute and abreve join a."));
            hits::record(ui, "kerning.auto", auto.rect);
            if auto.clicked() {
                auto_group(app, font, master, side);
            }
        });
    });
    ui.add_space(theme::space::MD);
    widgets::search_input(
        ui,
        &mut app.kerning.shelf_search,
        t("Search glyphs"),
        ui.available_width(),
    );
    ui.add_space(theme::space::MD);
    let query = app.kerning.shelf_search.clone();
    let unassigned = app.kerning.unassigned_only;
    let runes: Vec<&Rune> = font
        .runes
        .iter()
        .filter(|rune| !unassigned || side_group(rune, side).is_empty())
        .filter(|rune| matches_search(rune, &query))
        .collect();
    let order: Vec<u64> = runes.iter().map(|rune| rune.id).collect();
    let lite = app.workspace_lite();
    let mut events = Vec::new();
    ScrollArea::vertical()
        .id_salt("kern-shelf")
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        })
        .show(ui, |ui| {
            if runes.is_empty() {
                let text = if query.trim().is_empty() {
                    t("Every glyph has a group on this side.")
                } else {
                    t("No matches")
                };
                let empty = caption(ui, text);
                hits::record(ui, "kerning.shelf.empty", empty.rect);
                return;
            }
            let rects = tile_rects(ui, runes.len(), TILE);
            for (rune, rect) in runes.iter().zip(rects) {
                let response = ui.interact(
                    rect,
                    Id::new(("kern-shelf-tile", rune.id)),
                    Sense::click_and_drag(),
                );
                hits::record(ui, format!("kerning.shelf.{}", rune.name), rect);
                let look = tile_look(app, rune.id);
                paint_tile(ui, rect, &response, font, rune, master, look, lite);
                events.push(tile_event(&response, rune.id, &order));
            }
        });
    let modifiers = ui.input(|input| input.modifiers);
    for event in events {
        apply_tile_event(app, event, modifiers);
    }
}

/// What happened to a tile this frame, applied once the tiles are drawn.
enum TileEvent {
    None,
    Click(u64, Vec<u64>),
    Drag(u64),
}

fn tile_event(response: &egui::Response, id: u64, order: &[u64]) -> TileEvent {
    if response.drag_started() {
        TileEvent::Drag(id)
    } else if response.clicked() {
        TileEvent::Click(id, order.to_vec())
    } else {
        TileEvent::None
    }
}

fn apply_tile_event(app: &mut RunesApp, event: TileEvent, modifiers: Modifiers) {
    let state = &mut app.kerning;
    match event {
        TileEvent::None => {}
        TileEvent::Click(id, order) => {
            if modifiers.command {
                if let Some(at) = state.picked.iter().position(|picked| *picked == id) {
                    state.picked.remove(at);
                } else {
                    state.picked.push(id);
                }
            } else if modifiers.shift {
                let anchor = state
                    .picked
                    .last()
                    .and_then(|last| order.iter().position(|other| other == last));
                let at = order.iter().position(|other| *other == id);
                match (anchor, at) {
                    (Some(anchor), Some(at)) => {
                        for other in &order[anchor.min(at)..=anchor.max(at)] {
                            if !state.picked.contains(other) {
                                state.picked.push(*other);
                            }
                        }
                        // The clicked tile is the anchor of the next range.
                        state.picked.retain(|other| *other != id);
                        state.picked.push(id);
                    }
                    _ => state.picked = vec![id],
                }
            } else {
                state.picked = vec![id];
            }
        }
        TileEvent::Drag(id) => {
            if !state.picked.contains(&id) {
                state.picked = vec![id];
            }
            state.dragging = state.picked.clone();
        }
    }
}

fn tile_look(app: &RunesApp, id: u64) -> Look {
    if app.kerning.picked.contains(&id) {
        if app.kerning.picked.len() > 1 {
            Look::Marked
        } else {
            Look::Selected
        }
    } else {
        Look::Plain
    }
}

/// The dragged glyphs follow the pointer.
fn drag_ghost(app: &RunesApp, ctx: &egui::Context, font: &Font, master: usize) {
    let Some(first) = app
        .kerning
        .dragging
        .first()
        .and_then(|id| font.runes.iter().find(|rune| rune.id == *id))
    else {
        return;
    };
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::new("kern-drag-ghost"),
    ));
    let rect = Rect::from_min_size(pos + Vec2::new(10.0, 10.0), Vec2::splat(56.0));
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.0)),
        Radius::MD,
        ink::shadow(40),
    );
    painter.rect_filled(rect, Radius::MD, ink::accent_highlight());
    let view = render::rune_transform(font, first, master, rect.shrink(4.0), 4.0);
    render::draw_rune(&painter, font, first, master, &view, ink::on_accent());
    let count = app.kerning.dragging.len();
    if count > 1 {
        let badge = Pos2::new(rect.right(), rect.top());
        painter.circle_filled(badge, 10.0, ink::text_strong());
        painter.text(
            badge,
            Align2::CENTER_CENTER,
            count.to_string(),
            theme::font_bold(theme::type_scale::MICRO),
            surface::panel_raised(),
        );
    }
}

/// Drops the dragged glyphs where the pointer was released.
fn finish_drag(app: &mut RunesApp, ctx: &egui::Context, font: &Font, targets: &Targets) {
    if app.kerning.dragging.is_empty() {
        return;
    }
    let (released, down, pos) = ctx.input(|input| {
        (
            input.pointer.any_released(),
            input.pointer.primary_down(),
            input.pointer.latest_pos(),
        )
    });
    if down && !released {
        return;
    }
    let ids = std::mem::take(&mut app.kerning.dragging);
    if !released {
        return;
    }
    let Some(pos) = pos else { return };
    let Some(target) = targets
        .iter()
        .rev()
        .find(|(rect, _)| rect.contains(pos))
        .map(|(_, target)| target.clone())
    else {
        return;
    };
    let side = app.kerning.side;
    // Glyph order, not the order of clicking.
    let ids: Vec<u64> = font
        .runes
        .iter()
        .filter(|rune| ids.contains(&rune.id))
        .map(|rune| rune.id)
        .collect();
    let name = match target {
        DropTarget::Group(name) => name,
        DropTarget::Shelf => String::new(),
        DropTarget::NewGroup => {
            let Some(first) = ids
                .first()
                .and_then(|id| font.runes.iter().find(|r| r.id == *id))
            else {
                return;
            };
            new_group_name(font, side, &first.name, &ids)
        }
    };
    let groups: Vec<(u64, String)> = ids.iter().map(|id| (*id, name.clone())).collect();
    if let Some(doc) = app.doc.as_mut() {
        doc.set_kerning_groups(pair_left(side), &groups);
    }
    app.kerning.group_key = None;
}

/// A group named after a glyph; a number keeps it apart from a group of the
/// same name that has other glyphs.
fn new_group_name(font: &Font, side: GroupSide, base: &str, moving: &[u64]) -> String {
    let taken = |name: &str| {
        font.runes
            .iter()
            .any(|rune| side_group(rune, side) == name && !moving.contains(&rune.id))
    };
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|number| format!("{base}_{number}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// The letter a rune is built on: the base of its accent recipe or its first
/// component, followed as far as it goes (`ǻ` → `å` → `a`).
pub fn base_letter<'a>(font: &'a Font, rune: &'a Rune, master: usize) -> Option<&'a Rune> {
    let mut current = rune;
    for _ in 0..4 {
        let from_recipe = match composites::recipe(font, current) {
            Some(Ok(Recipe::Marks(base, _))) => Some(base),
            _ => None,
        };
        let from_component = || {
            current
                .master_layer(master)?
                .shapes
                .iter()
                .find_map(|shape| match shape {
                    OutlineShape::Component { component } => font
                        .rune_by_name(&component.base)
                        .filter(|base| base.category != Category::Mark)
                        .map(|base| base.name.clone()),
                    _ => None,
                })
        };
        let Some(next) = from_recipe
            .or_else(from_component)
            .and_then(|name| font.rune_by_name(&name))
            .filter(|next| next.id != current.id)
        else {
            break;
        };
        // Accents above an i sit on the dotless i; the group is the i's.
        current = match next.unicode {
            Some(0x131) => font.rune_by_unicode(u32::from('i')).unwrap_or(next),
            Some(0x237) => font.rune_by_unicode(u32::from('j')).unwrap_or(next),
            _ => next,
        };
    }
    (current.id != rune.id).then_some(current)
}

/// Groups for every glyph without a group on `side` that is built on another
/// letter: it joins the group of that letter, or a new group named after it.
pub fn propose_groups(font: &Font, master: usize, side: GroupSide) -> Vec<(u64, String)> {
    let mut proposals: Vec<(u64, String)> = Vec::new();
    for rune in font.runes.iter() {
        if !side_group(rune, side).is_empty() {
            continue;
        }
        let Some(base) = base_letter(font, rune, master) else {
            continue;
        };
        let name = match side_group(base, side) {
            "" => base.name.clone(),
            group => group.to_string(),
        };
        if side_group(base, side).is_empty() && !proposals.iter().any(|(id, _)| *id == base.id) {
            proposals.push((base.id, name.clone()));
        }
        proposals.push((rune.id, name));
    }
    proposals
}

fn auto_group(app: &mut RunesApp, font: &Font, master: usize, side: GroupSide) {
    let proposals = propose_groups(font, master, side);
    let changed = app
        .doc
        .as_mut()
        .map_or(0, |doc| doc.set_kerning_groups(pair_left(side), &proposals));
    if changed == 0 {
        app.notify(t(
            "No groups to propose: every glyph built on a letter has a group.",
        ));
    } else {
        app.notify(tr!("{} glyphs grouped by their base letter", changed));
    }
    app.kerning.group_key = None;
}

// ---------------------------------------------------------------------------
// Tiles

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    Plain,
    Selected,
    /// Part of a selection of several, or the other glyph of the pair.
    Marked,
}

/// Rectangles for `count` tiles that wrap at the available width.
pub(crate) fn tile_rects(ui: &mut Ui, count: usize, tile: Vec2) -> Vec<Rect> {
    let width = ui.available_width().max(tile.x);
    let columns = (((width + GAP) / (tile.x + GAP)).floor() as usize).max(1);
    let rows = count.div_ceil(columns);
    let height = (rows as f32 * (tile.y + GAP) - GAP).max(0.0);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    (0..count)
        .map(|index| {
            let offset = Vec2::new(
                (index % columns) as f32 * (tile.x + GAP),
                (index / columns) as f32 * (tile.y + GAP),
            );
            Rect::from_min_size(area.min + offset, tile)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_tile(
    ui: &Ui,
    rect: Rect,
    response: &egui::Response,
    font: &Font,
    rune: &Rune,
    master: usize,
    look: Look,
    lite: bool,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let fill = match look {
        Look::Selected => ink::accent_highlight(),
        Look::Marked => ink::multi_select(),
        Look::Plain if response.hovered() || response.has_focus() => surface::grid_tile_hover(),
        Look::Plain => surface::grid_tile(),
    };
    ui.painter().rect_filled(rect, Radius::MD, fill);
    let color = if look == Look::Selected {
        ink::on_accent()
    } else {
        ink::text_strong()
    };
    let glyph = Rect::from_min_max(
        Pos2::new(
            rect.left() + theme::space::XS,
            rect.top() + theme::space::SM,
        ),
        Pos2::new(rect.right() - theme::space::XS, rect.bottom() - 20.0),
    );
    paint_glyph(ui, glyph, font, rune, master, color, lite);
    let label_font = theme::font(theme::type_scale::CAPTION);
    let name = middle_ellipsis(
        ui,
        &rune.name,
        rect.width() - 2.0 * theme::space::XS,
        &label_font,
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 10.0),
        Align2::CENTER_CENTER,
        name,
        label_font,
        if look == Look::Selected {
            ink::on_accent()
        } else {
            ink::muted()
        },
    );
}

/// The drawing of a rune, or its character as a light ghost while it has none.
pub(crate) fn paint_glyph(
    ui: &Ui,
    rect: Rect,
    font: &Font,
    rune: &Rune,
    master: usize,
    color: Color32,
    lite: bool,
) {
    let drawn = rune
        .master_layer(master)
        .is_some_and(|layer| !layer.shapes.is_empty());
    if drawn {
        let view = render::rune_transform(font, rune, master, rect, 2.0);
        if lite {
            render::draw_rune_master(ui.painter(), font, rune, master, &view, color);
        } else {
            render::draw_rune(ui.painter(), font, rune, master, &view, color);
        }
        return;
    }
    let size = (rect.height() * 0.62).clamp(12.0, 40.0);
    if let Some((ghost, face)) =
        crate::ui::fontview::ghost_char(&rune.name, rune.unicode).and_then(|ghost| {
            Some((
                ghost,
                crate::ui::fontview::ghost_font(ui, rune, ghost, size)?,
            ))
        })
    {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            ghost.to_string(),
            face,
            ink::grid_ghost(),
        );
    }
}

/// Shortens a name in the middle, `alph…-latin`, so both ends stay readable.
fn middle_ellipsis(ui: &Ui, name: &str, width: f32, font: &FontId) -> String {
    let measure = |text: &str| {
        ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    let full = measure(name);
    if full <= width {
        return name.to_string();
    }
    let chars: Vec<char> = name.chars().collect();
    let average = full / chars.len().max(1) as f32;
    let mut keep = (((width - measure("…")) / average).floor().max(1.0) as usize).min(chars.len());
    loop {
        let head = keep.div_ceil(2);
        let tail = keep / 2;
        let text: String = chars[..head]
            .iter()
            .chain(std::iter::once(&'…'))
            .chain(chars[chars.len() - tail..].iter())
            .collect();
        if keep <= 1 || measure(&text) <= width {
            return text;
        }
        keep -= 1;
    }
}

/// A rounded rectangle as a closed line, for the dotted drop zone.
fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let corners = [
        (
            Pos2::new(rect.right() - radius, rect.top() + radius),
            -90.0_f32,
        ),
        (
            Pos2::new(rect.right() - radius, rect.bottom() - radius),
            0.0,
        ),
        (
            Pos2::new(rect.left() + radius, rect.bottom() - radius),
            90.0,
        ),
        (Pos2::new(rect.left() + radius, rect.top() + radius), 180.0),
    ];
    let mut points = Vec::new();
    for (centre, start) in corners {
        for step in 0..=6 {
            let angle = (start + step as f32 * 15.0).to_radians();
            points.push(centre + Vec2::new(angle.cos(), angle.sin()) * radius);
        }
    }
    points.push(points[0]);
    points
}

/// Name, character or Unicode value (`0041`, `U+0041`).
pub(crate) fn matches_search(rune: &Rune, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    let lower = query.to_lowercase();
    if rune.name.to_lowercase().contains(&lower) {
        return true;
    }
    let mut chars = query.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if rune.codepoints().any(|code| code == u32::from(ch)) {
            return true;
        }
    }
    let hex = lower.trim_start_matches("u+");
    u32::from_str_radix(hex, 16)
        .is_ok_and(|code| hex.len() >= 4 && rune.codepoints().any(|own| own == code))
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
