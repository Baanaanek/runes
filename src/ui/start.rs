//! The start window: a greeting, cards to begin something new, recent
//! documents and quick links.

use std::sync::OnceLock;

use eframe::egui::{self, Align, Align2, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::app::{Action, RunesApp};
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::Font;
use crate::render;
use crate::store::relative_time;
use crate::theme::{self, ink, space, surface, type_scale, Radius};
use crate::tr;
use crate::ui::widgets;

const GAP: f32 = 16.0;
const SIDE_WIDTH: f32 = 300.0;
const CARD_MIN_WIDTH: f32 = 220.0;
const CARD_HEIGHT: f32 = 188.0;
const PREVIEW_HEIGHT: f32 = 112.0;
const CONTENT_MAX_WIDTH: f32 = 1040.0;

pub const START_HINT: &str =
    "Runes saves projects as .runes files. Use Font Info to configure masters, metrics, exports and feature code.";

/// The sample font is built once for the start card preview.
fn sample_font() -> &'static Font {
    static SAMPLE: OnceLock<Font> = OnceLock::new();
    SAMPLE.get_or_init(crate::testfont::build_test_font)
}

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, Radius::NONE, surface::canvas());

    let side_width = SIDE_WIDTH.min(rect.width() * 0.32);
    let side = Rect::from_min_max(Pos2::new(rect.right() - side_width, rect.top()), rect.max);
    let area = Rect::from_min_max(
        rect.min + Vec2::new(space::XXXL + space::XS, space::XXXL),
        Pos2::new(
            side.left() - space::XXXL - space::XS,
            rect.bottom() - space::XL,
        ),
    );
    let content = Rect::from_min_size(
        area.min,
        Vec2::new(area.width().min(CONTENT_MAX_WIDTH), area.height()),
    );

    ui.painter()
        .rect_filled(side, Radius::NONE, surface::paper());
    ui.painter().line_segment(
        [
            Pos2::new(side.left(), side.top()),
            Pos2::new(side.left(), side.bottom()),
        ],
        theme::shadow::hairline(),
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| main_column(app, ui));
    });

    ui.scope_builder(
        egui::UiBuilder::new().max_rect(side.shrink2(Vec2::new(space::XL, space::XXXL))),
        |ui| side_column(app, ui),
    );
}

fn main_column(app: &mut RunesApp, ui: &mut Ui) {
    ui.label(
        egui::RichText::new(t("Welcome to Runes"))
            .font(theme::font_bold(type_scale::HERO))
            .color(ink::text_strong()),
    );
    ui.add_space(space::XS);
    ui.label(
        egui::RichText::new(t("What would you like to draw today?"))
            .font(theme::font(type_scale::LARGE))
            .color(ink::muted()),
    );
    ui.add_space(space::XXXL);

    section_title(ui, t("Start"), None);
    ui.add_space(space::LG);
    let width = ui.available_width();
    let columns = ((width + GAP) / (CARD_MIN_WIDTH + GAP))
        .floor()
        .clamp(1.0, 3.0) as usize;
    let card_width = (width - GAP * (columns as f32 - 1.0)) / columns as f32;
    let size = Vec2::new(card_width, CARD_HEIGHT);
    let mut cards: Vec<(&str, Preview, &str, &str, Action)> = vec![
        (
            "start.new",
            Preview::Icon(Icon::Plus),
            t("New Document"),
            t("Basic Latin, ready to draw"),
            Action::NewAscii,
        ),
        (
            "start.sets",
            Preview::Icon(Icon::RuneSet),
            t("New from Rune Sets…"),
            t("Choose scripts and symbols"),
            Action::NewFromSets,
        ),
        (
            "start.sample",
            Preview::Sample,
            t("Sample Font"),
            t("Runes Grotesk in two masters"),
            Action::NewSample,
        ),
    ];
    // The sample font is an offer, not a fixture: its card can be removed
    // and comes back through the preferences.
    if !app.prefs.show_sample {
        cards.retain(|(hit, ..)| *hit != "start.sample");
    }
    let mut hide_sample = false;
    egui::Grid::new("start_cards")
        .num_columns(columns)
        .spacing(Vec2::splat(GAP))
        .show(ui, |ui| {
            for (index, (hit, preview, title, subtitle, action)) in cards.into_iter().enumerate() {
                if index > 0 && index % columns == 0 {
                    ui.end_row();
                }
                let removable = matches!(preview, Preview::Sample);
                let response = start_card(ui, hit, size, preview, title, subtitle);
                if removable && remove_button(ui, &response, hit) {
                    hide_sample = true;
                } else if response.clicked() {
                    app.actions.push(action);
                }
            }
        });
    if hide_sample {
        app.prefs.show_sample = false;
        app.prefs.save();
    }

    ui.add_space(space::XXXL);
    let recent = app.prefs.recent.clone();
    let count = recent.len();
    let open = section_title(
        ui,
        t("Recent"),
        Some(tr!("{} {}", count, t(tn(count, "document", "documents")))),
    );
    if open {
        app.actions.push(Action::OpenDialog);
    }
    ui.add_space(space::LG);

    if recent.is_empty() {
        empty_recent(ui, width);
    } else {
        let columns = ((width + GAP) / (CARD_MIN_WIDTH + GAP)).floor().max(1.0) as usize;
        let tile_width = (width - GAP * (columns as f32 - 1.0)) / columns as f32;
        egui::Grid::new("document_grid")
            .num_columns(columns)
            .spacing(Vec2::splat(GAP))
            .show(ui, |ui| {
                for (index, entry) in recent.iter().enumerate() {
                    if index > 0 && index % columns == 0 {
                        ui.end_row();
                    }
                    recent_tile(app, ui, entry, Vec2::new(tile_width, CARD_HEIGHT));
                }
            });
    }
    ui.add_space(space::XL);
    ui.label(
        egui::RichText::new(t(START_HINT))
            .font(theme::font(type_scale::CAPTION))
            .color(ink::section()),
    );
    ui.add_space(space::XL);
}

/// Section heading with an optional count. With a count it also carries the
/// Open button on the right and reports whether it was clicked.
fn section_title(ui: &mut Ui, title: &str, count: Option<String>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(theme::font_bold(type_scale::HEADING))
                .color(ink::text_strong()),
        );
        if let Some(count) = count {
            ui.add_space(space::XS);
            ui.label(
                egui::RichText::new(count)
                    .font(theme::font(type_scale::LABEL))
                    .color(ink::section()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = widgets::button(ui, t("Open…"), widgets::ButtonKind::Secondary).clicked();
            });
        }
    });
    clicked
}

enum Preview {
    Icon(Icon),
    Sample,
}

fn card(ui: &Ui, rect: Rect, active: bool) {
    if active {
        widgets::soft_shadow(ui.painter(), rect, Radius::LG, space::MD);
    }
    let stroke = if active {
        Stroke::new(1.0_f32, surface::border())
    } else {
        Stroke::new(1.0_f32, surface::border_soft())
    };
    ui.painter().rect(
        rect,
        Radius::LG,
        surface::panel_raised(),
        stroke,
        egui::StrokeKind::Inside,
    );
}

fn start_card(
    ui: &mut Ui,
    hit: &str,
    size: Vec2,
    preview: Preview,
    title: &str,
    subtitle: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, hit, rect);
    crate::ui::hits::record(ui, title, rect);
    let active = response.hovered() || response.has_focus();
    card(ui, rect, active);

    let inner = rect.shrink(space::MD);
    let well = Rect::from_min_size(inner.min, Vec2::new(inner.width(), PREVIEW_HEIGHT));
    ui.painter().rect_filled(
        well,
        Radius::MD,
        if active {
            ink::accent_soft()
        } else {
            surface::panel()
        },
    );
    match preview {
        Preview::Icon(icon) => {
            let disc = space::XXXL + space::LG;
            ui.painter().circle_filled(
                well.center(),
                disc * 0.5,
                if active {
                    ink::accent_dark()
                } else {
                    surface::panel_raised()
                },
            );
            if !active {
                ui.painter().circle_stroke(
                    well.center(),
                    disc * 0.5,
                    Stroke::new(1.0_f32, surface::border_soft()),
                );
            }
            icons::paint(
                ui.painter(),
                Rect::from_center_size(well.center(), Vec2::splat(space::XL + space::XS)),
                icon,
                if active {
                    ink::on_accent()
                } else {
                    ink::text()
                },
                1.6,
            );
        }
        Preview::Sample => {
            let text_rect = well.shrink2(Vec2::new(space::XL, space::LG));
            render::draw_text_line(
                ui.painter(),
                sample_font(),
                "Hamburg",
                0,
                text_rect,
                ink::text_strong(),
                space::XS,
            );
        }
    }

    let text_left = inner.left() + space::XS;
    let title_y = well.bottom() + space::XL + space::XS;
    ui.painter().text(
        Pos2::new(text_left, title_y),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(type_scale::BODY),
        ink::text_strong(),
    );
    ui.painter().text(
        Pos2::new(text_left, title_y + space::XL + space::XXS),
        Align2::LEFT_CENTER,
        subtitle,
        theme::font(type_scale::LABEL),
        ink::section(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn empty_recent(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, space::XXXL * 3.0), Sense::hover());
    crate::ui::hits::record(ui, "start.empty", rect);
    ui.painter().rect(
        rect,
        Radius::LG,
        egui::Color32::TRANSPARENT,
        Stroke::new(1.0_f32, surface::border()),
        egui::StrokeKind::Inside,
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.center().x, rect.center().y - space::MD - space::XS),
            Vec2::splat(space::XL + space::XS),
        ),
        Icon::Folder,
        ink::icon_muted(),
        1.5,
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.center().y + space::LG + space::XS),
        Align2::CENTER_CENTER,
        t("No recently used documents"),
        theme::font(type_scale::SMALL),
        ink::muted(),
    );
}

fn side_column(app: &mut RunesApp, ui: &mut Ui) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.add_space(space::MD);
            let (logo, _) =
                ui.allocate_exact_size(Vec2::splat(space::XXXL + space::XS), Sense::hover());
            theme::paint_logo(ui.ctx(), ui.painter(), logo);
            ui.add_space(space::MD);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = space::XXS;
                ui.label(
                    egui::RichText::new("Runes")
                        .font(theme::font_bold(type_scale::HEADING))
                        .color(ink::text_strong()),
                );
                ui.label(
                    egui::RichText::new(tr!("Version {}", env!("CARGO_PKG_VERSION")))
                        .font(theme::font(type_scale::CAPTION))
                        .color(ink::section()),
                );
            });
        });
        ui.add_space(space::XXL);
        ui.spacing_mut().item_spacing.y = space::XXS;
        link_row(app, ui, Icon::Book, t("Getting Started"), Action::Handbook);
        link_row(
            app,
            ui,
            Icon::Keyboard,
            t("Keyboard Shortcuts"),
            Action::Shortcuts,
        );
        if app.doc.is_some() {
            link_row(
                app,
                ui,
                Icon::Settings,
                t("Font Settings"),
                Action::FontInfo,
            );
        }
        link_row(app, ui, Icon::Info, t("About Runes"), Action::About);

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.add_space(space::MD);
                let mut show = app.prefs.show_start_window;
                if widgets::checkbox(ui, &mut show, t("Show window on startup")).changed() {
                    app.prefs.show_start_window = show;
                    app.prefs.save();
                }
            });
            ui.add_space(space::MD);
            ui.horizontal(|ui| {
                ui.add_space(space::MD);
                ui.label(
                    egui::RichText::new(t("A font editor for people who draw letters."))
                        .font(theme::font(type_scale::CAPTION))
                        .color(ink::section()),
                );
            });
        });
    });
}

fn link_row(app: &mut RunesApp, ui: &mut Ui, icon: Icon, label: &str, action: Action) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), theme::theme_row_height() + space::XS),
        Sense::click(),
    );
    crate::ui::hits::record(ui, label, rect);
    let active = response.hovered() || response.has_focus();
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, Radius::SM, surface::selected());
    } else if active {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + space::MD + space::MD, rect.center().y),
            Vec2::splat(space::XL),
        ),
        icon,
        if active {
            ink::text_strong()
        } else {
            ink::muted()
        },
        1.5,
    );
    ui.painter().text(
        Pos2::new(rect.left() + space::XXXL + space::MD, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_medium(type_scale::BODY),
        if active {
            ink::text_strong()
        } else {
            ink::text()
        },
    );
    if active {
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.right() - space::LG, rect.center().y),
                Vec2::splat(space::LG + space::XXS),
            ),
            Icon::ChevronRight,
            ink::muted(),
            1.5,
        );
    }
    if response.clicked() {
        app.actions.push(action);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn recent_tile(app: &mut RunesApp, ui: &mut Ui, entry: &crate::store::RecentDoc, size: Vec2) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("start.recent.{}", entry.name), rect);
    let active = response.hovered() || response.has_focus();
    card(ui, rect, active);

    let inner = rect.shrink(space::MD);
    let well = Rect::from_min_size(inner.min, Vec2::new(inner.width(), PREVIEW_HEIGHT));
    ui.painter().rect_filled(well, Radius::MD, surface::panel());

    let font = app
        .recent_fonts
        .entry(entry.path.clone())
        .or_insert_with(|| preview_font(&entry.path))
        .clone();
    if let Some(font) = &font {
        draw_font_preview(ui, font, well.shrink2(Vec2::new(space::XL, space::LG)));
    } else {
        ui.painter().text(
            well.center(),
            Align2::CENTER_CENTER,
            t("Missing file"),
            theme::font(type_scale::CAPTION),
            ink::faint(),
        );
    }

    let remove = remove_button(ui, &response, &entry.path.to_string_lossy());

    let text_left = inner.left() + space::XS;
    let title_y = well.bottom() + space::XL + space::XS;
    ui.painter().text(
        Pos2::new(text_left, title_y),
        Align2::LEFT_CENTER,
        truncate(&entry.name, 26),
        theme::font_bold(type_scale::BODY),
        ink::text_strong(),
    );
    let file_name = entry
        .path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    ui.painter().text(
        Pos2::new(text_left, title_y + space::XL + space::XXS),
        Align2::LEFT_CENTER,
        truncate(&file_name, 24),
        theme::font(type_scale::LABEL),
        ink::section(),
    );
    ui.painter().text(
        Pos2::new(inner.right() - space::XS, title_y + space::XL + space::XXS),
        Align2::RIGHT_CENTER,
        relative_time(entry.opened_at),
        theme::font(type_scale::LABEL),
        ink::section(),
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

/// Remove button in the top right corner of a card's preview well, shown
/// while the pointer is over the card. Returns whether it was clicked.
fn remove_button(ui: &mut Ui, card: &egui::Response, key: &str) -> bool {
    let well = card.rect.shrink(space::MD);
    let close_rect = Rect::from_center_size(
        Pos2::new(well.right() - space::LG, well.top() + space::LG),
        Vec2::splat(space::XL + space::XS),
    );
    crate::ui::hits::record(ui, format!("{key}.remove"), close_rect);
    if !ui.rect_contains_pointer(card.rect) {
        return false;
    }
    let close_response = ui
        .interact(
            close_rect,
            egui::Id::new(("card-remove", key)),
            Sense::click(),
        )
        .on_hover_text(t("Remove"));
    let hovered = close_response.hovered();
    ui.painter().circle_filled(
        close_rect.center(),
        close_rect.width() * 0.5,
        if hovered {
            surface::hover()
        } else {
            surface::panel_raised()
        },
    );
    icons::paint(
        ui.painter(),
        close_rect.shrink(space::SM),
        Icon::Close,
        if hovered { ink::text() } else { ink::muted() },
        1.6,
    );
    close_response.clicked()
}

/// The font behind a recent entry: a Runes file or one of the sources that
/// `open_path` imports. `None` when it is missing or unreadable.
fn preview_font(path: &std::path::Path) -> Option<Font> {
    if !path.exists() {
        return None;
    }
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "otf" | "ttf" | "ttc" => crate::fontimport::import_font(path).ok(),
        "ufo" | "designspace" => crate::ufo::import(path).ok(),
        "glyphs" | "glyphspackage" => crate::glyphs::import(path).ok(),
        _ if path.is_dir() => crate::ufo::import(path).ok(),
        _ => crate::document::Document::open(path)
            .ok()
            .map(|doc| doc.font),
    }
}

fn draw_font_preview(ui: &Ui, font: &Font, rect: Rect) {
    let text = pick_preview_text(font);
    render::draw_text_line(
        ui.painter(),
        font,
        &text,
        0,
        rect,
        ink::text_strong(),
        space::XS,
    );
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
