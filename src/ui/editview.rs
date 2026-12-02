//! Edit View: drawing and node editing on a metrics canvas.

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Margin, Pos2, Rect, Sense,
    Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp, Tool};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{
    ComponentSemantic, Font, Guide, GuideAxis, Layer, Master, RPath, Shape, VerticalMetric, P,
};
use crate::render::{self, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::ui::widgets;

pub enum Drag {
    Node {
        start: P,
        snapshot: bool,
    },
    Handle {
        shape: usize,
        node: usize,
        outgoing: bool,
        snapshot: bool,
    },
    Marquee {
        start: P,
        additive: bool,
    },
    Primitive {
        start: P,
        snapshot: bool,
    },
    Pan {
        start: Pos2,
        center: P,
    },
    Measure {
        start: P,
    },
    Rotate {
        origin: P,
        start_angle: f32,
        base: Vec<((usize, usize), P)>,
        snapshot: bool,
    },
    Scale {
        origin: P,
        start_dist: f32,
        base: Vec<((usize, usize), P)>,
        snapshot: bool,
    },
    PenDrag {
        shape: usize,
        node: usize,
        snapshot: bool,
    },
    Metric {
        edge: MetricEdge,
        start: P,
        start_width: f64,
        start_lsb: f64,
        snapshot: bool,
    },
    Anchor {
        index: usize,
        snapshot: bool,
    },
    Guide {
        index: usize,
        snapshot: bool,
    },
    VerticalMetric {
        metric: VerticalMetric,
        start: P,
        start_value: f64,
        snapshot: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MetricEdge {
    Left,
    Right,
}

/// Immutable snapshot of a tab for drawing and hit testing.
pub struct ViewTab {
    pub rune_id: u64,
    pub layer_id: u64,
    pub zoom: f32,
    pub center: P,
    pub selection: Vec<(usize, usize)>,
    pub anchor: Option<usize>,
    pub guide: Option<usize>,
}

impl ViewTab {
    fn from_tab(tab: &crate::app::Tab) -> Self {
        Self {
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            zoom: tab.zoom,
            center: tab.center,
            selection: tab.selection.clone(),
            anchor: tab.anchor,
            guide: tab.guide,
        }
    }
}

pub fn show(app: &mut RunesApp, ui: &mut Ui) {
    egui::TopBottomPanel::top("ev_toolbar")
        .exact_height(theme::Theme::default().edit_toolbar)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::MD as i8)),
        )
        .show_inside(ui, |ui| toolbar(app, ui));

    egui::TopBottomPanel::top("ev_tabs")
        .exact_height(theme::Theme::default().editor_tabs)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(theme::space::LG as i8, theme::space::XXS as i8)),
        )
        .show_inside(ui, |ui| tab_strip(app, ui));

    if app.show_inspector {
        egui::SidePanel::right("ev_inspector")
            .exact_width(theme::Theme::default().edit_sidebar)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(theme::space::XL as i8, theme::space::LG as i8)),
            )
            .show_inside(ui, |ui| {
                crate::ui::inspector::edit_panel(app, ui);
            });
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(surface::canvas()))
        .show_inside(ui, |ui| canvas(app, ui));
}

fn activate_editor_tool(editor: &mut crate::app::EditorState, tool: Tool) {
    editor.tool = tool;
    if let Some(tab) = editor.current_mut() {
        if tool != Tool::Anchor {
            tab.anchor = None;
        }
        if tool != Tool::Guides {
            tab.guide = None;
        }
    }
}

fn activate_tool(app: &mut RunesApp, tool: Tool) {
    activate_editor_tool(&mut app.editor, tool);
}

/// Applies a choice from the toolbar's secondary-click menu. The choice is
/// rejected unless it is one of the alternatives advertised for the current
/// tool, so the menu can never silently switch to an unrelated tool.
fn activate_alternative(
    editor: &mut crate::app::EditorState,
    source: Tool,
    alternative: Tool,
) -> bool {
    // The menu belongs to the tool that was right-clicked, which need not be
    // the tool that is currently active. Validate against the source tool.
    if !tool_alternatives(source).contains(&alternative) {
        return false;
    }
    activate_editor_tool(editor, alternative);
    true
}

fn tool_shortcut(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => "V",
        Tool::Pen => "P",
        Tool::Pencil => "B",
        Tool::Rectangle => "R",
        Tool::Ellipse => "O",
        Tool::Rotate => "T",
        Tool::Scale => "S",
        Tool::Anchor => "A",
        Tool::Guides => "G",
        Tool::Measure => "M",
        Tool::Zoom => "Z",
        Tool::Hand => "H",
    }
}

/// Related tools offered by a secondary click on a toolbar button.
fn tool_alternatives(tool: Tool) -> &'static [Tool] {
    match tool {
        Tool::Select => &[Tool::Measure, Tool::Rotate, Tool::Scale],
        Tool::Pen => &[Tool::Pencil, Tool::Select],
        Tool::Pencil => &[Tool::Pen, Tool::Select],
        Tool::Rectangle => &[Tool::Ellipse, Tool::Pen],
        Tool::Ellipse => &[Tool::Rectangle, Tool::Pen],
        Tool::Rotate => &[Tool::Scale, Tool::Select],
        Tool::Scale => &[Tool::Rotate, Tool::Select],
        Tool::Anchor => &[Tool::Guides, Tool::Measure],
        Tool::Guides => &[Tool::Anchor, Tool::Measure],
        Tool::Measure => &[Tool::Select, Tool::Guides],
        Tool::Zoom => &[Tool::Hand, Tool::Select],
        Tool::Hand => &[Tool::Zoom, Tool::Select],
    }
}

fn toolbar(app: &mut RunesApp, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        if widgets::icon_button(ui, Icon::ChevronLeft, 30.0, t("Back to Font View")).clicked() {
            app.actions.push(Action::ShowFontView);
        }
        ui.add_space(theme::space::MD);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = theme::space::HAIR;
            ui.label(
                egui::RichText::new(t("Edit Rune"))
                    .font(theme::font_bold(theme::type_scale::TITLE))
                    .color(ink::text_strong()),
            );
            ui.label(
                egui::RichText::new(app.active_rune_name())
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
            );
        });
        ui.add_space(theme::space::LG);

        let tools: [Tool; 12] = [
            Tool::Select,
            Tool::Pen,
            Tool::Pencil,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Rotate,
            Tool::Scale,
            Tool::Anchor,
            Tool::Guides,
            Tool::Measure,
            Tool::Zoom,
            Tool::Hand,
        ];
        egui::Frame::new()
            .fill(surface::field())
            .corner_radius(Radius::FULL)
            .inner_margin(Margin::same(theme::space::XXS as i8))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::space::XXS;
                    for tool in tools {
                        let active = app.editor.tool == tool;
                        let shortcut = tool_shortcut(tool);
                        let response = icons::icon_button(
                            ui,
                            tool.icon(),
                            30.0,
                            active,
                            &format!("{} ({})", tool.label(), shortcut),
                        );
                        if response.clicked() {
                            activate_tool(app, tool);
                        }
                        // A secondary click offers the related tools that
                        // professionals expect behind the same button.
                        let alternatives = tool_alternatives(tool);
                        response.context_menu(|ui| {
                            ui.label(
                                egui::RichText::new(t("Alternative tools"))
                                    .font(theme::font_bold(theme::type_scale::CAPTION))
                                    .color(ink::section()),
                            );
                            for alternative in alternatives {
                                let shortcut = tool_shortcut(*alternative);
                                let response = ui.button(format!(
                                    "{}   {}",
                                    alternative.label(),
                                    shortcut
                                ));
                                crate::ui::hits::record(
                                    ui,
                                    format!("tool.alternative.{}", alternative.label()),
                                    response.rect,
                                );
                                if response.clicked()
                                    && activate_alternative(
                                        &mut app.editor,
                                        tool,
                                        *alternative,
                                    )
                                {
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            });

        ui.add_space(theme::space::MD);
        if widgets::icon_button(ui, Icon::Undo, 28.0, t("Undo (Ctrl+Z)")).clicked() {
            app.actions.push(Action::Undo);
        }
        if widgets::icon_button(ui, Icon::Redo, 28.0, t("Redo (Ctrl+Shift+Z)")).clicked() {
            app.actions.push(Action::Redo);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::toggle_icon_button(
                ui,
                Icon::PanelRight,
                30.0,
                app.show_inspector,
                t("Toggle Inspector"),
            )
            .clicked()
            {
                app.show_inspector = !app.show_inspector;
            }
            ui.add_space(theme::space::SM);
            if widgets::button(ui, t("Fit"), widgets::ButtonKind::Ghost).clicked() {
                app.actions.push(Action::ZoomFit);
            }
            ui.add_space(theme::space::XS);
            let zoom = app.editor.current().map(|t| t.zoom).unwrap_or(0.0);
            match widgets::zoom_control(ui, zoom) {
                1 => app.actions.push(Action::ZoomIn),
                -1 => app.actions.push(Action::ZoomOut),
                _ => {}
            }
            ui.add_space(theme::space::MD);
            if widgets::toggle_icon_button(
                ui,
                Icon::Ruler,
                28.0,
                app.editor.show_metrics,
                t("Metrics"),
            )
            .clicked()
            {
                app.actions.push(Action::ToggleMetrics);
            }
            if widgets::toggle_icon_button(ui, Icon::Node, 28.0, app.editor.show_nodes, t("Nodes"))
                .clicked()
            {
                app.actions.push(Action::ToggleNodes);
            }
            if widgets::toggle_icon_button(ui, Icon::Grid, 28.0, app.editor.show_grid, t("Grid"))
                .clicked()
            {
                app.actions.push(Action::ToggleGrid);
            }
        });
    });
}

fn tab_strip(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = app.doc.as_ref() else { return };
    let tabs: Vec<(String, String)> = app
        .editor
        .tabs
        .iter()
        .map(|tab| {
            let rune = doc.font.runes.iter().find(|r| r.id == tab.rune_id);
            (
                rune.map(|r| r.name.clone()).unwrap_or_default(),
                rune.map(|r| r.unicode_string()).unwrap_or_default(),
            )
        })
        .collect();
    let active = app.editor.active;
    let mut close: Option<usize> = None;
    let mut select: Option<usize> = None;

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        for (index, (name, unicode)) in tabs.iter().enumerate() {
            let is_active = index == active;
            let font = theme::font(theme::type_scale::LABEL);
            let label = format!("{}  {}", name, unicode);
            let galley = ui
                .painter()
                .layout_no_wrap(label.clone(), font.clone(), ink::text());
            let width = galley.size().x + 46.0;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
            let focused = response.has_focus();
            if is_active {
                ui.painter()
                    .rect_filled(rect, Radius::MD, ink::accent_highlight());
            } else if focused {
                ui.painter()
                    .rect_filled(rect, Radius::MD, surface::selected());
            } else if response.hovered() {
                ui.painter().rect_filled(rect, Radius::MD, surface::hover());
            }
            ui.painter().text(
                Pos2::new(rect.left() + 11.0, rect.center().y),
                Align2::LEFT_CENTER,
                &label,
                font.clone(),
                if is_active {
                    ink::on_accent()
                } else if focused {
                    ink::text_strong()
                } else {
                    ink::muted()
                },
            );
            let close_rect = Rect::from_center_size(
                Pos2::new(rect.right() - 13.0, rect.center().y),
                Vec2::splat(16.0),
            );
            let close_response = ui.interact(
                close_rect,
                egui::Id::new(("tab-close", index)),
                Sense::click(),
            );
            icons::paint(
                ui.painter(),
                close_rect.shrink(4.5),
                Icon::Close,
                if close_response.hovered() || close_response.has_focus() || is_active {
                    if is_active {
                        ink::on_accent()
                    } else {
                        ink::text()
                    }
                } else {
                    ink::faint()
                },
                1.6,
            );
            if close_response.clicked() {
                close = Some(index);
            } else if response.clicked() {
                select = Some(index);
            }
        }
        if widgets::icon_button(ui, Icon::Plus, 24.0, t("Open a rune from the Font View")).clicked()
        {
            app.actions.push(Action::ShowFontView);
        }
    });

    if let Some(index) = select {
        app.editor.active = index;
    }
    if let Some(index) = close {
        app.editor.close_tab(index);
        if app.editor.tabs.is_empty() {
            app.actions.push(Action::ShowFontView);
        }
    }
}

fn canvas(app: &mut RunesApp, ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(rect, Sense::click_and_drag());
    crate::ui::hits::record(ui, "canvas", rect);
    let painter = ui.painter_at(rect);

    if app.doc.is_none() || app.editor.current().is_none() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            t("No rune open"),
            theme::font(theme::type_scale::SMALL),
            ink::faint(),
        );
        crate::ui::hits::record(
            ui,
            "editview.empty",
            Rect::from_center_size(rect.center(), Vec2::new(160.0, 18.0)),
        );
        return;
    }

    init_view(app, rect);

    let (font, tab, master) = {
        let doc = app.doc.as_ref().unwrap();
        let tab = ViewTab::from_tab(app.editor.current().unwrap());
        (doc.font.clone(), tab, doc.active_master)
    };
    let mut layer = app
        .doc
        .as_ref()
        .and_then(|d| d.layer(tab.rune_id, tab.layer_id))
        .cloned();
    let view = build_view(rect, &tab);

    handle_input(app, ui, &response, rect, &view, &font, &layer, master);

    // Re-read state after interaction.
    let (font, tab, master) = {
        let doc = app.doc.as_ref().unwrap();
        let tab = ViewTab::from_tab(app.editor.current().unwrap());
        (doc.font.clone(), tab, doc.active_master)
    };
    layer = app
        .doc
        .as_ref()
        .and_then(|d| d.layer(tab.rune_id, tab.layer_id))
        .cloned();
    let view = build_view(rect, &tab);
    let m = font.master_at(master);
    let width = layer.as_ref().map(|l| l.width).unwrap_or(500.0);
    let metric_locks = metric_key_locks(&font, tab.rune_id);
    if app.editor.show_metrics {
        for (name, x) in [("metric.left", 0.0), ("metric.right", width)] {
            crate::ui::hits::record_raw(
                name,
                Rect::from_center_size(view.to_screen(P::new(x, 0.0)), Vec2::new(12.0, 18.0)),
            );
        }
        for (metric, rect) in vertical_metric_handles(&view, m, width) {
            crate::ui::hits::record(ui, format!("vmetric.{}", metric.key()), rect);
        }
        if app.editor.tool == Tool::Select {
            if let Some(hover) = ui.ctx().pointer_hover_pos() {
                if vertical_metric_handles(&view, m, width)
                    .iter()
                    .any(|(_, rect)| rect.contains(hover))
                {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }
            }
        }
    }

    painter.rect_filled(rect, Radius::NONE, surface::canvas());
    let artboard = Rect::from_min_max(
        view.to_screen(P::new(-width * 0.25 - 60.0, m.ascender + 120.0)),
        view.to_screen(P::new(width * 1.25 + 60.0, m.descender - 120.0)),
    );
    let artboard = artboard.intersect(rect.shrink(8.0));
    widgets::soft_shadow(&painter, artboard, Radius::MD, 12.0);
    painter.rect_filled(artboard, Radius::MD, surface::panel_raised());
    painter.rect_stroke(
        artboard,
        Radius::MD,
        Stroke::new(1.0_f32, surface::border_soft()),
        egui::StrokeKind::Inside,
    );

    let clip = painter.with_clip_rect(artboard.intersect(rect));
    let metric_labels = painter.with_clip_rect(rect);

    // Reference images sit behind grids, guides and outlines.
    if let Some(image) = layer.as_ref().and_then(|layer| layer.background.clone()) {
        if image.visible {
            if let Ok(texture) = app.background_images.get(ui.ctx(), &image.path) {
                let size = Vec2::new(
                    texture.size[0] as f32 * image.scale as f32 * view.scale,
                    texture.size[1] as f32 * image.scale as f32 * view.scale,
                );
                if size.x >= 1.0 && size.y >= 1.0 {
                    let dest = Rect::from_min_size(view.to_screen(P::new(image.x, image.y)), size);
                    let tint = Color32::from_white_alpha(
                        (image.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
                    );
                    clip.image(
                        texture.id,
                        dest,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }
        }
    }

    if app.editor.show_grid {
        draw_grid(&clip, &view, m, width);
    }

    // Composite all visible layers of the master so masks above the active
    // layer are visible while editing.
    let stack: Vec<Layer> = font
        .runes
        .iter()
        .find(|r| r.id == tab.rune_id)
        .map(|rune| {
            if app.workspace_lite() {
                rune.master_layer(master).into_iter().cloned().collect()
            } else {
                render::layer_stack(rune, master)
                    .into_iter()
                    .cloned()
                    .collect()
            }
        })
        .unwrap_or_default();
    for (index, other) in stack.iter().enumerate() {
        if other.mask {
            continue;
        }
        let contours = render::layer_contours(&font, other, master);
        let masks: Vec<Vec<Vec<Pos2>>> = stack[index + 1..]
            .iter()
            .filter(|l| l.mask)
            .map(|mask| {
                let mask_contours = render::layer_contours(&font, mask, master);
                render::screen_polygons(&view, &mask_contours)
            })
            .collect();
        let active = other.id == tab.layer_id;
        let fill = if other.kind == crate::model::LayerKind::Color {
            other
                .color
                .as_deref()
                .and_then(rgb_color)
                .map(|color| {
                    if active {
                        color
                    } else {
                        color.gamma_multiply(0.9)
                    }
                })
                .unwrap_or_else(|| ink::text_strong())
        } else if active {
            ink::text_strong()
        } else {
            ink::text_strong().gamma_multiply(0.82)
        };
        let stroke = if active && masks.is_empty() {
            Some(Stroke::new(1.0_f32, ink::text()))
        } else {
            None
        };
        render::draw_outlines_masked(&clip, &view, &contours, &masks, fill, stroke);
    }
    if !stack.iter().any(|l| l.id == tab.layer_id) {
        if let Some(active) = &layer {
            let contours = render::layer_contours(&font, active, master);
            render::draw_outlines(
                &clip,
                &view,
                &contours,
                ink::text_strong(),
                Some(Stroke::new(1.0_f32, ink::text())),
            );
        }
    }

    // Mask shapes stay editable: show them as a dashed accent guide.
    for mask in stack.iter().filter(|l| l.mask) {
        let contours = render::layer_contours(&font, mask, master);
        let guide = ink::alpha(ink::accent_ink(), 26);
        render::draw_outlines_masked(&clip, &view, &contours, &[], guide, None);
        for contour in &contours {
            if !contour.closed {
                continue;
            }
            let mut pts: Vec<Pos2> = contour.points.iter().map(|p| view.to_screen(*p)).collect();
            if pts.len() < 2 {
                continue;
            }
            let first = pts[0];
            pts.push(first);
            for pair in pts.windows(2) {
                dashed_line(
                    &clip,
                    pair[0],
                    pair[1],
                    Stroke::new(1.3_f32, ink::accent_ink().linear_multiply(0.9)),
                    4.0,
                );
            }
        }
    }

    if app.editor.show_metrics {
        draw_metrics(&clip, &metric_labels, &view, m, width, metric_locks);
    }
    if app.editor.show_nodes {
        if let Some(layer) = &layer {
            draw_nodes(
                &clip,
                &view,
                layer,
                &tab.selection,
                tab.anchor,
                &font,
                master,
            );
        }
    }

    // The freehand stroke exists only in the pointer state until release, so
    // draw its live line and nodes here instead of waiting for the finished
    // path. Without this the pencil looks like it does nothing while drawing.
    if let Some(points) = &app.editor.pencil {
        let screen: Vec<Pos2> = points.iter().map(|point| view.to_screen(*point)).collect();
        if screen.len() >= 2 {
            clip.add(egui::Shape::line(
                screen.clone(),
                Stroke::new(1.6_f32, ink::accent_ink()),
            ));
        }
        for point in &screen {
            clip.circle_filled(*point, 3.2, surface::panel_raised());
            clip.circle_stroke(*point, 3.2, Stroke::new(1.4_f32, ink::accent_ink()));
        }
        if let Some(last) = screen.last() {
            clip.circle_filled(*last, 2.2, ink::accent_ink());
        }
    }

    if let Some(layer) = &layer {
        for (index, guide) in layer.guides.iter().enumerate() {
            let active = tab.guide == Some(index);
            let horizontal = guide.axis == GuideAxis::Horizontal;
            let color = if active {
                ink::accent_ink()
            } else if guide.global {
                ink::guide()
            } else {
                ink::muted()
            };
            let (a, b) = if horizontal {
                (
                    view.to_screen(P::new(-2000.0, guide.pos.y)),
                    view.to_screen(P::new(width + 2000.0, guide.pos.y)),
                )
            } else {
                (
                    view.to_screen(P::new(guide.pos.x, -2000.0)),
                    view.to_screen(P::new(guide.pos.x, 2000.0)),
                )
            };
            let stroke = if active {
                Stroke::new(1.6_f32, color)
            } else {
                Stroke::new(1.0_f32, color.linear_multiply(0.7))
            };
            clip.line_segment([a, b], stroke);

            // Only the selected guide carries its coordinate, so the canvas
            // stays quiet while several guides are in use.
            if active {
                let value = if horizontal {
                    guide.pos.y
                } else {
                    guide.pos.x
                };
                let value = if (value - value.round()).abs() < 0.05 {
                    format!("{} {}", if horizontal { "y" } else { "x" }, value.round())
                } else {
                    format!("{} {value:.1}", if horizontal { "y" } else { "x" })
                };
                let galley = clip.layout_no_wrap(value, theme::font(theme::type_scale::MICRO), ink::text());
                let chip = Rect::from_min_size(
                    if horizontal {
                        Pos2::new(artboard.left() + 8.0, a.y - galley.size().y - 5.0)
                    } else {
                        Pos2::new(a.x + 8.0, artboard.top() + 8.0)
                    },
                    galley.size() + Vec2::new(10.0, 4.0),
                );
                let chip = chip.intersect(artboard.shrink(2.0));
                clip.rect_filled(chip, Radius::SM, surface::panel_raised());
                clip.rect_stroke(
                    chip,
                    Radius::SM,
                    Stroke::new(1.0_f32, surface::border_soft()),
                    egui::StrokeKind::Inside,
                );
                clip.galley(chip.min + Vec2::new(5.0, 2.0), galley, ink::text());
            }
        }
    }

    // Manual hints stay visible while their layer is edited: two quiet accent
    // lines mark the stem edges that export snaps to the pixel grid.
    if !app.workspace_lite() {
        if let Some(layer) = &layer {
        let color = ink::alpha(ink::accent_ink(), 130);
        for hint in &layer.hints {
            let targets = if hint.width > 0.0 {
                vec![hint.position, hint.position + hint.width]
            } else {
                vec![hint.position]
            };
            for target in targets {
                let (a, b) = match hint.axis {
                    crate::model::HintAxis::Horizontal => (
                        view.to_screen(P::new(-100.0, target)),
                        view.to_screen(P::new(width + 100.0, target)),
                    ),
                    crate::model::HintAxis::Vertical => (
                        view.to_screen(P::new(target, -100.0)),
                        view.to_screen(P::new(target, m.ascender + 100.0)),
                    ),
                };
                dashed_line(&clip, a, b, Stroke::new(1.0_f32, color), 3.0);
            }
        }
        }
    }

    if let Some(Drag::Marquee { start, .. }) = &app.editor.drag {
        if let Some(pointer) = response.hover_pos() {
            let current = view.to_font(pointer);
            let marquee = Rect::from_two_pos(view.to_screen(*start), view.to_screen(current));
            painter.rect_filled(
                marquee,
                Radius::NONE,
                ink::alpha(ink::accent_ink(), 16),
            );
            painter.rect_stroke(
                marquee,
                Radius::NONE,
                Stroke::new(1.0_f32, ink::accent_ink().linear_multiply(0.7)),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some((a, b)) = app.editor.measure {
        let pa = view.to_screen(a);
        let pb = view.to_screen(b);
        dashed_line(
            &painter,
            pa,
            pb,
            Stroke::new(1.2_f32, ink::accent_ink()),
            5.0,
        );
        let label = format!(
            "{:.0} {} · {:.1}°",
            a.dist(b),
            t("units"),
            b.sub(a).angle().to_degrees()
        );
        let mid = Pos2::new((pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5);
        chip_label(&painter, mid + Vec2::new(0.0, -14.0), &label);
    }

    let name = font
        .runes
        .iter()
        .find(|r| r.id == tab.rune_id)
        .map(|r| format!("{}   {}", r.name, r.unicode_string()))
        .unwrap_or_default();
    let label_rect = Rect::from_min_size(
        rect.left_top() + Vec2::new(14.0, 12.0),
        Vec2::new(170.0, 22.0),
    );
    painter.rect_filled(
        label_rect,
        Radius::FULL,
        surface::overlay(225),
    );
    painter.text(
        Pos2::new(label_rect.left() + 11.0, label_rect.center().y),
        Align2::LEFT_CENTER,
        &name,
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
    );

    let active_has_contours = layer
        .as_ref()
        .map(|active| !render::layer_contours(&font, active, master).is_empty())
        .unwrap_or(false);
    if !active_has_contours && app.editor.drag.is_none() {
        painter.text(
            rect.center_bottom() - Vec2::new(0.0, 36.0),
            Align2::CENTER_CENTER,
            t("Use the pen (P), pencil (B) or shape tools to draw"),
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
    }

    if response.hovered() {
        let icon = match app.editor.tool {
            Tool::Select => CursorIcon::Default,
            Tool::Pen
            | Tool::Pencil
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::Measure
            | Tool::Anchor
            | Tool::Guides => CursorIcon::Crosshair,
            Tool::Zoom => CursorIcon::ZoomIn,
            Tool::Hand => CursorIcon::Grab,
            Tool::Rotate => CursorIcon::Alias,
            Tool::Scale => CursorIcon::ResizeNwSe,
        };
        ui.ctx().set_cursor_icon(icon);

        if let Some(pointer) = response.hover_pos() {
            let font_pos = view.to_font(pointer);
            painter.text(
                rect.right_bottom() - Vec2::new(14.0, 8.0),
                Align2::RIGHT_BOTTOM,
                format!("{}, {}", font_pos.x.round(), font_pos.y.round()),
                theme::font(theme::type_scale::MICRO),
                ink::faint(),
            );
        }

        let scroll = ui.input(|i| i.smooth_scroll_delta);
        let modifiers = ui.input(|i| i.modifiers);
        if scroll != Vec2::ZERO {
            if modifiers.command || modifiers.ctrl {
                if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) {
                    zoom_at(app, rect, pointer, (scroll.y * 0.0025).exp());
                }
            } else {
                pan_by(app, -scroll);
            }
        }
    }
}

fn init_view(app: &mut RunesApp, rect: Rect) {
    let Some(doc) = app.doc.as_ref() else { return };
    let master = doc.active_master;
    let m = doc.font.master_at(master);
    let (needs_fit, width) = match app.editor.current() {
        Some(tab) if tab.initialized && tab.zoom > 0.0 => return,
        Some(tab) => (
            true,
            doc.layer(tab.rune_id, tab.layer_id)
                .map(|l| l.width)
                .unwrap_or(500.0),
        ),
        None => return,
    };
    if !needs_fit {
        return;
    }
    let height = (m.ascender - m.descender).max(1.0);
    let zoom = ((rect.height() * 0.66) / height as f32).clamp(0.05, 12.0);
    let center = P::new(width * 0.5, (m.ascender + m.descender) * 0.5);
    if let Some(tab) = app.editor.current_mut() {
        tab.zoom = zoom;
        tab.center = center;
        tab.initialized = true;
    }
}

pub(crate) fn build_view(rect: Rect, tab: &ViewTab) -> ViewTransform {
    let zoom = if tab.zoom > 0.0 { tab.zoom } else { 0.5 };
    ViewTransform::new(
        Pos2::new(
            rect.center().x - tab.center.x as f32 * zoom,
            rect.center().y + tab.center.y as f32 * zoom,
        ),
        zoom,
    )
}

fn pan_by(app: &mut RunesApp, delta: Vec2) {
    let Some(tab) = app.editor.current_mut() else {
        return;
    };
    let zoom = if tab.zoom > 0.0 { tab.zoom } else { 0.5 };
    tab.center.x -= (delta.x / zoom) as f64;
    tab.center.y += (delta.y / zoom) as f64;
}

fn zoom_at(app: &mut RunesApp, rect: Rect, pointer: Pos2, factor: f32) {
    let Some(tab) = app.editor.current().map(ViewTab::from_tab) else {
        return;
    };
    let view = build_view(rect, &tab);
    let before = view.to_font(pointer);
    let Some(tab) = app.editor.current_mut() else {
        return;
    };
    let zoom = (tab.zoom * factor).clamp(0.03, 24.0);
    tab.zoom = zoom;
    tab.center = P::new(
        ((rect.center().x - pointer.x) / zoom) as f64 + before.x,
        ((pointer.y - rect.center().y) / zoom) as f64 + before.y,
    );
}

fn draw_grid(painter: &egui::Painter, view: &ViewTransform, m: &Master, width: f64) {
    let spacing = 50.0;
    let color = ink::alpha(ink::text(), 20);
    let top = view.to_screen(P::new(0.0, m.ascender)).y;
    let bottom = view.to_screen(P::new(0.0, m.descender)).y;
    let mut x = 0.0;
    while x <= width + 0.1 {
        let sx = view.to_screen(P::new(x, 0.0)).x;
        painter.line_segment(
            [Pos2::new(sx, bottom), Pos2::new(sx, top)],
            Stroke::new(1.0_f32, color),
        );
        x += spacing;
    }
    let left = view.to_screen(P::new(0.0, 0.0)).x;
    let right = view.to_screen(P::new(width, 0.0)).x;
    let mut y = m.descender;
    while y <= m.ascender + 0.1 {
        let sy = view.to_screen(P::new(0.0, y)).y;
        painter.line_segment(
            [Pos2::new(left, sy), Pos2::new(right, sy)],
            Stroke::new(1.0_f32, color),
        );
        y += spacing;
    }
}

fn draw_metrics(
    painter: &egui::Painter,
    labels: &egui::Painter,
    view: &ViewTransform,
    m: &Master,
    width: f64,
    locks: [bool; 2],
) {
    let left = view.to_screen(P::new(0.0, 0.0)).x;
    let right = view.to_screen(P::new(width, 0.0)).x;
    let baseline = view.to_screen(P::new(0.0, 0.0)).y;
    for (x, locked) in [(left, locks[0]), (right, locks[1])] {
        if locked {
            // A keyed edge cannot be dragged; the tiny key marks its dependency.
            icons::paint(
                painter,
                Rect::from_center_size(Pos2::new(x, baseline), Vec2::splat(14.0)),
                Icon::MetricKey,
                ink::faint(),
                1.3,
            );
        } else {
            let handle = Rect::from_center_size(Pos2::new(x, baseline), Vec2::new(5.0, 16.0));
            painter.rect_filled(handle, Radius::FULL, ink::accent_ink());
        }
    }
    let metric = ink::accent_ink();
    let faint = ink::alpha(ink::accent_ink(), 120);

    painter.line_segment(
        [Pos2::new(left, baseline), Pos2::new(right, baseline)],
        Stroke::new(1.2_f32, metric),
    );
    for (metric, rect) in vertical_metric_handles(view, m, width) {
        let y = rect.center().y;
        dashed_line(
            painter,
            Pos2::new(left, y),
            Pos2::new(right, y),
            Stroke::new(1.0_f32, faint),
            4.0,
        );
        labels.rect_filled(rect, Radius::SM, surface::panel_raised());
        labels.rect_stroke(
            rect,
            Radius::SM,
            Stroke::new(1.0_f32, surface::border_soft()),
            egui::StrokeKind::Inside,
        );
        labels.text(
            Pos2::new(rect.left() + 7.0, rect.center().y),
            Align2::LEFT_CENTER,
            format!("{} {}", metric.label(), vertical_value(metric.value(m))),
            theme::font(theme::type_scale::TINY),
            ink::muted(),
        );
    }
    for (x, label) in [(left, "0"), (right, t("Width"))] {
        dashed_line(
            painter,
            Pos2::new(x, view.to_screen(P::new(0.0, m.ascender + 80.0)).y),
            Pos2::new(x, view.to_screen(P::new(0.0, m.descender - 80.0)).y),
            Stroke::new(1.0_f32, faint),
            4.0,
        );
        painter.text(
            Pos2::new(x, view.to_screen(P::new(0.0, m.descender - 92.0)).y),
            Align2::CENTER_CENTER,
            label,
            theme::font(theme::type_scale::TINY),
            faint,
        );
    }
}

fn vertical_metric_handles(
    view: &ViewTransform,
    master: &Master,
    width: f64,
) -> [(VerticalMetric, Rect); 4] {
    let right = view.to_screen(P::new(width, 0.0)).x;
    VerticalMetric::ALL.map(|metric| {
        let y = view.to_screen(P::new(0.0, metric.value(master))).y;
        (
            metric,
            Rect::from_min_size(Pos2::new(right + 7.0, y - 9.0), Vec2::new(120.0, 18.0)),
        )
    })
}

fn vertical_value(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round())
    } else {
        format!("{value:.1}")
    }
}

fn dashed_line(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke, dash: f32) {
    let length = a.distance(b);
    if length < 0.01 {
        return;
    }
    let dir = (b - a) / length;
    let mut t = 0.0;
    while t < length {
        let end = (t + dash).min(length);
        painter.line_segment([a + dir * t, a + dir * end], stroke);
        t += dash * 2.0;
    }
}

fn chip_label(painter: &egui::Painter, center: Pos2, text: &str) {
    let galley = painter.layout_no_wrap(text.to_string(), theme::font(theme::type_scale::MICRO), ink::on_accent());
    let rect = Rect::from_center_size(center, galley.size() + Vec2::new(14.0, 6.0));
    painter.rect_filled(rect, Radius::FULL, ink::text());
    painter.galley(
        rect.center() - galley.size() * 0.5,
        galley,
        ink::on_accent(),
    );
}

fn draw_nodes(
    painter: &egui::Painter,
    view: &ViewTransform,
    layer: &Layer,
    selection: &[(usize, usize)],
    selected_anchor: Option<usize>,
    font: &Font,
    master: usize,
) {
    for (si, shape) in layer.shapes.iter().enumerate() {
        let Shape::Path { path } = shape else {
            continue;
        };
        for (ni, node) in path.nodes.iter().enumerate() {
            if !selection.contains(&(si, ni)) {
                continue;
            }
            let center = view.to_screen(node.pos);
            for handle in [node.hin, node.hout] {
                if handle.is_zero() {
                    continue;
                }
                let point = view.to_screen(node.pos.add(handle));
                painter.line_segment(
                    [center, point],
                    Stroke::new(1.0_f32, ink::faint().linear_multiply(0.9)),
                );
                painter.circle_filled(point, 3.6, surface::panel_raised());
                painter.circle_stroke(point, 3.6, Stroke::new(1.2_f32, ink::accent_ink()));
            }
        }
    }
    for (si, shape) in layer.shapes.iter().enumerate() {
        let Shape::Path { path } = shape else {
            continue;
        };
        for (ni, node) in path.nodes.iter().enumerate() {
            let center = view.to_screen(node.pos);
            let selected = selection.contains(&(si, ni));
            if node.smooth {
                let radius = if selected { 4.8 } else { 4.0 };
                painter.circle_filled(
                    center,
                    radius,
                    if selected {
                        ink::accent_dark()
                    } else {
                        surface::panel_raised()
                    },
                );
                painter.circle_stroke(
                    center,
                    radius,
                    Stroke::new(
                        1.5_f32,
                        if selected {
                            ink::accent_dark()
                        } else {
                            ink::node_smooth()
                        },
                    ),
                );
            } else {
                let r =
                    Rect::from_center_size(center, Vec2::splat(if selected { 8.5 } else { 7.0 }));
                painter.rect_filled(
                    r,
                    Radius::NONE,
                    if selected {
                        ink::accent_dark()
                    } else {
                        surface::panel_raised()
                    },
                );
                painter.rect_stroke(
                    r,
                    Radius::NONE,
                    Stroke::new(
                        1.5_f32,
                        if selected {
                            ink::accent_dark()
                        } else {
                            ink::node_corner()
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            if ni == 0 && path.closed && path.nodes.len() > 1 {
                let next = view.to_screen(path.nodes[1].pos);
                let delta = next - center;
                if delta.length() > 0.1 {
                    let dir = delta.normalized();
                    let path_selected = path
                        .nodes
                        .iter()
                        .enumerate()
                        .any(|(index, _)| selection.contains(&(si, index)));
                    let (length, width) = if path_selected {
                        (16.0, 4.8)
                    } else {
                        (12.0, 3.5)
                    };
                    let tip = center - dir * length;
                    let normal = Vec2::new(-dir.y, dir.x) * width;
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip + dir * (length * 0.5), tip + normal, tip - normal],
                        if path_selected {
                            ink::accent_ink()
                        } else {
                            ink::faint()
                        },
                        Stroke::NONE,
                    ));
                }
            }
        }
    }
    for (index, anchor) in layer.anchors.iter().enumerate() {
        let center = view.to_screen(anchor.pos);
        let selected = selected_anchor == Some(index);
        let radius = if selected { 6.5 } else { 5.0 };
        let points = vec![
            center + Vec2::new(0.0, -radius),
            center + Vec2::new(radius, 0.0),
            center + Vec2::new(0.0, radius),
            center + Vec2::new(-radius, 0.0),
        ];
        if selected {
            painter.circle_stroke(
                center,
                radius + 3.5,
                Stroke::new(1.4_f32, ink::accent_ink().linear_multiply(0.55)),
            );
        }
        painter.add(egui::Shape::convex_polygon(
            points,
            ink::accent_ink(),
            Stroke::new(1.0_f32, surface::panel_raised()),
        ));
        if selected {
            let label = if anchor.name.is_empty() {
                format!("{} {}", t("Anchor"), index + 1)
            } else {
                anchor.name.clone()
            };
            chip_label(painter, center + Vec2::new(0.0, -18.0), &label);
        }
    }

    // Cap, corner and smart components publish their resolved attachment so
    // the marker stays on the visible cap/corner even when the outline is
    // rotated or scaled.
    for shape in &layer.shapes {
        let Shape::Component { component } = shape else {
            continue;
        };
        if component.semantic == ComponentSemantic::Plain {
            continue;
        }
        let Some(position) = component.placed_anchor(font, layer, master) else {
            continue;
        };
        let center = view.to_screen(position);
        let color = component_color(component.semantic);
        painter.circle_filled(center, 3.2, color);
        painter.circle_stroke(center, 7.0, Stroke::new(1.4_f32, color));
        let label = if component.anchor.is_empty() {
            component.base.clone()
        } else {
            component.anchor.clone()
        };
        chip_label(
            painter,
            center + Vec2::new(0.0, -20.0),
            &format!("{} · {}", component.semantic.label(), label),
        );
    }
}

fn component_color(semantic: ComponentSemantic) -> Color32 {
    match semantic {
        ComponentSemantic::Plain => ink::muted(),
        ComponentSemantic::Smart => ink::ink_blue(),
        ComponentSemantic::Cap => ink::accent_ink(),
        ComponentSemantic::Corner => ink::rune_orange(),
    }
}

fn hit_guide(layer: &Layer, view: &ViewTransform, pos: P) -> Option<usize> {
    let tolerance = 5.0 / view.scale.max(0.01) as f64;
    layer
        .guides
        .iter()
        .enumerate()
        .filter(|(_, guide)| !guide.locked)
        .map(|(index, guide)| {
            let distance = if guide.axis == GuideAxis::Horizontal {
                (pos.y - guide.pos.y).abs()
            } else {
                (pos.x - guide.pos.x).abs()
            };
            (index, distance)
        })
        .filter(|(_, distance)| *distance <= tolerance)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(index, _)| index)
}

fn hit_anchor(layer: &Layer, view: &ViewTransform, pos: P) -> Option<usize> {
    let tolerance = 9.0 / view.scale.max(0.01) as f64;
    layer
        .anchors
        .iter()
        .enumerate()
        .find(|(_, anchor)| anchor.pos.dist(pos) <= tolerance)
        .map(|(index, _)| index)
}

fn node_tolerance(view: &ViewTransform) -> f32 {
    8.0 / view.scale.max(0.01)
}

fn metric_key_locks(font: &Font, rune_id: u64) -> [bool; 2] {
    font.runes
        .iter()
        .find(|rune| rune.id == rune_id)
        .map(|rune| {
            [
                !rune.width_key.trim().is_empty(),
                !rune.lsb_key.trim().is_empty(),
            ]
        })
        .unwrap_or([false, false])
}

fn hit_metric(
    layer: &Layer,
    view: &ViewTransform,
    pos: P,
    locks: [bool; 2],
) -> Option<MetricEdge> {
    if (pos.y).abs() * view.scale as f64 > 10.0 {
        return None;
    }
    let tolerance = 9.0 / view.scale.max(0.01) as f64;
    if pos.x.abs() <= tolerance {
        return (!locks[1]).then_some(MetricEdge::Left);
    }
    if (pos.x - layer.width).abs() <= tolerance {
        return (!locks[0]).then_some(MetricEdge::Right);
    }
    None
}

fn hit_node(layer: &Layer, view: &ViewTransform, pos: P) -> Option<(usize, usize)> {
    let tolerance = node_tolerance(view) as f64;
    let mut best: Option<((usize, usize), f64)> = None;
    for (si, shape) in layer.shapes.iter().enumerate() {
        let Shape::Path { path } = shape else {
            continue;
        };
        for (ni, node) in path.nodes.iter().enumerate() {
            let distance = node.pos.dist(pos);
            if distance <= tolerance && best.map(|(_, d)| distance < d).unwrap_or(true) {
                best = Some(((si, ni), distance));
            }
        }
    }
    best.map(|(key, _)| key)
}

fn hit_handle(
    layer: &Layer,
    view: &ViewTransform,
    pos: P,
    selection: &[(usize, usize)],
) -> Option<(usize, usize, bool)> {
    let tolerance = node_tolerance(view) as f64;
    for &(si, ni) in selection {
        let Some(Shape::Path { path }) = layer.shapes.get(si) else {
            continue;
        };
        let Some(node) = path.nodes.get(ni) else {
            continue;
        };
        if !node.hout.is_zero() && node.pos.add(node.hout).dist(pos) <= tolerance {
            return Some((si, ni, true));
        }
        if !node.hin.is_zero() && node.pos.add(node.hin).dist(pos) <= tolerance {
            return Some((si, ni, false));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn handle_input(
    app: &mut RunesApp,
    ui: &mut Ui,
    response: &egui::Response,
    rect: Rect,
    view: &ViewTransform,
    font: &Font,
    layer: &Option<Layer>,
    master: usize,
) {
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    let released = ui.input(|i| i.pointer.primary_released());
    let double = response.double_clicked();
    let middle_down = ui.input(|i| i.pointer.middle_down());
    let modifiers = ui.input(|i| i.modifiers);
    let inside = response.contains_pointer() || app.editor.drag.is_some();

    if middle_down && app.editor.drag.is_none() {
        if let (Some(pointer), Some(tab)) = (pointer, app.editor.current()) {
            app.editor.drag = Some(Drag::Pan {
                start: pointer,
                center: tab.center,
            });
        }
    }

    if !inside {
        return;
    }
    let Some(pos) = pointer else { return };
    let font_pos = view.to_font(pos);
    let Some(tab) = app.editor.current().map(ViewTab::from_tab) else {
        return;
    };

    // Keyboard nudging.
    let (dx, dy, step, nudged) = ui.input(|i| {
        let mut dx = 0.0;
        let mut dy = 0.0;
        let mut any = false;
        if i.key_pressed(egui::Key::ArrowLeft) {
            dx -= 1.0;
            any = true;
        }
        if i.key_pressed(egui::Key::ArrowRight) {
            dx += 1.0;
            any = true;
        }
        if i.key_pressed(egui::Key::ArrowUp) {
            dy += 1.0;
            any = true;
        }
        if i.key_pressed(egui::Key::ArrowDown) {
            dy -= 1.0;
            any = true;
        }
        let step = if i.modifiers.command {
            100.0
        } else if i.modifiers.shift {
            10.0
        } else {
            1.0
        };
        (dx, dy, step, any)
    });
    if nudged && !tab.selection.is_empty() {
        if let Some(doc) = app.doc.as_mut() {
            doc.snapshot();
            doc.move_selection(
                tab.rune_id,
                tab.layer_id,
                &tab.selection,
                dx * step,
                dy * step,
            );
        }
    }

    if pressed {
        let metric_edge = if app.editor.tool == Tool::Select {
            let locks = metric_key_locks(&font, tab.rune_id);
            layer
                .as_ref()
                .and_then(|layer| hit_metric(layer, view, font_pos, locks))
        } else {
            None
        };
        let vertical_hit = if app.editor.tool == Tool::Select {
            let width = layer.as_ref().map(|layer| layer.width).unwrap_or(500.0);
            vertical_metric_handles(view, font.master_at(master), width)
                .into_iter()
                .find(|(_, rect)| rect.contains(pos))
        } else {
            None
        };
        if let Some((metric, _)) = vertical_hit {
            app.editor.drag = Some(Drag::VerticalMetric {
                metric,
                start: font_pos,
                start_value: metric.value(font.master_at(master)),
                snapshot: false,
            });
        } else if let Some(edge) = metric_edge {
            if let Some(layer) = layer {
                app.editor.drag = Some(Drag::Metric {
                    edge,
                    start: font_pos,
                    start_width: layer.width,
                    start_lsb: layer.lsb,
                    snapshot: false,
                });
            }
        } else {
            match app.editor.tool {
                Tool::Select => {
                    if let Some(tab) = app.editor.current_mut() {
                        tab.anchor = None;
                    }
                    if let Some(layer) = layer {
                        if let Some((si, ni, outgoing)) =
                            hit_handle(layer, view, font_pos, &tab.selection)
                        {
                            app.editor.drag = Some(Drag::Handle {
                                shape: si,
                                node: ni,
                                outgoing,
                                snapshot: false,
                            });
                        } else if let Some((si, ni)) = hit_node(layer, view, font_pos) {
                            let mut selection = tab.selection.clone();
                            if modifiers.shift || modifiers.command {
                                if let Some(index) = selection.iter().position(|p| *p == (si, ni)) {
                                    selection.remove(index);
                                } else {
                                    selection.push((si, ni));
                                }
                            } else if !selection.contains(&(si, ni)) {
                                selection = vec![(si, ni)];
                            }
                            if let Some(tab) = app.editor.current_mut() {
                                tab.selection = selection;
                            }
                            app.editor.drag = Some(Drag::Node {
                                start: font_pos,
                                snapshot: false,
                            });
                        } else {
                            app.editor.drag = Some(Drag::Marquee {
                                start: font_pos,
                                additive: modifiers.shift || modifiers.command,
                            });
                        }
                    }
                }
                Tool::Pen => {
                    let closed = pen_click(app, font_pos, view, &tab);
                    if closed {
                        app.editor.pen_path = None;
                    } else if let Some(layer) = layer {
                        if let Some((si, ni)) = hit_node(layer, view, font_pos) {
                            app.editor.drag = Some(Drag::PenDrag {
                                shape: si,
                                node: ni,
                                snapshot: false,
                            });
                        }
                    }
                }
                Tool::Pencil => {
                    app.editor.pencil = Some(vec![font_pos]);
                }
                Tool::Rectangle | Tool::Ellipse => {
                    app.editor.drag = Some(Drag::Primitive {
                        start: font_pos,
                        snapshot: false,
                    });
                }
                Tool::Hand => {
                    app.editor.drag = Some(Drag::Pan {
                        start: pos,
                        center: tab.center,
                    });
                }
                Tool::Measure => {
                    app.editor.measure = Some((font_pos, font_pos));
                    app.editor.drag = Some(Drag::Measure { start: font_pos });
                }
                Tool::Anchor => {
                    let existing = layer
                        .as_ref()
                        .and_then(|layer| hit_anchor(layer, view, font_pos));
                    if let Some(index) = existing {
                        if let Some(tab) = app.editor.current_mut() {
                            tab.anchor = Some(index);
                            tab.selection.clear();
                        }
                        app.editor.drag = Some(Drag::Anchor {
                            index,
                            snapshot: false,
                        });
                    } else {
                        let pos = P::new(font_pos.x.round(), font_pos.y.round());
                        let created = app
                            .doc
                            .as_mut()
                            .and_then(|doc| doc.add_anchor(tab.rune_id, tab.layer_id, pos));
                        if let Some(index) = created {
                            if let Some(tab) = app.editor.current_mut() {
                                tab.anchor = Some(index);
                                tab.selection.clear();
                            }
                            app.editor.drag = Some(Drag::Anchor {
                                index,
                                snapshot: true,
                            });
                        }
                    }
                }
                Tool::Guides => {
                    let existing = layer
                        .as_ref()
                        .and_then(|layer| hit_guide(layer, view, font_pos));
                    if let Some(index) = existing {
                        if let Some(tab) = app.editor.current_mut() {
                            tab.guide = Some(index);
                        }
                        app.editor.drag = Some(Drag::Guide {
                            index,
                            snapshot: false,
                        });
                    } else {
                        let guide = if modifiers.shift {
                            Guide::vertical(font_pos.x.round())
                        } else {
                            Guide::horizontal(font_pos.y.round())
                        };
                        let created = app
                            .doc
                            .as_mut()
                            .and_then(|doc| doc.add_guide(tab.rune_id, tab.layer_id, guide));
                        if let Some(index) = created {
                            if let Some(tab) = app.editor.current_mut() {
                                tab.guide = Some(index);
                            }
                            app.editor.drag = Some(Drag::Guide {
                                index,
                                snapshot: true,
                            });
                        }
                    }
                }
                Tool::Zoom => {
                    let factor = if modifiers.alt { 0.8 } else { 1.25 };
                    zoom_at(app, rect, pos, factor);
                }
                Tool::Rotate | Tool::Scale => {
                    let base = collect_selected_positions(layer, &tab.selection);
                    if base.is_empty() {
                        app.notify(t("Select points to transform"));
                    } else if let Some(origin) = selection_center(&base) {
                        let distance = (font_pos.x - origin.x).hypot(font_pos.y - origin.y);
                        if app.editor.tool == Tool::Rotate {
                            app.editor.drag = Some(Drag::Rotate {
                                origin,
                                start_angle: (font_pos.y - origin.y).atan2(font_pos.x - origin.x)
                                    as f32,
                                base,
                                snapshot: false,
                            });
                        } else {
                            app.editor.drag = Some(Drag::Scale {
                                origin,
                                start_dist: distance.max(1.0) as f32,
                                base,
                                snapshot: false,
                            });
                        }
                    }
                }
            }
        }
    }

    if double && app.editor.tool == Tool::Select {
        if let Some(layer) = layer {
            if let Some((si, ni)) = hit_node(layer, view, font_pos) {
                let mut selection = vec![];
                if let Some(Shape::Path { path }) = layer.shapes.get(si) {
                    for index in 0..path.nodes.len() {
                        selection.push((si, index));
                    }
                }
                let _ = ni;
                if let Some(tab) = app.editor.current_mut() {
                    tab.selection = selection;
                }
            }
        }
    }

    let mut drag = app.editor.drag.take();
    if let Some(state) = drag.as_mut() {
        match state {
            Drag::Node { start, snapshot } => {
                if ui.input(|i| i.pointer.any_down()) {
                    let delta_x = font_pos.x - start.x;
                    let delta_y = font_pos.y - start.y;
                    if delta_x != 0.0 || delta_y != 0.0 {
                        if !*snapshot {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.snapshot();
                            }
                            *snapshot = true;
                        }
                        let current = app.editor.current().map(ViewTab::from_tab);
                        if let Some(current) = current {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.move_selection(
                                    current.rune_id,
                                    current.layer_id,
                                    &current.selection,
                                    delta_x,
                                    delta_y,
                                );
                            }
                        }
                        *start = font_pos;
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::Handle {
                shape,
                node,
                outgoing,
                snapshot,
            } => {
                let (si, ni, out) = (*shape, *node, *outgoing);
                let node_data = layer.as_ref().and_then(|layer| {
                    if let Some(Shape::Path { path }) = layer.shapes.get(si) {
                        path.nodes.get(ni).map(|n| (n.pos, n.smooth))
                    } else {
                        None
                    }
                });
                if let Some((node_pos, smooth)) = node_data {
                    if ui.input(|i| i.pointer.any_down()) {
                        let mut handle = font_pos.sub(node_pos);
                        if modifiers.shift {
                            if handle.x.abs() > handle.y.abs() {
                                handle.y = 0.0;
                            } else {
                                handle.x = 0.0;
                            }
                        }
                        if !*snapshot {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.snapshot();
                            }
                            *snapshot = true;
                        }
                        if let Some(doc) = app.doc.as_mut() {
                            if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
                                if let Some(Shape::Path { path }) = layer.shapes.get_mut(si) {
                                    if let Some(node) = path.nodes.get_mut(ni) {
                                        if out {
                                            node.hout = handle;
                                        } else {
                                            node.hin = handle;
                                        }
                                        if smooth && !modifiers.alt {
                                            if out {
                                                node.hin = handle.mul(-1.0);
                                            } else {
                                                node.hout = handle.mul(-1.0);
                                            }
                                        }
                                    }
                                }
                            }
                            doc.touch();
                        }
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::Marquee { start, additive } => {
                if released {
                    let end = font_pos;
                    let min_x = start.x.min(end.x);
                    let max_x = start.x.max(end.x);
                    let min_y = start.y.min(end.y);
                    let max_y = start.y.max(end.y);
                    let mut selection = if *additive {
                        tab.selection.clone()
                    } else {
                        vec![]
                    };
                    if let Some(layer) = layer {
                        for (si, shape) in layer.shapes.iter().enumerate() {
                            let Shape::Path { path } = shape else {
                                continue;
                            };
                            for (ni, node) in path.nodes.iter().enumerate() {
                                if node.pos.x >= min_x
                                    && node.pos.x <= max_x
                                    && node.pos.y >= min_y
                                    && node.pos.y <= max_y
                                    && !selection.contains(&(si, ni))
                                {
                                    selection.push((si, ni));
                                }
                            }
                        }
                    }
                    if start.dist(end) * (view.scale as f64) < 3.0 && !*additive {
                        selection.clear();
                    }
                    if let Some(tab) = app.editor.current_mut() {
                        tab.selection = selection;
                    }
                    drag = None;
                }
            }
            Drag::Primitive { start, .. } => {
                if released {
                    let delta_x = font_pos.x - start.x;
                    let delta_y = font_pos.y - start.y;
                    if delta_x.abs() * view.scale as f64 > 3.0
                        || delta_y.abs() * view.scale as f64 > 3.0
                    {
                        let tool = app.editor.tool;
                        if let Some(doc) = app.doc.as_mut() {
                            if let Some(tab) = app.editor.current() {
                                if tool == Tool::Rectangle {
                                    let (x, y, w, h) = primitive_rect(*start, font_pos, modifiers);
                                    doc.add_rectangle(tab.rune_id, tab.layer_id, x, y, w, h);
                                } else {
                                    let (cx, cy, rx, ry) =
                                        primitive_ellipse(*start, font_pos, modifiers);
                                    doc.add_ellipse(tab.rune_id, tab.layer_id, cx, cy, rx, ry);
                                }
                            }
                        }
                    }
                    drag = None;
                    app.editor.tool = Tool::Select;
                }
            }
            Drag::Pan { start, center } => {
                if let Some(tab) = app.editor.current_mut() {
                    let zoom = tab.zoom.max(0.01);
                    tab.center = P::new(
                        center.x - ((pos.x - start.x) / zoom) as f64,
                        center.y + ((pos.y - start.y) / zoom) as f64,
                    );
                }
                if released || !middle_down {
                    drag = None;
                }
            }
            Drag::Measure { start } => {
                app.editor.measure = Some((*start, font_pos));
                if released {
                    drag = None;
                }
            }
            Drag::Rotate {
                origin,
                start_angle,
                base,
                snapshot,
            } => {
                if !*snapshot {
                    if let Some(doc) = app.doc.as_mut() {
                        doc.snapshot();
                    }
                    *snapshot = true;
                }
                let mut angle =
                    (font_pos.y - origin.y).atan2(font_pos.x - origin.x) as f32 - *start_angle;
                if modifiers.shift {
                    let step = std::f32::consts::PI / 12.0;
                    angle = (angle / step).round() * step;
                }
                let origin = *origin;
                let base = base.clone();
                apply_transform(app, &tab, &base, |p| {
                    let v = p.sub(origin);
                    let cos = angle.cos() as f64;
                    let sin = angle.sin() as f64;
                    P::new(
                        origin.x + v.x * cos - v.y * sin,
                        origin.y + v.x * sin + v.y * cos,
                    )
                });
                if released {
                    drag = None;
                }
            }
            Drag::Scale {
                origin,
                start_dist,
                base,
                snapshot,
            } => {
                if !*snapshot {
                    if let Some(doc) = app.doc.as_mut() {
                        doc.snapshot();
                    }
                    *snapshot = true;
                }
                let distance = ((font_pos.x - origin.x).powi(2) + (font_pos.y - origin.y).powi(2))
                    .sqrt() as f32;
                let factor = (distance / start_dist.max(1.0)).clamp(0.02, 40.0) as f64;
                let origin = *origin;
                let base = base.clone();
                apply_transform(app, &tab, &base, |p| {
                    P::new(
                        origin.x + (p.x - origin.x) * factor,
                        origin.y + (p.y - origin.y) * factor,
                    )
                });
                if released {
                    drag = None;
                }
            }
            Drag::VerticalMetric {
                metric,
                start,
                start_value,
                snapshot,
            } => {
                if ui.input(|i| i.pointer.any_down()) {
                    let value = *start_value + (font_pos.y - start.y);
                    if (*start_value - value).abs() > 1e-9 {
                        if !*snapshot {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.snapshot();
                            }
                            *snapshot = true;
                        }
                        if let Some(doc) = app.doc.as_mut() {
                            doc.set_vertical_metric(master, *metric, value);
                        }
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::Metric {
                edge,
                start,
                start_width,
                start_lsb,
                snapshot,
            } => {
                if ui.input(|i| i.pointer.any_down()) {
                    let edge = *edge;
                    let start_width = *start_width;
                    let start_lsb = *start_lsb;
                    let delta = font_pos.x - start.x;
                    if !*snapshot {
                        if let Some(doc) = app.doc.as_mut() {
                            doc.snapshot();
                        }
                        *snapshot = true;
                    }
                    if let Some(doc) = app.doc.as_mut() {
                        if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
                            match edge {
                                MetricEdge::Right => layer.width = (start_width + delta).max(10.0),
                                MetricEdge::Left => layer.lsb = start_lsb + delta,
                            }
                        }
                        doc.align_metric_keys();
                        doc.touch();
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::PenDrag {
                shape,
                node,
                snapshot,
            } => {
                let node_pos = layer.as_ref().and_then(|layer| {
                    if let Some(Shape::Path { path }) = layer.shapes.get(*shape) {
                        path.nodes.get(*node).map(|n| n.pos)
                    } else {
                        None
                    }
                });
                if let Some(node_pos) = node_pos {
                    if ui.input(|i| i.pointer.any_down()) {
                        let delta = font_pos.sub(node_pos);
                        if delta.len() * view.scale as f64 > 2.0 {
                            if !*snapshot {
                                if let Some(doc) = app.doc.as_mut() {
                                    doc.snapshot();
                                }
                                *snapshot = true;
                            }
                            if let Some(doc) = app.doc.as_mut() {
                                if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
                                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(*shape)
                                    {
                                        if let Some(node) = path.nodes.get_mut(*node) {
                                            node.hout = delta;
                                            node.hin = delta.mul(-1.0);
                                            node.smooth = true;
                                        }
                                    }
                                }
                                doc.touch();
                            }
                        }
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::Anchor { index, snapshot } => {
                if ui.input(|i| i.pointer.any_down()) {
                    let pos = P::new(font_pos.x.round(), font_pos.y.round());
                    let changed = layer
                        .as_ref()
                        .and_then(|layer| layer.anchors.get(*index))
                        .map(|anchor| anchor.pos != pos)
                        .unwrap_or(false);
                    if changed {
                        if !*snapshot {
                            if let Some(doc) = app.doc.as_mut() {
                                doc.snapshot();
                            }
                            *snapshot = true;
                        }
                        if let Some(doc) = app.doc.as_mut() {
                            doc.move_anchor(tab.rune_id, tab.layer_id, *index, pos);
                        }
                    }
                }
                if released {
                    drag = None;
                }
            }
            Drag::Guide { index, snapshot } => {
                let axis = layer
                    .as_ref()
                    .and_then(|layer| layer.guides.get(*index))
                    .map(|guide| guide.axis);
                if let Some(axis) = axis {
                    if ui.input(|i| i.pointer.any_down()) {
                        let pos = if axis == GuideAxis::Horizontal {
                            P::new(0.0, font_pos.y.round())
                        } else {
                            P::new(font_pos.x.round(), 0.0)
                        };
                        let current = layer
                            .as_ref()
                            .and_then(|layer| layer.guides.get(*index))
                            .map(|guide| guide.pos);
                        if current != Some(pos) {
                            if !*snapshot {
                                if let Some(doc) = app.doc.as_mut() {
                                    doc.snapshot();
                                }
                                *snapshot = true;
                            }
                            if let Some(doc) = app.doc.as_mut() {
                                doc.move_guide(tab.rune_id, tab.layer_id, *index, pos);
                            }
                        }
                    }
                }
                if released {
                    drag = None;
                }
            }
        }
    }
    app.editor.drag = drag;

    // Pencil strokes.
    if let Some(points) = app.editor.pencil.clone() {
        if ui.input(|i| i.pointer.primary_down()) {
            let mut points = points;
            if let Some(last) = points.last() {
                if last.dist(font_pos) * view.scale as f64 > 3.0 {
                    points.push(font_pos);
                    app.editor.pencil = Some(points);
                }
            }
        } else {
            app.editor.pencil = None;
            if points.len() >= 2 {
                if let Some(doc) = app.doc.as_mut() {
                    if let Some(tab) = app.editor.current() {
                        doc.snapshot();
                        let mut path = RPath::new(
                            points
                                .iter()
                                .map(|p| crate::model::Node::corner(p.x, p.y))
                                .collect(),
                            false,
                        );
                        smooth_pencil(&mut path);
                        if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
                            layer.shapes.push(Shape::Path { path });
                        }
                        doc.touch();
                    }
                }
            }
        }
    }
    let _ = (font, master);
}

fn pen_click(app: &mut RunesApp, pos: P, view: &ViewTransform, tab: &ViewTab) -> bool {
    let tolerance = node_tolerance(view) as f64;
    let mut closed = false;
    if let Some(doc) = app.doc.as_mut() {
        let pen_path = app.editor.pen_path;
        if let Some(path_index) = pen_path {
            if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
                if let Some(Shape::Path { path }) = layer.shapes.get_mut(path_index) {
                    if path.nodes.len() > 1 && path.nodes[0].pos.dist(pos) <= tolerance {
                        path.closed = true;
                        closed = true;
                    } else {
                        path.nodes.push(crate::model::Node::corner(pos.x, pos.y));
                    }
                    doc.touch();
                }
            }
            if closed {
                app.editor.pen_path = None;
            }
            if closed
                || path_index
                    < doc
                        .layer(tab.rune_id, tab.layer_id)
                        .map(|l| l.shapes.len())
                        .unwrap_or(0)
            {
                return closed;
            }
        }
        doc.snapshot();
        if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
            layer.shapes.push(Shape::Path {
                path: RPath::new(vec![crate::model::Node::corner(pos.x, pos.y)], false),
            });
            app.editor.pen_path = Some(layer.shapes.len() - 1);
            doc.touch();
        }
    }
    false
}

fn smooth_pencil(path: &mut RPath) {
    let n = path.nodes.len();
    if n < 3 {
        return;
    }
    for i in 0..n {
        let prev = path.nodes[(i + n - 1) % n].pos;
        let next = path.nodes[(i + 1) % n].pos;
        let tangent = next.sub(prev).mul(1.0 / 6.0);
        path.nodes[i].hout = tangent;
        path.nodes[i].hin = tangent.mul(-1.0);
        path.nodes[i].smooth = true;
    }
    if !path.closed {
        path.nodes[0].hin = P::ZERO;
        path.nodes[n - 1].hout = P::ZERO;
    }
}

fn primitive_rect(start: P, end: P, modifiers: egui::Modifiers) -> (f64, f64, f64, f64) {
    let mut width = (end.x - start.x).abs();
    let mut height = (end.y - start.y).abs();
    if modifiers.shift {
        let size = width.min(height);
        width = size;
        height = size;
    }
    if modifiers.alt {
        (start.x - width, start.y - height, width * 2.0, height * 2.0)
    } else {
        (start.x.min(end.x), start.y.min(end.y), width, height)
    }
}

fn primitive_ellipse(start: P, end: P, modifiers: egui::Modifiers) -> (f64, f64, f64, f64) {
    let mut dx = end.x - start.x;
    let mut dy = end.y - start.y;
    if modifiers.shift {
        let size = dx.abs().min(dy.abs());
        dx = size * if dx < 0.0 { -1.0 } else { 1.0 };
        dy = size * if dy < 0.0 { -1.0 } else { 1.0 };
    }
    if modifiers.alt {
        (start.x, start.y, dx.abs(), dy.abs())
    } else {
        (
            start.x + dx * 0.5,
            start.y + dy * 0.5,
            dx.abs() * 0.5,
            dy.abs() * 0.5,
        )
    }
}

fn collect_selected_positions(
    layer: &Option<Layer>,
    selection: &[(usize, usize)],
) -> Vec<((usize, usize), P)> {
    let mut out = Vec::new();
    let Some(layer) = layer else { return out };
    for &(si, ni) in selection {
        if let Some(Shape::Path { path }) = layer.shapes.get(si) {
            if let Some(node) = path.nodes.get(ni) {
                out.push(((si, ni), node.pos));
            }
        }
    }
    out
}

fn selection_center(base: &[((usize, usize), P)]) -> Option<P> {
    if base.is_empty() {
        return None;
    }
    let mut min = base[0].1;
    let mut max = base[0].1;
    for (_, p) in base {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    }
    Some(P::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5))
}

fn apply_transform(
    app: &mut RunesApp,
    tab: &ViewTab,
    base: &[((usize, usize), P)],
    transform: impl Fn(P) -> P,
) {
    let Some(doc) = app.doc.as_mut() else { return };
    if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
        for ((si, ni), original) in base {
            if let Some(Shape::Path { path }) = layer.shapes.get_mut(*si) {
                if let Some(node) = path.nodes.get_mut(*ni) {
                    node.pos = transform(*original);
                }
            }
        }
    }
    doc.touch();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Layer, Node, RPath, Shape, P};

    fn layer_with_square() -> Layer {
        let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
        layer.shapes.push(Shape::Path {
            path: RPath::new(
                vec![
                    Node::corner(0.0, 0.0),
                    Node::corner(100.0, 0.0),
                    Node::corner(100.0, 100.0),
                    Node::corner(0.0, 100.0),
                ],
                true,
            ),
        });
        layer
    }

    #[test]
    fn primitive_rect_draws_from_corner() {
        let m = egui::Modifiers::default();
        let (x, y, w, h) = primitive_rect(P::new(200.0, 300.0), P::new(100.0, 150.0), m);
        assert_eq!((x, y, w, h), (100.0, 150.0, 100.0, 150.0));
    }

    #[test]
    fn primitive_rect_shift_makes_square() {
        let m = egui::Modifiers {
            shift: true,
            ..Default::default()
        };
        let (_, _, w, h) = primitive_rect(P::new(0.0, 0.0), P::new(200.0, 80.0), m);
        assert_eq!(w, 80.0);
        assert_eq!(h, 80.0);
    }

    #[test]
    fn primitive_rect_alt_centers() {
        let m = egui::Modifiers {
            alt: true,
            ..Default::default()
        };
        let (x, y, w, h) = primitive_rect(P::new(100.0, 100.0), P::new(150.0, 120.0), m);
        assert_eq!((x, y, w, h), (50.0, 80.0, 100.0, 40.0));
    }

    #[test]
    fn ellipse_uses_corner_box() {
        let m = egui::Modifiers::default();
        let (cx, cy, rx, ry) = primitive_ellipse(P::new(0.0, 0.0), P::new(100.0, 50.0), m);
        assert_eq!((cx, cy, rx, ry), (50.0, 25.0, 50.0, 25.0));
    }

    #[test]
    fn hit_testing_finds_node_and_handles() {
        let layer = layer_with_square();
        let view = ViewTransform::new(Pos2::new(0.0, 200.0), 1.0);
        let hit = hit_node(&layer, &view, P::new(100.0, 100.0));
        assert_eq!(hit, Some((0, 2)));
        let miss = hit_node(&layer, &view, P::new(60.0, 60.0));
        assert!(miss.is_none());

        let mut layer = layer;
        if let Shape::Path { path } = &mut layer.shapes[0] {
            path.nodes[0].hout = P::new(40.0, 0.0);
        }
        let handle = hit_handle(&layer, &view, P::new(40.0, 0.0), &[(0, 0)]);
        assert_eq!(handle, Some((0, 0, true)));
    }

    #[test]
    fn context_menu_alternatives_switch_the_active_tool() {
        let tools = [
            Tool::Select,
            Tool::Pen,
            Tool::Pencil,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Rotate,
            Tool::Scale,
            Tool::Anchor,
            Tool::Guides,
            Tool::Measure,
            Tool::Zoom,
            Tool::Hand,
        ];
        let mut editor = crate::app::EditorState::default();
        for tool in tools {
            let alternatives = tool_alternatives(tool).to_vec();
            assert!(!alternatives.is_empty(), "{tool:?} needs alternatives");
            assert!(!alternatives.contains(&tool), "{tool:?} lists itself");
            for alternative in alternatives {
                // The menu can be opened on a tool that is not active.
                editor.tool = Tool::Select;
                assert!(
                    activate_alternative(&mut editor, tool, alternative),
                    "{alternative:?} is offered for {tool:?}"
                );
                assert_eq!(
                    editor.tool, alternative,
                    "the context-menu choice changes the active tool"
                );
            }
        }
        // A tool that is not in the source list must not be accepted.
        editor.tool = Tool::Pen;
        assert!(!activate_alternative(&mut editor, Tool::Pen, Tool::Hand));
        assert_eq!(editor.tool, Tool::Pen);
        assert!(!activate_alternative(&mut editor, Tool::Pen, Tool::Pen));
        assert_eq!(editor.tool, Tool::Pen);
    }

    #[test]
    fn pencil_smoothing_creates_handles() {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(50.0, 60.0),
                Node::corner(120.0, 10.0),
            ],
            false,
        );
        smooth_pencil(&mut path);
        assert!(path.nodes[1].smooth);
        assert!(!path.nodes[1].hout.is_zero());
        assert!(path.nodes[0].hin.is_zero());
        assert!(path.nodes[2].hout.is_zero());
    }
}

fn rgb_color(value: &str) -> Option<egui::Color32> {
    if value.len() != 7 || !value.starts_with('#') {
        return None;
    }
    let red = u8::from_str_radix(&value[1..3], 16).ok()?;
    let green = u8::from_str_radix(&value[3..5], 16).ok()?;
    let blue = u8::from_str_radix(&value[5..7], 16).ok()?;
    Some(egui::Color32::from_rgb(red, green, blue))
}
