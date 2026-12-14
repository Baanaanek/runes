//! Keyboard shortcuts and the dispatch of every `Action`.

use super::*;

impl RunesApp {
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
            if input.consume_key(Modifiers::COMMAND, Key::L) {
                actions.push(Action::ShowLigatures);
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
                    (Key::C, Corner),
                    (Key::F, Serif),
                    (Key::T, Rotate),
                    (Key::S, Scale),
                    (Key::M, Measure),
                    (Key::Z, Zoom),
                    (Key::H, Hand),
                    (Key::A, Anchor),
                    (Key::G, Guides),
                    (Key::X, Pixel),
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

    /// Whether the active drawing has an outline a filter dialog can work on.
    /// Runes Lite hides the outline filters.
    pub(crate) fn filter_ready(&self) -> bool {
        self.mode == Mode::Edit
            && !self.workspace_lite()
            && self.doc.as_ref().is_some_and(|doc| {
                self.editor.current().is_some_and(|tab| {
                    !doc.is_locked(tab.rune_id, tab.layer_id)
                        && doc.layer(tab.rune_id, tab.layer_id).is_some_and(|layer| {
                            layer
                                .shapes
                                .iter()
                                .any(|shape| matches!(shape, crate::model::Shape::Path { .. }))
                        })
                })
            })
    }

    /// The part of a tab's selection that still exists in its layer.
    fn valid_selection_of(&self, tab: &crate::app::Tab) -> Vec<(usize, usize)> {
        self.doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .map(|layer| layer.valid_selection(&tab.selection))
            .unwrap_or_default()
    }

    /// Runs an outline filter on the active drawing as one undo step.
    pub(crate) fn apply_filter_now(&mut self, filter: crate::edits::Filter) -> bool {
        let Some(tab) = self.editor.current().cloned() else {
            return false;
        };
        // A selection left over from a drawing that changed since would
        // otherwise make the filter skip everything instead of using it all.
        let selection = self.valid_selection_of(&tab);
        let Some(doc) = self.doc.as_mut() else {
            return false;
        };
        let result = doc.apply_filter(tab.rune_id, tab.layer_id, &selection, filter);
        let Some(result) = result else {
            return false;
        };
        if let Some(tab) = self.editor.current_mut() {
            tab.selection = if selection.is_empty() {
                Vec::new()
            } else {
                result
            };
            tab.anchor = None;
        }
        true
    }

    /// Slants the active drawing around the baseline as one undo step.
    pub(crate) fn apply_slant(&mut self, degrees: f64) -> bool {
        let Some(tab) = self.editor.current().cloned() else {
            return false;
        };
        let selection = self.valid_selection_of(&tab);
        let angle = degrees.clamp(-80.0, 80.0);
        let Some(doc) = self.doc.as_mut() else {
            return false;
        };
        doc.named(StepName::filter("Slant"), |doc| {
            doc.transform_selected(tab.rune_id, tab.layer_id, &selection, None, |_| {
                crate::filters::slant(angle)
            })
        })
    }

    pub(super) fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::NewAscii => self.request_pending(PendingAction::NewAscii, ctx),
            Action::NewSample => self.request_pending(PendingAction::NewSample, ctx),
            Action::NewFromSets => self.request_pending(PendingAction::NewFromSets, ctx),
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
            Action::CloseDocument => self.request_pending(PendingAction::CloseDocument, ctx),
            Action::Quit => self.request_pending(PendingAction::Quit, ctx),
            Action::ExportSvg => self.export_svg(),
            Action::ExportUfo => self.export_ufo(),
            Action::ImportOpenType => self.request_pending(PendingAction::ImportOpenType, ctx),
            Action::ImportUfo => self.request_pending(PendingAction::ImportUfo, ctx),
            Action::ImportGlyphs => self.request_pending(PendingAction::ImportGlyphs, ctx),
            Action::OffsetCurve => {
                if !self.filter_ready() {
                    self.notify(t("Select a drawing with outlines first."));
                    return;
                }
                let state = ui::dialogs::OffsetCurveState::new(self.filter_values.offset_curve);
                self.modal = Modal::OffsetCurve(state);
            }
            Action::RoundCorners => {
                if !self.filter_ready() {
                    self.notify(t("Select a drawing with outlines first."));
                    return;
                }
                self.modal = Modal::RoundCorners(ui::dialogs::RoundCornersState {
                    radius: self.filter_values.radius,
                });
            }
            Action::Simplify => {
                if !self.filter_ready() {
                    self.notify(t("Select a drawing with outlines first."));
                    return;
                }
                self.modal = Modal::Simplify(ui::dialogs::SimplifyState {
                    tolerance: self.filter_values.tolerance,
                });
            }
            Action::Slant => {
                if !self.filter_ready() {
                    self.notify(t("Select a drawing with outlines first."));
                    return;
                }
                self.modal = Modal::Slant(ui::dialogs::SlantState {
                    angle: self.filter_values.slant,
                });
            }
            Action::Stroke => {
                if !self.filter_ready() {
                    self.notify(t("Select a drawing with outlines first."));
                    return;
                }
                self.modal = Modal::Stroke(ui::dialogs::StrokeState {
                    width: self.filter_values.stroke,
                    cap: self.filter_values.cap,
                });
            }
            Action::ExportFont => {
                if let Some(doc) = &self.doc {
                    let state = ui::dialogs::ExportFontState::new(&doc.font, doc.active_master);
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
                    Mode::Edit => self
                        .editor
                        .current()
                        .is_some_and(|tab| !tab.selection.is_empty() || tab.anchor.is_some()),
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
                    self.font_view.selected =
                        ui::fontview::visible_runes(&doc.font, &self.font_view);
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
            Action::ShowLigatures => {
                if self.doc.is_some() {
                    self.mode = Mode::Ligatures;
                }
            }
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
                self.modal =
                    Modal::Handbook(ui::dialogs::HandbookState::new(if self.workspace_lite() {
                        ui::dialogs::HandbookGuide::Lite
                    } else {
                        ui::dialogs::HandbookGuide::Runes
                    }));
            }
            Action::About => self.modal = Modal::About,
            Action::CheckForUpdates => {
                self.updater.check(ctx, false);
                self.modal = Modal::Updates;
            }
            Action::DownloadUpdate => {
                if let crate::update::Status::Available(release) = self.updater.status() {
                    if crate::update::installs_itself() && release.installer.is_some() {
                        self.updater.download(ctx, release);
                    } else {
                        ctx.open_url(egui::OpenUrl::new_tab(release.page));
                    }
                }
            }
            Action::InstallUpdate(path) => {
                self.request_pending(PendingAction::InstallUpdate(path), ctx)
            }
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
                    self.notify(t(
                        "The frontmost path does not overlap the other selected paths.",
                    ));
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
}
