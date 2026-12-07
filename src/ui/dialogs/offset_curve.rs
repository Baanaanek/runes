//! The Offset Curve dialog: an independent horizontal and vertical offset,
//! optionally joined into a stroke.

use super::*;
use crate::filters::{Cap, Join};

pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context, mut state: OffsetCurveState) {
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let mut linked = state.linked;
    let mut settings = state.settings;
    let ready = app.filter_ready();

    egui::Window::new(t("Offset Curve"))
        .id(Id::new("offset-curve"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            caption(
                ui,
                t("Changes the thickness of stems horizontally and vertically"),
                ink::muted(),
            );
            ui.add_space(theme::space::MD);

            if linked {
                settings.vertical = settings.horizontal;
            }
            egui::Grid::new("offset-curve-fields")
                .num_columns(3)
                .spacing(Vec2::new(theme::space::MD, theme::space::SM))
                .show(ui, |ui| {
                    widgets::field_label(ui, t("Horizontal"));
                    let response = widgets::number_input(ui, &mut settings.horizontal, "", 80.0);
                    crate::ui::hits::record(ui, "offset_curve.horizontal", response.rect);
                    if response.changed() && linked {
                        settings.vertical = settings.horizontal;
                    }
                    let response = widgets::toggle_icon_button(
                        ui,
                        Icon::Lock,
                        26.0,
                        linked,
                        t("Same value for both"),
                    );
                    crate::ui::hits::record(ui, "offset_curve.link", response.rect);
                    if response.clicked() {
                        linked = !linked;
                        if linked {
                            settings.vertical = settings.horizontal;
                        }
                    }
                    ui.end_row();

                    widgets::field_label(ui, t("Vertical"));
                    let response = ui
                        .add_enabled_ui(!linked, |ui| {
                            widgets::number_input(ui, &mut settings.vertical, "", 80.0)
                        })
                        .inner;
                    crate::ui::hits::record(ui, "offset_curve.vertical", response.rect);
                    ui.end_row();
                });
            ui.add_space(theme::space::SM);

            let response = widgets::checkbox(ui, &mut settings.make_stroke, t("Make Stroke"));
            crate::ui::hits::record(ui, "offset_curve.make_stroke", response.rect);
            if response.clicked() && !settings.make_stroke {
                settings.auto_stroke = false;
            }
            let auto = ui
                .add_enabled_ui(settings.make_stroke, |ui| {
                    let response =
                        widgets::checkbox(ui, &mut settings.auto_stroke, t("Auto Stroke"));
                    crate::ui::hits::record(ui, "offset_curve.auto_stroke", response.rect);
                    response
                })
                .inner
                .on_hover_text(t("Keeps the vertical dimensions of the drawing"));
            if auto.clicked() && settings.auto_stroke {
                settings.position = 50.0;
            }
            ui.add_space(theme::space::XS);

            let assume_center = settings.make_stroke && settings.auto_stroke;
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Position"));
                let response = ui
                    .add_enabled_ui(!assume_center, |ui| {
                        widgets::number_input(ui, &mut settings.position, "%", 70.0)
                    })
                    .inner;
                crate::ui::hits::record(ui, "offset_curve.position", response.rect);
                caption(ui, t("0 % left · 100 % right"), ink::faint());
            });
            let response = ui
                .add_enabled_ui(!assume_center, |ui| {
                    widgets::slider(
                        ui,
                        egui::Slider::new(&mut settings.position, 0.0..=100.0)
                            .show_value(false),
                    )
                })
                .inner;
            crate::ui::hits::record(ui, "offset_curve.position.slider", response.rect);
            if assume_center {
                settings.position = 50.0;
            }
            ui.add_space(theme::space::SM);

            let response =
                widgets::checkbox(ui, &mut settings.keep_compatible, t("Keep Compatible"));
            crate::ui::hits::record(ui, "offset_curve.keep_compatible", response.rect);
            ui.add_space(theme::space::XS);

            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Corners"));
                let options = [
                    (Join::Miter, t("Pointed").to_string()),
                    (Join::Round, t("Round").to_string()),
                    (Join::Bevel, t("Bevelled").to_string()),
                ];
                widgets::select(ui, "offset_curve.join", &mut settings.join, &options, 140.0)
                    .on_hover_text(t("How the outline goes around the outside of corners"));
            });
            ui.add_space(theme::space::XS);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::XXS;
                widgets::field_label(ui, t("Stroke ends"));
                for (cap, icon, label, hit) in [
                    (Cap::Butt, Icon::LineCapButt, t("Flat"), "flat"),
                    (Cap::Square, Icon::LineCapSquare, t("Square"), "square"),
                    (Cap::Round, Icon::LineCapRound, t("Round"), "round"),
                ] {
                    let response = ui
                        .add_enabled_ui(settings.make_stroke, |ui| {
                            widgets::toggle_icon_button(
                                ui,
                                icon,
                                28.0,
                                settings.cap == cap,
                                label,
                            )
                        })
                        .inner;
                    crate::ui::hits::record(
                        ui,
                        format!("offset_curve.cap.{hit}"),
                        response.rect,
                    );
                    if response.clicked() {
                        settings.cap = cap;
                    }
                }
            });
            ui.add_space(theme::space::LG);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::SM;
                let response = widgets::button_enabled(
                    ui,
                    t("Apply"),
                    widgets::ButtonKind::Primary,
                    ready,
                );
                crate::ui::hits::record(ui, "offset_curve.apply", response.rect);
                if response.clicked() {
                    apply = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let response = widgets::button(ui, t("Cancel"), widgets::ButtonKind::Ghost);
                    crate::ui::hits::record(ui, "offset_curve.cancel", response.rect);
                    if response.clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if apply {
        settings.auto_stroke = settings.make_stroke && settings.auto_stroke;
        app.filter_values.offset_curve = settings;
        if app.apply_filter_now(crate::edits::Filter::OffsetCurve(settings)) {
            app.modal = Modal::None;
        } else {
            state.settings = settings;
            state.linked = linked;
            app.modal = Modal::OffsetCurve(state);
            app.notify(t("The filter leaves this drawing as it is."));
        }
        return;
    }
    if !open || cancel {
        return;
    }
    state.settings = settings;
    state.linked = linked;
    app.modal = Modal::OffsetCurve(state);
}
