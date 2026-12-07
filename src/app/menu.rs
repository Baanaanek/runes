//! The menu bar, the canvas context menu and the shared menu rows.

use super::*;

impl RunesApp {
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
                if menu_icon_item(ui, Icon::Import, t("Check for Updates…"), true).clicked() {
                    actions.push(Action::CheckForUpdates);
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
                if menu_icon_item(ui, Icon::Component, t("Ligatures\tCtrl+L"), true).clicked() {
                    actions.push(Action::ShowLigatures);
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
                        t("Merge all selected paths into one shape"),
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
            // Runes Lite hides the outline filters.
            if !lite {
                let filter_menu = ui.menu_button(t("Filter"), |ui| {
                    menu_begin(ui);
                    let ready = self.filter_ready();
                    let mut item = |ui: &mut egui::Ui, hit: &str, icon: Icon, label: &str, tip: &str, action: Action| {
                        let response = menu_icon_item(ui, icon, label, ready).on_hover_text(
                            if ready { tip } else { t("Select a drawing with outlines first.") },
                        );
                        crate::ui::hits::record(ui, format!("menu.filter.{hit}"), response.rect);
                        if response.clicked() {
                            actions.push(action);
                            ui.close();
                        }
                    };
                    item(
                        ui,
                        "offset_curve",
                        Icon::Sparkle,
                        t("Offset Curve…"),
                        t("Changes the thickness of stems horizontally and vertically"),
                        Action::OffsetCurve,
                    );
                    item(
                        ui,
                        "round_corners",
                        Icon::RoundCorner,
                        t("Round Corners…"),
                        t("Rounds the selected corners, or all of them"),
                        Action::RoundCorners,
                    );
                    item(
                        ui,
                        "simplify",
                        Icon::Tidy,
                        t("Simplify…"),
                        t("Removes nodes; the outline may move by this distance"),
                        Action::Simplify,
                    );
                    item(
                        ui,
                        "slant",
                        Icon::Rotate,
                        t("Slant…"),
                        t("Leans the drawing to the right around the baseline"),
                        Action::Slant,
                    );
                    item(
                        ui,
                        "stroke",
                        Icon::LineCapRound,
                        t("Stroke…"),
                        t("Turns contours into strokes of this width"),
                        Action::Stroke,
                    );
                });
                crate::ui::hits::record(ui, "menu.filter", filter_menu.response.rect);
                maybe_open_screenshot_menu(
                    ui,
                    "filter",
                    &filter_menu.response,
                    self.screenshot_menu.as_deref(),
                );
            }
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
                if menu_icon_item(ui, Icon::Import, t("Check for Updates…"), true).clicked() {
                    actions.push(Action::CheckForUpdates);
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

    /// The canvas context menu: the clipboard and the path commands that act
    /// on what was clicked, with the same conditions as in the menu bar.
    pub fn canvas_menu(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        menu_begin(ui);
        let selected = self
            .editor
            .current()
            .is_some_and(|tab| !tab.selection.is_empty() || tab.anchor.is_some());
        let paths = self.selected_path_count() > 0;
        let mut item =
            |ui: &mut egui::Ui, hit: &str, icon: Icon, label: &str, ready: bool, action: Action| {
                let response = menu_icon_item(ui, icon, label, ready);
                crate::ui::hits::record(ui, format!("canvas.menu.{hit}"), response.rect);
                if response.clicked() {
                    actions.push(action);
                    ui.close();
                }
            };
        item(
            ui,
            "cut",
            Icon::Cut,
            t("Cut\tCtrl+X"),
            selected,
            Action::Cut,
        );
        item(
            ui,
            "copy",
            Icon::Copy,
            t("Copy\tCtrl+C"),
            true,
            Action::Copy,
        );
        item(
            ui,
            "paste",
            Icon::Paste,
            t("Paste\tCtrl+V"),
            true,
            Action::Paste,
        );
        item(
            ui,
            "duplicate",
            Icon::Duplicate,
            t("Duplicate\tCtrl+D"),
            true,
            Action::Duplicate,
        );
        item(
            ui,
            "delete",
            Icon::Trash,
            t("Delete\tDel"),
            selected,
            Action::Delete,
        );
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
        item(
            ui,
            "add_extremes",
            Icon::Node,
            t("Add Extremes"),
            true,
            Action::AddExtremes { force: false },
        );
        item(
            ui,
            "remove_overlap",
            Icon::RemoveOverlap,
            t("Remove Overlap"),
            self.remove_overlap_ready(),
            Action::RemoveOverlap,
        );
        // Runes Lite hides the outline filters, here as in the menu bar.
        if !self.workspace_lite() {
            ui.separator();
            let filters = self.filter_ready();
            item(
                ui,
                "offset_curve",
                Icon::Sparkle,
                t("Offset Curve…"),
                filters,
                Action::OffsetCurve,
            );
            item(
                ui,
                "round_corners",
                Icon::RoundCorner,
                t("Round Corners…"),
                filters,
                Action::RoundCorners,
            );
            item(
                ui,
                "simplify",
                Icon::Tidy,
                t("Simplify…"),
                filters,
                Action::Simplify,
            );
            item(
                ui,
                "slant",
                Icon::Rotate,
                t("Slant…"),
                filters,
                Action::Slant,
            );
            item(
                ui,
                "stroke",
                Icon::LineCapRound,
                t("Stroke…"),
                filters,
                Action::Stroke,
            );
        }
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
        item(
            ui,
            "select_all",
            Icon::SelectAll,
            t("Select All\tCtrl+A"),
            true,
            Action::SelectAll,
        );
        item(
            ui,
            "deselect",
            Icon::Deselect,
            t("Deselect All"),
            selected,
            Action::Deselect,
        );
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
            Pos2::new(
                row.right() - theme::space::MD - theme::space::XS,
                row.center().y,
            ),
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

fn menu_row(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, enabled: bool) -> egui::Response {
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
    response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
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
