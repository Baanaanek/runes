//! Pointer and keyboard input of the canvas.
//!
//! A gesture keeps the layer it started with and derives every frame from it.
//! Rounding and snapping therefore never add up, Escape can take everything
//! back, and a gesture is exactly one undo step.

use eframe::egui::{self, Key, Modifiers, PointerButton, Pos2, Rect, Ui};

use super::{build_view, metric_key_locks, vertical_metric_handles, ViewTab};
use crate::app::{EditorState, Modal, RunesApp, Tool};
use crate::document::{Document, StepName};
use crate::drawing::{
    around, bounds, closest_on_outline, fit_stroke, rotation, round_node, HandleMode,
};
use crate::edits::selection_box;
use crate::i18n::t;
use crate::model::{
    Affine, Font, Guide, GuideAxis, Layer, Master, MetricField, Node, RPath, Shape, VerticalMetric,
    P,
};
use crate::render::ViewTransform;
use crate::tr;

/// Outlines live on whole units.
const UNIT: f64 = 1.0;
/// Movement in pixels that tells a drag from a click.
const CLICK_SLOP: f32 = 3.0;
const NODE_REACH: f64 = 8.0;
const OUTLINE_REACH: f64 = 6.0;
const SNAP_REACH: f64 = 5.0;

/// A running pointer gesture.
pub struct Drag {
    kind: Kind,
    button: PointerButton,
    start: P,
    start_screen: Pos2,
    current: P,
    rune_id: u64,
    layer_id: u64,
    base: Option<Layer>,
    /// The pointer left the place where it was pressed.
    moved: bool,
    /// The gesture owns the newest undo step.
    recorded: bool,
}

#[derive(Clone)]
enum Kind {
    Pan {
        center: P,
    },
    Marquee {
        kept: Vec<(usize, usize)>,
    },
    Move {
        /// Selected node under the pointer; it lands on the grid.
        grabbed: Option<P>,
    },
    Handle {
        shape: usize,
        node: usize,
        outgoing: bool,
    },
    Pen {
        shape: usize,
        node: usize,
        /// The click closed the contour, so the incoming handle follows.
        closing: bool,
    },
    Pencil,
    /// Sets (`on`) or clears pixels along the drag; `last` is where the
    /// previous frame left off.
    Pixel {
        on: bool,
        last: P,
    },
    Shape(Tool),
    Rotate {
        origin: P,
        selection: Vec<(usize, usize)>,
    },
    Scale {
        origin: P,
        selection: Vec<(usize, usize)>,
        /// Side or corner of the box that was grabbed.
        grip: Option<P>,
    },
    Measure,
    /// Rounds the corner nodes of each path; the drag sets the radius.
    Corner {
        targets: Vec<(usize, Vec<usize>)>,
    },
    Anchor {
        index: usize,
    },
    Guide {
        index: usize,
        axis: GuideAxis,
    },
    Metric {
        edge: MetricEdge,
        value: f64,
        center: P,
    },
    VerticalMetric {
        metric: VerticalMetric,
        value: f64,
    },
}

impl Kind {
    /// Name of the history step the gesture takes.
    fn step_name(&self) -> StepName {
        match self {
            Kind::Move { .. } | Kind::Handle { .. } => StepName::new("Move"),
            Kind::Pen { .. } | Kind::Pencil => DRAW_PATH,
            Kind::Pixel { .. } => StepName::new("Draw Pixels"),
            Kind::Shape(Tool::Ellipse) => StepName::new("Draw Ellipse"),
            Kind::Shape(_) => StepName::new("Draw Rectangle"),
            Kind::Rotate { .. } => StepName::new("Rotate"),
            Kind::Scale { .. } => StepName::new("Scale"),
            Kind::Corner { .. } => StepName::new("Round Corners"),
            Kind::Anchor { .. } => StepName::new("Move Anchor"),
            Kind::Guide { .. } => StepName::new("Move Guide"),
            Kind::Metric { .. } => StepName::new("Metrics"),
            Kind::VerticalMetric { .. } => StepName::new("Vertical metrics"),
            Kind::Pan { .. } | Kind::Marquee { .. } | Kind::Measure => StepName::EDIT,
        }
    }
}

const DRAW_PATH: StepName = StepName::new("Draw Path");

/// Runs part of a gesture with the steps it takes called `name`.
fn named<R>(app: &mut RunesApp, name: StepName, run: impl FnOnce(&mut RunesApp) -> R) -> R {
    if let Some(doc) = app.doc.as_mut() {
        doc.name_steps(Some(name));
    }
    let result = run(app);
    if let Some(doc) = app.doc.as_mut() {
        doc.name_steps(None);
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricEdge {
    Left,
    Right,
}

/// Values of the running gesture, shown next to the pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    pub text: String,
    /// Positions the gesture snapped to.
    pub x: Option<f64>,
    pub y: Option<f64>,
}

/// The open contour the pen continues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PenPath {
    pub rune_id: u64,
    pub layer_id: u64,
    pub shape: usize,
}

impl Drag {
    pub(super) fn marquee(&self) -> Option<(P, P)> {
        (matches!(self.kind, Kind::Marquee { .. }) && self.moved)
            .then_some((self.start, self.current))
    }

    pub(super) fn is_pan(&self) -> bool {
        matches!(self.kind, Kind::Pan { .. })
    }
}

impl EditorState {
    /// The open contour the pen works on, if it still exists.
    pub fn open_pen_path<'a>(&self, doc: &'a Document) -> Option<(usize, &'a RPath)> {
        let pen = self.pen_path?;
        let tab = self.current()?;
        if (tab.rune_id, tab.layer_id) != (pen.rune_id, pen.layer_id) {
            return None;
        }
        match doc
            .layer(pen.rune_id, pen.layer_id)?
            .shapes
            .get(pen.shape)?
        {
            Shape::Path { path } if !path.closed && !path.nodes.is_empty() => {
                Some((pen.shape, path))
            }
            _ => None,
        }
    }

    pub fn select(&mut self, selection: Vec<(usize, usize)>) {
        if let Some(tab) = self.current_mut() {
            tab.selection = selection;
            tab.anchor = None;
            tab.guide = None;
        }
    }
}

struct Pointer {
    screen: Pos2,
    font: P,
    modifiers: Modifiers,
}

/// Everything a press needs to know about what lies under the pointer.
struct Scene<'a> {
    font: &'a Font,
    layer: &'a Layer,
    tab: &'a ViewTab,
    view: &'a ViewTransform,
    /// Master whose outlines the layer shows.
    master: usize,
    show_nodes: bool,
    show_metrics: bool,
}

impl Scene<'_> {
    fn units(&self, pixels: f64) -> f64 {
        pixels / f64::from(self.view.scale.max(0.001))
    }

    fn node(&self, pos: P) -> Option<(usize, usize)> {
        hit_node(self.layer, self.view, pos)
    }

    fn component(&self, pos: P) -> Option<usize> {
        let components = self
            .layer
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, shape)| matches!(shape, Shape::Component { .. }));
        components
            .map(|(index, _)| index)
            .filter(|index| {
                let paths = self.font.component_paths(self.layer, *index, self.master);
                paths.unwrap_or_default().iter().any(|path| {
                    let outline = crate::render::flatten_path(path, self.font.units_per_em);
                    crate::render::point_in_polygon(pos, &outline)
                })
            })
            .last()
    }

    /// Box around selected nodes and components.
    fn selection_box(&self, selection: &[(usize, usize)]) -> Option<(P, P)> {
        selection_box(self.font, self.layer, self.master, selection)
    }
}

/// Corners and sides of a box that can be dragged to scale it.
pub(super) fn box_grips((min, max): (P, P)) -> Vec<P> {
    let middle = min.lerp(max, 0.5);
    let flat = (max.x - min.x < 1e-6, max.y - min.y < 1e-6);
    let xs = if flat.0 {
        vec![middle.x]
    } else {
        vec![min.x, middle.x, max.x]
    };
    let ys = if flat.1 {
        vec![middle.y]
    } else {
        vec![min.y, middle.y, max.y]
    };
    let mut grips = Vec::new();
    for y in ys {
        for x in &xs {
            let grip = P::new(*x, y);
            if grip != middle {
                grips.push(grip);
            }
        }
    }
    grips
}

pub(super) fn handle_input(app: &mut RunesApp, ui: &mut Ui, response: &egui::Response, rect: Rect) {
    if app.editor.tool != Tool::Pen {
        app.editor.pen_path = None;
    }
    if !matches!(app.modal, Modal::None) {
        return;
    }
    keyboard(app, ui);
    navigate(app, ui, response, rect);

    let Some(tab) = app.editor.current().map(ViewTab::from_tab) else {
        return;
    };
    let view = build_view(rect, &tab);
    let Some(screen) = ui.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    let pointer = Pointer {
        screen,
        font: view.to_font(screen),
        modifiers: ui.input(|input| input.modifiers),
    };

    if app.editor.drag.is_none() {
        app.editor.readout = None;
        if !response.contains_pointer() {
            return;
        }
        let space =
            !ui.ctx().wants_keyboard_input() && ui.input(|input| input.key_down(Key::Space));
        let pressed = |button| ui.input(|input| input.pointer.button_pressed(button));
        if pressed(PointerButton::Secondary) {
            select_for_menu(app, &tab, &view, pointer.font);
            return;
        }
        let started = if pressed(PointerButton::Middle) {
            Some((pan(&tab), PointerButton::Middle, false))
        } else if pressed(PointerButton::Primary) {
            if space {
                Some((pan(&tab), PointerButton::Primary, false))
            } else {
                press(app, &tab, &view, &pointer, rect)
                    .map(|(kind, recorded)| (kind, PointerButton::Primary, recorded))
            }
        } else {
            None
        };
        let Some((kind, button, recorded)) = started else {
            return;
        };
        let base = app
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .cloned();
        app.editor.drag = Some(Drag {
            kind,
            button,
            start: pointer.font,
            start_screen: screen,
            current: pointer.font,
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            base,
            moved: false,
            recorded,
        });
    }

    let Some(mut drag) = app.editor.drag.take() else {
        return;
    };
    if (drag.rune_id, drag.layer_id) != (tab.rune_id, tab.layer_id) {
        app.editor.pencil = None;
        return;
    }
    drag.moved |= screen.distance(drag.start_screen) > CLICK_SLOP;
    drag.current = pointer.font;
    if drag.moved {
        app.editor.readout = update(app, &mut drag, &view, &pointer);
    }
    // A release outside of the window is never reported; the button state is.
    if ui.input(|input| input.pointer.button_down(drag.button)) {
        ui.ctx().request_repaint();
        app.editor.drag = Some(drag);
    } else {
        // The release of the second click makes it a double click.
        let twice = response.double_clicked() && !drag.moved && app.editor.tool == Tool::Select;
        finish(app, drag, &view);
        app.editor.readout = None;
        if twice {
            double_click(app, &tab, &view, pointer.font);
        }
    }
}

fn pan(tab: &ViewTab) -> Kind {
    Kind::Pan { center: tab.center }
}

// ---------------------------------------------------------------------------
// Keyboard and navigation
// ---------------------------------------------------------------------------

fn keyboard(app: &mut RunesApp, ui: &mut Ui) {
    if ui.ctx().wants_keyboard_input() {
        return;
    }
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        escape(app);
    }
    if ui.input(|input| input.key_pressed(Key::Enter)) {
        app.editor.pen_path = None;
    }
    if app.editor.drag.is_some() {
        return;
    }
    let (direction, modifiers) = ui.input(|input| {
        let mut direction = P::ZERO;
        for event in &input.events {
            if let egui::Event::Key {
                key, pressed: true, ..
            } = event
            {
                let step = match key {
                    Key::ArrowLeft => P::new(-1.0, 0.0),
                    Key::ArrowRight => P::new(1.0, 0.0),
                    Key::ArrowUp => P::new(0.0, 1.0),
                    Key::ArrowDown => P::new(0.0, -1.0),
                    _ => P::ZERO,
                };
                direction = direction.add(step);
            }
        }
        (direction, input.modifiers)
    });
    if direction.is_zero() {
        return;
    }
    let step = if modifiers.command {
        100.0
    } else if modifiers.shift {
        10.0
    } else {
        1.0
    };
    nudge(app, direction.mul(step));
}

/// Takes back the running gesture, otherwise ends the contour of the pen,
/// otherwise clears the selection.
fn escape(app: &mut RunesApp) {
    if let Some(drag) = app.editor.drag.take() {
        app.editor.pencil = None;
        app.editor.readout = None;
        if drag.recorded {
            if let Some(doc) = app.doc.as_mut() {
                doc.cancel_gesture();
            }
        }
        if let (Some(tab), Kind::Pan { center } | Kind::Metric { center, .. }) =
            (app.editor.current_mut(), &drag.kind)
        {
            tab.center = *center;
        }
        app.repair_editor_tabs();
    } else if app.editor.pen_path.take().is_none() {
        app.editor.select(Vec::new());
        app.editor.measure = None;
    }
}

/// Moves what is selected. Holding the key down is one undo step.
fn nudge(app: &mut RunesApp, delta: P) {
    let Some(tab) = app.editor.current().map(ViewTab::from_tab) else {
        return;
    };
    let guide = tab.guide.filter(|_| app.editor.tool == Tool::Guides);
    if tab.selection.is_empty() && tab.anchor.is_none() && guide.is_none() {
        return;
    }
    if is_locked(app, &tab) {
        return;
    }
    let Some(doc) = app.doc.as_mut() else { return };
    doc.snapshot_coalesced("nudge");
    if let Some(layer) = doc.layer_mut(tab.rune_id, tab.layer_id) {
        if let Some(guide) = guide.and_then(|index| layer.guides.get_mut(index)) {
            if !guide.locked {
                guide.pos = guide.pos.add(delta);
            }
        } else if let Some(anchor) = tab.anchor.and_then(|index| layer.anchors.get_mut(index)) {
            anchor.pos = anchor.pos.add(delta);
        } else {
            layer.transform_selection(&tab.selection, Affine::translate(delta.x, delta.y));
        }
    }
    doc.refresh_dirty();
}

/// Wheel and trackpad: scrolling moves the drawing, Ctrl or a pinch zooms.
fn navigate(app: &mut RunesApp, ui: &mut Ui, response: &egui::Response, rect: Rect) {
    if !response.contains_pointer() {
        return;
    }
    let (scroll, zoom, hover) = ui.input(|input| {
        (
            input.smooth_scroll_delta,
            input.zoom_delta(),
            input.pointer.hover_pos(),
        )
    });
    if zoom != 1.0 {
        if let Some(hover) = hover {
            super::zoom_at(app, rect, hover, zoom);
        }
    } else if scroll != egui::Vec2::ZERO {
        super::pan_by(app, scroll);
    }
}

fn is_locked(app: &mut RunesApp, tab: &ViewTab) -> bool {
    let locked = app
        .doc
        .as_ref()
        .is_some_and(|doc| doc.is_locked(tab.rune_id, tab.layer_id));
    if locked {
        app.notify(t("This layer is locked."));
    }
    locked
}

// ---------------------------------------------------------------------------
// Hit testing
// ---------------------------------------------------------------------------

/// Whether a press at `pos` would take a node, handle or anchor: these lie
/// on top of the metric labels and win over them.
pub(super) fn grabs_point(
    layer: &Layer,
    view: &ViewTransform,
    pos: P,
    selection: &[(usize, usize)],
) -> bool {
    let reach = 9.0 / f64::from(view.scale.max(0.001));
    hit_handle(layer, view, pos, selection).is_some()
        || hit_node(layer, view, pos).is_some()
        || hit_anchor(layer, reach, pos).is_some()
}

fn hit_node(layer: &Layer, view: &ViewTransform, pos: P) -> Option<(usize, usize)> {
    let reach = NODE_REACH / f64::from(view.scale.max(0.001));
    let mut best: Option<((usize, usize), f64)> = None;
    for (shape_index, shape) in layer.shapes.iter().enumerate() {
        let Shape::Path { path } = shape else {
            continue;
        };
        for (node_index, node) in path.nodes.iter().enumerate() {
            let distance = node.pos.dist(pos);
            // On a tie the contour drawn last wins, like the outline does.
            let closer = |((shape, _), best): ((usize, usize), f64)| {
                distance < best || (distance == best && shape_index > shape)
            };
            if distance <= reach && best.is_none_or(closer) {
                best = Some(((shape_index, node_index), distance));
            }
        }
    }
    best.map(|(key, _)| key)
}

/// Handles are only visible on selected nodes, so only those react.
fn hit_handle(
    layer: &Layer,
    view: &ViewTransform,
    pos: P,
    selection: &[(usize, usize)],
) -> Option<(usize, usize, bool)> {
    let reach = NODE_REACH / f64::from(view.scale.max(0.001));
    let mut best: Option<((usize, usize, bool), f64)> = None;
    for &(shape, index) in selection {
        let Some(Shape::Path { path }) = layer.shapes.get(shape) else {
            continue;
        };
        let Some(node) = path.nodes.get(index) else {
            continue;
        };
        for (handle, outgoing) in [(node.hout, true), (node.hin, false)] {
            let distance = node.pos.add(handle).dist(pos);
            if !handle.is_zero()
                && distance <= reach
                && best.is_none_or(|(_, best)| distance < best)
            {
                best = Some(((shape, index, outgoing), distance));
            }
        }
    }
    best.map(|(key, _)| key)
}

fn hit_anchor(layer: &Layer, reach: f64, pos: P) -> Option<usize> {
    layer
        .anchors
        .iter()
        .enumerate()
        .map(|(index, anchor)| (index, anchor.pos.dist(pos)))
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

fn hit_guide(layer: &Layer, reach: f64, pos: P) -> Option<usize> {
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
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

fn hit_metric(scene: &Scene, pos: P, locks: [bool; 2]) -> Option<MetricEdge> {
    if !scene.show_metrics || pos.y.abs() > scene.units(10.0) {
        return None;
    }
    let reach = scene.units(9.0);
    if pos.x.abs() <= reach {
        return (!locks[1]).then_some(MetricEdge::Left);
    }
    if (pos.x - scene.layer.width).abs() <= reach {
        return (!locks[0]).then_some(MetricEdge::Right);
    }
    None
}

// ---------------------------------------------------------------------------
// Press
// ---------------------------------------------------------------------------

/// Decides what a press starts. The flag tells whether the press itself already
/// took an undo step that the gesture continues.
fn press(
    app: &mut RunesApp,
    tab: &ViewTab,
    view: &ViewTransform,
    pointer: &Pointer,
    rect: Rect,
) -> Option<(Kind, bool)> {
    let tool = app.editor.tool;
    match tool {
        Tool::Hand => return Some((pan(tab), false)),
        Tool::Zoom => {
            let factor = if pointer.modifiers.alt { 0.8 } else { 1.25 };
            super::zoom_at(app, rect, pointer.screen, factor);
            return None;
        }
        Tool::Measure => {
            app.editor.measure = None;
            return Some((Kind::Measure, false));
        }
        Tool::Select => return press_select(app, tab, view, pointer),
        _ => {}
    }
    if is_locked(app, tab) {
        return None;
    }
    let doc = app.doc.as_mut()?;
    let layer = doc.layer(tab.rune_id, tab.layer_id)?;
    if !layer.visible {
        return None;
    }
    let scene = Scene {
        font: &doc.font,
        layer,
        tab,
        view,
        master: layer.master,
        show_nodes: app.editor.show_nodes && layer.visible,
        show_metrics: app.editor.show_metrics,
    };
    let rounded = pointer.font.round_to(UNIT);
    match tool {
        Tool::Pen => named(app, DRAW_PATH, |app| press_pen(app, tab, view, pointer)),
        Tool::Pencil => {
            app.editor.pencil = Some(vec![pointer.font]);
            Some((Kind::Pencil, false))
        }
        Tool::Rectangle | Tool::Ellipse => Some((Kind::Shape(tool), false)),
        Tool::Pixel => {
            // Starting on a pixel clears, starting beside one sets; Alt
            // always clears.
            let size = doc.font.grid.spacing;
            let cell = crate::pixels::cell_at(pointer.font, size);
            let on = !pointer.modifiers.alt
                && crate::pixels::pixel_shape(scene.layer, cell, size).is_none();
            let kind = Kind::Pixel {
                on,
                last: pointer.font,
            };
            doc.snapshot_as(kind.step_name());
            let changed = doc
                .layer_mut(tab.rune_id, tab.layer_id)
                .is_some_and(|layer| crate::pixels::set_pixel(layer, cell, size, on));
            doc.refresh_dirty();
            if !changed {
                doc.discard_unchanged_snapshot();
            }
            app.editor.select(Vec::new());
            Some((kind, changed))
        }
        Tool::Rotate | Tool::Scale => {
            // Without a selection the tool works on the whole drawing.
            let selection = if scene.tab.selection.is_empty() {
                scene.layer.full_selection()
            } else {
                scene.tab.selection.clone()
            };
            let Some(area) = scene.selection_box(&selection) else {
                app.notify(t("There is nothing to transform."));
                return None;
            };
            let middle = area.0.lerp(area.1, 0.5);
            let kind = if tool == Tool::Rotate {
                Kind::Rotate {
                    origin: middle,
                    selection,
                }
            } else {
                let reach = scene.units(NODE_REACH);
                let grip = box_grips(area)
                    .into_iter()
                    .find(|grip| grip.dist(pointer.font) <= reach);
                Kind::Scale {
                    // A grip scales away from the opposite side.
                    origin: grip.map_or(middle, |grip| middle.mul(2.0).sub(grip)),
                    selection,
                    grip,
                }
            };
            Some((kind, false))
        }
        Tool::Anchor => {
            let existing = hit_anchor(scene.layer, scene.units(9.0), pointer.font);
            let created = existing.is_none();
            let index = match existing {
                Some(index) => index,
                None => doc.add_anchor(tab.rune_id, tab.layer_id, rounded)?,
            };
            app.editor.select(Vec::new());
            app.editor.current_mut()?.anchor = Some(index);
            Some((Kind::Anchor { index }, created))
        }
        Tool::Guides => {
            let existing = hit_guide(scene.layer, scene.units(5.0), pointer.font);
            let created = existing.is_none();
            let index = match existing {
                Some(index) => index,
                None => {
                    let guide = if pointer.modifiers.shift {
                        Guide::vertical(rounded.x)
                    } else {
                        Guide::horizontal(rounded.y)
                    };
                    doc.add_guide(tab.rune_id, tab.layer_id, guide)?
                }
            };
            let axis = doc
                .layer(tab.rune_id, tab.layer_id)?
                .guides
                .get(index)?
                .axis;
            app.editor.current_mut()?.guide = Some(index);
            Some((Kind::Guide { index, axis }, created))
        }
        Tool::Corner => {
            let Some(grabbed) = hit_node(scene.layer, view, pointer.font) else {
                app.notify(t("Drag from a corner node to round it."));
                return None;
            };
            // A selected node rounds every selected corner with it.
            let keys = if scene.tab.selection.contains(&grabbed) {
                scene.tab.selection.clone()
            } else {
                vec![grabbed]
            };
            let mut targets: Vec<(usize, Vec<usize>)> = Vec::new();
            for (shape, node) in keys {
                let Some(Shape::Path { path }) = scene.layer.shapes.get(shape) else {
                    continue;
                };
                let end = !path.closed && (node == 0 || node + 1 == path.nodes.len());
                let taken = |node: &Node| node.smooth || node.serif.is_some();
                if end || path.nodes.get(node).is_none_or(taken) {
                    continue;
                }
                match targets.iter_mut().find(|(index, _)| *index == shape) {
                    Some((_, nodes)) => nodes.push(node),
                    None => targets.push((shape, vec![node])),
                }
            }
            if targets.is_empty() {
                app.notify(t("Only corner nodes can be rounded."));
                return None;
            }
            // The rounded corners become new nodes, so the old keys go.
            app.editor.select(Vec::new());
            Some((Kind::Corner { targets }, false))
        }
        Tool::Serif => {
            let Some(clicked) = hit_node(scene.layer, view, pointer.font) else {
                app.notify(t("Click a node to attach the serif."));
                return None;
            };
            // A selected node takes every selected node with it.
            let keys = if scene.tab.selection.contains(&clicked) {
                scene.tab.selection.clone()
            } else {
                vec![clicked]
            };
            let hanging = scene
                .layer
                .serifs()
                .find(|(key, _)| *key == clicked)
                .map(|(_, serif)| serif.base.clone());
            let active = app.editor.active_serif(&doc.font);
            let (rune, layer) = (tab.rune_id, tab.layer_id);
            let mut problem = None;
            if pointer.modifiers.alt && hanging.is_some() {
                doc.mirror_serifs(rune, layer, &keys);
            } else if hanging.is_some() && (hanging == active || active.is_none()) {
                doc.detach_serifs(rune, layer, &keys);
            } else if let Some(base) = active {
                if doc.attach_serif(rune, layer, &keys, &base) == 0 {
                    problem = Some(t("A serif needs a node between two segments."));
                }
            } else {
                problem = Some(t("This font has no serif yet. Add one in the Inspector."));
            }
            app.editor.select(keys);
            if let Some(problem) = problem {
                app.notify(problem);
            }
            None
        }
        _ => None,
    }
}

fn press_select(
    app: &mut RunesApp,
    tab: &ViewTab,
    view: &ViewTransform,
    pointer: &Pointer,
) -> Option<(Kind, bool)> {
    let doc = app.doc.as_ref()?;
    let layer = doc.layer(tab.rune_id, tab.layer_id)?;
    let scene = Scene {
        font: &doc.font,
        layer,
        tab,
        view,
        master: layer.master,
        show_nodes: app.editor.show_nodes && layer.visible,
        show_metrics: app.editor.show_metrics,
    };
    let pos = pointer.font;
    let additive = pointer.modifiers.shift || pointer.modifiers.command;
    let master = scene.font.master_at(scene.master);

    if scene.show_nodes {
        if let Some((shape, node, outgoing)) = hit_handle(layer, view, pos, &tab.selection) {
            let kind = Kind::Handle {
                shape,
                node,
                outgoing,
            };
            return (!is_locked(app, tab)).then_some((kind, false));
        }
        if let Some(key) = scene.node(pos) {
            let Shape::Path { path } = layer.shapes.get(key.0)? else {
                return None;
            };
            let grabbed = path.nodes.get(key.1).map(|node| node.pos);
            select_keys(app, tab, &[key], additive);
            return Some((Kind::Move { grabbed }, false));
        }
        if let Some(index) = hit_anchor(layer, scene.units(9.0), pos) {
            app.editor.select(Vec::new());
            app.editor.current_mut()?.anchor = Some(index);
            return (!is_locked(app, tab)).then_some((Kind::Anchor { index }, false));
        }
    }

    // A metric label lies beside the outline and under its nodes: a node,
    // handle or anchor on top of it is what the click is meant for.
    let vertical = scene
        .show_metrics
        .then(|| vertical_metric_handles(view, master, layer.width))
        .into_iter()
        .flatten()
        .find(|(_, rect)| rect.contains(pointer.screen));
    if let Some((metric, _)) = vertical {
        let value = metric.value(master);
        return Some((Kind::VerticalMetric { metric, value }, false));
    }

    let locks = metric_key_locks(scene.font, tab.rune_id);
    if let Some(edge) = hit_metric(&scene, pos, locks) {
        let value = match edge {
            MetricEdge::Left => scene
                .font
                .metric_value(layer, scene.master, MetricField::Lsb),
            MetricEdge::Right => layer.width,
        };
        let center = tab.center;
        return (!is_locked(app, tab)).then_some((
            Kind::Metric {
                edge,
                value,
                center,
            },
            false,
        ));
    }

    // What cannot be seen cannot be meant.
    let outline = closest_on_outline(layer, pos, scene.units(OUTLINE_REACH));
    if let Some(hit) = outline.filter(|_| layer.visible) {
        let (from, to) = ((hit.shape, hit.from), (hit.shape, hit.to));
        if pointer.modifiers.alt {
            // Pulls the line into a curve or straightens the curve.
            if is_locked(app, tab) {
                return None;
            }
            let doc = app.doc.as_mut()?;
            let name = StepName::new("Convert Segment");
            let changed = doc.edit_layer_as(name, tab.rune_id, tab.layer_id, |layer| {
                if let Some(Shape::Path { path }) = layer.shapes.get_mut(hit.shape) {
                    if !path.line_to_curve(hit.from, hit.to) {
                        path.curve_to_line(hit.from, hit.to);
                    }
                }
            });
            app.editor.select(vec![from, to]);
            return changed.then_some((
                Kind::Marquee {
                    kept: vec![from, to],
                },
                false,
            ));
        }
        select_keys(app, tab, &[from, to], additive);
        return Some((Kind::Move { grabbed: None }, false));
    }
    if let Some(shape) = scene.component(pos).filter(|_| layer.visible) {
        select_keys(app, tab, &[(shape, 0)], additive);
        return Some((Kind::Move { grabbed: None }, false));
    }

    let kept = if additive {
        tab.selection.clone()
    } else {
        Vec::new()
    };
    app.editor.select(kept.clone());
    Some((Kind::Marquee { kept }, false))
}

/// A secondary click selects the node, segment or component under the pointer
/// unless it already belongs to the selection, so the context menu acts on
/// what was clicked. Empty space keeps the selection.
fn select_for_menu(app: &mut RunesApp, tab: &ViewTab, view: &ViewTransform, pos: P) {
    let Some(layer) = app
        .doc
        .as_ref()
        .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
    else {
        return;
    };
    if !layer.visible {
        return;
    }
    let doc = app.doc.as_ref().expect("checked above");
    let scene = Scene {
        font: &doc.font,
        layer,
        tab,
        view,
        master: layer.master,
        show_nodes: app.editor.show_nodes,
        show_metrics: app.editor.show_metrics,
    };
    let keys = scene
        .show_nodes
        .then(|| scene.node(pos))
        .flatten()
        .map(|key| vec![key])
        .or_else(|| {
            closest_on_outline(layer, pos, scene.units(OUTLINE_REACH))
                .map(|hit| vec![(hit.shape, hit.from), (hit.shape, hit.to)])
        })
        .or_else(|| scene.component(pos).map(|shape| vec![(shape, 0)]));
    if let Some(keys) = keys {
        select_keys(app, tab, &keys, false);
    }
}

/// Plain clicks select what was clicked and keep a selection it belongs to, so
/// the whole selection can be dragged. Additive clicks toggle.
fn select_keys(app: &mut RunesApp, tab: &ViewTab, keys: &[(usize, usize)], additive: bool) {
    let selected = keys.iter().all(|key| tab.selection.contains(key));
    let mut selection = tab.selection.clone();
    match (additive, selected) {
        (true, true) => selection.retain(|key| !keys.contains(key)),
        (true, false) => {
            for key in keys {
                if !selection.contains(key) {
                    selection.push(*key);
                }
            }
        }
        (false, true) => {}
        (false, false) => selection = keys.to_vec(),
    }
    app.editor.select(selection);
}

fn double_click(app: &mut RunesApp, tab: &ViewTab, view: &ViewTransform, pos: P) {
    let Some(doc) = app.doc.as_ref() else { return };
    let Some(layer) = doc.layer(tab.rune_id, tab.layer_id) else {
        return;
    };
    let scene = Scene {
        font: &doc.font,
        layer,
        tab,
        view,
        master: layer.master,
        show_nodes: app.editor.show_nodes && layer.visible,
        show_metrics: app.editor.show_metrics,
    };
    if let Some((shape, node)) = scene.node(pos).filter(|_| scene.show_nodes) {
        if is_locked(app, tab) {
            return;
        }
        if let Some(doc) = app.doc.as_mut() {
            doc.edit_layer_as(
                StepName::new("Node Type"),
                tab.rune_id,
                tab.layer_id,
                |layer| {
                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(shape) {
                        path.toggle_smooth(node);
                    }
                },
            );
        }
        app.editor.select(vec![(shape, node)]);
    } else if let Some(hit) = closest_on_outline(layer, pos, scene.units(OUTLINE_REACH)) {
        let nodes = match &layer.shapes[hit.shape] {
            Shape::Path { path } => path.nodes.len(),
            Shape::Component { .. } => 0,
        };
        let all = (0..nodes).map(|node| (hit.shape, node)).collect();
        app.editor.select(all);
    } else if let Some(Shape::Component { component }) = scene
        .component(pos)
        .and_then(|shape| layer.shapes.get(shape))
    {
        if let Some(base) = doc.font.rune_by_name(&component.base).map(|rune| rune.id) {
            app.open_in_editor(base);
        }
    }
}

// ---------------------------------------------------------------------------
// Pen
// ---------------------------------------------------------------------------

fn press_pen(
    app: &mut RunesApp,
    tab: &ViewTab,
    view: &ViewTransform,
    pointer: &Pointer,
) -> Option<(Kind, bool)> {
    let doc = app.doc.as_ref()?;
    let layer = doc.layer(tab.rune_id, tab.layer_id)?;
    let active = app.editor.open_pen_path(doc).map(|(shape, path)| {
        (
            shape,
            path.nodes.len(),
            path.nodes[path.nodes.len() - 1].pos,
        )
    });
    let hit = hit_node(layer, view, pointer.font);
    let reach = OUTLINE_REACH / f64::from(view.scale.max(0.001));
    let outline = closest_on_outline(layer, pointer.font, reach);
    let open_end = |shape: usize, node: usize| match layer.shapes.get(shape) {
        Some(Shape::Path { path }) => (!path.closed && (node == 0 || node + 1 == path.nodes.len()))
            .then_some(path.nodes.len()),
        _ => None,
    };
    let pen = |shape| {
        Some(PenPath {
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            shape,
        })
    };
    let drag = |shape, node, closing| Kind::Pen {
        shape,
        node,
        closing,
    };

    match (active, hit) {
        // The first node closes the contour.
        (Some((shape, count, _)), Some((hit_shape, 0))) if shape == hit_shape && count > 1 => {
            let changed = edit_path(app, tab, shape, |path| path.closed = true);
            app.editor.pen_path = None;
            app.editor.select(vec![(shape, 0)]);
            Some((drag(shape, 0, true), changed))
        }
        // The last node loses its handle, so the next segment starts straight.
        (Some((shape, count, _)), Some((hit_shape, node)))
            if shape == hit_shape && node + 1 == count =>
        {
            let changed = edit_path(app, tab, shape, |path| {
                path.nodes[node].hout = P::ZERO;
                path.nodes[node].smooth = false;
            });
            Some((drag(shape, node, false), changed))
        }
        // The end of another open contour joins both.
        (Some((shape, count, _)), Some((other, node)))
            if shape != other && open_end(other, node).is_some() =>
        {
            let target = if other < shape { shape - 1 } else { shape };
            let changed = app
                .doc
                .as_mut()?
                .edit_layer(tab.rune_id, tab.layer_id, |layer| {
                    let Shape::Path { path: mut joined } = layer.shapes.remove(other) else {
                        return;
                    };
                    if node != 0 {
                        joined.reverse();
                    }
                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(target) {
                        path.nodes.append(&mut joined.nodes);
                    }
                });
            app.editor.pen_path = None;
            app.editor.select(vec![(target, count)]);
            changed.then_some((
                Kind::Marquee {
                    kept: vec![(target, count)],
                },
                false,
            ))
        }
        // An open contour is continued at its end.
        (None, Some((shape, node))) if open_end(shape, node).is_some() => {
            let count = open_end(shape, node)?;
            let changed = node == 0 && count > 1 && edit_path(app, tab, shape, RPath::reverse);
            app.editor.pen_path = pen(shape);
            app.editor.select(vec![(shape, count - 1)]);
            Some((drag(shape, count - 1, false), changed))
        }
        // Any other node only gets new handles.
        (None, Some((shape, node))) => {
            app.editor.select(vec![(shape, node)]);
            Some((drag(shape, node, false), false))
        }
        (None, None) if outline.is_some() => {
            let hit = outline?;
            let mut inserted = None;
            let changed = edit_path(app, tab, hit.shape, |path| {
                inserted = path.split_segment(hit.from, hit.t);
                if let Some(node) = inserted.and_then(|index| path.nodes.get_mut(index)) {
                    round_node(node, UNIT);
                }
            });
            let node = (hit.shape, inserted?);
            app.editor.select(vec![node]);
            let layer = app.doc.as_ref()?.layer(tab.rune_id, tab.layer_id)?;
            let Some(Shape::Path { path }) = layer.shapes.get(hit.shape) else {
                return None;
            };
            let grabbed = path.nodes.get(node.1).map(|node| node.pos);
            Some((Kind::Move { grabbed }, changed))
        }
        _ => {
            let mut pos = pointer.font;
            if let (Some((_, _, last)), true) = (active, pointer.modifiers.shift) {
                pos = last.add(constrain(pos.sub(last)));
            }
            let pos = pos.round_to(UNIT);
            let node = Node::corner(pos.x, pos.y);
            let (shape, index, changed) = match active {
                Some((shape, count, _)) => (
                    shape,
                    count,
                    edit_path(app, tab, shape, |path| path.nodes.push(node)),
                ),
                None => {
                    let path = RPath::new(vec![node], false);
                    let shape = app
                        .doc
                        .as_mut()?
                        .add_path(tab.rune_id, tab.layer_id, path)?;
                    app.editor.pen_path = pen(shape);
                    (shape, 0, true)
                }
            };
            app.editor.select(vec![(shape, index)]);
            Some((drag(shape, index, false), changed))
        }
    }
}

fn edit_path(
    app: &mut RunesApp,
    tab: &ViewTab,
    shape: usize,
    change: impl FnOnce(&mut RPath),
) -> bool {
    app.doc.as_mut().is_some_and(|doc| {
        doc.edit_layer(tab.rune_id, tab.layer_id, |layer| {
            if let Some(Shape::Path { path }) = layer.shapes.get_mut(shape) {
                change(path);
            }
        })
    })
}

/// Turns a vector to the nearest multiple of 45 degrees.
fn constrain(vector: P) -> P {
    let step = std::f64::consts::FRAC_PI_4;
    let angle = (vector.angle() / step).round() * step;
    let direction = P::new(angle.cos(), angle.sin());
    let along = direction.mul(vector.dot(direction));
    // Keep horizontal and vertical lines exactly on their coordinate.
    P::new(
        if direction.x.abs() < 1e-9 {
            0.0
        } else {
            along.x
        },
        if direction.y.abs() < 1e-9 {
            0.0
        } else {
            along.y
        },
    )
}

// ---------------------------------------------------------------------------
// Running gesture
// ---------------------------------------------------------------------------

/// Handles of the other selected nodes while one handle is dragged from
/// `before` to `after`. Each other node follows with the handle that points
/// most nearly the same way as the dragged one, whichever side it is on: on
/// an O the outgoing handle of the opposite node points the other way, and
/// turning it along would swing its tip against the dragged one. The chosen
/// handle is scaled by the same factor and turned so that its tip moves the
/// same way. Nodes without handles keep it that way; a handle pulled out of
/// its node has no length to compare, so the others stay.
fn follower_handles(
    base: &Layer,
    selection: &[(usize, usize)],
    grabbed: (usize, usize),
    before: P,
    after: P,
) -> Vec<(usize, usize, bool, P)> {
    let length = before.len();
    if length < 1e-9 {
        return Vec::new();
    }
    let factor = after.len() / length;
    let turn = after.angle() - before.angle();
    let alignment = |handle: P| before.dot(handle) / (length * handle.len());
    let mut followers = Vec::new();
    for &(shape, node) in selection {
        if (shape, node) == grabbed {
            continue;
        }
        let Some(Shape::Path { path }) = base.shapes.get(shape) else {
            continue;
        };
        let Some(other) = path.nodes.get(node) else {
            continue;
        };
        let best = [(true, other.hout), (false, other.hin)]
            .into_iter()
            .filter(|(_, handle)| !handle.is_zero())
            .max_by(|a, b| alignment(a.1).total_cmp(&alignment(b.1)));
        let Some((outgoing, handle)) = best else {
            continue;
        };
        // A handle pointing against the dragged one turns the other way
        // round, so its tip still moves in the same direction.
        let turn = if alignment(handle) < 0.0 { -turn } else { turn };
        followers.push((
            shape,
            node,
            outgoing,
            handle.rotate(turn).mul(factor).round_to(UNIT),
        ));
    }
    followers
}

/// Writes the changed layer into the document, with one undo step per gesture.
fn apply(app: &mut RunesApp, drag: &mut Drag, change: impl FnOnce(&mut Layer)) {
    let (Some(doc), Some(mut layer)) = (app.doc.as_mut(), drag.base.clone()) else {
        return;
    };
    change(&mut layer);
    if doc.layer(drag.rune_id, drag.layer_id) == Some(&layer) {
        return;
    }
    if !drag.recorded {
        doc.snapshot_as(drag.kind.step_name());
        drag.recorded = true;
    }
    if let Some(target) = doc.layer_mut(drag.rune_id, drag.layer_id) {
        *target = layer;
    }
    doc.refresh_dirty();
}

fn update(
    app: &mut RunesApp,
    drag: &mut Drag,
    view: &ViewTransform,
    pointer: &Pointer,
) -> Option<Readout> {
    let pos = pointer.font;
    let modifiers = pointer.modifiers;
    let readout = |text: String| {
        Some(Readout {
            text,
            x: None,
            y: None,
        })
    };
    let everything = app
        .editor
        .current()
        .is_some_and(|tab| tab.selection.is_empty());
    match drag.kind.clone() {
        Kind::Pan { center } => {
            let tab = app.editor.current_mut()?;
            let moved = (pointer.screen - drag.start_screen) / tab.zoom.max(0.001);
            tab.center = P::new(center.x - f64::from(moved.x), center.y + f64::from(moved.y));
            None
        }
        Kind::Pixel { on, last } => {
            let doc = app.doc.as_mut()?;
            let size = doc.font.grid.spacing;
            if !drag.recorded {
                doc.snapshot_as(drag.kind.step_name());
                drag.recorded = true;
            }
            if let Some(layer) = doc.layer_mut(drag.rune_id, drag.layer_id) {
                for cell in crate::pixels::cells_between(last, pos, size) {
                    crate::pixels::set_pixel(layer, cell, size, on);
                }
            }
            doc.refresh_dirty();
            drag.kind = Kind::Pixel { on, last: pos };
            None
        }
        Kind::Marquee { kept } => {
            let doc = app.doc.as_ref()?;
            let layer = doc.layer(drag.rune_id, drag.layer_id)?;
            let (min, max) = bounds([drag.start, pos].into_iter())?;
            let inside = |point: P| {
                point.x >= min.x && point.x <= max.x && point.y >= min.y && point.y <= max.y
            };
            let mut selection = kept;
            for key in layer.full_selection() {
                let enclosed = match layer.shapes.get(key.0)? {
                    Shape::Path { path } => inside(path.nodes[key.1].pos),
                    Shape::Component { .. } => {
                        selection_box(&doc.font, layer, layer.master, &[key])
                            .is_some_and(|(low, high)| inside(low) && inside(high))
                    }
                };
                if enclosed && !selection.contains(&key) {
                    selection.push(key);
                }
            }
            app.editor.select(selection);
            None
        }
        Kind::Move { grabbed } => {
            let tab = app.editor.current().map(ViewTab::from_tab)?;
            if !drag.recorded && is_locked(app, &tab) {
                return None;
            }
            let mut delta = pos.sub(drag.start);
            if modifiers.shift {
                delta = constrain(delta);
            }
            let mut shown = Readout::default();
            match grabbed {
                Some(node) => {
                    let mut target = node.add(delta).round_to(UNIT);
                    if app.editor.snap && !modifiers.ctrl && !modifiers.shift {
                        let reach = SNAP_REACH / f64::from(view.scale.max(0.001));
                        let doc = app.doc.as_ref()?;
                        let master = doc.font.master_at(drag.base.as_ref()?.master);
                        let lines = SnapLines::new(drag.base.as_ref()?, master, &tab.selection);
                        target = lines.snap(target, reach, &mut shown);
                    }
                    delta = target.sub(node);
                }
                None => delta = delta.round_to(UNIT),
            }
            apply(app, drag, |layer| {
                layer.transform_selection(&tab.selection, Affine::translate(delta.x, delta.y));
            });
            shown.text = format!("{:+.0}, {:+.0}", delta.x, delta.y);
            Some(shown)
        }
        Kind::Handle {
            shape,
            node,
            outgoing,
        } => {
            let Some(Shape::Path { path }) = drag.base.as_ref()?.shapes.get(shape) else {
                return None;
            };
            let grabbed = path.nodes.get(node)?;
            let origin = grabbed.pos;
            let before = if outgoing { grabbed.hout } else { grabbed.hin };
            let mut handle = pos.round_to(UNIT).sub(origin);
            if modifiers.shift {
                handle = constrain(handle).round_to(UNIT);
            }
            // Ctrl scales the handle on the other side of the node by the
            // same factor, on every selected node.
            let mode = if modifiers.command {
                HandleMode::Proportional
            } else if modifiers.alt {
                HandleMode::Free
            } else {
                HandleMode::Keep
            };
            // The other selected nodes follow evenly: their handle pointing
            // the same way grows by the same factor and turns alike, so the
            // sides of an O or a zero stay alike.
            let others = match (app.editor.current(), drag.base.as_ref()) {
                (Some(tab), Some(base)) => {
                    follower_handles(base, &tab.selection, (shape, node), before, handle)
                }
                _ => Vec::new(),
            };
            apply(app, drag, |layer| {
                if let Some(Shape::Path { path }) = layer.shapes.get_mut(shape) {
                    path.set_handle(node, outgoing, handle, mode);
                }
                for (other_shape, other_node, other_outgoing, other_handle) in others {
                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(other_shape) {
                        path.set_handle(other_node, other_outgoing, other_handle, mode);
                    }
                }
            });
            readout(format!(
                "{:.0} · {:.1}°",
                handle.len(),
                handle.angle().to_degrees()
            ))
        }
        Kind::Pen {
            shape,
            node,
            closing,
        } => {
            let Some(Shape::Path { path }) = drag.base.as_ref()?.shapes.get(shape) else {
                return None;
            };
            let origin = path.nodes.get(node)?.pos;
            let mut handle = pos.round_to(UNIT).sub(origin);
            if modifiers.shift {
                handle = constrain(handle).round_to(UNIT);
            }
            apply(app, drag, |layer| {
                let Some(Shape::Path { path }) = layer.shapes.get_mut(shape) else {
                    return;
                };
                if closing {
                    // Only the end of the contour is new. Its start keeps the
                    // handle it was drawn with, turned into the same line.
                    path.nodes[node].smooth = !modifiers.alt && !path.nodes[node].hout.is_zero();
                    path.set_handle(node, false, handle.mul(-1.0), HandleMode::Keep);
                } else if modifiers.alt {
                    path.set_handle(node, true, handle, HandleMode::Free);
                } else {
                    path.set_handle(node, true, handle, HandleMode::Symmetric);
                }
            });
            readout(format!(
                "{:.0} · {:.1}°",
                handle.len(),
                handle.angle().to_degrees()
            ))
        }
        Kind::Pencil => {
            let points = app.editor.pencil.as_mut()?;
            let gap = 1.5 / f64::from(view.scale.max(0.001));
            if points.last().is_none_or(|last| last.dist(pos) >= gap) {
                points.push(pos);
            }
            None
        }
        Kind::Shape(tool) => {
            let (min, max) = primitive_box(drag.start, pos, modifiers);
            let (width, height) = (max.x - min.x, max.y - min.y);
            apply(app, drag, |layer| {
                if width > 0.0 && height > 0.0 {
                    layer.shapes.push(Shape::Path {
                        path: primitive(tool, min, max),
                    });
                }
            });
            readout(format!("{width:.0} × {height:.0}"))
        }
        Kind::Rotate { origin, selection } => {
            let mut angle = pos.sub(origin).angle() - drag.start.sub(origin).angle();
            if modifiers.shift {
                let step = std::f64::consts::PI / 12.0;
                angle = (angle / step).round() * step;
            }
            apply(app, drag, |layer| {
                let turn = around(origin, rotation(angle));
                layer.transform_selection(&selection, turn);
                if everything {
                    layer.transform_anchors(turn);
                }
            });
            let degrees = (angle.to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
            readout(format!("{degrees:.1}°"))
        }
        Kind::Scale {
            origin,
            selection,
            grip,
        } => {
            let (x, y) = match grip {
                Some(grip) => {
                    let span = grip.sub(origin);
                    let ratio =
                        |now: f64, span: f64| if span.abs() < 1e-6 { 1.0 } else { now / span };
                    let now = span.add(pos.sub(drag.start));
                    let (x, y) = (ratio(now.x, span.x), ratio(now.y, span.y));
                    match (modifiers.shift, span.x.abs() < 1e-6, span.y.abs() < 1e-6) {
                        (false, ..) => (x, y),
                        (true, false, true) => (x, x),
                        (true, true, false) => (y, y),
                        (true, ..) => {
                            let factor = if (x - 1.0).abs() > (y - 1.0).abs() {
                                x
                            } else {
                                y
                            };
                            (factor, factor)
                        }
                    }
                }
                None => {
                    let reach = drag.start.dist(origin).max(1.0);
                    let factor = (pos.dist(origin) / reach).clamp(0.01, 100.0);
                    (factor, factor)
                }
            };
            // A factor of zero would collapse the drawing for good.
            let usable = |factor: f64| if factor.abs() < 0.01 { 0.01 } else { factor };
            let (x, y) = (usable(x), usable(y));
            apply(app, drag, |layer| {
                let scale = around(origin, Affine::scale(x, y));
                layer.transform_selection(&selection, scale);
                if everything {
                    layer.transform_anchors(scale);
                }
            });
            readout(if (x - y).abs() < 1e-9 {
                format!("{:.1} %", x * 100.0)
            } else {
                format!("{:.1} % × {:.1} %", x * 100.0, y * 100.0)
            })
        }
        Kind::Corner { targets } => {
            let radius = pos.dist(drag.start).round();
            apply(app, drag, |layer| {
                for (shape, nodes) in &targets {
                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(*shape) {
                        *path = crate::filters::round_corners(path, radius, nodes);
                    }
                }
            });
            readout(format!("r {radius:.0}"))
        }
        Kind::Measure => {
            let end = if modifiers.shift {
                drag.start.add(constrain(pos.sub(drag.start)))
            } else {
                pos
            };
            app.editor.measure = Some((drag.start, end));
            None
        }
        Kind::Anchor { index } => {
            let mut shown = Readout::default();
            let mut target = drag.base.as_ref()?.anchors.get(index)?.pos;
            target = target.add(pos.sub(drag.start)).round_to(UNIT);
            if app.editor.snap && !modifiers.ctrl {
                let reach = SNAP_REACH / f64::from(view.scale.max(0.001));
                let base = drag.base.as_ref()?;
                let master = app.doc.as_ref()?.font.master_at(base.master);
                target = SnapLines::new(base, master, &[]).snap(target, reach, &mut shown);
            }
            apply(app, drag, |layer| layer.anchors[index].pos = target);
            shown.text = format!("{:.0}, {:.0}", target.x, target.y);
            Some(shown)
        }
        Kind::Guide { index, axis } => {
            let target = pos.round_to(UNIT);
            apply(app, drag, |layer| {
                let guide = &mut layer.guides[index];
                if !guide.locked {
                    guide.pos = if axis == GuideAxis::Horizontal {
                        P::new(0.0, target.y)
                    } else {
                        P::new(target.x, 0.0)
                    };
                }
            });
            None
        }
        Kind::Metric {
            edge,
            value,
            center,
        } => {
            // The view follows the left edge, so only pixels are reliable.
            let zoom = f64::from(view.scale.max(0.001));
            let moved = f64::from(pointer.screen.x - drag.start_screen.x) / zoom;
            let doc = app.doc.as_mut()?;
            let (field, target) = match edge {
                MetricEdge::Right => (MetricField::Width, (value + moved).round().max(0.0)),
                // Pulling the edge away from the drawing widens the space.
                MetricEdge::Left => (MetricField::Lsb, (value - moved).round()),
            };
            drag.recorded |= doc.set_metric(drag.rune_id, drag.layer_id, field, target);
            if edge == MetricEdge::Left {
                let tab = app.editor.current_mut()?;
                tab.center = P::new(center.x + target - value, center.y);
            }
            readout(format!("{target:.0}"))
        }
        Kind::VerticalMetric { metric, value } => {
            let master = drag.base.as_ref()?.master;
            let target = (value + pos.y - drag.start.y).round();
            let doc = app.doc.as_mut()?;
            if metric.value(doc.font.master_at(master)) != target {
                if !drag.recorded {
                    doc.snapshot_as(drag.kind.step_name());
                    drag.recorded = true;
                }
                doc.set_vertical_metric(master, metric, target);
                doc.refresh_dirty();
            }
            None
        }
    }
}

fn finish(app: &mut RunesApp, drag: Drag, view: &ViewTransform) {
    match &drag.kind {
        Kind::Pencil => {
            let points = app.editor.pencil.take().unwrap_or_default();
            let pixel = 1.0 / f64::from(view.scale.max(0.001));
            if let Some(mut path) = fit_stroke(&points, 2.0 * pixel, 8.0 * pixel) {
                for node in &mut path.nodes {
                    round_node(node, UNIT);
                }
                let count = path.nodes.len();
                let shape = named(app, DRAW_PATH, |app| {
                    app.doc
                        .as_mut()?
                        .add_path(drag.rune_id, drag.layer_id, path)
                });
                if let Some(shape) = shape {
                    app.editor
                        .select((0..count).map(|node| (shape, node)).collect());
                }
            }
            return;
        }
        Kind::Shape(_) if drag.recorded => {
            let shapes = drag.base.as_ref().map_or(0, |layer| layer.shapes.len());
            let drawn = app
                .doc
                .as_ref()
                .and_then(|doc| doc.layer(drag.rune_id, drag.layer_id))
                .filter(|layer| layer.shapes.len() > shapes)
                .map(|layer| layer.full_selection());
            if let Some(selection) = drawn {
                app.editor.tool = Tool::Select;
                app.editor.select(
                    selection
                        .into_iter()
                        .filter(|key| key.0 == shapes)
                        .collect(),
                );
            }
        }
        _ => {}
    }
    if drag.recorded {
        if let Some(doc) = app.doc.as_mut() {
            doc.discard_unchanged_snapshot();
        }
    }
}

// ---------------------------------------------------------------------------
// Snapping and primitives
// ---------------------------------------------------------------------------

/// Coordinates a dragged point likes to share.
struct SnapLines {
    x: Vec<f64>,
    y: Vec<f64>,
}

impl SnapLines {
    fn new(layer: &Layer, master: &Master, moving: &[(usize, usize)]) -> Self {
        let mut lines = Self {
            x: vec![0.0, layer.width],
            y: VerticalMetric::ALL
                .iter()
                .map(|metric| metric.value(master))
                .collect(),
        };
        lines.y.push(0.0);
        for guide in &layer.guides {
            if guide.axis == GuideAxis::Horizontal {
                lines.y.push(guide.pos.y);
            } else {
                lines.x.push(guide.pos.x);
            }
        }
        for (shape, node) in layer.full_selection() {
            if let Some(Shape::Path { path }) = layer.shapes.get(shape) {
                if !moving.contains(&(shape, node)) {
                    lines.x.push(path.nodes[node].pos.x);
                    lines.y.push(path.nodes[node].pos.y);
                }
            }
        }
        lines
    }

    fn snap(&self, point: P, reach: f64, shown: &mut Readout) -> P {
        let closest = |lines: &[f64], value: f64| {
            lines
                .iter()
                .copied()
                .filter(|line| (line - value).abs() <= reach)
                .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
        };
        shown.x = closest(&self.x, point.x);
        shown.y = closest(&self.y, point.y);
        P::new(shown.x.unwrap_or(point.x), shown.y.unwrap_or(point.y))
    }
}

fn primitive(tool: Tool, min: P, max: P) -> RPath {
    let (width, height) = (max.x - min.x, max.y - min.y);
    if tool == Tool::Rectangle {
        return RPath::rectangle(min.x, min.y, width, height);
    }
    let center = min.lerp(max, 0.5);
    let mut path = RPath::ellipse(center.x, center.y, width * 0.5, height * 0.5);
    for node in &mut path.nodes {
        round_node(node, UNIT);
    }
    // Outer contours run counter-clockwise, like the rectangle does.
    path.reverse_direction();
    path
}

/// Corners of the box a drag describes. Shift makes it a square, Alt draws from
/// the centre.
fn primitive_box(start: P, end: P, modifiers: Modifiers) -> (P, P) {
    let start = start.round_to(UNIT);
    let mut size = end.round_to(UNIT).sub(start);
    if modifiers.shift {
        let side = size.x.abs().max(size.y.abs());
        size = P::new(side.copysign(size.x), side.copysign(size.y));
    }
    let opposite = if modifiers.alt {
        start.sub(size)
    } else {
        start
    };
    let end = start.add(size);
    (
        P::new(opposite.x.min(end.x), opposite.y.min(end.y)),
        P::new(opposite.x.max(end.x), opposite.y.max(end.y)),
    )
}

/// The text behind a measured line.
pub(super) fn measure_text(a: P, b: P) -> String {
    let line = b.sub(a);
    tr!(
        "{} units · {}° · Δ {}, {}",
        format!("{:.0}", line.len()),
        format!("{:.1}", line.angle().to_degrees()),
        format!("{:.0}", line.x),
        format!("{:.0}", line.y)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer_with_square() -> Layer {
        let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
        layer.shapes.push(Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
        });
        layer
    }

    #[test]
    fn primitives_follow_the_drag_and_its_modifiers() {
        let plain = Modifiers::default();
        let (min, max) = primitive_box(P::new(200.2, 300.0), P::new(100.0, 150.4), plain);
        assert_eq!((min, max), (P::new(100.0, 150.0), P::new(200.0, 300.0)));
        let (min, max) = primitive_box(P::ZERO, P::new(200.0, -80.0), Modifiers::SHIFT);
        assert_eq!((min, max), (P::new(0.0, -200.0), P::new(200.0, 0.0)));
        let (min, max) = primitive_box(P::new(100.0, 100.0), P::new(150.0, 120.0), Modifiers::ALT);
        assert_eq!((min, max), (P::new(50.0, 80.0), P::new(150.0, 120.0)));
        let ellipse = primitive(Tool::Ellipse, P::ZERO, P::new(100.0, 50.0));
        assert_eq!(ellipse.bbox(), Some((P::ZERO, P::new(100.0, 50.0))));
        assert_eq!(
            ellipse.nodes[0].hin,
            P::new(28.0, 0.0),
            "handles are on the grid"
        );
        assert!(ellipse.signed_area() > 0.0);
    }

    #[test]
    fn hit_testing_finds_node_and_handles() {
        let mut layer = layer_with_square();
        let view = ViewTransform::new(Pos2::new(0.0, 200.0), 1.0);
        assert_eq!(hit_node(&layer, &view, P::new(100.0, 100.0)), Some((0, 2)));
        assert_eq!(hit_node(&layer, &view, P::new(60.0, 60.0)), None);
        if let Shape::Path { path } = &mut layer.shapes[0] {
            path.nodes[0].hout = P::new(40.0, 0.0);
        }
        let handle = hit_handle(&layer, &view, P::new(40.0, 0.0), &[(0, 0)]);
        assert_eq!(handle, Some((0, 0, true)));
        assert_eq!(
            hit_handle(&layer, &view, P::new(40.0, 0.0), &[(0, 1)]),
            None
        );
        // A copy lying exactly on its original is the one under the pointer.
        let copy = layer.shapes[0].clone();
        layer.shapes.push(copy);
        assert_eq!(hit_node(&layer, &view, P::new(100.0, 100.0)), Some((1, 2)));
        let hit = closest_on_outline(&layer, P::new(50.0, 102.0), 5.0).unwrap();
        assert_eq!(hit.shape, 1);
    }

    #[test]
    fn dragged_points_snap_to_lines_they_can_share() {
        let layer = layer_with_square();
        let font = Font::new("Test");
        let lines = SnapLines::new(&layer, font.master_at(0), &[(0, 0)]);
        let mut shown = Readout::default();
        let snapped = lines.snap(P::new(97.0, 260.0), 5.0, &mut shown);
        assert_eq!(snapped, P::new(100.0, 260.0));
        assert_eq!((shown.x, shown.y), (Some(100.0), None));
        let snapped = lines.snap(P::new(497.0, 3.0), 5.0, &mut shown);
        assert_eq!(snapped, P::new(500.0, 0.0), "advance edge and baseline");
    }

    #[test]
    fn boxes_have_grips_on_every_side_that_can_move() {
        assert_eq!(box_grips((P::ZERO, P::new(10.0, 20.0))).len(), 8);
        let flat = box_grips((P::ZERO, P::new(10.0, 0.0)));
        assert_eq!(flat, [P::ZERO, P::new(10.0, 0.0)]);
        assert!(box_grips((P::ZERO, P::ZERO)).is_empty());
    }

    #[test]
    fn constrained_lines_stay_on_their_coordinate() {
        assert_eq!(constrain(P::new(100.0, 12.0)), P::new(100.0, 0.0));
        assert_eq!(constrain(P::new(-3.0, -80.0)).x, 0.0);
        let diagonal = constrain(P::new(50.0, 40.0));
        assert!((diagonal.x - diagonal.y).abs() < 1e-9 && (diagonal.x - 45.0).abs() < 1e-9);
    }
}
