//! Inspector sections that change the outline: position and size of the
//! selection, filters, components and the layers between the masters.

use eframe::egui::{self, Align as Side, Layout, Sense, Ui, Vec2};

use crate::app::{Tab, RunesApp};
use crate::document::StepName;
use crate::drawing::{around, rotation};
use crate::edits::{around_middle, can_align, selection_box, Align, Filter, Placement};
use crate::filters::{slant, Cap};
use crate::i18n::{t, tn};
use crate::icons::Icon;
use crate::model::{Affine, Component, Layer, LayerKind, Shape};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::fields::{self, TextTarget};
use crate::ui::inspector::{command_button, tool_button};
use crate::ui::widgets;

/// Values of the filter section. They stay while the app runs, so the same
/// filter can be applied to several runes.
#[derive(Clone, Copy, Debug)]
pub struct FilterValues {
    pub offset: f64,
    pub radius: f64,
    pub tolerance: f64,
    pub stroke: f64,
    pub cap: Cap,
    pub slant: f64,
}

impl Default for FilterValues {
    fn default() -> Self {
        Self {
            offset: 10.0,
            radius: 20.0,
            tolerance: 1.0,
            stroke: 60.0,
            cap: Cap::Butt,
            slant: 10.0,
        }
    }
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(theme::type_scale::MICRO))
            .color(ink::faint()),
    );
}

/// Where the selection is, how large it is, and ways to turn and align it.
pub fn selection_section(app: &mut RunesApp, ui: &mut Ui, tab: &Tab, layer: &Layer) {
    ui.horizontal(|ui| {
        widgets::section_label_icon(ui, Icon::Cursor, t("Selection"));
        ui.with_layout(Layout::right_to_left(Side::Center), |ui| {
            let count = tab.selection.len();
            let text = if count == 0 {
                t("Whole drawing").to_string()
            } else {
                tr!("{} {}", count, t(tn(count, "point", "points")))
            };
            widgets::badge(ui, &text, ink::faint());
        });
    });
    let Some(doc) = app.doc.as_mut() else { return };
    let selection = layer.valid_selection(&tab.selection);
    let shown = if selection.is_empty() {
        layer.full_selection()
    } else {
        selection.clone()
    };
    let Some((min, max)) = selection_box(&doc.font, layer, layer.master, &shown) else {
        caption(ui, t("No outlines in this layer"));
        return;
    };
    let locked = doc.is_locked(tab.rune_id, tab.layer_id);
    let size = max.sub(min);
    let (rune, id) = (tab.rune_id, tab.layer_id);

    let field = |ui: &mut Ui, label: &str, hit: &str, value: f64, usable: bool| {
        let mut value = value;
        widgets::field_label(ui, label);
        let response = ui
            .add_enabled_ui(usable && !locked, |ui| widgets::number_input(ui, &mut value, "", 66.0))
            .inner;
        crate::ui::hits::record(ui, hit, response.rect);
        response.changed().then_some(value)
    };
    egui::Grid::new("selection-box")
        .min_col_width(0.0)
        .spacing(Vec2::splat(theme::space::SM))
        .show(ui, |ui| {
            if let Some(x) = field(ui, "X", "selection.x", min.x, true) {
                doc.transform_selected(rune, id, &selection, Some("selection-x"), |(min, _)| {
                    Affine::translate(x - min.x, 0.0)
                });
            }
            if let Some(y) = field(ui, "Y", "selection.y", min.y, true) {
                doc.transform_selected(rune, id, &selection, Some("selection-y"), |(min, _)| {
                    Affine::translate(0.0, y - min.y)
                });
            }
            ui.end_row();
            // Nothing can be stretched that has no extent, and a size of zero
            // could never be undone by typing another one.
            let width = field(ui, t("W"), "selection.width", size.x, size.x > 1e-6);
            if let Some(width) = width.filter(|width| *width > 0.0) {
                doc.transform_selected(rune, id, &selection, Some("selection-width"), |(min, max)| {
                    around(min, Affine::scale(width / (max.x - min.x), 1.0))
                });
            }
            let height = field(ui, t("H"), "selection.height", size.y, size.y > 1e-6);
            if let Some(height) = height.filter(|height| *height > 0.0) {
                doc.transform_selected(rune, id, &selection, Some("selection-height"), |(min, max)| {
                    around(min, Affine::scale(1.0, height / (max.y - min.y)))
                });
            }
            ui.end_row();
        });

    // Corner or smooth, for every selected node at once.
    let nodes: Vec<(usize, usize, bool)> = selection
        .iter()
        .filter_map(|&(shape, node)| match layer.shapes.get(shape) {
            Some(Shape::Path { path }) => Some((shape, node, path.nodes[node].smooth)),
            _ => None,
        })
        .collect();
    if !nodes.is_empty() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::XXS;
            widgets::field_label(ui, t("Node Type"));
            let corner = tr!("{} · {}", t("Corner node"), t("Each handle turns on its own"));
            let smooth = tr!("{} · {}", t("Smooth node"), t("Both handles stay in line"));
            for (want, icon, label, hit) in [
                (false, Icon::NodeCorner, corner, "node_corner"),
                (true, Icon::NodeSmooth, smooth, "node_smooth"),
            ] {
                let active = nodes.iter().all(|(_, _, smooth)| *smooth == want);
                let response = ui
                    .add_enabled_ui(!locked, |ui| widgets::toggle_icon_button(ui, icon, 28.0, active, &label))
                    .inner;
                crate::ui::hits::record(ui, format!("selection.{hit}"), response.rect);
                if !locked && response.clicked() && !active {
                    doc.edit_layer_as(StepName::new("Node Type"), rune, id, |layer| {
                        for &(shape, node, smooth) in &nodes {
                            let Some(Shape::Path { path }) = layer.shapes.get_mut(shape) else {
                                continue;
                            };
                            if want && !smooth {
                                path.toggle_smooth(node);
                            } else if !want {
                                path.nodes[node].smooth = false;
                            }
                        }
                    });
                }
            }
        });
    }

    let quarter = std::f64::consts::FRAC_PI_2;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        let (turn, flip) = (StepName::new("Rotate"), StepName::new("Flip"));
        for (icon, label, hit, change, name) in [
            (Icon::RotateLeft, t("Rotate 90° left"), "rotate_left", rotation(quarter), turn),
            (Icon::RotateRight, t("Rotate 90° right"), "rotate_right", rotation(-quarter), turn),
            (Icon::FlipHorizontal, t("Flip horizontally"), "flip_horizontal", Affine::scale(-1.0, 1.0), flip),
            (Icon::FlipVertical, t("Flip vertically"), "flip_vertical", Affine::scale(1.0, -1.0), flip),
        ] {
            if tool_button(ui, icon, label, hit, !locked) {
                doc.named(name, |doc| {
                    doc.transform_selected(rune, id, &selection, None, |area| around_middle(area, change))
                });
            }
        }
        let round = tr!("{} · {}", t("Round to grid"), t("Move nodes and handles to whole units"));
        if tool_button(ui, Icon::RoundToGrid, &round, "round", !locked) {
            doc.edit_layer_as(StepName::new("Round to grid"), rune, id, |layer| {
                layer.round_selection(&shown, 1.0)
            });
        }
    });
    // A selected anchor clears the node selection, so it lines up on its own.
    let anchor = tab.anchor.filter(|_| selection.is_empty());
    let alignable = !locked && can_align(layer, &selection, anchor);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        for align in Align::ALL {
            let (icon, label, hit) = match align {
                Align::Left => (Icon::AlignLeft, t("Align left edges"), "align_left"),
                Align::Center => (Icon::AlignCenter, t("Align centers horizontally"), "align_center"),
                Align::Right => (Icon::AlignRight, t("Align right edges"), "align_right"),
                Align::Top => (Icon::AlignTop, t("Align top edges"), "align_top"),
                Align::Middle => (Icon::AlignMiddle, t("Align centers vertically"), "align_middle"),
                Align::Bottom => (Icon::AlignBottom, t("Align bottom edges"), "align_bottom"),
            };
            if tool_button(ui, icon, label, hit, alignable) {
                doc.align_selected(rune, id, &selection, anchor, align);
            }
        }
    });
}

/// Filters that work on the selected contours, or on all of them.
pub fn filter_section(app: &mut RunesApp, ui: &mut Ui, tab: &Tab, layer: &Layer) {
    widgets::section_label_icon(ui, Icon::Sparkle, t("Filters"));
    let mut values = app.filter_values;
    let ready = app.doc.as_ref().is_some_and(|doc| !doc.is_locked(tab.rune_id, tab.layer_id))
        && layer.shapes.iter().any(|shape| matches!(shape, Shape::Path { .. }));
    let mut chosen = None;
    let mut lean = false;
    egui::Grid::new("filters")
        .num_columns(3)
        .min_col_width(0.0)
        .spacing(Vec2::splat(theme::space::XS))
        .show(ui, |ui| {
            let row = |ui: &mut Ui, label: &str, hit: &str, value: &mut f64, unit: &str, tip: &str| {
                widgets::field_label(ui, label);
                let response = widgets::number_input(ui, value, unit, 70.0);
                crate::ui::hits::record(ui, format!("filter.{hit}.value"), response.rect);
                let tip = tr!("{} · {}", t("Apply"), tip);
                let clicked = command_button(ui, Icon::Check, &tip, &format!("filter.{hit}"), ready, 26.0);
                ui.end_row();
                clicked
            };
            let tip = t("Makes contours bolder, or lighter with a negative value");
            if row(ui, t("Offset"), "offset", &mut values.offset, "", tip) {
                chosen = Some(Filter::Offset(values.offset));
            }
            let tip = t("Rounds the selected corners, or all of them");
            if row(ui, t("Round corners"), "round", &mut values.radius, "", tip) {
                chosen = Some(Filter::RoundCorners(values.radius));
            }
            let tip = t("Removes nodes; the outline may move by this distance");
            if row(ui, t("Simplify"), "simplify", &mut values.tolerance, "", tip) {
                chosen = Some(Filter::Simplify(values.tolerance));
            }
            let tip = t("Leans the drawing to the right around the baseline");
            if row(ui, t("Slant"), "slant", &mut values.slant, "°", tip) {
                lean = true;
            }
            let tip = t("Turns contours into strokes of this width");
            if row(ui, t("Stroke"), "stroke", &mut values.stroke, "", tip) {
                chosen = Some(Filter::Stroke(values.stroke, values.cap));
            }
        });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        widgets::field_label(ui, t("Stroke ends"));
        for (cap, icon, label, hit) in [
            (Cap::Butt, Icon::LineCapButt, t("Flat"), "flat"),
            (Cap::Square, Icon::LineCapSquare, t("Square"), "square"),
            (Cap::Round, Icon::LineCapRound, t("Round"), "round"),
        ] {
            let response = widgets::toggle_icon_button(ui, icon, 28.0, values.cap == cap, label);
            crate::ui::hits::record(ui, format!("filter.cap.{hit}"), response.rect);
            if response.clicked() {
                values.cap = cap;
            }
        }
    });
    app.filter_values = values;

    let selection = layer.valid_selection(&tab.selection);
    let Some(doc) = app.doc.as_mut() else { return };
    let mut changed = true;
    if let Some(filter) = chosen {
        match doc.apply_filter(tab.rune_id, tab.layer_id, &selection, filter) {
            Some(result) => {
                if let Some(tab) = app.editor.current_mut() {
                    tab.selection = if selection.is_empty() { Vec::new() } else { result };
                    tab.anchor = None;
                }
            }
            None => changed = false,
        }
    } else if lean {
        // Beyond this the drawing is nothing but a line.
        let angle = values.slant.clamp(-80.0, 80.0);
        changed = doc.named(StepName::filter("Slant"), |doc| {
            doc.transform_selected(tab.rune_id, tab.layer_id, &selection, None, |_| slant(angle))
        });
    }
    if !changed {
        app.notify(t("The filter leaves this drawing as it is."));
    }
}

/// Searches a rune and adds it to the layer as a component.
pub fn add_component_row(app: &mut RunesApp, ui: &mut Ui, tab: &Tab) {
    let mut open = app.component_query.is_some();
    ui.horizontal(|ui| {
        widgets::section_label_icon(ui, Icon::Component, t("Components"));
        ui.with_layout(Layout::right_to_left(Side::Center), |ui| {
            let icon = if open { Icon::Close } else { Icon::Plus };
            let response = widgets::icon_button(ui, icon, 22.0, t("Add component"));
            crate::ui::hits::record(ui, "component.add", response.rect);
            if response.clicked() {
                open = !open;
                app.component_query = open.then(String::new);
            }
        });
    });
    let Some(mut query) = app.component_query.take().filter(|_| open) else {
        return;
    };
    let response = widgets::search_input(ui, &mut query, t("Search by name or character"), 200.0);
    crate::ui::hits::record(ui, "component.search", response.rect);
    let Some(doc) = app.doc.as_mut() else { return };
    let Some(name) = doc.rune(tab.rune_id).map(|rune| rune.name.clone()) else {
        return;
    };
    let matches = component_matches(&doc.font, &name, &query, 6);
    let mut chosen = None;
    for base in &matches {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        crate::ui::hits::record(ui, format!("component.pick.{base}"), rect);
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, Radius::SM, surface::hover());
        }
        let character = doc.font.rune_by_name(base).and_then(|rune| rune.codepoints().next());
        let character = character.and_then(char::from_u32).filter(|ch| !ch.is_control());
        ui.painter().text(
            rect.left_center() + Vec2::new(theme::space::SM, 0.0),
            egui::Align2::LEFT_CENTER,
            base,
            theme::font(theme::type_scale::CAPTION),
            ink::text_strong(),
        );
        if let Some(character) = character {
            ui.painter().text(
                rect.right_center() - Vec2::new(theme::space::SM, 0.0),
                egui::Align2::RIGHT_CENTER,
                character,
                theme::font(theme::type_scale::CAPTION),
                ink::muted(),
            );
        }
        if response.clicked() {
            chosen = Some(base.clone());
        }
    }
    if matches.is_empty() {
        caption(ui, t("No rune fits here."));
    }
    let Some(base) = chosen else {
        app.component_query = Some(query);
        return;
    };
    match doc.add_component(tab.rune_id, tab.layer_id, &base) {
        Some(shape) => app.editor.select(vec![(shape, 0)]),
        None => app.notify(t("This layer is locked.")),
    }
}

/// Runes that can be a component of `rune`, the best matches first.
fn component_matches(font: &crate::model::Font, rune: &str, query: &str, limit: usize) -> Vec<String> {
    let query = query.trim();
    let lower = query.to_lowercase();
    let mut chars = query.chars();
    let character = chars.next().filter(|_| chars.next().is_none()).map(u32::from);
    let mut found: Vec<(u8, &str)> = font
        .runes
        .iter()
        .filter_map(|other| {
            let name = other.name.to_lowercase();
            let rank = if other.name == query {
                0
            } else if character.is_some_and(|code| other.codepoints().any(|own| own == code)) {
                1
            } else if name.starts_with(&lower) {
                2
            } else if name.contains(&lower) {
                3
            } else {
                return None;
            };
            Some((rank, other.name.as_str()))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found
        .into_iter()
        .filter(|(_, name)| !font.depends_on(name, rune))
        .take(limit)
        .map(|(_, name)| name.to_string())
        .collect()
}

/// Position, scale and rotation of one component.
pub fn placement_fields(
    app: &mut RunesApp,
    ui: &mut Ui,
    (rune, layer): (u64, u64),
    index: usize,
    component: &Component,
) {
    let mut placement = Placement::of(component.transform);
    let mut changed = false;
    egui::Grid::new(("component-placement", index))
        .min_col_width(0.0)
        .spacing(Vec2::splat(theme::space::XS))
        .show(ui, |ui| {
            let mut field = |ui: &mut Ui, label: &str, hit: &str, value: &mut f64, unit: &str| {
                widgets::field_label(ui, label);
                let response = widgets::number_input(ui, value, unit, 70.0);
                crate::ui::hits::record(ui, format!("component.{index}.{hit}"), response.rect);
                changed |= response.changed();
            };
            field(ui, "X", "x", &mut placement.x, "");
            field(ui, "Y", "y", &mut placement.y, "");
            ui.end_row();
            field(ui, t("W"), "width", &mut placement.width, "%");
            field(ui, t("H"), "height", &mut placement.height, "%");
            ui.end_row();
            field(ui, t("Turn"), "rotation", &mut placement.rotation, "°");
            ui.end_row();
        });
    if let (true, Some(doc)) = (changed, app.doc.as_mut()) {
        doc.place_component(rune, layer, index, placement);
    }
}

/// Buttons that add a layer between the masters.
pub fn design_space_buttons(app: &mut RunesApp, ui: &mut Ui, rune: u64) {
    if app.doc.as_ref().is_none_or(|doc| doc.font.masters.len() < 2) {
        return;
    }
    let alternate = widgets::icon_button(
        ui,
        Icon::Component,
        22.0,
        t("Add alternate layers: another drawing in a part of the design space"),
    );
    crate::ui::hits::record(ui, "layer.add_alternate", alternate.rect);
    let between = widgets::icon_button(
        ui,
        Icon::Interpolate,
        22.0,
        t("Add intermediate layer: corrects the drawing between the masters"),
    );
    crate::ui::hits::record(ui, "layer.add_intermediate", between.rect);
    let Some(doc) = app.doc.as_mut() else { return };
    let added = if alternate.clicked() {
        doc.add_alternate_layers(rune)
    } else if between.clicked() {
        doc.add_intermediate_layer(rune)
    } else {
        return;
    };
    match (added, app.editor.current_mut()) {
        (Some(layer), Some(tab)) => {
            tab.layer_id = layer;
            tab.selection.clear();
            tab.anchor = None;
            tab.guide = None;
        }
        _ => app.notify(t("The masters leave no room for another layer.")),
    }
}

/// Name of the layer, and where in the design space it applies.
pub fn layer_properties(app: &mut RunesApp, ui: &mut Ui, rune: u64, layer: &Layer) {
    if layer.kind == LayerKind::Master {
        return;
    }
    ui.add_space(theme::space::SM);
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Name"));
        let target = TextTarget::LayerName(rune, layer.id);
        let response = fields::text(app, ui, target, t("Layer name"), 150.0);
        crate::ui::hits::record(ui, "layer.name", response.rect);
    });
    let hint = match layer.kind {
        LayerKind::Intermediate => t("Value on each axis, separated by commas: {600} or {600, 90}"),
        LayerKind::Alternate => t("Range on an axis: [wght>=600] or [400<=wght<600]"),
        _ => return,
    };
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Place"));
        let target = TextTarget::LayerCondition(rune, layer.id);
        let response = fields::text(app, ui, target, "", 150.0);
        crate::ui::hits::record(ui, "layer.condition", response.rect);
    });
    caption(ui, hint);
}
