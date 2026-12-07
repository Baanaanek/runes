//! Interaction tests: these drive the real editor through `egui::Context::run`
//! with synthetic pointer and keyboard events, the same path a window uses.
//!
//! Widgets publish their rectangles through `ui::hits`, so the tests click the
//! actual controls and canvases instead of calling application methods.
//!
//! This module holds the `Ui` harness and the helpers several areas share;
//! the tests themselves are grouped by feature in the submodules.

use std::path::PathBuf;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

use crate::app::{Action, Modal, Mode, RunesApp, Tool};
use crate::clipboard::Clip;
use crate::document::Document;
use crate::icons::Icon;
use crate::model::DocumentFile;
use crate::model::P;
use crate::store::Preferences;
use crate::ui::editview::{build_view, ViewTab};
use crate::ui::hits;

mod canvas;
mod clipboard;
mod files;
mod font_info;
mod font_view;
mod import_export;
mod inspector;
mod navigation;
mod path_commands;
mod preferences;
mod start;
mod visuals;
mod windows;

const SCREEN: Vec2 = Vec2::new(1440.0, 900.0);

struct Ui {
    ctx: egui::Context,
    app: RunesApp,
    time: f64,
    /// Size of the window the frames are laid out in.
    screen: Vec2,
    /// Everything the last frame painted, in paint order.
    shapes: Vec<egui::epaint::ClippedShape>,
}

/// A text the last frame painted: where, and in which colour.
#[derive(Clone, Debug)]
struct PaintedText {
    text: String,
    rect: Rect,
    font: egui::FontId,
    color: egui::Color32,
    /// The part that is not clipped away; empty when scrolled out of view.
    visible: Rect,
    /// Position in paint order, to find what lies underneath.
    order: usize,
}

/// Flattens nested shape lists, keeping each shape's clip rectangle.
fn flatten<'a>(clip: Rect, shape: &'a egui::Shape, out: &mut Vec<(Rect, &'a egui::Shape)>) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                flatten(clip, shape, out);
            }
        }
        shape => out.push((clip, shape)),
    }
}

fn icon_of(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let glyph = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Icon::ALL
        .iter()
        .any(|icon| icon.glyph() == glyph)
        .then_some(glyph)
}

/// WCAG 2.x contrast ratio of two opaque colours.
fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |color: egui::Color32| {
        let channel = |value: u8| {
            let value = value as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color` drawn over `below`, both premultiplied like egui paints them.
fn over(color: egui::Color32, below: egui::Color32) -> egui::Color32 {
    let keep = 1.0 - color.a() as f32 / 255.0;
    let mix = |top: u8, bottom: u8| (top as f32 + bottom as f32 * keep).round().min(255.0) as u8;
    egui::Color32::from_rgb(
        mix(color.r(), below.r()),
        mix(color.g(), below.g()),
        mix(color.b(), below.b()),
    )
}

impl Ui {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let app = RunesApp::headless(&ctx, Preferences::default());
        let mut ui = Self {
            ctx,
            app,
            time: 1.0,
            screen: SCREEN,
            shapes: Vec::new(),
        };
        ui.frame();
        ui
    }

    // -- what the last frame painted ---------------------------------------

    fn painted(&self) -> Vec<(Rect, &egui::Shape)> {
        let mut out = Vec::new();
        for clipped in &self.shapes {
            flatten(clipped.clip_rect, &clipped.shape, &mut out);
        }
        out
    }

    /// Every painted text, also those a scroll area clips away.
    fn texts(&self) -> Vec<PaintedText> {
        self.painted()
            .into_iter()
            .enumerate()
            .filter_map(|(order, (clip, shape))| {
                let egui::Shape::Text(text) = shape else {
                    return None;
                };
                let rect = text.visual_bounding_rect();
                let section = text.galley.job.sections.first();
                let color = text
                    .override_text_color
                    .or(section
                        .map(|s| s.format.color)
                        .filter(|c| *c != egui::Color32::PLACEHOLDER))
                    .unwrap_or(text.fallback_color);
                Some(PaintedText {
                    font: section
                        .map(|s| s.format.font_id.clone())
                        .unwrap_or_default(),
                    text: text.galley.text().to_string(),
                    rect,
                    visible: rect.intersect(clip),
                    color,
                    order,
                })
            })
            .collect()
    }

    /// The topmost painted text that reads `text`: with a menu open, the row
    /// of the menu rather than a panel label of the same name underneath.
    fn top_text(&self, text: &str) -> Option<PaintedText> {
        self.texts()
            .into_iter()
            .filter(|painted| painted.text == text)
            .last()
    }

    /// Whether an opaque fill painted later hides the text, as an open menu
    /// hides the panel underneath.
    fn is_covered(&self, text: &PaintedText) -> bool {
        let at = text.rect.center();
        self.painted()
            .into_iter()
            .skip(text.order + 1)
            .any(|(clip, shape)| {
                matches!(shape, egui::Shape::Rect(rect)
                    if rect.fill.a() == 255
                        && rect.blur_width == 0.0
                        && rect.rect.contains(at)
                        && clip.contains(at))
            })
    }

    /// Icons painted inside `area`.
    fn icons_in(&self, area: Rect) -> Vec<char> {
        self.texts()
            .into_iter()
            .filter(|text| text.visible.is_positive() && area.contains(text.visible.center()))
            .filter_map(|text| icon_of(&text.text))
            .collect()
    }

    /// Icons painted in front of `label`, on the same line and on the same
    /// surface: anything below the last opaque fill under the label (a menu
    /// over a panel, say) is covered and does not count.
    fn icons_before(&self, label: &str) -> Vec<char> {
        let Some(text) = self.top_text(label) else {
            panic!("{label:?} is not painted");
        };
        let at = text.rect.center();
        let surface = self
            .painted()
            .into_iter()
            .take(text.order)
            .enumerate()
            .filter(|(_, (_, shape))| {
                matches!(shape, egui::Shape::Rect(rect)
                    if rect.fill.a() == 255 && rect.blur_width == 0.0 && rect.rect.contains(at))
            })
            .map(|(order, _)| order)
            .last()
            .unwrap_or(0);
        let lane = Rect::from_x_y_ranges(
            text.rect.left() - 40.0..=text.rect.left(),
            text.rect.y_range(),
        );
        self.texts()
            .into_iter()
            .filter(|icon| icon.order > surface && lane.contains(icon.rect.center()))
            .filter_map(|icon| icon_of(&icon.text))
            .collect()
    }

    /// The open popups (menus, context menus), by their area on screen.
    fn popups(&self) -> Vec<Rect> {
        self.ctx.memory(|memory| {
            memory
                .layer_ids()
                .filter(|layer| layer.order == egui::Order::Foreground)
                .filter(|layer| memory.areas().is_visible(layer))
                .filter_map(|layer| memory.area_rect(layer.id))
                .collect()
        })
    }

    /// The colour a text is read against: every fill painted under its centre
    /// before it, over the panel colour.
    fn background_of(&self, text: &PaintedText) -> egui::Color32 {
        let at = text.rect.center();
        let mut color = self.ctx.style().visuals.panel_fill;
        for (clip, shape) in self.painted().into_iter().take(text.order) {
            let egui::Shape::Rect(rect) = shape else {
                continue;
            };
            if rect.blur_width == 0.0 && rect.rect.contains(at) && clip.contains(at) {
                color = over(rect.fill, color);
            }
        }
        color
    }

    fn frame_with(&mut self, events: Vec<Event>, modifiers: Modifiers, close: bool) {
        self.time += 0.02;
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.screen));
        input.time = Some(self.time);
        input.focused = true;
        input.modifiers = modifiers;
        input.events = events;
        if close {
            let mut info = egui::ViewportInfo::default();
            info.events.push(egui::ViewportEvent::Close);
            input.viewports.insert(egui::ViewportId::ROOT, info);
        }
        let ctx = self.ctx.clone();
        let app = &mut self.app;
        self.shapes = ctx.run(input, |ctx| app.ui(ctx)).shapes;
    }

    fn frame(&mut self) {
        self.frame_with(Vec::new(), Modifiers::default(), false);
    }

    fn pointer_moved(&mut self, pos: Pos2) {
        self.frame_with(vec![Event::PointerMoved(pos)], Modifiers::default(), false);
    }

    fn pointer_button(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        self.frame_with(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            }],
            modifiers,
            false,
        );
    }

    fn hit(&self, name: &str) -> Rect {
        hits::get(name).unwrap_or_else(|| {
            panic!(
                "no widget named {name:?} this frame; available: {:?}",
                hits::keys()
            )
        })
    }

    fn click_at(&mut self, pos: Pos2, modifiers: Modifiers) {
        self.pointer_moved(pos);
        self.pointer_button(pos, true, modifiers);
        self.pointer_button(pos, false, modifiers);
    }

    fn click(&mut self, name: &str) {
        let pos = self.settled_hit(name).center();
        // Separate clicks in time so egui does not pair them as a double click.
        self.time += 0.5;
        self.click_at(pos, Modifiers::default());
        self.frame();
    }

    /// Scrolls the surrounding panel with the mouse wheel until the widget is
    /// visible, as a user would.
    fn scroll_into_view(&mut self, name: &str) {
        for _ in 0..4 {
            let rect = self.hit(name);
            let clip = hits::clip(name)
                .unwrap()
                .intersect(Rect::from_min_size(Pos2::ZERO, SCREEN));
            if clip.shrink(2.0).contains(rect.center()) || !clip.is_positive() {
                return;
            }
            self.app.screenshot_scroll_inspector = None;
            self.pointer_moved(clip.center());
            let delta = clip.center().y - rect.center().y;
            self.frame_with(
                vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, delta),
                    modifiers: Modifiers::default(),
                }],
                Modifiers::default(),
                false,
            );
            for _ in 0..40 {
                self.frame();
            }
        }
    }

    /// Dialog windows can settle their height on the first hover frame.
    /// Re-read the hit rectangle after moving the pointer so tests click the
    /// control that is actually under the cursor.
    fn settled_hit(&mut self, name: &str) -> Rect {
        self.scroll_into_view(name);
        for _ in 0..3 {
            let before = self.hit(name);
            let center = before.center();
            self.pointer_moved(center);
            let after = self.hit(name);
            if after.center().distance(center) < 0.5 {
                return after;
            }
        }
        self.hit(name)
    }

    fn click_mod(&mut self, name: &str, modifiers: Modifiers) {
        let pos = self.hit(name).center();
        self.time += 0.5;
        self.click_at(pos, modifiers);
        self.frame();
    }

    fn double_click(&mut self, name: &str) {
        let pos = self.hit(name).center();
        self.click_at(pos, Modifiers::default());
        self.click_at(pos, Modifiers::default());
        self.frame();
    }

    fn pointer_button_secondary(&mut self, pos: Pos2, pressed: bool) {
        self.frame_with(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::default(),
            }],
            Modifiers::default(),
            false,
        );
    }

    fn secondary_click(&mut self, name: &str) {
        let pos = self.settled_hit(name).center();
        self.time += 0.5;
        self.pointer_moved(pos);
        self.pointer_button_secondary(pos, true);
        self.pointer_button_secondary(pos, false);
        self.frame();
    }

    fn drag(&mut self, from: Pos2, to: Pos2, modifiers: Modifiers) {
        self.pointer_moved(from);
        self.pointer_button(from, true, modifiers);
        let mid = Pos2::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
        self.pointer_moved(mid);
        self.pointer_moved(to);
        self.pointer_button(to, false, modifiers);
        self.frame();
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame_with(
            vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            }],
            modifiers,
            false,
        );
        self.frame_with(
            vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers,
            }],
            modifiers,
            false,
        );
    }

    fn type_text(&mut self, text: &str) {
        self.frame_with(
            vec![Event::Text(text.to_string())],
            Modifiers::default(),
            false,
        );
    }

    fn close_request(&mut self) {
        self.frame_with(Vec::new(), Modifiers::default(), true);
    }

    // -- editor helpers ----------------------------------------------------

    fn canvas_view(&self) -> (Rect, crate::render::ViewTransform) {
        let tab = self.app.editor.current().expect("no editor tab");
        let canvas = self.hit("canvas");
        let view_tab = ViewTab {
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            zoom: tab.zoom,
            center: tab.center,
            selection: tab.selection.clone(),
            anchor: tab.anchor,
            guide: tab.guide,
        };
        (canvas, build_view(canvas, &view_tab))
    }

    fn open_demo(&mut self) {
        let path = sample_path("open.runes");
        let mut doc = Document::new(crate::demo::build_demo_font());
        doc.save_as(&path).expect("write sample");
        self.app.open_path(path);
        self.frame();
    }

    fn open_sets(&mut self, file_name: &str, ids: &[&str]) {
        let path = sample_path(file_name);
        let mut font = crate::model::Font::new("Sets");
        crate::glyphsets::apply_sets(
            &mut font,
            &ids.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        );
        let mut doc = Document::new(font);
        doc.save_as(&path).expect("write sample");
        self.app.open_path(path);
        self.frame();
    }

    fn open_edit(&mut self, rune: &str) {
        let id = self
            .app
            .doc
            .as_ref()
            .and_then(|d| d.font.rune_by_name(rune))
            .map(|r| r.id)
            .expect("rune exists");
        self.app.open_in_editor(id);
        self.frame();
    }

    fn node_pos(&self, shape: usize, node: usize) -> P {
        let doc = self.app.doc.as_ref().unwrap();
        let tab = self.app.editor.current().unwrap();
        match &doc.layer(tab.rune_id, tab.layer_id).unwrap().shapes[shape] {
            crate::model::Shape::Path { path } => path.nodes[node].pos,
            _ => panic!("not a path"),
        }
    }

    fn layer(&self) -> &crate::model::Layer {
        let doc = self.app.doc.as_ref().unwrap();
        let tab = self.app.editor.current().unwrap();
        doc.layer(tab.rune_id, tab.layer_id).unwrap()
    }
}

fn temp_dir() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "runes-interaction-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        serial
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn sample_path(name: &str) -> PathBuf {
    temp_dir().join(name)
}

fn command() -> Modifiers {
    Modifiers::COMMAND
}

fn command_shift() -> Modifiers {
    Modifiers::COMMAND | Modifiers::SHIFT
}

fn shifted() -> Modifiers {
    Modifiers {
        shift: true,
        ..Default::default()
    }
}

fn selection(ui: &Ui) -> Vec<(usize, usize)> {
    ui.app.editor.current().unwrap().selection.clone()
}

fn font(ui: &Ui) -> &crate::model::Font {
    &ui.app.doc.as_ref().unwrap().font
}

fn drawn_box(ui: &Ui) -> (P, P) {
    let layer = ui.layer();
    font(ui).layer_bounds(layer, layer.master).unwrap()
}

fn type_number(ui: &mut Ui, field: &str, digits: &[&str]) {
    ui.click(field);
    ui.key(Key::A, command());
    for digit in digits {
        ui.type_text(digit);
    }
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
}

impl Ui {
    /// Fills painted exactly over `rect`, in paint order.
    fn fills_over(&self, rect: Rect) -> Vec<egui::Color32> {
        self.rects_over(rect)
            .into_iter()
            .map(|rect| rect.fill)
            .collect()
    }

    fn text(&self, text: &str) -> PaintedText {
        self.top_text(text)
            .unwrap_or_else(|| panic!("{text:?} is not painted"))
    }

    /// Lets fades and popups settle, as a person would see them a moment later.
    fn settle(&mut self) {
        for _ in 0..20 {
            self.frame();
        }
    }

    /// Opens a menu and waits until it has faded in completely.
    fn open_menu(&mut self, menu: &str) {
        self.click(menu);
        self.settle();
    }

    fn close_menu(&mut self) {
        self.key(Key::Escape, Modifiers::default());
        self.settle();
    }
}

impl Ui {
    /// Rectangles painted exactly over `rect`, in paint order.
    fn rects_over(&self, rect: Rect) -> Vec<egui::epaint::RectShape> {
        self.painted()
            .into_iter()
            .filter_map(|(_, shape)| match shape {
                egui::Shape::Rect(shape)
                    if shape.blur_width == 0.0
                        && (shape.rect.min - rect.min).length() < 1.0
                        && (shape.rect.max - rect.max).length() < 1.0 =>
                {
                    Some(shape.clone())
                }
                _ => None,
            })
            .collect()
    }

    /// The toolbar buttons of the editor's tool capsule, by their hit name:
    /// one per group, showing the group's current tool.
    fn tool_buttons(&self) -> Vec<(Tool, String)> {
        let tools: Vec<Tool> = (0..Tool::GROUPS.len())
            .map(|group| self.app.editor.group_tool(group))
            .collect();
        let keys = hits::keys();
        tools
            .into_iter()
            .map(|tool| {
                let prefix = format!("{} (", tool.label());
                let key = keys
                    .iter()
                    .find(|key| key.starts_with(&prefix))
                    .unwrap_or_else(|| panic!("no toolbar button for {tool:?}"))
                    .clone();
                (tool, key)
            })
            .collect()
    }
}
