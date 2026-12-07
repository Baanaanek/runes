//! Ligatures window: pick the characters of a ligature from glyph tiles, see
//! them side by side and create the ligature rune from components. Existing
//! ligatures are listed with their parts.

use eframe::egui::{
    self, Align2, Id, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{Font, Rune};
use crate::opentype::{ligature_rule, LIGATURE_TAGS};
use crate::render::{self, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::hits;
use crate::ui::kerning::{
    caption, matches_search, paint_glyph, paint_tile, segment, tile_rects, Look,
};
use crate::ui::widgets;

const PICK_TILE: Vec2 = Vec2::new(60.0, 68.0);
const LIST_WIDTH: f32 = 296.0;
/// A ligature has at most this many parts here; longer ones are rare.
const MOST_PARTS: usize = 6;

#[derive(Clone, Debug)]
pub struct LigatureState {
    /// The runes the ligature is made of, in reading order.
    pub parts: Vec<Option<u64>>,
    /// The part a click in the picker fills.
    pub slot: usize,
    pub search: String,
    /// Index into [`LIGATURE_TAGS`].
    pub tag: usize,
}

impl Default for LigatureState {
    fn default() -> Self {
        Self {
            parts: vec![None, None],
            slot: 0,
            search: String::new(),
            tag: 0,
        }
    }
}

/// The name of a ligature: `f_i`, `f_f_i.dlig`.
pub fn ligature_name(parts: &[&str], tag: &str) -> String {
    let stem = parts.join("_");
    if tag == "liga" {
        stem
    } else {
        format!("{stem}.{tag}")
    }
}

/// Runes named like a ligature, with the feature and the parts the name
/// stands for.
pub fn ligatures(font: &Font) -> Vec<(&Rune, &'static str, Vec<&str>)> {
    font.runes
        .iter()
        .filter(|rune| rune.category != crate::model::Category::Mark)
        .filter_map(|rune| {
            let (tag, parts) = ligature_rule(&rune.name, |_| true)?;
            Some((rune, tag, parts))
        })
        .collect()
}

fn tag_label(tag: &str) -> &'static str {
    match tag {
        "dlig" => t("Discretionary"),
        "hlig" => t("Historical"),
        "rlig" => t("Required"),
        _ => t("Standard"),
    }
}

fn tag_note(tag: &str) -> &'static str {
    match tag {
        "dlig" => t("Discretionary ligatures (dlig) appear only where the user switches them on."),
        "hlig" => t("Historical ligatures (hlig) appear only where the user switches them on."),
        "rlig" => t("Required ligatures (rlig) are always applied and cannot be switched off."),
        _ => t("Standard ligatures (liga) are on by default in apps and browsers."),
    }
}

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    let metrics = theme::Theme::default();
    let Some(doc) = &app.doc else { return };
    let font = doc.font.clone();
    let master = doc.active_master;
    let valid = |id: &Option<u64>| id.is_some_and(|id| font.runes.iter().any(|rune| rune.id == id));
    for part in &mut app.ligatures.parts {
        if !valid(part) {
            *part = None;
        }
    }
    app.ligatures.slot = app.ligatures.slot.min(app.ligatures.parts.len() - 1);

    egui::TopBottomPanel::top("lig_toolbar")
        .exact_height(metrics.kerning_toolbar)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::MD as i8,
                )),
        )
        .show_inside(ui, |ui| toolbar(app, ui, &font));

    egui::SidePanel::left("lig_list")
        .exact_width(LIST_WIDTH)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(surface::panel())
                .inner_margin(Margin::symmetric(
                    theme::space::LG as i8,
                    theme::space::LG as i8,
                )),
        )
        .show_inside(ui, |ui| list(app, ui, &font, master));

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::LG as i8,
                )),
        )
        .show_inside(ui, |ui| builder(app, ui, &font, master));
}

fn toolbar(app: &mut RunesApp, ui: &mut Ui, font: &Font) {
    ui.horizontal_centered(|ui| {
        if widgets::icon_button(ui, Icon::ChevronLeft, 30.0, t("Back to Font View")).clicked() {
            app.actions.push(Action::ShowFontView);
        }
        ui.add_space(theme::space::MD);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::hover());
        icons::paint(ui.painter(), rect, Icon::Component, ink::accent_ink(), 1.5);
        ui.add_space(theme::space::XXS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::space::XXS;
            ui.label(
                egui::RichText::new(t("Ligatures"))
                    .font(theme::font_bold(theme::type_scale::TITLE))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(&font.family_name)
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

fn list(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    let found = ligatures(font);
    ui.horizontal(|ui| {
        widgets::section_label(ui, t("Ligatures in this font"));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(found.len().to_string())
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        });
    });
    ui.add_space(theme::space::XS);
    let mut open = None;
    let mut delete = None;
    ScrollArea::vertical()
        .id_salt("lig-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if found.is_empty() {
                let empty = caption(
                    ui,
                    t("No ligatures yet. Pick the characters on the right and press Create."),
                );
                hits::record(ui, "ligatures.empty", empty.rect);
                return;
            }
            ui.spacing_mut().item_spacing.y = theme::space::XS;
            for (rune, tag, parts) in found {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click());
                hits::record(ui, format!("ligature.row.{}", rune.name), rect);
                let fill = if response.hovered() || response.has_focus() {
                    surface::hover()
                } else {
                    surface::panel_raised()
                };
                ui.painter().rect_filled(rect, Radius::MD, fill);
                let glyph = Rect::from_min_size(rect.min + Vec2::splat(6.0), Vec2::splat(44.0));
                paint_glyph(
                    ui,
                    glyph,
                    font,
                    rune,
                    master,
                    ink::text_strong(),
                    app.workspace_lite(),
                );
                let missing: Vec<&str> = parts
                    .iter()
                    .copied()
                    .filter(|part| font.rune_by_name(part).is_none())
                    .collect();
                ui.painter().text(
                    Pos2::new(glyph.right() + 10.0, rect.top() + 19.0),
                    Align2::LEFT_CENTER,
                    &rune.name,
                    theme::font_medium(theme::type_scale::SMALL),
                    ink::text_strong(),
                );
                let detail = if missing.is_empty() {
                    format!("{} · {tag}", parts.join(" + "))
                } else {
                    tr!("Missing: {}", missing.join(", "))
                };
                ui.painter().text(
                    Pos2::new(glyph.right() + 10.0, rect.top() + 38.0),
                    Align2::LEFT_CENTER,
                    detail,
                    theme::font(theme::type_scale::CAPTION),
                    if missing.is_empty() {
                        ink::faint()
                    } else {
                        ink::accent_ink()
                    },
                );
                let button = |offset: f32| {
                    Rect::from_center_size(
                        Pos2::new(rect.right() - offset, rect.center().y),
                        Vec2::splat(26.0),
                    )
                };
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(button(46.0).union(button(18.0)))
                        .layout(Layout::left_to_right(egui::Align::Center)),
                );
                child.spacing_mut().item_spacing.x = 2.0;
                let edit = widgets::icon_button(&mut child, Icon::Pencil, 26.0, t("Edit ligature"));
                hits::record(ui, format!("ligature.open.{}", rune.name), edit.rect);
                let remove =
                    widgets::icon_button(&mut child, Icon::Trash, 26.0, t("Delete ligature"));
                hits::record(ui, format!("ligature.delete.{}", rune.name), remove.rect);
                if edit.clicked() || response.double_clicked() {
                    open = Some(rune.id);
                }
                if remove.clicked() {
                    delete = Some(rune.id);
                }
            }
        });
    if let Some(id) = open {
        app.open_in_editor(id);
    }
    if let Some(id) = delete {
        if let Some(doc) = app.doc.as_mut() {
            doc.delete_runes(&[id]);
        }
    }
}

fn builder(app: &mut RunesApp, ui: &mut Ui, font: &Font, master: usize) {
    if font.runes.is_empty() {
        caption(ui, t("Add runes to build ligatures from them."));
        return;
    }
    let lite = app.workspace_lite();
    let rune = |id: Option<u64>| id.and_then(|id| font.runes.iter().find(|rune| rune.id == id));
    widgets::section_label(ui, t("New ligature"));
    ui.add_space(theme::space::XS);

    // The parts, one slot each; a click picks the slot the grid fills.
    ui.horizontal(|ui| {
        let count = app.ligatures.parts.len();
        for index in 0..count {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(64.0, 64.0), Sense::click());
            hits::record(ui, format!("ligature.slot.{index}"), rect);
            let active = app.ligatures.slot == index;
            let fill = if active {
                ink::accent_soft()
            } else if response.hovered() || response.has_focus() {
                surface::hover()
            } else {
                surface::panel_raised()
            };
            ui.painter().rect_filled(rect, Radius::MD, fill);
            let stroke = if active {
                Stroke::new(1.5_f32, ink::accent())
            } else {
                Stroke::new(1.0_f32, surface::border_soft())
            };
            ui.painter()
                .rect_stroke(rect, Radius::MD, stroke, egui::StrokeKind::Inside);
            match rune(app.ligatures.parts[index]) {
                Some(part) => paint_glyph(
                    ui,
                    rect.shrink(8.0),
                    font,
                    part,
                    master,
                    ink::text_strong(),
                    lite,
                ),
                None => {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        (index + 1).to_string(),
                        theme::font(theme::type_scale::HEADING),
                        ink::faint(),
                    );
                }
            }
            if response
                .on_hover_text(t("Click, then choose a glyph below"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.ligatures.slot = index;
            }
            if index + 1 < count {
                ui.label(
                    egui::RichText::new("+")
                        .font(theme::font(theme::type_scale::HEADING))
                        .color(ink::faint()),
                );
            }
        }
        ui.add_space(theme::space::SM);
        if count < MOST_PARTS {
            let add = widgets::icon_button(ui, Icon::Plus, 26.0, t("Add a character"));
            hits::record(ui, "ligature.add_part", add.rect);
            if add.clicked() {
                app.ligatures.parts.push(None);
                app.ligatures.slot = count;
            }
        }
        if count > 2 {
            let remove =
                widgets::icon_button(ui, Icon::Minus, 26.0, t("Remove the last character"));
            hits::record(ui, "ligature.remove_part", remove.rect);
            if remove.clicked() {
                app.ligatures.parts.pop();
                app.ligatures.slot = app.ligatures.slot.min(count - 2);
            }
        }
    });
    ui.add_space(theme::space::MD);

    let parts: Vec<&Rune> = app
        .ligatures
        .parts
        .iter()
        .filter_map(|id| rune(*id))
        .collect();
    let complete = parts.len() == app.ligatures.parts.len();
    let tag = LIGATURE_TAGS[app.ligatures.tag.min(LIGATURE_TAGS.len() - 1)];
    let names: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
    let name = ligature_name(&names, tag);
    let existing = font.rune_by_name(&name);
    let suffixed = names.iter().any(|part| part.contains('.'));

    preview(
        ui,
        font,
        master,
        &parts,
        lite,
        if complete { &name } else { "" },
    );
    ui.add_space(theme::space::MD);

    let options: Vec<(String, String, bool)> = LIGATURE_TAGS
        .iter()
        .enumerate()
        .map(|(index, tag)| {
            (
                format!("{} · {tag}", tag_label(tag)),
                format!("ligature.tag.{tag}"),
                index == app.ligatures.tag,
            )
        })
        .collect();
    let borrowed: Vec<(&str, &str, bool)> = options
        .iter()
        .map(|(label, hit, chosen)| (label.as_str(), hit.as_str(), *chosen))
        .collect();
    ui.horizontal_wrapped(|ui| {
        if let Some(index) = segment(ui, &borrowed) {
            app.ligatures.tag = index;
        }
    });
    caption(ui, tag_note(tag));
    ui.add_space(theme::space::MD);

    ui.horizontal(|ui| {
        let ready = complete && existing.is_none() && !suffixed;
        let create = widgets::button_enabled(
            ui,
            t("Create ligature"),
            widgets::ButtonKind::Primary,
            ready,
        );
        hits::record(ui, "ligature.create", create.rect);
        if create.clicked() {
            let parts: Vec<String> = names.iter().map(|part| part.to_string()).collect();
            let id = app
                .doc
                .as_mut()
                .and_then(|doc| doc.add_ligature(&name, &parts));
            if let Some(id) = id {
                app.notify(tr!("Ligature {} created", name));
                app.ligatures.parts = vec![None; app.ligatures.parts.len()];
                app.ligatures.slot = 0;
                app.open_in_editor(id);
            }
        }
        ui.add_space(theme::space::SM);
        let note = if !complete {
            t("Choose a glyph for every character.").to_string()
        } else if suffixed {
            t("Parts with a suffix such as .ss01 cannot be named in a ligature.").to_string()
        } else if existing.is_some() {
            tr!("{} exists already.", name)
        } else {
            tr!("Creates {} from components placed one after another.", name)
        };
        caption(ui, &note);
        if let Some(existing) = existing {
            if widgets::button(ui, t("Edit ligature"), widgets::ButtonKind::Ghost).clicked() {
                app.open_in_editor(existing.id);
            }
        }
    });
    ui.add_space(theme::space::LG);

    ui.horizontal(|ui| {
        widgets::section_label(ui, t("Choose characters"));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let width = (ui.available_width() - theme::space::MD).clamp(120.0, 240.0);
            widgets::search_input(ui, &mut app.ligatures.search, t("Search glyphs"), width);
        });
    });
    ui.add_space(theme::space::XS);
    let query = app.ligatures.search.clone();
    let candidates: Vec<&Rune> = font
        .runes
        .iter()
        .filter(|rune| rune.category != crate::model::Category::Mark)
        .filter(|rune| matches_search(rune, &query))
        .collect();
    let chosen = app
        .ligatures
        .parts
        .get(app.ligatures.slot)
        .copied()
        .flatten();
    let mut picked = None;
    ScrollArea::vertical()
        .id_salt("lig-picker")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if candidates.is_empty() {
                caption(ui, t("No matches"));
                return;
            }
            let rects = tile_rects(ui, candidates.len(), PICK_TILE);
            for (rune, rect) in candidates.iter().zip(rects) {
                let response = ui.interact(rect, Id::new(("lig-pick", rune.id)), Sense::click());
                hits::record(ui, format!("ligature.pick.{}", rune.name), rect);
                let look = if chosen == Some(rune.id) {
                    Look::Selected
                } else if app.ligatures.parts.contains(&Some(rune.id)) {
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
        let state = &mut app.ligatures;
        state.parts[state.slot] = Some(id);
        if state.slot + 1 < state.parts.len() {
            state.slot += 1;
        }
    }
}

/// The parts set side by side, as the ligature will start out.
fn preview(ui: &mut Ui, font: &Font, master: usize, parts: &[&Rune], lite: bool, name: &str) {
    let height = (ui.available_height() * 0.34).clamp(140.0, 300.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    hits::record(ui, "ligature.preview", rect);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Radius::LG, surface::panel_raised());
    if !name.is_empty() {
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.top() + 20.0),
            Align2::LEFT_CENTER,
            name,
            theme::font_bold(theme::type_scale::LARGE),
            ink::text_strong(),
        );
    }
    if parts.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            t("Choose the characters of the ligature."),
            theme::font(theme::type_scale::LABEL),
            ink::faint(),
        );
        return;
    }
    let inner = rect.shrink2(Vec2::new(28.0, 34.0));
    let mut fit = render::em_transform(font, master, inner, 4.0);
    let total: f64 = parts.iter().map(|part| part.base_width(master)).sum();
    if total as f32 * fit.scale > inner.width() && total > 0.0 {
        let scale = inner.width() / total as f32;
        let baseline = inner.center().y + (fit.origin.y - inner.center().y) * scale / fit.scale;
        fit = ViewTransform::new(Pos2::new(fit.origin.x, baseline), scale);
    }
    let mut x = inner.center().x - total as f32 * fit.scale * 0.5;
    painter.line_segment(
        [
            Pos2::new(inner.left(), fit.origin.y),
            Pos2::new(inner.right(), fit.origin.y),
        ],
        Stroke::new(1.0_f32, surface::border_soft()),
    );
    for part in parts {
        let view = ViewTransform::new(Pos2::new(x, fit.origin.y), fit.scale);
        if lite {
            render::draw_rune_master(&painter, font, part, master, &view, ink::text_strong());
        } else {
            render::draw_rune(&painter, font, part, master, &view, ink::text_strong());
        }
        x += part.base_width(master) as f32 * fit.scale;
    }
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 12.0),
        Align2::LEFT_CENTER,
        format!("{:.0} {}", total, t("units")),
        theme::font(theme::type_scale::MICRO),
        ink::faint(),
    );
}
