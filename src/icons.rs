//! Icons from the Lucide set (https://lucide.dev, ISC licence).
//!
//! The UI draws every icon as a glyph of `assets/fonts/Lucide-Runes.ttf`, a
//! subset of the Lucide icon font that holds only the icons in the table
//! below. Lucide icons share one 24×24 grid with a two-unit stroke and round
//! caps, so they read as one family and stay crisp at any DPI.
//!
//! To add an icon, add a row (variant, Lucide name, codepoint from
//! `lucide-static/font/codepoints.json`) and rebuild the subset with
//! `npm run build` in `tools/icons`.

use eframe::egui::{self, Color32, FontFamily, FontId, Painter, Rect};

use crate::theme::surface;

/// Font family the Lucide subset is registered under.
pub const FAMILY: &str = "lucide";

/// The embedded Lucide subset.
pub const FONT: &[u8] = include_bytes!("../assets/fonts/Lucide-Runes.ttf");

macro_rules! icon_table {
    ($($variant:ident => $lucide:literal, $glyph:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($variant,)*
        }

        impl Icon {
            /// Every icon in the set, for the visual audit sheet.
            pub const ALL: &'static [Icon] = &[$(Icon::$variant,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Icon::$variant => stringify!($variant),)*
                }
            }

            /// The Lucide icon this variant shows.
            pub fn lucide_name(self) -> &'static str {
                match self {
                    $(Icon::$variant => $lucide,)*
                }
            }

            /// The glyph of the icon in the Lucide font.
            pub fn glyph(self) -> char {
                match self {
                    $(Icon::$variant => $glyph,)*
                }
            }
        }
    };
}

// Variant => Lucide name, codepoint in the Lucide font.
icon_table! {
    Cursor => "mouse-pointer-2", '\u{e1c3}';
    Pen => "pen-tool", '\u{e131}';
    Pencil => "pencil", '\u{e1f9}';
    Square => "square", '\u{e167}';
    Circle => "circle", '\u{e076}';
    Rotate => "rotate-cw-square", '\u{e5d1}';
    Scale => "scaling", '\u{e2ec}';
    Text => "type", '\u{e198}';
    Hand => "hand", '\u{e1d7}';
    Zoom => "zoom-in", '\u{e1b6}';
    Ruler => "ruler", '\u{e14b}';
    RoundCorner => "square-round-corner", '\u{e648}';
    Undo => "undo-2", '\u{e2a1}';
    Redo => "redo-2", '\u{e2a0}';
    Grid => "layout-grid", '\u{e0ff}';
    List => "list", '\u{e106}';
    PanelLeft => "panel-left", '\u{e12a}';
    PanelRight => "panel-right", '\u{e431}';
    Plus => "plus", '\u{e13d}';
    Minus => "minus", '\u{e11c}';
    ChevronDown => "chevron-down", '\u{e06d}';
    ChevronRight => "chevron-right", '\u{e06f}';
    ChevronLeft => "chevron-left", '\u{e06e}';
    ChevronUp => "chevron-up", '\u{e070}';
    Search => "search", '\u{e151}';
    Folder => "folder-open", '\u{e247}';
    Document => "file", '\u{e0c0}';
    Close => "x", '\u{e1b2}';
    Check => "check", '\u{e06c}';
    Eye => "eye", '\u{e0ba}';
    EyeOff => "eye-off", '\u{e0bb}';
    Lock => "lock", '\u{e10b}';
    Layers => "layers", '\u{e529}';
    Info => "info", '\u{e0f9}';
    Anchor => "anchor", '\u{e03f}';
    BooleanUnion => "squares-unite", '\u{e65a}';
    BooleanSubtract => "squares-subtract", '\u{e659}';
    BooleanIntersect => "squares-intersect", '\u{e658}';
    BooleanExclude => "squares-exclude", '\u{e657}';
    RemoveOverlap => "blend", '\u{e59c}';
    FitCurve => "spline", '\u{e38b}';
    ReverseDirection => "arrow-right-left", '\u{e417}';
    CorrectDirection => "wand-sparkles", '\u{e357}';
    Mask => "venetian-mask", '\u{e2aa}';
    Guides => "square-centerline-dashed-vertical", '\u{e6c6}';
    Kerning => "letter-spacing", '\u{e7b6}';
    MetricKey => "key-round", '\u{e4a3}';
    Dot => "dot", '\u{e44f}';
    ArrowRight => "arrow-right", '\u{e049}';
    Trash => "trash-2", '\u{e18e}';
    Export => "upload", '\u{e19e}';
    Interpolate => "git-commit-horizontal", '\u{e0e3}';
    Sparkle => "sparkles", '\u{e412}';
    Node => "vector-square", '\u{e67c}';
    Settings => "settings", '\u{e154}';
    Cut => "scissors", '\u{e14e}';
    Copy => "copy", '\u{e09e}';
    Paste => "clipboard-paste", '\u{e3e8}';
    CategoryLetter => "case-sensitive", '\u{e3d9}';
    CategoryUppercase => "case-upper", '\u{e3da}';
    CategoryLowercase => "case-lower", '\u{e3d8}';
    CategoryFigures => "numbers", '\u{e804}';
    CategorySeparator => "space", '\u{e3dd}';
    CategoryPunctuation => "question-mark", '\u{e851}';
    CategorySymbol => "at-sign", '\u{e04e}';
    CategoryMark => "chevron-up", '\u{e070}';
    Home => "house", '\u{e0f5}';
    Book => "book-open", '\u{e05f}';
    Keyboard => "keyboard", '\u{e284}';
    Power => "power", '\u{e140}';
    Save => "save", '\u{e14d}';
    Import => "import", '\u{e22f}';
    Duplicate => "square-stack", '\u{e4a2}';
    SelectAll => "square-dashed", '\u{e1cb}';
    Deselect => "square-dashed-x", '\u{e785}';
    ZoomIn => "zoom-in", '\u{e1b6}';
    ZoomOut => "zoom-out", '\u{e1b7}';
    Fit => "scan", '\u{e257}';
    RuneSet => "library-big", '\u{e54e}';
    Component => "component", '\u{e2ad}';
    Decompose => "ungroup", '\u{e467}';
    ClosePath => "lasso", '\u{e1ce}';
    StartNode => "flag", '\u{e0d1}';
    Swap => "repeat", '\u{e146}';
    Warning => "triangle-alert", '\u{e193}';
    Master => "sliders-horizontal", '\u{e29a}';
    Hinting => "grid-3x3", '\u{e0e9}';
    Image => "image", '\u{e0f6}';
    Hash => "hash", '\u{e0ef}';
    Width => "move-horizontal", '\u{e1c6}';
    Sidebearing => "align-horizontal-space-around", '\u{e275}';
    Palette => "palette", '\u{e1dd}';
    Tag => "tag", '\u{e17f}';
    VerticalMetrics => "baseline", '\u{e285}';
    FontFile => "file-type", '\u{e329}';
    Magnet => "magnet", '\u{e2b5}';
    RotateLeft => "rotate-ccw", '\u{e148}';
    RotateRight => "rotate-cw", '\u{e149}';
    FlipHorizontal => "flip-horizontal-2", '\u{e35e}';
    FlipVertical => "flip-vertical-2", '\u{e360}';
    AlignLeft => "align-start-vertical", '\u{e271}';
    AlignCenter => "align-center-vertical", '\u{e26d}';
    AlignRight => "align-end-vertical", '\u{e26f}';
    AlignTop => "align-start-horizontal", '\u{e270}';
    AlignMiddle => "align-center-horizontal", '\u{e26c}';
    AlignBottom => "align-end-horizontal", '\u{e26e}';
    LineCapButt => "stroke-line-cap-butt", '\u{e848}';
    LineCapSquare => "stroke-line-cap-square", '\u{e84a}';
    LineCapRound => "stroke-line-cap-round", '\u{e849}';
    StemHorizontal => "rectangle-horizontal", '\u{e376}';
    StemVertical => "rectangle-vertical", '\u{e377}';
    RoundToGrid => "grid-2x2-check", '\u{e5e4}';
    GuideHorizontal => "separator-horizontal", '\u{e1c8}';
    GuideVertical => "separator-vertical", '\u{e1c9}';
    Tidy => "brush-cleaning", '\u{e666}';
    Emoji => "smile", '\u{e164}';
    Script => "languages", '\u{e0fe}';
    NodeCorner => "square-dot", '\u{e16e}';
    NodeSmooth => "circle-dot", '\u{e345}';
    Pixel => "grid-2x2-plus", '\u{e628}';
    PixelPreview => "monitor", '\u{e11d}';
}

impl Icon {
    /// Icon tone while its control is filled with the accent. Secondary and
    /// toggle icons keep a lighter green; primary actions use the light tone.
    pub fn on_accent(self) -> Color32 {
        match self {
            Icon::Eye | Icon::Lock | Icon::Info | Icon::Dot => {
                crate::theme::ink::icon_muted_active()
            }
            _ => crate::theme::ink::icon_light(),
        }
    }
}

/// Paints an icon centered in `rect`. The icon's 24-unit grid fills the
/// shorter side of the rectangle, like the SVG version of the icon would.
///
/// `weight` is kept for call sites; Lucide uses one stroke weight for the
/// whole family so no symbol drifts heavier than its neighbours.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, weight: f32) {
    let _ = weight;
    let size = rect.width().min(rect.height());
    if size <= 0.0 {
        return;
    }
    let font = FontId::new(size, FontFamily::Name(FAMILY.into()));
    let galley = painter.layout_no_wrap(icon.glyph().to_string(), font, color);
    // The galley is one em wide; its row is the font's ascent plus descent,
    // which the Lucide font sets to exactly one em too, so centering the
    // galley centers the icon grid.
    let pos = rect.center() - galley.size() * 0.5;
    painter.galley(pos, galley, color);
}

/// Like [`paint`], but centres the icon's drawn shape on `rect` instead of
/// its em square. For icons whose shape is symmetric in the grid (the
/// magnifier) this is the same place, except that font sizes snapped to whole
/// pixels can no longer move the shape off the line it belongs on.
pub fn paint_ink_centered(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height());
    if size <= 0.0 {
        return;
    }
    let font = FontId::new(size, FontFamily::Name(FAMILY.into()));
    let galley = painter.layout_no_wrap(icon.glyph().to_string(), font, color);
    let ink = galley.mesh_bounds;
    let pos = if ink.is_positive() {
        rect.center() - ink.center().to_vec2()
    } else {
        rect.center() - galley.size() * 0.5
    };
    painter.galley(pos, galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Vec2;

    #[test]
    fn shell_panels_have_icons() {
        assert!(Icon::ALL.contains(&Icon::PanelLeft));
        assert!(Icon::ALL.contains(&Icon::PanelRight));
        assert_eq!(Icon::PanelLeft.name(), "PanelLeft");
        assert_eq!(Icon::PanelRight.lucide_name(), "panel-right");
    }

    #[test]
    fn icon_set_is_unique_and_uses_the_lucide_area() {
        let mut names = std::collections::HashSet::new();
        for icon in Icon::ALL {
            assert!(names.insert(icon.name()), "duplicate icon {}", icon.name());
            assert!(
                icon.name().chars().all(|c| c.is_ascii_alphanumeric()),
                "icon names stay ASCII"
            );
            let code = icon.glyph() as u32;
            assert!(
                (0xE000..=0xF8FF).contains(&code),
                "{} maps outside the private use area",
                icon.name()
            );
        }
    }

    #[test]
    fn the_embedded_font_holds_every_icon() {
        let face = ttf_parser::Face::parse(FONT, 0).expect("Lucide subset parses");
        for icon in Icon::ALL {
            let glyph = face.glyph_index(icon.glyph()).unwrap_or_else(|| {
                panic!(
                    "{} ({}) is missing from the subset",
                    icon.name(),
                    icon.lucide_name()
                )
            });
            assert!(
                face.glyph_bounding_box(glyph).is_some(),
                "{} has no outline",
                icon.name()
            );
        }
    }

    /// Every icon at every size the interface uses comes out as its own glyph,
    /// inside the box it was given and filling a fair part of it.
    #[test]
    fn every_icon_paints_at_every_ui_size() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut boxes = Vec::new();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1280.0, 900.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for icon in Icon::ALL {
                            for size in [9.0, 13.0, 22.0, 30.0, 48.0] {
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::splat(size + 4.0),
                                    egui::Sense::hover(),
                                );
                                paint(ui.painter(), rect, *icon, Color32::BLACK, 1.5);
                                boxes.push((*icon, rect));
                            }
                        }
                    });
                });
            },
        );
        fn texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, out)),
                egui::Shape::Text(text) => {
                    out.push((text.galley.text().to_string(), text.visual_bounding_rect()))
                }
                _ => {}
            }
        }
        let mut painted = Vec::new();
        for clipped in &output.shapes {
            texts(&clipped.shape, &mut painted);
        }
        assert_eq!(painted.len(), boxes.len(), "one glyph per icon and size");
        let drawn: Vec<_> = boxes.iter().zip(&painted).collect();
        let mut problems = Vec::new();
        // The five sizes of one icon follow each other, the largest last.
        for sizes in drawn.chunks(5) {
            let ((_, large_box), (_, large_ink)) = sizes[4];
            let extent = |ink: &Rect| ink.width().max(ink.height());
            for ((icon, rect), (text, ink)) in sizes {
                let (name, size) = (icon.name(), rect.width());
                assert_eq!(text, &icon.glyph().to_string(), "{name} at {size}");
                // One pixel of slack: glyphs snap to the pixel grid.
                if !rect.expand(1.0).contains_rect(*ink) {
                    let shift = ink.center() - rect.center();
                    problems.push(format!(
                        "{name} at {size} leaves its box, off centre by {shift:?}"
                    ));
                }
                // Small and large icons are the same drawing, scaled.
                let expected = extent(large_ink) * size / large_box.width();
                if (extent(ink) - expected).abs() > 2.5 {
                    problems.push(format!(
                        "{name} at {size} is {} px, not about {expected} px",
                        extent(ink)
                    ));
                }
            }
        }
        // Known defect: the house glyph of the font subset sits 4 px high at
        // 48 px. Remove the entry once the subset is rebuilt; the test then
        // insists that the exception is gone.
        let known = ["Home at 52 leaves its box, off centre by [0.0 -4.0]"];
        let (expected, unexpected): (Vec<_>, Vec<_>) = problems
            .iter()
            .partition(|problem| known.contains(&problem.as_str()));
        assert!(
            unexpected.is_empty(),
            "{}",
            unexpected
                .iter()
                .map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert_eq!(
            expected.len(),
            known.len(),
            "a known icon defect is fixed: drop it from the list"
        );
    }

    #[test]
    fn semantically_different_actions_do_not_share_an_icon() {
        for (a, b) in [
            (Icon::Duplicate, Icon::Plus),
            (Icon::Save, Icon::Import),
            (Icon::Import, Icon::Export),
            (Icon::ZoomIn, Icon::ZoomOut),
            (Icon::Warning, Icon::Info),
            (Icon::Home, Icon::PanelLeft),
            (Icon::Swap, Icon::ReverseDirection),
            (Icon::Master, Icon::Interpolate),
            (Icon::Fit, Icon::Scale),
            (Icon::SelectAll, Icon::Check),
            (Icon::CategoryUppercase, Icon::CategoryLowercase),
            (Icon::LineCapButt, Icon::LineCapSquare),
            (Icon::LineCapSquare, Icon::LineCapRound),
        ] {
            assert_ne!(
                a.glyph(),
                b.glyph(),
                "{} and {} must stay distinct",
                a.name(),
                b.name()
            );
        }
    }

    #[test]
    fn tools_use_their_own_tool_icons() {
        use crate::app::Tool;
        let mut glyphs = std::collections::HashSet::new();
        for tool in Tool::ALL {
            assert!(
                glyphs.insert(tool.icon().glyph()),
                "{tool:?} reuses an icon"
            );
        }
        assert_eq!(glyphs.len(), Tool::ALL.len());
        assert_eq!(Tool::Select.icon(), Icon::Cursor);
        assert_eq!(Tool::Hand.icon(), Icon::Hand);
        assert_eq!(Tool::Measure.icon(), Icon::Ruler);
    }

    #[test]
    fn every_category_has_its_own_icon() {
        let categories = [
            Icon::CategoryLetter,
            Icon::CategoryUppercase,
            Icon::CategoryLowercase,
            Icon::CategoryFigures,
            Icon::CategorySeparator,
            Icon::CategoryPunctuation,
            Icon::CategorySymbol,
            Icon::CategoryMark,
        ];
        let mut glyphs = std::collections::HashSet::new();
        for icon in categories {
            assert!(
                glyphs.insert(icon.glyph()),
                "{} shares its icon",
                icon.name()
            );
        }
        assert!(Icon::ALL.contains(&Icon::Rotate));
        assert!(Icon::ALL.contains(&Icon::Hand));
    }

    #[test]
    fn active_icons_use_the_two_palette_tones() {
        // The tones come from the theme; no green is spelled out here.
        assert_eq!(
            Icon::Eye.on_accent(),
            crate::theme::ink::icon_muted_active()
        );
        assert_eq!(Icon::Cursor.on_accent(), crate::theme::ink::icon_light());
    }
}

/// Icon button: square, quiet by default, with accent tint when active.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    shaped_icon_button(
        ui,
        icon,
        size,
        active,
        tooltip,
        crate::theme::Radius::SM,
        surface::field(),
    )
}

/// Icon button for a capsule toolbar: the chip is a circle, so it sits
/// concentric with the rounded ends of the capsule instead of poking out.
pub fn round_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    // The capsule itself is field-coloured, so hover lifts the chip to paper.
    shaped_icon_button(
        ui,
        icon,
        size,
        active,
        tooltip,
        crate::theme::Radius::FULL,
        surface::paper(),
    )
}

fn shaped_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
    corner: egui::CornerRadius,
    hover: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let focused = response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    // An active toggle is a soft green chip, like the chosen view segment.
    let bg = if active {
        crate::theme::ink::accent_soft()
    } else if pressed || focused {
        surface::selected()
    } else if response.hovered() {
        hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, corner, bg);
    }
    let color = if active {
        crate::theme::ink::accent_ink()
    } else if pressed || focused || response.hovered() {
        crate::theme::ink::text_strong()
    } else {
        crate::theme::ink::icon_muted()
    };
    paint(ui.painter(), rect.shrink(size * 0.22), icon, color, 1.45);
    crate::ui::hits::record(ui, tooltip, rect);
    let response = response.on_hover_text(tooltip);
    response
}
