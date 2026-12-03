use eframe::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, Vec2};

use crate::app::{Modal, RunesApp};
use crate::store::Preferences;
use crate::ui::hits;

struct Driver {
    ctx: egui::Context,
    app: RunesApp,
    time: f64,
}

impl Driver {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let app = RunesApp::headless(&ctx, Preferences::default());
        let mut driver = Self { ctx, app, time: 1.0 };
        driver.frame(Vec::new());
        driver
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.02;
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0)));
        input.time = Some(self.time);
        input.focused = true;
        input.events = events;
        let ctx = self.ctx.clone();
        let app = &mut self.app;
        let _ = ctx.run(input, |ctx| app.ui(ctx));
    }

    /// Clicks a recorded widget once, as a user would, and lets the
    /// dialog settle for a few frames.
    fn click(&mut self, name: &str) {
        for _ in 0..10 {
            self.frame(Vec::new());
        }
        let pos = hits::get(name)
            .unwrap_or_else(|| panic!("no widget named {name:?}; available: {:?}", hits::keys()))
            .center();
        self.time += 0.5;
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
        for _ in 0..10 {
            self.frame(Vec::new());
        }
    }
}

#[test]
fn about_closes_with_one_click_on_close() {
    let mut driver = Driver::new();
    for _ in 0..2 {
        driver.click(crate::i18n::t("About Runes"));
        assert!(matches!(driver.app.modal, Modal::About));
        assert!(
            hits::get("about.close").is_some(),
            "the dialog shows its whole content, not a collapsed title bar"
        );
        driver.click("about.close");
        assert!(
            matches!(driver.app.modal, Modal::None),
            "one click on Close closes About"
        );
        assert!(hits::get("about.close").is_none());
    }
}
