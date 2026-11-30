//! Visual language of Runes: warm paper surfaces, graphite ink and a vermilion
//! accent. Everything is defined here so panels stay consistent.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub mod ink {
    use eframe::egui::Color32;

    pub const TEXT: Color32 = Color32::from_rgb(32, 30, 27);
    pub const TEXT_STRONG: Color32 = Color32::from_rgb(22, 20, 18);
    pub const MUTED: Color32 = Color32::from_rgb(138, 132, 123);
    pub const FAINT: Color32 = Color32::from_rgb(178, 172, 162);
    pub const ACCENT: Color32 = Color32::from_rgb(191, 78, 45);
    pub const ACCENT_SOFT: Color32 = Color32::from_rgb(246, 231, 224);
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(158, 60, 32);
    pub const INK_BLUE: Color32 = Color32::from_rgb(51, 88, 129);
    pub const NODE_SMOOTH: Color32 = Color32::from_rgb(58, 138, 92);
    pub const NODE_CORNER: Color32 = Color32::from_rgb(56, 100, 148);
    pub const NODE_SELECTED: Color32 = Color32::from_rgb(191, 78, 45);
}

pub mod surface {
    use eframe::egui::Color32;

    pub const PAPER: Color32 = Color32::from_rgb(244, 242, 238);
    pub const PANEL: Color32 = Color32::from_rgb(251, 250, 248);
    pub const PANEL_RAISED: Color32 = Color32::from_rgb(255, 255, 255);
    pub const CANVAS: Color32 = Color32::from_rgb(246, 244, 240);
    pub const BORDER: Color32 = Color32::from_rgb(224, 219, 210);
    pub const BORDER_SOFT: Color32 = Color32::from_rgb(235, 231, 224);
    pub const HOVER: Color32 = Color32::from_rgb(238, 235, 229);
    pub const SELECTED: Color32 = Color32::from_rgb(233, 228, 219);
    pub const SHADOW: Color32 = Color32::from_rgba_premultiplied(40, 34, 28, 22);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius;

impl Radius {
    pub const SM: CornerRadius = CornerRadius::same(6);
    pub const MD: CornerRadius = CornerRadius::same(9);
    pub const LG: CornerRadius = CornerRadius::same(14);
    pub const XL: CornerRadius = CornerRadius::same(20);
    pub const FULL: CornerRadius = CornerRadius::same(255);
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub row_height: f32,
    pub sidebar_width: f32,
    pub inspector_width: f32,
    pub toolbar_height: f32,
    pub menubar_height: f32,
    pub statusbar_height: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            row_height: 26.0,
            sidebar_width: 248.0,
            inspector_width: 292.0,
            toolbar_height: 46.0,
            menubar_height: 34.0,
            statusbar_height: 26.0,
        }
    }
}

/// Font families used across the app.
pub fn family_regular() -> FontFamily {
    FontFamily::Proportional
}

pub fn family_bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, family_regular())
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, family_bold())
}

fn load_font(data: Vec<u8>) -> Option<egui::FontData> {
    Some(egui::FontData::from_owned(data))
}

/// Installs fonts and style. Uses the Windows UI font when available and falls
/// back to egui's bundled fonts on other platforms.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let bold_data = if cfg!(windows) {
        std::fs::read("C:/Windows/Fonts/segoeuib.ttf").ok()
    } else {
        None
    };
    let regular_data = if cfg!(windows) {
        std::fs::read("C:/Windows/Fonts/segoeui.ttf")
            .ok()
            .or_else(|| std::fs::read("C:/Windows/Fonts/calibri.ttf").ok())
    } else {
        None
    };

    if let Some(data) = regular_data.and_then(load_font) {
        fonts
            .font_data
            .insert("runes-ui".to_owned(), std::sync::Arc::new(data));
        fonts.families.insert(
            FontFamily::Proportional,
            vec!["runes-ui".to_owned(), "NotoEmoji-Regular".to_owned()],
        );
    }
    if let Some(data) = bold_data.and_then(load_font) {
        fonts
            .font_data
            .insert("runes-bold".to_owned(), std::sync::Arc::new(data));
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            vec!["runes-bold".to_owned(), "runes-ui".to_owned()],
        );
    } else {
        // Fall back to the default proportional family so bold text still works.
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            vec!["Ubuntu-Light".to_owned()],
        );
    }

    fonts.families.insert(
        FontFamily::Monospace,
        vec![
            "Hack".to_owned(),
            "Ubuntu-Light".to_owned(),
            "NotoEmoji-Regular".to_owned(),
        ],
    );

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, font_bold(17.0)),
        (TextStyle::Body, font(13.5)),
        (TextStyle::Button, font(13.0)),
        (TextStyle::Small, font(11.0)),
        (
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
    ]
    .into();

    let visuals = &mut style.visuals;
    visuals.dark_mode = false;
    visuals.override_text_color = Some(ink::TEXT);
    visuals.panel_fill = surface::PAPER;
    visuals.window_fill = surface::PANEL_RAISED;
    visuals.extreme_bg_color = surface::PANEL_RAISED;
    visuals.faint_bg_color = surface::PAPER;
    visuals.window_stroke = Stroke::new(1.0_f32, surface::BORDER);
    visuals.selection.bg_fill = ink::ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ink::ACCENT);
    visuals.hyperlink_color = ink::INK_BLUE;
    visuals.window_corner_radius = Radius::LG;
    visuals.menu_corner_radius = Radius::MD;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_rgba_premultiplied(30, 24, 18, 38),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_premultiplied(30, 24, 18, 30),
    };

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = surface::PANEL;
    widgets.noninteractive.weak_bg_fill = surface::PANEL;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, surface::BORDER_SOFT);
    widgets.noninteractive.corner_radius = Radius::SM;
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, ink::TEXT);

    widgets.inactive.bg_fill = surface::PANEL_RAISED;
    widgets.inactive.weak_bg_fill = surface::PANEL_RAISED;
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, surface::BORDER);
    widgets.inactive.corner_radius = Radius::SM;
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, ink::TEXT);

    widgets.hovered.bg_fill = surface::HOVER;
    widgets.hovered.weak_bg_fill = surface::HOVER;
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, surface::BORDER);
    widgets.hovered.corner_radius = Radius::SM;
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ink::TEXT_STRONG);

    widgets.active.bg_fill = surface::SELECTED;
    widgets.active.weak_bg_fill = surface::SELECTED;
    widgets.active.bg_stroke = Stroke::new(1.0_f32, surface::BORDER);
    widgets.active.corner_radius = Radius::SM;
    widgets.active.fg_stroke = Stroke::new(1.0_f32, ink::TEXT_STRONG);

    widgets.open.bg_fill = surface::HOVER;
    widgets.open.weak_bg_fill = surface::HOVER;
    widgets.open.bg_stroke = Stroke::new(1.0_f32, surface::BORDER);
    widgets.open.corner_radius = Radius::SM;
    widgets.open.fg_stroke = Stroke::new(1.0_f32, ink::TEXT_STRONG);

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.indent = 16.0;
    style.spacing.interact_size = egui::vec2(30.0, 26.0);
    style.spacing.slider_width = 120.0;
    style.spacing.text_edit_width = 160.0;

    ctx.set_style(style);
}

/// Draws the app icon: a raido rune cut from a warm vermilion square.
pub fn paint_logo(painter: &egui::Painter, rect: egui::Rect, accent: Color32, mark: Color32) {
    painter.rect_filled(rect, Radius::LG, accent);
    let inner = rect.shrink(rect.width() * 0.24);
    let (w, h) = (inner.width(), inner.height());
    let stroke = Stroke::new((w * 0.135).max(2.0), mark);
    let pt = |x: f32, y: f32| egui::pos2(inner.left() + w * x, inner.top() + h * y);
    // Stem.
    painter.line_segment([pt(0.16, 0.10), pt(0.16, 0.92)], stroke);
    // Bowl of the rune.
    painter.line_segment([pt(0.16, 0.12), pt(0.74, 0.12)], stroke);
    painter.line_segment([pt(0.74, 0.12), pt(0.56, 0.46)], stroke);
    painter.line_segment([pt(0.56, 0.46), pt(0.16, 0.46)], stroke);
    // Leg.
    painter.line_segment([pt(0.22, 0.44), pt(0.82, 0.90)], stroke);
}

/// Rasterises the app icon (64×64 RGBA) for the window/taskbar.
pub fn app_icon_rgba() -> Vec<u8> {
    const SIZE: u32 = 64;
    let mut out = vec![0u8; (SIZE * SIZE * 4) as usize];
    let accent = [191.0f32, 78.0, 45.0];
    let cream = [252.0f32, 245.0, 239.0];
    let radius = 14.0f32;
    let n = SIZE as f32;
    let segments = [
        ([0.30f32, 0.20f32], [0.30f32, 0.82f32]),
        ([0.30f32, 0.21f32], [0.68f32, 0.21f32]),
        ([0.68f32, 0.21f32], [0.55f32, 0.46f32]),
        ([0.55f32, 0.46f32], [0.30f32, 0.46f32]),
        ([0.34f32, 0.45f32], [0.72f32, 0.81f32]),
    ];
    let thickness = 4.2f32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            // Signed distance to a rounded rectangle centred in the icon.
            let half = n * 0.5 - radius;
            let qx = (px - n * 0.5).abs() - half;
            let qy = (py - n * 0.5).abs() - half;
            let outside =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
            let mut color = accent;
            let alpha = (0.5 - outside).clamp(0.0, 1.0);
            for (a, b) in segments {
                let ax = a[0] * n;
                let ay = a[1] * n;
                let bx = b[0] * n;
                let by = b[1] * n;
                let (dx, dy) = (bx - ax, by - ay);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let ex = ax + dx * t - px;
                let ey = ay + dy * t - py;
                let distance = (ex * ex + ey * ey).sqrt();
                let stroke_alpha = (thickness - distance + 0.5).clamp(0.0, 1.0);
                if stroke_alpha > 0.0 {
                    color = [
                        color[0] * (1.0 - stroke_alpha) + cream[0] * stroke_alpha,
                        color[1] * (1.0 - stroke_alpha) + cream[1] * stroke_alpha,
                        color[2] * (1.0 - stroke_alpha) + cream[2] * stroke_alpha,
                    ];
                }
            }
            if alpha > 0.0 {
                let index = ((y * SIZE + x) * 4) as usize;
                out[index] = color[0] as u8;
                out[index + 1] = color[1] as u8;
                out[index + 2] = color[2] as u8;
                out[index + 3] = (alpha * 255.0) as u8;
            }
        }
    }
    out
}
