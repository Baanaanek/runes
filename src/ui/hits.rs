//! Rect registry for interaction tests.
//!
//! Widgets record the rectangle they were given under a readable key. The
//! automated UI tests then click those rectangles through synthetic pointer
//! events, so the real widgets receive the real input path. Nothing in the
//! editor reads this registry while running normally.

use std::cell::RefCell;
use std::collections::HashMap;

use eframe::egui::{Rect, Ui};

thread_local! {
    static HITS: RefCell<HashMap<String, (Rect, Rect)>> = RefCell::new(HashMap::new());
}

/// Clears the registry before a new frame is laid out.
pub fn begin_frame() {
    HITS.with(|hits| hits.borrow_mut().clear());
}

pub fn record(ui: &Ui, name: impl Into<String>, rect: Rect) {
    HITS.with(|hits| {
        hits.borrow_mut()
            .insert(name.into(), (rect, ui.clip_rect()));
    });
}

pub fn record_raw(name: impl Into<String>, rect: Rect) {
    HITS.with(|hits| {
        hits.borrow_mut()
            .insert(name.into(), (rect, Rect::EVERYTHING));
    });
}

pub fn get(name: &str) -> Option<Rect> {
    HITS.with(|hits| hits.borrow().get(name).map(|(rect, _)| *rect))
}

/// The area the widget is visible in. A widget outside of it was scrolled away.
pub fn clip(name: &str) -> Option<Rect> {
    HITS.with(|hits| hits.borrow().get(name).map(|(_, clip)| *clip))
}

pub fn keys() -> Vec<String> {
    HITS.with(|hits| hits.borrow().keys().cloned().collect())
}
