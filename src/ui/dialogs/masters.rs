//! The font info tabs for masters, interpolation and variable axes.

use super::*;

pub(super) fn masters_tab(ui: &mut Ui, font: &mut Font, selected_master: &mut usize) {
    enum MasterAction {
        Add,
        Duplicate,
        MoveLeft,
        MoveRight,
        Remove,
    }

    let master_count = font.masters.len();
    let index = (*selected_master).min(master_count.saturating_sub(1));
    *selected_master = index;

    widgets::section_label_icon(ui, Icon::Master, t("Masters"));
    ui.horizontal_wrapped(|ui| {
        for i in 0..master_count {
            let name = &font.masters[i].name;
            let response = widgets::chip(ui, name, index == i);
            crate::ui::hits::record(ui, format!("fontinfo.master.chip.{i}"), response.rect);
            if response.clicked() {
                *selected_master = i;
            }
        }
    });
    ui.add_space(theme::space::SM);

    let mut action = None;
    ui.horizontal(|ui| {
        let add = widgets::icon_button(ui, Icon::Plus, 24.0, t("Add master"));
        crate::ui::hits::record(ui, "fontinfo.master.add", add.rect);
        if add.clicked() {
            action = Some(MasterAction::Add);
        }
        let duplicate = widgets::icon_button(ui, Icon::Duplicate, 24.0, t("Duplicate master"));
        crate::ui::hits::record(ui, "fontinfo.master.duplicate", duplicate.rect);
        if duplicate.clicked() {
            action = Some(MasterAction::Duplicate);
        }
        ui.add_space(theme::space::XS);
        let left = widgets::icon_button(ui, Icon::ChevronLeft, 24.0, t("Move master left"));
        crate::ui::hits::record(ui, "fontinfo.master.left", left.rect);
        if left.clicked() && index > 0 {
            action = Some(MasterAction::MoveLeft);
        }
        let right = widgets::icon_button(ui, Icon::ChevronRight, 24.0, t("Move master right"));
        crate::ui::hits::record(ui, "fontinfo.master.right", right.rect);
        if right.clicked() && index + 1 < master_count {
            action = Some(MasterAction::MoveRight);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let remove_tip = if master_count > 1 {
                t("Remove master")
            } else {
                t("The last master cannot be removed")
            };
            let remove = widgets::icon_button(ui, Icon::Trash, 24.0, remove_tip);
            crate::ui::hits::record(ui, "fontinfo.master.remove", remove.rect);
            if remove.clicked() && master_count > 1 {
                action = Some(MasterAction::Remove);
            }
            ui.label(
                egui::RichText::new(format!("{} / {}", index + 1, master_count))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        });
    });

    if let Some(action) = action {
        match action {
            MasterAction::Add => *selected_master = font.add_master(),
            MasterAction::Duplicate => {
                if let Some(new_index) = font.duplicate_master(index) {
                    *selected_master = new_index;
                }
            }
            MasterAction::MoveLeft => {
                if font.move_master(index, index - 1) {
                    *selected_master = index - 1;
                }
            }
            MasterAction::MoveRight => {
                if font.move_master(index, index + 1) {
                    *selected_master = index + 1;
                }
            }
            MasterAction::Remove => {
                if font.remove_master(index) {
                    *selected_master = index.min(font.masters.len().saturating_sub(1));
                }
            }
        }
        return;
    }

    ui.add_space(theme::space::MD);
    let master = font.masters[index].clone();
    let custom_axes = font.axes.custom.clone();
    let mut name = master.name.clone();
    let mut ascender = master.ascender;
    let mut cap = master.cap_height;
    let mut x_height = master.x_height;
    let mut descender = master.descender;
    let mut weight = master.weight;
    let mut width = master.width;
    let mut italic = master.italic_angle;
    let mut custom_values = master.custom_axis_values.clone();
    while custom_values.len() < custom_axes.len() {
        let axis = custom_values.len();
        custom_values.push(custom_axes[axis].default);
    }
    custom_values.truncate(custom_axes.len());

    let mut name_lost_focus = false;
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Master name"));
        let name_response = ui.add(
            egui::TextEdit::singleline(&mut name)
                .id(Id::new("fontinfo-master-name"))
                .desired_width(140.0)
                .font(theme::font(theme::type_scale::SMALL))
                .margin(Vec2::new(8.0, 5.0))
                .hint_text(t("Regular")),
        );
        name_lost_focus = name_response.lost_focus();
        crate::ui::hits::record(ui, "fontinfo.master.name", name_response.rect);
    });
    ui.add_space(theme::space::XS);
    egui::Grid::new("master-fields")
        .num_columns(4)
        .spacing(Vec2::new(14.0, 8.0))
        .show(ui, |ui| {
            widgets::field_label(ui, t("Ascender"));
            widgets::number_input(ui, &mut ascender, t("units"), 90.0);
            widgets::field_label(ui, t("Descender"));
            widgets::number_input(ui, &mut descender, t("units"), 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Cap height"));
            widgets::number_input(ui, &mut cap, t("units"), 90.0);
            widgets::field_label(ui, t("x-Height"));
            widgets::number_input(ui, &mut x_height, t("units"), 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Weight"));
            widgets::number_input(ui, &mut weight, "", 90.0);
            widgets::field_label(ui, t("Width"));
            widgets::number_input(ui, &mut width, "", 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Italic angle"));
            widgets::number_input(ui, &mut italic, "°", 90.0);
            ui.end_row();
        });

    ui.add_space(theme::space::MD);
    alignment_zones(ui, font, index);

    if !custom_axes.is_empty() {
        ui.add_space(theme::space::MD);
        widgets::section_label_icon(ui, Icon::Master, t("Design space position"));
        ui.label(
            egui::RichText::new(t("Coordinates of this master on the custom axes."))
                .font(theme::font(theme::type_scale::MICRO))
                .color(ink::faint()),
        );
        ui.add_space(theme::space::XS);
        egui::Grid::new("master-axis-fields")
            .num_columns(2)
            .spacing(Vec2::new(14.0, 8.0))
            .show(ui, |ui| {
                for (axis_index, axis) in custom_axes.iter().enumerate() {
                    widgets::field_label(ui, &axis.name);
                    let value =
                        widgets::number_input(ui, &mut custom_values[axis_index], &axis.tag, 150.0);
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.master.axis.{axis_index}"),
                        value.rect,
                    );
                    ui.end_row();
                }
            });
    }

    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t("Each master owns one layer per rune."))
            .font(theme::font(theme::type_scale::MICRO))
            .color(ink::faint()),
    );

    if name.trim().is_empty() && name_lost_focus {
        name = format!("Master {}", index + 1);
    }
    let name_changed = name != master.name;
    if name_changed {
        if let Some(target) = font.masters.get_mut(index) {
            target.name = name;
        }
        font.sync_master_layer_names(index);
    }
    if (ascender - master.ascender).abs() > 0.01
        || (descender - master.descender).abs() > 0.01
        || (cap - master.cap_height).abs() > 0.01
        || (x_height - master.x_height).abs() > 0.01
        || (weight - master.weight).abs() > 0.01
        || (width - master.width).abs() > 0.01
        || (italic - master.italic_angle).abs() > 0.01
        || custom_values
            .iter()
            .zip(master.custom_axis_values.iter())
            .any(|(value, previous)| (value - previous).abs() > 0.01)
        || custom_values.len() != master.custom_axis_values.len()
    {
        if let Some(master) = font.masters.get_mut(index) {
            master.ascender = ascender;
            master.descender = descender;
            master.cap_height = cap;
            master.x_height = x_height;
            master.weight = weight;
            master.width = width;
            master.italic_angle = italic;
            master.custom_axis_values = custom_values
                .iter()
                .zip(&custom_axes)
                .map(|(value, axis)| value.clamp(axis.min, axis.max))
                .collect();
        }
    }
}

/// Roadmap 8: the alignment zones of one master, automatic or set by hand.
fn alignment_zones(ui: &mut Ui, font: &mut Font, index: usize) {
    let units = font.units_per_em;
    let Some(master) = font.masters.get_mut(index) else {
        return;
    };
    widgets::section_label_icon(ui, Icon::VerticalMetrics, t("Alignment zones"));
    let automatic = master.alignment_zones.is_empty();
    ui.label(
        egui::RichText::new(if automatic {
            t("Automatic: one zone at every vertical metric, as deep as the usual overshoot.")
        } else {
            t("Set by hand. A positive size reaches up, a negative one down.")
        })
        .font(theme::font(theme::type_scale::MICRO))
        .color(ink::faint()),
    );
    ui.add_space(theme::space::XS);
    if automatic {
        let zones: Vec<String> = master
            .zones(units)
            .iter()
            .map(|zone| format!("{} {:+}", zone.position, zone.size))
            .collect();
        ui.label(
            egui::RichText::new(zones.join("   "))
                .font(theme::font_mono(theme::type_scale::MICRO))
                .color(ink::muted()),
        );
        ui.add_space(theme::space::XS);
        let edit = widgets::button(ui, t("Edit zones"), widgets::ButtonKind::Secondary);
        crate::ui::hits::record(ui, "fontinfo.zones.edit", edit.rect);
        if edit.clicked() {
            master.alignment_zones = master.zones(units);
        }
        return;
    }
    let mut remove = None;
    egui::Grid::new("master-zones")
        .num_columns(5)
        .spacing(Vec2::new(14.0, 6.0))
        .show(ui, |ui| {
            for (number, zone) in master.alignment_zones.iter_mut().enumerate() {
                widgets::field_label(ui, t("Position"));
                let position = widgets::number_input(ui, &mut zone.position, t("units"), 80.0);
                crate::ui::hits::record(
                    ui,
                    format!("fontinfo.zone.{number}.position"),
                    position.rect,
                );
                widgets::field_label(ui, t("Size"));
                let size = widgets::number_input(ui, &mut zone.size, t("units"), 80.0);
                crate::ui::hits::record(ui, format!("fontinfo.zone.{number}.size"), size.rect);
                let delete = widgets::icon_button(ui, Icon::Trash, 20.0, t("Remove zone"));
                crate::ui::hits::record(ui, format!("fontinfo.zone.{number}.remove"), delete.rect);
                if delete.clicked() {
                    remove = Some(number);
                }
                ui.end_row();
            }
        });
    if let Some(number) = remove {
        master.alignment_zones.remove(number);
    }
    ui.add_space(theme::space::XS);
    ui.horizontal(|ui| {
        let add = widgets::button(ui, t("Add zone"), widgets::ButtonKind::Secondary);
        crate::ui::hits::record(ui, "fontinfo.zones.add", add.rect);
        if add.clicked() {
            let top = master
                .zones(units)
                .iter()
                .map(|zone| zone.edges().1)
                .fold(0.0, f64::max);
            let overshoot = crate::model::Master::default_overshoot(units);
            master.alignment_zones.push(crate::model::AlignmentZone {
                position: (top + 2.0 * overshoot).round(),
                size: overshoot,
            });
        }
        let reset = widgets::button(ui, t("Automatic zones"), widgets::ButtonKind::Ghost);
        crate::ui::hits::record(ui, "fontinfo.zones.automatic", reset.rect);
        if reset.clicked() {
            master.alignment_zones.clear();
        }
    });
}

pub(super) fn interpolation_tab(ui: &mut Ui, state: &mut FontInfoState) {
    let font = &mut state.draft;
    let interpolation = &mut state.interpolation;
    let selected_master = &mut state.master;
    let tab = &mut state.tab;

    widgets::heading(ui, t("Interpolation"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t("Blend two masters into a new static master."))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::LG);

    if font.masters.len() < 2 {
        ui.label(
            egui::RichText::new(t("Add at least two masters to interpolate."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        return;
    }

    // Keep the source selection valid when masters are added, removed or
    // reordered in the other tab. IDs survive reordering; indices do not.
    let a_index = font.master_index_by_id(interpolation.a).unwrap_or(0);
    interpolation.a = font.masters[a_index].id;
    let b_index = match font.master_index_by_id(interpolation.b) {
        Some(index) if index != a_index => index,
        _ => (0..font.masters.len())
            .find(|index| *index != a_index)
            .unwrap_or(a_index),
    };
    interpolation.b = font.masters[b_index].id;

    for (label, selected) in [(t("From master"), a_index), (t("To master"), b_index)] {
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                Vec2::new(82.0, 20.0),
                egui::Label::new(
                    egui::RichText::new(label)
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::faint()),
                ),
            );
            for (index, master) in font.masters.iter().enumerate() {
                let response = widgets::chip(ui, &master.name, selected == index);
                let side = if label == t("From master") { "a" } else { "b" };
                crate::ui::hits::record(
                    ui,
                    format!("fontinfo.interpolate.{side}.{index}"),
                    response.rect,
                );
                if response.clicked() {
                    if side == "a" {
                        interpolation.a = master.id;
                    } else {
                        interpolation.b = master.id;
                    }
                    interpolation.error = None;
                }
            }
        });
        ui.add_space(theme::space::XXS);
    }

    ui.add_space(theme::space::SM);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Position"));
            let response = widgets::slider(
                ui,
                egui::Slider::new(&mut interpolation.t, 0.0..=100.0).suffix("%"),
            );
            crate::ui::hits::record(ui, "fontinfo.interpolate.position", response.rect);
            if response.changed() {
                interpolation.error = None;
            }
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Master name"));
            let response = widgets::text_input_with_id(
                ui,
                &mut interpolation.name,
                t("Interpolated"),
                190.0,
                Id::new("fontinfo-interpolate-name"),
            );
            crate::ui::hits::record(ui, "fontinfo.interpolate.name", response.rect);
        });
    });

    ui.add_space(theme::space::MD);
    widgets::section_label_icon(ui, Icon::Eye, t("Preview"));
    let compatible = |rune: &crate::model::Rune| {
        rune.master_layer(a_index)
            .is_some_and(|layer| !layer.shapes.is_empty())
            && rune
                .master_layer(b_index)
                .is_some_and(|layer| !layer.shapes.is_empty())
    };
    // Prefer a real letter over the first drawable rune (often a period or
    // another simple mark) so the preview reads like type.
    let preview_rune = font
        .runes
        .iter()
        .find(|rune| rune.name == "A" && compatible(rune))
        .or_else(|| {
            font.runes
                .iter()
                .find(|rune| rune.category == crate::model::Category::Letter && compatible(rune))
        })
        .or_else(|| font.runes.iter().find(|rune| compatible(rune)));
    let mut preview_error = None;
    if let Some(rune) = preview_rune {
        ui.label(
            egui::RichText::new(format!(
                "{} · {}%",
                rune.name,
                interpolation.t.round() as i32
            ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        match font.interpolate_layer_for_rune(a_index, b_index, rune, interpolation.t / 100.0) {
            Ok(layer) => interpolation_preview_card(ui, font, &layer, a_index),
            Err(error) => preview_error = Some(error),
        }
    } else {
        ui.label(
            egui::RichText::new(t("No compatible rune to preview."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
    }

    if let Some(error) = interpolation.error.as_ref().or(preview_error.as_ref()) {
        ui.add_space(theme::space::XS);
        ui.label(
            egui::RichText::new(error)
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::node_corner()),
        );
    }

    ui.add_space(theme::space::MD);
    let create = widgets::button(
        ui,
        t("Create interpolated master"),
        widgets::ButtonKind::Primary,
    );
    crate::ui::hits::record(ui, "fontinfo.interpolate.create", create.rect);
    if create.clicked() {
        match font.interpolate_master(
            a_index,
            b_index,
            interpolation.t / 100.0,
            &interpolation.name,
        ) {
            Ok(index) => {
                interpolation.error = None;
                *selected_master = index;
                *tab = 1;
            }
            Err(error) => interpolation.error = Some(error),
        }
    }
}

fn interpolation_preview_card(
    ui: &mut Ui,
    font: &Font,
    layer: &crate::model::Layer,
    master: usize,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 132.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Radius::LG, surface::panel_raised());
    let inner = rect.shrink(12.0);
    let contours = crate::render::layer_contours(font, layer, master);
    if contours.is_empty() {
        let baseline = inner.bottom() - 24.0;
        ui.painter().line_segment(
            [
                Pos2::new(inner.left(), baseline),
                Pos2::new(inner.right(), baseline),
            ],
            Stroke::new(1.0_f32, surface::border_soft()),
        );
        ui.painter().text(
            inner.center(),
            Align2::CENTER_CENTER,
            t("empty"),
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
        return;
    }

    let mut min = crate::model::P::new(f64::MAX, f64::MAX);
    let mut max = crate::model::P::new(f64::MIN, f64::MIN);
    for contour in &contours {
        for point in &contour.points {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
    }
    min.x = min.x.min(0.0);
    min.y = min.y.min(0.0);
    max.x = max.x.max(layer.width);
    max.y = max.y.max(1.0);
    let glyph_w = (max.x - min.x).max(1.0) as f32;
    let glyph_h = (max.y - min.y).max(1.0) as f32;
    let scale = ((inner.width() - 28.0) / glyph_w)
        .min((inner.height() - 28.0) / glyph_h)
        .clamp(0.01, 4.0);
    let origin = Pos2::new(
        inner.center().x - (min.x + max.x) as f32 * 0.5 * scale,
        inner.center().y + (min.y + max.y) as f32 * 0.5 * scale,
    );
    let view = crate::render::ViewTransform::new(origin, scale);
    let baseline = view.to_screen(crate::model::P::new(0.0, 0.0)).y;
    if baseline > inner.top() && baseline < inner.bottom() {
        ui.painter().line_segment(
            [
                Pos2::new(inner.left(), baseline),
                Pos2::new(inner.right(), baseline),
            ],
            Stroke::new(1.0_f32, surface::border_soft()),
        );
    }
    let contours = crate::render::view_contours(font, layer, master, &view, rect);
    crate::render::draw_outlines(ui.painter(), &view, &contours, ink::text_strong(), None);
}

pub(super) fn variable_tab(ui: &mut Ui, font: &mut Font) {
    widgets::heading(ui, t("Variable font"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t(
            "Define the design space and named instances, then export a variable font from File → Export as OpenType.",
        ))
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::muted()),
    );
    ui.add_space(theme::space::MD);

    ScrollArea::vertical()
        .max_height(470.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            widgets::section_label_icon(ui, Icon::Interpolate, t("Axes"));
            ui.label(
                egui::RichText::new(t("Weight and width follow the master metrics."))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                let weight = widgets::checkbox(ui, &mut font.axes.weight, t("Weight axis"));
                crate::ui::hits::record(ui, "fontinfo.variable.axis.weight", weight.rect);
                ui.add_space(theme::space::LG);
                let width = widgets::checkbox(ui, &mut font.axes.width, t("Width axis"));
                crate::ui::hits::record(ui, "fontinfo.variable.axis.width", width.rect);
            });
            ui.add_space(theme::space::MD);

            let axis_tags: Vec<String> = font
                .axes
                .custom
                .iter()
                .map(|axis| axis.tag.clone())
                .collect();
            let duplicate_tags: Vec<bool> = axis_tags
                .iter()
                .enumerate()
                .map(|(index, tag)| {
                    axis_tags
                        .iter()
                        .enumerate()
                        .any(|(other, candidate)| other != index && candidate == tag)
                })
                .collect();
            let mut remove_axis = None;
            for (index, axis) in font.axes.custom.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Tag"));
                            let tag = widgets::text_input_with_id(
                                ui,
                                &mut axis.tag,
                                "opsz",
                                54.0,
                                Id::new(("fontinfo-variable-axis-tag", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.axis.tag.{index}"),
                                tag.rect,
                            );
                            widgets::field_label(ui, t("Name"));
                            let name = widgets::text_input_with_id(
                                ui,
                                &mut axis.name,
                                t("Custom axis"),
                                150.0,
                                Id::new(("fontinfo-variable-axis-name", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.axis.name.{index}"),
                                name.rect,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = widgets::icon_button(
                                    ui,
                                    Icon::Trash,
                                    24.0,
                                    t("Remove axis"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.axis.remove.{index}"),
                                    remove.rect,
                                );
                                if remove.clicked() {
                                    remove_axis = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Min"));
                            let min = widgets::number_input(ui, &mut axis.min, "", 64.0);
                            widgets::field_label(ui, t("Default"));
                            let default = widgets::number_input(ui, &mut axis.default, "", 64.0);
                            widgets::field_label(ui, t("Max"));
                            let max = widgets::number_input(ui, &mut axis.max, "", 64.0);
                            if min.changed() || default.changed() || max.changed() {
                                axis.normalize_range();
                            }
                        });
                        if !axis.is_valid()
                            || duplicate_tags.get(index).copied().unwrap_or(false)
                        {
                            ui.add_space(theme::space::XXS);
                            ui.label(
                                egui::RichText::new(t(
                                    "Use a unique 1–4 character tag and a valid min/default/max range.",
                                ))
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::node_corner()),
                            );
                        }
                    });
                ui.add_space(theme::space::SM);
            }
            if let Some(index) = remove_axis {
                font.remove_custom_axis(index);
            }
            let add_axis = widgets::button(ui, t("Add axis"), widgets::ButtonKind::Secondary);
            crate::ui::hits::record(ui, "fontinfo.variable.axis.add", add_axis.rect);
            if add_axis.clicked() {
                font.add_custom_axis();
            }

            ui.add_space(theme::space::LG);
            widgets::section_label_icon(ui, Icon::Tag, t("Named instances"));
            ui.label(
                egui::RichText::new(t("Instances are part of the variable font design space."))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
            ui.add_space(theme::space::XS);

            let axis_specs: Vec<(String, f64, f64, f64)> = font
                .axes
                .custom
                .iter()
                .map(|axis| (axis.name.clone(), axis.min, axis.max, axis.default))
                .collect();
            let weight_axis = font.axes.weight;
            let width_axis = font.axes.width;
            let mut remove_instance = None;
            let mut duplicate_instance = None;
            for (index, instance) in font.instances.iter_mut().enumerate() {
                while instance.axes.len() < axis_specs.len() {
                    let axis_index = instance.axes.len();
                    instance.axes.push(axis_specs[axis_index].3);
                }
                instance.axes.truncate(axis_specs.len());
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Name"));
                            let name = widgets::text_input_with_id(
                                ui,
                                &mut instance.name,
                                t("Instance"),
                                160.0,
                                Id::new(("fontinfo-variable-instance-name", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.instance.name.{index}"),
                                name.rect,
                            );
                            let active =
                                widgets::checkbox(ui, &mut instance.active, t("Active"));
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.instance.active.{index}"),
                                active.rect,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = widgets::icon_button(
                                    ui,
                                    Icon::Trash,
                                    24.0,
                                    t("Remove instance"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.instance.remove.{index}"),
                                    remove.rect,
                                );
                                if remove.clicked() {
                                    remove_instance = Some(index);
                                }
                                let duplicate = widgets::icon_button(
                                    ui,
                                    Icon::Duplicate,
                                    24.0,
                                    t("Duplicate instance"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.instance.duplicate.{index}"),
                                    duplicate.rect,
                                );
                                if duplicate.clicked() {
                                    duplicate_instance = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            if weight_axis {
                                widgets::field_label(ui, t("Weight"));
                                widgets::number_input(ui, &mut instance.weight, "", 64.0);
                            }
                            if width_axis {
                                widgets::field_label(ui, t("Width"));
                                widgets::number_input(ui, &mut instance.width, "", 64.0);
                            }
                            widgets::checkbox(ui, &mut instance.is_bold, t("Bold"));
                            widgets::checkbox(ui, &mut instance.is_italic, t("Italic"));
                        });
                        if !axis_specs.is_empty() {
                            ui.add_space(theme::space::XS);
                            ui.horizontal_wrapped(|ui| {
                                for (axis_index, (name, min, max, _)) in
                                    axis_specs.iter().enumerate()
                                {
                                    widgets::field_label(ui, name);
                                    let response = widgets::number_input(
                                        ui,
                                        &mut instance.axes[axis_index],
                                        "",
                                        64.0,
                                    );
                                    if response.changed() {
                                        instance.axes[axis_index] =
                                            instance.axes[axis_index].clamp(*min, *max);
                                    }
                                }
                            });
                        }
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Linked style"));
                            widgets::text_input_with_id(
                                ui,
                                &mut instance.link_style,
                                t("None"),
                                130.0,
                                Id::new(("fontinfo-variable-instance-link", index)),
                            );
                        });
                    });
                ui.add_space(theme::space::SM);
            }
            if let Some(index) = duplicate_instance {
                font.duplicate_instance(index);
            }
            if let Some(index) = remove_instance {
                font.remove_instance(index);
            }
            let add_instance = widgets::button(ui, t("Add instance"), widgets::ButtonKind::Secondary);
            crate::ui::hits::record(ui, "fontinfo.variable.instance.add", add_instance.rect);
            if add_instance.clicked() {
                font.add_instance();
            }
        });
}
