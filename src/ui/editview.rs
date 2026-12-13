//! Edit View: drawing and node editing on a metrics canvas.

mod input;

pub use input::{Drag, PenPath, Readout};

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Margin, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};

use crate::app::{Action, RunesApp, Tool};
use crate::i18n::t;
use crate::icons::{self, Icon};
use crate::model::{
    ComponentSemantic, Font, GuideAxis, Layer, Master, RPath, Shape, VerticalMetric, P,
};
use crate::render::{self, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::ui::widgets;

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
                .inner_margin(Margin::symmetric(
                    theme::space::XL as i8,
                    theme::space::MD as i8,
                )),
        )
        .show_inside(ui, |ui| toolbar(app, ui));

    egui::TopBottomPanel::top("ev_tabs")
        .exact_height(theme::Theme::default().editor_tabs)
        .frame(
            egui::Frame::new()
                .fill(surface::paper())
                .inner_margin(Margin::symmetric(
                    theme::space::LG as i8,
                    theme::space::XXS as i8,
                )),
        )
        .show_inside(ui, |ui| tab_strip(app, ui));

    if app.show_inspector {
        egui::SidePanel::right("ev_inspector")
            .exact_width(theme::Theme::default().edit_sidebar)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(surface::panel())
                    .inner_margin(Margin::symmetric(
                        theme::space::XL as i8,
                        theme::space::LG as i8,
                    )),
            )
            .show_inside(ui, |ui| {
                crate::ui::inspector::edit_panel(app, ui);
            });
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(surface::canvas()))
        .show_inside(ui, |ui| canvas(app, ui));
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
    editor.set_tool(alternative);
    true
}

fn tool_shortcut(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => "V",
        Tool::Pen => "P",
        Tool::Pencil => "B",
        Tool::Rectangle => "R",
        Tool::Ellipse => "O",
        Tool::Corner => "C",
        Tool::Serif => "F",
        Tool::Rotate => "T",
        Tool::Scale => "S",
        Tool::Anchor => "A",
        Tool::Guides => "G",
        Tool::Measure => "M",
        Tool::Zoom => "Z",
        Tool::Hand => "H",
        Tool::Pixel => "X",
    }
}

/// Tools offered by a secondary click on a toolbar button: the other members
/// of its group. They have no button of their own while the group shows
/// `tool`, so the menu is the way to reach them; a group of one has none.
fn tool_alternatives(tool: Tool) -> Vec<Tool> {
    Tool::GROUPS[tool.group()]
        .iter()
        .copied()
        .filter(|member| *member != tool)
        .collect()
}

/// The tallest the menu of alternative tools grows before it scrolls.
const ALTERNATIVES_MAX_HEIGHT: f32 = 320.0;

fn toolbar(app: &mut RunesApp, ui: &mut Ui) {
    // The lower border of the toolbar, below the panel's inner margin.
    let bar_bottom = ui.max_rect().bottom() + theme::space::MD;
    crate::ui::hits::record(
        ui,
        "edit.toolbar",
        egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), ui.max_rect().top()..=bar_bottom),
    );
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

        egui::Frame::new()
            .fill(surface::field())
            .corner_radius(Radius::FULL)
            .inner_margin(Margin::same(theme::space::XS as i8))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::space::XXS;
                    for group in 0..Tool::GROUPS.len() {
                        let tool = app.editor.group_tool(group);
                        let active = app.editor.tool == tool;
                        let shortcut = tool_shortcut(tool);
                        let response = icons::round_icon_button(
                            ui,
                            tool.icon(),
                            30.0,
                            active,
                            &format!("{} ({})", tool.label(), shortcut),
                        );
                        if response.clicked() {
                            app.editor.set_tool(tool);
                        }
                        let alternatives = tool_alternatives(tool);
                        if alternatives.is_empty() {
                            continue;
                        }
                        // A small corner mark tells that more tools wait
                        // behind the button.
                        let corner = response.rect.right_bottom() - Vec2::new(5.0, 5.0);
                        let color = if active {
                            ink::accent_ink()
                        } else {
                            ink::faint()
                        };
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![
                                corner + Vec2::new(2.5, -3.5),
                                corner + Vec2::new(2.5, 2.5),
                                corner + Vec2::new(-3.5, 2.5),
                            ],
                            color,
                            Stroke::NONE,
                        ));
                        // The menu hangs below the toolbar instead of opening
                        // at the pointer over the buttons (#42).
                        let anchor = egui::Rect::from_min_max(
                            response.rect.left_top(),
                            egui::pos2(response.rect.right(), bar_bottom),
                        );
                        let menu = egui::Popup::context_menu(&response)
                            .anchor(anchor)
                            .align(egui::RectAlign::BOTTOM_START)
                            .align_alternatives(&[
                                egui::RectAlign::BOTTOM_START,
                                egui::RectAlign::BOTTOM_END,
                            ])
                            .gap(theme::space::XS)
                            .show(|ui| {
                                crate::app::menu_begin(ui);
                                ui.label(
                                    egui::RichText::new(t("Alternative tools"))
                                        .font(theme::font_bold(theme::type_scale::CAPTION))
                                        .color(ink::section()),
                                );
                                egui::ScrollArea::vertical()
                                    .max_height(ALTERNATIVES_MAX_HEIGHT)
                                    .show(ui, |ui| {
                                        for alternative in &alternatives {
                                            let shortcut = tool_shortcut(*alternative);
                                            let response = crate::app::menu_icon_item(
                                                ui,
                                                alternative.icon(),
                                                &format!("{}\t{}", alternative.label(), shortcut),
                                                true,
                                            );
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
                            });
                        if let Some(menu) = menu {
                            crate::ui::hits::record_raw("tool.alternatives", menu.response.rect);
                        }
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
            if widgets::panel_toggle(
                ui,
                Icon::PanelRight,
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
            let snap = widgets::toggle_icon_button(
                ui,
                Icon::Magnet,
                28.0,
                app.editor.snap,
                t("Snap to nodes, guides and metrics (Ctrl switches it off)"),
            );
            crate::ui::hits::record(ui, "editor.snap", snap.rect);
            if snap.clicked() {
                app.editor.snap = !app.editor.snap;
            }
            let preview = widgets::toggle_icon_button(
                ui,
                Icon::PixelPreview,
                28.0,
                app.editor.pixel_preview.is_some(),
                t("Pixel preview: the rune as a screen shows it at a small size"),
            );
            crate::ui::hits::record(ui, "editor.pixel_preview", preview.rect);
            if preview.clicked() {
                app.editor.pixel_preview = match app.editor.pixel_preview {
                    Some(_) => None,
                    None => Some(16),
                };
            }
            if let Some(mut ppem) = app.editor.pixel_preview {
                ui.add_space(theme::space::XS);
                let options: Vec<(u32, String)> = crate::pixels::PREVIEW_SIZES
                    .iter()
                    .map(|size| (*size, crate::tr!("{} px/em", size)))
                    .collect();
                widgets::select(ui, "editor.pixel_size", &mut ppem, &options, 92.0);
                app.editor.pixel_preview = Some(ppem);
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

    // Tabs that do not fit scroll sideways, with the wheel too; the active
    // one scrolls into view whenever it changes.
    let shown = ui.id().with("tab-strip-shown");
    let reveal =
        ui.data(|data| data.get_temp::<(usize, usize)>(shown)) != Some((active, tabs.len()));
    ui.data_mut(|data| data.insert_temp(shown, (active, tabs.len())));
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XXS;
        ui.style_mut().always_scroll_the_only_direction = true;
        let room = (ui.available_width() - 24.0 - theme::space::XXS).max(0.0);
        egui::ScrollArea::horizontal()
            .id_salt("tab-strip")
            .max_width(room)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    for (index, (name, unicode)) in tabs.iter().enumerate() {
                        let is_active = index == active;
                        let font = theme::font(theme::type_scale::LABEL);
                        let label = format!("{}  {}", name, unicode);
                        let galley =
                            ui.painter()
                                .layout_no_wrap(label.clone(), font.clone(), ink::text());
                        let width = galley.size().x + 46.0;
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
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
                        crate::ui::hits::record(ui, format!("tab.{index}"), rect);
                        if is_active && reveal {
                            response.scroll_to_me(None);
                        }
                        if close_response.clicked() || response.middle_clicked() {
                            close = Some(index);
                        } else if response.clicked() {
                            select = Some(index);
                        }
                    }
                });
            });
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

    // The layer that is edited decides which metrics apply.
    if let (Some(doc), Some(tab)) = (app.doc.as_mut(), app.editor.current()) {
        if let Some(master) = doc
            .layer(tab.rune_id, tab.layer_id)
            .map(|layer| layer.master)
        {
            doc.active_master = master.min(doc.font.masters.len().saturating_sub(1));
        }
    }
    init_view(app, rect);

    input::handle_input(app, ui, &response, rect);
    let mut chosen = Vec::new();
    response.context_menu(|ui| app.canvas_menu(ui, &mut chosen));
    app.actions.extend(chosen);

    // The document steps aside while drawing, so nothing has to be copied.
    let Some(doc) = app.doc.take() else { return };
    if app.editor.current().is_some() {
        draw_canvas(app, ui, &doc, rect, &response);
    }
    app.doc = Some(doc);
}

fn draw_canvas(
    app: &mut RunesApp,
    ui: &mut Ui,
    doc: &crate::document::Document,
    rect: Rect,
    response: &egui::Response,
) {
    let Some(tab) = app.editor.current().map(ViewTab::from_tab) else {
        return;
    };
    let painter = ui.painter_at(rect);
    let font = &doc.font;
    let layer = doc.layer(tab.rune_id, tab.layer_id);
    let view = build_view(rect, &tab);
    let master = doc.active_master;
    let m = font.master_at(master);
    let width = layer.map(|l| l.width).unwrap_or(500.0);
    let metric_locks = metric_key_locks(font, tab.rune_id);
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
                let on_point = app.editor.show_nodes
                    && layer.is_some_and(|layer| {
                        layer.visible
                            && input::grabs_point(layer, &view, view.to_font(hover), &tab.selection)
                    });
                if !on_point
                    && vertical_metric_handles(&view, m, width)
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
    if let Some(image) = layer.and_then(|layer| layer.background.as_ref()) {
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

    // The pixel tool works on the grid, so it shows the grid while active.
    if app.editor.show_grid || app.editor.tool == Tool::Pixel {
        draw_grid(&clip, &view, &font.grid, artboard.intersect(rect));
    }

    // Composite all visible layers of the master so masks above the active
    // layer are visible while editing.
    let visible = layer.is_some_and(|layer| layer.visible);
    let stack = doc
        .rune(tab.rune_id)
        .map(|rune| edited_stack(rune, tab.layer_id, master, app.workspace_lite()))
        .unwrap_or_default();
    for (index, other) in stack.iter().enumerate() {
        if other.mask {
            continue;
        }
        let contours = render::view_contours(font, other, master, &view, clip.clip_rect());
        let masks: Vec<Vec<Vec<Pos2>>> = stack[index + 1..]
            .iter()
            .filter(|l| l.mask)
            .map(|mask| {
                let mask_contours =
                    render::view_contours(font, mask, master, &view, clip.clip_rect());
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
    // Mask shapes stay editable: show them as a dashed accent guide.
    for mask in stack.iter().filter(|l| l.mask) {
        let contours = render::view_contours(font, mask, master, &view, clip.clip_rect());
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

    if let (Some(ppem), Some(layer)) = (app.editor.pixel_preview, layer) {
        draw_pixel_preview(&clip, &view, font, layer, master, m, ppem);
    }
    if visible {
        draw_boolean_guides(app, ui, &clip, &view, doc, &tab);
    }
    if app.editor.show_metrics {
        draw_metrics(&clip, &metric_labels, &view, m, width, metric_locks);
    }
    if app.editor.show_nodes && visible {
        if let Some(layer) = layer {
            draw_selected_components(&clip, &view, font, layer, &tab.selection, master);
            draw_nodes(
                &clip,
                &view,
                layer,
                &tab.selection,
                tab.anchor,
                font,
                master,
            );
        }
    }
    draw_tool_preview(app, ui, &clip, &view, doc, &tab, response);

    // The freehand stroke exists only in the pointer state until release, so
    // draw its live line here instead of waiting for the finished path. Without this the pencil looks like it does nothing while drawing.
    if let Some(points) = &app.editor.pencil {
        let screen: Vec<Pos2> = points.iter().map(|point| view.to_screen(*point)).collect();
        if screen.len() >= 2 {
            clip.add(egui::Shape::line(
                screen.clone(),
                Stroke::new(1.6_f32, ink::accent_ink()),
            ));
        }
        if let Some(last) = screen.last() {
            clip.circle_filled(*last, 2.2, ink::accent_ink());
        }
    }

    if let Some(layer) = layer {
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
                let value = if horizontal { guide.pos.y } else { guide.pos.x };
                let value = if (value - value.round()).abs() < 0.05 {
                    format!("{} {}", if horizontal { "y" } else { "x" }, value.round())
                } else {
                    format!("{} {value:.1}", if horizontal { "y" } else { "x" })
                };
                let galley =
                    clip.layout_no_wrap(value, theme::font(theme::type_scale::MICRO), ink::text());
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
        if let Some(layer) = layer {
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

    if let Some((start, end)) = app.editor.drag.as_ref().and_then(Drag::marquee) {
        let marquee = Rect::from_two_pos(view.to_screen(start), view.to_screen(end));
        painter.rect_filled(marquee, Radius::NONE, ink::alpha(ink::accent_ink(), 16));
        painter.rect_stroke(
            marquee,
            Radius::NONE,
            Stroke::new(1.0_f32, ink::accent_ink().linear_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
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
        let label = input::measure_text(a, b);
        let mid = Pos2::new((pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5);
        chip_label(&painter, mid + Vec2::new(0.0, -14.0), &label);
    }

    // The rune's name and code point already sit in its tab above the
    // canvas; repeating them in a floating pill only covered the drawing.

    let is_drawn = layer.is_some_and(|layer| !layer.shapes.is_empty());
    let hint = if !visible {
        t("This layer is hidden. Show it in the layer list to edit it.")
    } else if !is_drawn {
        t("Use the pen (P), pencil (B) or shape tools to draw")
    } else {
        ""
    };
    if !hint.is_empty() && app.editor.drag.is_none() {
        painter.text(
            rect.center_bottom() - Vec2::new(0.0, 36.0),
            Align2::CENTER_CENTER,
            hint,
            theme::font(theme::type_scale::CAPTION),
            ink::faint(),
        );
    }

    if response.hovered() {
        let panning = app.editor.drag.as_ref().is_some_and(Drag::is_pan);
        let icon = match app.editor.tool {
            _ if panning => CursorIcon::Grabbing,
            Tool::Select => CursorIcon::Default,
            Tool::Pen
            | Tool::Pencil
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::Measure
            | Tool::Anchor
            | Tool::Guides
            | Tool::Pixel
            | Tool::Corner
            | Tool::Serif => CursorIcon::Crosshair,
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

/// Smallest and largest pixels per unit.
pub(crate) const MIN_ZOOM: f32 = 0.02;
pub(crate) const MAX_ZOOM: f32 = 40.0;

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
    let zoom = (tab.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    tab.zoom = zoom;
    tab.center = P::new(
        ((rect.center().x - pointer.x) / zoom) as f64 + before.x,
        ((pointer.y - rect.center().y) / zoom) as f64 + before.y,
    );
}

/// Layers the canvas shows. Backups and design space layers are not part of the
/// drawing and only appear alone, while they are edited. A hidden layer stays
/// hidden even then.
fn edited_stack(rune: &crate::model::Rune, active: u64, master: usize, lite: bool) -> Vec<&Layer> {
    if lite {
        return rune.master_layer(master).into_iter().collect();
    }
    let stack = render::layer_stack(rune, master);
    match rune.layers.iter().find(|layer| layer.id == active) {
        Some(layer) if layer.visible && !stack.iter().any(|other| other.id == active) => {
            vec![layer]
        }
        _ => stack,
    }
}

/// Lines of the document grid. The subdivision appears as soon as its lines
/// are far enough apart to be told from each other.
fn draw_grid(
    painter: &egui::Painter,
    view: &ViewTransform,
    grid: &crate::model::GridSettings,
    area: Rect,
) {
    const CLOSEST: f64 = 6.0;
    let scale = f64::from(view.scale);
    let lines = |spacing: f64, alpha: u8| {
        if !(spacing * scale >= CLOSEST) {
            return;
        }
        let stroke = Stroke::new(1.0_f32, ink::alpha(ink::text(), alpha));
        let (low, high) = (
            view.to_font(area.left_bottom()),
            view.to_font(area.right_top()),
        );
        let steps = |from: f64, to: f64| {
            let range = (from / spacing).ceil() as i64..=(to / spacing).floor() as i64;
            range.map(move |step| step as f64 * spacing)
        };
        for x in steps(low.x, high.x) {
            painter.vline(view.to_screen(P::new(x, 0.0)).x, area.y_range(), stroke);
        }
        for y in steps(low.y, high.y) {
            painter.hline(area.x_range(), view.to_screen(P::new(0.0, y)).y, stroke);
        }
    };
    lines(grid.spacing / f64::from(grid.subdivision.max(1)), 9);
    lines(grid.spacing, 22);
}

/// The rune sampled at `ppem` pixels per em, painted over its outline: each
/// pixel is as dark as the share of it the outline covers, the outline stays
/// visible as a thin accent line on top.
fn draw_pixel_preview(
    painter: &egui::Painter,
    view: &ViewTransform,
    font: &Font,
    layer: &crate::model::Layer,
    master: usize,
    metrics: &crate::model::Master,
    ppem: u32,
) {
    let raster = crate::pixels::rasterize(
        font,
        layer,
        master,
        ppem,
        metrics.descender,
        metrics.ascender,
    );
    let corner = |column: usize, row: usize| {
        view.to_screen(P::new(
            raster.origin.x + column as f64 * raster.cell,
            raster.origin.y + row as f64 * raster.cell,
        ))
    };
    let whole = Rect::from_two_pos(corner(0, 0), corner(raster.columns, raster.rows));
    painter.rect_filled(
        whole,
        Radius::NONE,
        ink::alpha(surface::panel_raised(), 235),
    );
    let dark = ink::text_strong();
    for row in 0..raster.rows {
        for column in 0..raster.columns {
            let coverage = raster.at(column, row);
            if coverage <= 0.0 {
                continue;
            }
            let cell = Rect::from_two_pos(corner(column, row), corner(column + 1, row + 1));
            painter.rect_filled(
                cell,
                Radius::NONE,
                ink::alpha(dark, (coverage * 255.0).round() as u8),
            );
        }
    }
    // Pixel edges, once they are far enough apart to be seen.
    if raster.cell * f64::from(view.scale) >= 5.0 {
        let stroke = Stroke::new(1.0_f32, ink::alpha(ink::text(), 18));
        for column in 0..=raster.columns {
            let x = corner(column, 0).x;
            painter.vline(x, whole.y_range(), stroke);
        }
        for row in 0..=raster.rows {
            let y = corner(0, row).y;
            painter.hline(whole.x_range(), y, stroke);
        }
    }
    let contours = render::view_contours(font, layer, master, view, painter.clip_rect());
    for contour in &contours {
        let mut points: Vec<Pos2> = contour.points.iter().map(|p| view.to_screen(*p)).collect();
        if contour.closed {
            if let Some(first) = points.first().copied() {
                points.push(first);
            }
        }
        painter.add(egui::Shape::line(
            points,
            Stroke::new(1.2_f32, ink::accent_ink()),
        ));
    }
}

/// Components have no nodes, so a selected one is marked by its outline.
fn draw_selected_components(
    painter: &egui::Painter,
    view: &ViewTransform,
    font: &Font,
    layer: &Layer,
    selection: &[(usize, usize)],
    master: usize,
) {
    for (shape, _) in selection {
        for path in font
            .component_paths(layer, *shape, master)
            .unwrap_or_default()
        {
            let points = render::flatten_for_view(&path, view, painter.clip_rect());
            painter.add(egui::Shape::line(
                points.iter().map(|point| view.to_screen(*point)).collect(),
                Stroke::new(1.8_f32, ink::accent_dark()),
            ));
        }
    }
}

/// What the current tool is about to do: the next pen segment, the box that can
/// be scaled, the lines a drag snapped to and its values.
fn draw_tool_preview(
    app: &RunesApp,
    ui: &Ui,
    painter: &egui::Painter,
    view: &ViewTransform,
    doc: &crate::document::Document,
    tab: &ViewTab,
    response: &egui::Response,
) {
    let accent = ink::accent_ink();
    if let Some(readout) = &app.editor.readout {
        let area = painter.clip_rect();
        let thin = Stroke::new(1.0_f32, accent.linear_multiply(0.8));
        if let Some(x) = readout.x {
            painter.vline(view.to_screen(P::new(x, 0.0)).x, area.y_range(), thin);
        }
        if let Some(y) = readout.y {
            painter.hline(area.x_range(), view.to_screen(P::new(0.0, y)).y, thin);
        }
        if let Some(pointer) = ui.input(|input| input.pointer.latest_pos()) {
            if !readout.text.is_empty() {
                let overlay = ui.painter().with_clip_rect(response.rect);
                chip_label(&overlay, pointer + Vec2::new(0.0, -26.0), &readout.text);
            }
        }
    }
    let Some(layer) = doc.layer(tab.rune_id, tab.layer_id) else {
        return;
    };
    match app.editor.tool {
        Tool::Pen if app.editor.drag.is_none() => {
            let (Some((_, path)), Some(pointer)) =
                (app.editor.open_pen_path(doc), response.hover_pos())
            else {
                return;
            };
            let Some(last) = path.nodes.last() else {
                return;
            };
            let target = view.to_font(pointer);
            let next = RPath::new(
                vec![last.clone(), crate::model::Node::corner(target.x, target.y)],
                false,
            );
            let points = render::flatten_for_view(&next, view, painter.clip_rect());
            painter.add(egui::Shape::line(
                points.iter().map(|point| view.to_screen(*point)).collect(),
                Stroke::new(1.2_f32, accent.linear_multiply(0.7)),
            ));
        }
        Tool::Rotate | Tool::Scale => {
            let selection = if tab.selection.is_empty() {
                layer.full_selection()
            } else {
                tab.selection.clone()
            };
            let Some(area) =
                crate::edits::selection_box(&doc.font, layer, layer.master, &selection)
            else {
                return;
            };
            let frame = Rect::from_two_pos(view.to_screen(area.0), view.to_screen(area.1));
            let stroke = Stroke::new(1.0_f32, accent.linear_multiply(0.7));
            painter.rect_stroke(frame, Radius::NONE, stroke, egui::StrokeKind::Middle);
            if app.editor.tool == Tool::Scale {
                for grip in input::box_grips(area) {
                    let grip = Rect::from_center_size(view.to_screen(grip), Vec2::splat(8.0));
                    painter.rect_filled(grip, Radius::NONE, surface::panel_raised());
                    let stroke = Stroke::new(1.4_f32, accent);
                    painter.rect_stroke(grip, Radius::NONE, stroke, egui::StrokeKind::Inside);
                }
            } else {
                let center = frame.center();
                painter.circle_stroke(center, 5.0, Stroke::new(1.4_f32, accent));
            }
        }
        _ => {}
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

/// Previews a boolean operation while the pointer rests on its button: what
/// the operation replaces fades, the outcome shows in the accent colour on
/// top, and the path that acts on the others, the frontmost selected one,
/// gets a dashed accent outline.
fn draw_boolean_guides(
    app: &RunesApp,
    ui: &Ui,
    painter: &egui::Painter,
    view: &ViewTransform,
    doc: &crate::document::Document,
    tab: &ViewTab,
) {
    let Some(op) = app.editor.boolean_preview(ui.ctx()) else {
        return;
    };
    if app.editor.tool != Tool::Select {
        return;
    }
    // Keep painting while the pointer rests, so the preview also leaves with
    // it.
    ui.ctx().request_repaint();
    // The document is out of `app` while the canvas draws, so the closed
    // paths of the selection are gathered from `doc` here.
    let Some(layer) = doc.layer(tab.rune_id, tab.layer_id) else {
        return;
    };
    let shapes: Vec<usize> = tab
        .selection
        .iter()
        .map(|(shape, _)| *shape)
        .filter(|shape| {
            matches!(layer.shapes.get(*shape), Some(Shape::Path { path }) if path.is_fillable())
        })
        .collect();
    let Some((base, operand)) = doc.boolean_operands(tab.rune_id, tab.layer_id, &shapes) else {
        return;
    };
    let upem = doc.font.units_per_em;
    let contour = |shape: usize, path: &RPath| render::Contour {
        points: render::flatten_path(path, upem),
        closed: true,
        depth: 0,
        shape,
        from_component: false,
    };

    let base_paths: Vec<RPath> = base.iter().map(|(_, path)| path.clone()).collect();
    if let Some(combined) = crate::boolean::combine(&base_paths, &operand.1, op, upem) {
        let replaced: Vec<render::Contour> = combined
            .replaced
            .iter()
            .map(|position| contour(base[*position].0, &base[*position].1))
            .chain(std::iter::once(contour(operand.0, &operand.1)))
            .collect();
        render::draw_outlines(
            painter,
            view,
            &replaced,
            ink::alpha(surface::panel_raised(), 215),
            None,
        );
        let result: Vec<render::Contour> = combined
            .paths
            .iter()
            .map(|path| contour(operand.0, path))
            .collect();
        render::draw_outlines(
            painter,
            view,
            &result,
            ink::alpha(ink::accent_ink(), 150),
            Some(Stroke::new(1.5_f32, ink::accent_ink())),
        );
    }

    let mut points: Vec<Pos2> = render::flatten_path(&operand.1, upem)
        .into_iter()
        .map(|point| view.to_screen(point))
        .collect();
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    for pair in points.windows(2) {
        dashed_line(
            painter,
            pair[0],
            pair[1],
            Stroke::new(1.5_f32, ink::accent_ink()),
            5.0,
        );
    }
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
    let galley = painter.layout_no_wrap(
        text.to_string(),
        theme::font(theme::type_scale::MICRO),
        ink::on_accent(),
    );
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
            if node.serif.is_some() {
                painter.circle_stroke(
                    center,
                    8.0,
                    Stroke::new(1.4_f32, component_color(ComponentSemantic::Corner)),
                );
            }
            if node.locked {
                // A locked node keeps its outline; a dot in the middle marks it.
                painter.circle_filled(
                    center,
                    1.7,
                    if selected {
                        ink::accent_dark()
                    } else {
                        ink::node_corner()
                    },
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

/// Whether width and left sidebearing follow a key.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_canvas_never_draws_a_hidden_layer() {
        let mut rune = crate::model::Rune::new(1, "A", Some(65));
        rune.layers.push(Layer::new_master(10, "Regular", 0, 500.0));
        let mut backup = Layer::new_master(11, "Backup", 0, 500.0);
        backup.kind = crate::model::LayerKind::Backup;
        rune.layers.push(backup);
        let ids = |rune: &crate::model::Rune, active| -> Vec<u64> {
            edited_stack(rune, active, 0, false)
                .iter()
                .map(|layer| layer.id)
                .collect()
        };
        assert_eq!(ids(&rune, 10), [10]);
        assert_eq!(ids(&rune, 11), [11], "an edited backup is shown alone");
        rune.layers[1].visible = false;
        assert_eq!(ids(&rune, 11), [10]);
        rune.layers[0].visible = false;
        assert!(ids(&rune, 10).is_empty());
    }

    #[test]
    fn context_menu_alternatives_switch_the_active_tool() {
        let mut editor = crate::app::EditorState::default();
        for tool in Tool::ALL {
            let alternatives = tool_alternatives(tool);
            assert!(!alternatives.contains(&tool), "{tool:?} lists itself");
            for alternative in alternatives {
                // An alternative never has a button of its own next to the
                // tool: both share one toolbar group.
                assert_eq!(alternative.group(), tool.group());
                // The menu can be opened on a tool that is not active.
                editor.set_tool(Tool::Select);
                assert!(
                    activate_alternative(&mut editor, tool, alternative),
                    "{alternative:?} is offered for {tool:?}"
                );
                assert_eq!(
                    editor.tool, alternative,
                    "the context-menu choice changes the active tool"
                );
                assert_eq!(editor.group_tool(tool.group()), alternative);
            }
        }
        // A tool that is not in the source list must not be accepted.
        editor.set_tool(Tool::Pen);
        assert!(!activate_alternative(&mut editor, Tool::Pen, Tool::Hand));
        assert_eq!(editor.tool, Tool::Pen);
        assert!(!activate_alternative(&mut editor, Tool::Pen, Tool::Pen));
        assert_eq!(editor.tool, Tool::Pen);
    }

    #[test]
    fn every_tool_sits_in_exactly_one_toolbar_group() {
        let mut seen = Vec::new();
        for group in Tool::GROUPS {
            assert!(!group.is_empty());
            for tool in *group {
                assert!(!seen.contains(tool), "{tool:?} appears twice");
                seen.push(*tool);
            }
        }
        assert_eq!(seen.len(), Tool::ALL.len());
        for tool in Tool::ALL {
            assert!(seen.contains(&tool), "{tool:?} has no button");
        }
        // Groups that offer alternatives: pen tools, shapes, corners, transforms,
        // measuring, and navigation.
        assert_eq!(tool_alternatives(Tool::Pen), [Tool::Pencil, Tool::Pixel]);
        assert_eq!(tool_alternatives(Tool::Ellipse), [Tool::Rectangle]);
        assert!(tool_alternatives(Tool::Select).is_empty());
        assert_eq!(tool_alternatives(Tool::Corner), [Tool::Serif]);
        assert!(tool_alternatives(Tool::Anchor).is_empty());
    }

    #[test]
    fn a_group_button_shows_the_tool_used_last() {
        let mut editor = crate::app::EditorState::default();
        let pens = Tool::Pen.group();
        assert_eq!(editor.group_tool(pens), Tool::Pen);
        editor.set_tool(Tool::Pixel);
        assert_eq!(editor.group_tool(pens), Tool::Pixel);
        editor.set_tool(Tool::Select);
        assert_eq!(
            editor.group_tool(pens),
            Tool::Pixel,
            "the group remembers it"
        );
        editor.set_tool(Tool::Pencil);
        assert_eq!(editor.group_tool(pens), Tool::Pencil);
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
