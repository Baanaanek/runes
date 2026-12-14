//! The Inspector's list of serifs: which one the Serif tool attaches, and
//! which serif hangs on which node of the layer.

use eframe::egui::{self, Align, Layout, Sense, Ui, Vec2};

use crate::app::{RunesApp, Tab};
use crate::i18n::t;
use crate::icons::Icon;
use crate::model::{Layer, Serif};
use crate::serifs::takes_serif;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::inspector::command_button;
use crate::ui::widgets;

fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(theme::type_scale::MICRO))
            .color(ink::faint()),
    );
}

const ROW: f32 = 28.0;
/// Widths of the controls at the end of a row.
const FIELD: f32 = 64.0;
const BUTTON: f32 = 22.0;

/// What a click in the section asks for.
enum Change {
    New,
    Attach(Vec<(usize, usize)>),
    Edit(u64),
    Select((usize, usize)),
    Mirror((usize, usize)),
    Scale((usize, usize), f64),
    Detach((usize, usize)),
}

pub fn section(app: &mut RunesApp, ui: &mut Ui, tab: &Tab, layer: &Layer) {
    let Some(doc) = app.doc.as_ref() else { return };
    let locked = doc.is_locked(tab.rune_id, tab.layer_id);
    let names = doc.font.serif_names();
    let active = app.editor.active_serif(&doc.font);
    let mut change = None;

    ui.horizontal(|ui| {
        widgets::section_label_icon(ui, Icon::Text, t("Serifs"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if command_button(ui, Icon::Plus, t("New serif"), "serif.new", true, 22.0) {
                change = Some(Change::New);
            }
        });
    });
    if let Some(active) = &active {
        let mut index = names.iter().position(|name| name == active).unwrap_or(0);
        ui.horizontal(|ui| {
            let options: Vec<(usize, String)> = names.iter().cloned().enumerate().collect();
            let response = widgets::select(ui, "serif.active", &mut index, &options, 150.0);
            if response.changed() {
                app.editor.serif = names.get(index).cloned();
            }
            let ready: Vec<(usize, usize)> = tab
                .selection
                .iter()
                .copied()
                .filter(|key| takes_serif(layer, *key))
                .collect();
            let attach = t("Attach to the selected nodes");
            if command_button(
                ui,
                Icon::Check,
                attach,
                "serif.attach",
                !locked && !ready.is_empty(),
                24.0,
            ) {
                change = Some(Change::Attach(ready));
            }
            if command_button(
                ui,
                Icon::Pencil,
                t("Edit this serif"),
                "serif.edit",
                true,
                24.0,
            ) {
                change = doc
                    .font
                    .rune_by_name(active)
                    .map(|rune| Change::Edit(rune.id));
            }
        });
        caption(
            ui,
            t("Click a node with the Serif tool to attach or remove it. Alt-click turns it to the other side."),
        );
    } else {
        caption(
            ui,
            t("A serif is an open contour in a rune named _corner.…, drawn around the origin as at the bottom left of a stem."),
        );
    }

    ui.add_space(theme::space::XXS);
    for (key, serif) in layer.serifs() {
        let missing = doc.font.serif_drawing(&serif.base, layer.master).is_none();
        let selected = tab.selection.contains(&key);
        if let Some(asked) = row(ui, key, serif, missing, selected, locked) {
            change = Some(asked);
        }
    }

    let (rune, id) = (tab.rune_id, tab.layer_id);
    match change {
        None => {}
        Some(Change::Edit(rune)) => app.open_in_editor(rune),
        Some(Change::Select(key)) => app.editor.select(vec![key]),
        Some(change) => {
            let Some(doc) = app.doc.as_mut() else { return };
            match change {
                Change::New => app.editor.serif = Some(doc.add_serif_rune()),
                Change::Attach(keys) => {
                    if let Some(base) = active {
                        doc.attach_serif(rune, id, &keys, &base);
                    }
                }
                Change::Mirror(key) => {
                    doc.mirror_serifs(rune, id, &[key]);
                }
                Change::Scale(key, scale) => {
                    doc.scale_serifs(rune, id, &[key], scale);
                }
                Change::Detach(key) => {
                    doc.detach_serifs(rune, id, &[key]);
                }
                Change::Edit(_) | Change::Select(_) => {}
            }
        }
    }
}

/// One serif: its node, its name and what can be done with it.
fn row(
    ui: &mut Ui,
    key: (usize, usize),
    serif: &Serif,
    missing: bool,
    selected: bool,
    locked: bool,
) -> Option<Change> {
    let mut change = None;
    let hit = |name: &str| format!("serif.{}.{}.{name}", key.0, key.1);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        // Keeps the number field as low as the rest of the row.
        ui.spacing_mut().interact_size.y = 20.0;
        let controls = FIELD + 2.0 * BUTTON + 3.0 * theme::space::XXS;
        let width = (ui.available_width() - controls).max(0.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW), Sense::click());
        crate::ui::hits::record(ui, hit("select"), rect);
        if selected || response.hovered() || response.has_focus() {
            let fill = if selected {
                surface::selected()
            } else {
                surface::hover()
            };
            ui.painter().rect_filled(rect, Radius::SM, fill);
        }
        let place = tr!("Path {}", key.0 + 1);
        let text = format!("{place} · {} · {}", key.1 + 1, serif.base);
        let color = if missing {
            ink::rune_orange()
        } else {
            ink::text_strong()
        };
        ui.painter().with_clip_rect(rect).text(
            rect.left_center() + Vec2::new(theme::space::XS, 0.0),
            egui::Align2::LEFT_CENTER,
            text.clone(),
            theme::font(theme::type_scale::CAPTION),
            color,
        );
        let response = response.on_hover_text(if missing {
            tr!("{}: no open contour", serif.base)
        } else {
            text
        });
        if response.clicked() {
            change = Some(Change::Select(key));
        }

        let mut percent = serif.scale * 100.0;
        let response = ui
            .add_enabled_ui(!locked, |ui| {
                widgets::number_input(ui, &mut percent, "%", FIELD)
            })
            .inner
            .on_hover_text(t("Size of the serif in this master"));
        crate::ui::hits::record(ui, hit("scale"), response.rect);
        if response.changed() && percent > 0.0 {
            change = Some(Change::Scale(key, percent / 100.0));
        }
        let mirror = t("Turn to the other side");
        if command_button(
            ui,
            Icon::FlipHorizontal,
            mirror,
            &hit("mirror"),
            !locked,
            BUTTON,
        ) {
            change = Some(Change::Mirror(key));
        }
        let detach = t("Remove serif");
        if command_button(ui, Icon::Close, detach, &hit("detach"), !locked, BUTTON) {
            change = Some(Change::Detach(key));
        }
    });
    change
}
