//! Modal dialogs: new document, font info, preferences, shortcuts, about.

use std::collections::HashSet;

use eframe::egui::{
    self, Align, Align2, Id, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Modal, PendingAction, RunesApp};
use crate::document::Document;
use crate::fontexport::{Container, Request, Scope};
use crate::glyphsets;
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::{CustomParameter, Font, FontFeature};
use crate::opentype::Flavour;
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::widgets;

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

pub use super::handbook::{HandbookGuide, HandbookState, HandbookStep};
use super::handbook::{self, Query, SearchHit};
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
                _ => {
                    app.pending_action = None;
                    app.modal = Modal::None;
                    return;
                }
            }
        }
    }
    let modal = std::mem::replace(&mut app.modal, Modal::None);
    match modal {
        Modal::None => {}
        Modal::NewDocument(mut state) => {
            let mut open = true;
            let response = new_document_window(app, ctx, &mut state, &mut open);
            if !open || response.closed {
                return;
            }
            if response.created && state.extend {
                let ids: Vec<String> = state.selected.iter().cloned().collect();
                let created = app.doc.as_mut().map(|doc| doc.add_sets(&ids)).unwrap_or_default();
                let count = created.len();
                app.notify(tr!("{} {} added", count, t(tn(count, "rune", "runes"))));
                if count > 0 {
                    app.mode = crate::app::Mode::Font;
                    app.font_view.show_all();
                    app.font_view.scroll_to = created.first().copied();
                    app.font_view.selected = created;
                }
                return;
            }
            if response.created {
                let mut font = Font::new(state.name.trim());
                let ids: Vec<String> = state.selected.iter().cloned().collect();
                glyphsets::apply_sets(&mut font, &ids);
                font.repair_layers();
                app.adopt(Document::new(font));
                app.notify(t("New document created"));
                return;
            }
            app.modal = Modal::NewDocument(state);
        }
        Modal::FontInfo(mut state) => {
            let mut open = true;
            let mut apply = false;
            let mut close = false;
            let units = app.doc.as_ref().map_or(1000.0, |doc| doc.font.units_per_em);
            egui::Window::new(t("Font Info"))
                .id(Id::new("font-info"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(620.0)
                .default_height(620.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(window_frame())
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let modal = font_info_body(ui, &mut state, app.workspace_lite(), units);
                    apply = modal.apply;
                    close = modal.close;
                });
            if !open || close {
                return;
            }
            if apply {
                let previous_master_id = app
                    .doc
                    .as_ref()
                    .and_then(|doc| doc.font.masters.get(doc.active_master))
                    .map(|master| master.id);
                let variable_changed = app
                    .doc
                    .as_ref()
                    .map(|doc| {
                        doc.font.axes != state.draft.axes
                            || doc.font.instances != state.draft.instances
                    })
                    .unwrap_or(false);
                let mut draft = state.draft;
                if variable_changed {
                    draft.normalize_variable_space();
                }
                if let Some(doc) = app.doc.as_mut() {
                    if state.scale_drawings {
                        let units = std::mem::replace(&mut draft.units_per_em, doc.font.units_per_em);
                        draft.scale_to_units(units);
                    }
                    if doc.font != draft {
                        doc.snapshot_as(crate::document::StepName::new("Font Info"));
                        doc.font = draft;
                        doc.font.repair_layers();
                        doc.active_master = previous_master_id
                            .and_then(|id| doc.font.master_index_by_id(id))
                            .unwrap_or(0);
                        doc.dirty = true;
                        app.notify(t("Font info updated"));
                    }
                }
                app.repair_editor_tabs();
                return;
            }
            app.modal = Modal::FontInfo(state);
        }
        Modal::ExportFont(mut state) => {
            let mut open = true;
            let mut choice = None;
            egui::Window::new(t("Export OpenType"))
                .id(Id::new("export-font"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(500.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(window_frame())
                .order(egui::Order::Foreground)
                .show(ctx, |ui| match app.doc.as_ref() {
                    Some(doc) => {
                        choice = export_dialog(ui, doc, &mut state.request, app.workspace_lite());
                    }
                    None => {
                        ui.label(t("No document"));
                    }
                });
            if !open || choice == Some(false) {
                return;
            }
            if choice == Some(true) && app.export_font(state.request) {
                return;
            }
            app.modal = Modal::ExportFont(state);
        }
        Modal::Preferences => {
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
                    widgets::heading(ui, t("Workspace"));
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
        Modal::Plugins(mut state) => {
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
        Modal::Shortcuts => {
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
                        ("Tools", "V · P · B · R · O · T · S · A · M · Z · H"),
                        ("Nudge points", "Arrows (Shift ×10, Ctrl ×100)"),
                        ("Constrain handle", "Shift while dragging"),
                        ("Independent handle", "Alt while dragging"),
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
        Modal::UnsavedChanges => {
            let opening = matches!(app.pending_action, Some(PendingAction::Open(_)));
            let quitting = matches!(app.pending_action, Some(PendingAction::Quit));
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
        Modal::Recovery(mut entries) => {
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
        Modal::FileError(error) => {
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
        Modal::Handbook(mut state) => {
            handbook_window(ctx, &mut state, &mut app.modal);
        }
        Modal::About => {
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
                        let close_button =
                            widgets::button(ui, t("Close"), widgets::ButtonKind::Secondary);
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
    }
}

/// Height of the handbook's close row below its list of steps.
const HANDBOOK_FOOTER: f32 = 96.0;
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

fn handbook_window(ctx: &egui::Context, state: &mut HandbookState, modal: &mut Modal) {
    let mut open = true;
    let mut close = false;
    let room = dialog_room(ctx);
    // Ctrl+F belongs to the handbook while it is open.
    let focus_search =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
    egui::Window::new(t("Handbook"))
        .id(Id::new("handbook"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(880.0_f32.min(room.x))
        .default_height(720.0_f32.min(room.y))
        .min_width(560.0_f32.min(room.x))
        .max_width(room.x)
        .max_height(room.y)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let typed = handbook_search_row(ui, state, focus_search);
            ui.add_space(theme::space::MD);
            let query = Query::parse(&state.query);
            let hits = handbook::search(&query, &state.scope());
            let listing = !query.is_empty() && state.opened.is_none();
            ui.horizontal(|ui| {
                for candidate in [HandbookGuide::Runes, HandbookGuide::Lite] {
                    let chip = widgets::chip(ui, candidate.label(), state.guide == candidate);
                    crate::ui::hits::record(
                        ui,
                        format!("handbook.tab.{}", candidate.key()),
                        chip.rect,
                    );
                    if chip.clicked() {
                        state.guide = candidate;
                        state.opened = None;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let count = if listing {
                        if hits.len() == 1 {
                            t("1 result").to_string()
                        } else {
                            tr!("{} results", hits.len())
                        }
                    } else {
                        tr!("{} steps", state.guide.steps().len())
                    };
                    widgets::badge(ui, &count, ink::muted());
                });
            });
            ui.add_space(theme::space::LG);
            // The introduction makes room for the results while searching.
            if query.is_empty() {
                handbook_intro(ui, state.guide);
                ui.add_space(theme::space::LG);
            }
            // What is left above the close row, so the window fits the screen.
            let height = (ui.available_height() - HANDBOOK_FOOTER).clamp(80.0, 540.0);
            if listing {
                let mut area = ScrollArea::vertical()
                    .id_salt("handbook-results")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
                if typed {
                    area = area.vertical_scroll_offset(0.0);
                }
                let chosen = area
                    .show(ui, |ui| handbook_results(ui, state.both, &query, &hits))
                    .inner;
                if let Some(hit) = chosen {
                    state.open(&hit);
                }
            } else {
                let steps = state.guide.steps();
                let guide_key = state.guide.key();
                let opened = state.opened;
                // Kept until the step is in view: the layout can still settle
                // while the scroll travels there.
                let reveal = state.reveal;
                let mut revealing = false;
                ScrollArea::vertical()
                    .id_salt(("handbook-steps", guide_key))
                    .max_height(height)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        let mut section = "";
                        for (index, step) in steps.iter().enumerate() {
                            if step.section != section {
                                section = step.section;
                                handbook_chapter(ui, section, index == 0);
                            }
                            let target = opened == Some(index);
                            let rect = handbook_step(
                                ui,
                                guide_key,
                                index,
                                step,
                                steps.len(),
                                &query,
                                target,
                            );
                            if target && reveal {
                                let clip = ui.clip_rect();
                                if !clip.y_range().contains(rect.top()) {
                                    ui.scroll_to_rect_animation(
                                        rect,
                                        Some(Align::Min),
                                        egui::style::ScrollAnimation::none(),
                                    );
                                    revealing = true;
                                }
                            }
                        }
                    });
                state.reveal = revealing;
            }
            ui.add_space(theme::space::MD);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close_button = widgets::button(ui, t("Close"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "handbook.close", close_button.rect);
                if close_button.clicked() {
                    close = true;
                }
            });
        });
    if !open || close {
        return;
    }
    *modal = Modal::Handbook(state.clone());
}

/// The search field with its options. Returns whether the query changed.
fn handbook_search_row(ui: &mut Ui, state: &mut HandbookState, focus: bool) -> bool {
    let mut typed = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let both = widgets::checkbox(ui, &mut state.both, t("Search both handbooks"));
            crate::ui::hits::record(ui, "handbook.search.both", both.rect);
            if both.changed() || both.clicked() {
                state.opened = None;
            }
            if state.opened.is_some() && !state.query.trim().is_empty() {
                let back = widgets::button(ui, t("Back to results"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "handbook.search.back", back.rect);
                if back.clicked() {
                    state.opened = None;
                }
            }
            let width = ui.available_width() - theme::space::XXS;
            let field = widgets::search_input(ui, &mut state.query, t("Search the handbook…"), width);
            crate::ui::hits::record(ui, "handbook.search", field.rect);
            if focus {
                field.request_focus();
            }
            if field.changed() {
                typed = true;
                state.opened = None;
            }
        });
    });
    typed
}

fn handbook_intro(ui: &mut Ui, guide: HandbookGuide) {
    egui::Frame::new()
        .fill(surface::panel())
        .corner_radius(Radius::MD)
        .inner_margin(Margin::same(theme::space::LG as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::splat(theme::space::XXXL), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Radius::SM, ink::accent_soft());
                icons::paint(ui.painter(), rect, Icon::Book, ink::accent_deep(), 1.7);
                ui.add_space(theme::space::SM);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = theme::space::XXS;
                    ui.label(
                        egui::RichText::new(guide.headline())
                            .font(theme::font_bold(theme::type_scale::LARGE))
                            .color(ink::text_strong()),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(guide.intro())
                                .font(theme::font(theme::type_scale::LABEL))
                                .color(ink::muted()),
                        )
                        .wrap(),
                    );
                });
            });
        });
}

/// `text` with every hit of `query` on the light green of hits.
fn highlighted(text: &str, query: &Query, font: egui::FontId, color: egui::Color32) -> LayoutJob {
    let plain = TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    let marked = TextFormat {
        font_id: font,
        color: ink::text(),
        background: ink::multi_select(),
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let mut at = 0;
    for range in query.ranges(text) {
        job.append(&text[at..range.start], 0.0, plain.clone());
        job.append(&text[range.clone()], 0.0, marked.clone());
        at = range.end;
    }
    job.append(&text[at..], 0.0, plain);
    job
}

/// The list of matching steps. Returns the one that was clicked.
fn handbook_results(
    ui: &mut Ui,
    both: bool,
    query: &Query,
    hits: &[SearchHit],
) -> Option<SearchHit> {
    if hits.is_empty() {
        ui.add_space(theme::space::XL);
        ui.vertical_centered(|ui| {
            let title = ui.label(
                egui::RichText::new(t("No step matches your search."))
                    .font(theme::font_bold(theme::type_scale::BODY))
                    .color(ink::text_strong()),
            );
            crate::ui::hits::record(ui, "handbook.results.empty", title.rect);
            ui.add_space(theme::space::XS);
            let hint = if both {
                t("Try fewer or shorter words, or check the spelling.")
            } else {
                t("Try fewer or shorter words, check the spelling, or search both handbooks.")
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(hint)
                        .font(theme::font(theme::type_scale::SMALL))
                        .color(ink::muted()),
                )
                .wrap(),
            );
        });
        return None;
    }
    let mut chosen = None;
    for hit in hits {
        let step = hit.step();
        let background = ui.painter().add(egui::Shape::Noop);
        let row = egui::Frame::new()
            .inner_margin(Margin::same(theme::space::SM as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::space::XXS;
                ui.horizontal(|ui| {
                    if both {
                        widgets::badge(ui, hit.guide.label(), ink::muted());
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(t(step.section).to_uppercase())
                                .font(theme::font_bold(theme::type_scale::CAPTION))
                                .color(ink::section()),
                        )
                        .selectable(false),
                    );
                });
                ui.add(
                    egui::Label::new(highlighted(
                        t(step.title),
                        query,
                        theme::font_bold(theme::type_scale::BODY),
                        ink::text_strong(),
                    ))
                    .wrap()
                    .selectable(false),
                );
                let excerpt = handbook::snippet(query, t(step.body));
                ui.add(
                    egui::Label::new(highlighted(
                        &excerpt,
                        query,
                        theme::font(theme::type_scale::SMALL),
                        ink::muted(),
                    ))
                    .wrap()
                    .selectable(false),
                );
            });
        let rect = row.response.rect;
        let response = ui
            .interact(
                rect,
                Id::new(("handbook-result", hit.guide.key(), hit.index)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let fill = if response.hovered() || response.has_focus() {
            surface::hover()
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .set(background, egui::Shape::rect_filled(rect, Radius::SM, fill));
        crate::ui::hits::record(
            ui,
            format!("handbook.result.{}.{}", hit.guide.key(), hit.index),
            rect,
        );
        if response.clicked() {
            chosen = Some(*hit);
        }
        ui.add_space(theme::space::XS);
    }
    chosen
}

fn handbook_chapter(ui: &mut Ui, section: &'static str, first: bool) {
    if !first {
        ui.add_space(theme::space::LG);
    }
    ui.label(
        egui::RichText::new(t(section).to_uppercase())
            .font(theme::font_bold(theme::type_scale::CAPTION))
            .color(ink::section()),
    );
    ui.add_space(theme::space::XS);
}

/// One numbered step, with the hits of a search marked. A step opened from
/// the results wears its number on the light green of hits. Returns the
/// step's area.
fn handbook_step(
    ui: &mut Ui,
    guide_key: &str,
    index: usize,
    step: &HandbookStep,
    total: usize,
    query: &Query,
    opened: bool,
) -> Rect {
    let row = ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::space::XXL), Sense::hover());
        let disc = if opened {
            ink::multi_select()
        } else {
            surface::field()
        };
        ui.painter()
            .circle_filled(rect.center(), theme::space::LG, disc);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{:02}", index + 1),
            theme::font_bold(theme::type_scale::MICRO),
            ink::accent_ink(),
        );
        ui.add_space(theme::space::SM);
        ui.vertical(|ui| {
            let title = ui.label(highlighted(
                t(step.title),
                query,
                theme::font_bold(theme::type_scale::BODY),
                ink::text_strong(),
            ));
            crate::ui::hits::record(ui, format!("handbook.step.{guide_key}.{index}"), title.rect);
            ui.add_space(theme::space::XXS);
            ui.add(
                egui::Label::new(highlighted(
                    t(step.body),
                    query,
                    theme::font(theme::type_scale::SMALL),
                    ink::muted(),
                ))
                .wrap(),
            );
            if let Some(shortcut) = step.shortcut {
                ui.add_space(theme::space::XS);
                ui.label(
                    egui::RichText::new(t(shortcut))
                        .font(theme::font_mono(theme::type_scale::MICRO))
                        .color(ink::faint()),
                );
            }
        });
    });
    ui.add_space(theme::space::MD);
    if index + 1 < total {
        widgets::hairline(ui);
        ui.add_space(theme::space::MD);
    }
    row.response.rect
}

struct DialogResult {
    created: bool,
    closed: bool,
}

fn new_document_window(
    app: &mut RunesApp,
    ctx: &egui::Context,
    state: &mut NewDocumentState,
    open: &mut bool,
) -> DialogResult {
    let mut created = false;
    let mut closed = false;
    let title = if state.extend { t("Add Rune Sets") } else { t("New Document") };
    let taken: HashSet<u32> = match &app.doc {
        Some(doc) if state.extend => doc.font.runes.iter().flat_map(|rune| rune.codepoints()).collect(),
        _ => HashSet::new(),
    };
    egui::Window::new(title)
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(820.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(t("Choose rune sets"))
                        .font(theme::font_bold(theme::type_scale::BODY))
                        .color(ink::text_strong()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let search = widgets::search_input(ui, &mut state.search, t("Search sets"), 170.0);
                    crate::ui::hits::record(ui, "newdoc.search", search.rect);
                });
            });
            ui.label(
                egui::RichText::new(
                    t("Runes creates an empty rune for every character in the selected sets. Add more later from the Font View."),
                )
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
            );
            ui.add_space(theme::space::LG);

            let sets = glyphsets::all_sets();
            let query = state.search.trim().to_lowercase();
            let scripts = ["Latin", "Greek", "Cyrillic", "Common", "Emoji"];
            let matches = |set: &glyphsets::RuneSet| {
                query.is_empty()
                    || set.name.to_lowercase().contains(&query)
                    || set.description.to_lowercase().contains(&query)
                    || crate::i18n::script_label(set.script)
                        .to_lowercase()
                        .contains(&query)
            };

            // Scripts on the left, their sets on the right, like the Glyphs
            // start window. Searching looks across all scripts and labels the
            // groups so nothing stays hidden behind a script selection.
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(168.0, 330.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        egui::Frame::new()
                            .fill(surface::panel_raised())
                            .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                            .corner_radius(Radius::MD)
                            .inner_margin(Margin::same(theme::space::XS as i8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for script in scripts {
                                    let set_count =
                                        sets.iter().filter(|set| set.script == script).count();
                                    if set_count == 0 {
                                        continue;
                                    }
                                    let active = state.script == script && query.is_empty();
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 36.0),
                                        Sense::click(),
                                    );
                                    crate::ui::hits::record(
                                        ui,
                                        format!("newdoc.script.{script}"),
                                        rect,
                                    );
                                    if active {
                                        ui.painter().rect_filled(
                                            rect,
                                            Radius::SM,
                                            ink::multi_select(),
                                        );
                                    } else if response.hovered() {
                                        ui.painter()
                                            .rect_filled(rect, Radius::SM, surface::hover());
                                    }
                                    let (glyph, glyph_font) = match script {
                                        "Latin" => ('A', theme::font(theme::type_scale::BODY)),
                                        "Greek" => ('Ω', theme::font(theme::type_scale::BODY)),
                                        "Cyrillic" => ('Я', theme::font(theme::type_scale::BODY)),
                                        "Emoji" => ('😀', theme::font_emoji(theme::type_scale::BODY)),
                                        _ => ('¶', theme::font(theme::type_scale::BODY)),
                                    };
                                    let colour = if active { ink::text_strong() } else { ink::text() };
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 20.0, rect.center().y),
                                        Align2::CENTER_CENTER,
                                        glyph,
                                        glyph_font,
                                        colour,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 38.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        crate::i18n::script_label(script),
                                        theme::font_bold(theme::type_scale::LABEL),
                                        colour,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.right() - 8.0, rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        set_count.to_string(),
                                        theme::font(theme::type_scale::TINY),
                                        if active { ink::muted() } else { ink::faint() },
                                    );
                                    if response.clicked() {
                                        state.script = script.to_string();
                                    }
                                }
                            });
                    },
                );
                ui.add_space(theme::space::MD);
                ScrollArea::vertical()
                    .id_salt("newdoc-sets")
                    .max_height(330.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let tile_width = 158.0;
                        let columns = ((ui.available_width() + 10.0) / (tile_width + 10.0))
                            .floor()
                            .max(1.0) as usize;
                        let groups: Vec<String> = if query.is_empty() {
                            vec![state.script.clone()]
                        } else {
                            scripts.iter().map(|script| script.to_string()).collect()
                        };
                        for script in groups {
                            let group: Vec<&glyphsets::RuneSet> = sets
                                .iter()
                                .filter(|set| set.script == script && matches(set))
                                .collect();
                            if group.is_empty() {
                                continue;
                            }
                            if !query.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        crate::i18n::script_label(&script).to_uppercase(),
                                    )
                                    .font(theme::font_bold(theme::type_scale::TINY))
                                    .color(ink::faint()),
                                );
                                ui.add_space(theme::space::XS);
                            }
                            egui::Grid::new(format!("rune-set-grid-{script}"))
                                .num_columns(columns)
                                .spacing(Vec2::new(10.0, 10.0))
                                .show(ui, |ui| {
                                    for (index, set) in group.iter().enumerate() {
                                        if index % columns == 0 && index > 0 {
                                            ui.end_row();
                                        }
                                        let selected = state.selected.contains(set.id);
                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(tile_width, 96.0),
                                            Sense::click(),
                                        );
                                        crate::ui::hits::record(
                                            ui,
                                            format!("newdoc.set.{}", set.id),
                                            rect,
                                        );
                                        let fill = if selected {
                                            ink::multi_select()
                                        } else if response.hovered() {
                                            surface::hover()
                                        } else {
                                            surface::panel_raised()
                                        };
                                        if selected {
                                            ui.painter().rect_filled(rect, Radius::MD, fill);
                                        } else {
                                            ui.painter().rect(
                                                rect,
                                                Radius::MD,
                                                fill,
                                                Stroke::new(
                                                    if response.has_focus() {
                                                        1.5_f32
                                                    } else {
                                                        1.0_f32
                                                    },
                                                    if response.has_focus() {
                                                        ink::accent_ink()
                                                    } else {
                                                        surface::border_soft()
                                                    },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let font = if set.script == "Emoji" {
                                            theme::font_emoji(theme::type_scale::HERO)
                                        } else {
                                            theme::font(theme::type_scale::HERO)
                                        };
                                        // Characters the interface font
                                        // lacks would show as boxes.
                                        let mut sample: String = ui.fonts(|fonts| {
                                            let shown = set.sample_chars().into_iter();
                                            shown.filter(|ch| fonts.has_glyph(&font, *ch)).collect()
                                        });
                                        if let (true, Some(first)) = (sample.is_empty(), set.entries.first()) {
                                            sample = format!("{:04X}", first.cp);
                                        }
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.top() + 34.0),
                                            Align2::CENTER_CENTER,
                                            sample,
                                            font,
                                            ink::text(),
                                        );
                                        let name_size = if set.name.chars().count() > 22 {
                                            theme::type_scale::TINY
                                        } else {
                                            theme::type_scale::CAPTION
                                        };
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.bottom() - 24.0),
                                            Align2::CENTER_CENTER,
                                            set.name,
                                            theme::font(name_size),
                                            ink::text(),
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.center().x, rect.bottom() - 11.0),
                                            Align2::CENTER_CENTER,
                                            tr!("{} characters", set.count()),
                                            theme::font(theme::type_scale::TINY),
                                            if selected { ink::muted() } else { ink::faint() },
                                        );
                                        if selected {
                                            let check = Rect::from_center_size(
                                                Pos2::new(
                                                    rect.right() - 14.0,
                                                    rect.top() + 14.0,
                                                ),
                                                Vec2::splat(16.0),
                                            );
                                            ui.painter().circle_filled(
                                                check.center(),
                                                8.0,
                                                ink::multi_select_dot(),
                                            );
                                            icons::paint(
                                                ui.painter(),
                                                check.shrink(3.0),
                                                Icon::Check,
                                                ink::on_accent(),
                                                2.0,
                                            );
                                        }
                                        if response.clicked() {
                                            if selected {
                                                state.selected.remove(set.id);
                                            } else {
                                                state.selected.insert(set.id.to_string());
                                            }
                                        }
                                    }
                                });
                            ui.add_space(theme::space::MD);
                        }
                    });
            });

            ui.add_space(theme::space::LG);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            // Sets overlap, and the font may have some of the characters.
            let total = sets
                .iter()
                .filter(|set| state.selected.contains(set.id))
                .flat_map(|set| set.entries.iter().map(|entry| entry.cp))
                .filter(|code| !taken.contains(code))
                .collect::<HashSet<u32>>()
                .len();
            ui.horizontal(|ui| {
                if !state.extend {
                    widgets::field_label(ui, t("Font name"));
                    widgets::text_input(ui, &mut state.name, t("Untitled"), 170.0);
                    ui.add_space(theme::space::LG);
                }
                ui.label(
                    egui::RichText::new(tr!(
                        "{} {} · {} sets",
                        total,
                        t(tn(total, "rune", "runes")),
                        state.selected.len()
                    ))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_enabled(
                        ui,
                        if state.extend { t("Add Runes") } else { t("Create Document") },
                        widgets::ButtonKind::Primary,
                        total > 0,
                    )
                    .clicked()
                    {
                        created = true;
                    }
                    if widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary).clicked() {
                        closed = true;
                    }
                });
            });
        });
    DialogResult {
        created: created || closed,
        closed,
    }
}

struct FontInfoResult {
    apply: bool,
    close: bool,
}

fn font_info_body(ui: &mut Ui, state: &mut FontInfoState, lite: bool, units: f64) -> FontInfoResult {
    let mut apply = false;
    let mut close = false;
    let tabs = [
        ("font", t("Font")),
        ("masters", t("Masters")),
        ("interpolation", t("Interpolation")),
        ("variable", t("Variable")),
        ("exports", t("Exports")),
        ("features", t("Features")),
        ("parameters", t("Parameters")),
        ("notes", t("Notes")),
    ];
    if lite && matches!(state.tab, 1 | 2 | 3 | 5 | 6) {
        state.tab = 0;
    }
    ui.horizontal(|ui| {
        for (index, (key, label)) in tabs.iter().enumerate() {
            if lite && matches!(index, 1 | 2 | 3 | 5 | 6) {
                continue;
            }
            let response = widgets::chip(ui, label, state.tab == index);
            crate::ui::hits::record(ui, format!("fontinfo.tab.{key}"), response.rect);
            if response.clicked() {
                state.tab = index;
            }
        }
    });
    ui.add_space(theme::space::LG);

    match state.tab {
        0 => general_tab(ui, state, units),
        1 => masters_tab(ui, &mut state.draft, &mut state.master),
        2 => interpolation_tab(ui, state),
        3 => variable_tab(ui, &mut state.draft),
        4 => exports_tab(ui, &mut state.draft),
        5 => features_tab(ui, &mut state.draft),
        6 => parameters_tab(ui, &mut state.draft),
        _ => notes_tab(ui, &mut state.draft),
    }

    ui.add_space(theme::space::XL);
    widgets::hairline(ui);
    ui.add_space(theme::space::SM);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(if lite {
                tr!(
                    "{} runes · {}",
                    state.draft.runes.len(),
                    t("Runes Lite")
                )
            } else {
                tr!(
                    "{} runes · {} masters",
                    state.draft.runes.len(),
                    state.draft.masters.len()
                )
            })
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, t("Done"), widgets::ButtonKind::Primary).clicked() {
                apply = true;
            }
            if widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary).clicked() {
                close = true;
            }
        });
    });
    FontInfoResult { apply, close }
}

fn general_tab(ui: &mut Ui, state: &mut FontInfoState, units: f64) {
    let font = &mut state.draft;
    let mut family = font.family_name.clone();
    let mut upem = font.units_per_em;
    let mut major = font.version_major as f64;
    let mut minor = font.version_minor as f64;
    let mut designer = font.designer.clone();
    let mut designer_url = font.designer_url.clone();
    let mut license = font.license.clone();
    let mut copyright = font.copyright.clone();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Family name"));
            widgets::text_input(ui, &mut family, t("Family"), 240.0);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Designer"));
            widgets::text_input(ui, &mut designer, t("Your name"), 240.0);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Designer URL"));
            widgets::text_input(ui, &mut designer_url, "https://", 240.0);
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Units per em"));
                let response = widgets::number_input(ui, &mut upem, "", 74.0);
                crate::ui::hits::record(ui, "fontinfo.units", response.rect);
            });
            if font.units_per_em != units {
                let response =
                    widgets::checkbox(ui, &mut state.scale_drawings, t("Scale the drawings along"));
                crate::ui::hits::record(ui, "fontinfo.scale", response.rect);
            }
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Version"));
                widgets::number_input(ui, &mut major, "", 52.0);
                widgets::number_input(ui, &mut minor, "", 52.0);
                // The minor number counts thousandths in every font format.
                caption(ui, &crate::opentype::version_text(font), ink::faint());
            });
        });
    });
    ui.add_space(theme::space::LG);
    widgets::field_label(ui, t("Copyright"));
    widgets::text_input(ui, &mut copyright, "© 2026", 480.0);
    ui.add_space(theme::space::SM);
    widgets::field_label(ui, t("License"));
    widgets::text_input(ui, &mut license, t("MIT"), 480.0);

    if family != font.family_name
        || (upem - font.units_per_em).abs() > 0.01
        || major as u32 != font.version_major
        || minor as u32 != font.version_minor
        || designer != font.designer
        || designer_url != font.designer_url
        || license != font.license
        || copyright != font.copyright
    {
        font.family_name = family;
        font.units_per_em = upem.max(16.0);
        font.version_major = major.max(0.0) as u32;
        font.version_minor = minor.max(0.0) as u32;
        font.designer = designer;
        font.designer_url = designer_url;
        font.license = license;
        font.copyright = copyright;
    }
}

fn masters_tab(ui: &mut Ui, font: &mut Font, selected_master: &mut usize) {
    enum MasterAction {
        Add,
        Duplicate,
        MoveLeft,
        MoveRight,
        Remove,
    }

    let master_count = font.masters.len();
    let index = (*selected_master).min(master_count.saturating_sub(1));
    *selected_master = index;

    widgets::section_label_icon(ui, Icon::Master, t("Masters"));
    ui.horizontal_wrapped(|ui| {
        for i in 0..master_count {
            let name = &font.masters[i].name;
            let response = widgets::chip(ui, name, index == i);
            crate::ui::hits::record(ui, format!("fontinfo.master.chip.{i}"), response.rect);
            if response.clicked() {
                *selected_master = i;
            }
        }
    });
    ui.add_space(theme::space::SM);

    let mut action = None;
    ui.horizontal(|ui| {
        let add = widgets::icon_button(ui, Icon::Plus, 24.0, t("Add master"));
        crate::ui::hits::record(ui, "fontinfo.master.add", add.rect);
        if add.clicked() {
            action = Some(MasterAction::Add);
        }
        let duplicate = widgets::icon_button(ui, Icon::Duplicate, 24.0, t("Duplicate master"));
        crate::ui::hits::record(ui, "fontinfo.master.duplicate", duplicate.rect);
        if duplicate.clicked() {
            action = Some(MasterAction::Duplicate);
        }
        ui.add_space(theme::space::XS);
        let left = widgets::icon_button(ui, Icon::ChevronLeft, 24.0, t("Move master left"));
        crate::ui::hits::record(ui, "fontinfo.master.left", left.rect);
        if left.clicked() && index > 0 {
            action = Some(MasterAction::MoveLeft);
        }
        let right = widgets::icon_button(ui, Icon::ChevronRight, 24.0, t("Move master right"));
        crate::ui::hits::record(ui, "fontinfo.master.right", right.rect);
        if right.clicked() && index + 1 < master_count {
            action = Some(MasterAction::MoveRight);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let remove_tip = if master_count > 1 {
                t("Remove master")
            } else {
                t("The last master cannot be removed")
            };
            let remove = widgets::icon_button(ui, Icon::Trash, 24.0, remove_tip);
            crate::ui::hits::record(ui, "fontinfo.master.remove", remove.rect);
            if remove.clicked() && master_count > 1 {
                action = Some(MasterAction::Remove);
            }
            ui.label(
                egui::RichText::new(format!("{} / {}", index + 1, master_count))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
        });
    });

    if let Some(action) = action {
        match action {
            MasterAction::Add => *selected_master = font.add_master(),
            MasterAction::Duplicate => {
                if let Some(new_index) = font.duplicate_master(index) {
                    *selected_master = new_index;
                }
            }
            MasterAction::MoveLeft => {
                if font.move_master(index, index - 1) {
                    *selected_master = index - 1;
                }
            }
            MasterAction::MoveRight => {
                if font.move_master(index, index + 1) {
                    *selected_master = index + 1;
                }
            }
            MasterAction::Remove => {
                if font.remove_master(index) {
                    *selected_master = index.min(font.masters.len().saturating_sub(1));
                }
            }
        }
        return;
    }

    ui.add_space(theme::space::MD);
    let master = font.masters[index].clone();
    let custom_axes = font.axes.custom.clone();
    let mut name = master.name.clone();
    let mut ascender = master.ascender;
    let mut cap = master.cap_height;
    let mut x_height = master.x_height;
    let mut descender = master.descender;
    let mut weight = master.weight;
    let mut width = master.width;
    let mut italic = master.italic_angle;
    let mut custom_values = master.custom_axis_values.clone();
    while custom_values.len() < custom_axes.len() {
        let axis = custom_values.len();
        custom_values.push(custom_axes[axis].default);
    }
    custom_values.truncate(custom_axes.len());

    let mut name_lost_focus = false;
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Master name"));
        let name_response = ui.add(
            egui::TextEdit::singleline(&mut name)
                .id(Id::new("fontinfo-master-name"))
                .desired_width(140.0)
                .font(theme::font(theme::type_scale::SMALL))
                .margin(Vec2::new(8.0, 5.0))
                .hint_text(t("Regular")),
        );
        name_lost_focus = name_response.lost_focus();
        crate::ui::hits::record(ui, "fontinfo.master.name", name_response.rect);
    });
    ui.add_space(theme::space::XS);
    egui::Grid::new("master-fields")
        .num_columns(4)
        .spacing(Vec2::new(14.0, 8.0))
        .show(ui, |ui| {
            widgets::field_label(ui, t("Ascender"));
            widgets::number_input(ui, &mut ascender, t("units"), 90.0);
            widgets::field_label(ui, t("Descender"));
            widgets::number_input(ui, &mut descender, t("units"), 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Cap height"));
            widgets::number_input(ui, &mut cap, t("units"), 90.0);
            widgets::field_label(ui, t("x-Height"));
            widgets::number_input(ui, &mut x_height, t("units"), 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Weight"));
            widgets::number_input(ui, &mut weight, "", 90.0);
            widgets::field_label(ui, t("Width"));
            widgets::number_input(ui, &mut width, "", 90.0);
            ui.end_row();
            widgets::field_label(ui, t("Italic angle"));
            widgets::number_input(ui, &mut italic, "°", 90.0);
            ui.end_row();
        });

    if !custom_axes.is_empty() {
        ui.add_space(theme::space::MD);
        widgets::section_label_icon(ui, Icon::Master, t("Design space position"));
        ui.label(
            egui::RichText::new(t("Coordinates of this master on the custom axes."))
                .font(theme::font(theme::type_scale::MICRO))
                .color(ink::faint()),
        );
        ui.add_space(theme::space::XS);
        egui::Grid::new("master-axis-fields")
            .num_columns(2)
            .spacing(Vec2::new(14.0, 8.0))
            .show(ui, |ui| {
                for (axis_index, axis) in custom_axes.iter().enumerate() {
                    widgets::field_label(ui, &axis.name);
                    let value =
                        widgets::number_input(ui, &mut custom_values[axis_index], &axis.tag, 150.0);
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.master.axis.{axis_index}"),
                        value.rect,
                    );
                    ui.end_row();
                }
            });
    }

    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t("Each master owns one layer per rune."))
            .font(theme::font(theme::type_scale::MICRO))
            .color(ink::faint()),
    );

    if name.trim().is_empty() && name_lost_focus {
        name = format!("Master {}", index + 1);
    }
    let name_changed = name != master.name;
    if name_changed {
        if let Some(target) = font.masters.get_mut(index) {
            target.name = name;
        }
        font.sync_master_layer_names(index);
    }
    if (ascender - master.ascender).abs() > 0.01
        || (descender - master.descender).abs() > 0.01
        || (cap - master.cap_height).abs() > 0.01
        || (x_height - master.x_height).abs() > 0.01
        || (weight - master.weight).abs() > 0.01
        || (width - master.width).abs() > 0.01
        || (italic - master.italic_angle).abs() > 0.01
        || custom_values
            .iter()
            .zip(master.custom_axis_values.iter())
            .any(|(value, previous)| (value - previous).abs() > 0.01)
        || custom_values.len() != master.custom_axis_values.len()
    {
        if let Some(master) = font.masters.get_mut(index) {
            master.ascender = ascender;
            master.descender = descender;
            master.cap_height = cap;
            master.x_height = x_height;
            master.weight = weight;
            master.width = width;
            master.italic_angle = italic;
            master.custom_axis_values = custom_values
                .iter()
                .zip(&custom_axes)
                .map(|(value, axis)| value.clamp(axis.min, axis.max))
                .collect();
        }
    }
}

fn interpolation_tab(ui: &mut Ui, state: &mut FontInfoState) {
    let font = &mut state.draft;
    let interpolation = &mut state.interpolation;
    let selected_master = &mut state.master;
    let tab = &mut state.tab;

    widgets::heading(ui, t("Interpolation"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t("Blend two masters into a new static master."))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::LG);

    if font.masters.len() < 2 {
        ui.label(
            egui::RichText::new(t("Add at least two masters to interpolate."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
        return;
    }

    // Keep the source selection valid when masters are added, removed or
    // reordered in the other tab. IDs survive reordering; indices do not.
    let a_index = font.master_index_by_id(interpolation.a).unwrap_or(0);
    interpolation.a = font.masters[a_index].id;
    let b_index = match font.master_index_by_id(interpolation.b) {
        Some(index) if index != a_index => index,
        _ => (0..font.masters.len())
            .find(|index| *index != a_index)
            .unwrap_or(a_index),
    };
    interpolation.b = font.masters[b_index].id;

    for (label, selected) in [(t("From master"), a_index), (t("To master"), b_index)] {
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                Vec2::new(82.0, 20.0),
                egui::Label::new(
                    egui::RichText::new(label)
                        .font(theme::font(theme::type_scale::MICRO))
                        .color(ink::faint()),
                ),
            );
            for (index, master) in font.masters.iter().enumerate() {
                let response = widgets::chip(ui, &master.name, selected == index);
                let side = if label == t("From master") { "a" } else { "b" };
                crate::ui::hits::record(
                    ui,
                    format!("fontinfo.interpolate.{side}.{index}"),
                    response.rect,
                );
                if response.clicked() {
                    if side == "a" {
                        interpolation.a = master.id;
                    } else {
                        interpolation.b = master.id;
                    }
                    interpolation.error = None;
                }
            }
        });
        ui.add_space(theme::space::XXS);
    }

    ui.add_space(theme::space::SM);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Position"));
            let response = widgets::slider(ui, egui::Slider::new(&mut interpolation.t, 0.0..=100.0).suffix("%"));
            crate::ui::hits::record(ui, "fontinfo.interpolate.position", response.rect);
            if response.changed() {
                interpolation.error = None;
            }
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Master name"));
            let response = widgets::text_input_with_id(
                ui,
                &mut interpolation.name,
                t("Interpolated"),
                190.0,
                Id::new("fontinfo-interpolate-name"),
            );
            crate::ui::hits::record(ui, "fontinfo.interpolate.name", response.rect);
        });
    });

    ui.add_space(theme::space::MD);
    widgets::section_label_icon(ui, Icon::Eye, t("Preview"));
    let compatible = |rune: &crate::model::Rune| {
        rune.master_layer(a_index)
            .is_some_and(|layer| !layer.shapes.is_empty())
            && rune
                .master_layer(b_index)
                .is_some_and(|layer| !layer.shapes.is_empty())
    };
    // Prefer a real letter over the first drawable rune (often a period or
    // another simple mark) so the preview reads like type.
    let preview_rune = font
        .runes
        .iter()
        .find(|rune| rune.name == "A" && compatible(rune))
        .or_else(|| {
            font.runes
                .iter()
                .find(|rune| rune.category == crate::model::Category::Letter && compatible(rune))
        })
        .or_else(|| font.runes.iter().find(|rune| compatible(rune)));
    let mut preview_error = None;
    if let Some(rune) = preview_rune {
        ui.label(
            egui::RichText::new(format!(
                "{} · {}%",
                rune.name,
                interpolation.t.round() as i32
            ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        match font.interpolate_layer_for_rune(a_index, b_index, rune, interpolation.t / 100.0) {
            Ok(layer) => interpolation_preview_card(ui, font, &layer, a_index),
            Err(error) => preview_error = Some(error),
        }
    } else {
        ui.label(
            egui::RichText::new(t("No compatible rune to preview."))
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::faint()),
        );
    }

    if let Some(error) = interpolation.error.as_ref().or(preview_error.as_ref()) {
        ui.add_space(theme::space::XS);
        ui.label(
            egui::RichText::new(error)
                .font(theme::font(theme::type_scale::CAPTION))
                .color(ink::node_corner()),
        );
    }

    ui.add_space(theme::space::MD);
    let create = widgets::button(
        ui,
        t("Create interpolated master"),
        widgets::ButtonKind::Primary,
    );
    crate::ui::hits::record(ui, "fontinfo.interpolate.create", create.rect);
    if create.clicked() {
        match font.interpolate_master(
            a_index,
            b_index,
            interpolation.t / 100.0,
            &interpolation.name,
        ) {
            Ok(index) => {
                interpolation.error = None;
                *selected_master = index;
                *tab = 1;
            }
            Err(error) => interpolation.error = Some(error),
        }
    }
}

fn interpolation_preview_card(
    ui: &mut Ui,
    font: &Font,
    layer: &crate::model::Layer,
    master: usize,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 132.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Radius::LG, surface::panel_raised());
    let inner = rect.shrink(12.0);
    let contours = crate::render::layer_contours(font, layer, master);
    if contours.is_empty() {
        let baseline = inner.bottom() - 24.0;
        ui.painter().line_segment(
            [
                Pos2::new(inner.left(), baseline),
                Pos2::new(inner.right(), baseline),
            ],
            Stroke::new(1.0_f32, surface::border_soft()),
        );
        ui.painter().text(
            inner.center(),
            Align2::CENTER_CENTER,
            t("empty"),
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
        return;
    }

    let mut min = crate::model::P::new(f64::MAX, f64::MAX);
    let mut max = crate::model::P::new(f64::MIN, f64::MIN);
    for contour in &contours {
        for point in &contour.points {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
    }
    min.x = min.x.min(0.0);
    min.y = min.y.min(0.0);
    max.x = max.x.max(layer.width);
    max.y = max.y.max(1.0);
    let glyph_w = (max.x - min.x).max(1.0) as f32;
    let glyph_h = (max.y - min.y).max(1.0) as f32;
    let scale = ((inner.width() - 28.0) / glyph_w)
        .min((inner.height() - 28.0) / glyph_h)
        .clamp(0.01, 4.0);
    let origin = Pos2::new(
        inner.center().x - (min.x + max.x) as f32 * 0.5 * scale,
        inner.center().y + (min.y + max.y) as f32 * 0.5 * scale,
    );
    let view = crate::render::ViewTransform::new(origin, scale);
    let baseline = view.to_screen(crate::model::P::new(0.0, 0.0)).y;
    if baseline > inner.top() && baseline < inner.bottom() {
        ui.painter().line_segment(
            [
                Pos2::new(inner.left(), baseline),
                Pos2::new(inner.right(), baseline),
            ],
            Stroke::new(1.0_f32, surface::border_soft()),
        );
    }
    let contours = crate::render::view_contours(font, layer, master, &view, rect);
    crate::render::draw_outlines(ui.painter(), &view, &contours, ink::text_strong(), None);
}

fn variable_tab(ui: &mut Ui, font: &mut Font) {
    widgets::heading(ui, t("Variable font"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t(
            "Define the design space and named instances, then export a variable font from File → Export as OpenType.",
        ))
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::muted()),
    );
    ui.add_space(theme::space::MD);

    ScrollArea::vertical()
        .max_height(470.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            widgets::section_label_icon(ui, Icon::Interpolate, t("Axes"));
            ui.label(
                egui::RichText::new(t("Weight and width follow the master metrics."))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                let weight = widgets::checkbox(ui, &mut font.axes.weight, t("Weight axis"));
                crate::ui::hits::record(ui, "fontinfo.variable.axis.weight", weight.rect);
                ui.add_space(theme::space::LG);
                let width = widgets::checkbox(ui, &mut font.axes.width, t("Width axis"));
                crate::ui::hits::record(ui, "fontinfo.variable.axis.width", width.rect);
            });
            ui.add_space(theme::space::MD);

            let axis_tags: Vec<String> = font
                .axes
                .custom
                .iter()
                .map(|axis| axis.tag.clone())
                .collect();
            let duplicate_tags: Vec<bool> = axis_tags
                .iter()
                .enumerate()
                .map(|(index, tag)| {
                    axis_tags
                        .iter()
                        .enumerate()
                        .any(|(other, candidate)| other != index && candidate == tag)
                })
                .collect();
            let mut remove_axis = None;
            for (index, axis) in font.axes.custom.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Tag"));
                            let tag = widgets::text_input_with_id(
                                ui,
                                &mut axis.tag,
                                "opsz",
                                54.0,
                                Id::new(("fontinfo-variable-axis-tag", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.axis.tag.{index}"),
                                tag.rect,
                            );
                            widgets::field_label(ui, t("Name"));
                            let name = widgets::text_input_with_id(
                                ui,
                                &mut axis.name,
                                t("Custom axis"),
                                150.0,
                                Id::new(("fontinfo-variable-axis-name", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.axis.name.{index}"),
                                name.rect,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = widgets::icon_button(
                                    ui,
                                    Icon::Trash,
                                    24.0,
                                    t("Remove axis"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.axis.remove.{index}"),
                                    remove.rect,
                                );
                                if remove.clicked() {
                                    remove_axis = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Min"));
                            let min = widgets::number_input(ui, &mut axis.min, "", 64.0);
                            widgets::field_label(ui, t("Default"));
                            let default = widgets::number_input(ui, &mut axis.default, "", 64.0);
                            widgets::field_label(ui, t("Max"));
                            let max = widgets::number_input(ui, &mut axis.max, "", 64.0);
                            if min.changed() || default.changed() || max.changed() {
                                axis.normalize_range();
                            }
                        });
                        if !axis.is_valid()
                            || duplicate_tags.get(index).copied().unwrap_or(false)
                        {
                            ui.add_space(theme::space::XXS);
                            ui.label(
                                egui::RichText::new(t(
                                    "Use a unique 1–4 character tag and a valid min/default/max range.",
                                ))
                                .font(theme::font(theme::type_scale::MICRO))
                                .color(ink::node_corner()),
                            );
                        }
                    });
                ui.add_space(theme::space::SM);
            }
            if let Some(index) = remove_axis {
                font.remove_custom_axis(index);
            }
            let add_axis = widgets::button(ui, t("Add axis"), widgets::ButtonKind::Secondary);
            crate::ui::hits::record(ui, "fontinfo.variable.axis.add", add_axis.rect);
            if add_axis.clicked() {
                font.add_custom_axis();
            }

            ui.add_space(theme::space::LG);
            widgets::section_label_icon(ui, Icon::Tag, t("Named instances"));
            ui.label(
                egui::RichText::new(t("Instances are part of the variable font design space."))
                    .font(theme::font(theme::type_scale::MICRO))
                    .color(ink::faint()),
            );
            ui.add_space(theme::space::XS);

            let axis_specs: Vec<(String, f64, f64, f64)> = font
                .axes
                .custom
                .iter()
                .map(|axis| (axis.name.clone(), axis.min, axis.max, axis.default))
                .collect();
            let weight_axis = font.axes.weight;
            let width_axis = font.axes.width;
            let mut remove_instance = None;
            let mut duplicate_instance = None;
            for (index, instance) in font.instances.iter_mut().enumerate() {
                while instance.axes.len() < axis_specs.len() {
                    let axis_index = instance.axes.len();
                    instance.axes.push(axis_specs[axis_index].3);
                }
                instance.axes.truncate(axis_specs.len());
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Name"));
                            let name = widgets::text_input_with_id(
                                ui,
                                &mut instance.name,
                                t("Instance"),
                                160.0,
                                Id::new(("fontinfo-variable-instance-name", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.instance.name.{index}"),
                                name.rect,
                            );
                            let active =
                                widgets::checkbox(ui, &mut instance.active, t("Active"));
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.variable.instance.active.{index}"),
                                active.rect,
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = widgets::icon_button(
                                    ui,
                                    Icon::Trash,
                                    24.0,
                                    t("Remove instance"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.instance.remove.{index}"),
                                    remove.rect,
                                );
                                if remove.clicked() {
                                    remove_instance = Some(index);
                                }
                                let duplicate = widgets::icon_button(
                                    ui,
                                    Icon::Duplicate,
                                    24.0,
                                    t("Duplicate instance"),
                                );
                                crate::ui::hits::record(
                                    ui,
                                    format!("fontinfo.variable.instance.duplicate.{index}"),
                                    duplicate.rect,
                                );
                                if duplicate.clicked() {
                                    duplicate_instance = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            if weight_axis {
                                widgets::field_label(ui, t("Weight"));
                                widgets::number_input(ui, &mut instance.weight, "", 64.0);
                            }
                            if width_axis {
                                widgets::field_label(ui, t("Width"));
                                widgets::number_input(ui, &mut instance.width, "", 64.0);
                            }
                            widgets::checkbox(ui, &mut instance.is_bold, t("Bold"));
                            widgets::checkbox(ui, &mut instance.is_italic, t("Italic"));
                        });
                        if !axis_specs.is_empty() {
                            ui.add_space(theme::space::XS);
                            ui.horizontal_wrapped(|ui| {
                                for (axis_index, (name, min, max, _)) in
                                    axis_specs.iter().enumerate()
                                {
                                    widgets::field_label(ui, name);
                                    let response = widgets::number_input(
                                        ui,
                                        &mut instance.axes[axis_index],
                                        "",
                                        64.0,
                                    );
                                    if response.changed() {
                                        instance.axes[axis_index] =
                                            instance.axes[axis_index].clamp(*min, *max);
                                    }
                                }
                            });
                        }
                        ui.add_space(theme::space::XS);
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Linked style"));
                            widgets::text_input_with_id(
                                ui,
                                &mut instance.link_style,
                                t("None"),
                                130.0,
                                Id::new(("fontinfo-variable-instance-link", index)),
                            );
                        });
                    });
                ui.add_space(theme::space::SM);
            }
            if let Some(index) = duplicate_instance {
                font.duplicate_instance(index);
            }
            if let Some(index) = remove_instance {
                font.remove_instance(index);
            }
            let add_instance = widgets::button(ui, t("Add instance"), widgets::ButtonKind::Secondary);
            crate::ui::hits::record(ui, "fontinfo.variable.instance.add", add_instance.rect);
            if add_instance.clicked() {
                font.add_instance();
            }
        });
}

fn exports_tab(ui: &mut Ui, font: &mut Font) {
    let mut settings = font.export_settings.clone();
    widgets::heading(ui, t("SVG export"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t(
            "These names and the coordinate precision are used by SVG export.",
        ))
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::muted()),
    );
    ui.add_space(theme::space::LG);

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Export family"));
            let response =
                widgets::text_input(ui, &mut settings.family_name, &font.family_name, 240.0);
            crate::ui::hits::record(ui, "fontinfo.export.family", response.rect);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Style name"));
            let response = widgets::text_input(ui, &mut settings.style_name, t("Regular"), 240.0);
            crate::ui::hits::record(ui, "fontinfo.export.style", response.rect);
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Coordinate precision"));
            let mut precision = settings.decimals as f64;
            let response = widgets::number_input(ui, &mut precision, t("digits"), 74.0);
            crate::ui::hits::record(ui, "fontinfo.export.decimals", response.rect);
            if response.changed() {
                settings.decimals = precision.round().clamp(0.0, 4.0) as u32;
            }
            ui.add_space(theme::space::MD);
            let response = widgets::checkbox(
                ui,
                &mut settings.include_metadata,
                t("Include designer, copyright and license in SVG metadata"),
            );
            crate::ui::hits::record(ui, "fontinfo.export.metadata", response.rect);
        });
    });

    ui.add_space(theme::space::XL);
    widgets::section_label_icon(ui, Icon::Eye, t("Preview"));
    let family = settings.family(font).to_string();
    let style = settings.style().to_string();
    let precision = settings.precision();
    ui.label(
        egui::RichText::new(format!(
            "{family} · {style} · {precision} {}",
            if precision == 1 {
                t("decimal")
            } else {
                t("decimals")
            }
        ))
        .font(theme::font(theme::type_scale::SMALL))
        .color(ink::text()),
    );
    ui.label(
        egui::RichText::new(if settings.include_metadata {
            t("Metadata is included in exported SVG files.")
        } else {
            t("Metadata is omitted from exported SVG files.")
        })
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::faint()),
    );

    if settings != font.export_settings {
        font.export_settings = settings;
    }
}

fn features_tab(ui: &mut Ui, font: &mut Font) {
    ui.label(
        egui::RichText::new(t("OpenType feature code is stored with the project."))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::SM);
    let mut remove = None;
    ScrollArea::vertical()
        .max_height(300.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if font.features.is_empty() {
                ui.label(
                    egui::RichText::new(t(
                        "No features yet. Add one to start writing feature code.",
                    ))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                ui.add_space(theme::space::SM);
            }
            for (index, feature) in font.features.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Tag"));
                            let tag = widgets::text_input_with_id(
                                ui,
                                &mut feature.tag,
                                "liga",
                                64.0,
                                Id::new(("fontinfo-feature-tag", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.feature.{index}.tag"),
                                tag.rect,
                            );
                            if !feature.is_valid_tag() {
                                ui.label(
                                    egui::RichText::new(t("Use 1–4 letters or digits."))
                                        .font(theme::font(theme::type_scale::MICRO))
                                        .color(ink::node_corner()),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::icon_button(ui, Icon::Close, 24.0, t("Remove feature"))
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::SM);
                        let code = ui.add(
                            egui::TextEdit::multiline(&mut feature.code)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .font(theme::font_mono(theme::type_scale::CAPTION))
                                .hint_text(t("sub f i by fi;"))
                                .margin(Vec2::new(8.0, 6.0)),
                        );
                        crate::ui::hits::record(
                            ui,
                            format!("fontinfo.feature.{index}.code"),
                            code.rect,
                        );
                    });
                ui.add_space(theme::space::SM);
            }
        });
    if let Some(index) = remove {
        font.features.remove(index);
    }
    ui.add_space(theme::space::SM);
    let add = widgets::button(ui, t("Add feature"), widgets::ButtonKind::Secondary);
    crate::ui::hits::record(ui, "fontinfo.feature.add", add.rect);
    if add.clicked() {
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: String::new(),
        });
    }
    ui.add_space(theme::space::SM);
    match crate::opentype::feature_report(font) {
        Ok(report) => {
            if report.features > 0 {
                caption(
                    ui,
                    &tr!(
                        "The code is valid: {} single substitutions, {} ligatures ({}).",
                        report.single_substitutions,
                        report.ligatures,
                        report.tags.join(", ")
                    ),
                    ink::accent_deep(),
                );
            }
            if !report.automatic.is_empty() {
                caption(
                    ui,
                    &tr!("Added automatically: {}", report.automatic.join(", ")),
                    ink::muted(),
                );
                automatic_features(ui, font);
            } else if report.features == 0 {
                caption(
                    ui,
                    t("Runes named like f_i or a.ss01, kerning and anchors become features by themselves."),
                    ink::muted(),
                );
            }
        }
        Err(error) => caption(ui, &error, ink::node_corner()),
    }
}

/// The generated code, which can be taken over to edit it.
fn automatic_features(ui: &mut Ui, font: &mut Font) {
    egui::CollapsingHeader::new(t("Show the generated code"))
        .id_salt("fontinfo-automatic-features")
        .show(ui, |ui| {
            let generated = crate::opentype::automatic_code(font);
            if generated.is_empty() {
                caption(ui, t("Kerning and anchors are written directly, without code."), ink::faint());
            }
            for (tag, code) in generated {
                if font.features.iter().any(|feature| feature.tag.trim() == tag) {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&tag)
                            .font(theme::font_mono(theme::type_scale::CAPTION))
                            .color(ink::text()),
                    );
                    let edit = widgets::button(ui, t("Edit"), widgets::ButtonKind::Ghost);
                    crate::ui::hits::record(ui, format!("fontinfo.automatic.{tag}"), edit.rect);
                    if edit.clicked() {
                        font.features.push(FontFeature {
                            tag: tag.clone(),
                            code: code.clone(),
                        });
                    }
                });
                ui.label(
                    egui::RichText::new(code)
                        .font(theme::font_mono(theme::type_scale::MICRO))
                        .color(ink::muted()),
                );
            }
        });
}

/// Contents of the export window. Returns `true` to export and `false` to
/// cancel.
fn export_dialog(
    ui: &mut Ui,
    doc: &crate::document::Document,
    request: &mut Request,
    lite: bool,
) -> Option<bool> {
    let font = &doc.font;
    let masters = font.masters.len();
    let variable_available = !lite && font.has_variable_axes() && masters > 1;
    let family_available = !lite && masters + font.instances.len() > 1;
    if lite {
        request.scope = Scope::Master(doc.active_master);
        request.flavour = Flavour::Cff;
    }
    match request.scope {
        Scope::Variable if !variable_available => request.scope = Scope::Master(doc.active_master),
        Scope::Family if !family_available => request.scope = Scope::Master(doc.active_master),
        Scope::Master(index) => request.scope = Scope::Master(index.min(masters.saturating_sub(1))),
        Scope::Instance(index) if index >= font.instances.len() => {
            request.scope = Scope::Master(doc.active_master);
        }
        _ => {}
    }

    let (title, description) = match request.scope {
        Scope::Variable => (
            t("Variable TrueType"),
            t("The design space, its axes and named instances."),
        ),
        Scope::Family => (t("Font family"), t("One file for every style, saved to a folder.")),
        _ => (t("Static font"), t("Outlines, metrics and names of one style.")),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::LG;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
        ui.painter().rect_filled(rect, Radius::MD, ink::accent_soft());
        icons::paint(ui.painter(), rect, Icon::Export, ink::accent_deep(), 1.7);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(theme::font(theme::type_scale::LARGE))
                    .color(ink::text_strong()),
            );
            caption(ui, description, ink::muted());
        });
    });
    ui.add_space(theme::space::LG);

    if variable_available || family_available {
        ui.horizontal(|ui| {
            let single = matches!(request.scope, Scope::Master(_) | Scope::Instance(_));
            if variable_available
                && option(ui, t("Design space"), request.scope == Scope::Variable, "export.mode.variable")
            {
                request.scope = Scope::Variable;
                request.flavour = Flavour::TrueType;
            }
            if option(ui, t("Single style"), single, "export.mode.static") && !single {
                request.scope = Scope::Master(doc.active_master);
            }
            if family_available
                && option(ui, t("Whole family"), request.scope == Scope::Family, "export.mode.family")
            {
                request.scope = Scope::Family;
            }
        });
        ui.add_space(theme::space::LG);
    }

    widgets::section_label_icon(ui, Icon::FontFile, t("Outline format"));
    ui.horizontal(|ui| {
        if !lite
            && option(ui, t("TrueType"), request.flavour == Flavour::TrueType, "export.format.ttf")
        {
            request.flavour = Flavour::TrueType;
        }
        if option(ui, t("OpenType CFF"), request.flavour == Flavour::Cff, "export.format.cff") {
            request.flavour = Flavour::Cff;
            // Variable fonts are always TrueType.
            if request.scope == Scope::Variable {
                request.scope = Scope::Master(doc.active_master);
            }
        }
        caption(
            ui,
            match request.flavour {
                Flavour::TrueType => t("Quadratic TrueType outlines."),
                Flavour::Cff => t("The original cubic curves."),
            },
            ink::faint(),
        );
    });
    ui.add_space(theme::space::MD);

    widgets::section_label_icon(ui, Icon::Export, t("File type"));
    ui.horizontal(|ui| {
        for container in Container::ALL {
            let (label, hit) = match container {
                Container::Desktop => (request.flavour.extension().to_uppercase(), "desktop"),
                Container::Woff2 => ("WOFF2".to_string(), "woff2"),
                Container::Woff => ("WOFF".to_string(), "woff"),
            };
            let active = request.container == container;
            if option(ui, &label, active, &format!("export.container.{hit}")) {
                request.container = container;
            }
        }
        caption(
            ui,
            match request.container {
                Container::Desktop => t("For installing and for other programs."),
                Container::Woff2 => t("Compressed for websites."),
                Container::Woff => t("For very old browsers."),
            },
            ink::faint(),
        );
    });
    ui.add_space(theme::space::MD);

    if matches!(request.scope, Scope::Master(_) | Scope::Instance(_)) && !lite {
        widgets::section_label_icon(ui, Icon::Master, t("Style"));
        let label = |scope: Scope| match scope {
            Scope::Instance(index) => {
                format!("{} · {:.0}", font.instances[index].name, font.instances[index].weight)
            }
            Scope::Master(index) => {
                let master = font.master_at(index);
                format!("{} · {:.0}", master.name, master.weight)
            }
            _ => String::new(),
        };
        let combo = egui::ComboBox::from_id_salt("export-master")
            .selected_text(label(request.scope))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                caption(ui, t("Masters"), ink::faint());
                for index in 0..masters {
                    let scope = Scope::Master(index);
                    ui.selectable_value(&mut request.scope, scope, label(scope));
                }
                if !font.instances.is_empty() {
                    caption(ui, t("Instances"), ink::faint());
                }
                for index in 0..font.instances.len() {
                    let scope = Scope::Instance(index);
                    ui.selectable_value(&mut request.scope, scope, label(scope));
                }
            });
        crate::ui::hits::record(ui, "export.master", combo.response.rect);
        ui.add_space(theme::space::MD);
    }

    egui::Frame::new()
        .fill(surface::panel())
        .stroke(Stroke::new(1.0_f32, surface::border_soft()))
        .corner_radius(Radius::MD)
        .inner_margin(Margin::same(theme::space::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let files = request.file_count(font);
            let name = match request.scope {
                Scope::Family => tr!("{} files", files),
                _ => format!("{}.{}", request.stem(font), request.extension()),
            };
            ui.label(
                egui::RichText::new(name)
                    .font(theme::font_mono(theme::type_scale::CAPTION))
                    .color(ink::text()),
            );
            if request.scope == Scope::Variable {
                export_axes(ui, font);
            }
            caption(
                ui,
                &tr!(
                    "{} glyphs · {} units per em",
                    font.runes.iter().filter(|rune| rune.export).count() + 1,
                    font.units_per_em.round() as i64
                ),
                ink::faint(),
            );
        });
    ui.add_space(theme::space::MD);
    ui.label(
        egui::RichText::new(if request.scope == Scope::Variable {
            t("Intermediate and alternate layers, anchors and kerning are included. The masters have to be compatible.")
        } else {
            t("Masks are resolved. Features, kerning, anchors, hints and color layers are included.")
        })
        .font(theme::font(theme::type_scale::MICRO))
        .color(ink::faint()),
    );
    ui.add_space(theme::space::XL);
    widgets::hairline(ui);
    ui.add_space(theme::space::SM);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let label = match request.scope {
            Scope::Family => t("Export family…").to_string(),
            Scope::Variable => t("Export variable font…").to_string(),
            _ => tr!("Export {}…", request.extension().to_uppercase()),
        };
        let button = widgets::button(ui, &label, widgets::ButtonKind::Primary);
        crate::ui::hits::record(ui, "export.ttf", button.rect);
        let cancel = widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary);
        if button.clicked() {
            Some(true)
        } else if cancel.clicked() {
            Some(false)
        } else {
            None
        }
    })
    .inner
}

/// The axes with the range they will have in the exported font.
fn export_axes(ui: &mut Ui, font: &Font) {
    match font.design_space() {
        Ok(space) => {
            for axis in &space.axes {
                caption(
                    ui,
                    &tr!(
                        "{} · {} to {}, default {}",
                        axis.tag_text(),
                        widgets::format_number(axis.min),
                        widgets::format_number(axis.max),
                        widgets::format_number(axis.default)
                    ),
                    ink::muted(),
                );
            }
        }
        Err(error) => caption(ui, &error, ink::node_corner()),
    }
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

fn parameters_tab(ui: &mut Ui, font: &mut Font) {
    ui.label(
        egui::RichText::new(t(
            "Parameters override calculated values in exported fonts: vendorID, fsType, panose, weightClass, widthClass, typoAscender, typoDescender, typoLineGap, hheaAscender, hheaDescender, hheaLineGap, winAscent, winDescent, underlinePosition, underlineThickness, strikeoutPosition, strikeoutSize, postscriptFontName, trademark, manufacturer, vendorURL, licenseURL, description, sampleText.",
        ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::SM);
    let mut remove = None;
    ScrollArea::vertical()
        .max_height(300.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if font.custom_parameters.is_empty() {
                ui.label(
                    egui::RichText::new(t("No custom parameters yet."))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
                ui.add_space(theme::space::SM);
            }
            for (index, parameter) in font.custom_parameters.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    widgets::field_label(ui, t("Name"));
                    let name = widgets::text_input_with_id(
                        ui,
                        &mut parameter.name,
                        t("Parameter"),
                        150.0,
                        Id::new(("fontinfo-parameter-name", index)),
                    );
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.parameter.{index}.name"),
                        name.rect,
                    );
                    widgets::field_label(ui, t("Value"));
                    let value = widgets::text_input_with_id(
                        ui,
                        &mut parameter.value,
                        t("Value"),
                        180.0,
                        Id::new(("fontinfo-parameter-value", index)),
                    );
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.parameter.{index}.value"),
                        value.rect,
                    );
                    if widgets::icon_button(ui, Icon::Close, 24.0, t("Remove parameter")).clicked()
                    {
                        remove = Some(index);
                    }
                });
                ui.add_space(theme::space::XS);
            }
        });
    if let Some(index) = remove {
        font.custom_parameters.remove(index);
    }
    ui.add_space(theme::space::SM);
    let add = widgets::button(ui, t("Add parameter"), widgets::ButtonKind::Secondary);
    crate::ui::hits::record(ui, "fontinfo.parameter.add", add.rect);
    if add.clicked() {
        font.custom_parameters.push(CustomParameter {
            name: String::new(),
            value: String::new(),
        });
    }
}

fn notes_tab(ui: &mut Ui, font: &mut Font) {
    let response = ui.add(
        egui::TextEdit::multiline(&mut font.note)
            .desired_rows(12)
            .desired_width(f32::INFINITY)
            .font(theme::font(theme::type_scale::LABEL))
            .hint_text(t("Notes are stored in the document and never exported.")),
    );
    crate::ui::hits::record(ui, "fontinfo.notes", response.rect);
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
mod tests {
    use eframe::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, Vec2};

    use crate::app::{Modal, RunesApp};
    use crate::store::Preferences;
    use crate::ui::hits;

    struct Driver {
        ctx: egui::Context,
        app: RunesApp,
        time: f64,
    }

    impl Driver {
        fn new() -> Self {
            let ctx = egui::Context::default();
            let app = RunesApp::headless(&ctx, Preferences::default());
            let mut driver = Self { ctx, app, time: 1.0 };
            driver.frame(Vec::new());
            driver
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.02;
            let mut input = RawInput::default();
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0)));
            input.time = Some(self.time);
            input.focused = true;
            input.events = events;
            let ctx = self.ctx.clone();
            let app = &mut self.app;
            let _ = ctx.run(input, |ctx| app.ui(ctx));
        }

        /// Clicks a recorded widget once, as a user would, and lets the
        /// dialog settle for a few frames.
        fn click(&mut self, name: &str) {
            for _ in 0..10 {
                self.frame(Vec::new());
            }
            let pos = hits::get(name)
                .unwrap_or_else(|| panic!("no widget named {name:?}; available: {:?}", hits::keys()))
                .center();
            self.time += 0.5;
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }]);
            }
            for _ in 0..10 {
                self.frame(Vec::new());
            }
        }
    }

    #[test]
    fn about_closes_with_one_click_on_close() {
        let mut driver = Driver::new();
        for _ in 0..2 {
            driver.click(crate::i18n::t("About Runes"));
            assert!(matches!(driver.app.modal, Modal::About));
            assert!(
                hits::get("about.close").is_some(),
                "the dialog shows its whole content, not a collapsed title bar"
            );
            driver.click("about.close");
            assert!(
                matches!(driver.app.modal, Modal::None),
                "one click on Close closes About"
            );
            assert!(hits::get("about.close").is_none());
        }
    }
}
