//! The window behind Runes → Check for Updates….

use super::*;
use crate::app::Action;
use crate::update::{self, Status};

pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context) {
    let status = app.updater.status();
    if matches!(status, Status::Checking | Status::Downloading(_)) {
        // The worker repaints when it is done; keep the spinner turning.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    let mut open = true;
    let mut close = false;
    egui::Window::new(t("Check for Updates"))
        .id(Id::new("updates"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(400.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // The full version as the start window shows it, pre-release
            // suffix included; releases are compared without the suffix.
            let current = env!("CARGO_PKG_VERSION");
            let text = |ui: &mut Ui, text: String| {
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::font(theme::type_scale::LABEL))
                        .color(ink::text()),
                );
            };
            let note = |ui: &mut Ui, text: String| {
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::muted()),
                );
            };
            match &status {
                Status::Idle | Status::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        text(ui, t("Looking for a newer version…").to_string());
                    });
                }
                Status::UpToDate => {
                    text(ui, tr!("Runes {} is the latest version.", current));
                }
                Status::Available(release) => {
                    text(ui, tr!("Runes {} is available.", release.version));
                    note(ui, tr!("You have version {}.", current));
                    if update::installs_itself() && release.installer.is_none() {
                        note(ui, t("This release has no installer yet; the download page opens instead.").to_string());
                    }
                }
                Status::Downloading(release) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        text(ui, tr!("Downloading Runes {}…", release.version));
                    });
                }
                Status::Ready(release, _) => {
                    text(ui, tr!("Runes {} is ready to install.", release.version));
                    note(ui, t("Runes closes, installs the update and starts again. Unsaved changes are asked about first.").to_string());
                }
                Status::Failed(error) => {
                    text(ui, t("Runes could not look for updates.").to_string());
                    note(ui, error.clone());
                }
            }
            ui.add_space(theme::space::LG);
            let mut updates = app.prefs.check_for_updates;
            if widgets::checkbox(ui, &mut updates, t("Check for updates when Runes starts")).changed() {
                app.prefs.check_for_updates = updates;
                app.prefs.save();
            }
            ui.add_space(theme::space::MD);
            // One row high, buttons on the right; the window does not stretch.
            let row = Vec2::new(ui.available_width(), 36.0);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::space::SM;
                match &status {
                    Status::Available(release) => {
                        let label = if update::installs_itself() && release.installer.is_some() {
                            t("Download and Install")
                        } else {
                            t("Open Download Page")
                        };
                        let button = widgets::button(ui, label, widgets::ButtonKind::Primary);
                        crate::ui::hits::record(ui, "updates.download", button.rect);
                        if button.clicked() {
                            app.actions.push(Action::DownloadUpdate);
                        }
                        if widgets::button(ui, t("Release Notes"), widgets::ButtonKind::Secondary)
                            .clicked()
                        {
                            ctx.open_url(egui::OpenUrl::new_tab(release.page.clone()));
                        }
                    }
                    Status::Ready(_, path) => {
                        let button =
                            widgets::button(ui, t("Install and Restart"), widgets::ButtonKind::Primary);
                        crate::ui::hits::record(ui, "updates.install", button.rect);
                        if button.clicked() {
                            app.actions.push(Action::InstallUpdate(path.clone()));
                            close = true;
                        }
                    }
                    Status::Failed(_) => {
                        if widgets::button(ui, t("Try Again"), widgets::ButtonKind::Primary).clicked() {
                            app.actions.push(Action::CheckForUpdates);
                        }
                    }
                    _ => {}
                }
                let label = if matches!(status, Status::Ready(..)) { t("Later") } else { t("Close") };
                let button = widgets::button(ui, label, widgets::ButtonKind::Ghost);
                crate::ui::hits::record(ui, "updates.close", button.rect);
                if button.clicked() {
                    close = true;
                }
            });
        });
    if open && !close {
        app.modal = Modal::Updates;
    }
}
