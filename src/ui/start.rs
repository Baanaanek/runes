//! The start window: recent documents, new document and quick links.

use eframe::egui::{
    self, Align, Align2, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp};
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::Font;
use crate::render;
use crate::store::relative_time;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

const GAP: f32 = 16.0;
const SIDE_WIDTH: f32 = 300.0;

pub const START_HINT: &str =
    "Runes saves projects as .runes files. Use Font Info to configure masters, metrics, exports and feature code.";

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, Radius::NONE, surface::canvas());

    let side_width = SIDE_WIDTH.min(rect.width() * 0.32);
    let content = Rect::from_min_max(
        rect.min + Vec2::new(28.0, 20.0),
        Pos2::new(rect.right() - side_width - 34.0, rect.bottom() - 20.0),
    );
    let side = Rect::from_min_max(Pos2::new(rect.right() - side_width, rect.top()), rect.max);

    ui.painter()
        .rect_filled(side, Radius::NONE, surface::paper());
    ui.painter().line_segment(
        [
            Pos2::new(side.left(), side.top()),
            Pos2::new(side.left(), side.bottom()),
        ],
        theme::shadow::hairline(),
    );

    // ---- document grid ----------------------------------------------------
    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(t("Recent"))
                        .font(theme::font_bold(theme::type_scale::DISPLAY))
                        .color(ink::text_strong()),
                );
                ui.add_space(theme::space::XS);
                let count = app.prefs.recent.len();
                ui.label(
                    egui::RichText::new(tr!(
                        "{} {}",
                        count,
                        t(tn(count, "document", "documents"))
                    ))
                    .font(theme::font(theme::type_scale::LABEL))
                    .color(ink::faint()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button(ui, t("Open…"), widgets::ButtonKind::Ghost).clicked() {
                        app.actions.push(Action::OpenDialog);
                    }
                });
            });
            ui.add_space(theme::space::LG);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let width = ui.available_width();
                    let columns = ((width + GAP) / (232.0 + GAP)).floor().max(1.0) as usize;
                    let tile_width = (width - GAP * (columns as f32 - 1.0)) / columns as f32;
                    let tile_height = 172.0;
                    let mut index = 0usize;
                    let recent = app.prefs.recent.clone();

                    egui::Grid::new("document_grid")
                        .num_columns(columns)
                        .spacing(Vec2::new(GAP, GAP))
                        .show(ui, |ui| {
                            new_document_tile(app, ui, Vec2::new(tile_width, tile_height));
                            index += 1;
                            for entry in &recent {
                                if index % columns == 0 {
                                    ui.end_row();
                                }
                                recent_tile(
                                    app,
                                    ui,
                                    entry,
                                    Vec2::new(tile_width, tile_height),
                                );
                                index += 1;
                            }
                        });

                    if recent.is_empty() {
                        ui.add_space(theme::space::LG);
                        let empty = ui.label(
                            egui::RichText::new(t("No recently used documents"))
                                .font(theme::font(theme::type_scale::LABEL))
                                .color(ink::faint()),
                        );
                        crate::ui::hits::record(ui, "start.empty", empty.rect);
                    }
                    ui.add_space(theme::space::MD);
                    ui.label(
                        egui::RichText::new(t(START_HINT))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                    );
                });
        });
    });

    // ---- welcome sidebar --------------------------------------------------
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(side.shrink2(Vec2::new(28.0, 30.0))),
        |ui| {
            ui.vertical(|ui| {
                let logo_size = 74.0;
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(logo_size), Sense::hover());
                let logo = Rect::from_center_size(
                    Pos2::new(ui.max_rect().center().x, logo_rect.center().y),
                    Vec2::splat(logo_size),
                );
                theme::paint_logo(ui.ctx(), ui.painter(), logo);
                ui.add_space(theme::space::XL);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(t("Welcome to Runes"))
                            .font(theme::font_bold(theme::type_scale::DISPLAY))
                            .color(ink::text_strong()),
                    );
                    ui.add_space(theme::space::XXS);
                    ui.label(
                        egui::RichText::new(tr!("Version {}", env!("CARGO_PKG_VERSION")))
                            .font(theme::font(theme::type_scale::CAPTION))
                            .color(ink::faint()),
                    );
                });

                ui.add_space(theme::space::XL);
                ui.vertical_centered(|ui| {
                    let (rule, _) = ui.allocate_exact_size(Vec2::new(44.0, 3.0), Sense::hover());
                    ui.painter().rect_filled(rule, Radius::FULL, ink::accent());
                });
                ui.add_space(theme::space::XXL);
                link_row(app, ui, Icon::Book, t("Getting Started"), Action::NewFromSets);
                link_row(app, ui, Icon::Keyboard, t("Keyboard Shortcuts"), Action::Shortcuts);
                link_row(app, ui, Icon::Settings, t("Font Settings"), Action::FontInfo);
                link_row(app, ui, Icon::Info, t("About Runes"), Action::About);

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let mut show = app.prefs.show_start_window;
                    if widgets::checkbox(ui, &mut show, t("Show window on startup")).changed() {
                        app.prefs.show_start_window = show;
                        app.prefs.save();
                    }
                    ui.add_space(theme::space::SM);
                    ui.label(
                        egui::RichText::new(t("A font editor for people who draw letters."))
                            .font(theme::font(theme::type_scale::CAPTION))
                            .color(ink::faint()),
                    );
                });
            });
        },
    );
}

fn link_row(app: &mut RunesApp, ui: &mut Ui, icon: Icon, label: &str, action: Action) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    crate::ui::hits::record(ui, label, rect);
    let active = response.hovered() || response.has_focus();
    let color = if active {
        ink::text_strong()
    } else {
        ink::muted()
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 6.0, rect.center().y),
            Vec2::splat(13.0),
        ),
        icon,
        if active { ink::accent_deep() } else { ink::icon_muted() },
        1.5,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 21.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(theme::type_scale::SMALL),
        color,
    );
    if active {
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left(), rect.bottom() - 2.0),
                Vec2::new(rect.width(), 1.5),
            ),
            Radius::FULL,
            ink::accent(),
        );
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.right() - 8.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            Icon::ArrowRight,
            ink::accent_ink(),
            1.5,
        );
    }
    if response.clicked() {
        if matches!(action, Action::NewFromSets) {
            app.modal = crate::app::Modal::NewDocument(crate::ui::dialogs::NewDocumentState::new());
        } else {
            app.actions.push(action);
        }
    }
}

fn card(ui: &Ui, rect: Rect, hovered: bool, selected: bool) {
    let fill = surface::panel_raised();
    let stroke = if selected || hovered {
        Stroke::new(1.5_f32, ink::accent_ink())
    } else {
        Stroke::new(1.0_f32, surface::border_soft())
    };
    if hovered {
        widgets::soft_shadow(ui.painter(), rect, Radius::LG, 10.0);
    }
    ui.painter()
        .rect(rect, Radius::LG, fill, stroke, egui::StrokeKind::Inside);
}

fn new_document_tile(app: &mut RunesApp, ui: &mut Ui, size: Vec2) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, "start.new", rect);
    let active = response.hovered() || response.has_focus();
    card(ui, rect, active, false);
    let center = Pos2::new(rect.center().x, rect.top() + 56.0);
    let circle = 52.0;
    // The new-document disc is the one place where the raw accent fills a
    // large shape; the dark ink icon stays readable on every palette.
    ui.painter().circle_filled(
        center,
        circle * 0.5,
        if active {
            ink::accent_deep()
        } else {
            ink::accent()
        },
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(22.0)),
        Icon::Plus,
        if active {
            ink::on_accent()
        } else {
            ink::text()
        },
        1.9,
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.top() + 104.0),
        Align2::CENTER_CENTER,
        t("New Document"),
        theme::font_bold(theme::type_scale::SMALL),
        ink::text(),
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.top() + 124.0),
        Align2::CENTER_CENTER,
        t("Basic Latin, ready to draw"),
        theme::font(theme::type_scale::CAPTION),
        ink::faint(),
    );
    if response.clicked() {
        app.new_ascii_document();
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn recent_tile(app: &mut RunesApp, ui: &mut Ui, entry: &crate::store::RecentDoc, size: Vec2) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("start.recent.{}", entry.name), rect);
    let active = response.hovered() || response.has_focus();
    card(ui, rect, active, false);

    // Remove button on hover.
    let close_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    let mut remove = false;
    if response.hovered() {
        let close_response = ui.interact(
            close_rect,
            egui::Id::new(("recent-close", &entry.path)),
            Sense::click(),
        );
        let hovered = close_response.hovered();
        if hovered {
            ui.painter()
                .circle_filled(close_rect.center(), 9.0, surface::hover());
        }
        icons::paint(
            ui.painter(),
            close_rect.shrink(5.0),
            Icon::Close,
            if hovered { ink::text() } else { ink::faint() },
            1.6,
        );
        if close_response.clicked() {
            remove = true;
        }
    }

    let font = app
        .recent_fonts
        .entry(entry.path.clone())
        .or_insert_with(|| {
            crate::document::Document::open(&entry.path)
                .ok()
                .map(|d| d.font)
        })
        .clone();

    let preview = Rect::from_min_max(
        Pos2::new(rect.left() + 14.0, rect.top() + 14.0),
        Pos2::new(rect.right() - 14.0, rect.top() + 112.0),
    );
    if let Some(font) = &font {
        draw_font_preview(ui, font, preview);
    } else {
        ui.painter().text(
            preview.center(),
            Align2::CENTER_CENTER,
            t("Missing file"),
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
    }

    let name_y = rect.top() + 132.0;
    ui.painter().text(
        Pos2::new(rect.left() + 14.0, name_y),
        Align2::LEFT_CENTER,
        truncate(&entry.name, 26),
        theme::font_bold(theme::type_scale::LABEL),
        ink::text(),
    );
    let file_name = entry
        .path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    ui.painter().text(
        Pos2::new(rect.left() + 14.0, name_y + 15.0),
        Align2::LEFT_CENTER,
        truncate(&file_name, 32),
        theme::font(theme::type_scale::MICRO),
        ink::faint(),
    );
    ui.painter().text(
        Pos2::new(rect.right() - 14.0, rect.top() + 152.0),
        Align2::RIGHT_CENTER,
        relative_time(entry.opened_at),
        theme::font(theme::type_scale::MICRO),
        ink::faint(),
    );

    if remove {
        app.prefs.forget(&entry.path);
        app.recent_fonts.remove(&entry.path);
        return;
    }
    if response.clicked() {
        app.actions.push(Action::OpenPath(entry.path.clone()));
    } else if response.secondary_clicked() {
        app.prefs.forget(&entry.path);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn draw_font_preview(ui: &Ui, font: &Font, rect: Rect) {
    let text = pick_preview_text(font);
    render::draw_text_line(ui.painter(), font, &text, 0, rect, ink::text_strong(), 6.0);
}

fn pick_preview_text(font: &Font) -> String {
    let has = |ch: char| font.rune_by_unicode(ch as u32).is_some();
    if has('A') && has('o') {
        return "Ao".to_string();
    }
    for candidate in ["Hn", "Ag", "H", "A", "o"] {
        let mut text = String::new();
        for ch in candidate.chars() {
            if has(ch) {
                text.push(ch);
            }
        }
        if !text.is_empty() {
            return text;
        }
    }
    font.runes
        .iter()
        .filter_map(|r| r.display_char())
        .take(3)
        .collect()
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
