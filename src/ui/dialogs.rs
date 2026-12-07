//! Modal dialogs: new document, font info, preferences, shortcuts, about.

use std::collections::HashSet;

use eframe::egui::{
    self, Align, Align2, Id, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Modal, PendingAction, RunesApp};
use crate::document::Document;
use crate::filters::OffsetCurveSettings;
use crate::fontexport::{Container, Request, Scope};
use crate::glyphsets;
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::{CustomParameter, Font, FontFeature};
use crate::opentype::Flavour;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

mod export;
mod filter_dialogs;
mod font_info;
mod handbook_window;
mod info;
mod masters;
mod new_document;
mod offset_curve;
mod plugins;
mod preferences;
mod prompts;
mod updates;

pub struct NewDocumentState {
    pub name: String,
    pub selected: HashSet<String>,
    pub search: String,
    /// Script selected in the left pane of the set picker.
    pub script: String,
    /// Adds the runes to the open document instead of creating one.
    pub extend: bool,
}

impl NewDocumentState {
    pub fn new() -> Self {
        let mut selected = HashSet::new();
        selected.insert("basic-latin".to_string());
        // German needs ä, ö, ü and ß; Dutch needs é, ë, ï and friends.
        if crate::i18n::lang().wants_latin1() {
            selected.insert("latin-1".to_string());
        }
        Self {
            name: t("Untitled").to_string(),
            selected,
            search: String::new(),
            script: "Latin".to_string(),
            extend: false,
        }
    }

    /// The same dialog for a document that is already open.
    pub fn extend() -> Self {
        Self {
            selected: HashSet::new(),
            extend: true,
            ..Self::new()
        }
    }
}

pub struct FontInfoState {
    pub tab: usize,
    pub master: usize,
    /// Edits happen on a private copy and become one undo step on Done.
    pub draft: Font,
    /// Whether a new number of units per em scales the drawings along.
    pub scale_drawings: bool,
    pub interpolation: InterpolationState,
}

pub struct OffsetCurveState {
    pub settings: OffsetCurveSettings,
    /// The two fields show and change the same value while the lock is closed.
    pub linked: bool,
}

impl OffsetCurveState {
    pub fn new(settings: OffsetCurveSettings) -> Self {
        Self {
            settings,
            linked: false,
        }
    }
}

pub struct RoundCornersState {
    pub radius: f64,
}

pub struct SimplifyState {
    pub tolerance: f64,
}

pub struct SlantState {
    pub angle: f64,
}

pub struct StrokeState {
    pub width: f64,
    pub cap: crate::filters::Cap,
}

pub struct ExportFontState {
    pub request: Request,
}

impl ExportFontState {
    pub fn new(font: &Font, master: usize) -> Self {
        Self {
            request: Request {
                scope: if font.has_variable_axes() && font.masters.len() > 1 {
                    Scope::Variable
                } else {
                    Scope::Master(master)
                },
                flavour: Flavour::TrueType,
                container: Container::Desktop,
            },
        }
    }
}

use super::handbook::{self, Query, SearchHit};
pub use super::handbook::{HandbookGuide, HandbookState, HandbookStep};
use eframe::egui::text::{LayoutJob, TextFormat};

#[derive(Clone, Debug)]
pub struct InterpolationState {
    /// Source masters are stored by id so reordering the master list does not
    /// silently change the sources.
    pub a: u64,
    pub b: u64,
    /// Position from 0 to 100 percent.
    pub t: f64,
    pub name: String,
    pub error: Option<String>,
}

impl InterpolationState {
    fn new(font: &Font) -> Self {
        let a = font.masters.first().map(|master| master.id).unwrap_or(0);
        let b = font.masters.get(1).map(|master| master.id).unwrap_or(a);
        Self {
            a,
            b,
            t: 50.0,
            name: t("Interpolated").to_string(),
            error: None,
        }
    }
}

impl FontInfoState {
    pub fn new(font: &Font) -> Self {
        Self {
            tab: 0,
            master: 0.min(font.masters.len().saturating_sub(1)),
            draft: font.clone(),
            scale_drawings: true,
            interpolation: InterpolationState::new(font),
        }
    }
}

pub fn show(app: &mut RunesApp, ctx: &egui::Context) {
    if !matches!(app.modal, Modal::None) {
        dim_background(ctx);
        // Swallow clicks and drags that land outside the dialog. The blocker
        // lives below the dialog windows (Middle) but above the panels, so the
        // dialog's own buttons stay clickable.
        egui::Area::new(Id::new("modal-blocker"))
            .fixed_pos(Pos2::ZERO)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.allocate_response(rect.size(), egui::Sense::click_and_drag());
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            // In the handbook, Esc first clears a search, then closes.
            match &mut app.modal {
                Modal::Handbook(state) if !state.query.is_empty() => state.clear_search(),
                Modal::Handbook(_) if app.handbook_return.is_some() => {
                    app.modal = app
                        .handbook_return
                        .take()
                        .map_or(Modal::None, |modal| *modal);
                    return;
                }
                _ => {
                    app.pending_action = None;
                    app.modal = Modal::None;
                    return;
                }
            }
        }
    }
    let modal = std::mem::replace(&mut app.modal, Modal::None);
    let in_handbook = matches!(modal, Modal::Handbook(_));
    if !in_handbook {
        // A dialog opened some other way: nothing waits for the handbook.
        app.handbook_return = None;
    }
    match modal {
        Modal::None => {}
        Modal::NewDocument(state) => new_document::show(app, ctx, state),
        Modal::FontInfo(state) => font_info::show(app, ctx, state),
        Modal::ExportFont(state) => export::show(app, ctx, state),
        Modal::OffsetCurve(state) => offset_curve::show(app, ctx, state),
        Modal::RoundCorners(state) => filter_dialogs::round_corners(app, ctx, state),
        Modal::Simplify(state) => filter_dialogs::simplify(app, ctx, state),
        Modal::Slant(state) => filter_dialogs::slant(app, ctx, state),
        Modal::Stroke(state) => filter_dialogs::stroke(app, ctx, state),
        Modal::Preferences => preferences::show(app, ctx),
        Modal::Plugins(state) => plugins::show(app, ctx, state),
        Modal::Shortcuts => info::shortcuts(app, ctx),
        Modal::UnsavedChanges => prompts::unsaved_changes(app, ctx),
        Modal::Recovery(entries) => prompts::recovery(app, ctx, entries),
        Modal::FileError(error) => prompts::file_error(app, ctx, error),
        Modal::Handbook(mut state) => {
            handbook_window::handbook_window(ctx, &mut state, &mut app.modal);
        }
        Modal::About => info::about(app, ctx),
        Modal::Updates => updates::show(app, ctx),
    }
    if in_handbook && matches!(app.modal, Modal::None) {
        // The handbook closed: back to the dialog that asked for it.
        if let Some(previous) = app.handbook_return.take() {
            app.modal = *previous;
        }
    }
    let request = ctx.data_mut(|data| {
        let id = Id::new(HELP_REQUEST);
        let request = data.get_temp::<(HandbookGuide, &'static str)>(id);
        data.remove::<(HandbookGuide, &'static str)>(id);
        request
    });
    if let Some((guide, topic)) = request {
        // The dialog stays as it is, unsaved drafts included, until the
        // handbook closes again.
        let previous = std::mem::replace(
            &mut app.modal,
            Modal::Handbook(HandbookState::at_step(guide, topic)),
        );
        if !matches!(previous, Modal::None | Modal::Handbook(_)) {
            app.handbook_return = Some(Box::new(previous));
        }
    }
}

/// The handbook step a dialog's help button asked for in this frame.
const HELP_REQUEST: &str = "dialog-help-request";

/// A quiet "Handbook" button that opens the guide at `topic`, the English
/// title of one of its steps. The dialog waits behind the handbook.
fn help_button(ui: &mut Ui, guide: HandbookGuide, topic: &'static str) {
    let response = widgets::button(ui, t("Handbook"), widgets::ButtonKind::Ghost);
    crate::ui::hits::record(ui, "dialog.help", response.rect);
    if response.clicked() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(Id::new(HELP_REQUEST), (guide, topic)));
    }
}

/// The guide a help button opens: the one of the current workspace.
fn help_guide(lite: bool) -> HandbookGuide {
    if lite {
        HandbookGuide::Lite
    } else {
        HandbookGuide::Runes
    }
}

/// Space kept free between a centred dialog and the window's edges.
const DIALOG_MARGIN: f32 = 24.0;
/// A dialog's title bar above its content.
const DIALOG_TITLE: f32 = 80.0;

/// Room a centred dialog's content may take: the window less a margin on
/// every side, the dialog's own frame and its title bar, so a tall dialog
/// scrolls instead of running off the screen.
fn dialog_room(ctx: &egui::Context) -> Vec2 {
    let edges = 2.0 * (DIALOG_MARGIN + theme::space::XXL);
    let room = ctx.screen_rect().size() - Vec2::new(edges, edges + DIALOG_TITLE);
    room.max(Vec2::splat(200.0))
}

fn caption(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(theme::type_scale::CAPTION))
            .color(color),
    );
}

/// One of several choices; returns whether it was clicked.
fn option(ui: &mut Ui, label: &str, active: bool, hit: &str) -> bool {
    let kind = if active {
        widgets::ButtonKind::Primary
    } else {
        widgets::ButtonKind::Ghost
    };
    let response = widgets::button(ui, label, kind);
    crate::ui::hits::record(ui, hit, response.rect);
    response.clicked()
}

pub(crate) fn window_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(surface::panel_raised())
        .stroke(Stroke::NONE)
        .corner_radius(Radius::LG)
        .inner_margin(Margin::same(theme::space::XXL as i8))
        .shadow(theme::shadow::dialog())
}

fn dim_background(ctx: &egui::Context) {
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        Id::new("modal-dim"),
    ))
    .rect_filled(ctx.screen_rect(), Radius::NONE, ink::veil(30));
}

#[cfg(test)]
mod tests;
