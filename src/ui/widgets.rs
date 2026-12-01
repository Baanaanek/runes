//! Shared UI building blocks: buttons, fields, chips and section headers.

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Margin, Pos2, Rect, Response, Sense, Stroke, TextEdit, Ui,
    Vec2,
};

use crate::icons::{self, Icon};
use crate::theme::{ink, surface, Radius};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}

pub fn button(ui: &mut Ui, label: &str, kind: ButtonKind) -> Response {
    button_enabled(ui, label, kind, true)
}

pub fn button_enabled(ui: &mut Ui, label: &str, kind: ButtonKind, enabled: bool) -> Response {
    let font = crate::theme::font(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), ink::text());
    let padding = Vec2::new(14.0, 7.0);
    let size = galley.size() + padding * 2.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    crate::ui::hits::record(ui, label, rect);
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let (bg, fg, stroke) = match kind {
        ButtonKind::Primary => {
            let bg = if !enabled {
                surface::border()
            } else if pressed || hovered {
                ink::accent_deep()
            } else {
                ink::accent_dark()
            };
            (bg, ink::on_accent(), Stroke::NONE)
        }
        ButtonKind::Secondary => {
            let bg = if !enabled {
                surface::panel()
            } else if pressed {
                surface::selected()
            } else if hovered {
                surface::hover()
            } else {
                surface::panel_raised()
            };
            let fg = if enabled { ink::text() } else { ink::faint() };
            (bg, fg, Stroke::new(1.0_f32, surface::border()))
        }
        ButtonKind::Ghost => {
            let bg = if hovered {
                surface::hover()
            } else {
                Color32::TRANSPARENT
            };
            let fg = if enabled { ink::text() } else { ink::faint() };
            (bg, fg, Stroke::NONE)
        }
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect(rect, Radius::SM, bg, stroke, egui::StrokeKind::Inside);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        crate::theme::font(12.5),
        fg,
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Small square icon button with optional chevron.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, tooltip: &str) -> Response {
    icons::icon_button(ui, icon, size, false, tooltip)
}

pub fn toggle_icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> Response {
    icons::icon_button(ui, icon, size, active, tooltip)
}

/// Uppercase section label with a small solid accent marker.
pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
        ui.painter().rect_filled(
            Rect::from_center_size(rect.center(), Vec2::splat(8.0)),
            egui::CornerRadius::same(2),
            ink::accent(),
        );
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .font(crate::theme::font(9.5))
                .color(ink::muted()),
        );
    });
    ui.add_space(2.0);
}

/// Dialog section heading with a vertical accent rule.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 14.0), Sense::hover());
        ui.painter().rect_filled(rect, Radius::FULL, ink::accent());
        ui.label(
            egui::RichText::new(text)
                .font(crate::theme::font_bold(12.0))
                .color(ink::text_strong()),
        );
    });
}

/// Vivid accent bar marking the active row in a list, sidebar or inspector.
pub fn selection_mark(painter: &egui::Painter, rect: Rect) {
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 1.0, rect.center().y - 8.0),
        Vec2::new(3.0, 16.0),
    );
    painter.rect_filled(bar, Radius::FULL, ink::accent_dark());
}

pub fn field_label(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(crate::theme::font(11.0))
            .color(ink::muted()),
    );
}

pub fn hairline(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, surface::border_soft()),
    );
}

/// A framed single-line text input.
pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let frame = egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(1.0_f32, surface::border()))
        .corner_radius(Radius::SM)
        .inner_margin(Margin::symmetric(8, 5));
    let inner = frame.show(ui, |ui| {
        ui.add_sized(
            Vec2::new(width, 18.0),
            TextEdit::singleline(value)
                .frame(false)
                .background_color(Color32::TRANSPARENT)
                .hint_text(egui::RichText::new(hint).color(ink::faint()))
                .font(crate::theme::font(12.5))
                .margin(Vec2::ZERO),
        )
    });
    inner.response
}

/// Same field with an explicit id, for buffers that must survive frames.
pub fn text_input_with_id(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    width: f32,
    id: Id,
) -> Response {
    let frame = egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(1.0_f32, surface::border()))
        .corner_radius(Radius::SM)
        .inner_margin(Margin::symmetric(8, 5));
    frame
        .show(ui, |ui| {
            ui.add_sized(
                Vec2::new(width, 18.0),
                TextEdit::singleline(value)
                    .id(id)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .hint_text(egui::RichText::new(hint).color(ink::faint()))
                    .font(crate::theme::font(12.5))
                    .margin(Vec2::ZERO),
            )
        })
        .inner
}

/// Text input with a leading icon (search fields).
pub fn search_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let frame = egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(1.0_f32, surface::border()))
        .corner_radius(Radius::SM)
        .inner_margin(Margin {
            left: 26,
            right: 8,
            top: 5,
            bottom: 5,
        });
    let inner = frame.show(ui, |ui| {
        let edit = ui.add_sized(
            Vec2::new((width - 34.0).max(40.0), 18.0),
            TextEdit::singleline(value)
                .frame(false)
                .background_color(Color32::TRANSPARENT)
                .id_salt(Id::new((hint, "search")))
                .hint_text(egui::RichText::new(hint).color(ink::faint()))
                .font(crate::theme::font(12.0))
                .margin(Vec2::ZERO),
        );
        crate::ui::hits::record(ui, hint, edit.rect);
        edit
    });
    let rect = inner.response.rect;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Vec2::splat(13.0),
        ),
        Icon::Search,
        ink::muted(),
        1.5,
    );
    // Clear button when there is text.
    if !value.is_empty() {
        let close_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Vec2::splat(14.0),
        );
        let response = ui.interact(close_rect, Id::new((hint, "clear")), Sense::click());
        icons::paint(
            ui.painter(),
            close_rect.shrink(2.0),
            Icon::Close,
            if response.hovered() {
                ink::text()
            } else {
                ink::faint()
            },
            1.6,
        );
        if response.clicked() {
            value.clear();
        }
    }
    inner.response
}

/// Numeric input with a suffix, drawn as a compact field.
pub fn number_input(ui: &mut Ui, value: &mut f64, suffix: &str, width: f32) -> Response {
    let frame = egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(1.0_f32, surface::border()))
        .corner_radius(Radius::SM)
        .inner_margin(Margin::symmetric(7, 4));
    let mut buffer = if (value.fract()).abs() < 0.005 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.2}", value)
    };
    let inner = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let response = ui.add_sized(
                Vec2::new(width - 26.0, 17.0),
                TextEdit::singleline(&mut buffer)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .font(crate::theme::font(12.5))
                    .char_limit(14)
                    .margin(Vec2::ZERO),
            );
            if !suffix.is_empty() {
                ui.label(
                    egui::RichText::new(suffix)
                        .font(crate::theme::font(10.5))
                        .color(ink::faint()),
                );
            }
            response
        })
        .inner
    });
    if inner.inner.changed() {
        if let Ok(parsed) = buffer.trim().replace(',', ".").parse::<f64>() {
            if parsed.is_finite() {
                *value = parsed;
            }
        }
    }
    inner.inner
}

/// A flat toggle row used in the start window and preferences.
pub fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let font = crate::theme::font(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, ink::muted());
    let size = Vec2::new(17.0 + 8.0 + galley.size().x, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, label, rect);
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - 7.5),
        Vec2::splat(15.0),
    );
    let fill = if *value {
        ink::accent_dark()
    } else if response.hovered() {
        surface::hover()
    } else {
        surface::panel_raised()
    };
    let stroke = if *value {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, surface::border())
    };
    ui.painter()
        .rect(box_rect, Radius::SM, fill, stroke, egui::StrokeKind::Inside);
    if *value {
        icons::paint(
            ui.painter(),
            box_rect.shrink(2.5),
            Icon::Check,
            ink::on_accent(),
            2.0,
        );
    }
    ui.painter().text(
        Pos2::new(box_rect.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        crate::theme::font(12.0),
        ink::muted(),
    );
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
}

/// Segmented control with icons only.
pub fn segmented_icons(ui: &mut Ui, icons_list: &[(Icon, &str)], selected: &mut usize) {
    let size = 26.0;
    let total = Vec2::new(size * icons_list.len() as f32 + 4.0, size + 4.0);
    let (rect, _) = ui.allocate_exact_size(total, Sense::hover());
    ui.painter().rect(
        rect,
        Radius::SM,
        surface::hover(),
        Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    for (index, (icon, tooltip)) in icons_list.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0 + index as f32 * size, rect.top() + 2.0),
            Vec2::splat(size),
        );
        let response = ui.interact(cell, Id::new(("seg", index, tooltip)), Sense::click());
        crate::ui::hits::record(ui, *tooltip, cell);
        if *selected == index {
            ui.painter().rect(
                cell.shrink(1.0),
                Radius::SM,
                surface::selected(),
                Stroke::new(1.0_f32, ink::accent_ink()),
                egui::StrokeKind::Inside,
            );
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(cell.left() + 8.0, cell.bottom() - 4.0),
                    Vec2::new(cell.width() - 16.0, 2.0),
                ),
                Radius::FULL,
                ink::accent_dark(),
            );
        }
        icons::paint(
            ui.painter(),
            cell.shrink(7.0),
            *icon,
            if *selected == index {
                ink::accent_ink()
            } else {
                ink::muted()
            },
            1.5,
        );
        if response.clicked() {
            *selected = index;
        }
        response.on_hover_text(*tooltip);
    }
}

pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = crate::theme::font(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), ink::text());
    let size = galley.size() + Vec2::new(16.0, 9.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg, stroke) = if selected {
        (ink::accent_dark(), ink::on_accent(), Stroke::NONE)
    } else if response.hovered() {
        (
            surface::hover(),
            ink::text(),
            Stroke::new(1.0_f32, surface::border()),
        )
    } else {
        (
            Color32::TRANSPARENT,
            ink::muted(),
            Stroke::new(1.0_f32, surface::border()),
        )
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect(rect, Radius::FULL, bg, stroke, egui::StrokeKind::Inside);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font.clone(),
        fg,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Colour swatch used for rune colour labels.
pub fn color_swatch(ui: &mut Ui, color: Color32, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
    let dot = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
    ui.painter().circle_filled(dot.center(), 6.0, color);
    if selected {
        ui.painter()
            .circle_stroke(dot.center(), 8.0, Stroke::new(1.5_f32, ink::text()));
    }
    response
}

pub fn rune_color(color: crate::model::RuneColor) -> Color32 {
    use crate::model::RuneColor::*;
    match color {
        None => surface::border(),
        Red => Color32::from_rgb(210, 90, 78),
        Orange => Color32::from_rgb(226, 146, 62),
        Yellow => Color32::from_rgb(224, 190, 76),
        Green => Color32::from_rgb(96, 163, 111),
        Blue => Color32::from_rgb(88, 138, 196),
        Purple => Color32::from_rgb(142, 116, 190),
        Pink => Color32::from_rgb(205, 118, 156),
        Gray => Color32::from_rgb(150, 146, 138),
    }
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), crate::theme::font(10.0), color);
    let size = galley.size() + Vec2::new(12.0, 5.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(
        rect,
        Radius::FULL,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        crate::theme::font(10.0),
        color,
    );
}

/// Draws a soft drop shadow behind a rounded rectangle.
pub fn soft_shadow(painter: &egui::Painter, rect: Rect, corner: egui::CornerRadius, blur: f32) {
    let shadow = rect.translate(Vec2::new(0.0, 4.0)).expand(blur * 0.4);
    painter.rect_filled(
        shadow,
        egui::CornerRadius::same((corner.nw as f32 + blur * 0.5) as u8),
        ink::shadow(12),
    );
}

pub fn tooltip_text(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .font(FontId::proportional(11.5))
        .color(ink::text())
}

/// Compact zoom control: minus, percentage, plus.
pub fn zoom_control(ui: &mut Ui, zoom: f32) -> i32 {
    let mut change = 0;
    ui.allocate_ui_with_layout(
        Vec2::new(96.0, 26.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icons::icon_button(ui, Icon::Minus, 24.0, false, crate::i18n::t("Zoom out"))
                .clicked()
            {
                change = -1;
            }
            let text = if zoom > 0.0 {
                format!("{:.0}%", zoom * 100.0)
            } else {
                crate::i18n::t("Fit").to_string()
            };
            let (label_rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::hover());
            ui.painter().text(
                label_rect.center(),
                Align2::CENTER_CENTER,
                text,
                crate::theme::font(10.0),
                ink::muted(),
            );
            if icons::icon_button(ui, Icon::Plus, 24.0, false, crate::i18n::t("Zoom in")).clicked()
            {
                change = 1;
            }
        },
    );
    change
}
