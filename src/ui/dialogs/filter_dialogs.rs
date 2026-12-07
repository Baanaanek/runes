//! The floating dialogs of the Filter menu. Each one keeps its last value in
//! `FilterValues`, so the same setting can be applied to several runes.

use super::*;
use crate::edits::Filter;
use crate::filters::Cap;

fn footer(ui: &mut Ui, ready: bool, prefix: &str, apply: &mut bool, cancel: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::SM;
        let response =
            widgets::button_enabled(ui, t("Apply"), widgets::ButtonKind::Primary, ready);
        crate::ui::hits::record(ui, format!("{prefix}.apply"), response.rect);
        if response.clicked() {
            *apply = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let response = widgets::button(ui, t("Cancel"), widgets::ButtonKind::Ghost);
            crate::ui::hits::record(ui, format!("{prefix}.cancel"), response.rect);
            if response.clicked() {
                *cancel = true;
            }
        });
    });
}

fn filter_window<'a>(title: &str, id: &str) -> egui::Window<'a> {
    egui::Window::new(title)
        .id(Id::new(id))
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
}

pub(super) fn round_corners(
    app: &mut RunesApp,
    ctx: &egui::Context,
    mut state: RoundCornersState,
) {
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let ready = app.filter_ready();

    filter_window(t("Round Corners"), "filter-round-corners")
        .open(&mut open)
        .show(ctx, |ui| {
            caption(
                ui,
                t("Rounds the selected corners, or all of them"),
                ink::muted(),
            );
            ui.add_space(theme::space::MD);
            egui::Grid::new("filter-round-corners-fields")
                .num_columns(2)
                .spacing(Vec2::new(theme::space::MD, theme::space::SM))
                .show(ui, |ui| {
                    widgets::field_label(ui, t("Radius"));
                    let response = widgets::number_input(ui, &mut state.radius, "", 90.0);
                    crate::ui::hits::record(ui, "round_corners.radius", response.rect);
                    ui.end_row();
                });
            ui.add_space(theme::space::LG);
            footer(ui, ready, "round_corners", &mut apply, &mut cancel);
        });

    if apply {
        app.filter_values.radius = state.radius;
        if app.apply_filter_now(Filter::RoundCorners(state.radius)) {
            app.modal = Modal::None;
        } else {
            app.modal = Modal::RoundCorners(state);
            app.notify(t("The filter leaves this drawing as it is."));
        }
        return;
    }
    if !open || cancel {
        return;
    }
    app.modal = Modal::RoundCorners(state);
}

pub(super) fn simplify(app: &mut RunesApp, ctx: &egui::Context, mut state: SimplifyState) {
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let ready = app.filter_ready();

    filter_window(t("Simplify"), "filter-simplify")
        .open(&mut open)
        .show(ctx, |ui| {
            caption(
                ui,
                t("Removes nodes; the outline may move by this distance"),
                ink::muted(),
            );
            ui.add_space(theme::space::MD);
            egui::Grid::new("filter-simplify-fields")
                .num_columns(2)
                .spacing(Vec2::new(theme::space::MD, theme::space::SM))
                .show(ui, |ui| {
                    widgets::field_label(ui, t("Tolerance"));
                    let response = widgets::number_input(ui, &mut state.tolerance, "", 90.0);
                    crate::ui::hits::record(ui, "simplify.tolerance", response.rect);
                    ui.end_row();
                });
            ui.add_space(theme::space::LG);
            footer(ui, ready, "simplify", &mut apply, &mut cancel);
        });

    if apply {
        app.filter_values.tolerance = state.tolerance;
        if app.apply_filter_now(Filter::Simplify(state.tolerance)) {
            app.modal = Modal::None;
        } else {
            app.modal = Modal::Simplify(state);
            app.notify(t("The filter leaves this drawing as it is."));
        }
        return;
    }
    if !open || cancel {
        return;
    }
    app.modal = Modal::Simplify(state);
}

pub(super) fn slant(app: &mut RunesApp, ctx: &egui::Context, mut state: SlantState) {
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let ready = app.filter_ready();

    filter_window(t("Slant"), "filter-slant")
        .open(&mut open)
        .show(ctx, |ui| {
            caption(
                ui,
                t("Leans the drawing to the right around the baseline"),
                ink::muted(),
            );
            ui.add_space(theme::space::MD);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Angle"));
                let response = widgets::number_input(ui, &mut state.angle, "°", 90.0);
                crate::ui::hits::record(ui, "slant.angle", response.rect);
            });
            let response = widgets::slider(
                ui,
                egui::Slider::new(&mut state.angle, -80.0..=80.0).show_value(false),
            );
            crate::ui::hits::record(ui, "slant.angle.slider", response.rect);
            ui.add_space(theme::space::LG);
            footer(ui, ready, "slant", &mut apply, &mut cancel);
        });

    if apply {
        app.filter_values.slant = state.angle;
        if app.apply_slant(state.angle) {
            app.modal = Modal::None;
        } else {
            app.modal = Modal::Slant(state);
            app.notify(t("The filter leaves this drawing as it is."));
        }
        return;
    }
    if !open || cancel {
        return;
    }
    app.modal = Modal::Slant(state);
}

pub(super) fn stroke(app: &mut RunesApp, ctx: &egui::Context, mut state: StrokeState) {
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let ready = app.filter_ready();

    filter_window(t("Stroke"), "filter-stroke")
        .open(&mut open)
        .show(ctx, |ui| {
            caption(ui, t("Turns contours into strokes of this width"), ink::muted());
            ui.add_space(theme::space::MD);
            egui::Grid::new("filter-stroke-fields")
                .num_columns(2)
                .spacing(Vec2::new(theme::space::MD, theme::space::SM))
                .show(ui, |ui| {
                    widgets::field_label(ui, t("Width"));
                    let response = widgets::number_input(ui, &mut state.width, "", 90.0);
                    crate::ui::hits::record(ui, "stroke.width", response.rect);
                    ui.end_row();
                });
            ui.add_space(theme::space::SM);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::XXS;
                widgets::field_label(ui, t("Stroke ends"));
                for (cap, icon, label, hit) in [
                    (Cap::Butt, Icon::LineCapButt, t("Flat"), "flat"),
                    (Cap::Square, Icon::LineCapSquare, t("Square"), "square"),
                    (Cap::Round, Icon::LineCapRound, t("Round"), "round"),
                ] {
                    let response = widgets::toggle_icon_button(
                        ui,
                        icon,
                        28.0,
                        state.cap == cap,
                        label,
                    );
                    crate::ui::hits::record(ui, format!("stroke.cap.{hit}"), response.rect);
                    if response.clicked() {
                        state.cap = cap;
                    }
                }
            });
            ui.add_space(theme::space::LG);
            footer(ui, ready, "stroke", &mut apply, &mut cancel);
        });

    if apply {
        app.filter_values.stroke = state.width;
        app.filter_values.cap = state.cap;
        if app.apply_filter_now(Filter::Stroke(state.width, state.cap)) {
            app.modal = Modal::None;
        } else {
            app.modal = Modal::Stroke(state);
            app.notify(t("The filter leaves this drawing as it is."));
        }
        return;
    }
    if !open || cancel {
        return;
    }
    app.modal = Modal::Stroke(state);
}
