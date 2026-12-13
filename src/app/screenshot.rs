//! Screenshot scenes (`RUNES_VIEW`) and the icon gallery used to
//! produce documentation images.

use super::*;

impl RunesApp {
    pub(super) fn prepare_screenshot_scene(&mut self) {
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
        if view == "sample" || view == "sample-edit" || view == "pixel-edit" {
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
            if view == "pixel-edit" {
                // The pixel tool in front and the raster preview on.
                if let Some(id) = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.font.rune_by_name("a").map(|r| r.id))
                {
                    self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                    self.mode = Mode::Edit;
                }
                self.editor.set_tool(Tool::Pixel);
                self.editor.pixel_preview = Some(16);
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
                    for layer in font
                        .runes
                        .iter_mut()
                        .filter_map(|rune| rune.master_layer_mut(bold))
                    {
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
                let o = doc
                    .font
                    .rune_by_name("o")
                    .map(|rune| (rune.id, rune.layers[0].id));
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
                    doc.edit_layer_as(
                        StepName::new("Move"),
                        rune,
                        layer,
                        shapes(|path| {
                            for node in &mut path.nodes {
                                node.pos = node.pos.add(crate::model::P::new(20.0, 0.0));
                            }
                        }),
                    );
                    doc.edit_layer_as(
                        StepName::filter("Offset Curve"),
                        rune,
                        layer,
                        shapes(|path| {
                            *path = crate::filters::offset_path(path, 12.0);
                        }),
                    );
                    doc.edit_layer_as(
                        StepName::new("Reverse Direction"),
                        rune,
                        layer,
                        shapes(|path| {
                            path.reverse_direction();
                        }),
                    );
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
        if view == "serifs" {
            // Serifs at every corner of the A that stands on the base line,
            // with the tool and its Inspector section.
            let doc = self.doc.as_mut().unwrap();
            let serif = doc.add_serif_rune();
            if let Some((id, layer)) = doc
                .font
                .rune_by_name("A")
                .map(|rune| (rune.id, rune.layers[0].clone()))
            {
                let corners: Vec<(usize, usize)> = match layer.shapes.first() {
                    Some(crate::model::Shape::Path { path }) => (0..path.nodes.len())
                        .filter(|node| path.nodes[*node].pos.y.abs() < 1.0)
                        .map(|node| (0, node))
                        .collect(),
                    _ => Vec::new(),
                };
                doc.attach_serif(id, layer.id, &corners, &serif);
                self.editor.serif = Some(serif);
                self.editor.open_rune(self.doc.as_ref().unwrap(), id);
                self.editor.set_tool(Tool::Serif);
                self.editor
                    .select(corners.first().copied().into_iter().collect());
            }
            self.mode = Mode::Edit;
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
                            crate::model::Hint::new(
                                crate::model::HintAxis::Horizontal,
                                309.0,
                                82.0,
                            ),
                        );
                    }
                    self.screenshot_scroll_inspector = Some(610.0);
                } else {
                    let color = self.doc.as_mut().and_then(|doc| doc.add_color_layer(id));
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
                    doc.font
                        .set_kerning_entry(crate::model::KerningPair::group_pair(
                            "Round", "Round", -40.0,
                        ));
                    self.kerning.left = Some(t_id);
                    self.kerning.right = Some(o_id);
                    self.kerning.selected =
                        doc.font.kerning.iter().position(|pair| {
                            pair.left == "T" && pair.right == "o" && !pair.is_group()
                        });
                }
            }
            self.mode = Mode::Kerning;
        }
        if view == "kerning-default" {
            if let Some(doc) = self.doc.as_mut() {
                doc.font.default_kerning = -10.0;
                self.kerning.left = doc.font.rune_by_name("H").map(|rune| rune.id);
                self.kerning.right = doc.font.rune_by_name("I").map(|rune| rune.id);
            }
            self.mode = Mode::Kerning;
        }
        if view == "kerning-groups" {
            if let Some(doc) = self.doc.as_mut() {
                for rune in doc.font.runes.iter_mut() {
                    match rune.name.as_str() {
                        "H" | "I" | "L" | "E" => rune.right_group = "H".to_string(),
                        "o" => rune.right_group = "o".to_string(),
                        _ => {}
                    }
                }
                self.kerning.picked = doc
                    .font
                    .rune_by_name("T")
                    .map(|rune| vec![rune.id])
                    .unwrap_or_default();
            }
            self.kerning.tab = KerningTab::Groups;
            self.mode = Mode::Kerning;
        }
        if view == "ligatures" {
            if let Some(doc) = self.doc.as_mut() {
                let parts: Vec<String> = ["T", "o"].iter().map(|name| name.to_string()).collect();
                doc.add_ligature("T_o", &parts);
                let ids: Vec<Option<u64>> = ["L", "o"]
                    .iter()
                    .map(|name| doc.font.rune_by_name(name).map(|rune| rune.id))
                    .collect();
                self.ligatures.parts = ids;
                self.ligatures.slot = 1;
            }
            self.mode = Mode::Ligatures;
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
        if view == "offset-curve" {
            // The Offset Curve dialog over the o, with round corners chosen.
            if let Some(id) = self
                .doc
                .as_ref()
                .and_then(|d| d.font.runes.iter().find(|r| r.name == "o").map(|r| r.id))
            {
                self.editor.open_rune(self.doc.as_ref().unwrap(), id);
            }
            self.mode = Mode::Edit;
            let mut settings = self.filter_values.offset_curve;
            settings.join = crate::filters::Join::Round;
            self.modal = Modal::OffsetCurve(ui::dialogs::OffsetCurveState::new(settings));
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
        if view == "updates-live" {
            // The dialog shows the result of the real check started in `RunesApp::new`.
            self.modal = Modal::Updates;
        }
        if view == "updates" {
            // A made-up newer release; captures never go online.
            let next = crate::update::Version::current();
            let version = crate::update::Version(next.0, next.1 + 1, 0);
            self.updater = crate::update::Updater::showing(crate::update::Status::Available(
                crate::update::Release {
                    version,
                    page: crate::update::RELEASES_PAGE.to_string(),
                    installer: Some(crate::update::Installer {
                        name: format!("Runes-Setup-{version}.exe"),
                        url: String::new(),
                        size: 0,
                    }),
                },
            ));
            self.modal = Modal::Updates;
        }
        if view == "handbook" {
            self.modal = Modal::Handbook(ui::dialogs::HandbookState::new(
                ui::dialogs::HandbookGuide::Runes,
            ));
        }
        if view == "handbook-lite" {
            self.prefs.workspace = WorkspaceMode::Lite;
            if let Some(doc) = self.doc.as_mut() {
                doc.active_master = 0;
            }
            self.modal = Modal::Handbook(ui::dialogs::HandbookState::new(
                ui::dialogs::HandbookGuide::Lite,
            ));
        }
        if view == "unsaved" {
            if let Some(doc) = self.doc.as_mut() {
                doc.touch();
            }
            self.modal = Modal::UnsavedChanges;
        }
    }

    pub(super) fn show_icon_gallery(&self, ctx: &egui::Context) {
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

    pub(super) fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_path.clone() else {
            return;
        };
        // A live update check has to answer before the picture is taken.
        if self.updater.busy() {
            ctx.request_repaint();
            return;
        }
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
