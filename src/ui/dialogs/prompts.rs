//! Prompts that stop the work: unsaved changes, recovered work and
//! file errors.

use super::*;

/// Asks what to do with unsaved changes before they would be lost.
pub(super) fn unsaved_changes(app: &mut RunesApp, ctx: &egui::Context) {
    let opening = matches!(app.pending_action, Some(PendingAction::Open(_)));
    let quitting = matches!(
        app.pending_action,
        Some(PendingAction::Quit | PendingAction::InstallUpdate(_))
    );
    let mut window_open = true;
    let mut save_first = false;
    let mut discard = false;
    let mut cancel = false;
    egui::Window::new(t("Unsaved Changes"))
        .open(&mut window_open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(if opening {
                    t("Save the changes to your font before opening another document?")
                } else if quitting {
                    t("Save the changes to your font before closing?")
                } else {
                    t("Save the changes to your font before continuing?")
                })
                .font(theme::font(theme::type_scale::SMALL))
                .color(ink::text()),
            );
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(if opening {
                    t("Your document has unsaved edits. Opening another document discards them.")
                } else if quitting {
                    t("Your document has unsaved edits. Closing without saving discards them.")
                } else {
                    t("Your document has unsaved edits. Continuing without saving discards them.")
                })
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
            );
            ui.add_space(theme::space::XL);
            let save_label = if opening {
                t("Save and Open")
            } else if quitting {
                t("Save and Quit")
            } else {
                t("Save and Continue")
            };
            // Longer labels, as in German, widen the dialog instead of
            // pushing Cancel on top of Discard.
            let row = widgets::button_width(ui, save_label)
                + widgets::button_width(ui, t("Discard"))
                + widgets::button_width(ui, t("Cancel"))
                + 2.0 * theme::space::SM
                + theme::space::XL;
            ui.set_min_width(row);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::SM;
                if widgets::button(
                    ui,
                    save_label,
                    widgets::ButtonKind::Primary,
                )
                .clicked()
                {
                    save_first = true;
                }
                if widgets::button(ui, t("Discard"), widgets::ButtonKind::Secondary).clicked()
                {
                    discard = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(theme::space::SM);
                    if widgets::button(ui, t("Cancel"), widgets::ButtonKind::Ghost).clicked()
                    {
                        cancel = true;
                    }
                });
            });
        });
    if save_first {
        app.save();
        if matches!(app.modal, Modal::FileError(_)) {
            return;
        }
        if app.doc.as_ref().map(|d| d.dirty).unwrap_or(false) {
            // Saving was cancelled; keep the dialog open.
            app.modal = Modal::UnsavedChanges;
            return;
        }
        app.complete_pending(ctx);
        return;
    }
    if discard {
        app.complete_pending(ctx);
        return;
    }
    if window_open && !cancel {
        app.modal = Modal::UnsavedChanges;
    } else {
        app.pending_action = None;
    }
}

/// Offers the work that a window left behind when it ended unexpectedly.
pub(super) fn recovery(app: &mut RunesApp, ctx: &egui::Context, mut entries: Vec<crate::recovery::Abandoned>) {
    let mut open = true;
    let mut restore = None;
    let mut discard = None;
    egui::Window::new(t("Unsaved Work Found"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            caption(
                ui,
                t("Runes ended unexpectedly. These documents had changes that were not saved."),
                ink::text(),
            );
            ui.add_space(theme::space::MD);
            for (index, entry) in entries.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&entry.name)
                                .font(theme::font_bold(theme::type_scale::BODY))
                                .color(ink::text_strong()),
                        );
                        caption(ui, &crate::store::relative_time(entry.time), ink::faint());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let remove =
                            widgets::button(ui, t("Discard"), widgets::ButtonKind::Ghost);
                        crate::ui::hits::record(ui, format!("recovery.discard.{index}"), remove.rect);
                        if remove.clicked() {
                            discard = Some(index);
                        }
                        let take =
                            widgets::button(ui, t("Restore"), widgets::ButtonKind::Primary);
                        crate::ui::hits::record(ui, format!("recovery.restore.{index}"), take.rect);
                        if take.clicked() {
                            restore = Some(index);
                        }
                    });
                });
                ui.add_space(theme::space::SM);
            }
            caption(
                ui,
                t("Documents you neither restore nor discard are offered again next time."),
                ink::faint(),
            );
        });
    if let Some(index) = restore {
        let entry = entries.remove(index);
        app.restore_abandoned(&entry);
    } else {
        if let Some(index) = discard {
            entries.remove(index).discard();
        }
        if open && !entries.is_empty() {
            app.modal = Modal::Recovery(entries);
        }
    }
}

/// Explains a file that could not be opened or saved.
pub(super) fn file_error(app: &mut RunesApp, ctx: &egui::Context, error: crate::document::FileError) {
    let mut open = true;
    let mut close = false;
    egui::Window::new(error.title())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 18.0, surface::field());
                icons::paint(
                    ui.painter(),
                    rect.shrink(9.0),
                    crate::icons::Icon::Warning,
                    ink::muted(),
                    1.5,
                );
                ui.add_space(theme::space::MD);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(error.message())
                            .font(theme::font(theme::type_scale::SMALL))
                            .color(ink::text()),
                    );
                    ui.add_space(theme::space::XXS);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(error.path_label().display().to_string())
                                .font(theme::font(theme::type_scale::CAPTION))
                                .color(ink::faint()),
                        )
                        .wrap(),
                    );
                });
            });
            if let Some(detail) = error.detail() {
                ui.add_space(theme::space::SM);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(detail)
                            .font(theme::font(theme::type_scale::MICRO))
                            .color(ink::faint()),
                    )
                    .wrap(),
                );
            }
            ui.add_space(theme::space::MD);
            ui.label(
                egui::RichText::new(if error.is_save_error() {
                    t("The document remains unsaved.")
                } else {
                    t("The open document was not changed.")
                })
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::muted()),
            );
            ui.add_space(theme::space::XL);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button(ui, t("OK"), widgets::ButtonKind::Primary).clicked()
                    {
                        close = true;
                    }
                });
            });
        });
    if !close && open {
        app.modal = Modal::FileError(error);
    }
}
