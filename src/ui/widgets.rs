//! Shared UI building blocks: buttons, fields, chips and section headers.

use eframe::egui::{
    self, Align2, Color32, Id, Margin, Pos2, Rect, Response, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::icons::{self, Icon};
use crate::theme::{ink, space, surface, type_scale, Radius};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}

pub fn button(ui: &mut Ui, label: &str, kind: ButtonKind) -> Response {
    button_enabled(ui, label, kind, true)
}

/// Width that `button` takes for `label`, to make room for a row of them.
pub fn button_width(ui: &Ui, label: &str) -> f32 {
    let font = crate::theme::font_medium(type_scale::BUTTON);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, ink::text());
    galley.size().x + 2.0 * space::XL
}

pub fn button_enabled(ui: &mut Ui, label: &str, kind: ButtonKind, enabled: bool) -> Response {
    let font = crate::theme::font_medium(type_scale::BUTTON);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), ink::text());
    let padding = Vec2::new(space::XL, space::SM + 1.0);
    let size = galley.size() + padding * 2.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    crate::ui::hits::record(ui, label, rect);
    let hovered = enabled && response.hovered();
    let focused = enabled && response.has_focus();
    let pressed = enabled && response.is_pointer_button_down_on();
    let (bg, fg, stroke) = match kind {
        ButtonKind::Primary => {
            let bg = if !enabled {
                surface::field()
            } else if pressed {
                ink::accent_pressed()
            } else if hovered || focused {
                ink::accent_hover()
            } else {
                ink::accent_dark()
            };
            let fg = if enabled {
                ink::on_accent()
            } else {
                ink::faint()
            };
            (bg, fg, Stroke::NONE)
        }
        ButtonKind::Secondary => {
            let bg = if !enabled {
                surface::panel()
            } else if pressed || focused {
                surface::selected()
            } else if hovered {
                surface::hover()
            } else {
                surface::field()
            };
            let fg = if enabled { ink::text() } else { ink::faint() };
            (bg, fg, Stroke::NONE)
        }
        ButtonKind::Ghost => {
            let bg = if hovered || focused {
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
            .rect(rect, Radius::FULL, bg, stroke, egui::StrokeKind::Inside);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        crate::theme::font_medium(type_scale::BUTTON),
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

/// Quiet section label in normal sentence case, as in the v2 design system.
pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(space::XS);
    ui.label(
        egui::RichText::new(text)
            .font(crate::theme::font_bold(type_scale::LABEL))
            .color(ink::section()),
    );
    ui.add_space(space::XS);
}

/// Section label with its icon, laid out to content width so it also works
/// inside the compact layer header without pushing the trailing buttons.
pub fn section_label_icon(ui: &mut Ui, icon: Icon, text: &str) {
    // In a row the space would move the label away from the others.
    let stacked = ui.layout().is_vertical();
    if stacked {
        ui.add_space(space::XS);
    }
    let font = crate::theme::font_bold(type_scale::LABEL);
    let color = ink::section();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let icon_size = 12.0;
    let gap = 6.0;
    let height = galley.size().y.max(icon_size);
    let width = icon_size + gap + galley.size().x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + icon_size * 0.5, rect.center().y),
        Vec2::splat(icon_size),
    );
    icons::paint(ui.painter(), icon_rect, icon, color, 1.5);
    ui.painter().galley(
        Pos2::new(
            rect.left() + icon_size + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
    if stacked {
        ui.add_space(space::XS);
    }
}

/// Dialog section heading in the same quiet case as inspector sections.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(space::XS);
    ui.label(
        egui::RichText::new(text)
            .font(crate::theme::font_bold(type_scale::LABEL))
            .color(ink::section()),
    );
    ui.add_space(space::XS);
}

/// Height of the text line inside a framed number input.
const FIELD_TEXT_HEIGHT: f32 = 17.0;

/// Height the row inside a field frame takes: egui rows are at least one
/// interaction height tall, even around the shorter text line.
const FIELD_ROW_HEIGHT: f32 = 26.0;

/// Outer height of a framed input: its text line plus the frame's vertical
/// margin and border.
pub fn field_height() -> f32 {
    FIELD_ROW_HEIGHT + 2.0 * space::XS + 2.0
}

/// Label in front of a field. In a row it takes the height of the field, so
/// its text sits on the field's centre line instead of riding above it: egui
/// places the label before the taller field grows the row.
pub fn field_label(ui: &mut Ui, text: &str) {
    let rich = egui::RichText::new(text)
        .font(crate::theme::font(type_scale::LABEL))
        .color(ink::muted());
    if !ui.layout().main_dir().is_horizontal() {
        ui.label(rich);
        return;
    }
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        crate::theme::font(type_scale::LABEL),
        ink::muted(),
    );
    let size = Vec2::new(galley.size().x, field_height().max(galley.size().y));
    // A child scope is placed like the fields next to it (they are scopes
    // too), so label and field share one centre line, also in grids.
    ui.scope(|ui| {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().galley(
            Pos2::new(rect.left(), rect.center().y - galley.size().y * 0.5),
            galley,
            ink::muted(),
        );
    });
}

/// Field label with a small semantic icon in front, for the compact metric
/// rows where the icon explains the abbreviation.
pub fn field_label_icon(ui: &mut Ui, icon: Icon, text: &str) {
    let font = crate::theme::font(type_scale::LABEL);
    let color = ink::muted();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(11.0 + 4.0 + galley.size().x, galley.size().y.max(15.0)),
        Sense::hover(),
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 5.5, rect.center().y),
            Vec2::splat(11.0),
        ),
        icon,
        color,
        1.5,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + 15.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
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

/// Single-line field that writes into `value` while typing. Properties of the
/// document use [`crate::ui::fields`] instead, which commits once.
pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let id = ui.next_auto_id().with("text");
    text_input_with_id(ui, value, hint, width, id)
}

/// Same field with an explicit id, for buffers that must survive frames.
pub fn text_input_with_id(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    width: f32,
    id: Id,
) -> Response {
    let focused = ui.memory(|memory| memory.has_focus(id));
    let response = field_frame(space::SM, focused)
        .show(ui, |ui| {
            ui.add_sized(
                Vec2::new(width, 18.0),
                TextEdit::singleline(value)
                    .id(id)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .hint_text(egui::RichText::new(hint).color(ink::faint()))
                    .font(crate::theme::font(type_scale::SMALL))
                    .margin(Vec2::ZERO),
            )
        })
        .inner;
    response
}

/// Multi-line field with an explicit id.
pub fn text_area_with_id(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    width: f32,
    rows: usize,
    id: Id,
) -> Response {
    let focused = ui.memory(|memory| memory.has_focus(id));
    let response = field_frame(space::SM, focused)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(value)
                    .id(id)
                    .desired_width(width)
                    .desired_rows(rows)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .hint_text(egui::RichText::new(hint).color(ink::faint()))
                    .font(crate::theme::font(type_scale::SMALL))
                    .margin(Vec2::ZERO),
            )
        })
        .inner;
    response
}

/// Light input surface with a hairline; the focused field gets the accent.
fn field_frame(vertical: f32, focused: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(
            1.0_f32,
            if focused {
                ink::accent()
            } else {
                surface::border()
            },
        ))
        .corner_radius(Radius::SM)
        .inner_margin(Margin::symmetric(space::MD as i8, vertical as i8))
}

/// Shows which field receives the typing.
fn focus_ring(ui: &Ui, rect: Rect, focused: bool) {
    if focused {
        ui.painter().rect_stroke(
            rect,
            Radius::SM,
            Stroke::new(1.0_f32, ink::accent()),
            egui::StrokeKind::Inside,
        );
    }
}

/// Text input with a leading icon (search fields).
pub fn search_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let frame = egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::new(1.0_f32, surface::border()))
        .corner_radius(Radius::FULL)
        .inner_margin(Margin {
            left: 28,
            right: space::MD as i8,
            top: space::SM as i8,
            bottom: space::SM as i8,
        });
    let inner = frame.show(ui, |ui| {
        let layout = egui::Layout::centered_and_justified(ui.layout().main_dir());
        let size = Vec2::new((width - 34.0).max(40.0), 18.0);
        let output = ui
            .allocate_ui_with_layout(size, layout, |ui| {
                TextEdit::singleline(value)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .id_salt(Id::new((hint, "search")))
                    .hint_text(egui::RichText::new(hint).color(ink::faint()))
                    .font(crate::theme::font(type_scale::SMALL))
                    .margin(Vec2::ZERO)
                    // The row sits in the middle of the field, not at its top.
                    .vertical_align(egui::Align::Center)
                    .show(ui)
            })
            .inner;
        crate::ui::hits::record(ui, hint, output.response.rect);
        // The text row: Inter centres its capitals in the row, so this is
        // also the optical middle of the text the magnifier lines up with.
        let row = Rect::from_min_size(
            output.galley_pos,
            Vec2::new(output.galley.size().x.max(1.0), output.galley.size().y),
        );
        crate::ui::hits::record(ui, format!("search.text.{hint}"), row);
        (output.response, row.center().y)
    });
    let rect = inner.response.rect;
    let (edit, text_middle) = inner.inner;
    // Roadmap 38: the magnifier follows the text row, not the frame, so the
    // two stay on one line at every scale.
    let magnifier = Rect::from_center_size(
        Pos2::new(rect.left() + 16.0, text_middle),
        Vec2::splat(13.0),
    );
    crate::ui::hits::record(ui, format!("search.icon.{hint}"), magnifier);
    icons::paint_ink_centered(ui.painter(), magnifier, Icon::Search, ink::icon_muted());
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
                ink::icon_muted()
            },
            1.6,
        );
        if response.clicked() {
            value.clear();
        }
    }
    edit
}

/// Numeric input with a suffix, drawn as a compact field.
///
/// The typed text stays untouched while the field has the focus, so a minus
/// sign, a trailing comma or an empty field are allowed on the way to a value.
/// Simple arithmetic works (`600/2`), the arrow keys step by 1 and with Shift
/// by 10, and Escape restores the value from before the edit. `changed()` is
/// only set when `value` really changed.
pub fn number_input(ui: &mut Ui, value: &mut f64, suffix: &str, width: f32) -> Response {
    #[derive(Clone)]
    struct Typing {
        text: String,
        original: f64,
    }
    let mut inner = field_frame(space::XS, false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let id = ui.next_auto_id().with("number");
            let focused = ui.memory(|memory| memory.has_focus(id));
            let typing = focused
                .then(|| ui.data(|data| data.get_temp::<Typing>(id)))
                .flatten();
            let original = typing.as_ref().map_or(*value, |typing| typing.original);
            let mut text = typing
                .map(|typing| typing.text)
                .unwrap_or_else(|| format_number(*value));
            let step = if focused {
                ui.input_mut(|input| {
                    let mut step = 0.0;
                    for (key, sign) in [(egui::Key::ArrowUp, 1.0), (egui::Key::ArrowDown, -1.0)] {
                        step +=
                            sign * input.count_and_consume_key(egui::Modifiers::NONE, key) as f64;
                        step += 10.0
                            * sign
                            * input.count_and_consume_key(egui::Modifiers::SHIFT, key) as f64;
                    }
                    step
                })
            } else {
                0.0
            };
            let unit = if suffix.is_empty() { 0.0 } else { 14.0 };
            let mut response = ui.add_sized(
                Vec2::new(width - 26.0 - unit, FIELD_TEXT_HEIGHT),
                TextEdit::singleline(&mut text)
                    .id(id)
                    .frame(false)
                    .background_color(Color32::TRANSPARENT)
                    .font(crate::theme::font(type_scale::SMALL))
                    .char_limit(24)
                    .margin(Vec2::ZERO),
            );
            let mut entered = response.changed().then(|| evaluate_number(&text)).flatten();
            if step != 0.0 {
                entered = Some(*value + step);
                text = format_number(*value + step);
            }
            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                entered = Some(original);
            }
            response.flags.remove(egui::response::Flags::CHANGED);
            if let Some(entered) = entered.filter(|entered| *entered != *value) {
                *value = entered;
                response.mark_changed();
            }
            if response.has_focus() {
                ui.data_mut(|data| data.insert_temp(id, Typing { text, original }));
            } else {
                ui.data_mut(|data| data.remove::<Typing>(id));
            }
            if !suffix.is_empty() {
                let room = Vec2::new(unit - space::XS, FIELD_TEXT_HEIGHT);
                let (rect, _) = ui.allocate_exact_size(room, Sense::hover());
                ui.painter().text(
                    rect.right_center(),
                    egui::Align2::RIGHT_CENTER,
                    suffix,
                    crate::theme::font(type_scale::CAPTION),
                    ink::faint(),
                );
            }
            response
        })
        .inner
    });
    focus_ring(ui, inner.response.rect, inner.inner.has_focus());
    inner.inner.rect = inner.response.rect;
    inner.inner
}

/// Slider with a rail that shows on every surface.
pub fn slider(ui: &mut Ui, slider: egui::Slider<'_>) -> Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = surface::border();
        visuals.widgets.inactive.fg_stroke.color = ink::text();
        visuals.selection.bg_fill = ink::accent_dark();
        ui.add(slider.trailing_fill(true))
    })
    .inner
}

/// Shortest text that keeps two decimals.
pub fn format_number(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

/// Evaluates `+ - * /` and parentheses. Commas count as decimal points.
pub fn evaluate_number(text: &str) -> Option<f64> {
    struct Parser<'a> {
        rest: &'a str,
        depth: usize,
    }
    impl Parser<'_> {
        fn next_is(&mut self, options: &[char]) -> Option<char> {
            self.rest = self.rest.trim_start();
            let ch = self.rest.chars().next().filter(|ch| options.contains(ch))?;
            self.rest = &self.rest[ch.len_utf8()..];
            Some(ch)
        }
        fn sum(&mut self) -> Option<f64> {
            let mut value = self.product()?;
            while let Some(op) = self.next_is(&['+', '-']) {
                let other = self.product()?;
                value += if op == '+' { other } else { -other };
            }
            Some(value)
        }
        fn product(&mut self) -> Option<f64> {
            let mut value = self.factor()?;
            while let Some(op) = self.next_is(&['*', '/']) {
                let other = self.factor()?;
                value = if op == '*' {
                    value * other
                } else {
                    value / other
                };
            }
            Some(value)
        }
        fn factor(&mut self) -> Option<f64> {
            self.depth += 1;
            if self.depth > 32 {
                return None;
            }
            let value = if let Some(sign) = self.next_is(&['+', '-', '−']) {
                let value = self.factor()?;
                if sign == '+' {
                    value
                } else {
                    -value
                }
            } else if self.next_is(&['(']).is_some() {
                let value = self.sum()?;
                self.next_is(&[')'])?;
                value
            } else {
                self.rest = self.rest.trim_start();
                let end = self
                    .rest
                    .find(|ch: char| !ch.is_ascii_digit() && ch != '.' && ch != ',')
                    .unwrap_or(self.rest.len());
                let (number, rest) = self.rest.split_at(end);
                self.rest = rest;
                number.replace(',', ".").parse::<f64>().ok()?
            };
            self.depth -= 1;
            Some(value)
        }
    }
    let mut parser = Parser {
        rest: text,
        depth: 0,
    };
    let value = parser.sum()?;
    (parser.rest.trim().is_empty() && value.is_finite()).then_some(value)
}

/// A flat toggle row used in the start window and preferences.
pub fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let font = crate::theme::font(type_scale::SMALL);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, ink::muted());
    let size = Vec2::new(17.0 + 8.0 + galley.size().x, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, label, rect);
    let focused = response.has_focus();
    if focused || response.hovered() {
        ui.painter().rect_filled(
            rect,
            Radius::SM,
            if focused {
                surface::selected()
            } else {
                surface::hover()
            },
        );
    }
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - 7.5),
        Vec2::splat(15.0),
    );
    if *value {
        ui.painter()
            .rect_filled(box_rect, Radius::SM, ink::accent_dark());
    } else {
        // Framed like the input fields, so the empty box shows on every
        // surface, cards included.
        ui.painter().rect(
            box_rect,
            Radius::SM,
            surface::panel_raised(),
            Stroke::new(1.0_f32, surface::border()),
            egui::StrokeKind::Inside,
        );
    }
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
        crate::theme::font(type_scale::SMALL),
        if focused {
            ink::text_strong()
        } else {
            ink::muted()
        },
    );
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Segmented control with icons only, drawn as the same quiet capsule as the
/// header's action group. The chosen segment is a soft green chip.
pub fn segmented_icons(ui: &mut Ui, icons_list: &[(Icon, &str)], selected: &mut usize) {
    let size = Vec2::new(32.0, 28.0);
    let inset = 1.0;
    let total = Vec2::new(
        size.x * icons_list.len() as f32 + inset * 2.0,
        size.y + inset * 2.0,
    );
    let (rect, _) = ui.allocate_exact_size(total, Sense::hover());
    ui.painter().rect(
        rect,
        Radius::FULL,
        surface::panel(),
        Stroke::new(1.0_f32, surface::border_soft()),
        egui::StrokeKind::Inside,
    );
    for (index, (icon, tooltip)) in icons_list.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(
                rect.left() + inset + index as f32 * size.x,
                rect.top() + inset,
            ),
            size,
        );
        let response = ui.interact(cell, Id::new(("seg", index, tooltip)), Sense::click());
        crate::ui::hits::record(ui, *tooltip, cell);
        let chosen = *selected == index;
        if chosen {
            ui.painter()
                .rect_filled(cell, Radius::FULL, ink::accent_soft());
        } else if response.has_focus() {
            ui.painter()
                .rect_filled(cell, Radius::FULL, surface::selected());
        } else if response.hovered() {
            ui.painter()
                .rect_filled(cell, Radius::FULL, surface::hover());
        }
        icons::paint(
            ui.painter(),
            Rect::from_center_size(cell.center(), Vec2::splat(16.0)),
            *icon,
            if chosen {
                ink::accent_ink()
            } else if response.has_focus() || response.hovered() {
                ink::text_strong()
            } else {
                ink::icon_muted()
            },
            1.5,
        );
        if response.clicked() {
            *selected = index;
        }
        response
            .on_hover_text(*tooltip)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

/// Header button that shows or hides a side panel. It stays quiet: the open
/// panel itself shows the state, so the icon only darkens a little.
pub fn panel_toggle(ui: &mut Ui, icon: Icon, open: bool, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    crate::ui::hits::record(ui, tooltip, rect);
    let hovered = response.hovered();
    let focused = response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    if pressed || focused {
        ui.painter()
            .rect_filled(rect, Radius::SM, surface::selected());
    } else if hovered {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let color = if hovered || focused || pressed {
        ink::text_strong()
    } else if open {
        ink::muted()
    } else {
        ink::icon_muted()
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
        icon,
        color,
        1.5,
    );
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Capsule that groups related header actions, like a segmented control.
pub fn toolbar_group<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(surface::panel())
        .stroke(Stroke::new(1.0_f32, surface::border_soft()))
        .corner_radius(Radius::FULL)
        .inner_margin(Margin::same(space::HAIR as i8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            add_contents(ui)
        })
        .inner
}

/// Round icon button inside a [`toolbar_group`].
pub fn group_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(32.0, 28.0), sense);
    crate::ui::hits::record(ui, tooltip, rect);
    let hovered = enabled && response.hovered();
    let focused = enabled && response.has_focus();
    let pressed = enabled && response.is_pointer_button_down_on();
    if pressed || focused {
        ui.painter()
            .rect_filled(rect, Radius::FULL, surface::selected());
    } else if hovered {
        ui.painter()
            .rect_filled(rect, Radius::FULL, surface::hover());
    }
    let color = if !enabled {
        ink::alpha(ink::icon_muted(), 110)
    } else if hovered || focused || pressed {
        ink::text_strong()
    } else {
        ink::muted()
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
        icon,
        color,
        1.5,
    );
    let response = response.on_hover_text(tooltip);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Thin vertical rule between action clusters in a [`toolbar_group`].
pub fn group_divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 28.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.center().y - 7.0),
            Pos2::new(rect.center().x, rect.center().y + 7.0),
        ],
        Stroke::new(1.0_f32, surface::border()),
    );
}

/// Capsule that opens a list, with a leading icon and a chevron.
pub fn pill_dropdown(ui: &mut Ui, icon: Icon, label: &str, tooltip: &str) -> Response {
    let font = crate::theme::font_medium(type_scale::LABEL);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, ink::text());
    let icon_size = 14.0;
    let chevron = 12.0;
    let pad = space::LG;
    let gap = space::SM;
    let size = Vec2::new(
        pad + icon_size + gap + galley.size().x + gap + chevron + space::MD,
        30.0,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, tooltip, rect);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let bg = if open || response.has_focus() || response.is_pointer_button_down_on() {
        surface::selected()
    } else if response.hovered() {
        surface::hover()
    } else {
        surface::panel()
    };
    ui.painter().rect(
        rect,
        Radius::FULL,
        bg,
        Stroke::new(1.0_f32, surface::border_soft()),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + pad;
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        ),
        icon,
        ink::muted(),
        1.5,
    );
    x += icon_size + gap;
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        ink::text(),
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.right() - space::MD - chevron * 0.5, rect.center().y),
            Vec2::splat(chevron),
        ),
        Icon::ChevronDown,
        ink::muted(),
        1.5,
    );
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = crate::theme::font(type_scale::LABEL);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), ink::text());
    let size = galley.size() + Vec2::new(16.0, 9.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg, stroke) = if selected {
        (ink::accent_dark(), ink::on_accent(), Stroke::NONE)
    } else if response.has_focus() {
        (surface::selected(), ink::text_strong(), Stroke::NONE)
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
    ui.painter()
        .rect(rect, Radius::FULL, bg, stroke, egui::StrokeKind::Inside);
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
    } else if response.has_focus() {
        ui.painter()
            .circle_stroke(dot.center(), 8.0, Stroke::new(1.5_f32, ink::accent_ink()));
    } else if response.hovered() {
        ui.painter()
            .circle_stroke(dot.center(), 8.0, Stroke::new(1.0_f32, surface::border()));
    }
    response
}

pub fn rune_color(color: crate::model::RuneColor) -> Color32 {
    use crate::model::RuneColor::*;
    match color {
        None => surface::border(),
        Red => ink::rune_red(),
        Orange => ink::rune_orange(),
        Yellow => ink::rune_yellow(),
        Green => ink::rune_green(),
        Blue => ink::rune_blue(),
        Purple => ink::rune_purple(),
        Pink => ink::rune_pink(),
        Gray => ink::rune_gray(),
    }
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        crate::theme::font(type_scale::CAPTION),
        color,
    );
    let size = galley.size() + Vec2::new(12.0, 5.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, Radius::FULL, ink::alpha(color, 26));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        crate::theme::font(type_scale::CAPTION),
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
        .font(crate::theme::font(type_scale::LABEL))
        .color(ink::text())
}

/// Compact zoom control: minus, percentage, plus.
pub fn zoom_control(ui: &mut Ui, zoom: f32) -> i32 {
    let mut change = 0;
    ui.allocate_ui_with_layout(
        Vec2::new(96.0, 26.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = space::XXS;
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
                crate::theme::font(type_scale::CAPTION),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_accept_arithmetic_and_reject_fragments() {
        assert_eq!(evaluate_number("600/2"), Some(300.0));
        assert_eq!(evaluate_number("-12,5"), Some(-12.5));
        assert_eq!(evaluate_number("2*(10+5)-1"), Some(29.0));
        assert_eq!(evaluate_number("12."), Some(12.0));
        for fragment in ["", "-", "12+", "1/0", "a", "(1", "1 2"] {
            assert_eq!(evaluate_number(fragment), None, "{fragment}");
        }
        assert_eq!(format_number(12.0), "12");
        assert_eq!(format_number(12.5), "12.5");
        assert_eq!(format_number(-0.001), "0");
        assert_eq!(format_number(100.0), "100");
    }
}

/// Field that opens a list of choices, styled like the text fields. Use it
/// instead of `egui::ComboBox`, whose triangle and frame do not match.
pub fn select<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: &str,
    current: &mut T,
    options: &[(T, String)],
    width: f32,
) -> Response {
    let label = options
        .iter()
        .find(|(value, _)| value == current)
        .map(|(_, label)| label.as_str())
        .unwrap_or_default();
    let (rect, mut response) = ui.allocate_exact_size(
        Vec2::new(width, crate::theme::theme_row_height() + space::XXS),
        Sense::click(),
    );
    crate::ui::hits::record(ui, id_salt, rect);
    let popup_id = Id::new(("select", id_salt));
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let active = open || response.has_focus();
    ui.painter().rect(
        rect,
        Radius::SM,
        if response.hovered() && !active {
            surface::panel()
        } else {
            surface::panel_raised()
        },
        Stroke::new(
            1.0_f32,
            if active {
                ink::accent()
            } else {
                surface::border()
            },
        ),
        egui::StrokeKind::Inside,
    );
    let chevron = space::LG;
    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + space::MD + space::XXS, rect.top()),
        Pos2::new(rect.right() - chevron - space::MD * 2.0, rect.bottom()),
    );
    ui.painter().with_clip_rect(text_rect).text(
        text_rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        crate::theme::font(type_scale::SMALL),
        ink::text(),
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.right() - space::MD - chevron * 0.5, rect.center().y),
            Vec2::splat(chevron),
        ),
        Icon::ChevronDown,
        ink::muted(),
        1.5,
    );
    let mut chosen = *current;
    egui::Popup::menu(&response)
        .id(popup_id)
        .width(width)
        .show(|ui| {
            ui.set_min_width(width - space::MD * 2.0);
            for (value, label) in options {
                if ui.selectable_label(*value == chosen, label).clicked() {
                    chosen = *value;
                    ui.close();
                }
            }
        });
    if chosen != *current {
        *current = chosen;
        response.mark_changed();
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
