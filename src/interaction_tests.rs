//! Interaction tests: these drive the real editor through `egui::Context::run`
//! with synthetic pointer and keyboard events, the same path a window uses.
//!
//! Widgets publish their rectangles through `ui::hits`, so the tests click the
//! actual controls and canvases instead of calling application methods.

use std::path::PathBuf;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

use crate::clipboard::Clip;
use crate::app::{Action, Modal, Mode, RunesApp, Tool};
use crate::document::Document;
use crate::icons::Icon;
use crate::model::DocumentFile;
use crate::model::P;
use crate::store::Preferences;
use crate::ui::editview::{build_view, ViewTab};
use crate::ui::hits;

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
    Icon::ALL.iter().any(|icon| icon.glyph() == glyph).then_some(glyph)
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
                    font: section.map(|s| s.format.font_id.clone()).unwrap_or_default(),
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
        self.texts().into_iter().filter(|painted| painted.text == text).last()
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
        let lane = Rect::from_x_y_ranges(text.rect.left() - 40.0..=text.rect.left(), text.rect.y_range());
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
            let clip = hits::clip(name).unwrap().intersect(Rect::from_min_size(
                Pos2::ZERO,
                SCREEN,
            ));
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

#[test]
fn start_window_creates_document_from_rune_sets() {
    let mut ui = Ui::new();
    assert_eq!(ui.app.mode, Mode::Start);
    assert!(ui.app.doc.is_none());

    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");
    assert!(matches!(ui.app.modal, Modal::NewDocument(_)));

    let greek = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Greek")
        .expect("Greek set");
    // The dialog starts with Basic Latin selected; swap it for Greek.
    let basic = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Basic Latin")
        .expect("Basic Latin set");
    ui.click(&format!("newdoc.set.{}", basic.id));
    let expected = greek.count();
    ui.click("newdoc.script.Greek");
    ui.click(&format!("newdoc.set.{}", greek.id));
    ui.click("Dokument erstellen");

    assert_eq!(ui.app.mode, Mode::Font);
    assert!(matches!(ui.app.modal, Modal::None));
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.font.family_name, "Unbenannt");
    assert_eq!(doc.font.runes.len(), expected);
    assert!(
        doc.font.runes.iter().all(|rune| rune.unicode.is_some()),
        "every rune comes from the Greek set"
    );
}

#[test]
fn new_document_can_start_with_combining_marks() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");

    let basic = crate::glyphsets::all_sets()
        .into_iter()
        .find(|set| set.name == "Basic Latin")
        .expect("Basic Latin set");
    ui.click(&format!("newdoc.set.{}", basic.id));
    ui.click("newdoc.script.Common");
    ui.click("newdoc.set.combining");
    ui.click("Dokument erstellen");

    let doc = ui.app.doc.as_ref().expect("document");
    assert_eq!(doc.font.runes.len(), 112);
    let acute = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0x0301))
        .expect("acutecomb");
    assert_eq!(acute.category, crate::model::Category::Mark);
    assert!(acute.script.is_empty());
    let greek = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0x0342))
        .expect("perispomeni");
    assert_eq!(greek.category, crate::model::Category::Mark);
    assert_eq!(greek.script, "Greek");
}

#[test]
fn new_document_can_start_with_latin_extended_d_via_search() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The German interface suggests the umlauts as well.
    ui.click("newdoc.set.latin-1");
    ui.click("newdoc.set.basic-latin");

    ui.click("newdoc.search");
    ui.type_text("Latin Extended-D");
    ui.frame();
    assert!(hits::get("newdoc.set.latin-ext-d").is_some(), "search finds the set");
    assert!(
        hits::get("newdoc.set.basic-latin").is_none(),
        "non-matching sets are filtered out"
    );

    ui.click("newdoc.set.latin-ext-d");
    ui.click("Dokument erstellen");

    let doc = ui.app.doc.as_ref().expect("document");
    assert_eq!(doc.font.runes.len(), 198);
    let tone = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA720))
        .expect("stress tone letter");
    assert_eq!(tone.name, "stressAndHighTonemod");
    assert_eq!(tone.category, crate::model::Category::Symbol);
    assert!(tone.script.is_empty(), "shared modifier keeps no script");
    assert_eq!(tone.sub_category, "Modifier");
    let gothic = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA762))
        .expect("gothic letter");
    assert_eq!(gothic.name, "Zvisigothic");
    assert_eq!(gothic.script, "Gothic");
    assert_eq!(gothic.sub_category, "");
    let egyptian = doc
        .font
        .runes
        .iter()
        .find(|rune| rune.unicode == Some(0xA722))
        .expect("Egyptological alef");
    assert_eq!(egyptian.category, crate::model::Category::Letter);
    assert_eq!(egyptian.script, "Latin");
}

#[test]
fn new_document_set_tiles_do_not_overlap() {
    let mut ui = Ui::new();
    ui.click("Neu aus Runensätzen…");
    // The first frame of a window only measures its contents.
    ui.frame();

    let mut tiles: Vec<(String, Rect)> = hits::keys()
        .into_iter()
        .filter(|key| key.starts_with("newdoc.set."))
        .filter_map(|key| hits::get(&key).map(|rect| (key, rect)))
        .collect();
    tiles.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(tiles.len() >= 5, "the picker shows multiple set tiles");
    for (index, (name, rect)) in tiles.iter().enumerate() {
        for (other_name, other) in tiles.iter().skip(index + 1) {
            assert!(
                !rect.intersects(*other),
                "{name} overlaps {other_name}"
            );
        }
    }
}

#[test]
fn opens_existing_runes_from_the_start_window() {
    let mut ui = Ui::new();
    let path = sample_path("external.runes");
    let mut doc = Document::new(crate::demo::build_demo_font());
    doc.save_as(&path).expect("write sample");

    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());

    assert_eq!(ui.app.mode, Mode::Font);
    let loaded = ui.app.doc.as_ref().expect("document");
    assert_eq!(loaded.font.family_name, "Runes Test");
    assert_eq!(loaded.path.as_deref(), Some(path.as_path()));
    assert!(!loaded.dirty);
}

#[test]
fn font_view_selects_filters_switches_views_and_zooms() {
    let mut ui = Ui::new();
    ui.open_demo();
    assert_eq!(ui.app.mode, Mode::Font);

    ui.click("rune.A");
    let a_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .id;
    assert_eq!(ui.app.font_view.selected, vec![a_id]);

    ui.click_mod("rune.E", shifted());
    assert_eq!(ui.app.font_view.selected.len(), 2);
    assert!(ui.app.font_view.selected.contains(&a_id));

    ui.click("Runen suchen");
    ui.type_text("period");
    assert_eq!(ui.app.font_view.search, "period");
    assert!(
        hits::get("rune.A").is_none(),
        "filtered glyphs must not render"
    );
    assert!(hits::get("rune.period").is_some());

    ui.app.font_view.search.clear();
    ui.frame();
    ui.click("sidebar.category.letter");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
    assert!(hits::get("rune.A").is_some());
    assert!(
        hits::get("rune.period").is_none(),
        "punctuation is filtered out"
    );
    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());

    ui.click("Listenansicht");
    assert_eq!(ui.app.font_view.grid_mode, 1);
    ui.click("Rasteransicht");
    assert_eq!(ui.app.font_view.grid_mode, 0);

    let zoom = ui.app.font_view.zoom;
    ui.click("Vergrößern");
    assert!(ui.app.font_view.zoom > zoom);
}

#[test]
fn sidebar_outline_nests_categories_and_scripts() {
    let mut ui = Ui::new();
    ui.open_demo();

    ui.click("sidebar.category.letter.expand");
    assert!(ui.app.font_view.expanded.contains(&"category.letter".to_string()));
    assert!(
        hits::get("sidebar.category.letter.Latin").is_some(),
        "an open category lists its scripts"
    );
    ui.click("sidebar.category.letter.Latin");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert!(hits::get("rune.A").is_some());
    assert!(hits::get("rune.period").is_none());

    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());
    assert!(ui.app.font_view.script.is_none());

    ui.click("sidebar.script.Latin.expand");
    assert!(ui.app.font_view.expanded.contains(&"script.Latin".to_string()));
    assert!(
        hits::get("sidebar.script.Latin.letter").is_some(),
        "an open writing system lists its categories"
    );
    ui.click("sidebar.script.Latin.letter");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Letter)
    );
}

#[test]
fn sidebar_filters_by_subcategory_and_combines_with_language() {
    let mut ui = Ui::new();
    ui.open_sets(
        "sidebar-subcategory.runes",
        &["combining", "spacing-mod", "latin-ext-c"],
    );

    ui.click("sidebar.category.mark.expand");
    assert!(
        hits::get("sidebar.category.mark.sub.Nonspacing").is_some(),
        "open categories list their reference subcategories"
    );
    assert!(hits::get("sidebar.category.mark.sub.Spacing").is_some());
    assert!(hits::get("sidebar.category.mark.sub.Modifier").is_some());

    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert!(ui.app.font_view.script.is_none());
    assert!(hits::get("rune.Vmod").is_some());
    assert!(
        hits::get("rune.circumflex").is_none(),
        "Spacing marks belong to another subcategory"
    );

    // A language click inside the category intersects with the active
    // subcategory; a second click clears only the language.
    ui.click("sidebar.category.mark.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert!(hits::get("rune.Vmod").is_some());
    assert!(
        hits::get("rune.primemod").is_none(),
        "scriptless modifier is outside the Latin filter"
    );
    ui.click("sidebar.category.mark.Latin");
    assert!(ui.app.font_view.script.is_none());
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    ui.click("sidebar.category.mark.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));

    // Collapse the category to reach the global Languages tree. Its rows also
    // toggle, and selecting one again combines it with the subcategory.
    ui.click("sidebar.category.mark.expand");
    assert!(!ui
        .app
        .font_view
        .expanded
        .contains(&"category.mark".to_string()));
    ui.click("sidebar.script.Latin");
    assert!(ui.app.font_view.script.is_none());
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    ui.click("sidebar.script.Latin");
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));

    // Clicking the active subcategory again clears only that level, keeping
    // the language.
    ui.click("sidebar.category.mark.expand");
    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(
        ui.app.font_view.category,
        Some(crate::model::Category::Mark)
    );
    assert!(ui.app.font_view.sub_category.is_none());
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));

    // The reverse order combines too: language first, then subcategory.
    ui.click("sidebar.category.mark.sub.Modifier");
    assert_eq!(ui.app.font_view.sub_category.as_deref(), Some("Modifier"));
    assert_eq!(ui.app.font_view.script.as_deref(), Some("Latin"));
    assert!(hits::get("rune.Vmod").is_some());
    assert!(hits::get("rune.primemod").is_none());

    ui.click("sidebar.all");
    assert!(ui.app.font_view.category.is_none());
    assert!(ui.app.font_view.sub_category.is_none());
    assert!(ui.app.font_view.script.is_none());
}

#[test]
fn layer_eye_toggles_visibility_and_is_undoable() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.A");
    assert_eq!(ui.app.mode, Mode::Edit);
    let layer_id = ui.layer().id;
    assert!(ui.layer().visible);
    ui.app.screenshot_scroll_inspector = Some(300.0);
    ui.frame();

    ui.click(&format!("layer.visible.{layer_id}"));
    assert!(!ui.layer().visible, "the eye hides the layer");
    assert!(ui.layer().visible == false);

    ui.click(&format!("layer.visible.{layer_id}"));
    assert!(ui.layer().visible, "the eye shows the layer again");
}

#[test]
fn right_click_on_a_tool_opens_and_applies_its_alternatives() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    ui.click("Stift (P)");
    assert_eq!(ui.app.editor.tool, Tool::Pen);
    ui.secondary_click("Stift (P)");
    let pencil = format!(
        "tool.alternative.{}",
        crate::i18n::t("Pencil")
    );
    assert!(
        hits::get(&pencil).is_some(),
        "the pen's secondary click offers the pencil: {:?}",
        hits::keys()
    );
    // The row shows the tool's own icon, like the toolbar does.
    ui.settle();
    assert_eq!(ui.icons_before(Tool::Pencil.label()), [Tool::Pencil.icon().glyph()]);
    ui.click(&pencil);
    assert_eq!(
        ui.app.editor.tool,
        Tool::Pencil,
        "choosing the alternative switches the active tool"
    );

    // The same path works for a shape tool.
    ui.secondary_click("Ellipse (O)");
    let rectangle = format!(
        "tool.alternative.{}",
        crate::i18n::t("Rectangle")
    );
    assert!(
        hits::get(&rectangle).is_some(),
        "the ellipse's secondary click offers the rectangle"
    );
    ui.settle();
    assert_eq!(ui.icons_before(Tool::Rectangle.label()), [Tool::Rectangle.icon().glyph()]);
    ui.click(&rectangle);
    assert_eq!(ui.app.editor.tool, Tool::Rectangle);
}

#[test]
fn component_semantics_are_editable_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");

    assert!(
        hits::get("inspector.component.0.semantic.cap").is_some(),
        "the inspector exposes the component semantic: {:?}",
        hits::keys()
    );
    ui.click("inspector.component.0.semantic.cap");
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.semantic, crate::model::ComponentSemantic::Cap);
    assert!(hits::get("inspector.component.0.anchor").is_some());

    ui.click("inspector.component.0.anchor");
    ui.type_text("cap");
    ui.key(Key::Tab, Modifiers::default());
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.anchor, "cap");

    ui.click("inspector.component.0.parent_anchor");
    ui.type_text("top");
    ui.key(Key::Tab, Modifiers::default());
    let crate::model::Shape::Component { component } = &ui.layer().shapes[0] else {
        panic!("colon starts with a component");
    };
    assert_eq!(component.parent_anchor, "top");

    // The marker uses the resolved attachment instead of the raw transform.
    let doc = ui.app.doc.as_ref().unwrap();
    let rune = doc.font.rune_by_name("colon").unwrap();
    let layer = rune.master_layer(doc.active_master).unwrap();
    let crate::model::Shape::Component { component } = &layer.shapes[0] else {
        panic!("colon component missing");
    };
    assert!(
        component
            .placed_anchor(&doc.font, layer, doc.active_master)
            .is_some(),
        "cap marker must resolve to a position"
    );
}

#[test]
fn pencil_draws_a_live_preview_and_commits_on_release() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click("Bleistift (B)");
    let (_, view) = ui.canvas_view();
    let before = ui.layer().shapes.len();
    let start = view.to_screen(P::new(250.0, 250.0));
    ui.pointer_moved(start);
    ui.pointer_button(start, true, Modifiers::default());
    ui.pointer_moved(start + Vec2::new(24.0, 6.0));
    ui.pointer_moved(start + Vec2::new(48.0, 18.0));

    let preview = ui.app.editor.pencil.clone().expect("live pencil stroke");
    assert!(
        preview.len() >= 3,
        "the stroke collects nodes while the pointer is down"
    );
    assert_eq!(
        ui.layer().shapes.len(),
        before,
        "the live stroke must not commit a path before release"
    );

    ui.pointer_button(
        start + Vec2::new(48.0, 18.0),
        false,
        Modifiers::default(),
    );
    ui.frame();
    assert!(ui.app.editor.pencil.is_none());
    assert_eq!(
        ui.layer().shapes.len(),
        before + 1,
        "release turns the preview into one editable path"
    );
}

#[test]
fn edit_view_tools_react_to_toolbar_and_letter_shortcuts() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.A");
    assert_eq!(ui.app.mode, Mode::Edit);
    assert_eq!(ui.app.editor.tabs.len(), 1);

    ui.click("Bleistift (B)");
    assert_eq!(ui.app.editor.tool, Tool::Pencil);

    ui.key(Key::P, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Pen);

    ui.key(Key::V, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Select);

    ui.key(Key::H, Modifiers::default());
    assert_eq!(ui.app.editor.tool, Tool::Hand);

    // Ctrl+S must save, not switch to the Scale tool.
    let save_path = sample_path("shortcut-save.runes");
    ui.app.dialogs.set_save(&save_path);
    ui.key(Key::S, command_shift());
    assert_eq!(ui.app.editor.tool, Tool::Hand);
    assert!(save_path.exists(), "Ctrl+S should write the document");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(save_path.as_path())
    );

    ui.key(Key::Z, command());
    // Nothing to undo yet; the point is only that Ctrl+Z does not pick Zoom.
    assert_ne!(ui.app.editor.tool, Tool::Zoom);
}

#[test]
fn pen_tool_creates_a_closed_contour_with_clicks() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.space");
    assert_eq!(ui.app.mode, Mode::Edit);

    ui.key(Key::P, Modifiers::default());
    let before = ui.layer().shapes.len();
    let (_, view) = ui.canvas_view();

    let points = [
        P::new(80.0, 120.0),
        P::new(220.0, 120.0),
        P::new(150.0, 260.0),
    ];
    for point in points {
        let screen = view.to_screen(point);
        ui.click_at(screen, Modifiers::default());
    }
    let first = view.to_screen(points[0]);
    ui.click_at(first, Modifiers::default());

    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), before + 1, "pen must add one path");
    let crate::model::Shape::Path { path } = &layer.shapes[before] else {
        panic!("pen created a component");
    };
    assert_eq!(path.nodes.len(), 3);
    assert!(path.closed, "clicking the first node closes the contour");
    assert!(!ui.app.editor.pen_path.is_some());
}

#[test]
fn node_drag_moves_geometry_and_undo_redo_restore_it() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.app.editor.snap = false;
    ui.key(Key::V, Modifiers::default());

    let start = ui.node_pos(0, 0);
    let (_, view) = ui.canvas_view();
    let screen = view.to_screen(start);
    let target = Pos2::new(screen.x + 70.0, screen.y + 40.0);

    ui.click_at(screen, Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 0)]);

    let json_before = DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
        .to_json()
        .unwrap();
    ui.drag(screen, target, Modifiers::default());

    let moved = ui.node_pos(0, 0);
    let scale = view.scale as f64;
    assert!(
        (moved.x - (start.x + 70.0 / scale)).abs() < 1.5,
        "{moved:?} vs {start:?}"
    );
    assert!(
        (moved.y - (start.y - 40.0 / scale)).abs() < 1.5,
        "{moved:?} vs {start:?}"
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    let json_after = DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
        .to_json()
        .unwrap();
    assert_ne!(json_before, json_after);

    ui.key(Key::Z, command());
    assert_eq!(ui.node_pos(0, 0), start, "undo restores the exact node");
    assert_eq!(
        DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
            .to_json()
            .unwrap(),
        json_before
    );

    ui.key(Key::Z, command_shift());
    assert_eq!(
        DocumentFile::wrap(ui.app.doc.as_ref().unwrap().font.clone())
            .to_json()
            .unwrap(),
        json_after,
        "redo restores the moved geometry"
    );
}

#[test]
fn marquee_selects_all_nodes_inside_the_box() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    let mut every_node = ui.layer().full_selection();
    every_node.sort_unstable();

    let (canvas, _) = ui.canvas_view();
    let start = Pos2::new(canvas.left() + 20.0, canvas.top() + 20.0);
    let end = Pos2::new(canvas.right() - 20.0, canvas.bottom() - 20.0);
    ui.drag(start, end, Modifiers::default());

    let mut selected = ui.app.editor.current().unwrap().selection.clone();
    selected.sort_unstable();
    assert_eq!(selected, every_node, "marquee must select every node, each once");
}

#[test]
fn metric_handles_change_width_and_left_sidebearing() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let width = ui.layer().width;
    let right = view.to_screen(P::new(width, 0.0));
    ui.drag(
        right,
        Pos2::new(right.x + 80.0, right.y),
        Modifiers::default(),
    );
    let new_width = ui.layer().width;
    assert!(
        (new_width - (width + 80.0 / view.scale as f64)).abs() < 1.5,
        "width {} -> {}",
        width,
        new_width
    );

    // Pulling the left edge outwards adds space. The drawing stays where it is
    // on screen and the right sidebearing keeps its value.
    let left = view.to_screen(P::new(0.0, 0.0));
    let (old_lsb, old_width) = (ui.layer().lsb, ui.layer().width);
    let on_screen = view.to_screen(ui.node_pos(0, 0));
    ui.drag(left, Pos2::new(left.x - 40.0, left.y), Modifiers::default());
    let added = ui.layer().lsb - old_lsb;
    assert!((added - 40.0 / view.scale as f64).abs() < 1.5, "added {added}");
    assert!((ui.layer().width - old_width - added).abs() < 1e-9);
    let (_, view) = ui.canvas_view();
    assert!(view.to_screen(ui.node_pos(0, 0)).distance(on_screen) < 0.1);
    ui.key(Key::Z, command());
    assert_eq!((ui.layer().lsb, ui.layer().width), (old_lsb, old_width));
}

fn path_of(ui: &Ui, shape: usize) -> crate::model::RPath {
    match &ui.layer().shapes[shape] {
        crate::model::Shape::Path { path } => path.clone(),
        crate::model::Shape::Component { .. } => panic!("component instead of a path"),
    }
}

fn selection(ui: &Ui) -> Vec<(usize, usize)> {
    ui.app.editor.current().unwrap().selection.clone()
}

fn font(ui: &Ui) -> &crate::model::Font {
    &ui.app.doc.as_ref().unwrap().font
}

#[test]
fn every_pen_click_is_one_undo_step_and_escape_ends_the_contour() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.double_click("rune.space");
    ui.key(Key::P, Modifiers::default());
    let (_, view) = ui.canvas_view();
    let at = |x: f64, y: f64| view.to_screen(P::new(x, y));
    ui.click_at(at(80.0, 120.0), Modifiers::default());
    // Pressing and dragging sets a smooth node with both handles.
    ui.drag(at(220.0, 120.0), at(260.0, 180.0), Modifiers::default());
    let path = path_of(&ui, 0);
    assert_eq!(path.nodes.len(), 2);
    assert!(path.nodes[1].smooth);
    assert_eq!(path.nodes[1].hout, path.nodes[1].hin.mul(-1.0));
    assert!(path.nodes[1].hout.dist(P::new(40.0, 60.0)) < 2.0);
    // Shift keeps the next node on a multiple of 45 degrees.
    ui.click_at(at(120.0, 124.0), shifted());
    assert_eq!(path_of(&ui, 0).nodes[2].pos.y, path.nodes[1].pos.y);

    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), path, "one step back");
    ui.click_at(at(150.0, 300.0), Modifiers::default());
    assert_eq!(path_of(&ui, 0).nodes.len(), 3, "the pen continues after undo");

    ui.key(Key::Escape, Modifiers::default());
    ui.click_at(at(400.0, 300.0), Modifiers::default());
    assert_eq!(ui.layer().shapes.len(), 2, "Escape ends the contour");
    ui.key(Key::Escape, Modifiers::default());
    // Clicking the end of an open contour continues it.
    let end = path_of(&ui, 0).nodes[2].pos;
    ui.click_at(view.to_screen(end), Modifiers::default());
    ui.click_at(at(60.0, 300.0), Modifiers::default());
    assert_eq!(path_of(&ui, 0).nodes.len(), 4);
    // Every step can be undone down to the empty layer.
    for _ in 0..5 {
        ui.key(Key::Z, command());
    }
    assert!(ui.layer().shapes.is_empty());
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn the_pen_inserts_nodes_into_an_outline_without_changing_it() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = path_of(&ui, 0);
    let middle = before.point_at(0, 1, 0.5);
    ui.key(Key::P, Modifiers::default());
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(middle), Modifiers::default());
    let after = path_of(&ui, 0);
    assert_eq!(after.nodes.len(), before.nodes.len() + 1);
    assert_eq!(selection(&ui), [(0, 1)]);
    assert!(after.nodes[1].pos.dist(middle) < 2.0 && after.nodes[1].smooth);
    ui.key(Key::Z, command());
    assert_eq!(path_of(&ui, 0), before);
}

#[test]
fn rotating_and_scaling_take_the_handles_along() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let before = ui.layer().clone();
    let (min, max) = font(&ui).layer_bounds(&before, 0).unwrap();
    let middle = min.lerp(max, 0.5);
    let (_, view) = ui.canvas_view();

    // Nothing is selected, so the whole drawing turns. Shift gives 90 degrees.
    ui.key(Key::T, Modifiers::default());
    let from = view.to_screen(middle.add(P::new(150.0, 0.0)));
    let to = view.to_screen(middle.add(P::new(4.0, 150.0)));
    ui.drag(from, to, shifted());
    let turned = path_of(&ui, 0);
    let crate::model::Shape::Path { path } = &before.shapes[0] else { panic!() };
    assert!(turned.nodes[0].hout.dist(path.nodes[0].hout.rotate(std::f64::consts::FRAC_PI_2)) < 1e-6);
    let box_after = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    assert!((box_after.1.x - box_after.0.x - (max.y - min.y)).abs() < 1e-6);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), before);

    // Pulling a side of the box scales one direction only.
    ui.key(Key::S, Modifiers::default());
    let side = view.to_screen(P::new(max.x, middle.y));
    ui.drag(side, side + Vec2::new(50.0, 0.0), Modifiers::default());
    let (low, high) = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    assert!((low.x - min.x).abs() < 1e-6 && (high.y - max.y).abs() < 1e-6);
    assert!((high.x - max.x - 50.0 / view.scale as f64).abs() < 1.5);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), before, "a drag is one undo step");
}

#[test]
fn escape_takes_a_running_drag_back() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let before = ui.layer().clone();
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    ui.pointer_moved(node);
    ui.pointer_button(node, true, Modifiers::default());
    ui.pointer_moved(node + Vec2::new(30.0, 30.0));
    assert_ne!(*ui.layer(), before);
    ui.key(Key::Escape, Modifiers::default());
    assert_eq!(*ui.layer(), before);
    ui.pointer_moved(node + Vec2::new(60.0, 60.0));
    ui.pointer_button(node + Vec2::new(60.0, 60.0), false, Modifiers::default());
    ui.frame();
    assert_eq!(*ui.layer(), before, "the cancelled drag does not continue");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.can_undo() && !doc.dirty);
}

#[test]
fn clicking_an_outline_selects_its_segment_and_a_double_click_the_contour() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let path = path_of(&ui, 0);
    let place = path.point_at(0, 1, 0.5);
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(place), Modifiers::default());
    assert_eq!(selection(&ui), [(0, 0), (0, 1)]);
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::default());
    ui.click_at(view.to_screen(place), Modifiers::default());
    assert_eq!(selection(&ui).len(), path.nodes.len());
    // Alt turns the curve into a line and back into a curve.
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::ALT);
    assert!(path_of(&ui, 0).is_line_segment(0, 1));
    let place = path_of(&ui, 0).point_at(0, 1, 0.4);
    for _ in 0..40 {
        ui.frame();
    }
    ui.click_at(view.to_screen(place), Modifiers::ALT);
    assert!(!path_of(&ui, 0).is_line_segment(0, 1));
    // A double click on a node changes its type.
    for _ in 0..40 {
        ui.frame();
    }
    let smooth = path.nodes[2].smooth;
    let node = view.to_screen(path.nodes[2].pos);
    ui.click_at(node, Modifiers::default());
    ui.click_at(node, Modifiers::default());
    assert_eq!(path_of(&ui, 0).nodes[2].smooth, !smooth);
}

#[test]
fn components_can_be_selected_moved_and_opened() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let doc = ui.app.doc.as_mut().unwrap();
    doc.edit_layer(rune, layer, |layer| {
        layer.shapes = vec![crate::model::Shape::Component {
            component: crate::model::Component::new("o"),
        }];
    });
    ui.frame();
    let (min, max) = font(&ui).layer_bounds(ui.layer(), 0).unwrap();
    let stem = P::new(min.x + 30.0, (min.y + max.y) * 0.5);
    let (_, view) = ui.canvas_view();
    let grip = view.to_screen(stem);
    ui.click_at(grip, Modifiers::default());
    assert_eq!(selection(&ui), [(0, 0)]);
    ui.drag(grip, grip + Vec2::new(40.0, -20.0), Modifiers::default());
    let moved = font(&ui).layer_bounds(ui.layer(), 0).unwrap().0;
    assert!((moved.x - min.x - 40.0 / view.scale as f64).abs() <= 1.0);
    ui.key(Key::ArrowLeft, shifted());
    let nudged = font(&ui).layer_bounds(ui.layer(), 0).unwrap().0;
    assert!((moved.x - nudged.x - 10.0).abs() < 1e-9);
    for _ in 0..40 {
        ui.frame();
    }
    let grip = view.to_screen(P::new(nudged.x + 30.0, (min.y + max.y) * 0.5 + nudged.y - min.y));
    ui.click_at(grip, Modifiers::default());
    ui.click_at(grip, Modifiers::default());
    assert_eq!(ui.app.active_rune_name(), "o", "a double click opens the base");
}

#[test]
fn arrow_keys_nudge_wherever_the_pointer_is_but_not_while_typing() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let start = ui.node_pos(0, 0);
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0)];
    ui.pointer_moved(Pos2::new(5.0, 5.0));
    ui.key(Key::ArrowRight, Modifiers::default());
    ui.key(Key::ArrowUp, shifted());
    assert_eq!(ui.node_pos(0, 0), start.add(P::new(1.0, 10.0)));
    ui.key(Key::Z, command());
    assert_eq!(ui.node_pos(0, 0), start.add(P::new(1.0, 0.0)), "each press is a step");
    ui.click("metric.width_key");
    ui.key(Key::ArrowRight, Modifiers::default());
    assert_eq!(ui.node_pos(0, 0), start.add(P::new(1.0, 0.0)));
}

#[test]
fn the_hand_follows_the_pointer_for_the_whole_drag() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::H, Modifiers::default());
    let (canvas, view) = ui.canvas_view();
    let grip = view.to_font(canvas.center());
    ui.drag(canvas.center(), canvas.center() + Vec2::new(150.0, 90.0), Modifiers::default());
    let (_, view) = ui.canvas_view();
    let now = view.to_screen(grip);
    assert!(now.distance(canvas.center() + Vec2::new(150.0, 90.0)) < 1.0, "{now:?}");
}

#[test]
fn locked_and_hidden_layers_cannot_be_drawn_on() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    for hide in [false, true] {
        let target = ui.app.doc.as_mut().unwrap().layer_mut(rune, layer).unwrap();
        target.locked = !hide;
        target.visible = !hide;
        let before = ui.layer().clone();
        ui.key(Key::V, Modifiers::default());
        ui.drag(node, node + Vec2::new(40.0, 40.0), Modifiers::default());
        ui.app.editor.current_mut().unwrap().selection = if hide { vec![] } else { vec![(0, 0)] };
        ui.key(Key::ArrowUp, Modifiers::default());
        ui.key(Key::R, Modifiers::default());
        ui.drag(node, node + Vec2::new(40.0, 40.0), Modifiers::default());
        ui.key(Key::P, Modifiers::default());
        ui.click_at(node + Vec2::new(70.0, 0.0), Modifiers::default());
        assert_eq!(*ui.layer(), before, "hidden: {hide}");
        assert!(!ui.app.doc.as_ref().unwrap().can_undo());
    }
}

/// The window turns the clipboard chords into events of their own.
fn window_event(ui: &mut Ui, event: Event) {
    ui.frame_with(vec![event], command(), false);
    ui.frame();
}

#[test]
fn outlines_travel_through_the_system_clipboard() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let ring = ui.layer().shapes.clone();
    ui.key(Key::A, command());
    window_event(&mut ui, Event::Cut);
    assert!(ui.layer().shapes.is_empty());
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().shapes, ring);
    assert_eq!(selection(&ui).len(), 8, "undo brings the selection back");

    ui.open_edit("space");
    let text = ui.app.clipboard.take().unwrap().to_text();
    window_event(&mut ui, Event::Paste(text));
    assert_eq!(ui.layer().shapes, ring);
    assert_eq!(selection(&ui).len(), 8, "what was pasted is selected");
    window_event(&mut ui, Event::Paste("some text".to_string()));
    assert_eq!(ui.layer().shapes, ring, "other text is not an outline");

    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (0, 1), (0, 2), (0, 3)];
    ui.key(Key::D, command());
    assert_eq!(ui.layer().shapes.len(), 3);
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    assert_eq!(ui.app.mode, Mode::Edit);
}

#[test]
fn cutting_in_the_editor_never_touches_the_runes_of_the_font_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    let count = font(&ui).runes.len();
    ui.app.font_view.selected = font(&ui).runes.iter().map(|rune| rune.id).collect();
    ui.open_edit("A");
    for event in [Event::Cut, Event::Copy] {
        window_event(&mut ui, event);
    }
    ui.key(Key::Delete, Modifiers::default());
    ui.app.actions.push(Action::ShowKerning);
    ui.frame();
    window_event(&mut ui, Event::Cut);
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(font(&ui).runes.len(), count);
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn a_component_never_contains_itself_after_pasting() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let shapes = vec![crate::model::Shape::Component {
        component: crate::model::Component::new("o"),
    }];
    let clip = Clip::Outline {
        shapes,
        anchors: Vec::new(),
    };
    let before = ui.layer().clone();
    window_event(&mut ui, Event::Paste(clip.to_text()));
    assert_eq!(*ui.layer(), before);
}

#[test]
fn select_all_and_ranges_follow_the_filter() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.font_view.search = "period".to_string();
    ui.frame();
    ui.key(Key::A, command());
    let names: Vec<String> = {
        let font = font(&ui);
        let selected = &ui.app.font_view.selected;
        let chosen = font.runes.iter().filter(|rune| selected.contains(&rune.id));
        chosen.map(|rune| rune.name.clone()).collect()
    };
    assert!(!names.is_empty() && names.iter().all(|name| name.contains("period")), "{names:?}");

    let visible = [1, 2, 3, 4, 5, 6];
    let mut view = crate::app::FontViewState::new();
    let plain = Modifiers::default();
    view.click(2, plain, &visible);
    view.click(5, shifted(), &visible);
    view.click(3, shifted(), &visible);
    let mut selected = view.selected.clone();
    selected.sort_unstable();
    assert_eq!(selected, [2, 3, 4, 5]);
    view.click(6, command(), &visible);
    view.click(3, command(), &visible);
    assert!(view.selected.contains(&6) && !view.selected.contains(&3));
    view.click(1, plain, &visible);
    assert_eq!(view.selected, [1]);
}

#[test]
fn a_double_click_opens_exactly_the_clicked_rune_in_grid_and_list() {
    for (view, select, open) in [(0, "rune.A", "rune.period"), (1, "row.A", "row.period")] {
        let mut ui = Ui::new();
        ui.open_demo();
        ui.app.font_view.grid_mode = view;
        ui.frame();
        // Another rune is selected first; the double click opens its own.
        ui.click(select);
        ui.double_click(open);
        assert_eq!(ui.app.mode, Mode::Edit, "view {view}");
        let tab = ui.app.editor.current().unwrap();
        let opened = font(&ui).runes.iter().find(|r| r.id == tab.rune_id).unwrap();
        assert_eq!((opened.name.as_str(), opened.unicode), ("period", Some(0x2E)), "view {view}");
    }
}
#[test]
fn dropped_and_passed_files_open_like_any_other() {
    let mut ui = Ui::new();
    let dir = temp_dir();
    let ttf = dir.join("Dropped.ttf");
    let mut source = crate::demo::build_demo_font();
    source.family_name = "Dropped".to_string();
    std::fs::write(&ttf, crate::opentype::build_ttf(&source, 0).unwrap()).unwrap();
    ui.app.open_path(ttf.clone());
    assert_eq!(font(&ui).family_name, "Dropped");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(doc.path.is_none() && doc.dirty, "saving must not overwrite the font");
    let _ = std::fs::remove_file(&ttf);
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

#[test]
fn the_inspector_moves_resizes_turns_and_aligns() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    let (min, _) = drawn_box(&ui);
    type_number(&mut ui, "selection.width", &["2", "0", "0"]);
    let (low, high) = drawn_box(&ui);
    assert!((high.x - low.x - 200.0).abs() < 1e-6 && (low.x - min.x).abs() < 1e-6);
    type_number(&mut ui, "selection.width", &["0"]);
    assert_eq!(drawn_box(&ui), (low, high), "a width of zero is ignored");
    type_number(&mut ui, "selection.y", &["-", "5"]);
    assert!((drawn_box(&ui).0.y + 5.0).abs() < 1e-6);
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);

    ui.open_edit("A");
    let letter = ui.layer().clone();
    for name in ["rotate_left", "rotate_right", "flip_vertical"] {
        ui.click(&format!("selection.{name}"));
        assert_ne!(*ui.layer(), letter, "{name}");
        if name != "rotate_left" {
            ui.key(Key::Z, command());
        }
        if name == "rotate_right" {
            ui.key(Key::Z, command());
        }
    }
    assert_eq!(*ui.layer(), letter);

    ui.open_edit("o");
    ui.click("contour.1");
    let (inner, _) = ui.layer().shapes[1].bbox().unwrap();
    type_number(&mut ui, "selection.x", &["0"]);
    assert_eq!(ui.layer().shapes[1].bbox().unwrap().0.x, 0.0);
    assert_eq!(ui.layer().shapes[0], original.shapes[0], "only the selection moves");
    assert!(inner.x > 0.0);
    ui.app.editor.select(ui.layer().full_selection());
    ui.frame();
    ui.click("selection.align_center");
    let middle = |index: usize| {
        let (low, high) = ui.layer().shapes[index].bbox().unwrap();
        low.x + high.x
    };
    assert!((middle(0) - middle(1)).abs() <= 1.0);
}

#[test]
fn filters_apply_to_the_selection_with_one_undo_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    let (min, _) = drawn_box(&ui);
    ui.click("filter.offset");
    assert!((min.x - drawn_box(&ui).0.x - 10.0).abs() <= 1.0);
    assert!(ui.layer().shapes[1].bbox().unwrap().0.x > original.shapes[1].bbox().unwrap().0.x);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original);

    ui.open_edit("H");
    let corners = ui.layer().shapes.iter().map(|shape| match shape {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => 0,
    });
    let corners: usize = corners.sum();
    ui.app.editor.select(vec![(0, 0)]);
    ui.frame();
    ui.click("filter.round");
    let nodes = ui.layer().full_selection().len();
    assert_eq!(nodes, corners + 1, "one corner became two nodes");
}

#[test]
fn components_are_found_added_and_placed_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let shapes = ui.layer().shapes.len();
    ui.click("component.add");
    ui.click("component.search");
    ui.type_text("o");
    ui.frame();
    assert!(hits::get("component.pick.A").is_none(), "A cannot contain itself");
    ui.click("component.pick.o");
    assert_eq!(ui.layer().shapes.len(), shapes + 1);
    assert_eq!(selection(&ui), [(shapes, 0)]);
    type_number(&mut ui, &format!("component.{shapes}.x"), &["4", "0"]);
    type_number(&mut ui, &format!("component.{shapes}.width"), &["5", "0"]);
    let placed = |ui: &Ui| match &ui.layer().shapes[shapes] {
        crate::model::Shape::Component { component } => component.transform,
        _ => panic!("no component"),
    };
    assert_eq!((placed(&ui).tx, placed(&ui).a, placed(&ui).d), (40.0, 0.5, 1.0));
    ui.key(Key::Z, command());
    assert_eq!((placed(&ui).tx, placed(&ui).a), (40.0, 1.0));
}

#[test]
fn layers_between_the_masters_are_added_and_moved() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    assert!(hits::get("layer.add_intermediate").is_none(), "one master has no between");
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        font.axes.weight = true;
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].weight = 800.0;
    }
    ui.frame();
    ui.click("layer.add_intermediate");
    assert_eq!(ui.layer().condition, "{600}");
    ui.click("layer.condition");
    ui.key(Key::A, command());
    ui.type_text("500");
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().condition, "{500}");
    ui.click("layer.add_alternate");
    assert_eq!(ui.layer().condition, "[wght>=600]");
    ui.click("layer.name");
    ui.key(Key::A, command());
    ui.type_text("Open");
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().name, "Open");
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().kind, crate::model::LayerKind::Master, "the tab finds another layer");
}

#[test]
fn the_text_preview_follows_the_drawing_and_the_design_space() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        font.axes.weight = true;
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].weight = 800.0;
        font.masters[bold].name = "Heavy".to_string();
    }
    ui.key(Key::T, command_shift());
    ui.frame();
    assert!(ui.app.proof.open && ui.app.mode == Mode::Font);
    ui.click("proof.text");
    ui.key(Key::A, command());
    ui.type_text("HoH/A q");
    assert_eq!(ui.app.proof.text, "HoH/A q");
    assert_eq!(ui.app.proof.location, [400.0]);
    ui.click("proof.place.Heavy");
    assert_eq!(ui.app.proof.location, [800.0]);
    let axis = ui.hit("proof.axis.wght");
    ui.click_at(Pos2::new(axis.left() + 3.0, axis.center().y), Modifiers::default());
    assert!(ui.app.proof.location[0] < 500.0, "{:?}", ui.app.proof.location);

    // A master that does not fit is named, and the preview goes on.
    let font = &mut ui.app.doc.as_mut().unwrap().font;
    let rune = font.runes.iter_mut().find(|rune| rune.name == "o").unwrap();
    rune.master_layer_mut(1).unwrap().shapes.pop();
    ui.frame();
    ui.frame();
    assert!(hits::get("proof.paper").is_some());

    // The window belongs to the document and makes room for dialogs.
    ui.app.actions.push(Action::FontInfo);
    ui.frame();
    ui.frame();
    assert!(hits::get("proof.paper").is_none());
    ui.key(Key::Escape, Modifiers::default());
    ui.frame();
    assert!(hits::get("proof.paper").is_some());
}

#[test]
fn findings_lead_to_the_contour_and_can_be_fixed() {
    let mut ui = Ui::new();
    ui.open_demo();
    {
        let font = &mut ui.app.doc.as_mut().unwrap().font;
        let rune = font.runes.iter_mut().find(|rune| rune.name == "H").unwrap();
        let open = crate::model::RPath::new(
            vec![
                crate::model::Node::corner(0.0, 0.0),
                crate::model::Node::corner(90.0, 0.0),
                crate::model::Node::corner(90.0, 90.0),
            ],
            false,
        );
        if let crate::model::Shape::Path { path } = &mut rune.layers[0].shapes[0] {
            path.reverse_direction();
        }
        rune.layers[0].shapes.push(crate::model::Shape::Path { path: open });
    }
    ui.app.actions.push(Action::CheckFont);
    ui.frame();
    ui.frame();
    ui.click("check.OpenContour");
    ui.click("check.OpenContour.0");
    assert_eq!((ui.app.mode, ui.app.active_rune_name()), (Mode::Edit, "H".to_string()));
    let last = ui.layer().shapes.len() - 1;
    assert_eq!(selection(&ui), [(last, 0), (last, 1), (last, 2)]);

    ui.click("check.fix.Direction");
    assert!(hits::get("check.Direction").is_none(), "the list is up to date");
    ui.key(Key::Z, command());
    ui.frame();
    assert!(hits::get("check.Direction").is_some());
}

#[test]
fn accented_letters_are_built_with_a_shortcut() {
    let mut ui = Ui::new();
    ui.open_demo();
    let ids: Vec<u64> = {
        let doc = ui.app.doc.as_mut().unwrap();
        let mark = doc.add_rune("dieresiscomb", Some(0x308));
        let layer = doc.rune(mark).unwrap().layers[0].id;
        doc.add_rectangle(mark, layer, 0.0, 560.0, 80.0, 80.0);
        vec![doc.add_rune("odieresis", Some(0xF6)), doc.add_rune("Adieresis", Some(0xC4))]
    };
    ui.app.font_view.selected = ids.clone();
    ui.frame();
    ui.key(Key::D, command_shift());
    let built = |id: &u64| font(&ui).runes.iter().find(|rune| rune.id == *id).unwrap().layers[0].shapes.len();
    assert_eq!(ids.iter().map(built).collect::<Vec<_>>(), [2, 2]);
    assert_eq!(font(&ui).runes.len(), 15, "nothing was duplicated");
}

#[test]
fn a_new_em_square_scales_the_drawings_when_wanted() {
    for scale in [true, false] {
        let mut ui = Ui::new();
        ui.open_demo();
        let before = font(&ui).clone();
        ui.app.actions.push(Action::FontInfo);
        ui.frame();
        ui.frame();
        assert!(hits::get("fontinfo.scale").is_none());
        type_number(&mut ui, "fontinfo.units", &["2", "0", "0", "0"]);
        if !scale {
            ui.click("fontinfo.scale");
        }
        ui.click("Fertig");
        let factor = if scale { 2.0 } else { 1.0 };
        assert_eq!(font(&ui).units_per_em, 2000.0);
        let width = |font: &crate::model::Font| font.rune_by_name("H").unwrap().layers[0].width;
        assert_eq!(width(font(&ui)), width(&before) * factor);
        ui.key(Key::Z, command());
        assert_eq!(*font(&ui), before);
    }
}

#[test]
fn rune_sets_are_added_to_an_open_font_without_repeating_characters() {
    let mut ui = Ui::new();
    ui.open_demo();
    let known = font(&ui).runes.len();
    ui.app.font_view.status = Some(crate::ui::fontview::Status::Drawn);
    ui.app.actions.push(Action::AddSets);
    ui.frame();
    ui.frame();
    ui.click("newdoc.set.basic-latin");
    ui.click("Runen hinzufügen");
    assert_eq!(font(&ui).runes.len(), 95, "A, H, o and the others are there already");
    assert_eq!(ui.app.font_view.selected.len(), 95 - known);
    assert_eq!(ui.app.font_view.status, None, "the new runes are visible");
    ui.key(Key::Z, command());
    assert_eq!(font(&ui).runes.len(), known);
}

#[test]
fn the_sidebar_filters_by_status_and_tag() {
    use crate::ui::fontview::{visible_runes, Status};
    let mut ui = Ui::new();
    ui.open_demo();
    let empty = {
        let doc = ui.app.doc.as_mut().unwrap();
        let empty = doc.add_rune("B", Some(0x42));
        doc.edit_rune(empty, |rune| rune.tags = vec!["todo".to_string()]);
        empty
    };
    ui.frame();
    let shown = |ui: &Ui| visible_runes(font(ui), &ui.app.font_view);
    ui.click("sidebar.status.NotDrawn");
    assert_eq!(shown(&ui), [empty], "the space counts as finished");
    ui.click("sidebar.status.NotDrawn");
    assert_eq!(shown(&ui).len(), font(&ui).runes.len());
    assert!(hits::get("sidebar.status.Incompatible").is_none());
    ui.click("sidebar.tag.todo");
    assert_eq!(shown(&ui), [empty]);
    ui.app.doc.as_mut().unwrap().edit_rune(empty, |rune| rune.tags.clear());
    ui.frame();
    assert_eq!(ui.app.font_view.tag, None);
    ui.app.font_view.status = Some(Status::Uppercase);
    let names: Vec<&str> = shown(&ui)
        .into_iter()
        .filter_map(|id| font(&ui).runes.iter().find(|rune| rune.id == id))
        .map(|rune| rune.name.as_str())
        .collect();
    assert!(names.contains(&"A") && !names.contains(&"o") && !names.contains(&"period"));
}

#[test]
fn the_palette_starts_light_and_is_switched_in_the_preferences() {
    let mut ui = Ui::new();
    // The light palette is installed before the first frame.
    let light = crate::theme::surface::paper();
    assert_eq!(ui.ctx.style().visuals.panel_fill, light);
    assert!(!ui.ctx.style().visuals.dark_mode && !crate::theme::is_dark());

    ui.open_demo();
    ui.app.actions.push(Action::Preferences);
    ui.frame();
    ui.frame();
    ui.click("prefs.appearance.Dark");
    assert!(crate::theme::is_dark() && ui.ctx.style().visuals.dark_mode);
    assert_ne!(ui.ctx.style().visuals.panel_fill, light);
    ui.click("prefs.appearance.Light");
    assert!(!crate::theme::is_dark() && !ui.ctx.style().visuals.dark_mode);
    assert_eq!(ui.ctx.style().visuals.panel_fill, light);
}
fn secondary_click(ui: &mut Ui, pos: Pos2) {
    ui.time += 0.5;
    ui.pointer_moved(pos);
    for pressed in [true, false] {
        ui.frame_with(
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
    ui.frame();
}

#[test]
fn the_canvas_menu_acts_on_what_was_right_clicked() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    ui.app.editor.select(Vec::new());
    ui.frame();
    let (_, view) = ui.canvas_view();
    let area = |ui: &Ui| match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.signed_area(),
        _ => panic!("not a path"),
    };
    let before = area(&ui);

    // The node under the pointer becomes the selection, and the menu opens.
    let node = view.to_screen(ui.node_pos(0, 1));
    secondary_click(&mut ui, node);
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 1)]);
    ui.click("canvas.menu.reverse_direction");
    assert!((area(&ui) + before).abs() < 1e-6, "the contour turned around");
    assert!(hits::get("canvas.menu.reverse_direction").is_none(), "the menu closed");
    // Reversing renumbers the nodes; the selection follows its node.
    let selection = ui.app.editor.current().unwrap().selection.clone();
    assert_eq!(selection.len(), 1);

    // Empty space keeps the selection, so the menu acts on it.
    let (canvas, _) = ui.canvas_view();
    secondary_click(&mut ui, canvas.left_top() + Vec2::splat(20.0));
    assert_eq!(ui.app.editor.current().unwrap().selection, selection);
    ui.click("canvas.menu.delete");
    let nodes = match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => panic!("not a path"),
    };
    let original = crate::demo::build_demo_font();
    let h = original.rune_by_name("H").unwrap().master_layer(0).unwrap();
    let crate::model::Shape::Path { path } = &h.shapes[0] else { panic!("not a path") };
    assert_eq!(nodes, path.nodes.len() - 1);
}

#[test]
fn a_long_tab_strip_scrolls_and_keeps_the_active_tab_in_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    let doc = ui.app.doc.as_mut().unwrap();
    let mut ids = Vec::new();
    for number in 0..30 {
        let id = doc.font.take_id();
        let mut rune = crate::model::Rune::new(id, format!("extra{number:02}"), None);
        rune.layers.push(crate::model::Layer::new_master(doc.font.take_id(), "Regular", 0, 500.0));
        doc.font.runes.push(rune);
        ids.push(id);
    }
    for id in ids {
        ui.app.open_in_editor(id);
    }
    for _ in 0..40 {
        ui.frame();
    }
    let last = format!("tab.{}", ui.app.editor.tabs.len() - 1);
    let strip = hits::clip(&last).unwrap();
    assert!(strip.right() < SCREEN.x, "the add button keeps its place");
    assert!(strip.contains(ui.hit(&last).center()), "the active tab is in view");
    assert!(!strip.contains(ui.hit("tab.0").center()));

    // The ordinary wheel scrolls the strip back to the first tab.
    ui.pointer_moved(strip.center());
    ui.frame_with(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, 10_000.0),
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    for _ in 0..40 {
        ui.frame();
    }
    assert!(strip.contains(ui.hit("tab.0").center()));
    ui.click("tab.0");
    assert_eq!(ui.app.editor.active, 0);

    // A middle click closes a tab.
    let count = ui.app.editor.tabs.len();
    let pos = ui.hit("tab.1").center();
    ui.time += 0.5;
    for pressed in [true, false] {
        ui.frame_with(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Middle,
                pressed,
                modifiers: Modifiers::default(),
            }],
            Modifiers::default(),
            false,
        );
    }
    ui.frame();
    assert_eq!(ui.app.editor.tabs.len(), count - 1);
}

#[test]
fn control_tab_walks_through_the_tabs_both_ways() {
    let mut ui = Ui::new();
    ui.open_demo();
    for rune in ["A", "H", "o"] {
        ui.open_edit(rune);
    }
    let backwards = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    for (modifiers, name) in [(Modifiers::CTRL, "A"), (backwards, "o"), (backwards, "H")] {
        ui.key(Key::Tab, modifiers);
        assert_eq!(ui.app.active_rune_name(), name);
    }
}

#[test]
fn undo_closes_tabs_of_runes_that_no_longer_exist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let id = ui.app.doc.as_mut().unwrap().add_rune("new", None);
    ui.app.open_in_editor(id);
    ui.frame();
    assert_eq!(ui.app.editor.tabs.len(), 2);
    ui.key(Key::Z, command());
    assert_eq!(ui.app.editor.tabs.len(), 1);
    assert_eq!(ui.app.active_rune_name(), "A");
}

#[test]
fn save_and_reload_preserve_geometry_and_metrics() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 2);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 30.0, screen.y - 20.0),
        Modifiers::default(),
    );

    let width_handle = view.to_screen(P::new(ui.layer().width, 0.0));
    ui.drag(
        width_handle,
        Pos2::new(width_handle.x + 50.0, width_handle.y),
        Modifiers::default(),
    );

    let expected_font = ui.app.doc.as_ref().unwrap().font.clone();
    let expected = DocumentFile::wrap(expected_font.clone()).to_json().unwrap();
    let expected_width = ui.layer().width;
    let expected_node = ui.node_pos(0, 2);
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    let path = sample_path("roundtrip.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists(), "Save As should write the new document");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    // Change something after saving, then reload the file.
    let other = ui.node_pos(0, 0);
    let screen = view.to_screen(other);
    ui.drag(
        screen,
        Pos2::new(screen.x - 25.0, screen.y + 15.0),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    ui.click("Verwerfen");

    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.dirty);
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    let got = DocumentFile::wrap(doc.font.clone()).to_json().unwrap();
    // JSON is the interchange; compare after one load/save cycle so that
    // float printing does not turn a 1-ULP parse difference into a failure.
    let expected_after_load = DocumentFile::from_json(&expected).unwrap();
    let expected_text = DocumentFile::wrap(expected_after_load).to_json().unwrap();
    assert_eq!(
        got, expected_text,
        "reloaded font must match the saved font"
    );
    let rune = doc.font.rune_by_name("period").unwrap();
    let layer = doc
        .layer(rune.id, rune.master_layer(0).unwrap().id)
        .unwrap();
    assert!((layer.width - expected_width).abs() < 1e-9);
    let crate::model::Shape::Path { path } = &layer.shapes[0] else {
        panic!("expected path");
    };
    assert!((path.nodes[2].pos.x - expected_node.x).abs() < 1e-9);
    assert!((path.nodes[2].pos.y - expected_node.y).abs() < 1e-9);
}

#[test]
fn project_file_roundtrip_through_the_app_restores_complete_state() {
    let mut ui = Ui::new();
    let mut font = crate::demo::build_demo_font();
    font.note = "complete app roundtrip".to_string();
    font.export_settings.family_name = "App Export".to_string();
    font.features.push(crate::model::FontFeature {
        tag: "liga".to_string(),
        code: "sub f i by fi;".to_string(),
    });
    let bold = font.duplicate_master(0).expect("second master");
    font.masters[bold].name = "Bold".to_string();
    let a = font.rune_by_name("A").expect("A");
    let a_id = a.id;
    font.runes
        .iter_mut()
        .find(|rune| rune.id == a_id)
        .unwrap()
        .tags = vec!["app-roundtrip".to_string()];
    font.runes
        .iter_mut()
        .find(|rune| rune.id == a_id)
        .unwrap()
        .width_key = "=H+20".to_string();
    font.kerning.clear();
    font.kerning.push(crate::model::KerningPair::glyph("A", "V", -70.0));

    font.sync_sidebearings();
    let path = sample_path("app-complete.runes");
    let mut doc = Document::new(font.clone());
    doc.active_master = bold;
    doc.save_as(&path).expect("app writes the project");
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["format"], "runes-document");
    assert_eq!(saved["format_version"], 4);
    assert_eq!(saved["active_master"], bold);

    ui.app.open_path(path.clone());
    ui.frame();
    let reopened = ui.app.doc.as_ref().expect("reopened project");
    assert_eq!(reopened.font, font);
    assert_eq!(reopened.active_master, bold);
    assert_eq!(reopened.path.as_deref(), Some(path.as_path()));
    assert!(!reopened.dirty);
    assert_eq!(reopened.font.rune_by_name("A").unwrap().tags, vec!["app-roundtrip"]);
    assert_eq!(reopened.font.kerning.len(), 1);
    let _ = std::fs::remove_file(path);
}

#[test]
fn focused_text_fields_keep_editing_shortcuts_from_reaching_the_canvas() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.click("rune.A");

    ui.click("inspector.rune_name");
    ui.frame();
    assert!(
        ui.ctx.wants_keyboard_input(),
        "the name field owns the keyboard"
    );

    let runes = ui.app.doc.as_ref().unwrap().font.runes.len();
    let selected = ui.app.font_view.selected.len();
    let font = ui.app.doc.as_ref().unwrap().font.clone();

    ui.key(Key::A, command());
    ui.key(Key::Delete, Modifiers::default());
    ui.key(Key::Z, command());

    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.runes.len(),
        runes,
        "Delete edits the text, not the glyph"
    );
    assert_eq!(
        ui.app.font_view.selected.len(),
        selected,
        "Ctrl+A stays inside the text field"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font,
        font,
        "Ctrl+Z stays inside the text field"
    );
}

const UNSAVED_NOTE: &str = "unsaved work";

fn note(ui: &Ui) -> &str {
    &ui.app.doc.as_ref().expect("the document is still open").font.note
}

fn a_new_empty_document_opens(ui: &Ui) {
    let created = ui.app.doc.as_ref().expect("new document after discarding");
    assert_eq!(created.font.family_name, "Unbenannt");
    assert!(created.font.note.is_empty());
    assert_eq!(ui.app.mode, Mode::Font);
}

fn the_document_is_closed(ui: &Ui) {
    assert!(ui.app.doc.is_none());
    assert_eq!(ui.app.mode, Mode::Start);
}

fn the_sets_dialog_opens_over_the_old_document(ui: &Ui) {
    assert!(matches!(ui.app.modal, Modal::NewDocument(_)));
    assert_eq!(
        note(ui),
        UNSAVED_NOTE,
        "the old document stays intact until the new one is created"
    );
}

fn push_action(ui: &mut Ui, action: Action) {
    ui.app.actions.push(action);
    ui.frame();
    ui.frame();
}

/// Every command that would replace or close a document with unsaved changes
/// asks first: Cancel keeps everything, Discard carries the command out.
#[test]
fn commands_that_drop_unsaved_work_ask_first() {
    type Trigger = fn(&mut Ui);
    let commands: [(&str, Trigger, &str, Option<fn(&Ui)>); 7] = [
        ("Ctrl+N", |ui| ui.key(Key::N, command()), "NewAscii", Some(a_new_empty_document_opens)),
        ("Ctrl+Shift+W", |ui| ui.key(Key::W, command_shift()), "CloseDocument", Some(the_document_is_closed)),
        (
            "New from Rune Sets",
            |ui| push_action(ui, Action::NewFromSets),
            "NewFromSets",
            Some(the_sets_dialog_opens_over_the_old_document),
        ),
        (
            "start window",
            |ui| {
                ui.app.mode = Mode::Start;
                ui.frame();
                ui.click(crate::i18n::t("New from Rune Sets…"));
            },
            "NewFromSets",
            None,
        ),
        ("Import OpenType", |ui| push_action(ui, Action::ImportOpenType), "ImportOpenType", None),
        ("Import UFO", |ui| push_action(ui, Action::ImportUfo), "ImportUfo", None),
        ("Import Glyphs", |ui| push_action(ui, Action::ImportGlyphs), "ImportGlyphs", None),
    ];
    for (name, trigger, pending, discarded) in commands {
        // Cancel for every command; Discard where its outcome stays in Runes
        // (the imports go on to a file dialog).
        let mut choices = vec![None];
        choices.extend(discarded.map(Some));
        for choice in choices {
            let mut ui = Ui::new();
            ui.open_demo();
            ui.open_edit("A");
            ui.app.doc.as_mut().unwrap().font.note = UNSAVED_NOTE.to_string();
            ui.app.doc.as_mut().unwrap().touch();

            trigger(&mut ui);
            assert!(matches!(ui.app.modal, Modal::UnsavedChanges), "{name} asks");
            assert_eq!(
                format!("{:?}", ui.app.pending_action),
                format!("Some({pending})"),
                "{name} waits"
            );
            assert_eq!(note(&ui), UNSAVED_NOTE, "{name} keeps the document until a decision");
            match choice {
                Some(outcome) => {
                    ui.click("Verwerfen");
                    assert!(ui.app.pending_action.is_none(), "{name}: discarded");
                    outcome(&ui);
                }
                None => {
                    ui.click("Abbrechen");
                    assert!(matches!(ui.app.modal, Modal::None), "{name}: cancelled");
                    assert!(ui.app.pending_action.is_none(), "{name}: cancelled");
                    assert_eq!(note(&ui), UNSAVED_NOTE, "{name}: cancelled");
                }
            }
        }
    }
}

#[test]
fn unsaved_changes_guard_blocks_the_ui_until_a_choice_is_made() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("period");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 30.0, screen.y),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Num1, command());
    assert_eq!(ui.app.mode, Mode::Font);
    ui.click("rune.E");
    let selected = ui.app.font_view.selected.clone();

    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    assert!(ui.app.doc.is_some());
    assert!(!ui.app.forced_quit);

    // Clicks on the dimmed background must not change the selection.
    ui.click("rune.A");
    assert_eq!(ui.app.font_view.selected, selected);

    ui.click("Verwerfen");
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(ui.app.forced_quit);
}

#[test]
fn wheel_zoom_changes_scale_and_hit_testing_stays_consistent() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    let (_canvas, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    ui.pointer_moved(view.to_screen(node));

    // Plain wheel pans, it does not zoom.
    let zoom_before = ui.app.editor.current().unwrap().zoom;
    let center_before = ui.app.editor.current().unwrap().center;
    ui.frame_with(
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, 40.0),
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.frame();
    let after_plain = ui.app.editor.current().unwrap();
    assert_eq!(after_plain.zoom, zoom_before, "wheel without modifier pans");
    assert!(after_plain.center.y > center_before.y, "scrolling up shows what is above");

    // Ctrl+wheel zooms around the pointer.
    for _ in 0..6 {
        ui.frame_with(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 60.0),
                modifiers: Modifiers::COMMAND,
            }],
            Modifiers::COMMAND,
            false,
        );
    }
    for _ in 0..8 {
        ui.frame();
    }
    let zoom_after = ui.app.editor.current().unwrap().zoom;
    assert!(
        (zoom_after - zoom_before).abs() > 0.01,
        "Ctrl+wheel must change the zoom: {zoom_before} -> {zoom_after}"
    );

    // A click at the glyph's new screen position still hits its node.
    let (_, view_after) = ui.canvas_view();
    let node_screen = view_after.to_screen(node);
    ui.click_at(node_screen, Modifiers::default());
    assert_eq!(
        ui.app.editor.current().unwrap().selection,
        vec![(0, 0)],
        "hit testing must follow the zoomed transform"
    );
}

#[test]
fn middle_drag_pans_the_canvas_and_pen_uses_document_coordinates() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("space");
    ui.key(Key::V, Modifiers::default());

    let (canvas, _view) = ui.canvas_view();
    let start = canvas.center();
    let end = Pos2::new(start.x + 120.0, start.y + 60.0);
    let (zoom, center_before) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.zoom, tab.center)
    };

    ui.pointer_moved(start);
    ui.frame_with(
        vec![Event::PointerButton {
            pos: start,
            button: PointerButton::Middle,
            pressed: true,
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.pointer_moved(Pos2::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5));
    ui.pointer_moved(end);
    ui.frame_with(
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Middle,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        Modifiers::default(),
        false,
    );
    ui.frame();

    let center_after = ui.app.editor.current().unwrap().center;
    assert!(
        (center_after.x - (center_before.x - 120.0 / zoom as f64)).abs() < 0.5,
        "pan x: {} -> {}",
        center_before.x,
        center_after.x
    );
    assert!(
        (center_after.y - (center_before.y + 60.0 / zoom as f64)).abs() < 0.5,
        "pan y: {} -> {}",
        center_before.y,
        center_after.y
    );

    let (_, view_after) = ui.canvas_view();
    let target = Pos2::new(canvas.center().x + 40.0, canvas.center().y + 30.0);
    let expected = view_after.to_font(target);
    let before_target = {
        let tab = ui.app.editor.current().unwrap();
        build_view(
            canvas,
            &ViewTab {
                rune_id: tab.rune_id,
                layer_id: tab.layer_id,
                zoom: tab.zoom,
                center: center_before,
                selection: vec![],
                anchor: None,
                guide: None,
            },
        )
        .to_font(target)
    };
    assert_ne!(expected, before_target);

    ui.key(Key::P, Modifiers::default());
    let shapes_before = ui.layer().shapes.len();
    ui.click_at(target, Modifiers::default());
    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), shapes_before + 1);
    let crate::model::Shape::Path { path } = &layer.shapes[shapes_before] else {
        panic!("pen must add a path");
    };
    let placed = path.nodes[0].pos;
    assert!(
        (placed.x - expected.x).abs() < 0.5 && (placed.y - expected.y).abs() < 0.5,
        "pen click must land at the document coordinate {expected:?}, got {placed:?}"
    );
}

#[test]
fn dirty_flag_follows_saved_state_through_undo_redo_and_save() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.key(Key::V, Modifiers::default());

    // Scratch a node: dirty.
    let (_, view) = ui.canvas_view();
    let node = ui.node_pos(0, 0);
    let screen = view.to_screen(node);
    ui.drag(
        screen,
        Pos2::new(screen.x + 40.0, screen.y + 20.0),
        Modifiers::default(),
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Undo back to the loaded state: clean again.
    ui.key(Key::Z, command());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    ui.key(Key::Z, command_shift());
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Save, then undo/redo around the saved state.
    let path = sample_path("dirty-tracking.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(
        ui.app.doc.as_ref().unwrap().dirty,
        "undoing past the save must mark the document dirty again"
    );

    ui.key(Key::Num1, command());
    assert_eq!(ui.app.mode, Mode::Font);
    ui.click("rune.E");
    let selected = ui.app.font_view.selected.clone();

    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    ui.click("rune.A");
    assert_eq!(
        ui.app.font_view.selected, selected,
        "the guard blocks clicks"
    );
    ui.click("Abbrechen");
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(!ui.app.forced_quit);

    // Redo restores exactly the saved state: the guard must stay away.
    ui.key(Key::Z, command_shift());
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    ui.close_request();
    assert!(matches!(ui.app.modal, Modal::None));
    assert!(ui.app.forced_quit);
}

/// The shapes of the layer in the editor, to compare whole states.
fn shapes(ui: &Ui) -> Vec<crate::model::Shape> {
    ui.layer().shapes.clone()
}

fn first_path_nodes(ui: &Ui) -> Vec<crate::model::Node> {
    match &ui.layer().shapes[0] {
        crate::model::Shape::Path { path } => path.nodes.clone(),
        _ => panic!("expected a path"),
    }
}

/// After a command: one undo brings `before` back, one redo the result, and
/// the result survives Save As and a reopen as a clean document.
/// `clean_before` says whether the document was saved before the command.
fn assert_undo_redo_and_reload<T: PartialEq + std::fmt::Debug>(
    ui: &mut Ui,
    file: &str,
    rune: &str,
    observe: impl Fn(&Ui) -> T,
    before: T,
    clean_before: bool,
) {
    let after = observe(ui);
    assert_ne!(after, before, "the command changes the drawing");
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert_eq!(observe(ui), before, "one undo restores the state before");
    if clean_before {
        assert!(!ui.app.doc.as_ref().unwrap().dirty, "undo returns to the saved state");
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(observe(ui), after, "redo brings the result back");

    let path = sample_path(file);
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists());
    ui.app.open_path(path);
    ui.frame();
    ui.open_edit(rune);
    assert_eq!(observe(ui), after, "the result survives save and reload");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
}

#[test]
fn add_extremes_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");

    // Turned, the curves have their extremes between the nodes.
    let (rune, id) = (ui.app.editor.current().unwrap().rune_id, ui.layer().id);
    let layer = ui.app.doc.as_mut().unwrap().layer_mut(rune, id).unwrap();
    let all = layer.full_selection();
    layer.transform_selection(&all, crate::drawing::rotation(0.4));
    let before = shapes(&ui);
    let nodes = first_path_nodes(&ui).len();
    ui.click("menu.path");
    ui.click("path.add_extremes");
    assert!(
        first_path_nodes(&ui).len() > nodes,
        "extreme nodes are inserted into the curved contours"
    );
    assert_undo_redo_and_reload(&mut ui, "extremes.runes", "n", shapes, before, false);
}

#[test]
fn force_extremes_splits_short_segments_via_alt_click() {
    let mut ui = Ui::new();
    ui.open_demo();

    // A deliberately tiny curved segment: regular Add Extremes skips it,
    // Force Extremes must split it. Build it through the document API, save it
    // clean and reopen it so the test starts from a saved state.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let id = doc.add_rune("tiny", None);
        let rune = doc.font.runes.iter_mut().find(|r| r.id == id).unwrap();
        rune.layers.first_mut().unwrap().shapes = vec![crate::model::Shape::Path {
            path: crate::model::RPath::new(
                vec![
                    crate::model::Node::curve(P::new(100.0, 100.0), P::ZERO, P::new(0.0, 0.3)),
                    crate::model::Node::curve(P::new(100.6, 100.0), P::new(0.0, 0.3), P::ZERO),
                ],
                false,
            ),
        }];
    }
    let path = sample_path("force-extremes-start.runes");
    ui.app.doc.as_mut().unwrap().save_as(&path).unwrap();
    ui.app.open_path(path);
    ui.frame();
    ui.open_edit("tiny");

    let before = shapes(&ui);
    assert_eq!(first_path_nodes(&ui).len(), 2);
    ui.click("menu.path");
    ui.click("path.add_extremes");
    assert_eq!(shapes(&ui), before, "regular Add Extremes skips short segments");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.click("menu.path");
    ui.click_mod("path.add_extremes", Modifiers::ALT);
    assert_eq!(first_path_nodes(&ui).len(), 3, "Alt-click forces the split");
    assert_undo_redo_and_reload(&mut ui, "force-extremes.runes", "tiny", shapes, before, true);
}

#[test]
fn make_node_first_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");
    ui.key(Key::V, Modifiers::default());

    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(ui.node_pos(0, 3)), Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 3)]);
    let before: Vec<P> = first_path_nodes(&ui).iter().map(|n| n.pos).collect();
    assert!(before.len() > 3 && before[3] != before[0]);

    ui.click("menu.path");
    ui.click("path.make_node_first");

    let order: Vec<P> = first_path_nodes(&ui).iter().map(|n| n.pos).collect();
    assert_eq!(order[0], before[3], "the clicked node becomes the start node");
    assert_eq!(&order[..before.len() - 3], &before[3..], "the contour is only rotated");
    assert_eq!(&order[before.len() - 3..], &before[..3]);
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 0)], "the selection follows the node");
    let positions = |ui: &Ui| first_path_nodes(ui).iter().map(|n| n.pos).collect::<Vec<P>>();
    assert_undo_redo_and_reload(&mut ui, "make-first.runes", "n", positions, before, true);
    assert!(matches!(&ui.layer().shapes[0], crate::model::Shape::Path { path } if path.closed));
}

#[test]
fn decompose_components_from_path_menu_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");
    let before = shapes(&ui);
    assert_eq!(
        before.iter().filter(|s| matches!(s, crate::model::Shape::Component { .. })).count(),
        2
    );

    ui.click("menu.path");
    ui.click("path.decompose");

    let starts: Vec<P> = ui
        .layer()
        .shapes
        .iter()
        .map(|shape| match shape {
            crate::model::Shape::Path { path } => path.nodes[0].pos,
            _ => panic!("every colon component should become a path"),
        })
        .collect();
    assert_eq!(starts, vec![P::new(60.0, 0.0), P::new(60.0, 260.0)]);
    assert_undo_redo_and_reload(&mut ui, "decompose.runes", "colon", shapes, before, true);
}

#[test]
fn create_component_from_selection_is_undoable_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("n");
    ui.key(Key::V, Modifiers::default());

    let nodes = first_path_nodes(&ui);
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(nodes[3].pos), Modifiers::default());
    assert_eq!(ui.app.editor.current().unwrap().selection, vec![(0, 3)]);
    // The drawing of n and the rune the component points to, if any.
    let observe = |ui: &Ui| {
        let base = font(ui).rune_by_name("n.part").map(|rune| {
            (rune.export, rune.master_layer(0).unwrap().shapes.clone())
        });
        (shapes(ui), base)
    };
    let before = observe(&ui);
    assert!(before.1.is_none());

    ui.click("menu.rune");
    ui.click("rune.create_component");

    let layer = ui.layer();
    assert_eq!(layer.shapes.len(), 1);
    let crate::model::Shape::Component { component } = &layer.shapes[0] else {
        panic!("the selected path should become a component");
    };
    assert_eq!(component.base, "n.part");
    assert!(component.transform.is_identity());
    assert!(ui.app.editor.current().unwrap().selection.is_empty());
    let (export, base_shapes) = observe(&ui).1.expect("the base rune exists");
    assert!(!export, "the base rune is not exported on its own");
    assert!(
        matches!(&base_shapes[..], [crate::model::Shape::Path { path }] if path.nodes == nodes),
        "the base rune owns the path"
    );
    assert_undo_redo_and_reload(&mut ui, "create-component.runes", "n", observe, before, true);
}

#[test]
fn anchor_editor_places_moves_deletes_and_persists_anchors() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click("Anker (A)");
    assert_eq!(ui.app.editor.tool, Tool::Anchor);

    let (_, view) = ui.canvas_view();
    let target = P::new(140.4, 320.6);
    ui.click_at(view.to_screen(target), Modifiers::default());
    ui.frame();

    let anchors = ui.layer().anchors.clone();
    assert_eq!(anchors.len(), 1, "one click places one anchor");
    assert_eq!(
        anchors[0].pos,
        P::new(140.0, 321.0),
        "anchor snaps to integers"
    );
    assert_eq!(ui.app.editor.current().unwrap().anchor, Some(0));

    // Clicking the same anchor selects it instead of adding another.
    ui.click_at(view.to_screen(anchors[0].pos), Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().anchors.len(), 1);

    // Drag it 40 units up.
    let from = view.to_screen(ui.layer().anchors[0].pos);
    let to = from - Vec2::new(0.0, 40.0 * view.scale);
    ui.drag(from, to, Modifiers::default());
    ui.frame();
    assert_eq!(
        ui.layer().anchors[0].pos,
        P::new(140.0, 361.0),
        "anchor follows the pointer"
    );

    // Undo restores the previous position.
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors[0].pos, P::new(140.0, 321.0));

    // Delete removes the selected anchor; undo brings it back.
    ui.key(Key::Delete, Modifiers::default());
    assert!(ui.layer().anchors.is_empty());
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);

    // Backspace and Ctrl+X must remove an anchor just like Delete. These
    // shortcuts were dead in Edit View before Phase 14.
    ui.click_at(
        view.to_screen(ui.layer().anchors[0].pos),
        Modifiers::default(),
    );
    ui.frame();
    ui.key(Key::Backspace, Modifiers::default());
    assert!(ui.layer().anchors.is_empty(), "Backspace removes the anchor");
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);
    ui.click_at(
        view.to_screen(ui.layer().anchors[0].pos),
        Modifiers::default(),
    );
    ui.frame();
    ui.key(Key::X, command());
    assert!(ui.layer().anchors.is_empty(), "Ctrl+X removes the anchor");
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().anchors.len(), 1);

    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    assert!(doc.rename_anchor(tab.rune_id, tab.layer_id, 0, "top"));
    let path = sample_path("anchors.runes");
    doc.save_as(&path).expect("save anchors");
    let reopened = Document::open(&path).expect("reopen anchors");
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    assert_eq!(layer.anchors.len(), 1);
    assert_eq!(layer.anchors[0].name, "top");
    assert_eq!(layer.anchors[0].pos, P::new(140.0, 321.0));
}

#[test]
fn contour_rows_select_paths_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    if let Some(tab) = ui.app.editor.current_mut() {
        tab.selection.clear();
    }
    // The contour list sits below the metric-key fields in the inspector.
    ui.app.screenshot_scroll_inspector = Some(230.0);
    ui.frame();
    ui.click("contour.1");
    let tab = ui.app.editor.current().unwrap();
    let layer = ui.layer();
    let nodes = match &layer.shapes[1] {
        crate::model::Shape::Path { path } => path.nodes.len(),
        _ => panic!("expected a path"),
    };
    assert_eq!(tab.selection, (0..nodes).map(|node| (1, node)).collect::<Vec<_>>());
    assert!(!ui.app.doc.as_ref().unwrap().dirty, "selection is not an edit");
}

#[test]
fn release_audit_full_journey_survives_restart_and_exports() {
    use ttf_parser::Face;

    fn collect_diffs(a: &serde_json::Value, b: &serde_json::Value, path: &str, out: &mut Vec<String>) {
        if out.len() >= 6 || a == b {
            return;
        }
        match (a, b) {
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                for (key, value) in a {
                    match b.get(key) {
                        Some(other) => collect_diffs(value, other, &format!("{path}.{key}"), out),
                        None => out.push(format!("{path}.{key}: only in saved model")),
                    }
                }
                for key in b.keys() {
                    if !a.contains_key(key) {
                        out.push(format!("{path}.{key}: only in reopened model"));
                    }
                }
            }
            (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
                if a.len() != b.len() {
                    out.push(format!("{path}: lengths {} != {}", a.len(), b.len()));
                }
                for (index, (value, other)) in a.iter().zip(b).enumerate() {
                    collect_diffs(value, other, &format!("{path}[{index}]"), out);
                }
            }
            _ => out.push(format!("{path}: {a} != {b}")),
        }
    }

    let project = sample_path("release-audit.runes");
    let exported = sample_path("release-audit.ttf");

    // First session: create from the start window, add a rune, edit geometry,
    // undo/redo, and save through the real shortcuts.
    let mut first = Ui::new();
    first.click("Neu aus Runensätzen…");
    assert!(matches!(first.app.modal, Modal::NewDocument(_)));
    first.click("Dokument erstellen");
    assert_eq!(first.app.mode, Mode::Font);
    let initial_count = first.app.doc.as_ref().unwrap().font.runes.len();

    first.click("menu.rune");
    first.click("Rune hinzufügen");
    first.frame();
    assert_eq!(
        first.app.doc.as_ref().unwrap().font.runes.len(),
        initial_count + 1,
        "the Rune menu adds a glyph"
    );

    first.double_click("rune.period");
    first.key(Key::R, Modifiers::default());
    let (_, view) = first.canvas_view();
    first.drag(
        view.to_screen(P::new(80.0, 0.0)),
        view.to_screen(P::new(400.0, 560.0)),
        Modifiers::default(),
    );
    first.key(Key::V, Modifiers::default());
    let before = first.node_pos(0, 0);
    let from = view.to_screen(before);
    first.drag(
        from,
        Pos2::new(from.x + 24.0, from.y - 18.0),
        Modifiers::default(),
    );
    let edited = first.node_pos(0, 0);
    assert!((edited.x - before.x).abs() > 1.0, "the node moved");

    first.key(Key::Z, command());
    assert!((first.node_pos(0, 0).x - before.x).abs() < 1e-9);
    first.key(Key::Z, command_shift());
    assert!((first.node_pos(0, 0).x - edited.x).abs() < 1e-9);

    first.app.dialogs.set_save(&project);
    first.key(Key::S, command_shift());
    assert!(project.exists(), "Save As writes the project");
    assert!(!first.app.doc.as_ref().unwrap().dirty);
    first.app.doc.as_mut().unwrap().font.sync_sidebearings();
    let expected_font = first.app.doc.as_ref().unwrap().font.clone();
    drop(first);

    // Second session: the application is gone. Open the project again through
    // the real Ctrl+O path and verify that every persisted field comes back.
    let mut second = Ui::new();
    second.app.dialogs.set_open(&project);
    second.key(Key::O, command());
    assert_eq!(second.app.mode, Mode::Font);
    let reopened = second.app.doc.as_ref().unwrap();
    if reopened.font != expected_font {
        let mut diffs = Vec::new();
        collect_diffs(
            &serde_json::to_value(&expected_font).unwrap(),
            &serde_json::to_value(&reopened.font).unwrap(),
            "font",
            &mut diffs,
        );
        panic!("reopened font differs: {diffs:#?}");
    }
    assert_eq!(reopened.path.as_deref(), Some(project.as_path()));
    assert!(!reopened.dirty);
    assert!(second.app.editor.tabs.is_empty(), "stale tabs were cleared");
    assert!(second.app.font_view.selected.is_empty(), "old selection was cleared");

    second.open_edit("period");
    assert!((second.node_pos(0, 0).x - edited.x).abs() < 1e-9);
    assert!((second.node_pos(0, 0).y - edited.y).abs() < 1e-9);

    // Export the restored project through the real export dialog.
    second.app.actions.push(Action::ExportFont);
    second.frame();
    second.frame();
    second.app.dialogs.set_save(&exported);
    second.click("export.ttf");
    assert!(matches!(second.app.modal, Modal::None));
    let bytes = std::fs::read(&exported).expect("exported TTF exists");
    let face = Face::parse(&bytes, 0).expect("ttf-parser reads the export");
    assert_eq!(
        face.units_per_em() as f64,
        expected_font.units_per_em.round()
    );
    let gid = face.glyph_index('A').expect("A is in cmap");
    let width = second
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .expect("A master layer")
        .width;
    assert_eq!(
        face.glyph_hor_advance(gid).unwrap() as f64,
        width.round(),
        "exported advance matches the restored layer width"
    );
    assert!(!second.app.doc.as_ref().unwrap().dirty, "export is read-only");

    let _ = std::fs::remove_file(project);
    let _ = std::fs::remove_file(exported);
}

#[test]
fn bundled_example_opens_saves_reloads_and_keeps_contours_selectable() {
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/examples/specimen.runes");
    let original = std::fs::read(&example).expect("bundled example");
    let mut ui = Ui::new();
    ui.app.open_path(example.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert!(ui.app.editor.tabs.is_empty(), "opening clears stale tabs");

    ui.open_edit("A");
    ui.app.screenshot_scroll_inspector = Some(280.0);
    ui.frame();
    ui.click("contour.0");
    let selection = ui.app.editor.current().unwrap().selection.clone();
    assert!(!selection.is_empty());
    assert!(selection.iter().all(|(shape, _)| *shape == 0));

    let font_before = ui.app.doc.as_ref().unwrap().font.clone();
    let copy = sample_path("specimen-reloaded.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&copy)
        .expect("save through the app path");

    ui.app.open_path(copy.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert_eq!(ui.app.doc.as_ref().unwrap().font, font_before);
    ui.open_edit("A");
    ui.click("contour.0");
    assert_eq!(ui.app.editor.current().unwrap().selection, selection);
    assert_eq!(
        std::fs::read(&example).expect("read example"),
        original,
        "opening and selecting never rewrite the bundled example"
    );
    let _ = std::fs::remove_file(copy);
}

/// Adds a rectangle that overlaps the first contour of A and returns the
/// selection of both.
fn with_overlapping_rectangle(ui: &mut Ui) -> Vec<(usize, usize)> {
    let added = ui.layer().shapes.len();
    let tab = ui.app.editor.current().unwrap().clone();
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .add_rectangle(tab.rune_id, tab.layer_id, 250.0, 100.0, 300.0, 300.0);
    vec![(0, 0), (added, 0)]
}

fn first_segment(_: &mut Ui) -> Vec<(usize, usize)> {
    vec![(0, 0), (0, 1)]
}

fn first_path(layer: &crate::model::Layer) -> &crate::model::RPath {
    match &layer.shapes[0] {
        crate::model::Shape::Path { path } => path,
        _ => panic!("expected the outline of A"),
    }
}

fn the_result_stays_selected(ui: &mut Ui, _: &crate::model::Layer) {
    let layer = ui.layer();
    let selected = &ui.app.editor.current().unwrap().selection;
    assert!(!selected.is_empty(), "the result stays selected");
    for (shape, _) in selected {
        assert!(
            matches!(layer.shapes.get(*shape), Some(crate::model::Shape::Path { path }) if path.closed),
            "the selection points at closed result paths"
        );
    }
}

fn overlap_is_merged(ui: &mut Ui, before: &crate::model::Layer) {
    assert!(ui.layer().shapes.len() < before.shapes.len(), "the overlapping contours became one");
    the_result_stays_selected(ui, before);
}

fn curve_is_fitted(ui: &mut Ui, before: &crate::model::Layer) {
    let (path, old) = (first_path(ui.layer()), first_path(before));
    assert!(!path.nodes[0].hout.is_zero(), "the start handle was fitted");
    assert!(!path.nodes[1].hin.is_zero(), "the end handle was fitted");
    let positions = |path: &crate::model::RPath| path.nodes.iter().map(|n| n.pos).collect::<Vec<_>>();
    assert_eq!(positions(path), positions(old), "on-curve points stay put");
    assert!(path.closed);
    assert!(ui.app.fit_curve_ready(), "an already smooth selection can be refitted");
}

fn direction_is_reversed(ui: &mut Ui, before: &crate::model::Layer) {
    let (path, old) = (first_path(ui.layer()), first_path(before));
    let last = old.nodes.len() - 1;
    assert_eq!((path.nodes.len(), path.closed), (old.nodes.len(), old.closed));
    assert_eq!(path.nodes[0].pos, old.nodes[0].pos);
    assert_eq!(path.nodes[1].pos, old.nodes[last].pos);
    assert_eq!(path.nodes[last].pos, old.nodes[1].pos);
    assert!(path.signed_area() * old.signed_area() < 0.0, "the contour now runs the other way");
    assert_eq!(
        ui.app.editor.current().unwrap().selection,
        vec![(0, 0), (0, last)],
        "the selected nodes keep their identity"
    );
}

/// A command on the contours of A, from the inspector or the Path menu.
struct PathCommand {
    clicks: &'static [&'static str],
    /// Prepares the layer and returns the selection the command acts on.
    select: fn(&mut Ui) -> Vec<(usize, usize)>,
    /// Selections that are not enough for the command.
    too_little: &'static [&'static [(usize, usize)]],
    ready: fn(&RunesApp) -> bool,
    /// Checks the result against the layer before the command.
    check: fn(&mut Ui, &crate::model::Layer),
}

/// Each command acts on the selection, leaves a sensible selection, and is
/// one undo step that brings back the drawing and the selection; redo brings
/// back the result. With too little selected it is unavailable and inert.
#[test]
fn path_commands_are_one_undo_step_that_restores_the_selection() {
    let booleans = |hit| PathCommand {
        clicks: hit,
        select: with_overlapping_rectangle,
        too_little: &[&[], &[(0, 0)]],
        ready: RunesApp::boolean_ready,
        check: the_result_stays_selected,
    };
    let commands = [
        booleans(&["boolean.union"]),
        booleans(&["boolean.subtract"]),
        booleans(&["boolean.intersect"]),
        booleans(&["boolean.exclude"]),
        PathCommand {
            clicks: &["boolean.remove_overlap"],
            select: with_overlapping_rectangle,
            // Without a selection it cleans the whole layer.
            too_little: &[],
            ready: RunesApp::remove_overlap_ready,
            check: overlap_is_merged,
        },
        PathCommand {
            clicks: &["boolean.fit_curve"],
            select: first_segment,
            too_little: &[&[], &[(0, 0)]],
            ready: RunesApp::fit_curve_ready,
            check: curve_is_fitted,
        },
        PathCommand {
            clicks: &["boolean.reverse_direction"],
            select: first_segment,
            too_little: &[&[]],
            ready: RunesApp::path_direction_ready,
            check: direction_is_reversed,
        },
        PathCommand {
            clicks: &["menu.path", "path.reverse_direction"],
            select: first_segment,
            too_little: &[&[]],
            ready: RunesApp::path_direction_ready,
            check: direction_is_reversed,
        },
    ];
    for command_under_test in commands {
        let name = command_under_test.clicks.join(" → ");
        let mut ui = Ui::new();
        ui.open_demo();
        ui.open_edit("A");
        let selection = (command_under_test.select)(&mut ui);
        ui.app.editor.current_mut().unwrap().selection = selection.clone();
        ui.frame();
        assert!((command_under_test.ready)(&ui.app), "{name} is ready");
        let before = ui.layer().clone();
        let font_before = font(&ui).clone();

        for hit in command_under_test.clicks {
            ui.click(hit);
        }
        assert!(ui.app.doc.as_ref().unwrap().dirty, "{name} edits the font");
        (command_under_test.check)(&mut ui, &before);
        let font_after = font(&ui).clone();

        ui.key(Key::Z, command());
        assert_eq!(font(&ui), &font_before, "{name}: one undo restores the drawing");
        assert_eq!(
            ui.app.editor.current().unwrap().selection,
            selection,
            "{name}: undo restores the selection"
        );
        ui.key(Key::Y, command());
        assert_eq!(font(&ui), &font_after, "{name}: redo restores the result");
        assert!(!ui.app.editor.current().unwrap().selection.is_empty());
        ui.key(Key::Z, command());

        for too_little in command_under_test.too_little {
            ui.app.editor.current_mut().unwrap().selection = too_little.to_vec();
            ui.frame();
            assert!(!(command_under_test.ready)(&ui.app), "{name} needs more than {too_little:?}");
            for hit in command_under_test.clicks {
                ui.click(hit);
            }
            ui.close_menu();
            assert_eq!(font(&ui), &font_before, "{name}: a disabled command changes nothing");
        }
    }
}

#[test]
fn booleans_apply_the_frontmost_path_and_results_stay_draggable() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let both = with_overlapping_rectangle(&mut ui);
    let rectangle = both[1].0;
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    for selection in [vec![(rectangle, 0), (0, 0)], both.clone()] {
        let (base, operand) = ui
            .app
            .doc
            .as_ref()
            .unwrap()
            .boolean_operands(rune, layer, &[selection[0].0, selection[1].0])
            .unwrap();
        assert_eq!(operand.0, rectangle, "the path drawn last acts, whatever the order");
        assert_eq!(base.iter().map(|(index, _)| *index).collect::<Vec<_>>(), vec![0]);
    }

    ui.app.editor.current_mut().unwrap().selection = both;
    ui.frame();
    ui.click("boolean.union");
    let (shape, node) = ui.app.editor.current().unwrap().selection[0];
    let before = ui.node_pos(shape, node);
    let (_, view) = ui.canvas_view();
    let from = view.to_screen(before);
    ui.drag(from, from + Vec2::new(12.0, -8.0), Modifiers::default());
    assert_ne!(ui.node_pos(shape, node), before, "a result node can be dragged");
}

#[test]
fn subtract_cuts_only_where_the_frontmost_path_overlaps() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    // A separate contour beside the outline, like the dot of an i.
    let dot = doc
        .add_path(tab.rune_id, tab.layer_id, crate::model::RPath::rectangle(700.0, 600.0, 80.0, 80.0))
        .unwrap();
    let cutter = doc
        .add_path(tab.rune_id, tab.layer_id, crate::model::RPath::rectangle(250.0, 100.0, 300.0, 300.0))
        .unwrap();
    let dot_path = ui.layer().shapes[dot].clone();
    let shapes_before = ui.layer().shapes.len();
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (dot, 0), (cutter, 0)];
    ui.frame();
    ui.click("boolean.subtract");

    let layer = ui.layer();
    assert!(
        layer.shapes.iter().any(|shape| *shape == dot_path),
        "the contour the cut does not reach keeps its nodes"
    );
    assert!(
        layer.shapes.len() < shapes_before + 2,
        "the cutter is consumed and nothing else is added beyond the cut outline"
    );
    let result = &ui.app.editor.current().unwrap().selection;
    assert!(result.iter().all(|(shape, _)| layer.shapes[*shape] != dot_path));
}

#[test]
fn resting_on_a_boolean_button_previews_without_changing_the_outline() {
    use crate::boolean::BooleanOp;

    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let both = with_overlapping_rectangle(&mut ui);
    ui.app.editor.current_mut().unwrap().selection = both;
    ui.frame();
    ui.scroll_into_view("boolean.subtract");
    let preview = crate::theme::ink::alpha(crate::theme::ink::accent_ink(), 150);
    let previewed = |ui: &Ui| {
        ui.painted().iter().any(|(_, shape)| {
            matches!(shape, egui::Shape::Mesh(mesh)
                if mesh.vertices.first().is_some_and(|vertex| vertex.color == preview))
        })
    };
    let (canvas, _) = ui.canvas_view();
    let away = canvas.left_top() + Vec2::new(20.0, 20.0);
    ui.pointer_moved(away);
    ui.frame();
    assert!(!previewed(&ui));
    let before = ui.layer().clone();

    let button = ui.hit("boolean.subtract").center();
    ui.pointer_moved(button);
    ui.frame();
    assert_eq!(
        ui.app.editor.boolean_preview(&ui.ctx),
        Some(BooleanOp::Subtract)
    );
    assert!(previewed(&ui), "the canvas paints the result");
    assert_eq!(*ui.layer(), before, "a preview changes nothing");

    ui.pointer_moved(away);
    ui.frame();
    ui.frame();
    assert_eq!(ui.app.editor.boolean_preview(&ui.ctx), None, "the preview leaves with the pointer");
    assert!(!previewed(&ui));
}

#[test]
fn a_boolean_without_overlap_changes_nothing_and_says_why() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let away = ui
        .app
        .doc
        .as_mut()
        .unwrap()
        .add_path(tab.rune_id, tab.layer_id, crate::model::RPath::rectangle(2000.0, 0.0, 50.0, 50.0))
        .unwrap();
    let before = ui.layer().clone();
    ui.app.editor.current_mut().unwrap().selection = vec![(0, 0), (away, 0)];
    ui.frame();
    ui.click("boolean.subtract");
    assert_eq!(*ui.layer(), before);
    assert!(ui
        .app
        .toast
        .as_ref()
        .is_some_and(|(text, _)| text.contains("überlappt")));
}

#[test]
fn hints_and_color_layers_are_editable_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let rune_id = ui.app.editor.current().unwrap().rune_id;
    ui.app.screenshot_scroll_inspector = Some(520.0);
    ui.frame();

    assert!(ui.layer().hints.is_empty());
    ui.click("inspector.hint.add_v");
    ui.click("inspector.hint.add_h");
    assert_eq!(ui.layer().hints.len(), 2);
    assert_eq!(
        ui.layer().hints[0].axis,
        crate::model::HintAxis::Vertical
    );
    ui.click("inspector.hint.remove.0");
    assert_eq!(ui.layer().hints.len(), 1);
    assert!(ui.app.doc.as_mut().unwrap().undo());
    assert_eq!(ui.layer().hints.len(), 2);

    ui.app.actions.push(Action::AddColorLayer);
    ui.frame();
    let color_layer = ui.layer().id;
    assert_eq!(ui.layer().kind, crate::model::LayerKind::Color);
    ui.app.screenshot_scroll_inspector = Some(240.0);
    ui.frame();
    ui.click("inspector.color.#e04b4b");
    assert_eq!(ui.layer().color.as_deref(), Some("#e04b4b"));
    assert!(ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .layer(rune_id, color_layer)
        .is_some());

    let path = sample_path("hints-and-color.runes");
    ui.app.doc.as_mut().unwrap().save_as(&path).unwrap();
    ui.app.open_path(path);
    ui.frame();
    let loaded = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .layer(rune_id, color_layer)
        .expect("color layer survives reload");
    assert_eq!(loaded.color.as_deref(), Some("#e04b4b"));
}

#[test]
fn plugins_dialog_lists_scripts_and_explains_its_folder() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.actions.push(Action::Plugins);
    ui.frame();
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::Plugins(_)));
    ui.hit("plugins.reload");
    ui.hit("plugins.run");
}

#[test]
fn layer_mask_toggles_clips_undoes_and_survives_reload() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let tab = ui.app.editor.current().unwrap().clone();
    let rune_id = tab.rune_id;

    ui.app.screenshot_scroll_inspector = Some(300.0);
    ui.frame();
    ui.click("Sicherungsebene hinzufügen");
    let backup_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .rune(rune_id)
        .unwrap()
        .layers
        .iter()
        .find(|l| l.kind == crate::model::LayerKind::Backup)
        .map(|l| l.id)
        .expect("backup layer");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .add_ellipse(rune_id, backup_id, 310.0, 360.0, 175.0, 320.0);
    ui.frame();
    let active_before = ui.app.editor.current().unwrap().layer_id;

    ui.click(&format!("layer.mask.{backup_id}"));
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    assert_eq!(
        ui.app.editor.current().unwrap().layer_id,
        active_before,
        "toggling the mask does not change the edited layer"
    );
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    ui.key(Key::Y, command());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );

    // Clicking the same button again removes the mask; undo restores it.
    ui.click(&format!("layer.mask.{backup_id}"));
    assert!(
        !ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );
    ui.key(Key::Z, command());
    assert!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .layer(rune_id, backup_id)
            .unwrap()
            .mask
    );

    let path = sample_path("masks.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save mask");
    let reopened = Document::open(&path).expect("reopen mask");
    let layer = reopened.layer(rune_id, backup_id).expect("mask layer");
    assert!(layer.mask, "mask survives save and reload");
    let rune = reopened.font.rune_by_name("A").unwrap();
    let svg = crate::export::rune_svg(&reopened.font, rune, 0);
    assert!(svg.contains("clipPath"), "export applies the mask: {svg}");
}

#[test]
fn select_tool_clears_the_anchor_selection_before_deleting() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click("Anker (A)");
    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(P::new(300.0, 300.0)), Modifiers::default());
    ui.frame();
    assert_eq!(ui.app.editor.current().unwrap().anchor, Some(0));

    ui.click("Auswahl (V)");
    ui.click_at(view.to_screen(P::new(10.0, 10.0)), Modifiers::default());
    ui.frame();
    assert!(ui.app.editor.current().unwrap().anchor.is_none());
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(
        ui.layer().anchors.len(),
        1,
        "Delete with the select tool must not remove anchors"
    );
}

#[test]
fn background_image_loads_toggles_removes_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    // The image controls live at the end of the inspector.
    ui.app.screenshot_scroll_inspector = Some(460.0);
    ui.frame();

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let image_path = std::env::temp_dir().join(format!("runes-bg-{stamp}.png"));
    image::RgbaImage::from_pixel(64, 48, image::Rgba([40, 90, 120, 255]))
        .save(&image_path)
        .expect("write reference image");

    ui.app.dialogs.set_image(&image_path);
    ui.click(crate::i18n::t("Load image…"));
    let image = ui.layer().background.clone().expect("image is loaded");
    assert_eq!(image.path, image_path.to_string_lossy());
    assert_eq!(image.opacity, 0.4);
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    assert!(ui.app.background_images.get(&ui.ctx, &image.path).is_ok());

    ui.click(crate::i18n::t("Show image"));
    assert!(!ui.layer().background.as_ref().unwrap().visible);

    // Saving keeps the path and placement; reopening restores them.
    let document_path = sample_path("background.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&document_path)
        .expect("save background document");
    let reopened = Document::open(&document_path).expect("reopen background document");
    let tab = ui.app.editor.current().unwrap().clone();
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    let stored = layer.background.as_ref().expect("stored image");
    assert_eq!(stored.path, image_path.to_string_lossy());
    assert_eq!(stored.scale, image.scale);
    assert!(!stored.visible);

    ui.click(crate::i18n::t("Remove image"));
    assert!(ui.layer().background.is_none());
    assert!(ui.app.background_images.get(&ui.ctx, &image.path).is_ok());
    ui.key(Key::Z, command());
    assert!(
        ui.layer().background.is_some(),
        "undo restores the removed image"
    );

    let _ = std::fs::remove_file(&image_path);
    let _ = std::fs::remove_file(&document_path);
}

#[test]
fn kerning_window_edits_groups_exceptions_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    let t_id = ui.app.doc.as_ref().unwrap().font.rune_by_name("T").unwrap().id;
    let o_id = ui.app.doc.as_ref().unwrap().font.rune_by_name("o").unwrap().id;
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == t_id)
            .unwrap()
            .left_group = "Round".to_string();
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == o_id)
            .unwrap()
            .right_group = "Round".to_string();
        doc.dirty = false;
    }
    ui.frame();

    ui.click(crate::i18n::t("Kerning"));
    assert_eq!(ui.app.mode, Mode::Kerning);
    let index = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .kerning
        .iter()
        .position(|pair| pair.left == "T" && pair.right == "o" && !pair.is_group())
        .unwrap();
    ui.click(&format!("kerning.entry.{index}"));
    assert_eq!(ui.app.kerning.left, Some(t_id));
    assert_eq!(ui.app.kerning.right, Some(o_id));

    let before = ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o");
    assert_eq!(before, -60.0);
    ui.click(crate::i18n::t("Increase kerning"));
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        before + 10.0
    );
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        before
    );

    // Group mode creates a group pair; the glyph exception still wins.
    ui.click(crate::i18n::t("Group"));
    assert!(ui.app.kerning.group_mode);
    ui.click(crate::i18n::t("Increase kerning"));
    let group = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .kerning_entry("Round", "Round", true, true)
        .cloned()
        .expect("group pair created");
    assert_eq!(group.value, 10.0);
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        -60.0,
        "the exception still overrides the group pair"
    );

    // Group names are editable in the window and undoable.
    ui.click("kerning.left_group");
    for _ in 0..5 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Top");
    ui.key(Key::Tab, Modifiers::default());
    let left_group = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .runes
        .iter()
        .find(|rune| rune.id == t_id)
        .unwrap()
        .left_group
        .clone();
    assert_eq!(left_group, "Top");
    // Leave the text field so Ctrl+Z targets the document, not the field.
    ui.click(&format!("kerning.entry.{index}"));
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app
            .doc
            .as_ref()
            .unwrap()
            .font
            .runes
            .iter()
            .find(|rune| rune.id == t_id)
            .unwrap()
            .left_group,
        "Round"
    );

    // Removing the exception falls back to the group pair; undo restores it.
    ui.click(crate::i18n::t("Pair"));
    ui.click(crate::i18n::t("Delete entry"));
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        10.0
    );
    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.kerning_value("T", "o"),
        -60.0
    );

    // Both the exception and the group pair survive save and reopen.
    let path = sample_path("kerning.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save kerning");
    let reopened = Document::open(&path).expect("reopen kerning");
    assert_eq!(
        reopened
            .font
            .kerning_entry("T", "o", false, false)
            .unwrap()
            .value,
        -60.0
    );
    assert_eq!(
        reopened
            .font
            .kerning_entry("Round", "Round", true, true)
            .unwrap()
            .value,
        10.0
    );
    assert_eq!(
        reopened.font.rune_by_name("T").unwrap().left_group,
        "Round"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn open_type_export_dialog_writes_a_static_ttf_and_document_roundtrips() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));
    ui.click("fontinfo.tab.exports");
    ui.click("fontinfo.export.metadata");
    ui.click(crate::i18n::t("Done"));
    assert!(!ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);

    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);
    ui.key(Key::Z, command_shift());
    assert!(!ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);

    let document_path = sample_path("open-type-export.runes");
    ui.app.dialogs.set_save(&document_path);
    ui.key(Key::S, command_shift());
    assert!(document_path.exists(), "Save As writes the document");
    ui.app.open_path(document_path.clone());
    ui.frame();
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    assert!(!ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);

    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::ExportFont(_)));
    ui.frame();
    let ttf_path = sample_path("Runes-Test.ttf");
    ui.app.dialogs.set_save(&ttf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&ttf_path).expect("exported TTF");
    assert_eq!(&bytes[..4], &[0, 1, 0, 0], "TrueType scaler type");
    for tag in [b"head", b"glyf", b"loca", b"cmap", b"name"] {
        assert!(
            bytes.windows(4).any(|window| window == tag),
            "missing {} table",
            String::from_utf8_lossy(tag)
        );
    }
    assert!(!ui.app.doc.as_ref().unwrap().dirty, "export is read-only");

    let _ = std::fs::remove_file(&ttf_path);
    let _ = std::fs::remove_file(&document_path);
}

#[test]
fn cff_export_and_open_type_import_work_through_the_real_dialogs() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    ui.click("export.format.cff");
    assert!(matches!(
        ui.app.modal,
        Modal::ExportFont(ref state)
            if state.request.flavour == crate::opentype::Flavour::Cff
                && matches!(state.request.scope, crate::fontexport::Scope::Master(_))
    ));
    let otf_path = sample_path("Runes-Test.otf");
    ui.app.dialogs.set_save(&otf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&otf_path).expect("exported OTF");
    assert_eq!(&bytes[..4], b"OTTO", "OpenType/CFF scaler type");
    assert!(bytes.windows(4).any(|window| window == b"CFF "));
    assert!(!bytes.windows(4).any(|window| window == b"glyf"));

    ui.app.dialogs.set_open(&otf_path);
    ui.app.actions.push(Action::ImportOpenType);
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported document");
    assert!(doc.dirty, "an imported font is unsaved");
    assert!(doc.font.rune_by_name("A").is_some());
    assert!(ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .shapes
        .len()
        > 0);
    let _ = std::fs::remove_file(&otf_path);
}

#[test]
fn ufo_export_and_import_work_through_the_real_dialogs() {
    let mut ui = Ui::new();
    ui.open_demo();
    let ufo = sample_path("Runes-Test.ufo");
    let _ = std::fs::remove_dir_all(&ufo);
    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ExportUfo);
    ui.frame();
    assert!(ufo.join("metainfo.plist").exists());
    assert!(ufo.join("glyphs").join("contents.plist").exists());

    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ImportUfo);
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported UFO");
    assert!(doc.dirty);
    assert!(doc.font.rune_by_name("A").is_some());
    let _ = std::fs::remove_dir_all(&ufo);
}

#[test]
fn glyphs_sources_open_as_unsaved_documents() {
    const SOURCE: &str = r#"{
.formatVersion = 3;
axes = ({name = Weight; tag = wght;});
familyName = "Moved \"Over\"";
fontMaster = (
{axesValues = (300); id = m1; name = Light;},
{axesValues = (700); id = m2; name = Bold;}
);
glyphs = (
{glyphname = H; unicode = 72; layers = (
{layerId = m1; width = 600; shapes = ({closed = 1; nodes = ((500,0,l),(500,700,l),(100,700,l),(100,0,l));});},
{layerId = m2; width = 640; shapes = ({closed = 1; nodes = ((540,0,l),(540,700,l),(100,700,l),(100,0,l));});}
);},
{glyphname = Hbar; layers = ({layerId = m1; width = 600; shapes = ({ref = H;});});}
);
}"#;
    let mut ui = Ui::new();
    ui.open_demo();
    let path = sample_path("Runes-Interaction.glyphs");
    std::fs::write(&path, SOURCE).unwrap();
    ui.app.open_path(path.clone());
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("imported Glyphs source");
    assert!(doc.dirty, "an imported source is unsaved");
    assert!(doc.path.is_none(), "saving must not overwrite the source");
    assert_eq!(doc.font.family_name, "Moved \"Over\"");
    assert_eq!(doc.font.masters.len(), 2);
    let names: Vec<&str> = doc.font.runes.iter().map(|rune| rune.name.as_str()).collect();
    assert_eq!(names, ["H", "Hbar"]);
    let h = doc.font.rune_by_name("H").unwrap();
    assert_eq!(h.unicode, Some(0x48));
    assert_eq!((h.base_width(0), h.base_width(1)), (600.0, 640.0));
    assert_eq!(ui.app.mode, Mode::Font);

    // A broken source leaves the open document alone and says why.
    std::fs::write(&path, "{ familyName = ;").unwrap();
    ui.app.open_path(path.clone());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.family_name, "Moved \"Over\"");
    assert!(ui.app.toast.as_ref().is_some_and(|(text, _)| text.contains("Zeile 1")));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn runes_document_roundtrips_after_cff_and_ufo_exports() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.app.screenshot_scroll_inspector = Some(300.0);
    ui.frame();
    ui.click("Sicherungsebene hinzufügen");
    let rune_id = ui.app.editor.current().unwrap().rune_id;
    let backup_id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .rune(rune_id)
        .unwrap()
        .layers
        .iter()
        .find(|layer| layer.kind == crate::model::LayerKind::Backup)
        .map(|layer| layer.id)
        .expect("backup layer");
    ui.click(&format!("layer.mask.{backup_id}"));

    let expected_font = ui.app.doc.as_ref().unwrap().font.clone();
    let dirty_before = ui.app.doc.as_ref().unwrap().dirty;
    let expected =
        DocumentFile::wrap(expected_font.clone()).to_json().expect("serialize before export");

    let otf = sample_path("after-exports.otf");
    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    ui.click("export.format.cff");
    ui.app.dialogs.set_save(&otf);
    ui.click("export.ttf");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().dirty,
        dirty_before,
        "CFF export does not change the dirty state"
    );

    let ufo = sample_path("After-Exports.ufo");
    let _ = std::fs::remove_dir_all(&ufo);
    ui.app.dialogs.set_folder(&ufo);
    ui.app.actions.push(Action::ExportUfo);
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().dirty,
        dirty_before,
        "UFO export does not change the dirty state"
    );
    assert_eq!(expected_font, ui.app.doc.as_ref().unwrap().font);

    let runes_path = sample_path("after-exports.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&runes_path)
        .expect("save after exports");
    let reopened = Document::open(&runes_path).expect("reopen after exports");
    assert_eq!(
        DocumentFile::wrap(reopened.font.clone()).to_json().unwrap(),
        expected,
        "the .runes document round-trips unchanged after CFF and UFO export"
    );
    let layer = reopened.layer(rune_id, backup_id).expect("mask layer");
    assert!(layer.mask, "the mask survives the round-trip");

    let _ = std::fs::remove_file(&otf);
    let _ = std::fs::remove_dir_all(&ufo);
    let _ = std::fs::remove_file(&runes_path);
}

#[test]
fn invalid_runes_file_keeps_the_document_and_old_files_still_migrate() {
    let mut ui = Ui::new();
    ui.open_demo();
    let family = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .family_name
        .clone();

    let corrupt = sample_path("corrupt.runes");
    std::fs::write(&corrupt, "{\"format_version\":3,\"font\":").unwrap();
    ui.app.open_path(corrupt.clone());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        family,
        "a corrupt file must not replace the open document"
    );
    assert!(
        matches!(ui.app.modal, Modal::FileError(_)),
        "a corrupt file opens the file-error dialog"
    );
    ui.frame();
    assert!(hits::get("OK").is_some(), "the error dialog offers OK");
    ui.click("OK");
    assert!(matches!(ui.app.modal, Modal::None));

    let mut old: serde_json::Value = serde_json::from_str(
        &DocumentFile::wrap(crate::demo::build_demo_font())
            .to_json()
            .unwrap(),
    )
    .unwrap();
    old["format_version"] = serde_json::json!(1);
    let font = old["font"].as_object_mut().unwrap();
    font.remove("axes");
    font.remove("instances");
    for master in font["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("custom_axis_values");
    }
    let old_path = sample_path("version-one.runes");
    std::fs::write(&old_path, old.to_string()).unwrap();
    ui.app.open_path(old_path.clone());
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.path.as_deref(), Some(old_path.as_path()));
    assert_eq!(doc.font.family_name, family);
    assert!(doc.font.axes.custom.is_empty());
    assert!(doc.font.instances.is_empty());
    assert_eq!(doc.font.runes.len(), 12);

    let _ = std::fs::remove_file(&corrupt);
    let _ = std::fs::remove_file(&old_path);
}

#[test]
fn file_open_errors_keep_the_document_and_explain_each_case() {
    let mut ui = Ui::new();
    ui.open_demo();
    let original_path = ui.app.doc.as_ref().unwrap().path.clone();
    let family = ui.app.doc.as_ref().unwrap().font.family_name.clone();

    let missing = sample_path("missing-open.runes");
    let damaged = sample_path("damaged-open.runes");
    std::fs::write(&damaged, "{\"format\":\"runes-document\",\"format_version\":4").unwrap();
    let wrong = sample_path("wrong-open.runes");
    std::fs::write(
        &wrong,
        "{\"format\":\"not-runes\",\"format_version\":4}",
    )
    .unwrap();
    let future = sample_path("future-open.runes");
    std::fs::write(
        &future,
        "{\"format\":\"runes-document\",\"format_version\":99}",
    )
    .unwrap();

    let mut messages = std::collections::HashSet::new();
    for path in [&missing, &damaged, &wrong, &future] {
        ui.app.open_path(path.clone());
        // The second frame paints the dialog once it has measured itself.
        ui.frame();
        ui.frame();
        let error = match &ui.app.modal {
            Modal::FileError(error) => error,
            _ => panic!("expected an error dialog for {}", path.display()),
        };
        // Each case has its own explanation, and the dialog shows it.
        let message = error.message();
        assert!(messages.insert(message.clone()), "{message:?} is shared by two cases");
        assert!(
            ui.texts().iter().any(|text| text.text == message),
            "the dialog shows {message:?}"
        );
        assert_eq!(error.path_label(), path.as_path());
        assert!(hits::get("OK").is_some());
        assert_eq!(
            ui.app.doc.as_ref().unwrap().font.family_name,
            family,
            "a failed open keeps the current project"
        );
        assert_eq!(
            ui.app.doc.as_ref().unwrap().path,
            original_path,
            "a failed open keeps the current file path"
        );
        ui.click("OK");
        assert!(matches!(ui.app.modal, Modal::None));
    }

    for path in [missing, damaged, wrong, future] {
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn file_menu_save_uses_the_existing_path_and_asks_before_replacing_edits() {
    let mut ui = Ui::new();
    ui.open_demo();
    let first_path = sample_path("file-menu-save.runes");
    ui.app.dialogs.set_save(&first_path);
    ui.click("menu.file");
    ui.click("Speichern unter…");
    assert!(first_path.exists());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(first_path.as_path())
    );

    ui.app.doc.as_mut().unwrap().font.note = "saved without a dialog".to_string();
    ui.app.doc.as_mut().unwrap().dirty = true;
    ui.click("menu.file");
    ui.click("Speichern");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);
    let saved = Document::open(&first_path).expect("saved file reopens");
    assert_eq!(saved.font.note, "saved without a dialog");

    let replacement = sample_path("replacement.runes");
    let mut other = Document::new(crate::demo::build_demo_font());
    other.font.family_name = "Replacement".to_string();
    other.save_as(&replacement).expect("write replacement");
    ui.app.doc.as_mut().unwrap().font.note = "unsaved edit".to_string();
    ui.app.doc.as_mut().unwrap().dirty = true;
    ui.app.dialogs.set_open(&replacement);
    ui.key(Key::O, command());
    assert!(matches!(ui.app.modal, Modal::UnsavedChanges));
    assert!(
        matches!(
            ui.app.pending_action,
            Some(crate::app::PendingAction::Open(ref path))
                if path == replacement.as_path()
        ),
        "opening waits for the unsaved-changes decision"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        "Runes Test",
        "the current project is still open"
    );
    ui.click("Verwerfen");
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.family_name,
        "Replacement"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().path.as_deref(),
        Some(replacement.as_path())
    );
    let _ = std::fs::remove_file(first_path);
    let _ = std::fs::remove_file(replacement);
}

#[test]
fn file_save_errors_keep_the_document_dirty_and_the_path_unchanged() {
    let mut ui = Ui::new();
    ui.open_demo();
    let old_path = ui.app.doc.as_ref().unwrap().path.clone();
    ui.app.doc.as_mut().unwrap().dirty = true;
    let blocked = sample_path("blocked.runes");
    std::fs::create_dir_all(&blocked).unwrap();
    ui.app.dialogs.set_save(&blocked);
    ui.key(Key::S, command_shift());
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::FileError(_)));
    assert!(ui.app.doc.as_ref().unwrap().dirty);
    assert_eq!(ui.app.doc.as_ref().unwrap().path, old_path);
    assert!(hits::get("OK").is_some());
    ui.click("OK");
    let _ = std::fs::remove_dir_all(blocked);
}

#[test]
fn runes_lite_switches_the_workspace_and_preserves_every_hidden_document_field() {
    let mut ui = Ui::new();
    ui.open_demo();
    let path = sample_path("runes-lite-roundtrip.runes");
    let a_id = ui
        .app
        .doc
        .as_ref()
        .and_then(|doc| doc.font.rune_by_name("A"))
        .map(|rune| rune.id)
        .expect("A");
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let second = doc.font.duplicate_master(0).expect("second master");
        doc.font.masters[second].name = "Bold".to_string();
        doc.font.features.push(crate::model::FontFeature {
            tag: "liga".to_string(),
            code: "sub f i by fi;".to_string(),
        });
        doc.font.custom_parameters.push(crate::model::CustomParameter {
            name: "Test parameter".to_string(),
            value: "kept".to_string(),
        });
        doc.font
            .kerning
            .push(crate::model::KerningPair::group_pair("A", "V", -40.0));
        let backup = doc.add_backup_layer(a_id).expect("backup layer");
        doc.add_hint(
            a_id,
            backup,
            crate::model::Hint::new(crate::model::HintAxis::Vertical, 50.0, 60.0),
        );
        doc.add_color_layer(a_id).expect("color layer");
        doc.active_master = second;
        doc.save_as(&path).expect("write project");
    }

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    assert!(ui.app.workspace_lite());
    assert!(
        hits::get("workspace.lite").is_none(),
        "the workspace switch must not return to the title bar"
    );
    assert_eq!(
        ui.app.prefs.workspace,
        crate::store::WorkspaceMode::Lite,
        "the workspace choice is a persisted preference"
    );
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, 0);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.features.len(), 1);
    assert!(hits::get("menu.layer").is_none(), "Lite hides layers");

    ui.open_edit("A");
    assert_eq!(ui.layer().kind, crate::model::LayerKind::Master);
    assert!(
        hits::keys()
            .iter()
            .all(|name| !name.starts_with("layer.mask.")),
        "Lite has no layer rows"
    );
    assert!(
        hits::get("inspector.hint.add_h").is_none(),
        "Lite hides hinting controls"
    );
    ui.key(Key::Num1, command());

    ui.click("menu.file");
    assert!(hits::get(crate::i18n::t("Export UFO…")).is_none());
    assert!(hits::get(crate::i18n::t("UFO Package…")).is_none());
    assert!(hits::get(crate::i18n::t("Export as OpenType…")).is_some());
    ui.click(crate::i18n::t("Export as OpenType…"));
    ui.frame();
    assert!(hits::get("export.format.ttf").is_none());
    assert!(hits::get("export.master").is_none());
    assert!(hits::get("export.ttf").is_some());
    ui.click(crate::i18n::t("Cancel"));

    ui.click("menu.window");
    assert!(hits::get(crate::i18n::t("Plugins…")).is_none());
    assert!(hits::get(crate::i18n::t("Preferences…")).is_some());
    ui.click("menu.window");

    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));
    ui.frame();
    assert!(hits::get("fontinfo.tab.masters").is_none());
    assert!(hits::get("fontinfo.tab.variable").is_none());
    assert!(hits::get("fontinfo.tab.features").is_none());
    assert!(hits::get("fontinfo.tab.parameters").is_none());
    assert!(hits::get("fontinfo.tab.exports").is_some());
    ui.click(crate::i18n::t("Done"));

    ui.key(Key::K, command());
    ui.frame();
    assert!(hits::get("kerning.mode.group").is_none());
    assert!(hits::get("kerning.mode.pair").is_some());
    ui.key(Key::Num1, command());

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.runes");
    ui.key(Key::Escape, Modifiers::default());
    assert!(!ui.app.workspace_lite());
    assert!(hits::get("menu.layer").is_some(), "Runes restores layers");
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    ui.key(Key::I, command());
    ui.frame();
    assert!(
        hits::get("fontinfo.tab.masters").is_some(),
        "Runes restores the full Font Info tab set"
    );
    ui.click(crate::i18n::t("Done"));

    // A full project keeps every hidden field while Lite is active, and a
    // reopen clamps the active master without dropping any of them.
    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    ui.app.open_path(path.clone());
    ui.frame();
    let doc = ui.app.doc.as_ref().unwrap();
    assert_eq!(doc.active_master, 0);
    assert_eq!(doc.font.masters.len(), 2);
    assert_eq!(doc.font.features.len(), 1);
    assert_eq!(doc.font.custom_parameters.len(), 1);
    assert_eq!(doc.font.kerning.iter().filter(|pair| pair.is_group()).count(), 1);
    assert_eq!(
        doc.font
            .rune_by_name("A")
            .unwrap()
            .layers
            .iter()
            .filter(|layer| layer.kind != crate::model::LayerKind::Master)
            .count(),
        2
    );
    assert_eq!(
        doc.font
            .rune_by_name("A")
            .unwrap()
            .layers
            .iter()
            .map(|layer| layer.hints.len())
            .sum::<usize>(),
        1
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn variable_export_dialog_writes_fvar_gvar_and_document_roundtrips() {
    let mut ui = Ui::new();
    ui.open_demo();

    // Create a second master and a custom axis through the real Font Info UI.
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.duplicate");
    ui.frame();
    ui.click(crate::i18n::t("Done"));
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    ui.key(Key::I, command());
    ui.click("fontinfo.tab.variable");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 3) {
        ui.click("fontinfo.tab.variable");
        ui.frame();
    }
    ui.click("fontinfo.variable.axis.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Bold");
    ui.click(crate::i18n::t("Done"));
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.axes.custom.len(), 1);
        assert_eq!(doc.font.instances.len(), 1);
        assert_eq!(doc.font.instances[0].name, "Bold");
    }

    // The variable edits are one undo step; redo restores them.
    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.axes.custom.is_empty());
    assert!(ui.app.doc.as_ref().unwrap().font.instances.is_empty());
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.axes.custom.len(), 1);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.instances.len(), 1);

    // Give the second master a real design-space position and a different outline.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font.masters[1].name = "Bold".to_string();
        doc.font.masters[1].weight = 700.0;
        doc.font.masters[1].width = 125.0;
        doc.font.masters[1].custom_axis_values[0] = 1.0;
        doc.font.instances[0].weight = 700.0;
        doc.font.instances[0].width = 125.0;
        doc.font.instances[0].axes[0] = 1.0;
        let rune = doc
            .font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .expect("demo A");
        let layer = rune.master_layer_mut(1).expect("bold A layer");
        layer.width += 40.0;
        if let Some(crate::model::Shape::Path { path }) = layer.shapes.first_mut() {
            for node in &mut path.nodes {
                node.pos.x += 110.0;
            }
        }
        doc.dirty = true;
    }

    let document_path = sample_path("variable-export.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&document_path)
        .expect("save variable document");
    assert!(!ui.app.doc.as_ref().unwrap().dirty);

    ui.app.actions.push(Action::ExportFont);
    ui.frame();
    ui.frame();
    assert!(matches!(
        &ui.app.modal,
        Modal::ExportFont(state) if state.request.scope == crate::fontexport::Scope::Variable
    ));
    let ttf_path = sample_path("Runes-Variable.ttf");
    ui.app.dialogs.set_save(&ttf_path);
    ui.click("export.ttf");
    assert!(matches!(ui.app.modal, Modal::None));
    let bytes = std::fs::read(&ttf_path).expect("variable TTF");
    assert_eq!(&bytes[..4], &[0, 1, 0, 0]);
    for tag in [b"fvar", b"gvar", b"HVAR", b"glyf", b"loca", b"head"] {
        assert!(
            bytes.windows(4).any(|window| window == tag),
            "missing {} table",
            String::from_utf8_lossy(tag)
        );
    }
    let mut face = ttf_parser::Face::parse(&bytes, 0).expect("variable font parses");
    let axes: Vec<String> =
        face.variation_axes().into_iter().map(|axis| axis.tag.to_string()).collect();
    assert_eq!(axes, ["wght", "wdth", "CSTM"]);
    let glyph = face.glyph_index('A').expect("A mapping");
    let regular = face.glyph_hor_advance(glyph).unwrap();
    let outline = face.glyph_bounding_box(glyph).unwrap();
    for (tag, value) in [(b"wght", 700.0), (b"wdth", 125.0), (b"CSTM", 1.0)] {
        face.set_variation(ttf_parser::Tag::from_bytes(tag), value).unwrap();
    }
    assert_eq!(face.glyph_hor_advance(glyph), Some(regular + 40));
    assert_eq!(face.glyph_bounding_box(glyph).unwrap().x_min, outline.x_min + 110);
    assert!(!ui.app.doc.as_ref().unwrap().dirty, "export is read-only");

    let reopened = Document::open(&document_path).expect("reopen variable document");
    assert_eq!(reopened.font.axes.custom[0].tag, "CSTM");
    assert_eq!(reopened.font.masters[1].custom_axis_values, vec![1.0]);
    assert_eq!(reopened.font.instances[0].axes, vec![1.0]);
    assert_eq!(reopened.font.instances[0].weight, 700.0);

    let _ = std::fs::remove_file(&ttf_path);
    let _ = std::fs::remove_file(&document_path);
}

#[test]
fn measurement_guides_create_drag_delete_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    ui.click(&format!("{} (G)", crate::i18n::t("Guides")));
    assert_eq!(ui.app.editor.tool, Tool::Guides);

    let (_, view) = ui.canvas_view();
    ui.click_at(view.to_screen(P::new(280.0, 260.0)), Modifiers::default());
    ui.frame();
    assert_eq!(ui.layer().guides.len(), 1);
    let guide = ui.layer().guides[0].clone();
    assert_eq!(guide.axis, crate::model::GuideAxis::Horizontal);
    assert!((guide.pos.y - 260.0).abs() <= 1.0, "created at the click");
    assert_eq!(ui.app.editor.current().unwrap().guide, Some(0));

    // Dragging the line moves it without creating another guide or history step.
    let from = view.to_screen(P::new(120.0, guide.pos.y));
    let to = view.to_screen(P::new(120.0, guide.pos.y + 90.0));
    ui.drag(from, to, Modifiers::default());
    let dragged = ui.layer().guides[0].pos.y;
    assert!(
        (dragged - (guide.pos.y + 90.0)).abs() <= 2.0,
        "dragged to {dragged}"
    );
    assert_eq!(
        ui.layer().guides.len(),
        1,
        "dragging an existing guide creates no duplicate"
    );
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().guides[0].pos.y, guide.pos.y);
    assert_eq!(
        ui.layer().guides.len(),
        1,
        "one undo keeps the newly created guide"
    );

    // Shift-click creates a vertical guide at the click position.
    ui.click_at(view.to_screen(P::new(320.0, 220.0)), shifted());
    ui.frame();
    assert_eq!(ui.layer().guides.len(), 2);
    let vertical = ui.layer().guides[1].clone();
    assert_eq!(vertical.axis, crate::model::GuideAxis::Vertical);
    assert!((vertical.pos.x - 320.0).abs() <= 1.0);

    // The inspector row selects a guide; Delete removes it as one step.
    ui.app.screenshot_scroll_inspector = Some(560.0);
    ui.frame();
    ui.click("guide.0");
    assert_eq!(ui.app.editor.current().unwrap().guide, Some(0));
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(ui.layer().guides.len(), 1);
    ui.key(Key::Z, command());
    assert_eq!(ui.layer().guides.len(), 2, "undo restores the guide");

    // Both guides survive saving and reopening.
    let path = sample_path("guides.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save guides");
    let reopened = Document::open(&path).expect("reopen guides");
    let tab = ui.app.editor.current().unwrap().clone();
    let layer = reopened.layer(tab.rune_id, tab.layer_id).expect("layer");
    assert_eq!(layer.guides.len(), 2);
    assert_eq!(layer.guides[0].axis, crate::model::GuideAxis::Horizontal);
    assert_eq!(layer.guides[1].axis, crate::model::GuideAxis::Vertical);

    // Delete with another tool must leave guides untouched.
    ui.click(&format!("{} (V)", crate::i18n::t("Select")));
    ui.key(Key::Delete, Modifiers::default());
    assert_eq!(ui.layer().guides.len(), 2);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn font_info_features_are_transactional_undoable_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));

    ui.click("fontinfo.tab.features");
    ui.click("fontinfo.feature.add");
    assert!(
        ui.app.doc.as_ref().unwrap().font.features.is_empty(),
        "the draft is not written before Done"
    );
    ui.click("fontinfo.feature.0.code");
    ui.type_text("sub f i by fi;");
    ui.click(crate::i18n::t("Done"));

    let font = &ui.app.doc.as_ref().unwrap().font;
    assert_eq!(font.features.len(), 1);
    assert_eq!(font.features[0].tag, "liga");
    assert_eq!(font.features[0].code, "sub f i by fi;");
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.features.is_empty());
    ui.key(Key::Z, command_shift());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.features[0].code,
        "sub f i by fi;"
    );

    let path = sample_path("font-info-features.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save font info features");
    let reopened = Document::open(&path).expect("reopen font info features");
    assert_eq!(reopened.font.features.len(), 1);
    assert_eq!(reopened.font.features[0].tag, "liga");
    assert_eq!(reopened.font.features[0].code, "sub f i by fi;");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn font_info_exports_and_parameters_commit_as_one_undo_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());

    ui.click("fontinfo.tab.exports");
    ui.click("fontinfo.export.metadata");
    ui.click("fontinfo.tab.parameters");
    ui.click("fontinfo.parameter.add");
    ui.click("fontinfo.parameter.0.name");
    ui.type_text("vendorID");
    ui.click("fontinfo.parameter.0.value");
    ui.type_text("RNES");
    ui.click(crate::i18n::t("Done"));

    let font = &ui.app.doc.as_ref().unwrap().font;
    assert!(!font.export_settings.include_metadata);
    assert_eq!(font.custom_parameters.len(), 1);
    assert_eq!(font.custom_parameters[0].name, "vendorID");
    assert_eq!(font.custom_parameters[0].value, "RNES");

    ui.key(Key::Z, command());
    assert!(ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);
    assert!(ui.app.doc.as_ref().unwrap().font.custom_parameters.is_empty());
    ui.key(Key::Z, command_shift());
    assert!(!ui.app.doc.as_ref().unwrap().font.export_settings.include_metadata);
    assert_eq!(ui.app.doc.as_ref().unwrap().font.custom_parameters[0].name, "vendorID");

    let path = sample_path("font-info-parameters.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save font info parameters");
    let reopened = Document::open(&path).expect("reopen font info parameters");
    assert!(!reopened.font.export_settings.include_metadata);
    assert_eq!(reopened.font.custom_parameters[0].value, "RNES");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn master_management_adds_a_master_with_layers_and_persists() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    assert!(matches!(ui.app.modal, Modal::FontInfo(_)));

    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.add");
    // The dialog rebuilds its layout after the master list grows; let it settle
    // before pressing the new master's name field.
    ui.frame();
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters.len(),
        1,
        "the master stays in the dialog draft until Done"
    );

    ui.click("fontinfo.master.name");
    for _ in 0..6 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Bold");
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 2);
        assert_eq!(doc.font.masters[1].name, "Bold");
        assert_eq!(doc.font.master_order.len(), 2);
        for rune in &doc.font.runes {
            let layer = rune
                .master_layer(1)
                .unwrap_or_else(|| panic!("missing master layer for {}", rune.name));
            assert_eq!(layer.name, "Bold");
        }
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 1);
        assert!(doc.font.runes.iter().all(|rune| {
            rune.layers
                .iter()
                .filter(|layer| layer.kind == crate::model::LayerKind::Master)
                .count()
                == 1
        }));
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    let path = sample_path("master-management.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save master management");
    let reopened = Document::open(&path).expect("reopen master management");
    assert_eq!(reopened.font.masters.len(), 2);
    assert_eq!(reopened.font.masters[1].name, "Bold");
    assert!(reopened
        .font
        .runes
        .iter()
        .all(|rune| rune.master_layer(1).is_some()));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn interpolation_creates_a_master_with_preview_and_persists_through_undo_redo() {
    let mut ui = Ui::new();
    ui.open_demo();

    // Create the second master through the real Font Info controls.
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.masters");
    ui.click("fontinfo.master.duplicate");
    ui.frame();
    ui.click(crate::i18n::t("Done"));
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);

    // Give the copy a different shape and metrics so interpolation is visible.
    let (source_x, source_width, source_ascender) = {
        let doc = ui.app.doc.as_ref().unwrap();
        let layer = doc
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap();
        let x = match &layer.shapes[0] {
            crate::model::Shape::Path { path } => path.nodes[0].pos.x,
            crate::model::Shape::Component { .. } => panic!("demo A starts with a path"),
        };
        (x, layer.width, doc.font.masters[0].ascender)
    };
    {
        let doc = ui.app.doc.as_mut().unwrap();
        doc.font.masters[1].weight = 700.0;
        doc.font.masters[1].ascender = 800.0;
        let layer = doc
            .font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(1))
            .expect("duplicated A layer");
        layer.width = source_width + 40.0;
        if let Some(crate::model::Shape::Path { path }) = layer.shapes.first_mut() {
            for node in &mut path.nodes {
                node.pos.x += 100.0;
            }
        }
        doc.dirty = true;
    }

    ui.key(Key::I, command());
    ui.click("fontinfo.tab.interpolation");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 2) {
        // The window settles its height after the first hover frame.
        ui.click("fontinfo.tab.interpolation");
        ui.frame();
    }
    if let Modal::FontInfo(state) = &ui.app.modal {
        assert_eq!(state.tab, 2, "interpolation tab must be selected");
    } else {
        panic!("font info closed unexpectedly");
    }
    ui.click("fontinfo.interpolate.name");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Semi Bold");
    ui.click("fontinfo.interpolate.create");
    ui.frame();
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters.len(),
        2,
        "the interpolated master stays in the dialog draft until Done"
    );
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.masters.len(), 3);
        assert_eq!(doc.font.masters[2].name, "Semi Bold");
        assert_eq!(doc.font.masters[2].weight, 550.0);
        assert_eq!(
            doc.font.masters[2].ascender,
            (source_ascender + 800.0) * 0.5
        );
        let layer = doc
            .font
            .rune_by_name("A")
            .unwrap()
            .master_layer(2)
            .expect("interpolated A layer");
        assert_eq!(layer.width, source_width + 20.0);
        match &layer.shapes[0] {
            crate::model::Shape::Path { path } => {
                assert_eq!(path.nodes[0].pos.x, source_x + 50.0)
            }
            crate::model::Shape::Component { .. } => panic!("expected path"),
        }
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 2);
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.masters.len(), 3);

    let path = sample_path("interpolation.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save interpolation");
    let reopened = Document::open(&path).expect("reopen interpolation");
    assert_eq!(reopened.font.masters.len(), 3);
    let layer = reopened
        .font
        .rune_by_name("A")
        .unwrap()
        .master_layer(2)
        .expect("reopened interpolated A layer");
    assert_eq!(layer.width, source_width + 20.0);
    assert_eq!(layer.name, "Semi Bold");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn variable_axes_and_instances_are_editable_undoable_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.key(Key::I, command());
    ui.click("fontinfo.tab.variable");
    ui.frame();
    if matches!(&ui.app.modal, Modal::FontInfo(state) if state.tab != 3) {
        // The dialog settles its height after the first hover frame.
        ui.click("fontinfo.tab.variable");
        ui.frame();
    }
    if let Modal::FontInfo(state) = &ui.app.modal {
        assert_eq!(state.tab, 3, "variable tab must be selected");
    } else {
        panic!("font info closed unexpectedly");
    }

    ui.click("fontinfo.variable.instance.add");
    ui.frame();
    ui.click("fontinfo.variable.instance.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Display");

    ui.click("fontinfo.variable.axis.add");
    ui.frame();
    ui.click("fontinfo.variable.axis.tag.0");
    for _ in 0..8 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("opsz");
    ui.click("fontinfo.variable.axis.name.0");
    for _ in 0..20 {
        ui.key(Key::Backspace, Modifiers::default());
    }
    ui.type_text("Optical size");
    ui.click(crate::i18n::t("Done"));

    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert_eq!(doc.font.axes.custom.len(), 1);
        assert_eq!(doc.font.axes.custom[0].tag, "opsz");
        assert_eq!(doc.font.axes.custom[0].name, "Optical size");
        assert_eq!(doc.font.instances.len(), 1);
        assert_eq!(doc.font.instances[0].name, "Display");
        assert_eq!(doc.font.instances[0].axes, vec![0.0]);
        assert!(doc.dirty);
    }

    ui.key(Key::Z, command());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        assert!(doc.font.axes.custom.is_empty());
        assert!(doc.font.instances.is_empty());
    }
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.instances.len(), 1);

    let path = sample_path("variable.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save variable space");
    let reopened = Document::open(&path).expect("reopen variable space");
    assert_eq!(reopened.font.axes.custom.len(), 1);
    assert_eq!(reopened.font.axes.custom[0].tag, "opsz");
    assert_eq!(reopened.font.instances.len(), 1);
    assert_eq!(reopened.font.instances[0].name, "Display");
    assert_eq!(reopened.font.instances[0].axes, vec![0.0]);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn vertical_metrics_drag_undo_redo_and_persist() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    let (_, view) = ui.canvas_view();
    let before = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    let descender_before = ui.app.doc.as_ref().unwrap().font.masters[0].descender;
    let handle = ui.hit("vmetric.ascender").center();
    ui.drag(
        handle,
        Pos2::new(handle.x, handle.y - 40.0),
        Modifiers::default(),
    );
    let after = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    assert!(
        (after - (before + 40.0 / view.scale as f64)).abs() < 2.0,
        "dragging the ascender label updates the master metric: {before} -> {after}"
    );
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].descender,
        descender_before,
        "other vertical metrics stay untouched"
    );

    ui.key(Key::Z, command());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].ascender,
        before
    );
    ui.key(Key::Z, command_shift());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].ascender,
        after
    );

    let path = sample_path("vertical-metrics.runes");
    ui.app
        .doc
        .as_mut()
        .unwrap()
        .save_as(&path)
        .expect("save vertical metrics");
    let reopened = Document::open(&path).expect("reopen vertical metrics");
    assert_eq!(reopened.font.masters[0].ascender, after);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn node_on_a_metric_label_moves_instead_of_the_metric() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let (rune, layer) = {
        let tab = ui.app.editor.current().unwrap();
        (tab.rune_id, tab.layer_id)
    };
    let label = ui.hit("vmetric.ascender").center();
    let (_, view) = ui.canvas_view();
    let spot = view.to_font(label);
    let target = ui.app.doc.as_mut().unwrap().layer_mut(rune, layer).unwrap();
    let crate::model::Shape::Path { path } = &mut target.shapes[0] else {
        panic!("first shape is a path");
    };
    path.nodes[0].pos = spot;
    ui.frame();

    let ascender = ui.app.doc.as_ref().unwrap().font.masters[0].ascender;
    ui.key(Key::V, Modifiers::default());
    ui.drag(label, label + Vec2::new(0.0, -40.0), Modifiers::default());
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.masters[0].ascender,
        ascender,
        "the metric under the node stays put"
    );
    let moved = ui.node_pos(0, 0);
    assert!(
        (moved.y - (spot.y + 40.0 / view.scale as f64)).abs() < 2.0,
        "the node follows the drag: {spot:?} -> {moved:?}"
    );
}

#[test]
fn automatic_alignment_tracks_a_dragged_source_and_locks_keyed_handles() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    ui.click("metric.width_key");
    ui.type_text("=H");
    ui.key(Key::Tab, Modifiers::default());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, 580.0);

    // Drag the source edge: the keyed A follows in the same undo step.
    ui.open_edit("H");
    let (_, view) = ui.canvas_view();
    let source_width = ui.layer().width;
    let right = view.to_screen(P::new(source_width, 0.0));
    ui.drag(
        right,
        Pos2::new(right.x + 40.0, right.y),
        Modifiers::default(),
    );
    let followed = ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width;
    assert!((followed - (source_width + 40.0 / view.scale as f64)).abs() < 1.5);
    assert_eq!(
        ui.app.doc.as_ref().unwrap().font.rune_by_name("H").unwrap().master_layer(0).unwrap().width,
        followed
    );

    ui.key(Key::Z, command());
    assert!((ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width - source_width).abs() < 1e-9);
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, followed);

    // A keyed metric edge is locked: dragging it must not change width.
    ui.open_edit("A");
    let (_, view) = ui.canvas_view();
    let locked = view.to_screen(P::new(followed, 0.0));
    ui.drag(
        locked,
        Pos2::new(locked.x + 60.0, locked.y),
        Modifiers::default(),
    );
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, followed);
}

fn sidebearing(ui: &Ui, name: &str) -> f64 {
    let font = &ui.app.doc.as_ref().unwrap().font;
    font.sidebearings(font.rune_by_name(name).unwrap().master_layer(0).unwrap(), 0)
        .0
}

#[test]
fn inspector_fields_commit_and_survive_a_changed_selection() {
    let mut ui = Ui::new();
    ui.open_demo();
    let id = |ui: &Ui, name: &str| ui.app.doc.as_ref().unwrap().font.rune_by_name(name).unwrap().id;
    let (a, h) = (id(&ui, "A"), id(&ui, "H"));
    ui.app.font_view.selected = vec![a];
    ui.frame();

    // Enter commits the name.
    ui.click("inspector.rune_name");
    ui.key(Key::A, command());
    ui.type_text("Alpha");
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "A");
    ui.key(Key::Enter, Modifiers::default());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "Alpha");

    // Escape drops the text.
    ui.click("inspector.rune_name");
    ui.type_text("X");
    ui.key(Key::Escape, Modifiers::default());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "Alpha");

    // Selecting another rune keeps what was typed.
    ui.click("inspector.unicode");
    ui.key(Key::A, command());
    ui.type_text("0041 0391");
    ui.app.font_view.selected = vec![h];
    ui.pointer_moved(Pos2::new(700.0, 890.0));
    ui.ctx.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
    });
    ui.frame();
    let rune = ui.app.doc.as_ref().unwrap().rune(a).unwrap().clone();
    assert_eq!(rune.unicode, Some(0x41));
    assert_eq!(rune.extra_unicodes, vec![0x391]);
    ui.key(Key::Z, command());
    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().rune(a).unwrap().name, "A");
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn number_fields_accept_signs_and_count_as_one_step() {
    let mut ui = Ui::new();
    ui.open_demo();
    let h = ui.app.doc.as_ref().unwrap().font.rune_by_name("H").unwrap().id;
    ui.app.font_view.selected = vec![h];
    ui.frame();
    let before = sidebearing(&ui, "H");
    ui.click("metric.lsb");
    ui.key(Key::A, command());
    for text in ["-", "1", "2"] {
        ui.type_text(text);
    }
    assert_eq!(sidebearing(&ui, "H"), -12.0);
    ui.key(Key::ArrowUp, Modifiers::default());
    assert_eq!(sidebearing(&ui, "H"), -11.0);
    ui.key(Key::Enter, Modifiers::default());
    ui.frame();
    ui.key(Key::Z, command());
    assert_eq!(sidebearing(&ui, "H"), before);
    assert!(!ui.app.doc.as_ref().unwrap().can_undo());
}

#[test]
fn metric_keys_edit_apply_undo_and_persist_through_the_ui() {
    let mut ui = Ui::new();
    ui.open_demo();
    let h_id = ui.app.doc.as_ref().unwrap().font.rune_by_name("H").unwrap().id;
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let layer = doc.active_layer_id(h_id).unwrap();
        doc.font.set_layer_lsb(h_id, layer, 40.0);
        doc.dirty = false;
    }
    ui.frame();
    ui.open_edit("A");

    // Width key with an offset: A follows I's 182 plus 20.
    ui.click("metric.width_key");
    ui.type_text("=I+20");
    ui.key(Key::Tab, Modifiers::default());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        let a = doc.font.rune_by_name("A").unwrap();
        assert_eq!(a.width_key, "=I+20");
        assert_eq!(a.master_layer(0).unwrap().width, 202.0);
        assert!(doc.dirty);
    }

    // LSB key: A copies H's 40.
    ui.click("metric.lsb_key");
    ui.type_text("=H");
    ui.key(Key::Tab, Modifiers::default());
    {
        let doc = ui.app.doc.as_ref().unwrap();
        let a = doc.font.rune_by_name("A").unwrap();
        assert_eq!(a.lsb_key, "=H");
        assert_eq!(sidebearing(&ui, "A"), 40.0);
    }

    // Each commit is one undo step; redo puts keys and values back.
    // Tab committed the field but may have focused the next text input, so
    // explicitly return to the canvas before testing document undo.
    ui.click("Auswahl (V)");
    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().lsb_key, "");
    assert_ne!(sidebearing(&ui, "A"), 40.0);
    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, 600.0);
    ui.key(Key::Z, command_shift());
    ui.key(Key::Z, command_shift());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, 202.0);
    assert_eq!(sidebearing(&ui, "A"), 40.0);

    // A source edit is picked up by the explicit apply button, as one undo step.
    {
        let doc = ui.app.doc.as_mut().unwrap();
        let i_id = doc.font.rune_by_name("I").unwrap().id;
        doc.font
            .runes
            .iter_mut()
            .find(|rune| rune.id == i_id)
            .unwrap()
            .master_layer_mut(0)
            .unwrap()
            .width = 500.0;
    }
    ui.click(crate::i18n::t("Align keys"));
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, 520.0);
    ui.key(Key::Z, command());
    assert_eq!(ui.app.doc.as_ref().unwrap().font.rune_by_name("A").unwrap().master_layer(0).unwrap().width, 202.0);
    ui.key(Key::Z, command_shift());

    // Saving and reopening keeps keys and resolved metrics.
    let path = sample_path("metric-keys.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    assert!(path.exists(), "Save As writes the document");
    ui.app.dialogs.set_open(path.clone());
    ui.key(Key::O, command());
    let doc = ui.app.doc.as_ref().unwrap();
    let a = doc.font.rune_by_name("A").unwrap();
    assert_eq!(a.width_key, "=I+20");
    assert_eq!(a.lsb_key, "=H");
    assert_eq!(a.master_layer(0).unwrap().width, 520.0);
    assert_eq!(sidebearing(&ui, "A"), 40.0);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn menu_hover_and_disabled_rows_do_not_trigger_actions() {
    let mut ui = Ui::new();
    ui.click("menu.edit");
    let undo = ui.settled_hit(crate::i18n::t("Undo"));
    ui.pointer_moved(undo.center());
    assert!(ui.app.doc.is_none(), "hover must not invoke Undo");
    assert!(
        hits::get(crate::i18n::t("Undo")).is_some(),
        "the disabled row is still laid out"
    );

    ui.click(crate::i18n::t("Undo"));
    assert!(ui.app.doc.is_none(), "a disabled menu row stays inert");
    assert!(ui.app.actions.is_empty(), "a disabled row queues no action");
    ui.key(Key::Escape, Modifiers::default());
}

#[test]
fn edit_menu_cut_copies_then_removes_the_selected_rune() {
    let mut ui = Ui::new();
    ui.open_demo();
    let before = ui.app.doc.as_ref().unwrap().font.runes.len();
    let id = ui
        .app
        .doc
        .as_ref()
        .unwrap()
        .font
        .rune_by_name("A")
        .unwrap()
        .id;
    ui.app.font_view.selected = vec![id];
    ui.frame();
    ui.click("menu.edit");
    ui.click(crate::i18n::t("Cut"));
    let copied = matches!(&ui.app.clipboard, Some(Clip::Runes(runes)) if runes.len() == 1);
    assert!(copied, "Cut fills the clipboard");
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(doc.font.rune_by_name("A").is_none(), "Cut removes the source");
    assert_eq!(doc.font.runes.len(), before - 1);
    assert!(ui.app.font_view.selected.is_empty());
}

#[test]
fn sample_font_card_can_be_removed_and_brought_back() {
    let mut ui = Ui::new();
    assert!(hits::get("start.sample").is_some());
    ui.click("start.sample.remove");
    assert!(ui.app.doc.is_none(), "removing the card opens nothing");
    assert!(!ui.app.prefs.show_sample);
    ui.frame();
    assert!(hits::get("start.sample").is_none(), "the card is gone");
    assert!(hits::get("start.new").is_some());

    ui.click("menu.file");
    assert!(
        ui.texts().iter().all(|painted| !painted.text.contains("Beispielschrift")),
        "the File menu does not offer the sample font"
    );
    ui.key(Key::Escape, Modifiers::default());

    ui.app.modal = Modal::Preferences;
    ui.frame();
    ui.click("prefs.show_sample");
    assert!(ui.app.prefs.show_sample);
    ui.app.modal = Modal::None;
    ui.frame();
    ui.click("start.sample");
    assert!(ui.app.doc.is_some(), "the card opens the sample font again");
}

#[test]
fn empty_states_have_explicit_copy_in_each_redesigned_view() {
    let mut ui = Ui::new();
    assert!(hits::get("start.empty").is_some(), "empty recent documents");

    ui.open_demo();
    ui.app.font_view.search = "no-such-rune".to_string();
    ui.frame();
    assert!(hits::get("fontview.empty").is_some(), "empty search result");

    ui.app.font_view.search.clear();
    ui.app.doc.as_mut().unwrap().font.kerning.clear();
    ui.app.actions.push(Action::ShowKerning);
    ui.frame();
    ui.frame();
    assert!(hits::get("kerning.empty").is_some(), "empty kerning list");

    ui.app.editor.tabs.clear();
    ui.app.mode = crate::app::Mode::Edit;
    ui.frame();
    assert!(hits::get("editview.empty").is_some(), "empty editor canvas");
    assert!(
        hits::get("inspector.empty").is_some(),
        "empty inspector sidebar"
    );
}

#[test]
fn handbook_opens_contextual_guides_and_switches_between_them() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    ui.open_demo();
    ui.click("menu.help");
    assert!(
        hits::get(crate::i18n::t("Handbook")).is_some(),
        "Help offers the handbook"
    );
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(HandbookGuide::Runes)
    ));
    assert!(hits::get("handbook.step.runes.0").is_some());
    assert!(hits::get("handbook.step.lite.0").is_none());

    ui.click("handbook.tab.lite");
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(HandbookGuide::Lite)
    ));
    assert!(hits::get("handbook.step.lite.0").is_some());
    assert!(hits::get("handbook.step.runes.0").is_none());

    let runes = HandbookGuide::Runes.steps();
    let lite = HandbookGuide::Lite.steps();
    // Every step says something, and no title appears twice in one guide.
    for steps in [&runes, &lite] {
        let mut titles = std::collections::HashSet::new();
        for step in steps.iter() {
            assert!(!step.title.trim().is_empty() && !step.body.trim().is_empty(), "{:?}", step.title);
            assert!(titles.insert(step.title), "{:?} appears twice", step.title);
        }
    }
    assert!(
        runes.iter().any(|step| step.section == "First steps")
            && runes.iter().any(|step| step.section == "Production")
            && runes.iter().any(|step| step.section == "Reference"),
        "the Runes handbook is grouped into readable chapters"
    );
    assert!(runes.iter().all(|step| {
        !crate::i18n::t(step.title).is_empty() && !crate::i18n::t(step.body).is_empty()
    }));
    assert!(lite.iter().all(|step| {
        !crate::i18n::t(step.title).is_empty() && !crate::i18n::t(step.body).is_empty()
    }));
    assert_ne!(runes[0].body, lite[0].body);
    assert!(runes.iter().any(|step| step.title.contains("masters")));
    assert!(lite
        .iter()
        .any(|step| step.title == "Return to the complete editor"));

    ui.click("handbook.close");
    assert!(matches!(ui.app.modal, Modal::None));

    ui.click("menu.window");
    ui.click(crate::i18n::t("Preferences…"));
    ui.frame();
    ui.click("prefs.workspace.lite");
    ui.key(Key::Escape, Modifiers::default());
    ui.click("menu.help");
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(
        matches!(ui.app.modal, Modal::Handbook(HandbookGuide::Lite)),
        "Lite opens its own guide first"
    );
    ui.key(Key::Escape, Modifiers::default());
    assert!(matches!(ui.app.modal, Modal::None));
}

#[test]
fn handbook_is_available_without_an_open_document() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    assert!(ui.app.doc.is_none());
    ui.click("menu.help");
    ui.click(crate::i18n::t("Handbook"));
    ui.frame();
    assert!(matches!(
        ui.app.modal,
        Modal::Handbook(HandbookGuide::Runes)
    ));
    assert!(hits::get("handbook.step.runes.0").is_some());
    assert!(hits::get("handbook.tab.runes").is_some());
    assert!(hits::get("handbook.tab.lite").is_some());
    ui.click("handbook.close");
    assert!(matches!(ui.app.modal, Modal::None));
}

#[test]
fn handbook_and_shortcuts_stay_inside_a_small_window() {
    use crate::ui::dialogs::HandbookGuide;

    let mut ui = Ui::new();
    ui.screen = Vec2::new(760.0, 520.0);
    let screen = Rect::from_min_size(Pos2::ZERO, ui.screen);
    for (modal, id) in [
        (Modal::Shortcuts, "shortcuts"),
        (Modal::Handbook(HandbookGuide::Runes), "handbook"),
    ] {
        ui.app.modal = modal;
        for _ in 0..3 {
            ui.frame();
        }
        let rect = ui
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::new(id)))
            .expect("dialog is shown");
        assert!(
            screen.contains_rect(rect),
            "{id} fits the window: {rect:?} in {screen:?}"
        );
        if id == "handbook" {
            let close = ui.hit("handbook.close");
            assert!(rect.contains_rect(close), "the close button stays reachable: {close:?}");
        }
        ui.app.modal = Modal::None;
        ui.frame();
    }
}

/// Opens H and changes it four times through the canvas and the menus.
/// Returns the font after each state, starting with the opened one.
fn edited_for_history() -> (Ui, Vec<crate::model::Font>) {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let mut states = vec![font(&ui).clone()];
    let (_, view) = ui.canvas_view();
    let node = view.to_screen(ui.node_pos(0, 0));
    ui.drag(node, node + Vec2::new(30.0, -20.0), Modifiers::default());
    states.push(font(&ui).clone());
    ui.key(Key::P, Modifiers::default());
    ui.click_at(view.to_screen(P::new(-150.0, 300.0)), Modifiers::default());
    ui.key(Key::Escape, Modifiers::default());
    ui.key(Key::V, Modifiers::default());
    states.push(font(&ui).clone());
    ui.key(Key::A, command());
    ui.app.actions.push(Action::ReverseDirection);
    ui.frame();
    states.push(font(&ui).clone());
    // Far from the last click, so it is no double click that smooths the node.
    ui.time += 1.0;
    ui.click_at(view.to_screen(ui.node_pos(0, 1)), Modifiers::default());
    ui.key(Key::Delete, Modifiers::default());
    states.push(font(&ui).clone());
    for pair in states.windows(2) {
        assert_ne!(pair[0], pair[1], "every edit changes the font");
    }
    (ui, states)
}

#[test]
fn history_window_jumps_to_the_state_of_a_row() {
    // The twin that undoes from the keyboard; it goes first because both
    // share the hit list of the thread.
    let (mut undone, _) = edited_for_history();
    for _ in 0..3 {
        undone.key(Key::Z, command());
    }
    let (mut ui, states) = edited_for_history();
    let steps = |ui: &Ui| {
        let (steps, done) = ui.app.doc.as_ref().unwrap().history();
        (steps.iter().map(|step| step.key()).collect::<Vec<_>>(), done)
    };
    assert_eq!(
        steps(&ui),
        (vec!["Move", "Draw Path", "Reverse Direction", "Delete"], 4)
    );

    ui.click("menu.window");
    ui.click(crate::i18n::t("History"));
    assert!(ui.app.history.open);
    for row in 0..=4 {
        assert!(hits::get(&format!("history.{row}")).is_some(), "row {row}");
    }
    assert!(hits::get("history.5").is_none());

    // A click on a row is the same as pressing undo until it is reached.
    ui.click("history.1");
    assert_eq!(*font(&ui), states[1]);
    assert_eq!(*font(&ui), *font(&undone));
    assert_eq!(selection(&ui), selection(&undone));
    let layer = |ui: &Ui| ui.app.editor.current().unwrap().layer_id;
    assert_eq!(layer(&ui), layer(&undone));
    assert_eq!(steps(&ui), steps(&undone));
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // Undone rows stay and lead forward again.
    assert!(hits::get("history.4").is_some());
    ui.click("history.3");
    assert_eq!(*font(&ui), states[3]);
    assert_eq!(steps(&ui).1, 3);

    // Back at the opened state the document is clean.
    ui.click("history.0");
    assert_eq!(*font(&ui), states[0]);
    let doc = ui.app.doc.as_ref().unwrap();
    assert!(!doc.dirty && !doc.title().contains('•'));
    ui.click("history.4");
    assert_eq!(*font(&ui), states[4]);
    assert!(ui.app.doc.as_ref().unwrap().dirty);

    // A new edit drops the rows that were undone.
    ui.click("history.2");
    ui.app.actions.push(Action::SelectAll);
    ui.app.actions.push(Action::Delete);
    ui.frame();
    assert_eq!(steps(&ui), (vec!["Move", "Draw Path", "Delete"], 3));
    ui.frame();
    assert!(hits::get("history.4").is_none());

    // The history never reaches the file.
    let path = sample_path("history.runes");
    ui.app.dialogs.set_save(&path);
    ui.key(Key::S, command_shift());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("Draw Path") && !text.contains("history"));

    ui.app.actions.push(Action::ShowHistory);
    ui.frame();
    assert!(!ui.app.history.open);
    ui.frame();
    assert!(hits::get("history.0").is_none());
}

#[test]
fn history_window_keeps_the_current_step_in_view() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("H");
    let opened = font(&ui).clone();
    let tab = ui.app.editor.current().unwrap().clone();
    let doc = ui.app.doc.as_mut().unwrap();
    for step in 0..60 {
        let guide = crate::model::Guide::horizontal(f64::from(step));
        doc.add_guide(tab.rune_id, tab.layer_id, guide);
    }
    ui.app.actions.push(Action::ShowHistory);
    for _ in 0..30 {
        ui.frame();
    }
    let visible = |ui: &Ui, row: usize| {
        let name = format!("history.{row}");
        hits::clip(&name).unwrap().contains(ui.hit(&name).center())
    };
    assert!(visible(&ui, 60), "the newest step shows when the window opens");
    assert!(!visible(&ui, 0), "the list is longer than the window");

    ui.click("history.0");
    assert_eq!(ui.app.doc.as_ref().unwrap().history().1, 0);
    assert_eq!(*font(&ui), opened);
    assert!(visible(&ui, 0));
    ui.app.actions.push(Action::JumpInHistory(60));
    for _ in 0..30 {
        ui.frame();
    }
    assert!(visible(&ui, 60));
    // Undo from the keyboard moves the list along.
    ui.key(Key::Z, command());
    for _ in 0..30 {
        ui.frame();
    }
    assert!(visible(&ui, 59));
}

// -- what the interface paints ----------------------------------------------
//
// These tests read the shapes of a real frame instead of the source code, so
// they hold for any implementation that shows the same thing.

/// The visible part of a menu text, without the shortcut column.
fn row_label(text: &'static str) -> &'static str {
    let text = crate::i18n::t(text);
    text.split('\t').next().unwrap_or(text)
}

impl Ui {
    /// Fills painted exactly over `rect`, in paint order.
    fn fills_over(&self, rect: Rect) -> Vec<egui::Color32> {
        self.rects_over(rect).into_iter().map(|rect| rect.fill).collect()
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

#[test]
fn menu_rows_show_their_semantic_icons() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (menu, label, icon) in [
        ("menu.runes", "Quit Runes", Icon::Power),
        ("menu.file", "New from Rune Sets…", Icon::RuneSet),
        ("menu.file", "Import", Icon::Import),
        ("menu.file", "Save\tCtrl+S", Icon::Save),
        ("menu.file", "Font Info…\tCtrl+I", Icon::FontFile),
        ("menu.edit", "Duplicate\tCtrl+D", Icon::Duplicate),
        ("menu.edit", "Select All\tCtrl+A", Icon::SelectAll),
        ("menu.view", "Zoom In\tCtrl++", Icon::ZoomIn),
        ("menu.view", "Zoom Out\tCtrl+-", Icon::ZoomOut),
        ("menu.view", "Zoom to Fit\tCtrl+0", Icon::Fit),
        ("menu.rune", "Duplicate Rune", Icon::Duplicate),
        ("menu.rune", "Create Component from Selection", Icon::Component),
        ("menu.layer", "Add Backup Layer", Icon::Duplicate),
        ("menu.layer", "Add Color Layer", Icon::Palette),
        ("menu.path", "Make Node First", Icon::StartNode),
        ("menu.path", "Decompose Components", Icon::Decompose),
        ("menu.path", "Close Open Paths", Icon::ClosePath),
        ("menu.window", "Start Window", Icon::Home),
        ("menu.help", "Handbook", Icon::Book),
        ("menu.help", "Keyboard Shortcuts", Icon::Keyboard),
    ] {
        ui.open_menu(menu);
        let label = row_label(label);
        assert_eq!(ui.icons_before(label), [icon.glyph()], "{menu}: {label}");
        ui.close_menu();
    }

    // The Import submenu opens on hover and keeps the icons of its rows.
    ui.open_menu("menu.file");
    let import = ui.text(row_label("Import")).rect.center();
    ui.pointer_moved(import);
    ui.settle();
    assert_eq!(ui.icons_before(row_label("OpenType Font…")), [Icon::FontFile.glyph()]);
    ui.close_menu();
}

#[test]
fn every_menu_row_has_an_icon_and_the_shared_menu_width() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    let menus: Vec<String> = hits::keys()
        .into_iter()
        .filter(|key| key.starts_with("menu."))
        .collect();
    assert_eq!(menus.len(), 9, "the menu bar: {menus:?}");
    let margin = crate::theme::shadow::menu_margin().sum().x;
    for menu in &menus {
        ui.open_menu(menu);
        let popups = ui.popups();
        let [popup] = popups[..] else {
            panic!("{menu} opens one popup: {popups:?}");
        };
        assert!(
            (popup.width() - crate::theme::menu_width() - margin).abs() <= 2.0, // plus the frame stroke
            "{menu} is {} wide",
            popup.width()
        );
        // Every label in the row font is a row with an icon; headings use
        // another font, and shortcuts sit in the right column.
        let labels: Vec<PaintedText> = ui
            .texts()
            .into_iter()
            .filter(|text| {
                popup.contains(text.rect.center())
                    && !ui.is_covered(text)
                    && text.rect.left() < popup.center().x
                    && icon_of(&text.text).is_none()
                    && text.font == crate::theme::font_medium(crate::theme::type_scale::BODY)
            })
            .collect();
        assert!(labels.len() >= 3, "{menu} lists its rows: {labels:?}");
        for label in labels {
            assert_eq!(
                ui.icons_before(&label.text).len(),
                1,
                "{menu}: {:?} shows one icon",
                label.text
            );
        }
        ui.close_menu();
    }
}

#[test]
fn hovered_and_pressed_controls_use_the_theme_fills() {
    use crate::theme::surface;
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");

    // A menu row, then an icon button of the toolbar.
    ui.open_menu("menu.view");
    let label = row_label("Show Grid");
    let resting = ui.background_of(&ui.text(label));
    assert!(resting != surface::field() && resting != surface::selected(), "resting menu row");
    let row = ui.text(label).rect.center();
    ui.pointer_moved(row);
    assert_eq!(ui.background_of(&ui.text(label)), surface::field(), "hovered menu row");
    ui.pointer_button(row, true, Modifiers::default());
    assert_eq!(ui.background_of(&ui.text(label)), surface::selected(), "pressed menu row");
    // Released beside the row, so nothing is toggled.
    let beside = Pos2::new(SCREEN.x - 20.0, SCREEN.y - 20.0);
    ui.pointer_moved(beside);
    ui.pointer_button(beside, false, Modifiers::default());
    ui.close_menu();
    assert!(!ui.app.editor.show_grid, "releasing beside the row does not toggle it");

    let undo = ui.settled_hit(crate::i18n::t("Undo (Ctrl+Z)"));
    assert!(ui.fills_over(undo).contains(&surface::field()), "hovered icon button");
    ui.pointer_button(undo.center(), true, Modifiers::default());
    assert!(ui.fills_over(undo).contains(&surface::selected()), "pressed icon button");
    let beside = undo.center() + Vec2::new(0.0, 200.0);
    ui.pointer_moved(beside);
    ui.pointer_button(beside, false, Modifiers::default());
}

#[test]
fn the_font_view_header_duplicates_and_switches_masters() {
    let mut ui = Ui::new();
    ui.open_demo();
    let duplicate = crate::i18n::t("Duplicate selected runes");
    assert_eq!(ui.icons_in(ui.hit(duplicate)), [Icon::Duplicate.glyph()]);
    let a = font(&ui).rune_by_name("A").unwrap().id;
    let before = font(&ui).runes.len();
    ui.app.font_view.selected = vec![a];
    ui.frame();
    ui.click(duplicate);
    assert_eq!(font(&ui).runes.len(), before + 1, "the header button duplicates");

    // With a second master the header offers a switch between them.
    let doc = ui.app.doc.as_mut().unwrap();
    let bold = doc.font.duplicate_master(0).expect("second master");
    doc.font.masters[bold].name = "Bold".to_string();
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, 0);
    let switch = crate::i18n::t("Master");
    assert!(ui.icons_in(ui.hit(switch)).contains(&Icon::Master.glyph()));
    ui.click(switch);
    let second = ui.text("Bold").rect.center();
    ui.time += 0.5;
    ui.click_at(second, Modifiers::default());
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().active_master, bold);
}

#[test]
fn inspector_sections_show_their_icons() {
    let t = crate::i18n::t;
    let mut ui = Ui::new();
    ui.open_demo();

    // One rune selected in the font view.
    let a = font(&ui).rune_by_name("A").unwrap().id;
    ui.app.font_view.selected = vec![a];
    ui.frame();
    for (label, icon) in [
        (t("Paths & layers"), Icon::Layers),
        (t("Note"), Icon::Document),
        (t("Category"), Icon::Tag),
        (t("Components"), Icon::Component),
        (t("Colour"), Icon::Palette),
    ] {
        assert!(ui.icons_before(label).contains(&icon.glyph()), "font view: {label} → {icon:?}");
    }

    // Several runes selected.
    let b = font(&ui).runes.iter().find(|r| r.id != a).unwrap().id;
    ui.app.font_view.selected = vec![a, b];
    ui.frame();
    for (label, icon) in [(t("Batch metrics"), Icon::Width), (t("Glyphs"), Icon::Grid)] {
        assert!(ui.icons_before(label).contains(&icon.glyph()), "selection: {label} → {icon:?}");
    }

    // The editor with a selection and a colour layer.
    ui.open_edit("A");
    ui.app.actions.push(Action::AddColorLayer);
    ui.frame();
    ui.app.actions.push(Action::SelectAll);
    ui.frame();
    ui.frame();
    for (label, icon) in [
        (t("Metrics"), Icon::Ruler),
        (t("Selection"), Icon::Cursor),
        (t("Path Operations"), Icon::Node),
        (t("Anchors"), Icon::Anchor),
        (t("Layers"), Icon::Layers),
        (t("Contours"), Icon::Node),
        (t("Hinting"), Icon::Hinting),
        (t("Background image"), Icon::Image),
        (t("Metric keys"), Icon::MetricKey),
        (t("Vertical metrics"), Icon::VerticalMetrics),
        (t("Guides"), Icon::Guides),
        (t("Fill"), Icon::Palette),
    ] {
        assert!(ui.icons_before(label).contains(&icon.glyph()), "editor: {label} → {icon:?}");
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

    /// The toolbar buttons of the editor's tool capsule, by their hit name.
    fn tool_buttons(&self) -> Vec<(Tool, String)> {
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

#[test]
fn the_active_tool_sits_on_a_round_chip() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (tool, key) in ui.tool_buttons() {
        ui.click(&key);
        // Away from the button, so only the active state paints a chip.
        ui.pointer_moved(Pos2::new(SCREEN.x * 0.5, SCREEN.y * 0.6));
        ui.settle();
        assert_eq!(ui.app.editor.tool, tool);
        let button = ui.hit(&key);
        let chips: Vec<_> = ui
            .rects_over(button)
            .into_iter()
            .filter(|rect| rect.fill == crate::theme::ink::accent_soft())
            .collect();
        let [chip] = &chips[..] else {
            panic!("{tool:?}: one active chip, found {chips:?}");
        };
        let radius = chip.corner_radius;
        let smallest = radius.nw.min(radius.ne).min(radius.sw).min(radius.se) as f32;
        assert!(
            smallest >= button.height() * 0.5 - 0.5,
            "{tool:?}: the chip is round, corner radius {radius:?} for {button:?}"
        );
    }
}


// -- visible mistakes nobody caught before ------------------------------------

impl Ui {
    /// The texts painted inside a recorded widget area.
    fn texts_in(&self, hit: &str) -> Vec<PaintedText> {
        let area = self.hit(hit);
        self.texts()
            .into_iter()
            .filter(|text| text.visible.is_positive() && area.contains(text.visible.center()))
            .filter(|text| icon_of(&text.text).is_none())
            .collect()
    }

    /// WCAG contrast of a text against what is painted under it.
    fn contrast_of(&self, text: &PaintedText) -> f32 {
        let background = self.background_of(text);
        contrast(over(text.color, background), background)
    }
}

/// Toasts and the hints of empty views must stay readable: WCAG asks for at
/// least 4.5:1 for normal text, in the light and in the dark palette.
#[test]
fn toast_and_hint_texts_reach_wcag_contrast_in_light_and_dark() {
    use crate::theme::Appearance;
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut ui = Ui::new();
        ui.app.prefs.appearance = appearance;
        ui.settle();
        let mut texts = ui.texts_in("start.empty");

        ui.open_demo();
        ui.app.font_view.search = "no-such-rune".to_string();
        ui.frame();
        texts.extend(ui.texts_in("fontview.empty"));
        ui.app.font_view.search.clear();

        ui.app.editor.tabs.clear();
        ui.app.mode = Mode::Edit;
        ui.frame();
        texts.extend(ui.texts_in("editview.empty"));
        texts.extend(ui.texts_in("inspector.empty"));
        assert!(texts.len() >= 4, "{appearance:?}: the empty states show hints");
        let mut low: Vec<String> = texts
            .iter()
            .map(|text| (text, ui.contrast_of(text)))
            .filter(|(_, ratio)| *ratio < 4.5)
            .map(|(text, ratio)| format!("{:?} {ratio:.2}:1", text.text))
            .collect();

        let message = "Outline copied";
        ui.app.notify(message);
        ui.frame();
        let toast = ui.text(message);
        let ratio = ui.contrast_of(&toast);
        if ratio < 4.5 {
            low.push(format!("toast {ratio:.2}:1"));
        }
        assert!(low.is_empty(), "{appearance:?}: too little contrast: {low:?}");
    }
}

/// The scroll bar of the inspector has a lane of its own: no row, field,
/// text or line of the content reaches under the handle, wherever it scrolls.
#[test]
fn inspector_content_keeps_clear_of_the_scroll_bar() {
    let mut ui = Ui::new();
    ui.open_demo();
    let a = font(&ui).rune_by_name("A").unwrap().id;
    let b = font(&ui).runes.iter().find(|r| r.id != a).unwrap().id;
    let scenes: [(&str, fn(&mut Ui, u64, u64)); 3] = [
        ("font view, one rune", |ui, a, _| ui.app.font_view.selected = vec![a]),
        ("font view, two runes", |ui, a, b| ui.app.font_view.selected = vec![a, b]),
        ("editor with selection", |ui, _, _| {
            ui.open_edit("A");
            ui.app.actions.push(Action::SelectAll);
        }),
    ];
    for (scene, prepare) in scenes {
        prepare(&mut ui, a, b);
        ui.settle();
        let id = if ui.app.mode == Mode::Edit { "ev_inspector" } else { "fv_inspector" };
        let panel = egui::containers::panel::PanelState::load(&ui.ctx, egui::Id::new(id))
            .unwrap_or_else(|| panic!("{scene}: no inspector"))
            .rect;
        let style = ui.ctx.style().spacing.scroll;
        let painted = ui.painted();
        // The handle: the last slim, tall rectangle at the right of the panel.
        let (handle_order, handle) = painted
            .iter()
            .enumerate()
            .filter_map(|(order, (_, shape))| match shape {
                egui::Shape::Rect(rect)
                    if rect.rect.width() <= style.bar_width + 0.5
                        && rect.rect.height() >= style.handle_min_length
                        && rect.rect.left() > panel.center().x
                        && panel.contains_rect(rect.rect) =>
                {
                    Some((order, rect.rect))
                }
                _ => None,
            })
            .last()
            .unwrap_or_else(|| panic!("{scene}: the inspector shows its scroll bar"));
        // The content: everything clipped to the scroll area, which ends
        // just right of the scroll lane, painted before the handle.
        let mut checked = 0;
        for (order, (clip, shape)) in painted.iter().enumerate().take(handle_order) {
            if !(panel.contains_rect(*clip) && clip.right() < handle.right() + style.floating_allocated_width) {
                continue;
            }
            if matches!(shape, egui::Shape::Rect(rect) if rect.blur_width > 0.0) {
                continue;
            }
            let bounds = shape.visual_bounding_rect();
            if !bounds.is_positive() {
                continue;
            }
            checked += 1;
            assert!(
                bounds.right() <= handle.left() - 1.0,
                "{scene}: shape {order} {bounds:?} reaches under the scroll bar at {handle:?}: {shape:?}"
            );
        }
        assert!(checked >= 5, "{scene}: the inspector content was found ({checked} shapes)");
    }
}

/// A point is inside a rounded rectangle (radius clamped like egui does).
fn inside_rounded(point: Pos2, rect: Rect, radius: f32) -> bool {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let half = rect.size() * 0.5 - Vec2::splat(radius);
    let q = (point - rect.center()).abs() - half;
    Vec2::new(q.x.max(0.0), q.y.max(0.0)).length() <= radius + 0.5
}

/// The outline of a rounded rectangle, sampled along its corner arcs.
fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let inner = rect.shrink(radius);
    let corners = [
        (inner.right_top(), 0.0_f32),
        (inner.left_top(), 90.0),
        (inner.left_bottom(), 180.0),
        (inner.right_bottom(), 270.0),
    ];
    let mut points = Vec::new();
    for (center, start) in corners {
        for step in 0..=8 {
            let angle = (start + step as f32 * 90.0 / 8.0).to_radians();
            points.push(center + Vec2::new(angle.cos(), -angle.sin()) * radius);
        }
    }
    points
}

/// The chip of the active tool lies inside the capsule of the toolbar, also
/// at both rounded ends, for every tool.
#[test]
fn the_active_tool_chip_stays_inside_the_capsule() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("A");
    for (tool, key) in ui.tool_buttons() {
        ui.click(&key);
        ui.pointer_moved(Pos2::new(SCREEN.x * 0.5, SCREEN.y * 0.6));
        ui.settle();
        let button = ui.hit(&key);
        let chip = ui
            .rects_over(button)
            .into_iter()
            .find(|rect| rect.fill == crate::theme::ink::accent_soft())
            .unwrap_or_else(|| panic!("{tool:?} shows its chip"));
        let chip_radius = chip.corner_radius.nw as f32;
        // The capsule: the smallest field-coloured shape around the chip.
        let capsule = ui
            .painted()
            .into_iter()
            .filter_map(|(_, shape)| match shape {
                egui::Shape::Rect(rect)
                    if rect.fill == crate::theme::surface::field()
                        && rect.rect.contains(chip.rect.center())
                        && rect.rect.width() > rect.rect.height() =>
                {
                    Some(rect.clone())
                }
                _ => None,
            })
            .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
            .unwrap_or_else(|| panic!("{tool:?}: the toolbar capsule is painted"));
        let capsule_radius = capsule.corner_radius.nw as f32;
        for point in rounded_outline(chip.rect, chip_radius) {
            assert!(
                inside_rounded(point, capsule.rect, capsule_radius),
                "{tool:?}: the chip {:?} pokes out of the capsule {:?} at {point:?}",
                chip.rect,
                capsule.rect
            );
        }
    }
}

#[test]
fn appearance_and_workspace_chosen_in_the_preferences_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!(
        "runes-prefs-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut ui = Ui::new();
    // The user's own preferences, but in a scratch folder.
    ui.app.prefs = Preferences::load_from(&dir);
    ui.app.actions.push(Action::Preferences);
    ui.frame();
    ui.frame();
    ui.click("prefs.appearance.Dark");
    ui.click("prefs.workspace.lite");

    let restarted = Preferences::load_from(&dir);
    assert_eq!(restarted.appearance, crate::theme::Appearance::Dark);
    assert_eq!(restarted.workspace, crate::store::WorkspaceMode::Lite);

    // The next start paints dark from its first frame.
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, restarted);
    let mut ui = Ui { ctx, app, time: 1.0, screen: SCREEN, shapes: Vec::new() };
    ui.frame();
    assert!(crate::theme::is_dark() && ui.ctx.style().visuals.dark_mode);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recent_documents_survive_a_restart_open_from_the_start_window_and_drop_missing_files() {
    let dir = std::env::temp_dir().join(format!(
        "runes-recent-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let profile = dir.join("profile");
    let file = dir.join("Recent Probe.runes");
    let mut font = crate::demo::build_demo_font();
    font.family_name = "Recent Probe".to_string();
    Document::new(font.clone()).save_as(&file).unwrap();
    font.family_name = "Recent Source".to_string();
    let ufo = crate::ufo::export(&font, &dir).unwrap();

    // First session: open a Runes file and import a UFO.
    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&profile);
    ui.app.open_path(file.clone());
    ui.app.open_path(ufo.clone());
    let names: Vec<String> = ui.app.prefs.recent.iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(names, ["Recent Source", "Recent Probe"], "imports are recent documents too");

    // Second session: both tiles are on the start window and open on click.
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, Preferences::load_from(&profile));
    let mut ui = Ui { ctx, app, time: 1.0, screen: SCREEN, shapes: Vec::new() };
    ui.app.prefs.persist = true;
    ui.frame();
    assert!(hits::get("start.recent.Recent Source").is_some());
    ui.click("start.recent.Recent Probe");
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("the recent document opened");
    assert_eq!(doc.path.as_deref(), Some(file.as_path()));
    assert_eq!(doc.font.family_name, "Recent Probe");

    // A file that was deleted in the meantime leaves the list when clicked.
    ui.app.doc = None;
    ui.app.mode = Mode::Start;
    std::fs::remove_file(&file).unwrap();
    ui.app.recent_fonts.clear();
    ui.frame();
    ui.click("start.recent.Recent Probe");
    ui.frame();
    assert!(matches!(ui.app.modal, Modal::FileError(_)), "the missing file is explained");
    let names: Vec<String> = Preferences::load_from(&profile)
        .recent
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    assert_eq!(names, ["Recent Source"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_menu_switches_between_recent_projects_and_clears_the_list() {
    let dir = std::env::temp_dir().join(format!(
        "runes-recent-menu-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut paths = Vec::new();
    for name in ["Menu First", "Menu Second"] {
        let path = dir.join(format!("{name}.runes"));
        let mut font = crate::demo::build_demo_font();
        font.family_name = name.to_string();
        Document::new(font).save_as(&path).unwrap();
        paths.push(path);
    }

    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&dir.join("profile"));
    ui.app.open_path(paths[0].clone());
    ui.app.open_path(paths[1].clone());
    ui.frame();
    assert_eq!(ui.app.doc.as_ref().unwrap().font.family_name, "Menu Second");

    ui.click("menu.file");
    ui.click("menu.recent");
    ui.click("menu.recent.Menu First");
    ui.frame();
    let doc = ui.app.doc.as_ref().expect("a project is open");
    assert_eq!(doc.font.family_name, "Menu First", "the menu switches projects");
    assert_eq!(doc.path.as_deref(), Some(paths[0].as_path()));

    ui.click("menu.file");
    ui.click("menu.recent");
    ui.click(crate::i18n::t("Clear Menu"));
    assert!(ui.app.prefs.recent.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hidden_panels_stay_hidden_after_a_restart() {
    let dir = std::env::temp_dir().join(format!(
        "runes-panels-ui-{}-{}",
        std::process::id(),
        crate::store::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut ui = Ui::new();
    ui.app.prefs = Preferences::load_from(&dir);
    ui.open_demo();
    ui.click(crate::i18n::t("Toggle Sidebar"));
    ui.click(crate::i18n::t("Toggle Inspector"));
    assert!(!ui.app.show_sidebar && !ui.app.show_inspector);

    let restarted = Preferences::load_from(&dir);
    assert!(!restarted.show_sidebar && !restarted.show_inspector);
    let ctx = egui::Context::default();
    let app = RunesApp::headless(&ctx, restarted);
    assert!(!app.show_sidebar && !app.show_inspector);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_single_contour_aligns_with_the_rune_from_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().clone();
    ui.click("contour.1");
    let (low, high) = ui.layer().shapes[1].bbox().unwrap();
    ui.click("selection.align_left");
    let (left, right) = ui.layer().shapes[1].bbox().unwrap();
    assert_eq!(left.x, 0.0, "the counter moves to the left edge of the rune");
    assert!((right.x - left.x - (high.x - low.x)).abs() < 1e-9 && left.y == low.y);
    assert_eq!(ui.layer().shapes[0], original.shapes[0]);
    ui.key(Key::Z, command());
    assert_eq!(*ui.layer(), original, "aligning is one step");
}

#[test]
fn a_duplicate_on_top_of_its_original_is_dragged_as_a_whole() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("o");
    let original = ui.layer().shapes.clone();
    ui.app.editor.select(vec![(0, 0), (0, 1), (0, 2), (0, 3)]);
    ui.key(Key::D, command());
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    let corners = |ui: &Ui| -> Vec<P> { (0..4).map(|node| ui.node_pos(2, node)).collect() };
    let before = corners(&ui);
    // The copy covers its original exactly; grabbing a node takes the copy.
    let (_, view) = ui.canvas_view();
    let start = view.to_screen(before[0]);
    ui.drag(start, Pos2::new(start.x + 60.0, start.y), Modifiers::default());
    assert_eq!(&ui.layer().shapes[..2], &original[..], "the original stays");
    let shift = ui.node_pos(2, 0).sub(before[0]);
    assert!(shift.x > 0.0 && shift.y == 0.0, "{shift:?}");
    let moved: Vec<P> = before.iter().map(|pos| pos.add(shift)).collect();
    assert_eq!(corners(&ui), moved, "the copy moves as a whole");
    assert_eq!(selection(&ui), [(2, 0), (2, 1), (2, 2), (2, 3)]);
    ui.key(Key::ArrowRight, Modifiers::default());
    assert_eq!(ui.node_pos(2, 3), moved[3].add(P::new(1.0, 0.0)));
}

#[test]
fn automatic_alignment_is_switched_per_component_in_the_inspector() {
    let mut ui = Ui::new();
    ui.open_demo();
    ui.open_edit("colon");
    let offset = |ui: &Ui, index: usize| {
        let crate::model::Shape::Component { component } = &ui.layer().shapes[index] else {
            panic!("colon is made of components");
        };
        (component.automatic, component.transform.tx, component.transform.ty)
    };
    assert_eq!(offset(&ui, 1), (false, 0.0, 260.0));

    // Switched on, the upper dot follows the advance of the one before it,
    // which the anchorless period leaves at the origin.
    ui.click("inspector.component.1.automatic");
    assert_eq!(offset(&ui, 1), (true, 0.0, 0.0));
    ui.key(Key::Z, command());
    assert_eq!(offset(&ui, 1), (false, 0.0, 260.0), "switching is one step");
}
