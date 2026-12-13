//! Application state and the frame loop. Menus, actions, files and
//! screenshot scenes live in the submodules.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Vec2};
use eframe::CreationContext;

use crate::boolean::BooleanOp;
use crate::clipboard::Clip;
use crate::demo;
use crate::document::{Document, FileError, SelectionSnapshot, StepName};
use crate::fileio::sanitize_file_name;
use crate::fontexport::{Request, Scope};
use crate::glyphsets;
use crate::i18n::{t, tn};
use crate::icons::Icon;
use crate::model::Font;
use crate::opentype::Flavour;
use crate::store::{Preferences, WorkspaceMode};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui;

mod actions;
mod editing;
mod files;
mod menu;
mod screenshot;

pub(crate) use menu::{menu_begin, menu_icon_item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Start,
    Font,
    Edit,
    Kerning,
    Ligatures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pen,
    Pencil,
    Rectangle,
    Ellipse,
    /// Rounds corners by dragging on a corner node.
    Corner,
    /// Hangs a serif on the node that is clicked, or takes it off again.
    Serif,
    Zoom,
    Hand,
    Measure,
    Rotate,
    Scale,
    Anchor,
    Guides,
    /// Sets and clears squares on the font's grid, for pixel fonts.
    Pixel,
}

impl Tool {
    /// Every tool, in toolbar order.
    pub const ALL: [Tool; 15] = [
        Tool::Select,
        Tool::Pen,
        Tool::Pencil,
        Tool::Pixel,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Corner,
        Tool::Serif,
        Tool::Rotate,
        Tool::Scale,
        Tool::Anchor,
        Tool::Measure,
        Tool::Guides,
        Tool::Zoom,
        Tool::Hand,
    ];

    /// The toolbar's buttons. Each button holds one group and shows the
    /// member that was used last; a secondary click offers the others, so an
    /// alternative is never a tool that already has its own button.
    pub const GROUPS: &'static [&'static [Tool]] = &[
        &[Tool::Select],
        &[Tool::Pen, Tool::Pencil, Tool::Pixel],
        &[Tool::Rectangle, Tool::Ellipse],
        &[Tool::Corner, Tool::Serif],
        &[Tool::Rotate, Tool::Scale],
        &[Tool::Anchor],
        &[Tool::Measure, Tool::Guides],
        &[Tool::Zoom, Tool::Hand],
    ];

    /// Index of the toolbar group that holds the tool.
    pub fn group(self) -> usize {
        Tool::GROUPS
            .iter()
            .position(|group| group.contains(&self))
            .expect("every tool belongs to a toolbar group")
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => t("Select"),
            Tool::Pen => t("Pen"),
            Tool::Pencil => t("Pencil"),
            Tool::Rectangle => t("Rectangle"),
            Tool::Ellipse => t("Ellipse"),
            Tool::Corner => t("Round Corners"),
            Tool::Serif => t("Serif"),
            Tool::Zoom => t("Zoom"),
            Tool::Hand => t("Hand"),
            Tool::Measure => t("Measure"),
            Tool::Rotate => t("Rotate"),
            Tool::Scale => t("Scale"),
            Tool::Anchor => t("Anchor"),
            Tool::Guides => t("Guides"),
            Tool::Pixel => t("Pixel"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Cursor,
            Tool::Pen => Icon::Pen,
            Tool::Pencil => Icon::Pencil,
            Tool::Rectangle => Icon::Square,
            Tool::Ellipse => Icon::Circle,
            Tool::Corner => Icon::RoundCorner,
            Tool::Serif => Icon::Text,
            Tool::Zoom => Icon::Zoom,
            Tool::Hand => Icon::Hand,
            Tool::Measure => Icon::Ruler,
            Tool::Rotate => Icon::Rotate,
            Tool::Scale => Icon::Scale,
            Tool::Anchor => Icon::Anchor,
            Tool::Guides => Icon::Guides,
            Tool::Pixel => Icon::Pixel,
        }
    }
}

#[derive(Default)]
pub struct FontViewState {
    pub search: String,
    pub category: Option<crate::model::Category>,
    pub sub_category: Option<String>,
    pub script: Option<String>,
    pub status: Option<ui::fontview::Status>,
    pub tag: Option<String>,
    pub selected: Vec<u64>,
    pub grid_mode: usize,
    pub zoom: f32,
    pub show_empty_cells: bool,
    pub scroll_to: Option<u64>,
    /// Sidebar outline keys that are currently open (categories and scripts).
    pub expanded: Vec<String>,
}

impl FontViewState {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            show_empty_cells: true,
            ..Default::default()
        }
    }

    /// Removes every filter, so that nothing is hidden.
    pub fn show_all(&mut self) {
        self.search.clear();
        self.category = None;
        self.sub_category = None;
        self.script = None;
        self.status = None;
        self.tag = None;
    }

    pub fn selection_set(&self) -> HashSet<u64> {
        self.selected.iter().copied().collect()
    }

    /// Applies a click on a rune. Ctrl toggles it; Shift adds everything
    /// between it and the rune that was clicked before, in the visible order.
    pub fn click(&mut self, id: u64, modifiers: egui::Modifiers, visible: &[u64]) {
        let place = |id: u64| visible.iter().position(|other| *other == id);
        let last = self.selected.last().copied().and_then(place);
        match (place(id), last) {
            (Some(to), Some(from)) if modifiers.shift => {
                let range = &visible[from.min(to)..=from.max(to)];
                // The anchor of the range stays last, so the next Shift-click
                // starts from the same rune.
                self.selected.retain(|other| !range.contains(other));
                self.selected
                    .extend(range.iter().filter(|other| **other != visible[from]));
                self.selected.push(visible[from]);
            }
            _ if modifiers.command && self.selected.contains(&id) => {
                self.selected.retain(|other| *other != id);
            }
            _ if modifiers.command || modifiers.shift => self.selected.push(id),
            _ => self.selected = vec![id],
        }
    }
}

/// The two views of the kerning window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KerningTab {
    Pairs,
    Groups,
}

/// Which edge of a glyph the group view arranges. The left edge is what a
/// glyph shows to the glyph before it, so its group is the one the glyph uses
/// on the right of a pair (`Rune::right_group`), and the other way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupSide {
    Left,
    Right,
}

/// Which glyph of the pair a click in the glyph picker replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairSlot {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct KerningState {
    pub left: Option<u64>,
    pub right: Option<u64>,
    /// Edit the group pair instead of the glyph-pair exception.
    pub group_mode: bool,
    pub selected: Option<usize>,
    pub filter: String,
    /// Persistent edit buffers for the two group fields, keyed by glyph pair.
    pub group_key: Option<(u64, u64)>,
    pub group_left: String,
    pub group_right: String,
    pub tab: KerningTab,
    /// The glyph of the pair a click in the picker replaces.
    pub slot: PairSlot,
    pub pick_search: String,
    pub side: GroupSide,
    /// The shelf shows only glyphs without a group on the current side.
    pub unassigned_only: bool,
    pub shelf_search: String,
    /// Glyph tiles selected in the group view.
    pub picked: Vec<u64>,
    /// Glyphs being dragged in the group view.
    pub dragging: Vec<u64>,
}

impl Default for KerningState {
    fn default() -> Self {
        Self {
            left: None,
            right: None,
            group_mode: false,
            selected: None,
            filter: String::new(),
            group_key: None,
            group_left: String::new(),
            group_right: String::new(),
            tab: KerningTab::Pairs,
            slot: PairSlot::Left,
            pick_search: String::new(),
            side: GroupSide::Left,
            unassigned_only: false,
            shelf_search: String::new(),
            picked: Vec::new(),
            dragging: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct Tab {
    pub rune_id: u64,
    pub layer_id: u64,
    pub zoom: f32,
    pub center: crate::model::P,
    pub selection: Vec<(usize, usize)>,
    /// Index of the selected anchor in the active layer, if any.
    pub anchor: Option<usize>,
    /// Index of the selected measurement guide in the active layer, if any.
    pub guide: Option<usize>,
    pub initialized: bool,
}

pub struct EditorState {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub tool: Tool,
    pub show_metrics: bool,
    pub show_grid: bool,
    pub show_nodes: bool,
    pub show_info: bool,
    pub drag: Option<crate::ui::editview::Drag>,
    pub measure: Option<(crate::model::P, crate::model::P)>,
    pub pencil: Option<Vec<crate::model::P>>,
    pub pen_path: Option<crate::ui::editview::PenPath>,
    /// Whether dragged points catch on nodes, guides and metrics.
    pub snap: bool,
    /// Values of the running drag.
    pub readout: Option<crate::ui::editview::Readout>,
    /// The boolean operation whose button the pointer rests on, with the
    /// pass it was seen in, so the canvas previews its result.
    pub boolean_hover: Option<(BooleanOp, u64)>,
    /// The tool each toolbar group showed last, by group index.
    pub group_tools: Vec<Tool>,
    /// Pixels per em of the raster preview, or `None` while it is off.
    pub pixel_preview: Option<u32>,
    /// Name of the serif the Serif tool hangs on nodes.
    pub serif: Option<String>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            tool: Tool::Select,
            show_metrics: true,
            show_grid: false,
            show_nodes: true,
            show_info: true,
            drag: None,
            measure: None,
            pencil: None,
            pen_path: None,
            snap: true,
            readout: None,
            boolean_hover: None,
            group_tools: Tool::GROUPS.iter().map(|group| group[0]).collect(),
            pixel_preview: None,
            serif: None,
        }
    }
}

impl EditorState {
    /// The serif that is attached next: the chosen one while it exists,
    /// otherwise the first of the font.
    pub fn active_serif(&self, font: &crate::model::Font) -> Option<String> {
        let names = font.serif_names();
        let chosen = self.serif.as_ref().filter(|name| names.contains(name));
        chosen.or(names.first()).cloned()
    }

    /// Notes that the pointer rests on the button of `op`.
    pub fn hover_boolean(&mut self, op: BooleanOp, ctx: &egui::Context) {
        self.boolean_hover = Some((op, ctx.cumulative_pass_nr()));
    }

    /// The boolean operation to preview on the canvas: one whose button was
    /// hovered in this pass or the one before, whichever panel came first.
    pub fn boolean_preview(&self, ctx: &egui::Context) -> Option<BooleanOp> {
        self.boolean_hover
            .filter(|(_, pass)| pass + 1 >= ctx.cumulative_pass_nr())
            .map(|(op, _)| op)
    }

    pub fn current(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn current_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    /// Switches the tool. Anchors and guides stay selected only for tools that
    /// work on them, so Delete never removes something unexpected.
    /// The tool a toolbar group's button shows: the active tool when it
    /// belongs to the group, otherwise the member that was used last.
    pub fn group_tool(&self, group: usize) -> Tool {
        let members = Tool::GROUPS[group];
        if members.contains(&self.tool) {
            return self.tool;
        }
        self.group_tools
            .get(group)
            .copied()
            .filter(|tool| members.contains(tool))
            .unwrap_or(members[0])
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        let group = tool.group();
        if self.group_tools.len() < Tool::GROUPS.len() {
            self.group_tools = Tool::GROUPS.iter().map(|group| group[0]).collect();
        }
        self.group_tools[group] = tool;
        self.pen_path = None;
        if let Some(tab) = self.current_mut() {
            if tool != Tool::Anchor {
                tab.anchor = None;
            }
            if tool != Tool::Guides {
                tab.guide = None;
            }
        }
    }

    /// Shows the rune in the active master, in its own tab.
    pub fn open_rune(&mut self, doc: &Document, rune_id: u64) {
        let Some(layer_id) = doc.active_layer_id(rune_id) else {
            return;
        };
        if let Some(index) = self.tabs.iter().position(|t| t.rune_id == rune_id) {
            self.active = index;
            let tab = &mut self.tabs[index];
            let master = doc.layer(rune_id, tab.layer_id).map(|layer| layer.master);
            if master != Some(doc.active_master) {
                tab.layer_id = layer_id;
                tab.selection.clear();
                tab.anchor = None;
                tab.guide = None;
            }
            return;
        }
        self.tabs.push(Tab {
            rune_id,
            layer_id,
            zoom: 0.0,
            center: crate::model::P::ZERO,
            selection: Vec::new(),
            anchor: None,
            guide: None,
            initialized: false,
        });
        self.active = self.tabs.len() - 1;
        if self.tabs.len() > 12 {
            self.tabs.remove(0);
            self.active = self.active.saturating_sub(1);
        }
    }

    pub fn close_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if self.active > index || self.active >= self.tabs.len() {
                self.active = self.active.saturating_sub(1);
            }
        }
    }
}

pub enum Modal {
    None,
    NewDocument(ui::dialogs::NewDocumentState),
    FontInfo(ui::dialogs::FontInfoState),
    ExportFont(ui::dialogs::ExportFontState),
    OffsetCurve(ui::dialogs::OffsetCurveState),
    RoundCorners(ui::dialogs::RoundCornersState),
    Simplify(ui::dialogs::SimplifyState),
    Slant(ui::dialogs::SlantState),
    Stroke(ui::dialogs::StrokeState),
    Preferences,
    Plugins(crate::plugins::PluginsState),
    Handbook(ui::dialogs::HandbookState),
    Shortcuts,
    About,
    /// Looking for, downloading and installing a newer release.
    Updates,
    UnsavedChanges,
    FileError(FileError),
    /// Work that a window left behind when it ended unexpectedly.
    Recovery(Vec<crate::recovery::Abandoned>),
}

/// A document-changing command that waits until unsaved edits are handled.
#[derive(Clone, Debug)]
pub enum PendingAction {
    Open(PathBuf),
    NewAscii,
    NewFromSets,
    NewSample,
    CloseDocument,
    ImportOpenType,
    ImportUfo,
    ImportGlyphs,
    Quit,
    /// Quit and start this downloaded installer.
    InstallUpdate(PathBuf),
}

#[derive(Clone, Debug)]
pub enum Action {
    NewAscii,
    NewSample,
    NewFromSets,
    OpenDialog,
    OpenPath(PathBuf),
    /// Empties the list of recently opened documents.
    ClearRecent,
    Save,
    SaveAs,
    CloseDocument,
    Quit,
    ExportSvg,
    ExportFont,
    /// Opens the Offset Curve dialog for the active drawing.
    OffsetCurve,
    RoundCorners,
    Simplify,
    Slant,
    Stroke,
    ExportUfo,
    ImportOpenType,
    ImportUfo,
    ImportGlyphs,
    LoadBackgroundImage,
    RemoveBackgroundImage,
    Undo,
    Redo,
    /// Undoes or redoes until this many steps of the history are done.
    JumpInHistory(usize),
    Copy,
    Cut,
    /// Asks for the system clipboard, unless Runes filled it itself.
    Paste,
    PasteText(String),
    /// Copies the selected outlines, or the rune without a selection.
    Duplicate,
    DuplicateRune,
    /// Adds the characters of rune sets to the open document.
    AddSets,
    /// Builds accented letters from their parts.
    BuildComposites,
    ShowProof,
    CheckFont,
    ShowHistory,
    Delete,
    SelectAll,
    Deselect,
    ShowFontView,
    ShowEditView,
    ShowKerning,
    ShowLigatures,
    FontInfo,
    Preferences,
    Plugins,
    Handbook,
    About,
    CheckForUpdates,
    DownloadUpdate,
    InstallUpdate(PathBuf),
    Shortcuts,
    NextTab,
    PrevTab,
    CloseTab,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    ToggleMetrics,
    ToggleGrid,
    ToggleNodes,
    ReverseDirection,
    CorrectDirection,
    TidyPaths,
    ClosePaths,
    AddExtremes {
        force: bool,
    },
    Boolean(BooleanOp),
    RemoveOverlap,
    FitCurve,
    MakeNodeFirst,
    DecomposeComponents,
    CreateComponent,
    AddRune,
    AddBackupLayer,
    AddColorLayer,
    RemoveLayer,
    CenterGlyph,
    SaveWindowPreferences,
}

impl Action {
    /// Name for the history steps of an action whose operation would call
    /// them something less telling. Most operations name their steps alone.
    fn step_name(&self) -> Option<StepName> {
        Some(match self {
            Action::Cut => StepName::new("Cut"),
            Action::Paste | Action::PasteText(_) => StepName::new("Paste"),
            Action::Duplicate | Action::DuplicateRune => StepName::new("Duplicate"),
            Action::Delete => StepName::new("Delete"),
            Action::RemoveBackgroundImage => StepName::new("Remove Background Image"),
            _ => return None,
        })
    }
}

pub struct RunesApp {
    pub prefs: Preferences,
    pub doc: Option<Document>,
    pub mode: Mode,
    pub font_view: FontViewState,
    /// Text typed into a document property that is not committed yet.
    pub text_edit: Option<ui::fields::TextEditBuffer>,
    /// Width, left and right sidebearing for the whole selection.
    pub batch_metrics: [f64; 3],
    pub kerning: KerningState,
    pub ligatures: crate::ui::ligatures::LigatureState,
    pub editor: EditorState,
    pub modal: Modal,
    pub toast: Option<(String, f64)>,
    pub updater: crate::update::Updater,
    pub recent_fonts: HashMap<PathBuf, Option<Font>>,
    pub background_images: crate::background::ImageCache,
    pub actions: Vec<Action>,
    pub show_sidebar: bool,
    pub show_inspector: bool,
    /// Command waiting while a dirty document still needs a save/discard decision.
    pub pending_action: Option<PendingAction>,
    /// Documentation captures scroll the inspector so the selected contours are visible.
    pub screenshot_scroll_inspector: Option<f32>,
    screenshot_path: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_requested: bool,
    screenshot_saved: bool,
    pub forced_quit: bool,
    icon_gallery: bool,
    /// The dialog a help button left for the handbook; it comes back when
    /// the handbook closes.
    pub(crate) handbook_return: Option<Box<Modal>>,
    /// Documentation captures keep one named menu open (RUNES_MENU).
    screenshot_menu: Option<String>,
    pub dialogs: crate::fileio::FileDialogs,
    pub filter_values: ui::shaping::FilterValues,
    pub proof: ui::windows::ProofState,
    pub check: ui::windows::CheckState,
    pub history: ui::windows::HistoryState,
    /// Search text while a component is being added.
    pub component_query: Option<String>,
    /// What was copied last in this window.
    pub clipboard: Option<Clip>,
    /// Copies of unsaved work; tests and captures run without them.
    recovery: Option<crate::recovery::Recovery>,
}

impl RunesApp {
    pub fn workspace_mode(&self) -> WorkspaceMode {
        self.prefs.workspace
    }

    pub fn workspace_lite(&self) -> bool {
        self.prefs.workspace.is_lite()
    }

    /// Switches the visible workspace without changing project data. Lite is a
    /// reduced UI over the same document: hidden masters, layers, features and
    /// hints stay in the file and become available again in Runes.
    pub fn set_workspace(&mut self, workspace: WorkspaceMode) {
        if self.prefs.workspace == workspace {
            return;
        }
        self.prefs.workspace = workspace;
        self.prefs.save();
        if workspace.is_lite() {
            if let Some(doc) = self.doc.as_mut() {
                doc.active_master = 0;
            }
            if let Some(doc) = self.doc.as_ref() {
                for tab in &mut self.editor.tabs {
                    if let Some(rune) = doc.font.runes.iter().find(|r| r.id == tab.rune_id) {
                        if let Some(layer) = rune.master_layer(0) {
                            tab.layer_id = layer.id;
                            tab.selection.clear();
                            tab.anchor = None;
                            tab.guide = None;
                        }
                    }
                }
            }
            self.kerning.group_mode = false;
            self.kerning.tab = KerningTab::Pairs;
            self.kerning.dragging.clear();
            if matches!(self.modal, Modal::Plugins(_)) {
                self.modal = Modal::None;
            }
        }
        self.notify(if workspace.is_lite() {
            t("Switched to Runes Lite")
        } else {
            t("Switched to Runes")
        });
    }

    /// Starts the editor, with a file that was passed on the command line.
    pub fn new(cc: &CreationContext<'_>, file: Option<PathBuf>) -> Self {
        let prefs = Preferences::load();
        theme::install(&cc.egui_ctx);
        let screenshot_path = std::env::var("RUNES_SCREENSHOT").ok().map(PathBuf::from);
        let mut app = Self::build(prefs, screenshot_path);
        if app.screenshot_path.is_some() {
            // Documentation captures ignore local preferences so labels in docs
            // stay consistent: German unless RUNES_LANG asks for en or nl.
            crate::i18n::set_lang(match std::env::var("RUNES_LANG").as_deref() {
                Ok("en") => crate::i18n::Lang::En,
                Ok("nl") => crate::i18n::Lang::Nl,
                _ => crate::i18n::Lang::De,
            });
            // The capture overrides appearance and workspace; none of that
            // may end up in the user's preferences.
            app.prefs.persist = false;
            app.show_sidebar = true;
            app.show_inspector = true;
            app.forced_quit = true;
            app.prefs.appearance = match std::env::var("RUNES_APPEARANCE").as_deref() {
                Ok("dark") => theme::Appearance::Dark,
                _ => theme::Appearance::Light,
            };
            app.prepare_screenshot_scene();
            // `RUNES_VIEW=updates-live` asks GitHub for real; the capture waits
            // for the answer and shows it.
            if std::env::var("RUNES_VIEW").as_deref() == Ok("updates-live") {
                app.updater.check(&cc.egui_ctx, false);
            }
            // Captures at another interface scale (RUNES_ZOOM=1.25 or 1.5),
            // to check sizes and alignment the way scaled displays show them.
            if let Some(zoom) = std::env::var("RUNES_ZOOM")
                .ok()
                .and_then(|zoom| zoom.parse::<f32>().ok())
                .filter(|zoom| (0.5..=3.0).contains(zoom))
            {
                cc.egui_ctx.set_zoom_factor(zoom);
            }
            // Documentation captures can show one status toast (RUNES_TOAST).
            if let Ok(text) = std::env::var("RUNES_TOAST") {
                app.notify(text);
            }
            return app;
        }
        let recovery =
            crate::recovery::Recovery::new(crate::store::app_data_dir().join("recovery"));
        let abandoned = recovery.abandoned();
        app.recovery = Some(recovery);
        if let Some(path) = file {
            app.open_path(path);
        } else if !app.prefs.show_start_window {
            app.new_ascii_document();
        }
        if !abandoned.is_empty() && matches!(app.modal, Modal::None) {
            app.modal = Modal::Recovery(abandoned);
        }
        if app.prefs.check_for_updates {
            app.updater.check(&cc.egui_ctx, true);
        }
        app
    }

    /// Editor state for tests and tools: no preferences are read from disk and
    /// file dialogs are scripted.
    pub fn headless(ctx: &egui::Context, mut prefs: Preferences) -> Self {
        theme::install(ctx);
        prefs.persist = false;
        let mut app = Self::build(prefs, None);
        app.dialogs = crate::fileio::FileDialogs::scripted();
        app
    }

    fn build(prefs: Preferences, screenshot_path: Option<PathBuf>) -> Self {
        crate::i18n::set_lang(prefs.language);
        crate::i18n::set_localized_rune_names(prefs.localized_rune_names);
        let (show_sidebar, show_inspector) = (prefs.show_sidebar, prefs.show_inspector);
        Self {
            prefs,
            doc: None,
            mode: Mode::Start,
            font_view: FontViewState::new(),
            text_edit: None,
            batch_metrics: [500.0, 50.0, 50.0],
            kerning: KerningState::default(),
            ligatures: crate::ui::ligatures::LigatureState::default(),
            editor: EditorState::default(),
            modal: Modal::None,
            toast: None,
            updater: crate::update::Updater::default(),
            recent_fonts: HashMap::new(),
            background_images: crate::background::ImageCache::default(),
            actions: Vec::new(),
            show_sidebar,
            show_inspector,
            pending_action: None,
            screenshot_scroll_inspector: std::env::var("RUNES_SCROLL")
                .ok()
                .and_then(|offset| offset.parse().ok()),
            screenshot_path,
            screenshot_frames: 0,
            screenshot_requested: false,
            screenshot_saved: false,
            forced_quit: false,
            icon_gallery: false,
            handbook_return: None,
            screenshot_menu: std::env::var("RUNES_MENU").ok(),
            dialogs: crate::fileio::FileDialogs::Native,
            filter_values: Default::default(),
            proof: Default::default(),
            check: Default::default(),
            history: Default::default(),
            component_query: None,
            clipboard: None,
            recovery: None,
        }
    }

    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    pub fn document_mut(&mut self) -> Option<&mut Document> {
        self.doc.as_mut()
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), crate::store::now_secs() as f64));
    }

    /// The check at launch only speaks up when there is a newer release.
    fn announce_update(&mut self) {
        if !self.updater.quiet {
            return;
        }
        if let crate::update::Status::Available(release) = self.updater.status() {
            if self.updater.announced != Some(release.version) {
                self.updater.announced = Some(release.version);
                self.notify(tr!(
                    "Runes {} is available: Runes → Check for Updates…",
                    release.version
                ));
            }
        }
    }

    pub fn set_language(&mut self, language: crate::i18n::Lang) {
        self.prefs.language = language;
        crate::i18n::set_lang(language);
        self.prefs.save();
    }

    pub fn selected_or_current_rune_ids(&self) -> Vec<u64> {
        if self.mode == Mode::Edit {
            self.editor
                .current()
                .map(|t| vec![t.rune_id])
                .unwrap_or_default()
        } else {
            self.font_view.selected.clone()
        }
    }

    pub fn open_in_editor(&mut self, rune_id: u64) {
        let Some(doc) = &self.doc else { return };
        self.editor.open_rune(doc, rune_id);
        self.mode = Mode::Edit;
    }

    /// Keeps the kerning window pointed at existing runes and entries after
    /// opening a document or undoing an insertion.
    pub fn ensure_kerning_selection(&mut self) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let runes = &doc.font.runes;
        if runes.is_empty() {
            self.kerning.left = None;
            self.kerning.right = None;
            self.kerning.selected = None;
            return;
        }
        let valid = |id: Option<u64>| {
            id.map(|id| runes.iter().any(|rune| rune.id == id))
                .unwrap_or(false)
        };
        let left_valid = valid(self.kerning.left);
        let right_valid = valid(self.kerning.right);
        let selected_valid = self
            .kerning
            .selected
            .map(|index| index < doc.font.kerning.len())
            .unwrap_or(true);
        let first = runes[0].id;
        let second = runes.get(1).map(|rune| rune.id).unwrap_or(first);
        if !left_valid {
            self.kerning.left = Some(first);
        }
        if !right_valid {
            self.kerning.right = Some(second);
        }
        if !selected_valid {
            self.kerning.selected = None;
        }
    }

    /// Font Info, undo and redo can remove runes, layers and nodes that open
    /// tabs point at. Tabs of missing runes close, the others fall back to the
    /// layer of the active master and drop stale selections.
    pub fn repair_editor_tabs(&mut self) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        for index in (0..self.editor.tabs.len()).rev() {
            let tab = &mut self.editor.tabs[index];
            let Some(fallback) = doc.active_layer_id(tab.rune_id) else {
                self.editor.close_tab(index);
                continue;
            };
            if doc.layer(tab.rune_id, tab.layer_id).is_none() {
                tab.layer_id = fallback;
                tab.selection.clear();
                tab.anchor = None;
                tab.guide = None;
            }
            if let Some(layer) = doc.layer(tab.rune_id, tab.layer_id) {
                tab.selection = layer.valid_selection(&tab.selection);
                tab.anchor = tab.anchor.filter(|index| *index < layer.anchors.len());
                tab.guide = tab.guide.filter(|index| *index < layer.guides.len());
            }
        }
        if self.editor.tabs.is_empty() && self.mode == Mode::Edit {
            self.mode = Mode::Font;
        }
    }

    pub fn zoom_editor(&mut self, factor: f32) {
        if let Some(tab) = self.editor.current_mut() {
            if tab.zoom <= 0.0 {
                tab.zoom = 0.5;
                tab.initialized = true;
            }
            tab.zoom = (tab.zoom * factor)
                .clamp(crate::ui::editview::MIN_ZOOM, crate::ui::editview::MAX_ZOOM);
        }
    }

    pub fn active_rune(&self) -> Option<&crate::model::Rune> {
        let tab = self.editor.current()?;
        self.doc
            .as_ref()?
            .font
            .runes
            .iter()
            .find(|r| r.id == tab.rune_id)
    }

    pub fn active_rune_name(&self) -> String {
        self.active_rune()
            .map(|r| r.name.clone())
            .unwrap_or_else(|| t("No rune").to_string())
    }

    fn show_status_toast(&mut self, ctx: &egui::Context) {
        let Some((text, started)) = self.toast.clone() else {
            return;
        };
        let now = crate::store::now_secs() as f64;
        if now - started > 3.0 {
            self.toast = None;
            return;
        }
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -34.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                // The area near the bottom edge offers next to no width, so
                // the text is laid out on its own: one line up to a generous
                // width, and only longer messages wrap.
                let widest =
                    (ctx.screen_rect().width() - 2.0 * theme::space::XXL).clamp(160.0, 520.0);
                let galley = ui.painter().layout(
                    text,
                    theme::font_medium(theme::type_scale::LABEL),
                    theme::toast::text(),
                    widest,
                );
                egui::Frame::new()
                    .fill(theme::toast::fill())
                    .stroke(egui::Stroke::new(1.0_f32, theme::toast::border()))
                    .corner_radius(theme::Radius::MD)
                    .shadow(theme::shadow::popup())
                    .inner_margin(egui::Margin {
                        left: theme::space::MD as i8,
                        right: theme::space::LG as i8,
                        top: theme::space::SM as i8 + 2,
                        bottom: theme::space::SM as i8 + 2,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::space::SM;
                            let (mark, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(mark.center(), 3.5, theme::toast::mark());
                            ui.add(egui::Label::new(galley).selectable(false));
                        });
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

impl RunesApp {
    /// One frame of the editor. `eframe::App::update` and the interaction tests
    /// both go through this path.
    pub fn ui(&mut self, ctx: &egui::Context) {
        ui::hits::begin_frame();
        let window_title = self
            .doc
            .as_ref()
            .map(|doc| doc.title())
            .unwrap_or_else(|| t("Runes").to_string());
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title));
        theme::set_dark(ctx, self.prefs.appearance.is_dark(ctx));
        // Panel toggles in the views and menus change the fields; keep them.
        if (self.show_sidebar, self.show_inspector)
            != (self.prefs.show_sidebar, self.prefs.show_inspector)
        {
            self.prefs.show_sidebar = self.show_sidebar;
            self.prefs.show_inspector = self.show_inspector;
            self.prefs.save();
        }
        if self.icon_gallery {
            self.show_icon_gallery(ctx);
            self.handle_screenshot(ctx);
            return;
        }
        self.commit_orphaned_text_edit(ctx);
        let idle = ctx.memory(|memory| memory.focused().is_none())
            && ctx.input(|input| !input.pointer.any_down() && input.keys_down.is_empty());
        if let (true, Some(doc)) = (idle, self.doc.as_mut()) {
            doc.end_coalescing();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.forced_quit {
            self.commit_text_edit();
            if self.doc.as_ref().map(|d| d.dirty).unwrap_or(false) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending_action = Some(PendingAction::Quit);
                self.modal = Modal::UnsavedChanges;
            } else {
                self.forced_quit = true;
            }
        }
        self.keep_recovery_copy(ctx);
        self.handle_dropped_files(ctx);
        self.handle_builtin_shortcuts(ctx);

        // The menu bar and the view header below read as one calm band: no
        // rule between them, only the header closes it with a hairline.
        egui::TopBottomPanel::top("chrome")
            .exact_height(theme::Theme::default().menubar_height)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::paper())
                    .inner_margin(egui::Margin {
                        left: (theme::space::XL - theme::space::XXS) as i8,
                        right: theme::space::MD as i8,
                        top: theme::space::XS as i8,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    self.show_menu(ui);
                });
            });

        let mut pending = std::mem::take(&mut self.actions);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(surface::paper()))
            .show(ctx, |ui| match self.mode {
                Mode::Start => ui::start::show(self, ui),
                Mode::Font => ui::fontview::show(self, ui),
                Mode::Edit => ui::editview::show(self, ui),
                Mode::Kerning => ui::kerning::show(self, ui),
                Mode::Ligatures => ui::ligatures::show(self, ui),
            });

        ui::windows::show(self, ctx);
        ui::dialogs::show(self, ctx);
        self.announce_update();
        self.show_status_toast(ctx);

        pending.append(&mut self.actions);
        for action in pending {
            self.handle(action, ctx);
            if self.mode == Mode::Start && self.doc.is_some() && !matches!(self.modal, Modal::None)
            {
                break;
            }
        }

        self.handle_screenshot(ctx);
    }
}

impl eframe::App for RunesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

pub fn run(file: Option<PathBuf>) -> eframe::Result<()> {
    // The taskbar icon uses the same fixed light palette as the window.
    let icon = egui::IconData {
        rgba: theme::app_icon_rgba(),
        width: 64,
        height: 64,
    };
    // Screenshot tooling needs room for the complete inspector, including the
    // contour rows below the canvas controls. Normal windows keep their size.
    let window_size = if std::env::var_os("RUNES_SCREENSHOT").is_some() {
        [1440.0, 1080.0]
    } else {
        [1440.0, 900.0]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(window_size)
            .with_min_inner_size([1000.0, 660.0])
            .with_title("Runes")
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Runes",
        options,
        Box::new(|cc| Ok(Box::new(RunesApp::new(cc, file)))),
    )
}
