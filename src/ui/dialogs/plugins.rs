//! The plug-ins window.

use super::*;

/// The plug-ins window: lists, runs and explains scripts.
pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context, mut state: crate::plugins::PluginsState) {
    let mut open = true;
    let mut run = false;
    egui::Window::new(t("Plug-ins"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(560.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                help_button(ui, HandbookGuide::Runes, "Python plug-ins");
            });
            ui.label(
                egui::RichText::new(t(
                    "Python scripts can read and rewrite the open font. They receive the input and output paths as arguments.",
                ))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::muted()),
            );
            ui.add_space(theme::space::MD);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Python"));
                widgets::text_input(ui, &mut state.python, "py", 110.0);
                let reload =
                    widgets::button(ui, t("Reload"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "plugins.reload", reload.rect);
                if reload.clicked() {
                    state.reload();
                }
            });
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(t("Plug-in folder: <app data>/plugins"))
                    .font(theme::font_mono(theme::type_scale::MICRO))
                    .color(ink::faint()),
            )
            .on_hover_text(state.dir.display().to_string());
            ui.add_space(theme::space::MD);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            if state.scripts.is_empty() {
                ui.label(
                    egui::RichText::new(&state.status)
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::muted()),
                );
            } else {
                let mut selected = state.selected;
                for (index, script) in state.scripts.iter().enumerate() {
                    let response =
                        ui.selectable_label(selected == Some(index), &script.name);
                    crate::ui::hits::record(
                        ui,
                        format!("plugins.script.{index}"),
                        response.rect,
                    );
                    if response.clicked() {
                        selected = Some(index);
                    }
                }
                state.selected = selected;
            }
            ui.add_space(theme::space::MD);
            ui.horizontal(|ui| {
                let enabled = state.selected_script().is_some();
                let run_button = widgets::button_enabled(
                    ui,
                    t("Run script"),
                    widgets::ButtonKind::Primary,
                    enabled,
                );
                crate::ui::hits::record(ui, "plugins.run", run_button.rect);
                if run_button.clicked() {
                    run = true;
                }
                let reload = widgets::button(
                    ui,
                    t("Reload list"),
                    widgets::ButtonKind::Secondary,
                );
                crate::ui::hits::record(ui, "plugins.reload_list", reload.rect);
                if reload.clicked() {
                    state.reload();
                }
            });
            if let Some(error) = &state.error {
                ui.add_space(theme::space::MD);
                ui.label(
                    egui::RichText::new(error)
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::node_corner()),
                );
            } else if !state.log.is_empty() {
                ui.add_space(theme::space::MD);
                ScrollArea::vertical().max_height(90.0).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(&state.log)
                            .font(theme::font_mono(theme::type_scale::MICRO))
                            .color(ink::muted()),
                    );
                });
            }
        });
    if run {
        state.error = None;
        state.log.clear();
        let Some(script) = state.selected_script().cloned() else {
            state.error = Some(t("Choose a script first.").to_string());
            app.modal = Modal::Plugins(state);
            return;
        };
        let Some(doc) = app.doc.as_ref() else {
            state.error = Some(t("Open a document before running a plug-in.").to_string());
            app.modal = Modal::Plugins(state);
            return;
        };
        match crate::plugins::run_script(
            &doc.font,
            doc.active_master,
            &script.path,
            &state.python,
        ) {
            Ok(result) => {
                let changed = app
                    .doc
                    .as_mut()
                    .map(|doc| doc.replace_font(result.font))
                    .unwrap_or(false);
                state.log = if result.log.is_empty() {
                    t("Script finished and returned the font.").to_string()
                } else {
                    result.log
                };
                if changed {
                    app.editor = crate::app::EditorState::default();
                    app.font_view = crate::app::FontViewState::new();
                    app.mode = crate::app::Mode::Font;
                    app.notify(tr!("Plug-in {} applied", script.name));
                }
            }
            Err(error) => state.error = Some(error),
        }
    }
    if open {
        app.modal = Modal::Plugins(state);
    }
}
