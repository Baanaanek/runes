//! Visual language of Runes: tinted paper surfaces, graphite ink and a vivid
//! accent. Four palettes are available; every role is derived from the three
//! supplied colors so panels, text and controls stay consistent.

use std::cell::Cell;
use std::sync::OnceLock;

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use serde::{Deserialize, Serialize};

/// Neutral paper base shared by every palette, so a cyan, magenta or orange
/// interface no longer inherits a green cast.
const PAPER: Color32 = Color32::from_rgb(0xF2, 0xF1, 0xEE);
/// Shared graphite ink for text and outlines. Palette dark tones stay reserved
/// for accent mixes, so no palette turns the whole interface navy or green.
const INK: Color32 = Color32::from_rgb(0x20, 0x23, 0x21);
const WHITE: Color32 = Color32::from_rgb(255, 255, 255);
const BLACK: Color32 = Color32::from_rgb(0, 0, 0);

/// A selectable appearance palette. The three source colors are the vivid
/// accent, the dark tone and the light tone, in that order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u8)]
pub enum Palette {
    #[default]
    Lime = 0,
    Magenta = 1,
    Cyan = 2,
    Orange = 3,
}

impl Palette {
    pub const ALL: [Self; 4] = [Self::Lime, Self::Magenta, Self::Cyan, Self::Orange];

    pub fn key(self) -> &'static str {
        match self {
            Self::Lime => "lime",
            Self::Magenta => "magenta",
            Self::Cyan => "cyan",
            Self::Orange => "orange",
        }
    }

    /// Translation key for the palette name.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Lime => "Lime",
            Self::Magenta => "Magenta",
            Self::Cyan => "Cyan",
            Self::Orange => "Orange",
        }
    }

    pub fn swatches(self) -> [Color32; 3] {
        let c = self.colors();
        [c.accent, c.text, c.paper]
    }

    pub fn colors(self) -> Colors {
        match self {
            Self::Lime => Colors::new(0x88E000, 0x1A2618),
            Self::Magenta => Colors::new(0xF53D83, 0x3A2125),
            Self::Cyan => Colors::new(0x0EB6E5, 0x1C333B),
            Self::Orange => Colors::new(0xFF6300, 0x452818),
        }
    }
}

/// Complete set of roles derived from one palette.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub accent: Color32,
    /// Accessible accent for small text, icons and outlines on light surfaces.
    pub accent_ink: Color32,
    /// Accessible accent fill for primary buttons and selected chips.
    pub accent_dark: Color32,
    /// Darkest accent, used for pressed states.
    pub accent_deep: Color32,
    pub accent_soft: Color32,
    /// Very light accent tint for wide chrome bands.
    pub accent_wash: Color32,
    /// Near-white text/icons on an `accent_dark` fill.
    pub on_accent: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub paper: Color32,
    pub panel: Color32,
    pub panel_raised: Color32,
    pub canvas: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub node_smooth: Color32,
    pub node_corner: Color32,
    pub node_selected: Color32,
}

impl Colors {
    fn new(accent: u32, dark: u32) -> Self {
        let accent = color(accent);
        let dark = color(dark);
        // Keep paper neutral for every palette; only chrome and controls carry
        // the accent, so no palette leaves a green cast on the workspace.
        let paper = PAPER;
        Self {
            accent,
            accent_ink: mix(accent, dark, 0.62),
            accent_dark: mix(accent, dark, 0.55),
            accent_deep: mix(accent, dark, 0.72),
            accent_soft: mix(paper, accent, 0.30),
            accent_wash: mix(mix(paper, WHITE, 0.54), accent, 0.10),
            on_accent: mix(WHITE, paper, 0.12),
            text: INK,
            text_strong: mix(INK, BLACK, 0.14),
            muted: mix(INK, paper, 0.15),
            faint: mix(INK, paper, 0.27),
            paper,
            panel: mix(paper, WHITE, 0.54),
            panel_raised: mix(paper, WHITE, 0.84),
            canvas: mix(paper, WHITE, 0.35),
            border: mix(paper, INK, 0.17),
            border_soft: mix(paper, INK, 0.09),
            hover: mix(paper, accent, 0.09),
            selected: mix(paper, accent, 0.38),
            node_smooth: mix(accent, dark, 0.62),
            node_corner: mix(INK, accent, 0.22),
            node_selected: mix(accent, dark, 0.55),
        }
    }
}

const fn color(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        blend(from.r(), to.r()),
        blend(from.g(), to.g()),
        blend(from.b(), to.b()),
    )
}

// The editor draws on one thread; a thread-local palette also keeps parallel
// interaction tests from changing each other's appearance.
thread_local! {
    static CURRENT: Cell<u8> = const { Cell::new(Palette::Lime as u8) };
}
static PALETTE_COLORS: OnceLock<[Colors; 4]> = OnceLock::new();

fn palette_table() -> &'static [Colors; 4] {
    PALETTE_COLORS.get_or_init(|| {
        [
            Palette::Lime.colors(),
            Palette::Magenta.colors(),
            Palette::Cyan.colors(),
            Palette::Orange.colors(),
        ]
    })
}

pub fn palette() -> Palette {
    match CURRENT.with(|current| current.get()) {
        0 => Palette::Lime,
        1 => Palette::Magenta,
        2 => Palette::Cyan,
        _ => Palette::Lime,
    }
}

pub fn set_palette(palette: Palette) {
    CURRENT.with(|current| current.set(palette as u8));
}

pub fn colors() -> &'static Colors {
    &palette_table()[CURRENT.with(|current| current.get()) as usize]
}

pub mod ink {
    use eframe::egui::Color32;

    use super::colors;

    pub fn text() -> Color32 {
        colors().text
    }

    pub fn text_strong() -> Color32 {
        colors().text_strong
    }

    pub fn muted() -> Color32 {
        colors().muted
    }

    pub fn faint() -> Color32 {
        colors().faint
    }

    pub fn accent() -> Color32 {
        colors().accent
    }

    pub fn accent_ink() -> Color32 {
        colors().accent_ink
    }

    pub fn accent_soft() -> Color32 {
        colors().accent_soft
    }

    pub fn accent_dark() -> Color32 {
        colors().accent_dark
    }

    pub fn accent_deep() -> Color32 {
        colors().accent_deep
    }

    pub fn on_accent() -> Color32 {
        colors().on_accent
    }

    pub fn ink_blue() -> Color32 {
        colors().accent_ink
    }

    pub fn node_smooth() -> Color32 {
        colors().node_smooth
    }

    pub fn node_corner() -> Color32 {
        colors().node_corner
    }

    pub fn node_selected() -> Color32 {
        colors().node_selected
    }

    /// Premultiplied shadow in the palette's dark tone.
    pub fn shadow(alpha: u8) -> Color32 {
        let c = colors();
        let scale = |channel: u8| (channel as u16 * alpha as u16 / 255) as u8;
        Color32::from_rgba_premultiplied(
            scale(c.text.r()),
            scale(c.text.g()),
            scale(c.text.b()),
            alpha,
        )
    }

    /// Unmultiplied dark veil for modal backgrounds.
    pub fn veil(alpha: u8) -> Color32 {
        let c = colors();
        Color32::from_rgba_unmultiplied(c.text.r(), c.text.g(), c.text.b(), alpha)
    }
}

pub mod surface {
    use eframe::egui::Color32;

    use super::{colors, ink};

    pub fn paper() -> Color32 {
        colors().paper
    }

    pub fn panel() -> Color32 {
        colors().panel
    }

    pub fn panel_raised() -> Color32 {
        colors().panel_raised
    }

    pub fn canvas() -> Color32 {
        colors().canvas
    }

    pub fn border() -> Color32 {
        colors().border
    }

    pub fn border_soft() -> Color32 {
        colors().border_soft
    }

    pub fn hover() -> Color32 {
        colors().hover
    }

    pub fn selected() -> Color32 {
        colors().selected
    }

    /// Full-width bands (toolbars, status bars) carry a trace of the accent.
    pub fn wash() -> Color32 {
        colors().accent_wash
    }

    pub fn shadow() -> Color32 {
        ink::shadow(24)
    }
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

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, family_bold())
}

fn load_font(data: Vec<u8>) -> Option<egui::FontData> {
    Some(egui::FontData::from_owned(data))
}

/// Installs fonts and style with the requested palette. Uses the Windows UI
/// font when available and falls back to egui's bundled fonts elsewhere.
pub fn install(ctx: &egui::Context, palette: Palette) {
    set_palette(palette);
    install_fonts(ctx);
    apply_style(ctx);
}

fn install_fonts(ctx: &egui::Context) {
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
}

/// Rebuilds the egui style for the current palette without reloading fonts.
pub fn apply_style(ctx: &egui::Context) {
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
    visuals.override_text_color = Some(ink::text());
    visuals.panel_fill = surface::paper();
    visuals.window_fill = surface::panel_raised();
    visuals.extreme_bg_color = surface::panel_raised();
    visuals.faint_bg_color = surface::paper();
    visuals.window_stroke = Stroke::new(1.0_f32, surface::border());
    visuals.selection.bg_fill = ink::accent_soft();
    visuals.selection.stroke = Stroke::new(1.0_f32, ink::accent_ink());
    visuals.hyperlink_color = ink::accent_ink();
    visuals.window_corner_radius = Radius::LG;
    visuals.menu_corner_radius = Radius::MD;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: ink::shadow(38),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: ink::shadow(30),
    };

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = surface::panel();
    widgets.noninteractive.weak_bg_fill = surface::panel();
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, surface::border_soft());
    widgets.noninteractive.corner_radius = Radius::SM;
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, ink::text());

    widgets.inactive.bg_fill = surface::panel_raised();
    widgets.inactive.weak_bg_fill = surface::panel_raised();
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, surface::border());
    widgets.inactive.corner_radius = Radius::SM;
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, ink::text());

    widgets.hovered.bg_fill = surface::hover();
    widgets.hovered.weak_bg_fill = surface::hover();
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, surface::border());
    widgets.hovered.corner_radius = Radius::SM;
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ink::text_strong());

    widgets.active.bg_fill = surface::selected();
    widgets.active.weak_bg_fill = surface::selected();
    widgets.active.bg_stroke = Stroke::new(1.0_f32, surface::border());
    widgets.active.corner_radius = Radius::SM;
    widgets.active.fg_stroke = Stroke::new(1.0_f32, ink::text_strong());

    widgets.open.bg_fill = surface::hover();
    widgets.open.weak_bg_fill = surface::hover();
    widgets.open.bg_stroke = Stroke::new(1.0_f32, surface::border());
    widgets.open.corner_radius = Radius::SM;
    widgets.open.fg_stroke = Stroke::new(1.0_f32, ink::text_strong());

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.indent = 16.0;
    style.spacing.interact_size = egui::vec2(30.0, 26.0);
    style.spacing.slider_width = 120.0;
    style.spacing.text_edit_width = 160.0;

    ctx.set_style(style);
}

/// Draws the app icon: a raido rune cut from the palette's dark accent.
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
    let c = colors();
    let accent = [
        c.accent_dark.r() as f32,
        c.accent_dark.g() as f32,
        c.accent_dark.b() as f32,
    ];
    let cream = [
        c.on_accent.r() as f32,
        c.on_accent.g() as f32,
        c.on_accent.b() as f32,
    ];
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

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = value as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (light, dark) = if luminance(a) >= luminance(b) {
            (luminance(a), luminance(b))
        } else {
            (luminance(b), luminance(a))
        };
        (light + 0.05) / (dark + 0.05)
    }

    #[test]
    fn every_palette_is_readable() {
        for palette in Palette::ALL {
            let c = palette.colors();
            assert!(
                contrast(c.text, c.paper) >= 7.0,
                "{} body text must stay strong",
                palette.key()
            );
            assert!(
                contrast(c.accent_ink, c.paper) >= 4.5,
                "{} accent text needs AA contrast",
                palette.key()
            );
            assert!(
                contrast(c.on_accent, c.accent_dark) >= 4.5,
                "{} primary buttons need AA contrast",
                palette.key()
            );
            assert!(
                contrast(c.muted, c.paper) >= 6.5,
                "{} secondary text must remain legible",
                palette.key()
            );
            // Hints sit on paper, panels and raised cards; the palest surface
            // is the worst case, and it must still reach AA.
            for surface in [c.paper, c.panel, c.panel_raised] {
                assert!(
                    contrast(c.faint, surface) >= 4.5,
                    "{} hints need AA contrast on every surface",
                    palette.key()
                );
            }
            // Text is shared graphite across palettes; only accents may carry
            // the palette. This keeps cyan from looking navy and lime from
            // tinting every label green.
            for other in Palette::ALL {
                assert_eq!(
                    palette.colors().text,
                    other.colors().text,
                    "body ink must stay neutral"
                );
            }
            // Keep a visible hierarchy: secondary text is clearly darker than
            // the hints, so raising hint contrast does not flatten the UI.
            assert!(
                contrast(c.muted, c.paper) >= contrast(c.faint, c.paper) + 1.5,
                "{} muted text must stay distinct from hints",
                palette.key()
            );
            let selected = c.selected;
            let spread = selected.r().max(selected.g()).max(selected.b())
                - selected.r().min(selected.g()).min(selected.b());
            assert!(
                spread >= 28,
                "{} selections should show the accent hue",
                palette.key()
            );
            assert!(
                contrast(c.text, selected) >= 7.0,
                "{} text on selections must stay readable",
                palette.key()
            );
        }
    }

    #[test]
    fn palettes_are_distinct_and_default_is_lime() {
        assert_eq!(Palette::default(), Palette::Lime);
        assert_eq!(palette(), Palette::Lime);
        let accents: Vec<Color32> = Palette::ALL.iter().map(|p| p.colors().accent).collect();
        for (index, accent) in accents.iter().enumerate() {
            assert!(!accents[..index].contains(accent), "accents must differ");
        }
        let cyan = Palette::Cyan.colors();
        assert_eq!(cyan.accent, Color32::from_rgb(0x0E, 0xB6, 0xE5));
        assert!(cyan.paper.r() >= cyan.paper.g());
        assert!(
            cyan.paper.r().max(cyan.paper.g()).max(cyan.paper.b())
                - cyan.paper.r().min(cyan.paper.g()).min(cyan.paper.b())
                <= 8,
            "cyan paper must stay neutral, not mint"
        );
    }
}
