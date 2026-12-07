//! Opening, saving, importing and exporting documents, including the
//! unsaved-changes guard, recovery copies and dropped files.

use super::*;

impl RunesApp {
    pub fn new_ascii_document(&mut self) {
        let mut font = Font::new(t("Untitled"));
        glyphsets::apply_sets(&mut font, &["basic-latin".to_string()]);
        self.adopt(Document::new(font));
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
        self.recent_fonts
            .insert(path.to_path_buf(), Some(font.clone()));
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

    pub(super) fn request_pending(&mut self, action: PendingAction, ctx: &egui::Context) {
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
            PendingAction::InstallUpdate(path) => match crate::update::start_installer(&path) {
                Ok(()) => {
                    self.forced_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(error) => {
                    self.modal = Modal::Updates;
                    self.notify(tr!("The installer could not be started: {}", error));
                }
            },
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
        match crate::ufo::import_reporting(path) {
            Ok((font, warnings)) => {
                let name = font.family_name.clone();
                self.remember_import(path, &font);
                let mut doc = Document::new(font);
                doc.mark_dirty();
                self.adopt(doc);
                match warnings.first() {
                    None => self.notify(tr!("{} imported from UFO", name)),
                    Some(first) => self.notify(tr!(
                        "{} imported from UFO with {} warnings. {}",
                        name,
                        warnings.len(),
                        first
                    )),
                }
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
        match crate::glyphs::import_reporting(path) {
            Ok((font, warnings)) => {
                let name = font.family_name.clone();
                self.remember_import(path, &font);
                let mut doc = Document::new(font);
                doc.mark_dirty();
                self.adopt(doc);
                match warnings.first() {
                    None => self.notify(tr!("{} imported from Glyphs", name)),
                    Some(first) => self.notify(tr!(
                        "{} imported from Glyphs with {} warnings. {}",
                        name,
                        warnings.len(),
                        first
                    )),
                }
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

    pub(super) fn keep_recovery_copy(&mut self, ctx: &egui::Context) {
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
    pub(super) fn handle_dropped_files(&mut self, ctx: &egui::Context) {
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

    pub(super) fn load_background_image(&mut self, path: PathBuf, ctx: &egui::Context) {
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
}

fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    match path.extension() {
        Some(existing) if existing.eq_ignore_ascii_case(extension) => path,
        _ => PathBuf::from(format!("{}.{}", path.display(), extension)),
    }
}
