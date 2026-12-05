//! The preferences window.

use super::*;

/// The preferences window.
pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context) {
    let mut open = true;
    let mut changed = false;
    egui::Window::new(t("Preferences"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                widgets::heading(ui, t("Workspace"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let lite = app.workspace_lite();
                    let topic = if lite {
                        "Return to the complete editor"
                    } else {
                        "Settings, language and the workspace choice"
                    };
                    help_button(ui, help_guide(lite), topic);
                });
            });
            ui.label(
                egui::RichText::new(if app.workspace_lite() {
                    t("Runes Lite hides advanced font production while keeping every project intact.")
                } else {
                    t("Runes is the complete editor with masters, layers, plug-ins and font production.")
                })
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::muted()),
            );
            ui.add_space(theme::space::SM);
            ui.horizontal(|ui| {
                for workspace in [
                    crate::store::WorkspaceMode::Runes,
                    crate::store::WorkspaceMode::Lite,
                ] {
                    let active = app.workspace_mode() == workspace;
                    let response = widgets::chip(ui, workspace.label(), active);
                    let hit = match workspace {
                        crate::store::WorkspaceMode::Runes => "prefs.workspace.runes",
                        crate::store::WorkspaceMode::Lite => "prefs.workspace.lite",
                    };
                    crate::ui::hits::record(ui, hit, response.rect);
                    if response.clicked() && !active {
                        app.set_workspace(workspace);
                        changed = true;
                    }
                }
            });
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(t(
                    "Switching workspaces never removes data. Hidden masters, layers, features and hints return when you switch back.",
                ))
                .font(theme::font(theme::type_scale::MICRO))
                .color(ink::faint()),
            );
            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            widgets::heading(ui, t("Appearance"));
            ui.horizontal(|ui| {
                for appearance in theme::Appearance::ALL {
                    let active = app.prefs.appearance == appearance;
                    let response = widgets::chip(ui, appearance.label(), active);
                    crate::ui::hits::record(ui, format!("prefs.appearance.{appearance:?}"), response.rect);
                    if response.clicked() && !active {
                        app.prefs.appearance = appearance;
                        changed = true;
                    }
                }
            });
            ui.add_space(theme::space::SM);
            let mut show = app.prefs.show_start_window;
            if widgets::checkbox(ui, &mut show, t("Show the start window on launch")).changed()
            {
                app.prefs.show_start_window = show;
                changed = true;
            }
            let mut sample = app.prefs.show_sample;
            let sample_box =
                widgets::checkbox(ui, &mut sample, t("Offer the sample font on the start window"));
            crate::ui::hits::record(ui, "prefs.show_sample", sample_box.rect);
            if sample_box.changed() {
                app.prefs.show_sample = sample;
                changed = true;
            }
            let mut updates = app.prefs.check_for_updates;
            let updates_box =
                widgets::checkbox(ui, &mut updates, t("Check for updates when Runes starts"));
            crate::ui::hits::record(ui, "prefs.check_for_updates", updates_box.rect);
            if updates_box.changed() {
                app.prefs.check_for_updates = updates;
                changed = true;
            }
            ui.add_space(theme::space::LG);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Node size"));
                let mut size = app.prefs.node_size;
                if widgets::slider(ui, egui::Slider::new(&mut size, 0.7..=1.6).show_value(false))
                    .changed()
                {
                    app.prefs.node_size = size;
                    changed = true;
                }
                ui.label(
                    egui::RichText::new(format!("{:.1}×", app.prefs.node_size))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
            });

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            widgets::heading(ui, t("Language"));
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                for language in crate::i18n::Lang::ALL {
                    let active = app.prefs.language == language;
                    if widgets::chip(ui, language.native_name(), active).clicked() && !active
                    {
                        app.set_language(language);
                        changed = true;
                    }
                }
            });
            ui.add_space(theme::space::SM);
            let mut names = app.prefs.localized_rune_names;
            let names_box = widgets::checkbox(ui, &mut names, t("Show localized rune names"));
            crate::ui::hits::record(ui, "prefs.localized_rune_names", names_box.rect);
            if names_box
                .on_hover_text(t("Shows names such as a Trema in the Font View instead of production names such as adieresis."))
                .changed()
            {
                app.prefs.localized_rune_names = names;
                crate::i18n::set_localized_rune_names(names);
                changed = true;
            }

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            widgets::heading(ui, t("Recent documents"));
            if app.prefs.recent.is_empty() {
                ui.label(
                    egui::RichText::new(t("No recent documents"))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
            }
            let recent = app.prefs.recent.clone();
            for entry in recent.iter().take(5) {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&entry.name)
                            .font(theme::font(theme::type_scale::CAPTION))
                            .color(ink::muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new(t("Remove"))
                                    .font(theme::font(theme::type_scale::MICRO))
                                    .color(ink::faint()),
                            ))
                            .clicked()
                        {
                            app.prefs.forget(&entry.path);
                            changed = true;
                        }
                    });
                });
            }
        });
    if changed {
        app.prefs.save();
    }
    if open {
        app.modal = Modal::Preferences;
    }
}
