//! Application state, menus and routing between the windows.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Vec2};
use eframe::CreationContext;

use crate::boolean::BooleanOp;
use crate::demo;
use crate::clipboard::Clip;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Start,
    Font,
    Edit,
    Kerning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Pen,
    Pencil,
    Rectangle,
    Ellipse,
    Zoom,
    Hand,
    Measure,
    Rotate,
    Scale,
    Anchor,
    Guides,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => t("Select"),
            Tool::Pen => t("Pen"),
            Tool::Pencil => t("Pencil"),
            Tool::Rectangle => t("Rectangle"),
            Tool::Ellipse => t("Ellipse"),
            Tool::Zoom => t("Zoom"),
            Tool::Hand => t("Hand"),
            Tool::Measure => t("Measure"),
            Tool::Rotate => t("Rotate"),
            Tool::Scale => t("Scale"),
            Tool::Anchor => t("Anchor"),
            Tool::Guides => t("Guides"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Cursor,
            Tool::Pen => Icon::Pen,
            Tool::Pencil => Icon::Pencil,
            Tool::Rectangle => Icon::Square,
            Tool::Ellipse => Icon::Circle,
            Tool::Zoom => Icon::Zoom,
            Tool::Hand => Icon::Hand,
            Tool::Measure => Icon::Ruler,
            Tool::Rotate => Icon::Rotate,
            Tool::Scale => Icon::Scale,
            Tool::Anchor => Icon::Anchor,
            Tool::Guides => Icon::Guides,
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
                self.selected.extend(range.iter().filter(|other| **other != visible[from]));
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
        }
    }
}

impl EditorState {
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
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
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
    Preferences,
    Plugins(crate::plugins::PluginsState),
    Handbook(ui::dialogs::HandbookGuide),
    Shortcuts,
    About,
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
    FontInfo,
    Preferences,
    Plugins,
    Handbook,
    About,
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
    AddExtremes { force: bool },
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
    pub editor: EditorState,
    pub modal: Modal,
    pub toast: Option<(String, f64)>,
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
            // Documentation captures use the German UI regardless of local
            // preferences, so labels in docs stay consistent.
            crate::i18n::set_lang(crate::i18n::Lang::De);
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
            // Documentation captures can show one status toast (RUNES_TOAST).
            if let Ok(text) = std::env::var("RUNES_TOAST") {
                app.notify(text);
            }
            return app;
        }
        let recovery = crate::recovery::Recovery::new(crate::store::app_data_dir().join("recovery"));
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
        let (show_sidebar, show_inspector) = (prefs.show_sidebar, prefs.show_inspector);
        Self {
            prefs,
            doc: None,
            mode: Mode::Start,
            font_view: FontViewState::new(),
            text_edit: None,
            batch_metrics: [500.0, 50.0, 50.0],
            kerning: KerningState::default(),
            editor: EditorState::default(),
            modal: Modal::None,
            toast: None,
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

    fn prepare_screenshot_scene(&mut self) {
        let view = std::env::var("RUNES_VIEW").unwrap_or_else(|_| "font".to_string());
        if view == "start" {
            self.mode = Mode::Start;
            return;
        }
        if view == "icons" {
            self.icon_gallery = true;
            return;
        }
        if view == "empty-font" {
            let mut font = crate::model::Font::new("Runes Test");
            crate::glyphsets::apply_sets(&mut font, &["basic-latin".to_string()]);
            self.doc = Some(Document::new(font));
            self.mode = Mode::Font;
            return;
        }
        if view == "emoji" {
            let mut font = crate::model::Font::new("Runes Emoji");
            crate::glyphsets::apply_sets(&mut font, &["emoji".to_string()]);
            self.doc = Some(Document::new(font));
            self.mode = Mode::Font;
            return;
        }
        if view == "emoji-sets" {
            let mut state = ui::dialogs::NewDocumentState::new();
            state.script = "Emoji".to_string();
            self.mode = Mode::Start;
            self.modal = Modal::NewDocument(state);
            return;
        }
        if view == "file-error" {
            self.doc = Some(Document::new(demo::build_demo_font()));
            self.mode = Mode::Font;
            self.modal = Modal::FileError(FileError::parse(
                &PathBuf::from("C:/Projects/Specimen.runes"),
                crate::model::DocumentParseError::Damaged(
                    "unexpected end of JSON input".to_string(),
                ),
            ));
            return;
        }
        if view == "sample" || view == "sample-edit" {
            self.doc = Some(Document::new(crate::testfont::build_test_font()));
            self.mode = Mode::Font;
            if view == "sample-edit" {
                if let Some(id) = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.font.rune_by_name("a").map(|r| r.id))
                {
                    self.font_view.selected = vec![id];
                    self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                    self.mode = Mode::Edit;
                }
            }
            return;
        }
        let font = demo::build_demo_font();
        self.doc = Some(Document::new(font));
        self.mode = if view == "edit" || view == "lite-edit" {
            Mode::Edit
        } else {
            Mode::Font
        };
        if view == "lite" || view == "lite-edit" {
            self.prefs.workspace = WorkspaceMode::Lite;
            if let Some(doc) = self.doc.as_mut() {
                doc.active_master = 0;
            }
        }
        if view == "proof" {
            if let Some(doc) = self.doc.as_mut() {
                let font = &mut doc.font;
                font.axes.weight = true;
                font.masters[0].weight = 400.0;
                if let Some(bold) = font.duplicate_master(0) {
                    font.masters[bold].name = "Bold".to_string();
                    font.masters[bold].weight = 700.0;
                    for layer in font.runes.iter_mut().filter_map(|rune| rune.master_layer_mut(bold)) {
                        for shape in &mut layer.shapes {
                            if let crate::model::Shape::Path { path } = shape {
                                *path = crate::filters::offset_path(path, 24.0);
                            }
                        }
                    }
                }
            }
            self.proof.open = true;
            self.proof.text = "Alle noe Hotel Anton: HnoH TAL".to_string();
            self.proof.location = vec![610.0];
            return;
        }
        if view == "check" {
            if let Some(doc) = self.doc.as_mut() {
                crate::glyphsets::apply_sets(&mut doc.font, &["basic-latin".to_string()]);
                let rune = doc.font.runes.iter_mut().find(|rune| rune.name == "o");
                if let Some(crate::model::Shape::Path { path }) =
                    rune.and_then(|rune| rune.layers[0].shapes.first_mut())
                {
                    path.reverse_direction();
                }
            }
            self.check.open = true;
            self.check.expanded.insert(crate::check::Check::Direction);
            return;
        }
        if view == "history" {
            if let Some(doc) = self.doc.as_mut() {
                use crate::document::StepName;
                let o = doc.font.rune_by_name("o").map(|rune| (rune.id, rune.layers[0].id));
                if let Some((rune, layer)) = o {
                    let shapes = |change: fn(&mut crate::model::RPath)| {
                        move |layer: &mut crate::model::Layer| {
                            for shape in &mut layer.shapes {
                                if let crate::model::Shape::Path { path } = shape {
                                    change(path);
                                }
                            }
                        }
                    };
                    doc.edit_layer_as(StepName::new("Move"), rune, layer, shapes(|path| {
                        for node in &mut path.nodes {
                            node.pos = node.pos.add(crate::model::P::new(20.0, 0.0));
                        }
                    }));
                    doc.edit_layer_as(StepName::filter("Offset"), rune, layer, shapes(|path| {
                        *path = crate::filters::offset_path(path, 12.0);
                    }));
                    doc.edit_layer_as(StepName::new("Reverse Direction"), rune, layer, shapes(|path| {
                        path.reverse_direction();
                    }));
                    doc.undo();
                }
            }
            self.history.open = true;
            return;
        }
        if view == "font-multi" {
            if let Some(doc) = &self.doc {
                self.font_view.selected = ["A", "E"]
                    .iter()
                    .filter_map(|name| doc.font.rune_by_name(name).map(|rune| rune.id))
                    .collect();
            }
            self.mode = Mode::Font;
            return;
        }
        if view == "file-menu" {
            self.screenshot_menu = Some("file".to_string());
            self.mode = Mode::Font;
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                self.font_view.selected = vec![id];
            }
            return;
        }
        if view == "ufo-export" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                self.font_view.selected = vec![id];
            }
            let dir = std::env::var_os("RUNES_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("Runes-Test.ufo");
            let _ = std::fs::remove_dir_all(&dir);
            if let Some(doc) = &self.doc {
                if crate::ufo::export(&doc.font, &dir).is_ok() {
                    self.notify(tr!("Exported {} as UFO", "Runes-Test.ufo"));
                }
            }
            self.mode = Mode::Font;
            return;
        }
        let ids: Vec<u64> = self
            .doc
            .as_ref()
            .map(|d| d.font.runes.iter().map(|r| r.id).collect())
            .unwrap_or_default();
        if let Some(index) = self
            .doc
            .as_ref()
            .and_then(|d| d.font.runes.iter().position(|r| r.name == "A"))
        {
            let id = self.doc.as_ref().unwrap().font.runes[index].id;
            self.font_view.selected = vec![id];
        }
        if view == "components" {
            // The colon is two periods: the component cards with automatic
            // alignment and placement.
            self.mode = Mode::Edit;
            let doc = self.doc.as_ref().unwrap();
            if let Some(id) = doc.font.rune_by_name("colon").map(|rune| rune.id) {
                self.editor.open_rune(doc, id);
            }
            self.screenshot_scroll_inspector = Some(420.0);
            return;
        }
        if view == "edit" || view == "lite-edit" {
            if let Some(&id) = ids.get(1) {
                self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                if let Some(tab) = self.editor.current_mut() {
                    tab.zoom = 0.0;
                    tab.initialized = false;
                }
            }
        }
        if view == "hints" || view == "color-layer" {
            if let Some(index) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().position(|r| r.name == "H"))
            {
                let id = self.doc.as_ref().unwrap().font.runes[index].id;
                self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                let layer = self.editor.current().unwrap().layer_id;
                if view == "hints" {
                    if let Some(doc) = self.doc.as_mut() {
                        doc.add_hint(
                            id,
                            layer,
                            crate::model::Hint::new(crate::model::HintAxis::Vertical, 50.0, 82.0),
                        );
                        doc.add_hint(
                            id,
                            layer,
                            crate::model::Hint::new(crate::model::HintAxis::Horizontal, 309.0, 82.0),
                        );
                    }
                    self.screenshot_scroll_inspector = Some(610.0);
                } else {
                    let color = self
                        .doc
                        .as_mut()
                        .and_then(|doc| doc.add_color_layer(id));
                    if let Some(color) = color {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.set_layer_color(id, color, "#e04b4b");
                        }
                        if let Some(tab) = self.editor.current_mut() {
                            tab.layer_id = color;
                        }
                    }
                    self.screenshot_scroll_inspector = Some(270.0);
                }
                if let Some(tab) = self.editor.current_mut() {
                    tab.zoom = 0.8;
                    tab.initialized = true;
                    tab.center = crate::model::P::new(290.0, 300.0);
                }
                self.mode = Mode::Edit;
            }
        }
        if view == "newdoc" {
            self.modal = Modal::NewDocument(ui::dialogs::NewDocumentState::new());
        }
        if view == "fontinfo" {
            let font = self.doc.as_ref().unwrap().font.clone();
            self.modal = Modal::FontInfo(ui::dialogs::FontInfoState::new(&font));
        }
        if view == "export" {
            let master = self.doc.as_ref().map(|doc| doc.active_master).unwrap_or(0);
            let font = self
                .doc
                .as_ref()
                .map(|doc| doc.font.clone())
                .unwrap_or_else(|| crate::demo::build_demo_font());
            self.modal = Modal::ExportFont(ui::dialogs::ExportFontState::new(&font, master));
        }
        if view == "export-otf" {
            let master = self.doc.as_ref().map(|doc| doc.active_master).unwrap_or(0);
            let font = self
                .doc
                .as_ref()
                .map(|doc| doc.font.clone())
                .unwrap_or_else(|| crate::demo::build_demo_font());
            let mut state = ui::dialogs::ExportFontState::new(&font, master);
            state.request.scope = Scope::Master(master);
            state.request.flavour = Flavour::Cff;
            self.modal = Modal::ExportFont(state);
        }
        if view == "export-variable" {
            let font = &mut self.doc.as_mut().unwrap().font;
            let axis = font.add_custom_axis();
            font.axes.custom[axis].tag = "opsz".to_string();
            font.axes.custom[axis].name = "Optical size".to_string();
            font.axes.custom[axis].min = 8.0;
            font.axes.custom[axis].default = 12.0;
            font.axes.custom[axis].max = 144.0;
            let bold = font.duplicate_master(0).expect("second screenshot master");
            font.masters[bold].name = "Bold".to_string();
            font.masters[bold].weight = 700.0;
            font.masters[bold].width = 125.0;
            font.masters[bold].custom_axis_values[axis] = 72.0;
            font.masters[0].custom_axis_values[axis] = 12.0;
            let instance = font.add_instance();
            font.instances[instance].name = "Display Bold".to_string();
            font.instances[instance].weight = 700.0;
            font.instances[instance].width = 125.0;
            font.instances[instance].axes[axis] = 72.0;
            font.normalize_variable_space();
            let font = font.clone();
            self.modal = Modal::ExportFont(ui::dialogs::ExportFontState::new(&font, 0));
        }
        if view == "list" {
            self.font_view.grid_mode = 1;
        }
        if view == "background" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let dir = std::env::var_os("RUNES_DATA_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir);
                let path = dir.join("reference-scan.png");
                if crate::demo::write_reference_scan(&path).is_ok() {
                    let layer_id = self
                        .doc
                        .as_ref()
                        .and_then(|d| d.active_layer_id(id))
                        .unwrap_or(0);
                    if let Some(doc) = self.doc.as_mut() {
                        if let Some(layer) = doc.layer_mut(id, layer_id) {
                            let mut image = crate::model::BackgroundImage::new(
                                path.to_string_lossy().to_string(),
                            );
                            // The generated reference is drawn to line up with
                            // the demo glyph, like a traced scan.
                            image.x = -87.0;
                            image.y = 828.0;
                            image.scale = 1.2;
                            image.opacity = 0.5;
                            layer.background = Some(image);
                        }
                    }
                    self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                    if let Some(tab) = self.editor.current_mut() {
                        tab.zoom = 0.0;
                        tab.initialized = false;
                    }
                    // The image controls sit at the end of the inspector.
                    self.screenshot_scroll_inspector = Some(260.0);
                }
            }
            self.mode = Mode::Edit;
        }
        if view == "guides" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    if let Some(layer) = doc.layer_mut(id, layer_id) {
                        layer.guides.push(crate::model::Guide::horizontal(660.0));
                        layer.guides.push(crate::model::Guide::vertical(430.0));
                    }
                }
                if let Some(tab) = self.editor.current_mut() {
                    tab.zoom = 0.0;
                    tab.initialized = false;
                    tab.guide = Some(0);
                }
                self.editor.tool = Tool::Guides;
                // The guide controls follow the background controls.
                self.screenshot_scroll_inspector = Some(560.0);
            }
            self.mode = Mode::Edit;
        }
        if view == "metrics" || view == "auto-alignment" {
            let mut open_id = None;
            if let Some(doc) = self.doc.as_mut() {
                let a_id = doc.font.rune_by_name("A").map(|rune| rune.id);
                let h_id = doc.font.rune_by_name("H").map(|rune| rune.id);
                if let (Some(a_id), Some(h_id)) = (a_id, h_id) {
                    if let Some(h) = doc.font.runes.iter_mut().find(|rune| rune.id == h_id) {
                        for layer in &mut h.layers {
                            if layer.kind == crate::model::LayerKind::Master {
                                layer.lsb = 40.0;
                                if view == "auto-alignment" {
                                    layer.width = 640.0;
                                }
                            }
                        }
                    }
                    if let Some(a) = doc.font.runes.iter_mut().find(|rune| rune.id == a_id) {
                        a.width_key = "=H".to_string();
                        a.lsb_key = "=H".to_string();
                    }
                    doc.font.apply_metric_keys();
                    self.font_view.selected = vec![a_id];
                    open_id = Some(a_id);
                }
            }
            if let Some(id) = open_id {
                self.open_in_editor(id);
            }
        }
        if view == "vertical-metrics" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                if let Some(tab) = self.editor.current_mut() {
                    tab.zoom = 0.0;
                    tab.initialized = false;
                    tab.selection.clear();
                }
                self.screenshot_scroll_inspector = Some(210.0);
            }
            self.mode = Mode::Edit;
        }
        if view == "font-info" || view == "font-info-features" {
            if let Some(doc) = self.doc.as_ref() {
                let mut state = ui::dialogs::FontInfoState::new(&doc.font);
                state.tab = if view == "font-info-features" { 5 } else { 4 };
                if view == "font-info-features" {
                    state.draft.features.push(crate::model::FontFeature {
                        tag: "liga".to_string(),
                        code: "feature liga {\n  sub H I by A;\n} liga;".to_string(),
                    });
                }
                self.modal = Modal::FontInfo(state);
                self.mode = Mode::Font;
            }
        }
        if view == "master-management" {
            let mut state = None;
            if let Some(doc) = self.doc.as_mut() {
                if let Some(index) = doc.font.duplicate_master(0) {
                    doc.font.masters[index].name = "Bold".to_string();
                    doc.font.masters[index].weight = 700.0;
                    doc.font.sync_master_layer_names(index);
                    doc.active_master = index;
                    doc.dirty = false;
                    state = Some((ui::dialogs::FontInfoState::new(&doc.font), index));
                }
            }
            if let Some((mut state, index)) = state {
                state.tab = 1;
                state.master = index;
                self.modal = Modal::FontInfo(state);
            }
            self.mode = Mode::Font;
        }
        if view == "interpolation" {
            let mut state = None;
            if let Some(doc) = self.doc.as_mut() {
                if let Some(index) = doc.font.duplicate_master(0) {
                    doc.font.masters[index].name = "Bold".to_string();
                    doc.font.masters[index].weight = 700.0;
                    doc.font.masters[index].ascender = 800.0;
                    doc.font.sync_master_layer_names(index);
                    if let Some(layer) = doc
                        .font
                        .runes
                        .iter_mut()
                        .find(|rune| rune.name == "A")
                        .and_then(|rune| rune.master_layer_mut(index))
                    {
                        layer.width += 80.0;
                        for shape in &mut layer.shapes {
                            if let crate::model::Shape::Path { path } = shape {
                                for node in &mut path.nodes {
                                    node.pos.x += 90.0;
                                    node.pos.y += 12.0;
                                }
                            }
                        }
                    }
                    doc.active_master = 0;
                    doc.dirty = false;
                    state = Some(ui::dialogs::FontInfoState::new(&doc.font));
                }
            }
            if let Some(mut state) = state {
                state.tab = 2;
                state.interpolation.a = state.draft.masters[0].id;
                state.interpolation.b = state.draft.masters[1].id;
                state.interpolation.t = 50.0;
                state.interpolation.name = "Semi Bold".to_string();
                self.modal = Modal::FontInfo(state);
            }
            self.mode = Mode::Font;
        }
        if view == "variable" {
            let mut state = None;
            if let Some(doc) = self.doc.as_mut() {
                if let Some(index) = doc.font.duplicate_master(0) {
                    doc.font.masters[index].name = "Bold".to_string();
                    doc.font.masters[index].weight = 700.0;
                    doc.font.sync_master_layer_names(index);
                }
                let axis = doc.font.add_custom_axis();
                doc.font.axes.custom[axis].tag = "opsz".to_string();
                doc.font.axes.custom[axis].name = "Optical size".to_string();
                doc.font.axes.custom[axis].min = 8.0;
                doc.font.axes.custom[axis].default = 12.0;
                doc.font.axes.custom[axis].max = 144.0;
                let regular = doc.font.add_instance();
                doc.font.instances[regular].name = "Text".to_string();
                doc.font.instances[regular].weight = 400.0;
                doc.font.instances[regular].width = 100.0;
                doc.font.instances[regular].axes[axis] = 12.0;
                let display = doc.font.add_instance();
                doc.font.instances[display].name = "Display".to_string();
                doc.font.instances[display].weight = 700.0;
                doc.font.instances[display].width = 100.0;
                doc.font.instances[display].axes[axis] = 72.0;
                doc.font.normalize_variable_space();
                doc.active_master = 0;
                doc.dirty = false;
                state = Some(ui::dialogs::FontInfoState::new(&doc.font));
            }
            if let Some(mut state) = state {
                state.tab = 3;
                self.modal = Modal::FontInfo(state);
            }
            self.mode = Mode::Font;
        }
        if view == "kerning" {
            if let Some(doc) = self.doc.as_mut() {
                let t_id = doc.font.rune_by_name("T").map(|rune| rune.id);
                let o_id = doc.font.rune_by_name("o").map(|rune| rune.id);
                if let (Some(t_id), Some(o_id)) = (t_id, o_id) {
                    if let Some(t) = doc.font.runes.iter_mut().find(|rune| rune.id == t_id) {
                        t.left_group = "Round".to_string();
                    }
                    if let Some(o) = doc.font.runes.iter_mut().find(|rune| rune.id == o_id) {
                        o.right_group = "Round".to_string();
                    }
                    doc.font.set_kerning_entry(crate::model::KerningPair::group_pair(
                        "Round",
                        "Round",
                        -40.0,
                    ));
                    self.kerning.left = Some(t_id);
                    self.kerning.right = Some(o_id);
                    self.kerning.selected = doc.font.kerning.iter().position(|pair| {
                        pair.left == "T" && pair.right == "o" && !pair.is_group()
                    });
                }
            }
            self.mode = Mode::Kerning;
        }
        if view == "anchors" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    if let Some(index) =
                        doc.add_anchor(id, layer_id, crate::model::P::new(300.0, 700.0))
                    {
                        doc.rename_anchor(id, layer_id, index, "top");
                    }
                    if let Some(index) =
                        doc.add_anchor(id, layer_id, crate::model::P::new(300.0, -20.0))
                    {
                        doc.rename_anchor(id, layer_id, index, "bottom");
                    }
                    doc.snapshot();
                }
                if let Some(tab) = self.editor.current_mut() {
                    tab.anchor = Some(0);
                    tab.selection.clear();
                }
                self.editor.tool = Tool::Anchor;
            }
            self.mode = Mode::Edit;
        }
        if view == "masks" || view == "masks-bottom" || view == "masks-empty" {
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let master_layer = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                let mut active_layer = master_layer;
                if let Some(doc) = self.doc.as_mut() {
                    if view == "masks-bottom" {
                        doc.set_layer_mask(id, master_layer, true);
                    } else {
                        if let Some(layer_id) = doc.add_backup_layer(id) {
                            if let Some(layer) = doc.layer_mut(id, layer_id) {
                                layer.shapes.clear();
                            }
                            if view == "masks" {
                                doc.add_ellipse(id, layer_id, 310.0, 360.0, 175.0, 320.0);
                            }
                            doc.set_layer_mask(id, layer_id, true);
                            if view == "masks-empty" {
                                active_layer = layer_id;
                            }
                        }
                    }
                    doc.snapshot();
                }
                if let Some(tab) = self.editor.current_mut() {
                    tab.layer_id = active_layer;
                    tab.selection.clear();
                    tab.anchor = None;
                    tab.initialized = false;
                    tab.zoom = 0.0;
                }
            }
            self.mode = Mode::Edit;
        }
        if view.starts_with("boolean-") {
            self.screenshot_scroll_inspector = Some(250.0);
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    if let Some(layer) = doc.layer_mut(id, layer_id) {
                        if layer.shapes.len() > 1 {
                            layer.shapes.remove(1);
                        }
                    }
                    let (x, y, w, h, op) = match view.as_str() {
                        "boolean-union" => (250.0, 100.0, 300.0, 300.0, BooleanOp::Union),
                        "boolean-subtract" => (250.0, 100.0, 300.0, 300.0, BooleanOp::Subtract),
                        "boolean-intersect" => (250.0, 100.0, 300.0, 300.0, BooleanOp::Intersect),
                        "boolean-exclude" => (250.0, 100.0, 300.0, 300.0, BooleanOp::Exclude),
                        _ => (50.0, -50.0, 600.0, 800.0, BooleanOp::Subtract),
                    };
                    doc.add_rectangle(id, layer_id, x, y, w, h);
                    let rect = doc
                        .layer(id, layer_id)
                        .map(|layer| layer.shapes.len().saturating_sub(1))
                        .unwrap_or(0);
                    let shapes = vec![0, rect];
                    let before = SelectionSnapshot {
                        rune_id: id,
                        layer_id,
                        paths: shapes.iter().map(|shape| (*shape, 0)).collect(),
                    };
                    let result = doc
                        .boolean_paths(id, layer_id, &shapes, op, before)
                        .unwrap_or_default();
                    let after: Vec<(usize, usize)> = doc
                        .layer(id, layer_id)
                        .map(|layer| {
                            result
                                .iter()
                                .flat_map(|shape| {
                                    let nodes = match layer.shapes.get(*shape) {
                                        Some(crate::model::Shape::Path { path }) => {
                                            path.nodes.len()
                                        }
                                        _ => 0,
                                    };
                                    (0..nodes).map(move |node| (*shape, node))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(tab) = self.editor.current_mut() {
                        tab.layer_id = layer_id;
                        tab.selection = after;
                        tab.anchor = None;
                        tab.initialized = false;
                        tab.zoom = 0.0;
                    }
                    if result.is_empty() {
                        self.notify(t("The result is empty"));
                    }
                }
            }
            self.mode = Mode::Edit;
        }
        if view == "remove-overlap" {
            self.screenshot_scroll_inspector = Some(250.0);
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    doc.add_rectangle(id, layer_id, 380.0, 120.0, 200.0, 260.0);
                    let rect = doc
                        .layer(id, layer_id)
                        .map(|layer| layer.shapes.len().saturating_sub(1))
                        .unwrap_or(0);
                    if let Some(layer) = doc.layer_mut(id, layer_id) {
                        if let Some(crate::model::Shape::Path { path }) = layer.shapes.get_mut(rect)
                        {
                            // Match the outline direction so the overlap merges.
                            path.reverse();
                        }
                    }
                    let before = SelectionSnapshot {
                        rune_id: id,
                        layer_id,
                        paths: Vec::new(),
                    };
                    let result = doc
                        .remove_overlap(id, layer_id, &[], before)
                        .unwrap_or_default();
                    let after: Vec<(usize, usize)> = doc
                        .layer(id, layer_id)
                        .map(|layer| {
                            result
                                .iter()
                                .flat_map(|shape| {
                                    let nodes = match layer.shapes.get(*shape) {
                                        Some(crate::model::Shape::Path { path }) => {
                                            path.nodes.len()
                                        }
                                        _ => 0,
                                    };
                                    (0..nodes).map(move |node| (*shape, node))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(tab) = self.editor.current_mut() {
                        tab.layer_id = layer_id;
                        tab.selection = after;
                        tab.anchor = None;
                        tab.initialized = false;
                        tab.zoom = 0.0;
                    }
                }
            }
            self.mode = Mode::Edit;
        }
        if view == "fit-curve" {
            self.screenshot_scroll_inspector = Some(250.0);
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    let points = [
                        (70.0, 190.0),
                        (130.0, 470.0),
                        (240.0, 540.0),
                        (280.0, 330.0),
                        (220.0, 130.0),
                        (110.0, 90.0),
                    ];
                    let nodes = points
                        .iter()
                        .map(|(x, y)| crate::model::Node::corner(*x, *y))
                        .collect();
                    let before_path = crate::model::RPath::new(nodes, true);
                    let mut after_path = before_path.clone();
                    after_path.translated(300.0, 0.0);
                    let node_count = after_path.nodes.len();
                    if let Some(layer) = doc.layer_mut(id, layer_id) {
                        layer.shapes.clear();
                        layer
                            .shapes
                            .push(crate::model::Shape::Path { path: before_path });
                        layer
                            .shapes
                            .push(crate::model::Shape::Path { path: after_path });
                    }
                    let selection: Vec<(usize, usize)> =
                        (0..node_count).map(|node| (1, node)).collect();
                    let before = SelectionSnapshot {
                        rune_id: id,
                        layer_id,
                        paths: selection.clone(),
                    };
                    doc.fit_curve(id, layer_id, &selection, before);
                    if let Some(tab) = self.editor.current_mut() {
                        tab.layer_id = layer_id;
                        tab.selection = selection;
                        tab.anchor = None;
                        tab.initialized = false;
                        tab.zoom = 0.0;
                    }
                }
            }
            self.mode = Mode::Edit;
        }
        if view == "path-direction" {
            self.screenshot_scroll_inspector = Some(250.0);
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "A").map(|r| r.id))
            {
                let doc_ref = self.doc.as_ref().unwrap();
                self.editor.open_rune(doc_ref, id);
                let layer_id = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.active_layer_id(id))
                    .unwrap_or(0);
                if let Some(doc) = self.doc.as_mut() {
                    let points = [
                        (150.0, 520.0),
                        (240.0, 500.0),
                        (220.0, 180.0),
                        (80.0, 100.0),
                        (60.0, 500.0),
                    ];
                    let nodes = points
                        .iter()
                        .map(|(x, y)| crate::model::Node::corner(*x, *y))
                        .collect();
                    let before_path = crate::model::RPath::new(nodes, true);
                    let mut after_path = before_path.clone();
                    after_path.translated(320.0, 0.0);
                    if let Some(layer) = doc.layer_mut(id, layer_id) {
                        layer.shapes.clear();
                        layer
                            .shapes
                            .push(crate::model::Shape::Path { path: before_path });
                        layer
                            .shapes
                            .push(crate::model::Shape::Path { path: after_path });
                    }
                    let selection = vec![(1, 0)];
                    let before = SelectionSnapshot {
                        rune_id: id,
                        layer_id,
                        paths: selection.clone(),
                    };
                    if let Some((_, new_selection)) =
                        doc.reverse_path_directions(id, layer_id, &selection, before)
                    {
                        if let Some(tab) = self.editor.current_mut() {
                            tab.layer_id = layer_id;
                            tab.selection = new_selection;
                            tab.anchor = None;
                            tab.center = crate::model::P::new(300.0, 350.0);
                            tab.initialized = true;
                            tab.zoom = 0.7;
                        }
                    }
                }
            }
            self.mode = Mode::Edit;
        }
        if view == "prefs" {
            self.modal = Modal::Preferences;
        }
        if view == "plugins" {
            let dir = crate::store::app_data_dir().join("plugins");
            let _ = std::fs::create_dir_all(&dir);
            let sample = dir.join("outline-check.py");
            if !sample.exists() {
                let _ = std::fs::write(
                    &sample,
                    "import json, sys\nsource, target = sys.argv[1], sys.argv[2]\ndoc = json.load(open(source, encoding='utf-8'))\ndoc['font']['note'] = 'Checked by a Runes plug-in'\njson.dump(doc, open(target, 'w', encoding='utf-8'))\nprint('Outline check complete')\n",
                );
            }
            self.modal = Modal::Plugins(crate::plugins::PluginsState::new());
        }
        if view == "shortcuts" {
            self.modal = Modal::Shortcuts;
        }
        if view == "about" {
            self.modal = Modal::About;
        }
        if view == "handbook" {
            self.modal = Modal::Handbook(ui::dialogs::HandbookGuide::Runes);
        }
        if view == "handbook-lite" {
            self.prefs.workspace = WorkspaceMode::Lite;
            if let Some(doc) = self.doc.as_mut() {
                doc.active_master = 0;
            }
            self.modal = Modal::Handbook(ui::dialogs::HandbookGuide::Lite);
        }
        if view == "unsaved" {
            if let Some(doc) = self.doc.as_mut() {
                doc.touch();
            }
            self.modal = Modal::UnsavedChanges;
        }
    }

    pub fn new_ascii_document(&mut self) {
        let mut font = Font::new(t("Untitled"));
        glyphsets::apply_sets(&mut font, &["basic-latin".to_string()]);
        self.adopt(Document::new(font));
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

    pub fn set_language(&mut self, language: crate::i18n::Lang) {
        self.prefs.language = language;
        crate::i18n::set_lang(language);
        self.prefs.save();
    }

    /// Opens a Runes file, a font, a UFO or a Glyphs source. Everything but
    /// Runes files is an import, so saving never overwrites the source.
    pub fn open_path(&mut self, path: PathBuf) {
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !path.exists() {
            // A recent document that was moved or deleted leaves the list;
            // the error below still says what happened.
            self.prefs.forget(&path);
            self.recent_fonts.remove(&path);
        }
        match extension.as_str() {
            "otf" | "ttf" | "ttc" => self.import_open_type_from(&path),
            "ufo" | "designspace" => self.import_ufo_from(&path),
            "glyphs" | "glyphspackage" => self.import_glyphs_from(&path),
            _ if path.is_dir() => self.import_ufo_from(&path),
            _ => match Document::open(&path) {
                Ok(doc) => {
                    let name = doc.font.family_name.clone();
                    self.prefs.touch(&path, &name);
                    self.recent_fonts.insert(path, Some(doc.font.clone()));
                    self.adopt(doc);
                    self.notify(tr!("{} opened", name));
                }
                Err(error) => self.show_file_error(error),
            },
        }
    }

    /// Lists an imported source among the recent documents, so it can be
    /// opened again from the start window.
    fn remember_import(&mut self, path: &std::path::Path, font: &Font) {
        self.prefs.touch(path, &font.family_name);
        self.recent_fonts.insert(path.to_path_buf(), Some(font.clone()));
    }

    /// Makes a document the open one and forgets the state of the last one.
    pub fn adopt(&mut self, mut doc: Document) {
        if self.workspace_lite() {
            doc.active_master = 0;
        }
        self.doc = Some(doc);
        self.mode = Mode::Font;
        self.editor = EditorState::default();
        self.font_view = FontViewState::new();
        self.kerning = KerningState::default();
        self.pending_action = None;
        self.modal = Modal::None;
    }

    /// Continues work that a window left behind.
    pub fn restore_abandoned(&mut self, entry: &crate::recovery::Abandoned) {
        match entry.restore() {
            Ok(doc) => {
                let name = doc.font.family_name.clone();
                if let Some(recovery) = self.recovery.as_mut() {
                    recovery.write(&doc);
                }
                entry.discard();
                self.adopt(doc);
                self.notify(tr!("{} restored", name));
            }
            Err(error) => self.show_file_error(error),
        }
    }

    /// Opens a file without silently discarding edits in the current project.
    pub fn request_open(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.request_pending(PendingAction::Open(path), ctx);
    }

    fn request_pending(&mut self, action: PendingAction, ctx: &egui::Context) {
        if self.doc.as_ref().is_some_and(|doc| doc.dirty) {
            self.pending_action = Some(action);
            self.modal = Modal::UnsavedChanges;
        } else {
            self.pending_action = Some(action);
            self.complete_pending(ctx);
        }
    }

    /// Applies the command that was waiting on the unsaved-changes decision.
    pub fn complete_pending(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending_action.take() else {
            return;
        };
        match action {
            PendingAction::Open(path) => self.open_path(path),
            PendingAction::NewAscii => self.new_ascii_document(),
            PendingAction::NewSample => {
                self.adopt(Document::new(crate::testfont::build_test_font()))
            }
            PendingAction::NewFromSets => {
                self.modal = Modal::NewDocument(ui::dialogs::NewDocumentState::new())
            }
            PendingAction::CloseDocument => {
                self.doc = None;
                self.editor = EditorState::default();
                self.font_view = FontViewState::new();
                self.mode = Mode::Start;
                self.modal = Modal::None;
            }
            PendingAction::ImportOpenType => self.import_open_type(),
            PendingAction::ImportUfo => self.import_ufo(),
            PendingAction::ImportGlyphs => self.import_glyphs(),
            PendingAction::Quit => {
                self.forced_quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub fn show_file_error(&mut self, error: FileError) {
        self.pending_action = None;
        self.modal = Modal::FileError(error);
    }

    pub fn save(&mut self) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        match doc.save() {
            Ok(true) => {
                let name = doc.font.family_name.clone();
                let path = doc.path.clone();
                if let Some(path) = path {
                    self.prefs.touch(&path, &name);
                    let font = self.doc.as_ref().map(|doc| doc.font.clone());
                    self.recent_fonts.insert(path, font);
                }
                self.notify(t("Saved"));
            }
            Ok(false) => self.save_as(),
            Err(error) => self.show_file_error(error),
        }
    }

    pub fn save_as(&mut self) {
        let Some(doc) = &self.doc else {
            return;
        };
        let default_name = format!("{}.runes", sanitize_file_name(&doc.font.family_name));
        let start_dir = doc
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(PathBuf::from);
        let Some(path) = self.dialogs.save_file(&default_name, start_dir.as_deref()) else {
            return;
        };
        let path = with_extension(path, "runes");
        if let Some(doc) = self.doc.as_mut() {
            match doc.save_as(&path) {
                Ok(()) => {
                    let name = doc.font.family_name.clone();
                    self.prefs.touch(&path, &name);
                    self.notify(t("Saved"));
                }
                Err(error) => self.show_file_error(error),
            }
        }
    }

    pub fn export_svg(&mut self) {
        let Some(doc) = &self.doc else { return };
        let ids = self.selected_or_current_rune_ids();
        if ids.is_empty() {
            self.notify(t("Select a rune to export"));
            return;
        }
        let Some(dir) = self.dialogs.pick_folder() else {
            return;
        };
        let mut count = 0;
        let mut used = std::collections::HashSet::new();
        for rune in ids.iter().filter_map(|id| doc.rune(*id)) {
            let svg = crate::export::rune_svg(&doc.font, rune, doc.active_master);
            let stem = crate::fileio::unique_file_stem(&rune.name, &mut used);
            let path = dir.join(format!("{stem}.svg"));
            if let Err(error) = crate::fileio::write_atomically(&path, svg.as_bytes()) {
                self.notify(tr!(
                    "Could not write {}: {}",
                    path.display().to_string(),
                    error.to_string()
                ));
                return;
            }
            count += 1;
        }
        self.notify(tr!(
            "{} {} exported as SVG",
            count,
            t(tn(count, "glyph", "glyphs"))
        ));
    }

    /// Writes the requested fonts. Export is read-only, so it deliberately does
    /// not create an undo step.
    pub fn export_font(&mut self, mut request: Request) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        let lite = self.workspace_lite();
        let font = if lite {
            request.scope = Scope::Master(0);
            request.flavour = Flavour::Cff;
            doc.font.lite_export()
        } else {
            doc.font.clone()
        };
        let start_dir = doc
            .path
            .as_ref()
            .and_then(|path| path.parent())
            .map(PathBuf::from);
        let extension = request.extension();
        // Ask for the target first: cancelling must not cost any time.
        let target = if request.scope == Scope::Family {
            self.dialogs.pick_folder()
        } else {
            self.dialogs
                .save_file_with_filter(
                    &format!("{}.{extension}", request.stem(&font)),
                    start_dir.as_deref(),
                    &tr!("{} font", extension.to_uppercase()),
                    &[extension],
                )
                .map(|path| with_extension(path, extension))
        };
        let Some(target) = target else {
            return false;
        };
        let files = match request.build(&font) {
            Ok(files) => files,
            Err(error) => {
                self.notify(error);
                return false;
            }
        };
        let count = files.len();
        for (name, bytes) in files {
            let path = if request.scope == Scope::Family {
                target.join(name)
            } else {
                target.clone()
            };
            if let Err(error) = crate::fileio::write_atomically(&path, &bytes) {
                self.notify(tr!(
                    "Could not write {}: {}",
                    path.display().to_string(),
                    error.to_string()
                ));
                return false;
            }
        }
        let name = target
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| target.display().to_string());
        self.notify(if request.scope == Scope::Family {
            tr!("{} fonts exported to {}", count, name)
        } else {
            tr!("Exported {}", name)
        });
        true
    }

    pub fn import_open_type(&mut self) {
        let Some(path) = self
            .dialogs
            .pick_file_with_filter("OpenType Font", &["otf", "ttf", "ttc"])
        else {
            return;
        };
        self.import_open_type_from(&path);
    }

    fn import_open_type_from(&mut self, path: &std::path::Path) {
        match crate::fontimport::import_font(path) {
            Ok(font) => {
                let name = font.family_name.clone();
                self.remember_import(path, &font);
                let mut doc = Document::new(font);
                doc.mark_dirty();
                self.adopt(doc);
                self.notify(tr!("{} imported as OpenType", name));
            }
            Err(error) => self.notify(error),
        }
    }

    pub fn import_ufo(&mut self) {
        if self.workspace_lite() {
            self.notify(t("UFO import is available in Runes."));
            return;
        }
        let Some(dir) = self.dialogs.pick_folder() else {
            return;
        };
        self.import_ufo_from(&dir);
    }

    fn import_ufo_from(&mut self, path: &std::path::Path) {
        if self.workspace_lite() {
            self.notify(t("UFO import is available in Runes."));
            return;
        }
        match crate::ufo::import(path) {
            Ok(font) => {
                let name = font.family_name.clone();
                self.remember_import(path, &font);
                let mut doc = Document::new(font);
                doc.mark_dirty();
                self.adopt(doc);
                self.notify(tr!("{} imported from UFO", name));
            }
            Err(error) => self.notify(error),
        }
    }

    pub fn import_glyphs(&mut self) {
        if self.workspace_lite() {
            self.notify(t("Glyphs import is available in Runes."));
            return;
        }
        let Some(path) = self
            .dialogs
            .pick_file_with_filter(t("Glyphs File"), &["glyphs"])
        else {
            return;
        };
        self.import_glyphs_from(&path);
    }

    fn import_glyphs_from(&mut self, path: &std::path::Path) {
        if self.workspace_lite() {
            self.notify(t("Glyphs import is available in Runes."));
            return;
        }
        match crate::glyphs::import(path) {
            Ok(font) => {
                let name = font.family_name.clone();
                self.remember_import(path, &font);
                let mut doc = Document::new(font);
                doc.mark_dirty();
                self.adopt(doc);
                self.notify(tr!("{} imported from Glyphs", name));
            }
            Err(error) => self.notify(error),
        }
    }

    pub fn export_ufo(&mut self) {
        if self.workspace_lite() {
            self.notify(t("UFO export is available in Runes."));
            return;
        }
        let Some(doc) = &self.doc else {
            return;
        };
        let Some(dir) = self.dialogs.pick_folder() else {
            return;
        };
        match crate::ufo::export(&doc.font, &dir) {
            Ok(target) => {
                let name = target
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| target.display().to_string());
                self.notify(tr!("Exported {} as UFO", name));
            }
            Err(error) => self.notify(error),
        }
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

    pub fn handle_builtin_shortcuts(&mut self, ctx: &egui::Context) {
        if !matches!(self.modal, Modal::None) {
            return;
        }
        use egui::Key;
        let mut actions = Vec::new();
        // Text fields own the standard editing chords and Delete while they
        // have focus. Consuming them here would undo the document or remove
        // selected geometry instead of editing the text.
        let typing = ctx.wants_keyboard_input();
        ctx.input_mut(|input| {
            use egui::Modifiers;
            // Check the chorded variants first: `consume_key` treats extra
            // Shift as a match for the plain command chord, so Ctrl+Z would
            // otherwise swallow Ctrl+Shift+Z.
            if !typing
                && (input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || input.consume_key(Modifiers::COMMAND, Key::Y))
            {
                actions.push(Action::Redo);
            } else if !typing && input.consume_key(Modifiers::COMMAND, Key::Z) {
                actions.push(Action::Undo);
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
                actions.push(Action::SaveAs);
            } else if input.consume_key(Modifiers::COMMAND, Key::S) {
                actions.push(Action::Save);
            }
            if input.consume_key(Modifiers::COMMAND, Key::O) {
                actions.push(Action::OpenDialog);
            }
            if input.consume_key(Modifiers::COMMAND, Key::N) {
                actions.push(Action::NewAscii);
            }
            if !typing && input.consume_key(Modifiers::COMMAND, Key::A) {
                actions.push(Action::SelectAll);
            }
            if !typing {
                // The window reports these chords as events of their own and
                // only sends the keys where there is no clipboard.
                input.events.retain(|event| {
                    let action = match event {
                        egui::Event::Copy => Action::Copy,
                        egui::Event::Cut => Action::Cut,
                        egui::Event::Paste(text) => Action::PasteText(text.clone()),
                        _ => return true,
                    };
                    actions.push(action);
                    false
                });
                if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::D) {
                    actions.push(Action::BuildComposites);
                }
                for (key, action) in [
                    (Key::C, Action::Copy),
                    (Key::X, Action::Cut),
                    (Key::V, Action::Paste),
                    (Key::D, Action::Duplicate),
                ] {
                    if input.consume_key(Modifiers::COMMAND, key) {
                        actions.push(action);
                    }
                }
            }
            if input.consume_key(Modifiers::COMMAND, Key::I) {
                actions.push(Action::FontInfo);
            }
            if input.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                actions.push(Action::PrevTab);
            } else if input.consume_key(Modifiers::CTRL, Key::Tab) {
                actions.push(Action::NextTab);
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T) {
                actions.push(Action::ShowProof);
            } else if input.consume_key(Modifiers::COMMAND, Key::T) {
                actions.push(Action::NextTab);
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::W) {
                actions.push(Action::CloseDocument);
            } else if input.consume_key(Modifiers::COMMAND, Key::W) {
                actions.push(Action::CloseTab);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Num1) {
                actions.push(Action::ShowFontView);
            }
            if input.consume_key(Modifiers::COMMAND, Key::K) {
                actions.push(Action::ShowKerning);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Plus)
                || input.consume_key(Modifiers::COMMAND, Key::Equals)
            {
                actions.push(Action::ZoomIn);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Minus) {
                actions.push(Action::ZoomOut);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Num0) {
                actions.push(Action::ZoomFit);
            }
            if !typing
                && (input.consume_key(Modifiers::NONE, Key::Delete)
                    || input.consume_key(Modifiers::NONE, Key::Backspace))
            {
                actions.push(Action::Delete);
            }
        });
        // Single-letter tool shortcuts only apply while drawing and never
        // while a text field owns the keyboard.
        if self.mode == Mode::Edit && !ctx.wants_keyboard_input() {
            let tool = ctx.input_mut(|input| {
                use egui::Key;
                use Tool::*;
                let keys = [
                    (Key::V, Select),
                    (Key::P, Pen),
                    (Key::B, Pencil),
                    (Key::R, Rectangle),
                    (Key::O, Ellipse),
                    (Key::T, Rotate),
                    (Key::S, Scale),
                    (Key::M, Measure),
                    (Key::Z, Zoom),
                    (Key::H, Hand),
                    (Key::A, Anchor),
                    (Key::G, Guides),
                ];
                for (key, tool) in keys {
                    if input.consume_key(egui::Modifiers::NONE, key) {
                        return Some(tool);
                    }
                }
                None
            });
            if let Some(tool) = tool {
                self.editor.set_tool(tool);
            }
        }
        self.actions.extend(actions);
    }

    pub fn handle(&mut self, action: Action, ctx: &egui::Context) {
        // A command acts on what the user sees, so text that is still being
        // typed belongs to the document first.
        self.commit_text_edit();
        // It also ends a drag that is still running.
        self.editor.drag = None;
        self.editor.pencil = None;
        if let Some(doc) = self.doc.as_mut() {
            doc.name_steps(action.step_name());
        }
        self.run(action, ctx);
        if let Some(doc) = self.doc.as_mut() {
            doc.name_steps(None);
        }
    }

    fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::NewAscii => self.request_pending(PendingAction::NewAscii, ctx),
            Action::NewSample => self.request_pending(PendingAction::NewSample, ctx),
            Action::NewFromSets => {
                self.request_pending(PendingAction::NewFromSets, ctx)
            }
            Action::OpenDialog => {
                if let Some(path) = self.dialogs.pick_open() {
                    self.request_open(path, ctx);
                }
            }
            Action::OpenPath(path) => self.request_open(path, ctx),
            Action::ClearRecent => {
                self.prefs.recent.clear();
                self.prefs.save();
            }
            Action::Save => self.save(),
            Action::SaveAs => self.save_as(),
            Action::CloseDocument => {
                self.request_pending(PendingAction::CloseDocument, ctx)
            }
            Action::Quit => {
                self.request_pending(PendingAction::Quit, ctx)
            }
            Action::ExportSvg => self.export_svg(),
            Action::ExportUfo => self.export_ufo(),
            Action::ImportOpenType => self.request_pending(PendingAction::ImportOpenType, ctx),
            Action::ImportUfo => self.request_pending(PendingAction::ImportUfo, ctx),
            Action::ImportGlyphs => self.request_pending(PendingAction::ImportGlyphs, ctx),
            Action::ExportFont => {
                if let Some(doc) = &self.doc {
                    let state =
                        ui::dialogs::ExportFontState::new(&doc.font, doc.active_master);
                    self.modal = Modal::ExportFont(state);
                }
            }
            Action::LoadBackgroundImage => {
                if self.editor.current().is_some() {
                    if let Some(path) = self.dialogs.pick_image() {
                        self.load_background_image(path, ctx);
                    }
                }
            }
            Action::RemoveBackgroundImage => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let path = self.doc.as_ref().and_then(|doc| {
                    doc.layer(tab.rune_id, tab.layer_id)
                        .and_then(|layer| layer.background.as_ref())
                        .map(|image| image.path.clone())
                });
                if let Some(doc) = self.doc.as_mut() {
                    if doc.set_background_image(tab.rune_id, tab.layer_id, None) {
                        if let Some(path) = path {
                            self.background_images.forget(std::path::Path::new(&path));
                        }
                        self.notify(t("Background image removed"));
                    }
                }
            }
            Action::Undo => {
                let current = self.current_selection_snapshot();
                let restored = self
                    .doc
                    .as_mut()
                    .and_then(|doc| doc.undo_with_selection(current));
                match restored {
                    Some(selection) => self.apply_selection_snapshot(selection),
                    None => self.notify(t("Nothing to undo")),
                }
                if self.mode == Mode::Kerning {
                    self.kerning.group_key = None;
                }
                self.repair_editor_tabs();
            }
            Action::Redo => {
                let current = self.current_selection_snapshot();
                let restored = self
                    .doc
                    .as_mut()
                    .and_then(|doc| doc.redo_with_selection(current));
                match restored {
                    Some(selection) => self.apply_selection_snapshot(selection),
                    None => self.notify(t("Nothing to redo")),
                }
                if self.mode == Mode::Kerning {
                    self.kerning.group_key = None;
                }
                self.repair_editor_tabs();
            }
            Action::JumpInHistory(done) => {
                // Step by step, so every selection lands where a row of undos
                // would have put it.
                loop {
                    let current = self.current_selection_snapshot();
                    let Some(doc) = self.doc.as_mut() else { break };
                    let Some(selection) = doc.step_towards(done, current) else {
                        break;
                    };
                    self.apply_selection_snapshot(selection);
                }
                if self.mode == Mode::Kerning {
                    self.kerning.group_key = None;
                }
                self.repair_editor_tabs();
            }
            Action::Copy => {
                self.copy_selection(ctx);
            }
            Action::Cut => {
                // Without a selection there is nothing a cut could take away.
                let selected = match self.mode {
                    Mode::Edit => self.editor.current().is_some_and(|tab| {
                        !tab.selection.is_empty() || tab.anchor.is_some()
                    }),
                    Mode::Font => !self.font_view.selected.is_empty(),
                    _ => false,
                };
                if selected {
                    self.copy_selection(ctx);
                    self.delete_selection();
                }
            }
            Action::Paste => match self.clipboard.clone() {
                Some(clip) => self.paste(clip),
                None => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
            },
            Action::PasteText(text) => match Clip::from_text(&text) {
                Some(clip) => self.paste(clip),
                None => self.notify(t("The clipboard contains no runes or outlines.")),
            },
            Action::Duplicate => {
                let tab = self.editor.current().cloned();
                match tab.filter(|tab| self.mode == Mode::Edit && !tab.selection.is_empty()) {
                    Some(tab) => {
                        let clip = self
                            .doc
                            .as_ref()
                            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
                            .and_then(|layer| Clip::from_layer(layer, &tab.selection, None));
                        if let Some(clip) = clip {
                            self.paste(clip);
                        }
                    }
                    None => self.duplicate_runes(),
                }
            }
            Action::DuplicateRune => self.duplicate_runes(),
            Action::AddSets => {
                if self.doc.is_some() {
                    self.modal = Modal::NewDocument(ui::dialogs::NewDocumentState::extend());
                }
            }
            Action::BuildComposites => self.build_composites(),
            Action::ShowProof => self.proof.open = self.doc.is_some() && !self.proof.open,
            Action::CheckFont => self.check.open = self.doc.is_some() && !self.check.open,
            Action::ShowHistory => self.history.open = self.doc.is_some() && !self.history.open,
            Action::Delete => {
                self.delete_selection();
            }
            Action::SelectAll => {
                if self.mode == Mode::Edit {
                    if let Some(doc) = &self.doc {
                        let tab = self.editor.current().cloned();
                        if let Some(tab) = tab {
                            let selection = doc
                                .layer(tab.rune_id, tab.layer_id)
                                .map(|layer| layer.full_selection())
                                .unwrap_or_default();
                            if let Some(tab) = self.editor.current_mut() {
                                tab.selection = selection;
                            }
                        }
                    }
                } else if let (Mode::Font, Some(doc)) = (self.mode, &self.doc) {
                    // Only what the filter shows; nobody expects Delete to
                    // reach runes that are out of sight.
                    self.font_view.selected = ui::fontview::visible_runes(&doc.font, &self.font_view);
                }
            }
            Action::Deselect => {
                if self.mode == Mode::Edit {
                    if let Some(tab) = self.editor.current_mut() {
                        tab.selection.clear();
                    }
                } else {
                    self.font_view.selected.clear();
                }
            }
            Action::ShowFontView => self.mode = Mode::Font,
            Action::ShowKerning => {
                self.ensure_kerning_selection();
                if self.doc.is_some() {
                    self.mode = Mode::Kerning;
                }
            }
            Action::ShowEditView => {
                let id = self.font_view.selected.first().copied().or_else(|| {
                    self.doc
                        .as_ref()
                        .and_then(|d| d.font.runes.first().map(|r| r.id))
                });
                if let Some(id) = id {
                    self.open_in_editor(id);
                }
            }
            Action::FontInfo => {
                if let Some(doc) = self.doc.as_ref() {
                    let state = ui::dialogs::FontInfoState::new(&doc.font);
                    self.modal = Modal::FontInfo(state);
                }
            }
            Action::Preferences => self.modal = Modal::Preferences,
            Action::Plugins => {
                if self.workspace_lite() {
                    self.notify(t("Plug-ins are available in Runes."));
                } else {
                    self.modal = Modal::Plugins(crate::plugins::PluginsState::new());
                }
            }
            Action::Handbook => {
                self.modal = Modal::Handbook(if self.workspace_lite() {
                    ui::dialogs::HandbookGuide::Lite
                } else {
                    ui::dialogs::HandbookGuide::Runes
                });
            }
            Action::About => self.modal = Modal::About,
            Action::Shortcuts => self.modal = Modal::Shortcuts,
            Action::NextTab => {
                if !self.editor.tabs.is_empty() {
                    self.editor.active = (self.editor.active + 1) % self.editor.tabs.len();
                }
            }
            Action::PrevTab => {
                if !self.editor.tabs.is_empty() {
                    self.editor.active =
                        (self.editor.active + self.editor.tabs.len() - 1) % self.editor.tabs.len();
                }
            }
            Action::CloseTab => {
                if self.mode == Mode::Edit {
                    let index = self.editor.active;
                    self.editor.close_tab(index);
                    if self.editor.tabs.is_empty() {
                        self.mode = Mode::Font;
                    }
                }
            }
            Action::ZoomIn => self.zoom_editor(1.25),
            Action::ZoomOut => self.zoom_editor(0.8),
            Action::ZoomFit => {
                if let Some(tab) = self.editor.current_mut() {
                    tab.zoom = 0.0;
                    tab.initialized = false;
                }
            }
            Action::ToggleMetrics => self.editor.show_metrics = !self.editor.show_metrics,
            Action::ToggleGrid => self.editor.show_grid = !self.editor.show_grid,
            Action::ToggleNodes => self.editor.show_nodes = !self.editor.show_nodes,
            Action::ReverseDirection => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let before = SelectionSnapshot {
                    rune_id: tab.rune_id,
                    layer_id: tab.layer_id,
                    paths: tab.selection.clone(),
                };
                let result = self.doc.as_mut().and_then(|doc| {
                    doc.reverse_path_directions(tab.rune_id, tab.layer_id, &tab.selection, before)
                });
                match result {
                    Some((count, selection)) => {
                        if let Some(tab) = self.editor.current_mut() {
                            tab.selection = selection;
                        }
                        self.notify(tr!(
                            "{} {}",
                            count,
                            t(tn(count, "contour reversed", "contours reversed"))
                        ));
                    }
                    None => self.notify(t("Nothing to reverse.")),
                }
            }
            Action::CorrectDirection => self.with_active_layer(|doc, rune, layer, _| {
                doc.correct_path_direction(rune, layer);
            }),
            Action::TidyPaths => self.with_active_layer(|doc, rune, layer, _| {
                doc.tidy_paths(rune, layer);
            }),
            Action::ClosePaths => self.with_active_layer(|doc, rune, layer, _| {
                doc.close_open_paths(rune, layer);
            }),
            Action::AddExtremes { force } => {
                self.with_active_layer(|doc, rune, layer, selection| {
                    let mut shapes: Vec<usize> =
                        selection.iter().map(|(shape, _)| *shape).collect();
                    shapes.sort_unstable();
                    shapes.dedup();
                    doc.add_extremes(rune, layer, &shapes, force);
                });
            }
            Action::Boolean(op) => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let shapes = self.boolean_shape_indices();
                if shapes.len() < 2 {
                    self.notify(t("Select at least two closed paths."));
                    return;
                }
                let before = SelectionSnapshot {
                    rune_id: tab.rune_id,
                    layer_id: tab.layer_id,
                    paths: tab.selection.clone(),
                };
                let result = self.doc.as_mut().and_then(|doc| {
                    doc.boolean_paths(tab.rune_id, tab.layer_id, &shapes, op, before)
                });
                let Some(result) = result else {
                    self.notify(t("The frontmost path does not overlap the other selected paths."));
                    return;
                };
                let selection: Vec<(usize, usize)> = self
                    .doc
                    .as_ref()
                    .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
                    .map(|layer| {
                        result
                            .iter()
                            .flat_map(|shape| {
                                let nodes = match layer.shapes.get(*shape) {
                                    Some(crate::model::Shape::Path { path }) => path.nodes.len(),
                                    _ => 0,
                                };
                                (0..nodes).map(move |node| (*shape, node))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(tab) = self.editor.current_mut() {
                    tab.selection = selection;
                }
                if result.is_empty() {
                    self.notify(t("The result is empty"));
                } else {
                    self.notify(t("Boolean operation applied"));
                }
            }
            Action::RemoveOverlap => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let before = SelectionSnapshot {
                    rune_id: tab.rune_id,
                    layer_id: tab.layer_id,
                    paths: tab.selection.clone(),
                };
                let selected = self.boolean_shape_indices();
                let result = self.doc.as_mut().and_then(|doc| {
                    doc.remove_overlap(tab.rune_id, tab.layer_id, &selected, before)
                });
                let result = result.unwrap_or_default();
                if result.is_empty() {
                    self.notify(t("No overlaps to remove."));
                    return;
                }
                let selection: Vec<(usize, usize)> = self
                    .doc
                    .as_ref()
                    .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
                    .map(|layer| {
                        result
                            .iter()
                            .flat_map(|shape| {
                                let nodes = match layer.shapes.get(*shape) {
                                    Some(crate::model::Shape::Path { path }) => path.nodes.len(),
                                    _ => 0,
                                };
                                (0..nodes).map(move |node| (*shape, node))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(tab) = self.editor.current_mut() {
                    tab.selection = selection;
                }
                self.notify(t("Remove Overlap applied"));
            }
            Action::FitCurve => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let before = SelectionSnapshot {
                    rune_id: tab.rune_id,
                    layer_id: tab.layer_id,
                    paths: tab.selection.clone(),
                };
                let count = self
                    .doc
                    .as_mut()
                    .map(|doc| doc.fit_curve(tab.rune_id, tab.layer_id, &tab.selection, before))
                    .unwrap_or(0);
                if count == 0 {
                    self.notify(t("Nothing to fit."));
                } else {
                    self.notify(tr!(
                        "{} {}",
                        count,
                        t(tn(count, "segment fitted", "segments fitted"))
                    ));
                }
            }
            Action::MakeNodeFirst => {
                if let Some((shape, node)) = self.make_node_first_target() {
                    let Some(tab) = self.editor.current().cloned() else {
                        return;
                    };
                    if let Some(doc) = self.doc.as_mut() {
                        if doc.make_node_first(tab.rune_id, tab.layer_id, shape, node) {
                            if let Some(tab) = self.editor.current_mut() {
                                tab.selection = vec![(shape, 0)];
                            }
                        }
                    }
                }
            }
            Action::DecomposeComponents => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let count = self
                    .doc
                    .as_mut()
                    .map(|doc| doc.decompose_components(tab.rune_id, tab.layer_id))
                    .unwrap_or(0);
                if count > 0 {
                    if let Some(tab) = self.editor.current_mut() {
                        tab.selection.clear();
                    }
                    self.notify(tr!(
                        "{} {} decomposed",
                        count,
                        t(tn(count, "component", "components"))
                    ));
                }
            }
            Action::CreateComponent => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                let result = self.doc.as_mut().and_then(|doc| {
                    doc.create_component_from_selection(tab.rune_id, tab.layer_id, &tab.selection)
                });
                if let Some((base, moved)) = result {
                    if let Some(tab) = self.editor.current_mut() {
                        tab.selection.clear();
                    }
                    self.notify(tr!(
                        "{} created from {} {}",
                        base,
                        moved,
                        t(tn(moved, "path", "paths"))
                    ));
                }
            }
            Action::AddRune => {
                if let Some(doc) = self.doc.as_mut() {
                    let id = doc.add_rune("newRune", None);
                    self.font_view.selected = vec![id];
                    self.notify(t("Rune added"));
                }
            }
            Action::AddBackupLayer => {
                if self.workspace_lite() {
                    self.notify(t("Layers are available in Runes."));
                } else if let Some(tab) = self.editor.current().cloned() {
                    if let Some(doc) = self.doc.as_mut() {
                        if let Some(layer) = doc.add_backup_layer(tab.rune_id) {
                            if let Some(tab) = self.editor.current_mut() {
                                tab.layer_id = layer;
                            }
                            self.notify(t("Backup layer added"));
                        }
                    }
                }
            }
            Action::AddColorLayer => {
                if self.workspace_lite() {
                    self.notify(t("Layers are available in Runes."));
                } else if let Some(tab) = self.editor.current().cloned() {
                    if let Some(doc) = self.doc.as_mut() {
                        if let Some(layer) = doc.add_color_layer(tab.rune_id) {
                            if let Some(tab) = self.editor.current_mut() {
                                tab.layer_id = layer;
                                tab.selection.clear();
                            }
                            self.notify(t("Color layer added"));
                        }
                    }
                }
            }
            Action::RemoveLayer => {
                if self.workspace_lite() {
                    self.notify(t("Layers are available in Runes."));
                } else if let Some(tab) = self.editor.current().cloned() {
                    let is_master = self
                        .doc
                        .as_ref()
                        .and_then(|d| d.layer(tab.rune_id, tab.layer_id))
                        .map(|l| l.kind == crate::model::LayerKind::Master)
                        .unwrap_or(true);
                    if is_master {
                        self.notify(t("Master layers cannot be removed"));
                    } else if let Some(doc) = self.doc.as_mut() {
                        if doc.remove_layer(tab.rune_id, tab.layer_id) {
                            let fallback = doc
                                .font
                                .runes
                                .iter()
                                .find(|r| r.id == tab.rune_id)
                                .and_then(|r| r.master_layer(doc.active_master))
                                .map(|l| l.id);
                            if let Some(tab) = self.editor.current_mut() {
                                tab.layer_id = fallback.unwrap_or(tab.layer_id);
                            }
                        }
                    }
                }
            }
            Action::CenterGlyph => {
                if let Some(tab) = self.editor.current_mut() {
                    tab.initialized = false;
                    tab.zoom = 0.0;
                }
            }
            Action::SaveWindowPreferences => self.prefs.save(),
        }
    }

    fn copy_selection(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.doc.as_ref() else { return };
        let (clip, message) = match self.mode {
            Mode::Edit => {
                let Some(tab) = self.editor.current() else {
                    return;
                };
                let clip = doc
                    .layer(tab.rune_id, tab.layer_id)
                    .and_then(|layer| Clip::from_layer(layer, &tab.selection, tab.anchor));
                (clip, t("Outlines copied").to_string())
            }
            Mode::Font => {
                let selected = self.font_view.selection_set();
                let runes: Vec<_> = doc
                    .font
                    .runes
                    .iter()
                    .filter(|rune| selected.contains(&rune.id))
                    .cloned()
                    .collect();
                let count = runes.len();
                let message = tr!("{} {} copied", count, t(tn(count, "rune", "runes")));
                ((count > 0).then_some(Clip::Runes(runes)), message)
            }
            _ => return,
        };
        if let Some(clip) = clip {
            ctx.copy_text(clip.to_text());
            self.clipboard = Some(clip);
            self.notify(message);
        }
    }

    fn paste(&mut self, clip: Clip) {
        let Some(doc) = self.doc.as_mut() else { return };
        match (self.mode, clip) {
            (Mode::Edit, clip) => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                if doc.is_locked(tab.rune_id, tab.layer_id) {
                    self.notify(t("This layer is locked."));
                    return;
                }
                let (shapes, anchors) = match clip {
                    Clip::Outline { shapes, anchors } => (shapes, anchors),
                    // Copied runes add what they draw in this master.
                    Clip::Runes(runes) => {
                        let master = doc.active_master;
                        let layers = || runes.iter().filter_map(|rune| rune.master_layer(master));
                        (
                            layers().flat_map(|layer| layer.shapes.clone()).collect(),
                            layers().flat_map(|layer| layer.anchors.clone()).collect(),
                        )
                    }
                };
                let selection = doc.paste_outline(tab.rune_id, tab.layer_id, &shapes, &anchors);
                if let Some(tab) = self.editor.current_mut() {
                    tab.selection = selection;
                    tab.anchor = None;
                }
            }
            (Mode::Font, Clip::Runes(runes)) => {
                let created = doc.paste_runes(&runes);
                let count = created.len();
                if count > 0 {
                    self.font_view.scroll_to = created.first().copied();
                    self.font_view.selected = created;
                    self.notify(tr!("{} {} pasted", count, t(tn(count, "rune", "runes"))));
                }
            }
            (Mode::Font, Clip::Outline { .. }) => {
                self.notify(t("Open a rune to paste outlines into it."));
            }
            _ => {}
        }
    }

    fn duplicate_runes(&mut self) {
        let ids = self.selected_or_current_rune_ids();
        let Some(doc) = self.doc.as_mut() else { return };
        let created = doc.duplicate_runes(&ids);
        if !created.is_empty() {
            self.mode = Mode::Font;
            self.font_view.scroll_to = created.first().copied();
            self.font_view.selected = created;
            self.notify(t("Rune duplicated"));
        }
    }

    fn build_composites(&mut self) {
        let ids = self.selected_or_current_rune_ids();
        // One rune on its own is rebuilt; of many, only empty ones are filled.
        let replace = ids.len() == 1;
        let Some(doc) = self.doc.as_mut() else { return };
        let report = doc.build_composites(&ids, replace);
        let message = if report.built > 0 {
            tr!("{} {} built", report.built, t(tn(report.built, "rune", "runes")))
        } else if report.missing.is_empty() {
            t("There is nothing to build here.").to_string()
        } else {
            tr!("Missing: {}", report.missing.join(", "))
        };
        self.notify(message);
        self.repair_editor_tabs();
    }

    fn delete_selection(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        match self.mode {
            Mode::Edit => {
                let guides = self.editor.tool == Tool::Guides;
                let Some(tab) = self.editor.current_mut() else {
                    return;
                };
                let (rune, layer) = (tab.rune_id, tab.layer_id);
                if doc.is_locked(rune, layer) {
                    self.notify(t("This layer is locked."));
                } else if let Some(index) = tab.guide.take().filter(|_| guides) {
                    if doc.remove_guide(rune, layer, index) {
                        self.notify(t("Guide deleted"));
                    }
                } else if let Some(index) = tab.anchor.take() {
                    if doc.remove_anchor(rune, layer, index) {
                        self.notify(t("Anchor deleted"));
                    }
                } else if !tab.selection.is_empty() {
                    let selection = std::mem::take(&mut tab.selection);
                    doc.delete_nodes(rune, layer, &selection);
                }
            }
            Mode::Font => {
                let selected = std::mem::take(&mut self.font_view.selected);
                let removed = doc.delete_runes(&selected);
                if removed > 0 {
                    self.notify(tr!("{} {} deleted", removed, t(tn(removed, "rune", "runes"))));
                }
                self.repair_editor_tabs();
            }
            _ => {}
        }
    }

    /// Unique selected shape indices that are closed paths.
    pub fn boolean_shape_indices(&self) -> Vec<usize> {
        let Some(tab) = self.editor.current() else {
            return Vec::new();
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return Vec::new();
        };
        let mut shapes: Vec<usize> = Vec::new();
        for (shape, _) in &tab.selection {
            if !shapes.contains(shape) {
                shapes.push(*shape);
            }
        }
        shapes.retain(|index| {
            matches!(
                layer.shapes.get(*index),
                Some(crate::model::Shape::Path { path }) if path.closed && path.nodes.len() >= 3
            )
        });
        shapes
    }

    pub fn boolean_ready(&self) -> bool {
        self.mode == Mode::Edit && self.boolean_shape_indices().len() >= 2
    }

    /// Remove Overlap works on the selected closed paths, or on every closed
    /// path of the active layer when the selection has none.
    pub fn remove_overlap_ready(&self) -> bool {
        if self.mode != Mode::Edit {
            return false;
        }
        let Some(tab) = self.editor.current() else {
            return false;
        };
        if !self.boolean_shape_indices().is_empty() {
            return true;
        }
        if !tab.selection.is_empty() {
            // A selection without closed paths has nothing to merge; do not
            // fall back to the whole layer behind the user's back.
            return false;
        }
        self.doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .map(|layer| {
                layer.shapes.iter().any(|shape| {
                    matches!(
                        shape,
                        crate::model::Shape::Path { path } if path.closed && path.nodes.len() >= 3
                    )
                })
            })
            .unwrap_or(false)
    }

    /// Selected contours that can meaningfully reverse direction. Closed paths
    /// report their winding; open paths have no fill orientation.
    pub fn path_direction_targets(&self) -> Vec<(usize, Option<bool>)> {
        if self.mode != Mode::Edit {
            return Vec::new();
        }
        let Some(tab) = self.editor.current() else {
            return Vec::new();
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return Vec::new();
        };
        let mut shapes: Vec<usize> = tab.selection.iter().map(|(shape, _)| *shape).collect();
        shapes.sort_unstable();
        shapes.dedup();
        shapes
            .into_iter()
            .filter_map(|index| match layer.shapes.get(index) {
                Some(crate::model::Shape::Path { path }) if path.can_reverse_direction() => {
                    Some((index, path.closed.then(|| path.signed_area() < 0.0)))
                }
                _ => None,
            })
            .collect()
    }

    pub fn path_direction_ready(&self) -> bool {
        !self.path_direction_targets().is_empty()
    }

    /// Fit Curve needs a selected segment, i.e. two adjacent nodes on a path
    /// with at least three nodes. Straight selections stay enabled (the command
    /// is a no-op without history) so the button remains a refit for an already
    /// smooth selection.
    pub fn fit_curve_ready(&self) -> bool {
        if self.mode != Mode::Edit {
            return false;
        }
        let Some(tab) = self.editor.current() else {
            return false;
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return false;
        };
        let mut by_shape: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (shape, node) in &tab.selection {
            by_shape.entry(*shape).or_default().push(*node);
        }
        by_shape.into_iter().any(|(index, mut nodes)| {
            nodes.sort_unstable();
            nodes.dedup();
            match layer.shapes.get(index) {
                Some(crate::model::Shape::Path { path }) if path.nodes.len() >= 3 => path
                    .segments()
                    .iter()
                    .any(|(from, to)| nodes.contains(from) && nodes.contains(to)),
                _ => false,
            }
        })
    }

    fn current_selection_snapshot(&self) -> Option<SelectionSnapshot> {
        let tab = self.editor.current()?;
        Some(SelectionSnapshot {
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            paths: tab.selection.clone(),
        })
    }

    fn apply_selection_snapshot(&mut self, selection: Option<SelectionSnapshot>) {
        let Some(selection) = selection else {
            return;
        };
        if let Some(tab) = self
            .editor
            .tabs
            .iter_mut()
            .find(|tab| tab.rune_id == selection.rune_id)
        {
            tab.layer_id = selection.layer_id;
            tab.selection = selection.paths;
        }
    }

    fn selected_path_count(&self) -> usize {
        let Some(tab) = self.editor.current() else {
            return 0;
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return 0;
        };
        let mut selected: Vec<usize> = tab.selection.iter().map(|(shape, _)| *shape).collect();
        selected.sort_unstable();
        selected.dedup();
        selected
            .iter()
            .filter(|index| {
                matches!(
                    layer.shapes.get(**index),
                    Some(crate::model::Shape::Path { .. })
                )
            })
            .count()
    }

    fn active_layer_has_components(&self) -> bool {
        let Some(tab) = self.editor.current() else {
            return false;
        };
        self.doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .map(|layer| {
                layer
                    .shapes
                    .iter()
                    .any(|shape| matches!(shape, crate::model::Shape::Component { .. }))
            })
            .unwrap_or(false)
    }

    /// The single selected node that can become a contour's start point.
    fn make_node_first_target(&self) -> Option<(usize, usize)> {
        let tab = self.editor.current()?;
        if tab.selection.len() != 1 {
            return None;
        }
        let (shape, node) = tab.selection[0];
        let layer = self.doc.as_ref()?.layer(tab.rune_id, tab.layer_id)?;
        match layer.shapes.get(shape)? {
            crate::model::Shape::Path { path }
                if path.closed && node > 0 && node < path.nodes.len() =>
            {
                Some((shape, node))
            }
            _ => None,
        }
    }

    fn with_active_layer(&mut self, f: impl FnOnce(&mut Document, u64, u64, &[(usize, usize)])) {
        let Some(tab) = self.editor.current().cloned() else {
            return;
        };
        let selection = tab.selection.clone();
        if let Some(doc) = self.doc.as_mut() {
            f(doc, tab.rune_id, tab.layer_id, &selection);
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

    pub fn show_menu(&mut self, ui: &mut egui::Ui) {
        let mut actions = Vec::new();
        let lite = self.workspace_lite();
        let recent = self.prefs.recent.clone();
        let mut boolean_hover = None;
        {
            let style = ui.style_mut();
            style.visuals.window_fill = surface::panel_raised();
            style.visuals.window_stroke = Stroke::NONE;
            style.visuals.menu_corner_radius = Radius::MD;
            style.visuals.popup_shadow = theme::shadow::popup();
            style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            style.visuals.widgets.hovered.weak_bg_fill = surface::hover();
            style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
            style.visuals.widgets.hovered.corner_radius = Radius::SM;
            style.visuals.widgets.open.weak_bg_fill = surface::selected();
            style.visuals.widgets.open.bg_stroke = Stroke::NONE;
            style.visuals.widgets.open.corner_radius = Radius::SM;
            style.spacing.item_spacing.x = theme::space::SM;
            style.spacing.button_padding = Vec2::new(theme::space::MD, theme::space::SM);
            style.spacing.menu_margin = egui::Margin::same(theme::space::SM as i8);
            style.spacing.interact_size.y = theme::theme_row_height();
        }
        egui::MenuBar::new().ui(ui, |ui| {
            let runes_menu = ui.menu_button(t("Runes"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Info, t("About Runes"), true).clicked() {
                    actions.push(Action::About);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Settings, t("Preferences…"), true).clicked() {
                    actions.push(Action::Preferences);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::Power, t("Quit Runes"), true).clicked() {
                    actions.push(Action::Quit);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.runes", runes_menu.response.rect);
            let file_menu = ui.menu_button(t("File"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Plus, t("New"), true).clicked() {
                    actions.push(Action::NewAscii);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::RuneSet, t("New from Rune Sets…"), true).clicked() {
                    actions.push(Action::NewFromSets);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::Folder, t("Open…\tCtrl+O"), true).clicked() {
                    actions.push(Action::OpenDialog);
                    ui.close();
                }
                let recent_response =
                    submenu_row(ui, Icon::Document, t("Open Recent"), !recent.is_empty(), |ui| {
                        menu_begin(ui);
                        for entry in &recent {
                            let file = entry
                                .path
                                .file_name()
                                .map(|name| name.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let row = format!("{}\t{}", entry.name, shorten(&file, 22));
                            let item = menu_icon_item(ui, Icon::FontFile, &row, true)
                                .on_hover_text(entry.path.display().to_string());
                            crate::ui::hits::record(
                                ui,
                                format!("menu.recent.{}", entry.name),
                                item.rect,
                            );
                            if item.clicked() {
                                actions.push(Action::OpenPath(entry.path.clone()));
                                ui.close();
                            }
                        }
                        ui.separator();
                        if menu_icon_item(ui, Icon::Trash, t("Clear Menu"), true).clicked() {
                            actions.push(Action::ClearRecent);
                            ui.close();
                        }
                    });
                crate::ui::hits::record(ui, "menu.recent", recent_response.rect);
                let import_response = submenu_row(ui, Icon::Import, t("Import"), true, |ui| {
                    menu_begin(ui);
                    if menu_icon_item(ui, Icon::FontFile, t("OpenType Font…"), true).clicked() {
                        actions.push(Action::ImportOpenType);
                        ui.close();
                    }
                    if !lite
                        && menu_icon_item(ui, Icon::FontFile, t("UFO Package…"), true).clicked()
                    {
                        actions.push(Action::ImportUfo);
                        ui.close();
                    }
                    if !lite
                        && menu_icon_item(ui, Icon::FontFile, t("Glyphs File…"), true).clicked()
                    {
                        actions.push(Action::ImportGlyphs);
                        ui.close();
                    }
                });
                if self.screenshot_menu.as_deref() == Some("file") {
                    // Documentation capture: open the submenu through the same
                    // menu state a hover or click would set.
                    let submenu = egui::containers::menu::SubMenu::id_from_widget_id(
                        import_response.id,
                    );
                    egui::containers::menu::MenuState::from_ui(ui, |state, _| {
                        state.open_item = Some(submenu);
                    });
                }
                if menu_icon_item(ui, Icon::Save, t("Save\tCtrl+S"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::Save);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Save, t("Save As…"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::SaveAs);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::Export, t("Export as SVG…"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::ExportSvg);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Export, t("Export as OpenType…"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::ExportFont);
                    ui.close();
                }
                if !lite {
                    if menu_icon_item(ui, Icon::Export, t("Export UFO…"), self.doc.is_some())
                        .clicked()
                    {
                        actions.push(Action::ExportUfo);
                        ui.close();
                    }
                }
                if menu_icon_item(ui, Icon::FontFile, t("Font Info…\tCtrl+I"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::FontInfo);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::Close, t("Close"), self.doc.is_some())
                    .clicked()
                {
                    actions.push(Action::CloseDocument);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.file", file_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "file",
                &file_menu.response,
                self.screenshot_menu.as_deref(),
            );
            let edit_menu = ui.menu_button(t("Edit"), |ui| {
                menu_begin(ui);
                let can_undo = self.doc.as_ref().map(|d| d.can_undo()).unwrap_or(false);
                if menu_icon_item(ui, Icon::Undo, t("Undo\tCtrl+Z"), can_undo)
                    .clicked()
                {
                    actions.push(Action::Undo);
                    ui.close();
                }
                let can_redo = self.doc.as_ref().map(|d| d.can_redo()).unwrap_or(false);
                if menu_icon_item(ui, Icon::Redo, t("Redo\tCtrl+Shift+Z"), can_redo)
                    .clicked()
                {
                    actions.push(Action::Redo);
                    ui.close();
                }
                ui.separator();
                let outlines = self.mode == Mode::Edit && self.editor.current().is_some();
                let cut_ready = match self.mode {
                    Mode::Edit => self.editor.current().is_some_and(|tab| {
                        !tab.selection.is_empty() || tab.anchor.is_some()
                    }),
                    Mode::Font => !self.font_view.selected.is_empty(),
                    _ => false,
                };
                let copy_ready = cut_ready || outlines;
                let paste_ready = self.doc.is_some() && (outlines || self.mode == Mode::Font);
                if menu_icon_item(ui, Icon::Cut, t("Cut\tCtrl+X"), cut_ready).clicked() {
                    actions.push(Action::Cut);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Copy, t("Copy\tCtrl+C"), copy_ready).clicked() {
                    actions.push(Action::Copy);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Paste, t("Paste\tCtrl+V"), paste_ready).clicked() {
                    actions.push(Action::Paste);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Duplicate, t("Duplicate\tCtrl+D"), copy_ready).clicked() {
                    actions.push(Action::Duplicate);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::SelectAll, t("Select All\tCtrl+A"), paste_ready).clicked() {
                    actions.push(Action::SelectAll);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Deselect, t("Deselect All"), cut_ready).clicked() {
                    actions.push(Action::Deselect);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Trash, t("Delete\tDel"), cut_ready).clicked() {
                    actions.push(Action::Delete);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.edit", edit_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "edit",
                &edit_menu.response,
                self.screenshot_menu.as_deref(),
            );
            let view_menu = ui.menu_button(t("View"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Grid, t("Font View\tCtrl+1"), true).clicked() {
                    actions.push(Action::ShowFontView);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Pencil, t("Edit View"), true).clicked() {
                    actions.push(Action::ShowEditView);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Kerning, t("Kerning\tCtrl+K"), true).clicked() {
                    actions.push(Action::ShowKerning);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::ZoomIn, t("Zoom In\tCtrl++"), true).clicked() {
                    actions.push(Action::ZoomIn);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::ZoomOut, t("Zoom Out\tCtrl+-"), true).clicked() {
                    actions.push(Action::ZoomOut);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Fit, t("Zoom to Fit\tCtrl+0"), true).clicked() {
                    actions.push(Action::ZoomFit);
                    ui.close();
                }
                ui.separator();
                if menu_icon_item(ui, Icon::Ruler, t("Show Metrics"), true).clicked() {
                    actions.push(Action::ToggleMetrics);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Grid, t("Show Grid"), true).clicked() {
                    actions.push(Action::ToggleGrid);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Node, t("Show Nodes"), true).clicked() {
                    actions.push(Action::ToggleNodes);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.view", view_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "view",
                &view_menu.response,
                self.screenshot_menu.as_deref(),
            );
            let rune_menu = ui.menu_button(t("Rune"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Plus, t("Add Rune"), true).clicked() {
                    actions.push(Action::AddRune);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::RuneSet, t("Add Rune Sets…"), self.doc.is_some()).clicked() {
                    actions.push(Action::AddSets);
                    ui.close();
                }
                let rune_ready = !self.selected_or_current_rune_ids().is_empty();
                if menu_icon_item(ui, Icon::Duplicate, t("Duplicate Rune"), rune_ready).clicked() {
                    actions.push(Action::DuplicateRune);
                    ui.close();
                }
                let compose = menu_icon_item(
                    ui,
                    Icon::CategoryMark,
                    t("Build from Components\tCtrl+Shift+D"),
                    rune_ready,
                )
                .on_hover_text(t(
                    "Puts accented letters together from a letter and its marks. Anchors decide where the marks go.",
                ));
                if compose.clicked() {
                    actions.push(Action::BuildComposites);
                    ui.close();
                }
                let create_component = menu_icon_item(ui, Icon::Component, t("Create Component from Selection"), self.mode == Mode::Edit && self.selected_path_count() > 0)
                    .on_hover_text(t(
                        "Move the selected paths into a new base rune and link it as a component",
                    ));
                crate::ui::hits::record(ui, "rune.create_component", create_component.rect);
                if create_component.clicked() {
                    actions.push(Action::CreateComponent);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::FontFile, t("Font Info…"), true).clicked() {
                    actions.push(Action::FontInfo);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.rune", rune_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "rune",
                &rune_menu.response,
                self.screenshot_menu.as_deref(),
            );
            if !lite {
                let layer_menu = ui.menu_button(t("Layer"), |ui| {
                    menu_begin(ui);
                    if menu_icon_item(ui, Icon::Duplicate, t("Add Backup Layer"), true).clicked() {
                        actions.push(Action::AddBackupLayer);
                        ui.close();
                    }
                    if menu_icon_item(ui, Icon::Palette, t("Add Color Layer"), true).clicked() {
                        actions.push(Action::AddColorLayer);
                        ui.close();
                    }
                    if menu_icon_item(ui, Icon::Trash, t("Remove Layer"), true).clicked() {
                        actions.push(Action::RemoveLayer);
                        ui.close();
                    }
                });
                crate::ui::hits::record(ui, "menu.layer", layer_menu.response.rect);
                maybe_open_screenshot_menu(
                    ui,
                    "layer",
                    &layer_menu.response,
                    self.screenshot_menu.as_deref(),
                );
            }
            let path_menu = ui.menu_button(t("Path"), |ui| {
                menu_begin(ui);
                let force = ui.input(|input| input.modifiers.alt);
                let label = if force {
                    t("Force Extremes")
                } else {
                    t("Add Extremes")
                };
                let add_extremes = menu_icon_item(ui, Icon::Node, label, self.mode == Mode::Edit)
                    .on_hover_text(t("Alt-click: also split very short segments"));
                crate::ui::hits::record(ui, "path.add_extremes", add_extremes.rect);
                if add_extremes.clicked() {
                    actions.push(Action::AddExtremes { force });
                    ui.close();
                }
                let make_first = menu_icon_item(
                    ui,
                    Icon::StartNode,
                    t("Make Node First"),
                    self.make_node_first_target().is_some(),
                );
                crate::ui::hits::record(ui, "path.make_node_first", make_first.rect);
                if make_first.clicked() {
                    actions.push(Action::MakeNodeFirst);
                    ui.close();
                }
                let decompose = menu_icon_item(ui, Icon::Decompose, t("Decompose Components"), self.active_layer_has_components())
                    .on_hover_text(t("Expand every component of the active layer into paths"));
                crate::ui::hits::record(ui, "path.decompose", decompose.rect);
                if decompose.clicked() {
                    actions.push(Action::DecomposeComponents);
                    ui.close();
                }
                let direction_ready = self.path_direction_ready();
                let reverse = menu_icon_item(ui, Icon::ReverseDirection, t("Reverse Direction"), direction_ready)
                    .on_hover_text(if direction_ready {
                        t("Flip the selected contours while keeping their geometry")
                    } else {
                        t("Select at least one path with two nodes.")
                    });
                crate::ui::hits::record(ui, "path.reverse_direction", reverse.rect);
                if reverse.clicked() {
                    actions.push(Action::ReverseDirection);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::CorrectDirection, t("Correct Path Direction"), true).clicked() {
                    actions.push(Action::CorrectDirection);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::FitCurve, t("Tidy up Paths"), true).clicked() {
                    actions.push(Action::TidyPaths);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::ClosePath, t("Close Open Paths"), true).clicked() {
                    actions.push(Action::ClosePaths);
                    ui.close();
                }
                ui.separator();
                ui.label(t("Boolean Operations"));
                let boolean_ready = self.boolean_ready();
                for (op, label, tip, hit) in [
                    (
                        BooleanOp::Union,
                        t("Union"),
                        t("Merge the frontmost selected path with the paths it overlaps"),
                        "union",
                    ),
                    (
                        BooleanOp::Subtract,
                        t("Subtract"),
                        t("Cut the frontmost selected path out of the paths beneath it"),
                        "subtract",
                    ),
                    (
                        BooleanOp::Intersect,
                        t("Intersect"),
                        t("Keep only what the frontmost selected path covers of the others"),
                        "intersect",
                    ),
                    (
                        BooleanOp::Exclude,
                        t("Exclude"),
                        t("Keep only where the frontmost path and the others do not overlap"),
                        "exclude",
                    ),
                ] {
                    let icon = match op {
                        BooleanOp::Union => Icon::BooleanUnion,
                        BooleanOp::Subtract => Icon::BooleanSubtract,
                        BooleanOp::Intersect => Icon::BooleanIntersect,
                        BooleanOp::Exclude => Icon::BooleanExclude,
                    };
                    let item = menu_icon_item(ui, icon, label, boolean_ready)
                        .on_hover_text(if boolean_ready {
                            tip
                        } else {
                            t("Select at least two closed paths.")
                        });
                    crate::ui::hits::record(ui, format!("path.{hit}"), item.rect);
                    if boolean_ready && item.hovered() {
                        boolean_hover = Some(op);
                    }
                    if item.clicked() {
                        actions.push(Action::Boolean(op));
                        ui.close();
                    }
                }
                let remove_ready = self.remove_overlap_ready();
                let remove = menu_icon_item(ui, Icon::RemoveOverlap, t("Remove Overlap"), remove_ready)
                    .on_hover_text(if remove_ready {
                        t("Merge overlapping contours into clean outlines")
                    } else {
                        t("Select at least one closed path.")
                    });
                crate::ui::hits::record(ui, "path.remove_overlap", remove.rect);
                if remove.clicked() {
                    actions.push(Action::RemoveOverlap);
                    ui.close();
                }
                let fit_ready = self.fit_curve_ready();
                let fit = menu_icon_item(ui, Icon::FitCurve, t("Fit Curve"), fit_ready)
                    .on_hover_text(if fit_ready {
                        t("Fit or refit the selected segments as smooth Bézier curves")
                    } else {
                        t("Select at least one segment (two adjacent nodes).")
                    });
                crate::ui::hits::record(ui, "path.fit_curve", fit.rect);
                if fit.clicked() {
                    actions.push(Action::FitCurve);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.path", path_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "path",
                &path_menu.response,
                self.screenshot_menu.as_deref(),
            );
            let window_menu = ui.menu_button(t("Window"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Home, t("Start Window"), true).clicked() {
                    self.mode = Mode::Start;
                    ui.close();
                }
                let ready = self.doc.is_some() && self.mode != Mode::Start;
                if menu_icon_item(ui, Icon::Text, t("Text Preview\tCtrl+Shift+T"), ready).clicked() {
                    actions.push(Action::ShowProof);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Check, t("Check Font"), ready).clicked() {
                    actions.push(Action::CheckFont);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Undo, t("History"), ready).clicked() {
                    actions.push(Action::ShowHistory);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::PanelLeft, t("Toggle Sidebar"), true).clicked() {
                    self.show_sidebar = !self.show_sidebar;
                    ui.close();
                }
                if menu_icon_item(ui, Icon::PanelRight, t("Toggle Inspector"), true).clicked() {
                    self.show_inspector = !self.show_inspector;
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Settings, t("Preferences…"), true).clicked() {
                    actions.push(Action::Preferences);
                    ui.close();
                }
                if !lite
                    && menu_icon_item(ui, Icon::Sparkle, t("Plugins…"), true).clicked()
                {
                    actions.push(Action::Plugins);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.window", window_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "window",
                &window_menu.response,
                self.screenshot_menu.as_deref(),
            );
            let help_menu = ui.menu_button(t("Help"), |ui| {
                menu_begin(ui);
                if menu_icon_item(ui, Icon::Book, t("Handbook"), true).clicked() {
                    actions.push(Action::Handbook);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Keyboard, t("Keyboard Shortcuts"), true).clicked() {
                    actions.push(Action::Shortcuts);
                    ui.close();
                }
                if menu_icon_item(ui, Icon::Info, t("About Runes"), true).clicked() {
                    actions.push(Action::About);
                    ui.close();
                }
            });
            crate::ui::hits::record(ui, "menu.help", help_menu.response.rect);
            maybe_open_screenshot_menu(
                ui,
                "help",
                &help_menu.response,
                self.screenshot_menu.as_deref(),
            );
            // The document name and its unsaved dot already stand in the
            // window title and the font header, so the bar ends here.
        });
        if let Some(op) = boolean_hover {
            self.editor.hover_boolean(op, ui.ctx());
        }
        self.actions.extend(actions);
    }

    fn keep_recovery_copy(&mut self, ctx: &egui::Context) {
        let Some(recovery) = self.recovery.as_mut() else {
            return;
        };
        if self.forced_quit {
            recovery.clear();
            return;
        }
        match &self.doc {
            // A drag in progress would be stored half done.
            Some(_) if self.editor.drag.is_some() => {}
            Some(doc) => {
                if let Some(wait) = recovery.update(doc) {
                    ctx.request_repaint_after(wait);
                }
            }
            None => recovery.clear(),
        }
    }

    /// Opens a file that is dropped on the window. An image becomes the
    /// tracing reference of the layer that is being drawn.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.first()?.path.clone());
        let Some(path) = dropped.filter(|_| matches!(self.modal, Modal::None)) else {
            return;
        };
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let is_image = matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp");
        if is_image && self.mode == Mode::Edit {
            self.load_background_image(path, ctx);
        } else if path.is_dir()
            || extension == "ufo"
            || crate::fileio::OPENABLE.contains(&extension.as_str())
        {
            self.request_open(path, ctx);
        } else {
            self.notify(t("Runes cannot open this kind of file."));
        }
    }

    fn load_background_image(&mut self, path: PathBuf, ctx: &egui::Context) {
        let Some(tab) = self.editor.current().cloned() else {
            return;
        };
        let path = path.to_string_lossy().to_string();
        if let Err(error) = self.background_images.get(ctx, &path) {
            self.notify(error);
            return;
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let mut image = crate::model::BackgroundImage::new(path);
        image.y = doc.font.master_at(doc.active_master).ascender;
        doc.set_background_image(tab.rune_id, tab.layer_id, Some(image));
        self.notify(t("Background image loaded"));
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
                egui::Frame::new()
                    .fill(theme::toast::fill())
                    .stroke(egui::Stroke::new(1.0_f32, theme::toast::border()))
                    .corner_radius(theme::Radius::FULL)
                    .shadow(theme::shadow::popup())
                    .inner_margin(egui::Margin::symmetric(theme::space::XL as i8, theme::space::MD as i8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(text)
                                .font(theme::font_medium(theme::type_scale::LABEL))
                                .color(theme::toast::text()),
                        );
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }

    fn show_icon_gallery(&self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(surface::paper())
                    .inner_margin(egui::Margin::same(theme::space::XXXL as i8)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(t("Icon audit"))
                        .font(theme::font_bold(theme::type_scale::DISPLAY))
                        .color(ink::text_strong()),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} · 24 px grid · drawn at 30 px for inspection",
                        Icon::ALL.len()
                    ))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                ui.add_space(theme::space::LG);
                egui::Grid::new("icon-gallery")
                    .num_columns(12)
                    .spacing(Vec2::new(8.0, 8.0))
                    .show(ui, |ui| {
                        for (index, icon) in Icon::ALL.iter().enumerate() {
                            if index > 0 && index % 12 == 0 {
                                ui.end_row();
                            }
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(100.0, 62.0), Sense::hover());
                            ui.painter().rect(
                                rect,
                                Radius::MD,
                                surface::panel_raised(),
                                Stroke::new(1.0_f32, surface::border_soft()),
                                egui::StrokeKind::Inside,
                            );
                            crate::icons::paint(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(rect.center().x, rect.top() + 26.0),
                                    Vec2::splat(28.0),
                                ),
                                *icon,
                                ink::text_strong(),
                                1.6,
                            );
                            ui.painter().text(
                                Pos2::new(rect.center().x, rect.bottom() - 10.0),
                                Align2::CENTER_CENTER,
                                icon.name(),
                                theme::font(theme::type_scale::MICRO),
                                ink::muted(),
                            );
                        }
                    });
            });
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_path.clone() else {
            return;
        };
        self.screenshot_frames += 1;
        if self.screenshot_frames > 2 && !self.screenshot_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.screenshot_requested = true;
            ctx.request_repaint();
        }
        let mut image = None;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::Screenshot { image: shot, .. } = event {
                    image = Some(shot.clone());
                }
            }
        });
        if let Some(image) = image {
            if !self.screenshot_saved {
                self.screenshot_saved = true;
                let [w, h] = image.size;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for pixel in &image.pixels {
                    rgba.extend_from_slice(&pixel.to_array());
                }
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8)
                {
                    Ok(()) => eprintln!("screenshot saved to {}", path.display()),
                    Err(error) => eprintln!("screenshot failed: {error}"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.screenshot_path.is_some() {
            ctx.request_repaint();
        }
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
            });

        ui::windows::show(self, ctx);
        ui::dialogs::show(self, ctx);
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

fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    match path.extension() {
        Some(existing) if existing.eq_ignore_ascii_case(extension) => path,
        _ => PathBuf::from(format!("{}.{}", path.display(), extension)),
    }
}

fn maybe_open_screenshot_menu(
    ui: &egui::Ui,
    name: &str,
    response: &egui::Response,
    requested: Option<&str>,
) {
    if requested == Some(name) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(response));
    }
}

impl RunesApp {
    /// The canvas context menu: the clipboard and the path commands that act
    /// on what was clicked, with the same conditions as in the menu bar.
    pub fn canvas_menu(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        menu_begin(ui);
        let selected = self
            .editor
            .current()
            .is_some_and(|tab| !tab.selection.is_empty() || tab.anchor.is_some());
        let paths = self.selected_path_count() > 0;
        let mut item = |ui: &mut egui::Ui, hit: &str, icon: Icon, label: &str, ready: bool, action: Action| {
            let response = menu_icon_item(ui, icon, label, ready);
            crate::ui::hits::record(ui, format!("canvas.menu.{hit}"), response.rect);
            if response.clicked() {
                actions.push(action);
                ui.close();
            }
        };
        item(ui, "cut", Icon::Cut, t("Cut\tCtrl+X"), selected, Action::Cut);
        item(ui, "copy", Icon::Copy, t("Copy\tCtrl+C"), true, Action::Copy);
        item(ui, "paste", Icon::Paste, t("Paste\tCtrl+V"), true, Action::Paste);
        item(ui, "duplicate", Icon::Duplicate, t("Duplicate\tCtrl+D"), true, Action::Duplicate);
        item(ui, "delete", Icon::Trash, t("Delete\tDel"), selected, Action::Delete);
        ui.separator();
        item(
            ui,
            "make_node_first",
            Icon::StartNode,
            t("Make Node First"),
            self.make_node_first_target().is_some(),
            Action::MakeNodeFirst,
        );
        item(
            ui,
            "reverse_direction",
            Icon::ReverseDirection,
            t("Reverse Direction"),
            self.path_direction_ready(),
            Action::ReverseDirection,
        );
        item(ui, "add_extremes", Icon::Node, t("Add Extremes"), true, Action::AddExtremes { force: false });
        item(ui, "remove_overlap", Icon::RemoveOverlap, t("Remove Overlap"), self.remove_overlap_ready(), Action::RemoveOverlap);
        item(
            ui,
            "create_component",
            Icon::Component,
            t("Create Component from Selection"),
            paths,
            Action::CreateComponent,
        );
        item(
            ui,
            "decompose",
            Icon::Decompose,
            t("Decompose Components"),
            self.active_layer_has_components(),
            Action::DecomposeComponents,
        );
        ui.separator();
        item(ui, "select_all", Icon::SelectAll, t("Select All\tCtrl+A"), true, Action::SelectAll);
        item(ui, "deselect", Icon::Deselect, t("Deselect All"), selected, Action::Deselect);
    }
}

pub(crate) fn menu_begin(ui: &mut egui::Ui) {
    ui.set_width(theme::menu_width());
    ui.spacing_mut().item_spacing.y = theme::space::XXS;
}

/// A menu row that opens a submenu: icon, label and a chevron, drawn like
/// the other rows. A disabled row shows faint and opens nothing.
fn submenu_row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    enabled: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let size = Vec2::new(ui.available_width(), theme::theme_row_height());
    let response = if enabled {
        egui::containers::menu::SubMenuButton::from_button(egui::Button::new("").min_size(size))
            .ui(ui, add_contents)
            .0
    } else {
        ui.allocate_exact_size(size, egui::Sense::hover()).1
    };
    let row = response.rect;
    let color = if !enabled {
        ink::faint()
    } else if response.hovered() || response.has_focus() {
        ink::text_strong()
    } else {
        ink::text()
    };
    crate::icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(row.left() + theme::space::XL, row.center().y),
            Vec2::splat(theme::space::XL),
        ),
        icon,
        color,
        1.5,
    );
    ui.painter().text(
        Pos2::new(row.left() + theme::space::XXXL, row.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_medium(theme::type_scale::BODY),
        color,
    );
    crate::icons::paint(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(row.right() - theme::space::MD - theme::space::XS, row.center().y),
            Vec2::splat(theme::space::XL),
        ),
        Icon::ChevronRight,
        ink::faint(),
        1.5,
    );
    response
}

/// Cuts `text` to `max_chars` characters, ending it with an ellipsis.
fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let kept: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

pub(crate) fn menu_icon_item(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    enabled: bool,
) -> egui::Response {
    menu_row(ui, Some(icon), text, enabled)
}

fn menu_row(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    text: &str,
    enabled: bool,
) -> egui::Response {
    let (label, shortcut) = text.split_once('\t').unwrap_or((text, ""));
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), theme::theme_row_height()),
        sense,
    );
    crate::ui::hits::record(ui, label, rect);
    let hovered = enabled && response.hovered();
    let focused = enabled && response.has_focus();
    let pressed = enabled && response.is_pointer_button_down_on();
    let painter = ui.painter();
    if focused || pressed {
        painter.rect_filled(rect, Radius::SM, surface::selected());
    } else if hovered {
        painter.rect_filled(rect, Radius::SM, surface::field());
    }
    let color = if !enabled {
        ink::faint()
    } else if focused || pressed || hovered {
        ink::text_strong()
    } else {
        ink::text()
    };
    let label_x = if icon.is_some() {
        rect.left() + theme::space::XXXL
    } else {
        rect.left() + theme::space::MD
    };
    if let Some(icon) = icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + theme::space::XL, rect.center().y),
            Vec2::splat(theme::space::XL),
        );
        crate::icons::paint(painter, icon_rect, icon, color, 1.5);
    }
    painter.text(
        Pos2::new(label_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_medium(theme::type_scale::BODY),
        color,
    );
    if !shortcut.is_empty() {
        let galley = painter.layout_no_wrap(
            shortcut.to_owned(),
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
        painter.galley(
            Pos2::new(
                rect.right() - theme::space::MD - galley.size().x,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            ink::faint(),
        );
    }
    response
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        })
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
