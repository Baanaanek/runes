//! Visual language of Runes: neutral white and grey surfaces as in Glyphs,
//! near-black ink and a single green accent. Every role below is part of
//! that palette so panels, fields, controls and text stay consistent.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

/// Complete set of roles in the Runes light palette.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub accent: Color32,
    /// Accessible accent for small text, icons and outlines on light surfaces.
    pub accent_ink: Color32,
    /// Accessible accent fill for primary buttons and selected chips. It is
    /// the one button green: hover and pressed states darken it, and every
    /// state keeps 4.5:1 against `on_accent` in both palettes.
    pub accent_dark: Color32,
    /// `accent_dark` under the pointer or with keyboard focus.
    pub accent_hover: Color32,
    /// `accent_dark` while it is pressed.
    pub accent_pressed: Color32,
    /// Lighter accent used for selection highlights, so active rows and
    /// glyph tiles stay clearly green without the heavier button tone.
    pub accent_highlight: Color32,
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
    /// Section labels such as Ebenen, Kontur and Metriken.
    pub section: Color32,
    pub paper: Color32,
    pub panel: Color32,
    pub panel_raised: Color32,
    pub canvas: Color32,
    /// Input fields and the surface beneath quiet icon buttons.
    pub field: Color32,
    /// Selected layer rows and other neutral highlights.
    pub highlight: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub hover: Color32,
    pub selected: Color32,
    /// Secondary selection tint for a multi-rune selection.
    pub multi_select: Color32,
    /// Dark accent dot drawn inside a multi-selected tile.
    pub multi_select_dot: Color32,
    /// Resting tone for secondary vector icons such as the layer eye.
    pub icon_muted: Color32,
    /// The light icon tone used on accent-filled controls.
    pub icon_light: Color32,
    /// The green icon tone used on accent-filled controls.
    pub icon_muted_active: Color32,
    pub node_smooth: Color32,
    pub node_corner: Color32,
    pub node_selected: Color32,
    /// Error copy and destructive warnings.
    pub danger: Color32,
    /// Global measurement guides on the edit canvas.
    pub guide: Color32,
    pub rune_red: Color32,
    pub rune_orange: Color32,
    pub rune_yellow: Color32,
    pub rune_green: Color32,
    pub rune_blue: Color32,
    pub rune_purple: Color32,
    pub rune_pink: Color32,
    pub rune_gray: Color32,
    /// Very light glyph preview drawn in an empty grid cell.
    pub grid_ghost: Color32,
    /// Resting tile behind a glyph in the font grid.
    pub grid_tile: Color32,
    pub grid_tile_hover: Color32,
}

impl Colors {
    const fn runes() -> Self {
        Self {
            accent: color(0x1A_B84E),
            // Small accent text and primary fills use a deeper green so white
            // paper and light icon strokes keep AA contrast.
            accent_ink: color(0x0E_7A32),
            accent_dark: color(0x0A_7F36),
            accent_hover: color(0x08_7232),
            accent_pressed: color(0x06_682C),
            accent_highlight: color(0x0B_A04A),
            accent_deep: color(0x0A_6E2D),
            accent_soft: color(0xDD_F3E5),
            accent_wash: color(0xF6_F6F6),
            on_accent: color(0xF4_F4F4),
            text: color(0x01_0101),
            text_strong: color(0x01_0101),
            muted: color(0x4F_4F4F),
            faint: color(0x60_6060),
            section: color(0x82_8282),
            paper: color(0xFF_FFFF),
            panel: color(0xF6_F6F6),
            panel_raised: color(0xFF_FFFF),
            canvas: color(0xFF_FFFF),
            field: color(0xE2_E2E2),
            highlight: color(0xDE_DEDE),
            border: color(0xDE_DEDE),
            border_soft: color(0xE2_E2E2),
            hover: color(0xE2_E2E2),
            selected: color(0xDE_DEDE),
            multi_select: color(0xCC_F0A7),
            multi_select_dot: color(0x0E_7A32),
            icon_muted: color(0x9B_9B9B),
            icon_light: color(0xF4_F4F4),
            icon_muted_active: color(0x60_CE80),
            node_smooth: color(0x0E_7A32),
            node_corner: color(0x01_0101),
            node_selected: color(0x1A_B84E),
            danger: color(0xB2_4A3A),
            guide: color(0xC6_5C46),
            rune_red: color(0xD2_5A4E),
            rune_orange: color(0xE2_923E),
            rune_yellow: color(0xE0_BE4C),
            rune_green: color(0x60_A36F),
            rune_blue: color(0x58_8A_C4),
            rune_purple: color(0x8E_74_BE),
            rune_pink: color(0xCD_76_9C),
            rune_gray: color(0x94_94_94),
            grid_ghost: color(0xC8_C8_C8),
            grid_tile: color(0xEE_EE_EE),
            grid_tile_hover: color(0xE4_E4_E4),
        }
    }

    /// The same roles on dark surfaces. Fills keep their green and light
    /// labels; small green text becomes lighter instead.
    const fn dark() -> Self {
        Self {
            accent: color(0x2C_C963),
            accent_ink: color(0x5F_D68A),
            // The fills stay the same green; only small text changes.
            accent_dark: color(0x0A_7F36),
            accent_hover: color(0x08_7232),
            accent_pressed: color(0x06_682C),
            accent_highlight: color(0x0F_8A41),
            accent_deep: color(0x5F_D68A),
            accent_soft: color(0x1D_4A2E),
            accent_wash: color(0x22_2322),
            on_accent: color(0xF2_F1EE),
            text: color(0xED_ECE8),
            text_strong: color(0xFB_FAF7),
            muted: color(0xC0_BFBA),
            faint: color(0xB0_AFAA),
            section: color(0x93_928D),
            paper: color(0x1D_1E1D),
            panel: color(0x22_2322),
            panel_raised: color(0x27_2827),
            canvas: color(0x19_1A19),
            field: color(0x35_3635),
            highlight: color(0x3D_3F3D),
            border: color(0x44_4644),
            border_soft: color(0x35_3635),
            hover: color(0x33_3433),
            selected: color(0x3D_3F3D),
            multi_select: color(0x24_4D29),
            multi_select_dot: color(0x5F_D68A),
            icon_muted: color(0x8C_8C88),
            icon_light: color(0xF2_F1EE),
            icon_muted_active: color(0x8F_E3A9),
            node_smooth: color(0x5F_D68A),
            node_corner: color(0xFB_FAF7),
            node_selected: color(0x2C_C963),
            danger: color(0xF0_8E7C),
            guide: color(0xE0_7A63),
            rune_red: color(0xDB_6A5E),
            rune_orange: color(0xE2_923E),
            rune_yellow: color(0xE0_BE4C),
            rune_green: color(0x6D_B27C),
            rune_blue: color(0x67_9B_D6),
            rune_purple: color(0xA0_87_D0),
            rune_pink: color(0xD6_86_AA),
            rune_gray: color(0xA2_9E_96),
            grid_ghost: color(0x4E_504E),
            grid_tile: color(0x2A_2B2A),
            grid_tile_hover: color(0x35_3635),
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

static LIGHT_COLORS: Colors = Colors::runes();
static DARK_COLORS: Colors = Colors::dark();

/// Which palette the interface uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
    /// Follows the light or dark setting of the operating system. The
    /// default for new installations; a saved choice is kept.
    #[default]
    System,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => crate::i18n::t("Light"),
            Self::Dark => crate::i18n::t("Dark"),
            Self::System => crate::i18n::t("Like the system"),
        }
    }

    pub fn is_dark(self, ctx: &egui::Context) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => ctx.system_theme() == Some(egui::Theme::Dark),
        }
    }
}

// The interface runs on one thread; tests in others keep their own palette.
thread_local!(static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

pub fn is_dark() -> bool {
    DARK.get()
}

/// Switches the palette. Does nothing while it is the current one.
pub fn set_dark(ctx: &egui::Context, dark: bool) {
    if DARK.replace(dark) != dark {
        apply_style(ctx);
    }
}

pub fn colors() -> &'static Colors {
    if is_dark() {
        &DARK_COLORS
    } else {
        &LIGHT_COLORS
    }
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

    pub fn section() -> Color32 {
        colors().section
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

    pub fn accent_hover() -> Color32 {
        colors().accent_hover
    }

    pub fn accent_pressed() -> Color32 {
        colors().accent_pressed
    }

    pub fn accent_highlight() -> Color32 {
        colors().accent_highlight
    }

    pub fn accent_deep() -> Color32 {
        colors().accent_deep
    }

    pub fn multi_select() -> Color32 {
        colors().multi_select
    }

    pub fn multi_select_dot() -> Color32 {
        colors().multi_select_dot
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

    pub fn icon_muted() -> Color32 {
        colors().icon_muted
    }

    pub fn icon_light() -> Color32 {
        colors().icon_light
    }

    pub fn icon_muted_active() -> Color32 {
        colors().icon_muted_active
    }

    pub fn danger() -> Color32 {
        colors().danger
    }

    pub fn guide() -> Color32 {
        colors().guide
    }

    /// Applies an alpha channel to a palette colour without redefining it.
    pub fn alpha(color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }

    pub fn rune_red() -> Color32 {
        colors().rune_red
    }

    pub fn rune_orange() -> Color32 {
        colors().rune_orange
    }

    pub fn rune_yellow() -> Color32 {
        colors().rune_yellow
    }

    pub fn rune_green() -> Color32 {
        colors().rune_green
    }

    pub fn rune_blue() -> Color32 {
        colors().rune_blue
    }

    pub fn rune_purple() -> Color32 {
        colors().rune_purple
    }

    pub fn rune_pink() -> Color32 {
        colors().rune_pink
    }

    pub fn rune_gray() -> Color32 {
        colors().rune_gray
    }

    pub fn grid_ghost() -> Color32 {
        colors().grid_ghost
    }

    /// Shadows are dark in both palettes, and deeper on dark surfaces.
    pub fn shadow(alpha: u8) -> Color32 {
        Color32::from_black_alpha(if super::is_dark() {
            alpha.saturating_mul(3)
        } else {
            alpha
        })
    }

    /// Dark veil for modal backgrounds.
    pub fn veil(alpha: u8) -> Color32 {
        Color32::from_black_alpha(if super::is_dark() {
            alpha.saturating_mul(3)
        } else {
            alpha
        })
    }
}

/// Status toasts ("Outlines copied", "Saved") float over every surface. They
/// take the raised surface of the palette with a hairline and a soft shadow,
/// like a popup, so they belong to the light and the dark look alike instead
/// of standing out as a black blot.
pub mod toast {
    use eframe::egui::Color32;

    use super::{ink, surface};

    pub fn fill() -> Color32 {
        surface::panel_raised()
    }

    pub fn text() -> Color32 {
        ink::text_strong()
    }

    /// Edge that separates the toast from an equally light surface.
    pub fn border() -> Color32 {
        surface::border()
    }

    /// Small mark before the message.
    pub fn mark() -> Color32 {
        ink::accent()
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

    pub fn field() -> Color32 {
        colors().field
    }

    pub fn highlight() -> Color32 {
        colors().highlight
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

    pub fn grid_tile() -> Color32 {
        colors().grid_tile
    }

    pub fn grid_tile_hover() -> Color32 {
        colors().grid_tile_hover
    }

    /// Full-width bands (toolbars, status bars) carry a trace of the accent.
    pub fn wash() -> Color32 {
        colors().accent_wash
    }

    pub fn shadow() -> Color32 {
        ink::shadow(24)
    }

    /// A soft paper overlay for floating canvas chips.
    pub fn overlay(alpha: u8) -> Color32 {
        let base = if super::is_dark() {
            colors().panel_raised
        } else {
            Color32::WHITE
        };
        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius;

impl Radius {
    pub const NONE: CornerRadius = CornerRadius::ZERO;
    pub const SM: CornerRadius = CornerRadius::same(8);
    pub const MD: CornerRadius = CornerRadius::same(10);
    pub const LG: CornerRadius = CornerRadius::same(18);
    pub const XL: CornerRadius = CornerRadius::same(26);
    pub const FULL: CornerRadius = CornerRadius::same(255);
}

/// Central spacing scale. Views should use these names instead of ad-hoc
/// pixel values so the redesign stays consistent across panels.
pub mod space {
    pub const HAIR: f32 = 1.0;
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const LG: f32 = 12.0;
    pub const XL: f32 = 16.0;
    pub const XXL: f32 = 24.0;
    pub const XXXL: f32 = 32.0;
}

/// Typography ramp shared by every screen. Sizes follow the 13 px UI base
/// from the v2 design system; rune previews use the document font instead.
pub mod type_scale {
    pub const TINY: f32 = 8.5;
    pub const MICRO: f32 = 9.5;
    pub const CAPTION: f32 = 10.5;
    pub const LABEL: f32 = 11.5;
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 13.0;
    pub const BUTTON: f32 = 13.0;
    pub const TITLE: f32 = 13.5;
    pub const LARGE: f32 = 14.0;
    pub const HEADING: f32 = 15.0;
    pub const DIALOG_TITLE: f32 = 16.0;
    pub const DISPLAY: f32 = 17.0;
    pub const HERO: f32 = 26.0;
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub row_height: f32,
    pub sidebar_width: f32,
    pub inspector_width: f32,
    pub toolbar_height: f32,
    pub menubar_height: f32,
    pub statusbar_height: f32,
    pub fontview_header: f32,
    pub fontview_footer: f32,
    pub grid_cell: f32,
    pub grid_gap: f32,
    pub edit_sidebar: f32,
    pub kerning_pairs: f32,
    pub kerning_controls: f32,
    pub edit_toolbar: f32,
    pub editor_tabs: f32,
    pub kerning_toolbar: f32,
    pub dialog_width: f32,
    pub menu_width: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            row_height: 28.0,
            sidebar_width: 248.0,
            inspector_width: 304.0,
            toolbar_height: 46.0,
            menubar_height: 32.0,
            statusbar_height: 28.0,
            fontview_header: 56.0,
            fontview_footer: 32.0,
            grid_cell: 88.0,
            grid_gap: 8.0,
            edit_sidebar: 312.0,
            kerning_pairs: 248.0,
            kerning_controls: 304.0,
            edit_toolbar: 46.0,
            editor_tabs: 34.0,
            kerning_toolbar: 52.0,
            dialog_width: 820.0,
            menu_width: 264.0,
        }
    }
}

/// Central elevation and border tokens.
pub mod shadow {
    use eframe::egui::{epaint::Shadow, Margin, Stroke};

    use super::{colors, ink};

    pub fn window() -> Shadow {
        Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: ink::shadow(38),
        }
    }

    pub fn popup() -> Shadow {
        Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: ink::shadow(34),
        }
    }

    pub fn hairline() -> Stroke {
        Stroke::new(1.0_f32, colors().border_soft)
    }

    pub fn card() -> Shadow {
        Shadow {
            offset: [0, 2],
            blur: 10,
            spread: 0,
            color: ink::shadow(18),
        }
    }

    pub fn dialog() -> Shadow {
        Shadow {
            offset: [0, 18],
            blur: 40,
            spread: 0,
            color: ink::shadow(40),
        }
    }

    pub fn menu_margin() -> Margin {
        Margin::same(6)
    }
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, family_medium())
}

pub fn family_medium() -> FontFamily {
    FontFamily::Name("medium".into())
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

/// The monochrome Noto Emoji face, used for emoji ghost letters and previews.
pub fn family_emoji() -> FontFamily {
    FontFamily::Name("emoji".into())
}

pub fn font_emoji(size: f32) -> FontId {
    FontId::new(size, family_emoji())
}

/// Installs the bundled Inter family and the fixed light style. Inter is
/// embedded so the same typography is available on Windows and Debian.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_style(ctx);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular = egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    let medium = egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.ttf"));
    let semibold =
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    fonts
        .font_data
        .insert("runes-ui".to_owned(), std::sync::Arc::new(regular));
    fonts
        .font_data
        .insert("runes-medium".to_owned(), std::sync::Arc::new(medium));
    fonts
        .font_data
        .insert("runes-semibold".to_owned(), std::sync::Arc::new(semibold));
    fonts.font_data.insert(
        crate::icons::FAMILY.to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(crate::icons::FONT)),
    );
    fonts.families.insert(
        FontFamily::Name(crate::icons::FAMILY.into()),
        vec![crate::icons::FAMILY.to_owned()],
    );
    // Noto Emoji covers every emoji up to Emoji 15.1, unlike egui's small
    // built-in subset, which stays behind it as the last fallback.
    fonts.font_data.insert(
        "noto-emoji".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/NotoEmoji.ttf"
        ))),
    );
    fonts.families.insert(
        family_emoji(),
        vec![
            "noto-emoji".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "runes-ui".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Proportional,
        vec![
            "runes-ui".to_owned(),
            "noto-emoji".to_owned(),
            "NotoEmoji-Regular".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name("medium".into()),
        vec!["runes-medium".to_owned(), "runes-ui".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        vec!["runes-semibold".to_owned(), "runes-ui".to_owned()],
    );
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

/// Scroll bars keep their own lane next to the content, so they never paint
/// over labels or values, and draw only a slim, quiet handle without a track.
/// The handle is the text colour at low opacity, which reads as a soft grey
/// on both the light and the dark palette.
pub fn scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        bar_width: 6.0,
        floating_width: 6.0,
        floating_allocated_width: 10.0,
        handle_min_length: 24.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 0.0,
        foreground_color: true,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.18,
        active_handle_opacity: 0.28,
        interact_handle_opacity: 0.42,
    }
}

/// Rebuilds the egui style without reloading fonts.
pub fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, font_bold(type_scale::DISPLAY)),
        (TextStyle::Body, font(type_scale::BODY)),
        (TextStyle::Button, font_medium(type_scale::BUTTON)),
        (TextStyle::Small, font(type_scale::LABEL)),
        (
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
    ]
    .into();

    let visuals = &mut style.visuals;
    visuals.dark_mode = is_dark();
    visuals.override_text_color = Some(ink::text());
    visuals.panel_fill = surface::paper();
    visuals.window_fill = surface::panel_raised();
    visuals.extreme_bg_color = surface::field();
    visuals.faint_bg_color = surface::panel();
    visuals.window_stroke = Stroke::new(1.0_f32, surface::border());
    visuals.selection.bg_fill = ink::accent_soft();
    visuals.selection.stroke = Stroke::new(1.0_f32, ink::accent_ink());
    visuals.hyperlink_color = ink::accent_ink();
    visuals.window_corner_radius = Radius::LG;
    visuals.menu_corner_radius = Radius::MD;
    visuals.window_shadow = shadow::window();
    visuals.popup_shadow = shadow::popup();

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

    style.spacing.item_spacing = egui::vec2(space::MD, space::SM);
    style.spacing.button_padding = egui::vec2(space::LG, space::SM);
    style.spacing.menu_margin = shadow::menu_margin();
    style.spacing.indent = space::XL;
    style.spacing.interact_size = egui::vec2(30.0, theme_row_height());
    style.spacing.slider_width = 120.0;
    style.spacing.scroll = scroll_style();
    style.spacing.text_edit_width = 160.0;

    // egui keeps one style per theme and would switch between them by itself
    // when the system does; both are the same here.
    ctx.set_theme(if is_dark() {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.set_style_of(theme, style.clone());
    }
}

const LOGO_PNG: &[u8] = include_bytes!("../assets/brand/runes-logo.png");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/brand/runes-icon.png");

fn brand_png(bytes: &[u8]) -> image::RgbaImage {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("bundled Runes brand asset is a valid PNG")
        .to_rgba8()
}

fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("runes-brand-logo");
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let logo = brand_png(LOGO_PNG);
    let size = [logo.width() as usize, logo.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, logo.as_raw());
    let texture = ctx.load_texture("runes-logo", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// Draws the supplied Runes mark, preserving its aspect ratio inside `rect`.
pub fn paint_logo(ctx: &egui::Context, painter: &egui::Painter, rect: egui::Rect) {
    let texture = logo_texture(ctx);
    let size = texture.size_vec2();
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let mark = egui::Rect::from_center_size(rect.center(), size * scale);
    painter.image(
        texture.id(),
        mark,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn theme_row_height() -> f32 {
    Theme::default().row_height
}

pub fn menu_width() -> f32 {
    Theme::default().menu_width
}

/// Rasterises the supplied app icon (64×64 RGBA) for the window and taskbar.
pub fn app_icon_rgba() -> Vec<u8> {
    image::imageops::resize(
        &brand_png(APP_ICON_PNG),
        64,
        64,
        image::imageops::FilterType::Lanczos3,
    )
    .into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_bars_keep_their_own_lane_and_stay_quiet() {
        let scroll = scroll_style();
        // The reserved lane fits the widest handle, so it never covers content.
        assert!(scroll.floating_allocated_width >= scroll.bar_width);
        assert!(scroll.floating_allocated_width >= scroll.floating_width);
        // No track, and a translucent handle instead of solid text colour.
        assert_eq!(scroll.dormant_background_opacity, 0.0);
        assert_eq!(scroll.interact_background_opacity, 0.0);
        assert!(scroll.interact_handle_opacity < 0.5);
        let ctx = egui::Context::default();
        install(&ctx);
        assert_eq!(ctx.style().spacing.scroll, scroll);
    }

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

    fn rgb(hex: u32) -> Color32 {
        color(hex)
    }

    #[test]
    fn light_palette_uses_the_runes_colors() {
        let c = colors();
        assert_eq!(c.accent, rgb(0x1A_B84E));
        assert_eq!(c.accent_highlight, rgb(0x0B_A04A));
        assert_eq!(c.paper, rgb(0xFF_FFFF));
        assert_eq!(c.text, rgb(0x01_0101));
        assert_eq!(c.panel, rgb(0xF6_F6F6));
        assert_eq!(c.field, rgb(0xE2_E2E2));
        assert_eq!(c.highlight, rgb(0xDE_DEDE));
        assert_eq!(c.selected, c.highlight);
        assert_eq!(c.section, rgb(0x82_8282));
        assert_eq!(c.icon_muted, rgb(0x9B_9B9B));
        assert_eq!(c.icon_light, rgb(0xF4_F4F4));
        assert_eq!(c.icon_muted_active, rgb(0x60_CE80));
        assert_eq!(c.on_accent, c.icon_light);
        assert_eq!(c.multi_select, rgb(0xCC_F0A7));
        assert_eq!(c.multi_select_dot, rgb(0x0E_7A32));
        assert_eq!(c.grid_ghost, rgb(0xC8_C8_C8));
        assert_eq!(c.grid_tile, rgb(0xEE_EE_EE));
        assert_eq!(c.grid_tile_hover, rgb(0xE4_E4_E4));
    }

    #[test]
    fn menu_style_uses_the_central_popover_tokens() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let style = ctx.style();
        assert_eq!(style.visuals.menu_corner_radius, Radius::MD);
        assert_eq!(style.visuals.popup_shadow, shadow::popup());
        assert_eq!(style.spacing.menu_margin, shadow::menu_margin());
        assert_eq!(style.visuals.window_corner_radius, Radius::LG);
    }

    #[test]
    fn design_tokens_are_shared_by_the_views() {
        let metrics = Theme::default();
        assert_eq!(metrics.sidebar_width, 248.0);
        assert_eq!(metrics.inspector_width, 304.0);
        assert_eq!(metrics.fontview_header, 56.0);
        assert_eq!(metrics.fontview_footer, 32.0);
        assert_eq!(metrics.grid_cell, 88.0);
        assert_eq!(metrics.grid_gap, 8.0);
        assert_eq!(Radius::SM.nw, 8);
        assert_eq!(Radius::MD.nw, 10);
        assert_eq!(Radius::LG.nw, 18);
        assert_eq!(Radius::XL.nw, 26);
        assert_eq!(space::XL, 16.0);
        assert_eq!(type_scale::BODY, 13.0);
        assert_eq!(family_medium(), FontFamily::Name("medium".into()));
    }

    #[test]
    fn dark_palette_keeps_text_readable() {
        let c = &DARK_COLORS;
        for surface in [
            c.paper,
            c.panel,
            c.panel_raised,
            c.canvas,
            c.field,
            c.selected,
            c.multi_select,
        ] {
            assert!(contrast(c.text, surface) >= 7.0, "{surface:?}");
        }
        for surface in [c.paper, c.panel, c.panel_raised, c.field, c.selected] {
            assert!(contrast(c.faint, surface) >= 4.5, "{surface:?}");
            assert!(contrast(c.accent_ink, surface) >= 4.5, "{surface:?}");
            assert!(contrast(c.danger, surface) >= 4.0, "{surface:?}");
        }
        assert!(contrast(c.on_accent, c.accent_dark) >= 4.5);
        assert!(contrast(c.node_corner, c.canvas) >= 7.0);
    }

    /// Roadmap 33: primary buttons use one green token in every state, and
    /// the label stays readable on each of them, in both palettes.
    #[test]
    fn every_primary_button_state_keeps_its_label_readable() {
        for c in [&LIGHT_COLORS, &DARK_COLORS] {
            for fill in [c.accent_dark, c.accent_hover, c.accent_pressed] {
                assert!(contrast(c.on_accent, fill) >= 4.5, "{fill:?}");
                assert!(contrast(c.icon_light, fill) >= 4.5, "{fill:?}");
            }
            // Hover and pressed read as darker steps of the same green.
            let luminance = |color: Color32| contrast(color, Color32::BLACK);
            assert!(luminance(c.accent_dark) > luminance(c.accent_hover));
            assert!(luminance(c.accent_hover) > luminance(c.accent_pressed));
        }
        assert_eq!(LIGHT_COLORS.accent_dark, DARK_COLORS.accent_dark);
    }

    /// The status toast stays readable in both palettes, and a hairline sets
    /// its raised surface off from the paper and panels it floats over.
    #[test]
    fn toast_text_reads_on_its_capsule_in_both_palettes() {
        for c in [&LIGHT_COLORS, &DARK_COLORS] {
            assert!(contrast(c.text_strong, c.panel_raised) >= 4.5);
            assert_ne!(c.border, c.panel_raised);
            assert!(contrast(c.accent, c.panel_raised) >= 1.5, "the mark shows");
        }
    }

    #[test]
    fn switching_the_palette_restyles_egui_at_once() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let light = ctx.style().visuals.panel_fill;
        set_dark(&ctx, true);
        assert!(ctx.style().visuals.dark_mode);
        assert_ne!(ctx.style().visuals.panel_fill, light);
        assert_eq!(colors().paper, DARK_COLORS.paper);
        set_dark(&ctx, false);
        assert_eq!(ctx.style().visuals.panel_fill, light);
        assert!(
            !Appearance::System.is_dark(&ctx),
            "an unknown system counts as light"
        );
    }

    #[test]
    fn light_palette_keeps_text_readable() {
        let c = colors();
        assert!(contrast(c.text, c.paper) >= 7.0);
        assert!(contrast(c.text, c.field) >= 7.0);
        assert!(contrast(c.text, c.selected) >= 7.0);
        assert!(contrast(c.accent_ink, c.paper) >= 4.5);
        assert!(contrast(c.on_accent, c.accent_dark) >= 4.5);
        assert!(contrast(c.muted, c.paper) >= 6.5);
        for surface in [c.paper, c.panel, c.panel_raised, c.field, c.selected] {
            assert!(contrast(c.faint, surface) >= 4.5);
        }
        // Multi-selected runes are black on the confirmed light green.
        assert!(contrast(c.text, c.multi_select) >= 7.0);
        // Section labels and secondary icons are deliberately quiet; their
        // exact tones come from the design brief rather than the text ramp.
        assert_eq!(c.section, rgb(0x82_8282));
        assert_eq!(c.icon_muted, rgb(0x9B_9B9B));
    }

    #[test]
    fn brand_assets_are_trimmed_to_visible_pixels() {
        for (name, bytes) in [("logo", LOGO_PNG), ("icon", APP_ICON_PNG)] {
            let image = brand_png(bytes);
            let (width, height) = image.dimensions();
            let visible = |x, y| image.get_pixel(x, y)[3] > 8;
            assert!(
                (0..width).any(|x| visible(x, 0)),
                "{name} has an empty top margin"
            );
            assert!(
                (0..width).any(|x| visible(x, height - 1)),
                "{name} has an empty bottom margin"
            );
            assert!(
                (0..height).any(|y| visible(0, y)),
                "{name} has an empty left margin"
            );
            assert!(
                (0..height).any(|y| visible(width - 1, y)),
                "{name} has an empty right margin"
            );
        }
    }

    #[test]
    fn branded_window_icon_is_a_transparent_64px_square() {
        let rgba = app_icon_rgba();
        assert_eq!(rgba.len(), 64 * 64 * 4);
        for corner in [(0, 0), (63, 0), (0, 63), (63, 63)] {
            let alpha = rgba[(corner.1 * 64 + corner.0) * 4 + 3];
            assert_eq!(alpha, 0, "window icon corner {corner:?} is opaque");
        }
        assert_eq!(rgba[(32 * 64 + 32) * 4 + 3], 255);
    }
}
