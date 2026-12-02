//! Right-hand inspector used by both the Font View and the Edit View.

use eframe::egui::{
    self, Align, Align2, Color32, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp, Tool};
use crate::boolean::BooleanOp;
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::{
    ComponentSemantic, Guide, GuideAxis, Hint, HintAxis, LayerKind, MetricField, MetricKeyError,
    RuneColor, VerticalMetric,
};
use crate::render;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

pub fn font_panel(app: &mut RunesApp, ui: &mut Ui) {
    let lite = app.workspace_lite();
    let Some(doc) = &app.doc else { return };
    let selected = app.font_view.selected.clone();
    let ids: Vec<u64> = if app.mode == crate::app::Mode::Edit {
        app.editor
            .current()
            .map(|t| vec![t.rune_id])
            .unwrap_or_default()
    } else {
        selected
    };

    if ids.len() > 1 {
        multi_selection(app, ui, &ids);
        return;
    }
    let Some(&id) = ids.first() else {
        empty_state(ui);
        return;
    };
    let Some(rune) = doc.font.runes.iter().find(|r| r.id == id) else {
        empty_state(ui);
        return;
    };
    let font = doc.font.clone();
    let master = doc.active_master;
    let rune = rune.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(crate::ui::fontview::content_width(ui.available_width()));
            preview_card(ui, &font, &rune, master, lite);

            ui.add_space(theme::space::LG);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(t("Rune"))
                        .font(theme::font_bold(theme::type_scale::BODY))
                        .color(ink::text_strong()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::badge(ui, &rune.unicode_string(), ink::muted());
                });
            });

            let mut name = rune.name.clone();
            let mut unicode = rune
                .unicode
                .map(|cp| format!("{:04X}", cp))
                .unwrap_or_default();
            let mut width = rune.master_layer(master).map(|l| l.width).unwrap_or(0.0);
            let mut lsb = rune.master_layer(master).map(|l| l.lsb).unwrap_or(0.0);
            let width_keyed = !rune.width_key.trim().is_empty();
            let lsb_keyed = !rune.lsb_key.trim().is_empty();
            let mut left_group = rune.left_group.clone();
            let mut right_group = rune.right_group.clone();
            let mut mutation = false;

            labelled_icon(ui, Icon::Text, t("Name"), |ui| {
                let response = widgets::text_input(ui, &mut name, t("Rune name"), 170.0);
                crate::ui::hits::record(ui, "inspector.rune_name", response.rect);
                if response.lost_focus() {
                    mutation = true;
                }
            });
            labelled_icon(ui, Icon::Hash, t("Unicode"), |ui| {
                if widgets::text_input(ui, &mut unicode, "0041", 80.0).lost_focus() {
                    mutation = true;
                }
            });
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                widgets::field_label_icon(ui, Icon::Width, t("Width"));
                let width_response = ui
                    .add_enabled_ui(!width_keyed, |ui| {
                        widgets::number_input(ui, &mut width, "", 62.0)
                    })
                    .inner;
                if width_response.changed() {
                    mutation = true;
                }
                if width_keyed {
                    width_response.on_hover_text(t("Set by a metric key"));
                }
                ui.add_space(theme::space::MD);
                widgets::field_label_icon(ui, Icon::Sidebearing, t("LSB"));
                let lsb_response = ui
                    .add_enabled_ui(!lsb_keyed, |ui| {
                        widgets::number_input(ui, &mut lsb, "", 48.0)
                    })
                    .inner;
                if lsb_response.changed() {
                    mutation = true;
                }
                if lsb_keyed {
                    lsb_response.on_hover_text(t("Set by a metric key"));
                }
            });

            ui.add_space(theme::space::XS);
            labelled_icon(ui, Icon::Kerning, t("Kerning"), |ui| {
                if widgets::text_input(ui, &mut left_group, t("left group"), 72.0).lost_focus() {
                    mutation = true;
                }
                if widgets::text_input(ui, &mut right_group, t("right group"), 72.0).lost_focus() {
                    mutation = true;
                }
            });

            ui.add_space(theme::space::XS);
            widgets::field_label_icon(ui, Icon::Palette, t("Colour"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::XS;
                for color in RuneColor::ALL {
                    let selected = rune.color == color;
                    let response = widgets::color_swatch(ui, widgets::rune_color(color), selected);
                    if response.clicked() {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.snapshot();
                            if let Some(rune) = doc.rune_mut(id) {
                                rune.color = color;
                            }
                            doc.touch();
                        }
                    }
                }
            });

            ui.add_space(theme::space::MD);
            let mut category = rune.category;
            labelled_icon(ui, Icon::Tag, t("Category"), |ui| {
                egui::ComboBox::from_id_salt("inspector-category")
                    .selected_text(category.label())
                    .width(132.0)
                    .show_ui(ui, |ui| {
                        for option in crate::model::Category::ALL {
                            ui.selectable_value(&mut category, option, option.label());
                        }
                    });
            });
            if category != rune.category {
                mutation = true;
            }

            if mutation {
                if let Some(doc) = app.doc.as_mut() {
                    doc.snapshot();
                    let parsed_unicode = u32::from_str_radix(unicode.trim_start_matches("U+"), 16)
                        .ok()
                        .filter(|cp| char::from_u32(*cp).is_some());
                    let new_width = width.max(0.0);
                    if let Some(rune) = doc.rune_mut(id) {
                        let trimmed = name.trim().to_string();
                        if !trimmed.is_empty() {
                            rune.name = trimmed;
                        }
                        let unicode_changed = rune.unicode != parsed_unicode;
                        rune.unicode = parsed_unicode;
                        rune.left_group = left_group.clone();
                        rune.right_group = right_group.clone();
                        rune.set_category(category);
                        if unicode_changed {
                            crate::glyphsets::assign_unicode_info(rune);
                        }
                        for layer in &mut rune.layers {
                            if layer.kind == LayerKind::Master {
                                layer.width = new_width;
                                layer.lsb = lsb;
                            }
                        }
                    }
                    doc.align_metric_keys();
                    doc.touch();
                }
            }

            ui.add_space(theme::space::LG);
            ui.horizontal(|ui| {
                if widgets::button(ui, t("Edit Rune"), widgets::ButtonKind::Primary).clicked() {
                    app.open_in_editor(id);
                }
                if widgets::button(ui, t("Duplicate"), widgets::ButtonKind::Secondary).clicked() {
                    app.font_view.selected = vec![id];
                    app.actions.push(Action::Duplicate);
                }
            });

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::XS);
            widgets::section_label_icon(ui, Icon::Layers, if lite { t("Paths") } else { t("Paths & layers") });
            let (paths, points, components) = rune
                .master_layer(master)
                .map(|l| {
                    let components = l
                        .shapes
                        .iter()
                        .filter(|s| matches!(s, crate::model::Shape::Component { .. }))
                        .count();
                    (l.path_count(), l.point_count(), components)
                })
                .unwrap_or((0, 0, 0));
            info_row_icon(ui, Icon::Node, t("Contours"), &paths.to_string());
            info_row_icon(ui, Icon::Dot, t("Points"), &points.to_string());
            info_row_icon(ui, Icon::Component, t("Components"), &components.to_string());
            if !lite {
                info_row_icon(ui, Icon::Layers, t("Layers"), &rune.layers.len().to_string());
            }

            if !rune.note.is_empty() {
                ui.add_space(theme::space::MD);
                widgets::section_label_icon(ui, Icon::Document, t("Note"));
                ui.label(
                    egui::RichText::new(&rune.note)
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::muted()),
                );
            }
            ui.add_space(theme::space::XL);
        });
}

pub fn edit_panel(app: &mut RunesApp, ui: &mut Ui) {
    let lite = app.workspace_lite();
    let Some(tab) = app.editor.current().cloned() else {
        empty_state(ui);
        return;
    };
    let Some(doc) = &app.doc else { return };
    let Some(rune) = doc.font.runes.iter().find(|r| r.id == tab.rune_id) else {
        return;
    };
    let font = doc.font.clone();
    let master = doc.active_master;
    let rune = rune.clone();
    let layer = doc.layer(tab.rune_id, tab.layer_id).cloned();
    let layer_name = layer.as_ref().map(|l| l.name.clone()).unwrap_or_default();
    let layer_kind = layer.as_ref().map(|l| l.kind).unwrap_or(LayerKind::Master);

    let scroll = ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    let scroll = if let Some(offset) = app.screenshot_scroll_inspector {
        scroll.vertical_scroll_offset(offset)
    } else {
        scroll
    };
    scroll.show(ui, |ui| {
        ui.set_max_width(crate::ui::fontview::content_width(ui.available_width()));
        preview_card(ui, &font, &rune, master, lite);
        ui.add_space(theme::space::LG);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&rune.name)
                    .font(theme::font_bold(theme::type_scale::SMALL))
                    .color(ink::text_strong()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::badge(ui, &rune.unicode_string(), ink::muted());
            });
        });
        ui.add_space(theme::space::XXS);
        ui.label(
            egui::RichText::new(format!("{} · {}", layer_name, layer_kind.label()))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );

        if !lite {
            component_semantics_section(app, ui, tab.rune_id, tab.layer_id, layer.as_ref());
        }

        ui.add_space(theme::space::LG);
        widgets::section_label_icon(ui, Icon::Ruler, t("Metrics"));
        let mut width = layer.as_ref().map(|l| l.width).unwrap_or(500.0);
        let mut lsb = layer.as_ref().map(|l| l.lsb).unwrap_or(0.0);
        let width_keyed = !rune.width_key.trim().is_empty();
        let lsb_keyed = !rune.lsb_key.trim().is_empty();
        let mut changed_width = false;
        ui.horizontal(|ui| {
            widgets::field_label(ui, t("Width"));
            let width_response = ui
                .add_enabled_ui(!width_keyed, |ui| {
                    widgets::number_input(ui, &mut width, "", 66.0)
                })
                .inner;
            if width_response.changed() {
                changed_width = true;
            }
            if width_keyed {
                width_response.on_hover_text(t("Set by a metric key"));
            }
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("LSB"));
            let lsb_response = ui
                .add_enabled_ui(!lsb_keyed, |ui| {
                    widgets::number_input(ui, &mut lsb, "", 48.0)
                })
                .inner;
            if lsb_response.changed() {
                changed_width = true;
            }
            if lsb_keyed {
                lsb_response.on_hover_text(t("Set by a metric key"));
            }
        });
        if changed_width {
            if let Some(doc) = app.doc.as_mut() {
                doc.set_metrics(tab.rune_id, tab.layer_id, width, lsb);
            }
        }

        metric_keys_section(app, ui, &rune, master);
        vertical_metrics_section(app, ui, &font, master);

        ui.add_space(theme::space::MD);
        widgets::section_label_icon(ui, Icon::Cursor, t("Selection"));
        let selection = tab.selection.len();
        if selection == 0 {
            ui.label(
                egui::RichText::new(t("Nothing selected"))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
        } else {
            info_row(ui, t("Points"), &selection.to_string());
            if selection >= 2 {
                if let Some(layer) = &layer {
                    let mut min = crate::model::P::new(f64::MAX, f64::MAX);
                    let mut max = crate::model::P::new(f64::MIN, f64::MIN);
                    for (si, ni) in &tab.selection {
                        if let Some(crate::model::Shape::Path { path }) = layer.shapes.get(*si) {
                            if let Some(node) = path.nodes.get(*ni) {
                                min.x = min.x.min(node.pos.x);
                                min.y = min.y.min(node.pos.y);
                                max.x = max.x.max(node.pos.x);
                                max.y = max.y.max(node.pos.y);
                            }
                        }
                    }
                    if min.x <= max.x {
                        info_row(
                            ui,
                            t("Size"),
                            &format!("{} × {}", (max.x - min.x).round(), (max.y - min.y).round()),
                        );
                    }
                }
            }
            ui.horizontal(|ui| {
                if widgets::button(ui, t("Delete"), widgets::ButtonKind::Ghost).clicked() {
                    app.actions.push(Action::Delete);
                }
            });
        }

        let boolean_count = {
            let mut shapes: Vec<usize> = tab.selection.iter().map(|(shape, _)| *shape).collect();
            shapes.sort_unstable();
            shapes.dedup();
            shapes.retain(|index| {
                matches!(
                    layer.as_ref().and_then(|l| l.shapes.get(*index)),
                    Some(crate::model::Shape::Path { path })
                        if path.closed && path.nodes.len() >= 3
                )
            });
            shapes.len()
        };
        let boolean_ready = boolean_count >= 2;
        ui.add_space(theme::space::LG);
        widgets::hairline(ui);
        ui.add_space(theme::space::XS);
        ui.horizontal(|ui| {
            widgets::section_label_icon(ui, Icon::Node, t("Path Operations"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::badge(
                    ui,
                    &tr!(
                        "{} {}",
                        boolean_count,
                        t(tn(boolean_count, "closed path", "closed paths"))
                    ),
                    ink::faint(),
                );
            });
        });
        let mut chosen = None;
        let mut overlap_chosen = false;
        let mut fit_chosen = false;
        let mut direction_chosen = false;
        let overlap_ready = app.remove_overlap_ready();
        let fit_ready = app.fit_curve_ready();
        let direction_targets = app.path_direction_targets();
        let direction_ready = !direction_targets.is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::SM;
            for (op, icon, label, tip, hit) in [
                (
                    BooleanOp::Union,
                    Icon::BooleanUnion,
                    t("Union"),
                    t("Merge the selected paths into one shape"),
                    "union",
                ),
                (
                    BooleanOp::Subtract,
                    Icon::BooleanSubtract,
                    t("Subtract"),
                    t("Remove the other selected paths from the first one"),
                    "subtract",
                ),
                (
                    BooleanOp::Intersect,
                    Icon::BooleanIntersect,
                    t("Intersect"),
                    t("Keep only the area shared by the selected paths"),
                    "intersect",
                ),
                (
                    BooleanOp::Exclude,
                    Icon::BooleanExclude,
                    t("Exclude"),
                    t("Keep only the areas that do not overlap"),
                    "exclude",
                ),
            ] {
                if boolean_button(
                    ui,
                    icon,
                    label,
                    tip,
                    boolean_ready,
                    hit,
                    t("Select at least two closed paths."),
                ) {
                    chosen = Some(op);
                }
            }
            ui.add_space(theme::space::XS);
            if boolean_button(
                ui,
                Icon::RemoveOverlap,
                t("Remove Overlap"),
                t("Merge overlapping contours into clean outlines"),
                overlap_ready,
                "remove_overlap",
                t("Select at least one closed path."),
            ) {
                overlap_chosen = true;
            }
            ui.add_space(theme::space::XS);
            if boolean_button(
                ui,
                Icon::FitCurve,
                t("Fit Curve"),
                t("Fit or refit the selected segments as smooth Bézier curves"),
                fit_ready,
                "fit_curve",
                t("Select at least one segment (two adjacent nodes)."),
            ) {
                fit_chosen = true;
            }
            ui.add_space(theme::space::XS);
            if boolean_button(
                ui,
                Icon::ReverseDirection,
                t("Reverse Direction"),
                t("Flip the selected contours while keeping their geometry"),
                direction_ready,
                "reverse_direction",
                t("Select at least one path with two nodes."),
            ) {
                direction_chosen = true;
            }
        });
        if let Some(op) = chosen {
            app.actions.push(Action::Boolean(op));
        }
        if overlap_chosen {
            app.actions.push(Action::RemoveOverlap);
        }
        if fit_chosen {
            app.actions.push(Action::FitCurve);
        }
        if direction_chosen {
            app.actions.push(Action::ReverseDirection);
        }
        let (hint, hint_accent): (String, bool) = if boolean_ready {
            (t("The first selected path is the base.").to_string(), false)
        } else if fit_ready {
            (
                t("Selected segments get smooth Bézier handles.").to_string(),
                false,
            )
        } else if direction_ready {
            let closed: Vec<bool> = direction_targets
                .iter()
                .filter_map(|(_, clockwise)| *clockwise)
                .collect();
            let direction = if closed.len() == direction_targets.len() {
                if closed.iter().all(|clockwise| *clockwise) {
                    t("clockwise")
                } else if closed.iter().all(|clockwise| !*clockwise) {
                    t("counter-clockwise")
                } else {
                    t("mixed directions")
                }
            } else if direction_targets.len() == 1 && closed.is_empty() {
                t("open contour")
            } else {
                t("mixed directions")
            };
            (
                tr!(
                    "{} {} · {}",
                    direction_targets.len(),
                    t(tn(direction_targets.len(), "contour", "contours")),
                    direction
                ),
                false,
            )
        } else if overlap_ready {
            (t("Scope: selection or whole layer.").to_string(), false)
        } else {
            (
                t("Select at least one path with two nodes.").to_string(),
                true,
            )
        };
        ui.label(
            egui::RichText::new(hint)
                .font(theme::font(theme::type_scale::MICRO))
                .color(if hint_accent {
                    ink::accent_ink()
                } else {
                    ink::faint()
                }),
        );

        ui.add_space(theme::space::LG);
        widgets::hairline(ui);
        ui.add_space(theme::space::XS);
        ui.horizontal(|ui| {
            widgets::section_label_icon(ui, Icon::Anchor, t("Anchors"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(index) = app.editor.current().and_then(|t| t.anchor) {
                    if widgets::icon_button(ui, Icon::Trash, 22.0, t("Delete anchor")).clicked() {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.remove_anchor(tab.rune_id, tab.layer_id, index);
                        }
                        if let Some(tab) = app.editor.current_mut() {
                            tab.anchor = None;
                        }
                    }
                }
            });
        });
        let anchors = layer
            .as_ref()
            .map(|layer| layer.anchors.clone())
            .unwrap_or_default();
        if anchors.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    "No anchors. Pick the anchor tool (A) and click the canvas.",
                ))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
            );
        } else {
            let mut selected_anchor = app.editor.current().and_then(|tab| tab.anchor);
            for (index, anchor) in anchors.iter().enumerate() {
                let active = selected_anchor == Some(index);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                crate::ui::hits::record(ui, format!("anchor.{index}"), rect);
                if active || response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, Radius::SM, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                let label = if anchor.name.is_empty() {
                    format!("{} {}", t("Anchor"), index + 1)
                } else {
                    anchor.name.clone()
                };
                ui.painter().text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    theme::font(theme::type_scale::CAPTION),
                    if active || response.has_focus() {
                        ink::text_strong()
                    } else {
                        ink::muted()
                    },
                );
                ui.painter().text(
                    Pos2::new(rect.right() - 6.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{}, {}", anchor.pos.x.round(), anchor.pos.y.round()),
                    theme::font(theme::type_scale::MICRO),
                    if active { ink::muted() } else { ink::faint() },
                );
                if response.clicked() {
                    selected_anchor = Some(index);
                    if let Some(tab) = app.editor.current_mut() {
                        tab.anchor = Some(index);
                        tab.selection.clear();
                    }
                }
            }

            if let Some(index) = selected_anchor {
                if let Some(anchor) = anchors.get(index) {
                    ui.add_space(theme::space::XS);
                    let mut name = anchor.name.clone();
                    ui.horizontal(|ui| {
                        widgets::field_label(ui, t("Name"));
                        if widgets::text_input(ui, &mut name, t("Anchor name"), 150.0).lost_focus()
                            && name != anchor.name
                        {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.snapshot();
                                doc.rename_anchor(tab.rune_id, tab.layer_id, index, &name);
                            }
                        }
                    });
                    let mut x = anchor.pos.x;
                    let mut y = anchor.pos.y;
                    let mut moved = false;
                    ui.horizontal(|ui| {
                        widgets::field_label(ui, "X");
                        if widgets::number_input(ui, &mut x, "", 62.0).changed() {
                            moved = true;
                        }
                        ui.add_space(theme::space::SM);
                        widgets::field_label(ui, "Y");
                        if widgets::number_input(ui, &mut y, "", 62.0).changed() {
                            moved = true;
                        }
                    });
                    if moved {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.snapshot();
                            doc.move_anchor(
                                tab.rune_id,
                                tab.layer_id,
                                index,
                                crate::model::P::new(x, y),
                            );
                        }
                    }
                }
            }
        }

        if !lite {
            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                widgets::section_label_icon(ui, Icon::Layers, t("Layers"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Minus, 22.0, t("Remove layer")).clicked() {
                        app.actions.push(Action::RemoveLayer);
                    }
                    if widgets::icon_button(ui, Icon::Plus, 22.0, t("Add backup layer")).clicked() {
                        app.actions.push(Action::AddBackupLayer);
                    }
                });
            });
    
            let active_layer = tab.layer_id;
            let mut toggle_mask: Option<(u64, bool)> = None;
            let mut toggle_visible: Option<(u64, bool)> = None;
            // The JSON layer list runs bottom to top; the inspector shows the
            // topmost layer first so masks sit above the rows they clip.
            for layer in rune.layers.iter().rev() {
                let is_master_layer = layer.kind == LayerKind::Master;
                let active = layer.id == active_layer;
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                let mask_rect = Rect::from_center_size(
                    Pos2::new(rect.right() - 15.0, rect.center().y),
                    Vec2::splat(20.0),
                );
                let mask_tip = if layer.mask {
                    t("Remove mask")
                } else {
                    t("Use as mask")
                };
                let mask_response = ui
                    .interact(
                        mask_rect,
                        egui::Id::new(("layer-mask", layer.id)),
                        Sense::hover(),
                    )
                    .on_hover_text(mask_tip);
                crate::ui::hits::record(ui, format!("layer.mask.{}", layer.id), mask_rect);
                let eye_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 11.0, rect.center().y),
                    Vec2::splat(18.0),
                );
                let eye_tip = if layer.visible {
                    t("Hide layer")
                } else {
                    t("Show layer")
                };
                let eye_response = ui
                    .interact(
                        eye_rect,
                        egui::Id::new(("layer-visible", layer.id)),
                        Sense::click(),
                    )
                    .on_hover_text(eye_tip);
                crate::ui::hits::record(ui, format!("layer.visible.{}", layer.id), eye_rect);
                if eye_response.clicked() {
                    toggle_visible = Some((layer.id, !layer.visible));
                }
                if eye_response.hovered() {
                    ui.painter()
                        .rect_filled(eye_rect.shrink(1.0), Radius::SM, surface::hover());
                }
                if active || response.has_focus() {
                    ui.painter()
                        .rect_filled(rect, Radius::SM, surface::selected());
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, Radius::SM, surface::hover());
                }
                if layer.mask {
                    ui.painter()
                        .rect_filled(mask_rect.shrink(1.0), Radius::SM, surface::selected());
                }
                if layer.mask || mask_response.hovered() || response.hovered() {
                    icons::paint(
                        ui.painter(),
                        mask_rect.shrink(3.4),
                        Icon::Mask,
                        if layer.mask {
                            ink::accent_ink()
                        } else {
                            ink::icon_muted()
                        },
                        1.5,
                    );
                }
                icons::paint(
                    ui.painter(),
                    eye_rect.shrink(2.8),
                    if layer.visible {
                        Icon::Eye
                    } else {
                        Icon::EyeOff
                    },
                    if layer.visible {
                        ink::text_strong()
                    } else {
                        ink::faint()
                    },
                    1.45,
                );
                let text_color = if active {
                    ink::text_strong()
                } else {
                    ink::muted()
                };
                let kind_icon = layer_kind_icon(layer.kind);
                let kind_color = if layer.kind == LayerKind::Color {
                    layer
                        .color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .unwrap_or(ink::faint())
                } else if layer.visible {
                    text_color
                } else {
                    ink::faint()
                };
                let kind_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 29.0, rect.center().y),
                    Vec2::splat(12.0),
                );
                icons::paint(
                    ui.painter(),
                    kind_rect,
                    kind_icon,
                    kind_color,
                    1.5,
                );
                ui.interact(
                    kind_rect.expand(2.0),
                    egui::Id::new(("layer-kind", layer.id)),
                    Sense::hover(),
                )
                .on_hover_text(layer.kind.label());
                let indent = 44.0;
                ui.painter().text(
                    Pos2::new(rect.left() + indent, rect.center().y),
                    Align2::LEFT_CENTER,
                    &layer.name,
                    if is_master_layer {
                        theme::font_bold(theme::type_scale::LABEL)
                    } else {
                        theme::font(theme::type_scale::LABEL)
                    },
                    text_color,
                );
                if layer.mask {
                    ui.painter().text(
                        Pos2::new(rect.right() - 34.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        t("Mask"),
                        theme::font(theme::type_scale::TINY),
                        ink::accent_deep(),
                    );
                } else {
                    ui.painter().text(
                        Pos2::new(rect.right() - 34.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        layer.kind.label(),
                        theme::font(theme::type_scale::TINY),
                        if active { ink::muted() } else { ink::faint() },
                    );
                }
                if response.clicked() {
                    let on_mask = response
                        .interact_pointer_pos()
                        .map(|pos| mask_rect.contains(pos))
                        .unwrap_or(false);
                    if on_mask {
                        toggle_mask = Some((layer.id, !layer.mask));
                    } else if eye_rect.contains(
                        response.interact_pointer_pos().unwrap_or(Pos2::ZERO),
                    ) {
                        toggle_visible = Some((layer.id, !layer.visible));
                    } else if let Some(tab) = app.editor.current_mut() {
                        tab.layer_id = layer.id;
                        tab.selection.clear();
                        tab.anchor = None;
                        tab.guide = None;
                    }
                }
            }
            if let Some((layer_id, mask)) = toggle_mask {
                if let Some(doc) = app.doc.as_mut() {
                    doc.set_layer_mask(tab.rune_id, layer_id, mask);
                }
            }
            if let Some((layer_id, visible)) = toggle_visible {
                if let Some(doc) = app.doc.as_mut() {
                    doc.set_layer_visible(tab.rune_id, layer_id, visible);
                }
            }
            if let Some(active) = &layer {
                if active.mask {
                    let index = rune
                        .layers
                        .iter()
                        .position(|l| l.id == active.id)
                        .unwrap_or(0);
                    let has_below = rune.layers[..index].iter().any(|l| {
                        l.visible && l.master == master && l.kind != LayerKind::Background && !l.mask
                    });
                    let hint = if !has_below {
                        Some(t("A mask on the bottom layer has nothing to clip."))
                    } else if active.shapes.is_empty() {
                        Some(t("An empty mask hides all layers below."))
                    } else {
                        None
                    };
                    if let Some(hint) = hint {
                        ui.add_space(theme::space::XS);
                        ui.label(
                            egui::RichText::new(hint)
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::accent_ink()),
                        );
                    }
                }
            }
    
            if let Some(active) = &layer {
                if active.kind == LayerKind::Color {
                    ui.add_space(theme::space::MD);
                    ui.horizontal(|ui| {
                        widgets::field_label_icon(ui, Icon::Palette, t("Fill"));
                        let current = active.color.clone().unwrap_or_default();
                        for color in RuneColor::ALL.into_iter().filter(|c| *c != RuneColor::None) {
                            let Some([r, g, b]) = color.rgb() else {
                                continue;
                            };
                            let hex = format!("#{r:02x}{g:02x}{b:02x}");
                            let (rect, response) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::click());
                            let selected = current.eq_ignore_ascii_case(&hex);
                            ui.painter().circle_filled(
                                rect.center(),
                                if selected { 7.0 } else { 6.0 },
                                Color32::from_rgb(r, g, b),
                            );
                            if selected {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    8.0,
                                    Stroke::new(1.5_f32, ink::text_strong()),
                                );
                            } else if response.has_focus() {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    8.0,
                                    Stroke::new(1.5_f32, ink::accent_ink()),
                                );
                            }
                            let response = response.on_hover_text(&hex);
                            crate::ui::hits::record(ui, format!("inspector.color.{hex}"), response.rect);
                            if response.clicked() {
                                if let Some(doc) = app.doc.as_mut() {
                                    doc.set_layer_color(tab.rune_id, active.id, &hex);
                                }
                            }
                        }
                    });
                }

            }
        }

        ui.add_space(theme::space::LG);
        widgets::section_label_icon(ui, Icon::Node, t("Contours"));
        if let Some(layer) = &layer {
            let selected_shapes: Vec<usize> = {
                let mut shapes: Vec<usize> =
                    tab.selection.iter().map(|(shape, _)| *shape).collect();
                shapes.sort_unstable();
                shapes.dedup();
                shapes
            };
            let mut index = 0;
            for shape in &layer.shapes {
                match shape {
                    crate::model::Shape::Path { path } => {
                        let selected = selected_shapes.contains(&index);
                        let label = tr!("Path {}", index + 1);
                        let value = tr!(
                            "{} pts · {}",
                            path.nodes.len(),
                            t(if path.closed { "closed" } else { "open" })
                        );
                        if contour_row(ui, &label, &value, selected, index) {
                            if let Some(current) = app.editor.current_mut() {
                                if current.rune_id == tab.rune_id && current.layer_id == layer.id {
                                    current.selection =
                                        (0..path.nodes.len()).map(|node| (index, node)).collect();
                                    current.anchor = None;
                                }
                            }
                            app.editor.tool = Tool::Select;
                        }
                    }
                    crate::model::Shape::Component { component } => {
                        info_row(ui, t("Component"), &component.base);
                    }
                }
                index += 1;
            }
            if layer.shapes.is_empty() {
                ui.label(
                    egui::RichText::new(t("No outlines in this layer"))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
            }
        }

        if !lite {
            if let Some(active) = &layer {
                ui.add_space(theme::space::LG);
                widgets::section_label_icon(ui, Icon::Hinting, t("Hinting"));
                let mut remove = None;
                if active.hints.is_empty() {
                    ui.label(
                        egui::RichText::new(t("No manual hints. Export snaps the nearest edges to the grid."))
                            .font(theme::font(theme::type_scale::MICRO))
                            .color(ink::muted()),
                    );
                }
                for (index, hint) in active.hints.iter().enumerate() {
                    let mut position = hint.position;
                    let mut width = hint.width;
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(hint.axis.label())
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::muted()),
                        );
                        if widgets::number_input(ui, &mut position, "", 58.0).changed() {
                            changed = true;
                        }
                        ui.label(
                            egui::RichText::new(t("width"))
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::faint()),
                        );
                        if widgets::number_input(ui, &mut width, "", 52.0).changed() {
                            changed = true;
                        }
                        let remove_button =
                            widgets::icon_button(ui, Icon::Minus, 20.0, t("Remove hint"));
                        crate::ui::hits::record(
                            ui,
                            format!("inspector.hint.remove.{index}"),
                            remove_button.rect,
                        );
                        if remove_button.clicked() {
                            remove = Some(index);
                        }
                    });
                    if changed {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.update_hint(
                                tab.rune_id,
                                active.id,
                                index,
                                Hint::new(hint.axis, position, width),
                            );
                        }
                    }
                }
                if let Some(index) = remove {
                    if let Some(doc) = app.doc.as_mut() {
                        doc.remove_hint(tab.rune_id, active.id, index);
                    }
                }
                let (x, y) = active
                    .bbox()
                    .map(|(min, max)| ((min.x + max.x) * 0.5, (min.y + max.y) * 0.5))
                    .unwrap_or((0.0, 0.0));
                ui.horizontal(|ui| {
                    let horizontal =
                        widgets::button(ui, t("Add H stem"), widgets::ButtonKind::Secondary);
                    crate::ui::hits::record(ui, "inspector.hint.add_h", horizontal.rect);
                    if horizontal.clicked() {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.add_hint(
                                tab.rune_id,
                                active.id,
                                Hint::new(HintAxis::Horizontal, y, 50.0),
                            );
                        }
                    }
                    let vertical = widgets::button(ui, t("Add V stem"), widgets::ButtonKind::Secondary);
                    crate::ui::hits::record(ui, "inspector.hint.add_v", vertical.rect);
                    if vertical.clicked() {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.add_hint(
                                tab.rune_id,
                                active.id,
                                Hint::new(HintAxis::Vertical, x, 50.0),
                            );
                        }
                    }
                });
            }
        }

        ui.add_space(theme::space::LG);
        background_section(
            app,
            ui,
            tab.rune_id,
            tab.layer_id,
            layer.as_ref(),
            &font,
            master,
        );

        ui.add_space(theme::space::LG);
        guides_section(
            app,
            ui,
            tab.rune_id,
            tab.layer_id,
            layer.as_ref(),
            &font,
            master,
        );

        ui.add_space(theme::space::MD);
        ui.horizontal(|ui| {
            if widgets::button(ui, t("Tidy up"), widgets::ButtonKind::Ghost).clicked() {
                app.actions.push(Action::TidyPaths);
            }
            if widgets::button(ui, t("Correct direction"), widgets::ButtonKind::Ghost).clicked() {
                app.actions.push(Action::CorrectDirection);
            }
        });
        ui.add_space(theme::space::XL);
    });
}

fn multi_selection(app: &mut RunesApp, ui: &mut Ui, ids: &[u64]) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.set_max_width(crate::ui::fontview::content_width(ui.available_width()));
            ui.label(
                egui::RichText::new(tr!("{} runes selected", ids.len()))
                    .font(theme::font_bold(theme::type_scale::HEADING))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(t("Changes apply to every selected rune."))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
            ui.add_space(theme::space::LG);
            widgets::section_label_icon(ui, Icon::Width, t("Batch width"));
            let mut width = 500.0;
            let mut apply = false;
            ui.horizontal(|ui| {
                if widgets::number_input(ui, &mut width, t("units"), 90.0).changed() {
                    apply = true;
                }
            });
            let _ = apply;
            ui.add_space(theme::space::LG);
            if widgets::button(ui, t("Duplicate selection"), widgets::ButtonKind::Secondary)
                .clicked()
            {
                app.actions.push(Action::Duplicate);
            }
            ui.add_space(theme::space::SM);
            if widgets::button(ui, t("Delete selection"), widgets::ButtonKind::Ghost).clicked() {
                app.actions.push(Action::Delete);
            }
            ui.add_space(theme::space::XXL);
            widgets::section_label_icon(ui, Icon::Grid, t("Glyphs"));
            for id in ids.iter().take(40) {
                if let Some(doc) = &app.doc {
                    if let Some(rune) = doc.font.runes.iter().find(|r| r.id == *id) {
                        info_row(ui, &rune.name, &rune.unicode_string());
                    }
                }
            }
        });
}

/// Tracing image controls for the active layer.
fn background_section(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune_id: u64,
    layer_id: u64,
    layer: Option<&crate::model::Layer>,
    font: &crate::model::Font,
    master: usize,
) {
    let Some(layer) = layer else { return };
    widgets::section_label_icon(ui, Icon::Image, t("Background image"));
    let Some(image) = layer.background.clone() else {
        ui.label(
            egui::RichText::new(t("Place a scan or sketch behind the outlines."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        ui.add_space(theme::space::XS);
        if widgets::button(ui, t("Load image…"), widgets::ButtonKind::Secondary).clicked() {
            app.actions.push(Action::LoadBackgroundImage);
        }
        return;
    };

    let texture = app.background_images.get(ui.ctx(), &image.path);
    let file_name = std::path::Path::new(&image.path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| image.path.clone());
    let shown = if file_name.chars().count() > 26 {
        let mut short: String = file_name.chars().take(25).collect();
        short.push('…');
        short
    } else {
        file_name
    };
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(shown)
                .font(theme::font_bold(theme::type_scale::LABEL))
                .color(ink::text()),
        )
        .on_hover_text(&image.path);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Trash, 22.0, t("Remove image")).clicked() {
                app.actions.push(Action::RemoveBackgroundImage);
            }
            if widgets::icon_button(ui, Icon::Folder, 22.0, t("Replace image")).clicked() {
                app.actions.push(Action::LoadBackgroundImage);
            }
        });
    });
    match &texture {
        Ok(texture) => {
            ui.label(
                egui::RichText::new(format!("{} × {} px", texture.size[0], texture.size[1]))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        }
        Err(error) => {
            ui.label(
                egui::RichText::new(t("Image file not found"))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::danger()),
            )
            .on_hover_text(error);
        }
    }
    ui.add_space(theme::space::XXS);

    let mut visible = image.visible;
    if widgets::checkbox(ui, &mut visible, t("Show image")).changed() {
        if let Some(doc) = app.doc.as_mut() {
            doc.update_background_image(rune_id, layer_id, |image| image.visible = visible);
        }
    }
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Opacity"));
        let mut opacity = (image.opacity as f64 * 100.0).clamp(0.0, 100.0);
        if ui
            .add(
                egui::Slider::new(&mut opacity, 5.0..=100.0)
                    .show_value(false)
                    .trailing_fill(true),
            )
            .changed()
        {
            if let Some(doc) = app.doc.as_mut() {
                doc.update_background_image(rune_id, layer_id, |image| {
                    image.opacity = (opacity / 100.0) as f32;
                });
            }
        }
        ui.label(
            egui::RichText::new(format!("{opacity:.0} %"))
                .font(theme::font(theme::type_scale::MICRO))
                .color(ink::faint()),
        );
    });
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Image scale"));
        let mut percent = image.scale * 100.0;
        if widgets::number_input(ui, &mut percent, "%", 58.0).changed() {
            let scale = (percent / 100.0).clamp(0.01, 40.0);
            if let Some(doc) = app.doc.as_mut() {
                doc.update_background_image(rune_id, layer_id, |image| image.scale = scale);
            }
        }
        if let Ok(texture) = &texture {
            let height = texture.size[1] as f64;
            if height > 0.0
                && widgets::icon_button(ui, Icon::Scale, 22.0, t("Fit to em")).clicked()
            {
                let scale = font.units_per_em / height;
                let advance = layer.width;
                let width_units = texture.size[0] as f64 * scale;
                let top = font.master_at(master).ascender;
                if let Some(doc) = app.doc.as_mut() {
                    doc.update_background_image(rune_id, layer_id, |image| {
                        image.scale = scale;
                        image.x = (advance - width_units) * 0.5;
                        image.y = top;
                    });
                }
            }
        }
    });
    ui.horizontal(|ui| {
        widgets::field_label(ui, "X");
        let mut x = image.x;
        if widgets::number_input(ui, &mut x, "", 54.0).changed() {
            if let Some(doc) = app.doc.as_mut() {
                doc.update_background_image(rune_id, layer_id, |image| image.x = x);
            }
        }
        ui.add_space(theme::space::SM);
        widgets::field_label(ui, "Y");
        let mut y = image.y;
        if widgets::number_input(ui, &mut y, "", 54.0).changed() {
            if let Some(doc) = app.doc.as_mut() {
                doc.update_background_image(rune_id, layer_id, |image| image.y = y);
            }
        }
    });
}

/// Width and LSB keys of the selected rune, plus a manual re-apply action.
fn metric_keys_section(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune: &crate::model::Rune,
    master: usize,
) {
    let mut apply = false;
    ui.horizontal(|ui| {
        widgets::section_label_icon(ui, Icon::MetricKey, t("Metric keys"));
        widgets::badge(ui, t("Automatic"), ink::muted());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // A labelled action instead of a 22 px key glyph: the old icon
            // was both hard to recognise and the smallest target in the row.
            if widgets::button(ui, t("Align keys"), widgets::ButtonKind::Secondary).clicked() {
                apply = true;
            }
        });
    });
    if apply {
        let report = app
            .doc
            .as_mut()
            .map(|doc| doc.apply_metric_keys())
            .unwrap_or_default();
        if report.unresolved > 0 {
            app.notify(tr!("{} keys unresolved", report.unresolved));
        } else if report.changed > 0 {
            app.notify(tr!("{} metrics aligned", report.changed));
        } else {
            app.notify(t("Metrics are already aligned"));
        }
    }

    if app.metric_keys.rune != Some(rune.id) {
        app.metric_keys.rune = Some(rune.id);
        app.metric_keys.width = rune.width_key.clone();
        app.metric_keys.lsb = rune.lsb_key.clone();
    }
    metric_key_row(
        app,
        ui,
        rune,
        MetricField::Width,
        t("Width key"),
        "metric.width_key",
    );
    metric_key_row(
        app,
        ui,
        rune,
        MetricField::Lsb,
        t("LSB key"),
        "metric.lsb_key",
    );

    let statuses: Vec<(String, bool)> = {
        let Some(font) = app.doc.as_ref().map(|doc| &doc.font) else {
            return;
        };
        let Some(current) = font.runes.iter().find(|current| current.id == rune.id) else {
            return;
        };
        [MetricField::Width, MetricField::Lsb]
            .into_iter()
            .filter_map(|field| {
                let key = field.key(current);
                if key.is_empty() {
                    return None;
                }
                let label = t(if field == MetricField::Width {
                    "Width"
                } else {
                    "LSB"
                });
                Some(match font.metric_key_state(current.id, master, field) {
                    Ok(value) => (format!("{label} → {}", metric_value(value)), false),
                    Err(MetricKeyError::Syntax) => {
                        (format!("{label}: {}", t("=A or =A+20")), true)
                    }
                    Err(MetricKeyError::UnknownTarget) => {
                        (format!("{label}: {}", t("Unknown target")), true)
                    }
                    Err(MetricKeyError::Cycle) => {
                        (format!("{label}: {}", t("Cyclic key")), true)
                    }
                })
            })
            .collect()
    };
    if !statuses.is_empty() {
        ui.add_space(theme::space::XXS);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::LG;
            for (text, error) in statuses {
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(if error { ink::accent_ink() } else { ink::faint() }),
                );
            }
        });
    }
}

/// Master-level vertical metrics, editable directly in the edit inspector.
fn vertical_metrics_section(
    app: &mut RunesApp,
    ui: &mut Ui,
    font: &crate::model::Font,
    master: usize,
) {
    let Some(master_data) = font.masters.get(master) else {
        return;
    };
    if app.vertical_metric_master != Some(master) {
        app.vertical_metric_master = Some(master);
        app.vertical_metric_gesture = false;
    }

    ui.add_space(theme::space::MD);
            widgets::section_label_icon(ui, Icon::VerticalMetrics, t("Vertical metrics"));
    let mut values = VerticalMetric::ALL.map(|metric| metric.value(master_data));
    let mut changed = None;
    let mut lost_focus = false;
    for row in [[0usize, 1usize], [2usize, 3usize]] {
        ui.horizontal(|ui| {
            for index in row {
                let metric = VerticalMetric::ALL[index];
                widgets::field_label(ui, metric.label());
                let response = widgets::number_input(ui, &mut values[index], "", 66.0);
                if response.changed() {
                    changed = Some((metric, values[index]));
                }
                if response.lost_focus() {
                    lost_focus = true;
                }
                ui.add_space(theme::space::SM);
            }
        });
    }
    ui.label(
        egui::RichText::new(t("Drag a label on the canvas to adjust it."))
            .font(theme::font(theme::type_scale::MICRO))
            .color(ink::faint()),
    );

    if let Some((metric, value)) = changed {
        if let Some(doc) = app.doc.as_mut() {
            if !app.vertical_metric_gesture {
                doc.snapshot();
                app.vertical_metric_gesture = true;
            }
            doc.set_vertical_metric(master, metric, value);
        }
    }
    if lost_focus {
        app.vertical_metric_gesture = false;
    }
}

fn metric_key_row(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune: &crate::model::Rune,
    field: MetricField,
    label: &str,
    hit: &str,
) {
    let stored = match field {
        MetricField::Width => rune.width_key.clone(),
        MetricField::Lsb => rune.lsb_key.clone(),
        MetricField::Rsb => rune.rsb_key.clone(),
    };
    let id = ui.make_persistent_id(("metric-key", rune.id, field == MetricField::Width));
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    let mut text = if focused {
        match field {
            MetricField::Width => app.metric_keys.width.clone(),
            MetricField::Lsb => app.metric_keys.lsb.clone(),
            MetricField::Rsb => rune.rsb_key.clone(),
        }
    } else {
        stored
    };
    let response = ui
        .horizontal(|ui| {
            widgets::field_label(ui, label);
            widgets::text_input_with_id(ui, &mut text, "=A", 92.0, id)
        })
        .inner;
    crate::ui::hits::record(ui, hit, response.rect);
    match field {
        MetricField::Width => app.metric_keys.width = text.clone(),
        MetricField::Lsb => app.metric_keys.lsb = text.clone(),
        MetricField::Rsb => {}
    }
    if response.lost_focus() {
        let width_key = app.metric_keys.width.trim().to_string();
        let lsb_key = app.metric_keys.lsb.trim().to_string();
        if let Some(doc) = app.doc.as_mut() {
            doc.set_metric_keys(rune.id, &width_key, &lsb_key, &rune.rsb_key);
        }
    }
}

fn metric_value(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round())
    } else {
        format!("{value:.1}")
    }
}

/// Measurement guides for the active layer: create, select, edit and delete.
fn guides_section(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune_id: u64,
    layer_id: u64,
    layer: Option<&crate::model::Layer>,
    font: &crate::model::Font,
    master: usize,
) {
    let Some(layer) = layer else { return };
    let selected = app.editor.current().and_then(|tab| tab.guide);
    // An undo can remove the selected guide while the tab keeps its index.
    if selected.is_some_and(|index| index >= layer.guides.len()) {
        if let Some(tab) = app.editor.current_mut() {
            tab.guide = None;
        }
    }
    let selected = app.editor.current().and_then(|tab| tab.guide);
    let mut remove = false;
    ui.horizontal(|ui| {
        widgets::section_label_icon(ui, Icon::Guides, t("Guides"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if selected.is_some()
                && widgets::icon_button(ui, Icon::Trash, 22.0, t("Delete guide")).clicked()
            {
                remove = true;
            }
        });
    });
    if remove {
        if let Some(index) = selected {
            if let Some(doc) = app.doc.as_mut() {
                doc.remove_guide(rune_id, layer_id, index);
            }
            if let Some(tab) = app.editor.current_mut() {
                tab.guide = None;
            }
        }
        return;
    }

    ui.horizontal(|ui| {
        let hint = t("Click: horizontal guide · Shift-click: vertical guide");
        if widgets::button(ui, t("Horizontal"), widgets::ButtonKind::Secondary)
            .on_hover_text(hint)
            .clicked()
        {
            add_guide_at(
                app,
                rune_id,
                layer_id,
                Guide::horizontal(font.master_at(master).ascender),
            );
        }
        if widgets::button(ui, t("Vertical"), widgets::ButtonKind::Secondary)
            .on_hover_text(hint)
            .clicked()
        {
            add_guide_at(
                app,
                rune_id,
                layer_id,
                Guide::vertical(layer.width * 0.5),
            );
        }
    });

    let guides = layer.guides.clone();
    if guides.is_empty() {
        ui.label(
            egui::RichText::new(t(
                "No guides. Pick the guides tool (G) and click the canvas; Shift-click makes a vertical guide.",
            ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        return;
    }

    let mut selected = selected;
    for (index, guide) in guides.iter().enumerate() {
        let horizontal = guide.axis == GuideAxis::Horizontal;
        let value = if horizontal {
            guide.pos.y
        } else {
            guide.pos.x
        };
        let value = if (value - value.round()).abs() < 0.05 {
            format!("{} {}", if horizontal { "y" } else { "x" }, value.round())
        } else {
            format!("{} {value:.1}", if horizontal { "y" } else { "x" })
        };
        let active = selected == Some(index);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        crate::ui::hits::record(ui, format!("guide.{index}"), rect);
        if active || response.has_focus() {
            ui.painter()
                .rect_filled(rect, Radius::SM, surface::selected());
        } else if response.hovered() {
            ui.painter().rect_filled(rect, Radius::SM, surface::hover());
        }
        ui.painter().text(
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            t(if horizontal { "Horizontal" } else { "Vertical" }),
            theme::font(theme::type_scale::CAPTION),
            if active || response.has_focus() {
                ink::text_strong()
            } else {
                ink::muted()
            },
        );
        ui.painter().text(
            Pos2::new(rect.right() - 6.0, rect.center().y),
            Align2::RIGHT_CENTER,
            value,
            theme::font(theme::type_scale::MICRO),
            if active { ink::muted() } else { ink::faint() },
        );
        if response.clicked() {
            selected = Some(index);
            app.editor.tool = Tool::Guides;
            if let Some(tab) = app.editor.current_mut() {
                tab.guide = Some(index);
            }
        }
    }

    if let Some(index) = selected {
        if let Some(guide) = guides.get(index) {
            ui.add_space(theme::space::XS);
            let horizontal = guide.axis == GuideAxis::Horizontal;
            let mut value = if horizontal {
                guide.pos.y
            } else {
                guide.pos.x
            };
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Position"));
                if widgets::number_input(ui, &mut value, "", 80.0).changed() {
                    if let Some(doc) = app.doc.as_mut() {
                        doc.set_guide_position(rune_id, layer_id, index, value);
                    }
                }
            });
        }
    }
}

fn add_guide_at(app: &mut RunesApp, rune_id: u64, layer_id: u64, guide: Guide) {
    if let Some(doc) = app.doc.as_mut() {
        if let Some(index) = doc.add_guide(rune_id, layer_id, guide) {
            app.editor.tool = Tool::Guides;
            if let Some(tab) = app.editor.current_mut() {
                tab.guide = Some(index);
            }
        }
    }
}

fn component_semantics_section(
    app: &mut RunesApp,
    ui: &mut Ui,
    rune_id: u64,
    layer_id: u64,
    layer: Option<&crate::model::Layer>,
) {
    let Some(layer) = layer else { return };
    let components: Vec<(usize, crate::model::Component)> = layer
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(index, shape)| match shape {
            crate::model::Shape::Component { component } => Some((index, component.clone())),
            _ => None,
        })
        .collect();
    if components.is_empty() {
        return;
    }

    ui.add_space(theme::space::LG);
    widgets::section_label_icon(ui, Icon::Component, t("Component semantics"));
    let mut updates = Vec::new();
    for (index, component) in components {
        let mut semantic = component.semantic;
        let mut anchor = component.anchor.clone();
        let mut parent_anchor = component.parent_anchor.clone();
        let mut changed = semantic != component.semantic;

        egui::Frame::new()
            .fill(surface::field())
            .corner_radius(Radius::MD)
            .inner_margin(Margin::same(theme::space::SM as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} {}", t("Component"), index + 1))
                            .font(theme::font_bold(theme::type_scale::CAPTION))
                            .color(ink::text_strong()),
                    );
                    ui.label(
                        egui::RichText::new(&component.base)
                            .font(theme::font(theme::type_scale::CAPTION))
                            .color(ink::muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        widgets::badge(ui, semantic.label(), component_semantic_color(semantic));
                    });
                });

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::space::XXS;
                    widgets::field_label(ui, t("Semantic"));
                    for option in ComponentSemantic::ALL {
                        let response = ui.selectable_value(&mut semantic, option, option.label());
                        crate::ui::hits::record(
                            ui,
                            format!(
                                "inspector.component.{index}.semantic.{}",
                                option.key()
                            ),
                            response.rect,
                        );
                    }
                });
                changed |= semantic != component.semantic;

                if semantic != ComponentSemantic::Plain {
                    ui.add_space(theme::space::XXS);
                    ui.horizontal(|ui| {
                        widgets::field_label(ui, t("Base anchor"));
                        let response = widgets::text_input_with_id(
                            ui,
                            &mut anchor,
                            t("Optional anchor in the base rune"),
                            92.0,
                            egui::Id::new(("inspector-component-anchor", index)),
                        );
                        crate::ui::hits::record(
                            ui,
                            format!("inspector.component.{index}.anchor"),
                            response.rect,
                        );
                        if response.changed() {
                            changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        widgets::field_label(ui, t("Target anchor"));
                        let response = widgets::text_input_with_id(
                            ui,
                            &mut parent_anchor,
                            t("Optional anchor in this layer"),
                            92.0,
                            egui::Id::new(("inspector-component-parent-anchor", index)),
                        );
                        crate::ui::hits::record(
                            ui,
                            format!("inspector.component.{index}.parent_anchor"),
                            response.rect,
                        );
                        if response.changed() {
                            changed = true;
                        }
                    });
                    ui.label(
                        egui::RichText::new(match semantic {
                            ComponentSemantic::Smart => t(
                                "Smart components align the base anchor with the same-named anchor in this layer.",
                            ),
                            _ => t(
                                "Cap and corner components keep their shape rigid and stay attached at the anchor.",
                            ),
                        })
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::faint()),
                    );
                }
            });
        ui.add_space(theme::space::XS);

        if changed {
            updates.push((index, semantic, anchor, parent_anchor));
        }
    }
    if let Some(doc) = app.doc.as_mut() {
        for (index, semantic, anchor, parent_anchor) in updates {
            doc.set_component_semantics(
                rune_id,
                layer_id,
                index,
                semantic,
                &anchor,
                &parent_anchor,
            );
        }
    }
}

fn component_semantic_color(semantic: ComponentSemantic) -> Color32 {
    match semantic {
        ComponentSemantic::Plain => ink::muted(),
        ComponentSemantic::Smart => ink::ink_blue(),
        ComponentSemantic::Cap => ink::accent_ink(),
        ComponentSemantic::Corner => ink::rune_orange(),
    }
}

fn preview_card(
    ui: &mut Ui,
    font: &crate::model::Font,
    rune: &crate::model::Rune,
    master: usize,
    lite: bool,
) {
    egui::Frame::new()
        .fill(surface::panel_raised())
        .corner_radius(Radius::LG)
        .shadow(theme::shadow::card())
        .inner_margin(Margin::same(theme::space::XL as i8))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 116.0),
                Sense::hover(),
            );
            if let Some(layer) = rune.master_layer(master) {
                if !layer.shapes.is_empty() {
                    let width = layer.width;
                    let (mut min, mut max) = layer.bbox().unwrap_or((
                        crate::model::P::new(0.0, 0.0),
                        crate::model::P::new(width, 500.0),
                    ));
                    min.x = min.x.min(0.0);
                    min.y = min.y.min(0.0);
                    max.x = max.x.max(width);
                    max.y = max.y.max(1.0);
                    let glyph_w = (max.x - min.x).max(1.0) as f32;
                    let glyph_h = (max.y - min.y).max(1.0) as f32;
                    let scale = ((rect.width() - 24.0) / glyph_w)
                        .min((rect.height() - 24.0) / glyph_h)
                        .clamp(0.01, 4.0);
                    let origin = Pos2::new(
                        rect.center().x - (min.x + max.x) as f32 * 0.5 * scale,
                        rect.center().y + (min.y + max.y) as f32 * 0.5 * scale,
                    );
                    let view = render::ViewTransform::new(origin, scale);
                    let baseline = view.to_screen(crate::model::P::new(0.0, 0.0)).y;
                    if baseline > rect.top() && baseline < rect.bottom() {
                        ui.painter().line_segment(
                            [
                                Pos2::new(rect.left(), baseline),
                                Pos2::new(rect.right(), baseline),
                            ],
                            Stroke::new(1.0_f32, surface::border_soft()),
                        );
                    }
                    if lite {
                        render::draw_rune_master(
                            ui.painter(),
                            font,
                            rune,
                            master,
                            &view,
                            ink::text_strong(),
                        );
                    } else {
                        render::draw_rune(
                            ui.painter(),
                            font,
                            rune,
                            master,
                            &view,
                            ink::text_strong(),
                        );
                    }
                } else {
                    let baseline = rect.bottom() - 24.0;
                    ui.painter().line_segment(
                        [
                            Pos2::new(rect.left(), baseline),
                            Pos2::new(rect.right(), baseline),
                        ],
                        Stroke::new(1.0_f32, surface::border_soft()),
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        t("empty"),
                        theme::font(theme::type_scale::CAPTION),
                        ink::faint(),
                    );
                }
            }
            if rune.locked {
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(rect.right() - 8.0, rect.top() + 8.0),
                        Vec2::splat(12.0),
                    ),
                    Icon::Lock,
                    ink::faint(),
                    1.4,
                );
            }
        });
}

fn labelled_icon(ui: &mut Ui, icon: Icon, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(62.0, 20.0), Sense::hover());
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + 5.5, rect.center().y),
                Vec2::splat(11.0),
            ),
            icon,
            ink::icon_muted(),
            1.5,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 15.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::font(theme::type_scale::CAPTION),
            ink::muted(),
        );
        add(ui);
    });
}

fn boolean_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tooltip: &str,
    enabled: bool,
    hit: &str,
    disabled_hint: &str,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    crate::ui::hits::record(ui, format!("boolean.{hit}"), rect);
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(
            rect,
            Radius::SM,
            if response.has_focus() {
                surface::selected()
            } else {
                surface::hover()
            },
        );
    }
    icons::paint(
        ui.painter(),
        rect.shrink(4.0),
        icon,
        if !enabled {
            ink::faint()
        } else if response.hovered() || response.has_focus() {
            ink::text_strong()
        } else {
            ink::text()
        },
        1.6,
    );
    let text = if enabled {
        format!("{label} — {tooltip}")
    } else {
        format!("{label} — {disabled_hint}")
    };
    let response = response.on_hover_text(text);
    enabled && response.clicked()
}

/// One icon per layer kind, so the `paths & layers` list reads without the
/// kind word competing with the layer name.
fn layer_kind_icon(kind: LayerKind) -> Icon {
    match kind {
        LayerKind::Master => Icon::Master,
        LayerKind::Backup => Icon::Layers,
        LayerKind::Intermediate => Icon::Interpolate,
        LayerKind::Alternate => Icon::Component,
        LayerKind::Color => Icon::Palette,
        LayerKind::Background => Icon::Image,
    }
}

fn contour_row(ui: &mut Ui, label: &str, value: &str, selected: bool, index: usize) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
    crate::ui::hits::record(ui, format!("contour.{index}"), rect);
    if selected || response.has_focus() {
        ui.painter()
            .rect_filled(rect, Radius::SM, surface::selected());
    } else if response.hovered() {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let painter = ui.painter();
    icons::paint(
        painter,
        Rect::from_center_size(
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Vec2::splat(10.0),
        ),
        Icon::Node,
        if selected || response.has_focus() {
            ink::accent_deep()
        } else {
            ink::icon_muted()
        },
        1.4,
    );
    painter.text(
        Pos2::new(rect.left() + 17.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(theme::type_scale::CAPTION),
        if selected || response.has_focus() {
            ink::text_strong()
        } else {
            ink::muted()
        },
    );
    painter.text(
        Pos2::new(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        theme::font(theme::type_scale::CAPTION),
        if selected {
            ink::text_strong()
        } else {
            ink::text()
        },
    );
    response.on_hover_text(t("Select this path")).clicked()
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    info_row_opt(ui, None, label, value);
}

fn info_row_icon(ui: &mut Ui, icon: Icon, label: &str, value: &str) {
    info_row_opt(ui, Some(icon), label, value);
}

fn info_row_opt(ui: &mut Ui, icon: Option<Icon>, label: &str, value: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter();
    let mut text_x = rect.left();
    if let Some(icon) = icon {
        icons::paint(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.left() + 6.0, rect.center().y),
                Vec2::splat(11.0),
            ),
            icon,
            ink::icon_muted(),
            1.4,
        );
        text_x = rect.left() + 16.0;
    }
    painter.text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
    );
    painter.text(
        Pos2::new(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        theme::font_medium(theme::type_scale::CAPTION),
        ink::text(),
    );
}

fn empty_state(ui: &mut Ui) {
    ui.add_space(theme::space::XXL);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
        icons::paint(
            ui.painter(),
            rect.shrink(8.0),
            Icon::Cursor,
            ink::faint(),
            1.3,
        );
        ui.add_space(theme::space::SM);
        let title = ui.label(
            egui::RichText::new(t("No rune selected"))
                .font(theme::font(theme::type_scale::LABEL))
                .color(ink::muted()),
        );
        let hint = ui.label(
            egui::RichText::new(t("Pick a rune from the overview."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        crate::ui::hits::record(ui, "inspector.empty", title.rect.union(hint.rect));
    });
}

#[allow(dead_code)]
fn hairline_frame() -> egui::Frame {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(theme::space::XXS as i8, theme::space::XXS as i8))
        .stroke(Stroke::new(1.0_f32, Color32::TRANSPARENT))
}

fn parse_hex_color(value: &str) -> Option<Color32> {
    if value.len() != 7 || !value.starts_with('#') {
        return None;
    }
    let red = u8::from_str_radix(&value[1..3], 16).ok()?;
    let green = u8::from_str_radix(&value[3..5], 16).ok()?;
    let blue = u8::from_str_radix(&value[5..7], 16).ok()?;
    Some(Color32::from_rgb(red, green, blue))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_kind_has_a_distinct_icon() {
        let kinds = [
            LayerKind::Master,
            LayerKind::Backup,
            LayerKind::Intermediate,
            LayerKind::Alternate,
            LayerKind::Color,
            LayerKind::Background,
        ];
        let mut icons = std::collections::HashSet::new();
        for kind in kinds {
            assert!(icons.insert(layer_kind_icon(kind)), "{kind:?} reuses an icon");
        }
        assert_eq!(icons.len(), kinds.len());
        assert_eq!(layer_kind_icon(LayerKind::Master), Icon::Master);
        assert_eq!(layer_kind_icon(LayerKind::Color), Icon::Palette);
        assert_eq!(layer_kind_icon(LayerKind::Background), Icon::Image);
    }

    #[test]
    fn inspector_sections_pair_their_labels_with_icons() {
        let source = include_str!("inspector.rs");
        assert!(source.contains(
            "section_label_icon(ui, Icon::Layers, if lite { t(\"Paths\") } else { t(\"Paths & layers\") })"
        ));
        for (icon, label) in [
            ("Document", "Note"),
            ("Ruler", "Metrics"),
            ("Cursor", "Selection"),
            ("Node", "Path Operations"),
            ("Anchor", "Anchors"),
            ("Layers", "Layers"),
            ("Node", "Contours"),
            ("Hinting", "Hinting"),
            ("Width", "Batch width"),
            ("Grid", "Glyphs"),
            ("Image", "Background image"),
            ("MetricKey", "Metric keys"),
            ("VerticalMetrics", "Vertical metrics"),
            ("Guides", "Guides"),
        ] {
            let needle = format!("section_label_icon(ui, Icon::{icon}, t(\"{label}\"))");
            assert!(source.contains(&needle), "inspector mapping missing: {needle}");
        }
        assert!(source.contains("layer_kind_icon(layer.kind)"));
        assert!(source.contains("labelled_icon(ui, Icon::Tag, t(\"Category\")"));
        assert!(source.contains("info_row_icon(ui, Icon::Component, t(\"Components\")"));
        assert!(source.contains("field_label_icon(ui, Icon::Palette, t(\"Fill\")"));
        assert!(source.matches("Icon::Node").count() >= 2);
    }
}
