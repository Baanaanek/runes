//! The keyboard shortcut overview and the About window.

use super::*;

/// The keyboard shortcut overview.
pub(super) fn shortcuts(app: &mut RunesApp, ctx: &egui::Context) {
    let mut open = true;
    let room = dialog_room(ctx);
    egui::Window::new(t("Keyboard Shortcuts"))
        .id(Id::new("shortcuts"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0_f32.min(room.x))
        .max_width(room.x)
        .max_height(room.y)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let rows = [
                ("New document", "Ctrl+N"),
                ("Open", "Ctrl+O"),
                ("Save / Save as", "Ctrl+S / Ctrl+Shift+S"),
                ("Close document", "Ctrl+Shift+W"),
                ("Font Info", "Ctrl+I"),
                ("Undo / Redo", "Ctrl+Z / Ctrl+Shift+Z"),
                ("Select all", "Ctrl+A"),
                ("Cut / Copy / Paste", "Ctrl+X / Ctrl+C / Ctrl+V"),
                ("Duplicate", "Ctrl+D"),
                ("Build from Components", "Ctrl+Shift+D"),
                ("Delete", "Del"),
                ("Font View", "Ctrl+1"),
                ("Kerning", "Ctrl+K"),
                ("Ligatures", "Ctrl+L"),
                ("Text Preview", "Ctrl+Shift+T"),
                ("Next tab", "Ctrl+Tab"),
                ("Close tab", "Ctrl+W"),
                ("Zoom in / out", "Ctrl++ / Ctrl+-"),
                ("Zoom to fit", "Ctrl+0"),
                (
                    "Tools",
                    "V · P · B · X · R · O · C · F · T · S · A · M · G · Z · H",
                ),
                ("Nudge points", "Arrows (Shift ×10, Ctrl ×100)"),
                ("Constrain handle", "Shift while dragging"),
                ("Independent handle", "Alt while dragging"),
                ("Scale both handles evenly", "Ctrl while dragging a handle"),
                ("Move without snapping", "Ctrl while dragging"),
                ("Line to curve and back", "Alt+click"),
                ("Corner or smooth node", "Double-click"),
                ("Pan", "Space+drag"),
                ("Cancel a drag, end a contour", "Esc"),
            ];
            // On a small screen the list scrolls instead of running
            // past the window's edge.
            ScrollArea::vertical()
                .id_salt("shortcut-list")
                .max_height(room.y)
                .show(ui, |ui| {
                    egui::Grid::new("shortcut-grid")
                        .num_columns(2)
                        .spacing(Vec2::new(40.0, 6.0))
                        .show(ui, |ui| {
                            for (label, keys) in rows {
                                ui.label(
                                    egui::RichText::new(t(label))
                                        .font(theme::font(theme::type_scale::LABEL))
                                        .color(ink::muted()),
                                );
                                ui.label(
                                    egui::RichText::new(t(keys))
                                        .font(theme::font(theme::type_scale::LABEL))
                                        .color(ink::text()),
                                );
                                ui.end_row();
                            }
                        });
                });
        });
    if open {
        app.modal = Modal::Shortcuts;
    }
}

/// The About window.
pub(super) fn about(app: &mut RunesApp, ctx: &egui::Context) {
    let mut open = true;
    let mut close = false;
    egui::Window::new(t("About Runes"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(360.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(68.0), Sense::hover());
                theme::paint_logo(ui.ctx(), ui.painter(), rect);
                ui.add_space(theme::space::MD);
                ui.label(
                    egui::RichText::new(t("Runes"))
                        .font(theme::font_bold(theme::type_scale::DIALOG_TITLE))
                        .color(ink::text_strong()),
                );
                ui.label(
                    egui::RichText::new(tr!("Version {}", env!("CARGO_PKG_VERSION")))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
                ui.add_space(theme::space::MD);
                ui.label(
                    egui::RichText::new(t(
                        "A font editor for drawing, spacing and exporting type.",
                    ))
                    .font(theme::font(theme::type_scale::LABEL))
                    .color(ink::muted()),
                );
                ui.add_space(theme::space::LG);
                let close_button = widgets::button(ui, t("Close"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "about.close", close_button.rect);
                // Not `ui.close()`: that reaches the window's collapsible
                // body first and folds it away instead of closing it.
                if close_button.clicked() {
                    close = true;
                }
            });
        });
    if open && !close {
        app.modal = Modal::About;
    }
}
