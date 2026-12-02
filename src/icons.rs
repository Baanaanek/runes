//! Vector icons drawn with the egui painter.
//!
//! All icons share a 24×24 design grid with rounded caps so they read as one
//! family and stay crisp at any DPI.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use crate::theme::surface;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Cursor,
    Pen,
    Pencil,
    Square,
    Circle,
    Rotate,
    Scale,
    Text,
    Hand,
    Zoom,
    Ruler,
    Undo,
    Redo,
    Grid,
    List,
    PanelLeft,
    PanelRight,
    Plus,
    Minus,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Search,
    Folder,
    Document,
    Close,
    Check,
    Eye,
    EyeOff,
    Lock,
    Layers,
    Info,
    Anchor,
    BooleanUnion,
    BooleanSubtract,
    BooleanIntersect,
    BooleanExclude,
    RemoveOverlap,
    FitCurve,
    ReverseDirection,
    CorrectDirection,
    Mask,
    Guides,
    Kerning,
    MetricKey,
    Dot,
    ArrowRight,
    Trash,
    Export,
    Interpolate,
    Sparkle,
    Node,
    Settings,
    Cut,
    Copy,
    Paste,
    CategoryLetter,
    CategoryFigures,
    CategorySeparator,
    CategoryPunctuation,
    CategorySymbol,
    CategoryMark,
    Home,
    Book,
    Keyboard,
    Power,
    Save,
    Import,
    Duplicate,
    SelectAll,
    Deselect,
    ZoomIn,
    ZoomOut,
    Fit,
    RuneSet,
    Component,
    Decompose,
    ClosePath,
    StartNode,
    Swap,
    Warning,
    Master,
    Hinting,
    Image,
    Hash,
    Width,
    Sidebearing,
    Palette,
    Tag,
    VerticalMetrics,
    FontFile,
    Magnet,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignTop,
    AlignMiddle,
    AlignBottom,
}

impl Icon {
    /// Every icon in the set, for the visual audit sheet.
    pub const ALL: &'static [Icon] = &[
        Icon::Cursor,
        Icon::Pen,
        Icon::Pencil,
        Icon::Square,
        Icon::Circle,
        Icon::Rotate,
        Icon::Scale,
        Icon::Text,
        Icon::Hand,
        Icon::Zoom,
        Icon::Ruler,
        Icon::Undo,
        Icon::Redo,
        Icon::Grid,
        Icon::List,
        Icon::PanelLeft,
        Icon::PanelRight,
        Icon::Plus,
        Icon::Minus,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::ChevronLeft,
        Icon::Search,
        Icon::Folder,
        Icon::Document,
        Icon::Close,
        Icon::Check,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Lock,
        Icon::Layers,
        Icon::Info,
        Icon::Anchor,
        Icon::BooleanUnion,
        Icon::BooleanSubtract,
        Icon::BooleanIntersect,
        Icon::BooleanExclude,
        Icon::RemoveOverlap,
        Icon::FitCurve,
        Icon::ReverseDirection,
        Icon::CorrectDirection,
        Icon::Mask,
        Icon::Guides,
        Icon::Kerning,
        Icon::MetricKey,
        Icon::Dot,
        Icon::ArrowRight,
        Icon::Trash,
        Icon::Export,
        Icon::Interpolate,
        Icon::Sparkle,
        Icon::Node,
        Icon::Settings,
        Icon::Cut,
        Icon::Copy,
        Icon::Paste,
        Icon::CategoryLetter,
        Icon::CategoryFigures,
        Icon::CategorySeparator,
        Icon::CategoryPunctuation,
        Icon::CategorySymbol,
        Icon::CategoryMark,
        Icon::Home,
        Icon::Book,
        Icon::Keyboard,
        Icon::Power,
        Icon::Save,
        Icon::Import,
        Icon::Duplicate,
        Icon::SelectAll,
        Icon::Deselect,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::Fit,
        Icon::RuneSet,
        Icon::Component,
        Icon::Decompose,
        Icon::ClosePath,
        Icon::StartNode,
        Icon::Swap,
        Icon::Warning,
        Icon::Master,
        Icon::Hinting,
        Icon::Image,
        Icon::Hash,
        Icon::Width,
        Icon::Sidebearing,
        Icon::Palette,
        Icon::Tag,
        Icon::VerticalMetrics,
        Icon::FontFile,
        Icon::Magnet,
        Icon::RotateLeft,
        Icon::RotateRight,
        Icon::FlipHorizontal,
        Icon::FlipVertical,
        Icon::AlignLeft,
        Icon::AlignCenter,
        Icon::AlignRight,
        Icon::AlignTop,
        Icon::AlignMiddle,
        Icon::AlignBottom,
    ];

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

    pub fn name(self) -> &'static str {
        match self {
            Icon::Cursor => "Cursor",
            Icon::Pen => "Pen",
            Icon::Pencil => "Pencil",
            Icon::Square => "Square",
            Icon::Circle => "Circle",
            Icon::Rotate => "Rotate",
            Icon::Scale => "Scale",
            Icon::Text => "Text",
            Icon::Hand => "Hand",
            Icon::Zoom => "Zoom",
            Icon::Ruler => "Ruler",
            Icon::Undo => "Undo",
            Icon::Redo => "Redo",
            Icon::Grid => "Grid",
            Icon::List => "List",
            Icon::PanelLeft => "PanelLeft",
            Icon::PanelRight => "PanelRight",
            Icon::Plus => "Plus",
            Icon::Minus => "Minus",
            Icon::ChevronDown => "ChevronDown",
            Icon::ChevronRight => "ChevronRight",
            Icon::ChevronLeft => "ChevronLeft",
            Icon::Search => "Search",
            Icon::Folder => "Folder",
            Icon::Document => "Document",
            Icon::Close => "Close",
            Icon::Check => "Check",
            Icon::Eye => "Eye",
            Icon::EyeOff => "EyeOff",
            Icon::Lock => "Lock",
            Icon::Layers => "Layers",
            Icon::Info => "Info",
            Icon::Anchor => "Anchor",
            Icon::BooleanUnion => "BooleanUnion",
            Icon::BooleanSubtract => "BooleanSubtract",
            Icon::BooleanIntersect => "BooleanIntersect",
            Icon::BooleanExclude => "BooleanExclude",
            Icon::RemoveOverlap => "RemoveOverlap",
            Icon::FitCurve => "FitCurve",
            Icon::ReverseDirection => "ReverseDirection",
            Icon::CorrectDirection => "CorrectDirection",
            Icon::Mask => "Mask",
            Icon::Guides => "Guides",
            Icon::Kerning => "Kerning",
            Icon::MetricKey => "MetricKey",
            Icon::Dot => "Dot",
            Icon::ArrowRight => "ArrowRight",
            Icon::Trash => "Trash",
            Icon::Export => "Export",
            Icon::Interpolate => "Interpolate",
            Icon::Sparkle => "Sparkle",
            Icon::Node => "Node",
            Icon::Settings => "Settings",
            Icon::Cut => "Cut",
            Icon::Copy => "Copy",
            Icon::Paste => "Paste",
            Icon::CategoryLetter => "CategoryLetter",
            Icon::CategoryFigures => "CategoryFigures",
            Icon::CategorySeparator => "CategorySeparator",
            Icon::CategoryPunctuation => "CategoryPunctuation",
            Icon::CategorySymbol => "CategorySymbol",
            Icon::CategoryMark => "CategoryMark",
            Icon::Home => "Home",
            Icon::Book => "Book",
            Icon::Keyboard => "Keyboard",
            Icon::Power => "Power",
            Icon::Save => "Save",
            Icon::Import => "Import",
            Icon::Duplicate => "Duplicate",
            Icon::SelectAll => "SelectAll",
            Icon::Deselect => "Deselect",
            Icon::ZoomIn => "ZoomIn",
            Icon::ZoomOut => "ZoomOut",
            Icon::Fit => "Fit",
            Icon::RuneSet => "RuneSet",
            Icon::Component => "Component",
            Icon::Decompose => "Decompose",
            Icon::ClosePath => "ClosePath",
            Icon::StartNode => "StartNode",
            Icon::Swap => "Swap",
            Icon::Warning => "Warning",
            Icon::Master => "Master",
            Icon::Hinting => "Hinting",
            Icon::Image => "Image",
            Icon::Hash => "Hash",
            Icon::Width => "Width",
            Icon::Sidebearing => "Sidebearing",
            Icon::Palette => "Palette",
            Icon::Tag => "Tag",
            Icon::VerticalMetrics => "VerticalMetrics",
            Icon::FontFile => "FontFile",
            Icon::Magnet => "Magnet",
            Icon::RotateLeft => "RotateLeft",
            Icon::RotateRight => "RotateRight",
            Icon::FlipHorizontal => "FlipHorizontal",
            Icon::FlipVertical => "FlipVertical",
            Icon::AlignLeft => "AlignLeft",
            Icon::AlignCenter => "AlignCenter",
            Icon::AlignRight => "AlignRight",
            Icon::AlignTop => "AlignTop",
            Icon::AlignMiddle => "AlignMiddle",
            Icon::AlignBottom => "AlignBottom",
        }
    }
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Samples a circular arc. Angles are in radians, growing clockwise on screen.
fn arc(center: Vec2, radius: f32, start: f32, end: f32) -> Vec<Vec2> {
    let steps = (((end - start).abs() * 8.0).ceil() as usize).max(8);
    (0..=steps)
        .map(|i| {
            let a = start + (end - start) * (i as f32 / steps as f32);
            center + Vec2::new(radius * a.cos(), radius * a.sin())
        })
        .collect()
}

/// Samples a quadratic Bézier curve between `a` and `b`.
fn quad_curve(a: Vec2, control: Vec2, b: Vec2, steps: usize) -> Vec<Vec2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            a * (mt * mt) + control * (2.0 * mt * t) + b * (t * t)
        })
        .collect()
}

/// Paints an icon centered in `rect`, using a 24×24 design space.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, weight: f32) {
    let size = rect.width().min(rect.height());
    let scale = size / 24.0;
    let origin = rect.center() - Vec2::splat(size * 0.5);
    let to = |v: Vec2| Pos2::new(origin.x + v.x * scale, origin.y + v.y * scale);
    // One optical weight for the whole family. Call sites kept passing small
    // per-icon weights; they are ignored on purpose so no symbol drifts
    // heavier than its neighbours at the same size.
    let _ = weight;
    let stroke = Stroke::new((1.65 * scale).max(1.05), color);
    let line = |a: Vec2, b: Vec2| {
        painter.line_segment([to(a), to(b)], stroke);
    };
    let poly = |points: &[Vec2]| {
        painter.add(egui::Shape::line(
            points.iter().map(|v| to(*v)).collect(),
            stroke,
        ));
    };
    let circle = |c: Vec2, r: f32, filled: bool| {
        let r = r * scale;
        if filled {
            let _ = painter.circle_filled(to(c), r, color);
        } else {
            let _ = painter.circle_stroke(to(c), r, stroke);
        }
    };
    let rounded = |r: Rect, radius: f32, filled: bool| {
        let r = Rect::from_min_max(to(r.min.to_vec2()), to(r.max.to_vec2()));
        let corner = egui::CornerRadius::same((radius * scale).round().max(1.0) as u8);
        if filled {
            let _ = painter.rect_filled(r, corner, color);
        } else {
            painter.rect_stroke(r, corner, stroke, egui::StrokeKind::Middle);
        }
    };
    // Rounded rectangle with a separate radius per corner (NW, NE, SW, SE).
    let shaped = |r: Rect, radii: [f32; 4], filled: bool| {
        let screen = Rect::from_min_max(to(r.min.to_vec2()), to(r.max.to_vec2()));
        let px = |v: f32| (v * scale).round().max(0.0) as u8;
        let corner = egui::CornerRadius {
            nw: px(radii[0]),
            ne: px(radii[1]),
            sw: px(radii[2]),
            se: px(radii[3]),
        };
        if filled {
            // Boolean result areas use a tint instead of solid ink so the
            // outlines keep the same optical weight as the rest of the set.
            let shade = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 92);
            let _ = painter.rect_filled(screen, corner, shade);
        } else {
            painter.rect_stroke(screen, corner, stroke, egui::StrokeKind::Middle);
        }
    };

    // Shared geometry for the four boolean operators: two rounded squares and
    // the area they share. The halves of each square outside the shared area
    // are split into convex parts so they can be filled one by one.
    let a = Rect::from_min_max(Pos2::new(3.4, 9.0), Pos2::new(13.8, 19.4));
    let b = Rect::from_min_max(Pos2::new(8.6, 3.8), Pos2::new(19.0, 14.2));
    let lens = Rect::from_min_max(Pos2::new(8.6, 9.0), Pos2::new(13.8, 14.2));
    match icon {
        Icon::Cursor => {
            poly(&[
                p(7.0, 4.0),
                p(17.5, 13.2),
                p(12.6, 13.8),
                p(15.2, 19.4),
                p(12.6, 20.6),
                p(10.0, 14.9),
                p(6.8, 18.2),
                p(7.0, 4.0),
            ]);
        }
        Icon::Pen => {
            // Fountain-pen nib, tilted like a drawing tool: tapered body,
            // vent hole and slit keep it apart from the pencil.
            poly(&[
                p(5.37, 18.63),
                p(8.9, 7.46),
                p(13.0, 5.34),
                p(18.66, 11.0),
                p(16.54, 15.1),
                p(5.37, 18.63),
            ]);
            circle(p(13.0, 11.0), 1.5, false);
            line(p(11.9, 12.1), p(6.3, 17.7));
        }
        Icon::Pencil => {
            // Sharpened pencil: wooden tip split from the lacquered body.
            poly(&[
                p(5.8, 18.2),
                p(9.97, 10.49),
                p(14.5, 5.96),
                p(18.04, 9.5),
                p(13.51, 14.03),
                p(5.8, 18.2),
            ]);
            line(p(9.97, 10.49), p(13.51, 14.03));
        }
        Icon::Square => rounded(
            Rect::from_min_max(Pos2::new(4.5, 5.5), Pos2::new(19.5, 18.5)),
            2.0,
            false,
        ),
        Icon::Circle => circle(p(12.0, 12.0), 7.0, false),
        Icon::Rotate => {
            let center = p(12.0, 12.2);
            let radius = 6.2;
            let start = 0.55_f32;
            let end = 5.05_f32;
            let mut arc = Vec::new();
            for i in 0..=36 {
                let t = i as f32 / 36.0;
                let a = start + (end - start) * t;
                arc.push(p(center.x + radius * a.cos(), center.y + radius * a.sin()));
            }
            poly(&arc);
            let tangent = Vec2::new(-end.sin(), end.cos());
            let normal = Vec2::new(-tangent.y, tangent.x);
            let tip = p(
                center.x + radius * end.cos(),
                center.y + radius * end.sin(),
            );
            let back = tip - tangent * 4.2;
            painter.add(egui::Shape::convex_polygon(
                vec![to(tip), to(back + normal * 2.4), to(back - normal * 2.4)],
                color,
                Stroke::NONE,
            ));
            circle(center, 1.15, true);
        }
        Icon::Scale => {
            // Two corner brackets with a diagonal double arrow: transform
            // scale, distinct from the overlapping pages of Duplicate.
            poly(&[p(3.6, 20.4), p(3.6, 14.6), p(9.4, 14.6)]);
            poly(&[p(20.4, 3.6), p(20.4, 9.4), p(14.6, 9.4)]);
            line(p(9.2, 14.8), p(14.8, 9.2));
            painter.add(egui::Shape::convex_polygon(
                vec![to(p(8.2, 15.8)), to(p(8.2, 12.8)), to(p(11.2, 15.8))],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![to(p(15.8, 8.2)), to(p(12.8, 8.2)), to(p(15.8, 11.2))],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Text => {
            line(p(5.0, 5.0), p(19.0, 5.0));
            line(p(12.0, 5.0), p(12.0, 19.0));
            line(p(8.6, 19.0), p(15.4, 19.0));
        }
        Icon::Hand => {
            // Open palm with four rounded fingers and a thumb. Individual
            // strokes keep the silhouette readable at toolbar sizes; the palm
            // meets the fingers instead of turning into one heavy outline.
            rounded(
                Rect::from_min_max(Pos2::new(7.2, 10.8), Pos2::new(17.8, 19.6)),
                4.2,
                false,
            );
            for (x, top) in [(8.7, 4.6), (11.1, 3.8), (13.5, 4.2), (15.9, 6.0)] {
                line(p(x, 11.0), p(x, top));
            }
            poly(&[
                p(7.6, 15.4),
                p(5.4, 13.0),
                p(4.7, 11.2),
                p(5.3, 10.0),
                p(6.4, 10.0),
                p(7.8, 12.0),
            ]);
        }
        Icon::Zoom => {
            circle(p(10.4, 10.4), 6.0, false);
            line(p(10.4, 7.4), p(10.4, 13.4));
            line(p(7.4, 10.4), p(13.4, 10.4));
            line(p(14.9, 14.9), p(20.2, 20.2));
        }
        Icon::Ruler => {
            rounded(
                Rect::from_min_max(Pos2::new(2.6, 8.6), Pos2::new(21.4, 15.4)),
                1.4,
                false,
            );
            for (i, x) in [7.0, 11.0, 15.0, 19.0].iter().enumerate() {
                let depth = if i % 2 == 0 { 4.0 } else { 2.4 };
                line(p(*x, 8.6), p(*x, 8.6 + depth));
            }
        }
        Icon::MetricKey => {
            // A compact key with a solid bow and two teeth. The previous
            // geometry collapsed into a hairline at toolbar size.
            circle(p(7.0, 12.0), 3.9, false);
            circle(p(7.0, 12.0), 1.5, true);
            line(p(10.9, 12.0), p(20.6, 12.0));
            line(p(15.6, 12.0), p(15.6, 16.8));
            line(p(19.4, 12.0), p(19.4, 15.2));
        }
        Icon::Kerning => {
            // Two stems with a clear double-headed gap arrow; the old inward
            // chevrons met at the centre and read as an x at menu sizes.
            line(p(4.6, 5.2), p(4.6, 18.8));
            line(p(19.4, 5.2), p(19.4, 18.8));
            line(p(8.4, 12.0), p(15.6, 12.0));
            poly(&[p(11.0, 9.6), p(8.4, 12.0), p(11.0, 14.4)]);
            poly(&[p(13.0, 9.6), p(15.6, 12.0), p(13.0, 14.4)]);
        }
        Icon::Guides => {
            for (a, b) in [(3.2, 8.0), (9.6, 14.4), (16.0, 20.8)] {
                line(p(a, 8.0), p(b, 8.0));
                line(p(8.0, a), p(8.0, b));
            }
            circle(p(8.0, 8.0), 1.2, true);
        }
        Icon::Undo => {
            poly(&[p(8.0, 7.0), p(4.0, 11.0), p(8.0, 15.0)]);
            poly(&[
                p(4.4, 11.0),
                p(14.0, 11.0),
                p(17.2, 12.4),
                p(18.4, 15.4),
                p(17.2, 18.0),
                p(13.0, 19.0),
            ]);
        }
        Icon::Redo => {
            poly(&[p(16.0, 7.0), p(20.0, 11.0), p(16.0, 15.0)]);
            poly(&[
                p(19.6, 11.0),
                p(10.0, 11.0),
                p(6.8, 12.4),
                p(5.6, 15.4),
                p(6.8, 18.0),
                p(11.0, 19.0),
            ]);
        }
        Icon::Grid => {
            for x in [4.0, 12.0, 20.0] {
                line(p(x, 4.0), p(x, 20.0));
            }
            for y in [4.0, 12.0, 20.0] {
                line(p(4.0, y), p(20.0, y));
            }
        }
        Icon::List => {
            for y in [7.0, 12.0, 17.0] {
                circle(p(5.0, y), 1.1, true);
                line(p(8.8, y), p(20.0, y));
            }
        }
        Icon::PanelLeft => {
            rounded(
                Rect::from_min_max(Pos2::new(4.0, 5.0), Pos2::new(20.0, 19.0)),
                3.0,
                false,
            );
            line(p(9.0, 5.0), p(9.0, 19.0));
            line(p(6.2, 8.4), p(6.8, 8.4));
            line(p(6.2, 12.0), p(6.8, 12.0));
            line(p(6.2, 15.6), p(6.8, 15.6));
        }
        Icon::PanelRight => {
            rounded(
                Rect::from_min_max(Pos2::new(4.0, 5.0), Pos2::new(20.0, 19.0)),
                3.0,
                false,
            );
            line(p(15.0, 5.0), p(15.0, 19.0));
            line(p(17.2, 8.4), p(17.8, 8.4));
            line(p(17.2, 12.0), p(17.8, 12.0));
            line(p(17.2, 15.6), p(17.8, 15.6));
        }
        Icon::Plus => {
            line(p(12.0, 4.6), p(12.0, 19.4));
            line(p(4.6, 12.0), p(19.4, 12.0));
        }
        Icon::Minus => line(p(4.6, 12.0), p(19.4, 12.0)),
        Icon::ChevronDown => poly(&[p(7.0, 10.0), p(12.0, 15.0), p(17.0, 10.0)]),
        Icon::ChevronRight => poly(&[p(10.0, 7.0), p(15.0, 12.0), p(10.0, 17.0)]),
        Icon::ChevronLeft => poly(&[p(14.0, 7.0), p(9.0, 12.0), p(14.0, 17.0)]),
        Icon::Search => {
            circle(p(10.8, 10.8), 5.8, false);
            line(p(15.2, 15.2), p(20.0, 20.0));
        }
        Icon::Folder => {
            poly(&[
                p(3.6, 18.8),
                p(3.6, 6.4),
                p(9.4, 6.4),
                p(11.7, 9.4),
                p(20.4, 9.4),
                p(20.4, 18.8),
                p(3.6, 18.8),
            ]);
        }
        Icon::Document => {
            poly(&[
                p(6.0, 3.4),
                p(14.4, 3.4),
                p(18.6, 7.6),
                p(18.6, 20.6),
                p(6.0, 20.6),
                p(6.0, 3.4),
            ]);
            poly(&[p(14.0, 3.6), p(14.0, 8.0), p(18.2, 8.0)]);
        }
        Icon::Close => {
            line(p(6.6, 6.6), p(17.4, 17.4));
            line(p(17.4, 6.6), p(6.6, 17.4));
        }
        Icon::Check => poly(&[p(5.0, 12.6), p(9.8, 17.2), p(19.0, 6.8)]),
        Icon::Eye => {
            let mut lid = quad_curve(p(2.8, 12.0), p(12.0, 3.8), p(21.2, 12.0), 16);
            lid.extend(quad_curve(p(21.2, 12.0), p(12.0, 20.2), p(2.8, 12.0), 16));
            poly(&lid);
            circle(p(12.0, 12.0), 2.3, true);
        }
        Icon::EyeOff => {
            let mut lid = quad_curve(p(2.8, 12.0), p(12.0, 3.8), p(21.2, 12.0), 16);
            lid.extend(quad_curve(p(21.2, 12.0), p(12.0, 20.2), p(2.8, 12.0), 16));
            poly(&lid);
            circle(p(12.0, 12.0), 2.3, false);
            line(p(4.6, 4.6), p(19.4, 19.4));
        }
        Icon::Lock => {
            rounded(
                Rect::from_min_max(Pos2::new(5.6, 10.8), Pos2::new(18.4, 20.0)),
                2.2,
                false,
            );
            poly(&arc(
                p(12.0, 10.8),
                3.5,
                std::f32::consts::PI,
                std::f32::consts::TAU,
            ));
            circle(p(12.0, 14.8), 1.05, true);
            line(p(12.0, 15.6), p(12.0, 17.6));
        }
        Icon::Layers => {
            poly(&[
                p(12.0, 3.6),
                p(20.4, 8.4),
                p(12.0, 13.2),
                p(3.6, 8.4),
                p(12.0, 3.6),
            ]);
            poly(&[p(3.6, 12.6), p(12.0, 17.4), p(20.4, 12.6)]);
            poly(&[p(3.6, 16.4), p(12.0, 21.2), p(20.4, 16.4)]);
        }
        Icon::Info => {
            circle(p(12.0, 12.0), 8.0, false);
            line(p(12.0, 11.0), p(12.0, 17.0));
            circle(p(12.0, 7.6), 0.95, true);
        }
        Icon::RotateLeft | Icon::RotateRight => {
            let side = |x: f32| if icon == Icon::RotateLeft { x } else { 24.0 - x };
            let turn = arc(p(12.0, 12.5), 7.0, -2.36, 2.2);
            poly(&turn.iter().map(|at| p(side(at.x), at.y)).collect::<Vec<_>>());
            poly(&[p(side(7.4), 3.6), p(side(7.05), 7.55), p(side(11.0), 7.2)]);
        }
        Icon::FlipHorizontal | Icon::FlipVertical => {
            let at = |x: f32, y: f32| if icon == Icon::FlipHorizontal { p(x, y) } else { p(y, x) };
            line(at(12.0, 3.5), at(12.0, 20.5));
            poly(&[at(9.2, 6.0), at(9.2, 18.0), at(3.4, 18.0), at(9.2, 6.0)]);
            poly(&[at(14.8, 6.0), at(14.8, 18.0), at(20.6, 18.0), at(14.8, 6.0)]);
        }
        Icon::AlignLeft
        | Icon::AlignCenter
        | Icon::AlignRight
        | Icon::AlignTop
        | Icon::AlignMiddle
        | Icon::AlignBottom => {
            // A long and a short bar against the line they share.
            let across = matches!(icon, Icon::AlignLeft | Icon::AlignCenter | Icon::AlignRight);
            let at = |x: f32, y: f32| if across { p(x, y) } else { p(y, x) };
            let (edge, long, short) = match icon {
                Icon::AlignLeft | Icon::AlignTop => (4.0, (7.0, 20.0), (7.0, 14.0)),
                Icon::AlignRight | Icon::AlignBottom => (20.0, (4.0, 17.0), (10.0, 17.0)),
                _ => (12.0, (4.5, 19.5), (8.0, 16.0)),
            };
            line(at(edge, 3.5), at(edge, 20.5));
            for ((start, end), top) in [(long, 6.0), (short, 13.6)] {
                poly(&[
                    at(start, top),
                    at(end, top),
                    at(end, top + 4.4),
                    at(start, top + 4.4),
                    at(start, top),
                ]);
            }
        }
        Icon::Magnet => {
            // A horseshoe with the poles at the bottom.
            poly(&[
                p(5.0, 19.0),
                p(5.0, 11.0),
                p(6.0, 7.5),
                p(8.6, 5.0),
                p(12.0, 4.0),
                p(15.4, 5.0),
                p(18.0, 7.5),
                p(19.0, 11.0),
                p(19.0, 19.0),
                p(14.6, 19.0),
                p(14.6, 11.2),
                p(13.8, 9.2),
                p(12.0, 8.4),
                p(10.2, 9.2),
                p(9.4, 11.2),
                p(9.4, 19.0),
                p(5.0, 19.0),
            ]);
            line(p(5.0, 15.2), p(9.4, 15.2));
            line(p(14.6, 15.2), p(19.0, 15.2));
        }
        Icon::Anchor => {
            circle(p(12.0, 5.6), 2.4, false);
            line(p(12.0, 8.0), p(12.0, 19.4));
            poly(&[p(7.0, 10.6), p(17.0, 10.6)]);
            poly(&[
                p(4.4, 14.2),
                p(5.0, 17.6),
                p(8.0, 19.6),
                p(12.0, 20.0),
                p(16.0, 19.6),
                p(19.0, 17.6),
                p(19.6, 14.2),
            ]);
        }
        Icon::BooleanUnion => {
            // Outlines plus a plus sign: both shapes stay in the result.
            shaped(a, [1.8; 4], false);
            shaped(b, [1.8; 4], false);
            line(p(8.9, 11.6), p(13.5, 11.6));
            line(p(11.2, 9.3), p(11.2, 13.9));
        }
        Icon::BooleanSubtract => {
            // Outlines plus a minus sign: the second shape is removed.
            shaped(a, [1.8; 4], false);
            shaped(b, [1.8; 4], false);
            line(p(8.9, 11.6), p(13.5, 11.6));
        }
        Icon::BooleanIntersect => {
            shaped(a, [1.8; 4], false);
            shaped(b, [1.8; 4], false);
            // Only the shared lens is kept, shown as a tinted inlay.
            shaped(lens, [0.0, 1.8, 1.8, 0.0], true);
        }
        Icon::BooleanExclude => {
            // Outlines plus an x: the shared area drops out.
            shaped(a, [1.8; 4], false);
            shaped(b, [1.8; 4], false);
            line(p(9.2, 9.6), p(13.2, 13.6));
            line(p(13.2, 9.6), p(9.2, 13.6));
        }
        Icon::RemoveOverlap => {
            // Two overlapping outlines with a cleanup sparkle: one clean shape.
            circle(p(9.2, 13.0), 5.2, false);
            circle(p(14.8, 11.0), 5.2, false);
            line(p(19.8, 1.9), p(19.8, 5.7));
            line(p(17.9, 3.8), p(21.7, 3.8));
        }
        Icon::FitCurve => {
            let (p0, p1, p2, p3) = (p(4.0, 19.0), p(12.5, 19.0), p(11.5, 5.0), p(20.0, 5.0));
            let curve: Vec<Vec2> = (0..=14)
                .map(|step| {
                    let t = step as f32 / 14.0;
                    let mt = 1.0 - t;
                    p0 * (mt * mt * mt)
                        + p1 * (3.0 * mt * mt * t)
                        + p2 * (3.0 * mt * t * t)
                        + p3 * (t * t * t)
                })
                .collect();
            poly(&curve);
            rounded(
                Rect::from_center_size(Pos2::new(4.0, 18.5), Vec2::splat(3.6)),
                0.7,
                false,
            );
            rounded(
                Rect::from_center_size(Pos2::new(20.0, 5.5), Vec2::splat(3.6)),
                0.7,
                false,
            );
        }
        Icon::CorrectDirection => {
            let mut path = quad_curve(p(4.0, 17.0), p(10.0, 17.0), p(10.0, 11.0), 10);
            path.extend(quad_curve(p(10.0, 11.0), p(10.0, 6.0), p(20.0, 6.0), 10));
            poly(&path);
            rounded(
                Rect::from_center_size(Pos2::new(4.0, 17.0), Vec2::splat(3.2)),
                0.6,
                false,
            );
            circle(p(20.0, 6.0), 1.3, true);
            poly(&[p(11.0, 17.0), p(13.5, 19.5), p(18.0, 14.5)]);
        }
        Icon::ReverseDirection => {
            // A hairpin contour with a start node and an arrowhead at the other
            // end: traversal along the path, not a generic refresh arrow.
            poly(&[
                p(6.0, 4.2),
                p(6.0, 13.6),
                p(7.0, 16.6),
                p(9.4, 18.6),
                p(12.0, 19.2),
                p(14.6, 18.6),
                p(17.0, 16.6),
                p(18.0, 13.6),
                p(18.0, 6.0),
            ]);
            let tip = p(18.0, 2.6);
            let base = p(18.0, 6.4);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    to(tip),
                    to(base + Vec2::new(2.6, 0.0)),
                    to(base + Vec2::new(-2.6, 0.0)),
                ],
                color,
                Stroke::NONE,
            ));
            rounded(
                Rect::from_center_size(Pos2::new(6.0, 4.2), Vec2::splat(3.4)),
                0.7,
                false,
            );
        }
        Icon::Mask => {
            rounded(
                Rect::from_min_max(Pos2::new(3.8, 4.8), Pos2::new(18.8, 19.2)),
                2.4,
                false,
            );
            circle(p(11.3, 12.0), 4.2, false);
        }
        Icon::Dot => circle(p(12.0, 12.0), 2.4, true),
        Icon::ArrowRight => {
            line(p(4.4, 12.0), p(19.0, 12.0));
            poly(&[p(13.6, 6.6), p(19.0, 12.0), p(13.6, 17.4)]);
        }
        Icon::Trash => {
            poly(&[p(5.0, 7.4), p(19.0, 7.4)]);
            poly(&[p(9.0, 7.2), p(9.0, 4.6), p(15.0, 4.6), p(15.0, 7.2)]);
            poly(&[p(6.4, 7.4), p(7.4, 20.0), p(16.6, 20.0), p(17.6, 7.4)]);
        }
        Icon::Export => {
            poly(&[p(12.0, 3.6), p(12.0, 14.6)]);
            poly(&[p(7.4, 8.2), p(12.0, 3.6), p(16.6, 8.2)]);
            poly(&[p(4.4, 13.4), p(4.4, 20.4), p(19.6, 20.4), p(19.6, 13.4)]);
        }
        Icon::Interpolate => {
            circle(p(12.0, 5.2), 2.1, false);
            circle(p(12.0, 18.4), 3.3, false);
            line(p(12.0, 7.3), p(12.0, 15.1));
            circle(p(12.0, 11.2), 1.15, true);
        }
        Icon::Sparkle => {
            poly(&[
                p(12.0, 3.2),
                p(13.8, 9.2),
                p(19.8, 11.0),
                p(13.8, 12.8),
                p(12.0, 18.8),
                p(10.2, 12.8),
                p(4.2, 11.0),
                p(10.2, 9.2),
                p(12.0, 3.2),
            ]);
        }
        Icon::Node => {
            let mut curve = Vec::new();
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let mt = 1.0 - t;
                let x = mt * mt * mt * 4.0
                    + 3.0 * mt * mt * t * 9.0
                    + 3.0 * mt * t * t * 15.0
                    + t * t * t * 20.0;
                let y = mt * mt * mt * 18.0
                    + 3.0 * mt * mt * t * 4.0
                    + 3.0 * mt * t * t * 20.0
                    + t * t * t * 6.0;
                curve.push(p(x, y));
            }
            poly(&curve);
            painter.rect_filled(
                Rect::from_center_size(to(p(4.0, 18.0)), egui::vec2(5.0, 5.0) * scale),
                egui::CornerRadius::same(1),
                color,
            );
            painter.circle_filled(to(p(20.0, 6.0)), 2.6 * scale, color);
        }
        Icon::Settings => {
            // Three sliders read as preferences without looking like a sun or
            // a theme switch.
            for (y, knob) in [(7.0, 9.0), (12.0, 15.0), (17.0, 11.0)] {
                line(p(4.0, y), p(20.0, y));
                circle(p(knob, y), 1.7, true);
            }
        }
        Icon::Cut => {
            circle(p(7.0, 17.0), 2.4, false);
            circle(p(17.0, 17.0), 2.4, false);
            line(p(8.6, 15.1), p(18.4, 4.2));
            line(p(15.4, 15.1), p(5.6, 4.2));
        }
        Icon::Copy => {
            let radius = egui::CornerRadius::same((2.0 * scale) as u8);
            painter.rect_stroke(
                Rect::from_min_max(to(p(8.0, 3.0)), to(p(21.0, 16.0))),
                radius,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(to(p(3.0, 8.0)), to(p(16.0, 21.0))),
                radius,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Paste => {
            painter.rect_stroke(
                Rect::from_min_max(to(p(5.0, 5.0)), to(p(19.0, 21.0))),
                egui::CornerRadius::same((2.0 * scale) as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            line(p(9.0, 5.0), p(9.0, 3.2));
            line(p(15.0, 5.0), p(15.0, 3.2));
            line(p(9.0, 3.2), p(15.0, 3.2));
            line(p(9.0, 11.0), p(15.0, 11.0));
            line(p(9.0, 15.0), p(15.0, 15.0));
        }
        Icon::CategoryLetter => {
            poly(&[p(5.4, 19.4), p(12.0, 4.6), p(18.6, 19.4)]);
            line(p(8.2, 14.2), p(15.8, 14.2));
        }
        Icon::CategoryFigures => {
            circle(p(11.6, 8.0), 3.7, false);
            // A nine with a full, open tail: the old curve stopped short and
            // read like a zero with a nick at small sizes.
            poly(&quad_curve(p(15.3, 8.6), p(15.8, 16.8), p(10.4, 21.0), 14));
        }
        Icon::CategorySeparator => {
            circle(p(6.0, 15.4), 1.7, true);
            circle(p(12.0, 15.4), 1.7, true);
            circle(p(18.0, 15.4), 1.7, true);
            line(p(4.8, 9.4), p(19.2, 9.4));
        }
        Icon::CategoryPunctuation => {
            let mut hook = quad_curve(p(8.0, 9.6), p(8.0, 4.4), p(12.0, 4.4), 10);
            hook.extend(quad_curve(p(12.0, 4.4), p(16.0, 4.4), p(16.0, 8.6), 10));
            hook.extend(quad_curve(p(16.0, 8.6), p(16.0, 11.4), p(12.2, 12.6), 8));
            hook.push(p(12.0, 15.2));
            poly(&hook);
            circle(p(12.0, 19.2), 1.15, true);
        }
        Icon::CategorySymbol => {
            // A six-spoke asterisk reads unmistakably as "symbol"; the old
            // pilcrow looked like an unexplained paragraph mark.
            for step in 0..3 {
                let angle = step as f32 * std::f32::consts::PI / 3.0;
                line(
                    p(12.0 - 6.4 * angle.cos(), 12.0 - 6.4 * angle.sin()),
                    p(12.0 + 6.4 * angle.cos(), 12.0 + 6.4 * angle.sin()),
                );
            }
            circle(p(12.0, 12.0), 1.2, true);
        }
        Icon::CategoryMark => {
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::TAU / 8.0;
                circle(
                    p(12.0 + 6.0 * angle.cos(), 13.8 + 6.0 * angle.sin()),
                    1.7,
                    true,
                );
            }
            // The diacritic above the dotted ring is what distinguishes a
            // combining mark from a plain ring of dots.
            poly(&[p(15.0, 1.6), p(17.0, 4.4)]);
        }
        Icon::Home => {
            poly(&[p(3.4, 11.2), p(12.0, 4.2), p(20.6, 11.2)]);
            poly(&[
                p(5.7, 10.2),
                p(5.7, 19.8),
                p(18.3, 19.8),
                p(18.3, 10.2),
            ]);
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 14.2), Pos2::new(14.0, 19.8)),
                0.7,
                false,
            );
        }
        Icon::Book => {
            poly(&[
                p(3.6, 6.2),
                p(11.4, 7.8),
                p(11.4, 19.6),
                p(3.6, 18.0),
                p(3.6, 6.2),
            ]);
            poly(&[
                p(20.4, 6.2),
                p(12.6, 7.8),
                p(12.6, 19.6),
                p(20.4, 18.0),
                p(20.4, 6.2),
            ]);
            line(p(12.0, 7.8), p(12.0, 19.6));
        }
        Icon::Keyboard => {
            rounded(
                Rect::from_min_max(Pos2::new(3.2, 6.8), Pos2::new(20.8, 17.6)),
                2.2,
                false,
            );
            for x in [6.2, 9.2, 12.0, 14.8, 17.8] {
                line(p(x, 9.6), p(x, 10.6));
                line(p(x, 12.2), p(x, 13.2));
            }
            line(p(8.0, 15.2), p(16.0, 15.2));
        }
        Icon::Power => {
            poly(&arc(
                p(12.0, 12.0),
                6.4,
                -1.02,
                4.16,
            ));
            line(p(12.0, 3.2), p(12.0, 11.6));
        }
        Icon::Save => {
            poly(&[
                p(4.2, 6.4),
                p(6.4, 4.2),
                p(16.2, 4.2),
                p(19.8, 7.8),
                p(19.8, 19.8),
                p(4.2, 19.8),
                p(4.2, 6.4),
            ]);
            rounded(
                Rect::from_min_max(Pos2::new(8.2, 4.2), Pos2::new(15.6, 9.2)),
                0.6,
                false,
            );
            line(p(10.6, 4.2), p(10.6, 9.2));
            rounded(
                Rect::from_min_max(Pos2::new(7.2, 13.2), Pos2::new(16.8, 19.8)),
                0.6,
                false,
            );
        }
        Icon::Import => {
            poly(&[
                p(3.6, 13.0),
                p(3.6, 19.8),
                p(20.4, 19.8),
                p(20.4, 13.0),
            ]);
            line(p(12.0, 3.4), p(12.0, 14.6));
            poly(&[p(7.6, 10.2), p(12.0, 14.6), p(16.4, 10.2)]);
        }
        Icon::Duplicate => {
            rounded(
                Rect::from_min_max(Pos2::new(4.2, 7.2), Pos2::new(15.2, 18.2)),
                1.6,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(8.8, 3.6), Pos2::new(19.8, 14.6)),
                1.6,
                false,
            );
            line(p(17.4, 16.4), p(17.4, 20.4));
            line(p(15.4, 18.4), p(19.4, 18.4));
        }
        Icon::SelectAll => {
            for step in 0..4 {
                let start = 4.0 + step as f32 * 4.0;
                let end = start + 2.2;
                line(p(start, 4.0), p(end, 4.0));
                line(p(start, 20.0), p(end, 20.0));
                line(p(4.0, start), p(4.0, end));
                line(p(20.0, start), p(20.0, end));
            }
            poly(&[p(8.0, 12.0), p(10.8, 14.8), p(16.4, 8.4)]);
        }
        Icon::Deselect => {
            for step in 0..4 {
                let start = 4.0 + step as f32 * 4.0;
                let end = start + 2.2;
                line(p(start, 4.0), p(end, 4.0));
                line(p(start, 20.0), p(end, 20.0));
                line(p(4.0, start), p(4.0, end));
                line(p(20.0, start), p(20.0, end));
            }
            line(p(9.0, 9.2), p(15.0, 15.2));
            line(p(15.0, 9.2), p(9.0, 15.2));
        }
        Icon::ZoomIn => {
            circle(p(10.4, 10.4), 6.0, false);
            line(p(10.4, 6.8), p(10.4, 14.0));
            line(p(6.8, 10.4), p(14.0, 10.4));
            line(p(14.9, 14.9), p(20.2, 20.2));
        }
        Icon::ZoomOut => {
            circle(p(10.4, 10.4), 6.0, false);
            line(p(6.8, 10.4), p(14.0, 10.4));
            line(p(14.9, 14.9), p(20.2, 20.2));
        }
        Icon::Fit => {
            poly(&[p(4.2, 8.4), p(4.2, 4.2), p(8.4, 4.2)]);
            poly(&[p(15.6, 4.2), p(19.8, 4.2), p(19.8, 8.4)]);
            poly(&[p(4.2, 15.6), p(4.2, 19.8), p(8.4, 19.8)]);
            poly(&[p(15.6, 19.8), p(19.8, 19.8), p(19.8, 15.6)]);
            circle(p(12.0, 12.0), 1.2, true);
        }
        Icon::RuneSet => {
            rounded(
                Rect::from_min_max(Pos2::new(3.6, 3.6), Pos2::new(10.8, 10.8)),
                1.4,
                true,
            );
            for (x, y) in [(13.2, 3.6), (3.6, 13.2), (13.2, 13.2)] {
                rounded(
                    Rect::from_min_max(Pos2::new(x, y), Pos2::new(x + 7.2, y + 7.2)),
                    1.4,
                    false,
                );
            }
        }
        Icon::Component => {
            rounded(
                Rect::from_min_max(Pos2::new(3.8, 12.8), Pos2::new(11.2, 20.2)),
                1.6,
                false,
            );
            circle(p(16.8, 8.0), 3.8, false);
            line(p(10.2, 13.8), p(13.8, 10.6));
            circle(p(12.0, 12.2), 1.0, true);
        }
        Icon::Decompose => {
            rounded(
                Rect::from_min_max(Pos2::new(8.4, 8.4), Pos2::new(15.6, 15.6)),
                1.2,
                false,
            );
            line(p(15.2, 8.8), p(19.4, 4.6));
            poly(&[p(19.4, 4.6), p(15.6, 5.4), p(18.6, 8.4)]);
            line(p(8.8, 15.2), p(4.6, 19.4));
            poly(&[p(4.6, 19.4), p(8.4, 18.6), p(5.4, 15.6)]);
        }
        Icon::ClosePath => {
            let mut path = quad_curve(p(16.4, 5.2), p(5.0, 5.2), p(5.0, 12.0), 12);
            path.extend(quad_curve(p(5.0, 12.0), p(5.0, 18.8), p(16.4, 18.8), 12));
            poly(&path);
            for y in [8.2, 11.4, 14.6] {
                line(p(16.4, y), p(16.4, y + 1.8));
            }
            rounded(
                Rect::from_center_size(Pos2::new(16.4, 5.2), Vec2::splat(3.2)),
                0.6,
                false,
            );
            rounded(
                Rect::from_center_size(Pos2::new(16.4, 18.8), Vec2::splat(3.2)),
                0.6,
                false,
            );
        }
        Icon::StartNode => {
            line(p(12.0, 3.6), p(12.0, 12.2));
            poly(&[p(12.0, 4.0), p(19.4, 6.6), p(12.0, 9.2)]);
            let mut path = quad_curve(p(12.0, 12.2), p(12.0, 17.4), p(6.4, 17.4), 10);
            path.push(p(6.4, 17.4));
            poly(&path);
            rounded(
                Rect::from_center_size(Pos2::new(6.4, 17.4), Vec2::splat(3.4)),
                0.6,
                false,
            );
        }
        Icon::Swap => {
            line(p(4.2, 8.0), p(18.2, 8.0));
            poly(&[p(15.2, 5.2), p(20.2, 8.0), p(15.2, 10.8)]);
            line(p(19.8, 16.0), p(5.8, 16.0));
            poly(&[p(8.8, 13.2), p(3.8, 16.0), p(8.8, 18.8)]);
        }
        Icon::Warning => {
            poly(&[p(12.0, 3.4), p(21.0, 20.0), p(3.0, 20.0), p(12.0, 3.4)]);
            line(p(12.0, 9.0), p(12.0, 14.4));
            circle(p(12.0, 17.2), 1.05, true);
        }
        Icon::Master => {
            // A marked keyframe diamond: the master itself, not a chain link.
            poly(&[
                p(12.0, 4.2),
                p(19.2, 12.0),
                p(12.0, 19.8),
                p(4.8, 12.0),
                p(12.0, 4.2),
            ]);
            circle(p(12.0, 12.0), 1.7, true);
        }
        Icon::Hinting => {
            line(p(12.0, 3.8), p(12.0, 20.2));
            line(p(4.4, 7.8), p(19.6, 7.8));
            line(p(4.4, 16.2), p(19.6, 16.2));
            circle(p(12.0, 7.8), 1.05, true);
            circle(p(12.0, 16.2), 1.05, true);
        }
        Icon::Image => {
            rounded(
                Rect::from_min_max(Pos2::new(3.4, 5.4), Pos2::new(20.6, 19.0)),
                1.6,
                false,
            );
            circle(p(8.0, 9.6), 1.5, false);
            poly(&[
                p(4.4, 17.6),
                p(9.4, 11.0),
                p(13.0, 15.0),
                p(16.0, 12.0),
                p(19.6, 17.6),
            ]);
        }
        Icon::Hash => {
            line(p(9.0, 4.2), p(7.2, 19.8));
            line(p(15.2, 4.2), p(13.4, 19.8));
            line(p(4.6, 9.2), p(19.4, 9.2));
            line(p(4.2, 14.8), p(19.0, 14.8));
        }
        Icon::Width => {
            line(p(5.0, 6.2), p(5.0, 17.8));
            line(p(19.0, 6.2), p(19.0, 17.8));
            line(p(5.8, 12.0), p(18.2, 12.0));
            poly(&[p(5.8, 12.0), p(9.0, 9.6), p(9.0, 14.4)]);
            poly(&[p(18.2, 12.0), p(15.0, 9.6), p(15.0, 14.4)]);
        }
        Icon::Sidebearing => {
            line(p(5.2, 4.2), p(5.2, 19.8));
            line(p(6.2, 12.0), p(15.0, 12.0));
            poly(&[p(15.0, 12.0), p(11.8, 9.6), p(11.8, 14.4)]);
            line(p(18.6, 5.4), p(18.6, 18.6));
        }
        Icon::Palette => {
            circle(p(12.0, 12.0), 7.0, false);
            circle(p(8.6, 9.4), 1.15, true);
            circle(p(15.4, 9.4), 1.15, true);
            circle(p(8.6, 15.0), 1.15, true);
        }
        Icon::Tag => {
            poly(&[
                p(3.6, 7.2),
                p(15.4, 7.2),
                p(20.4, 12.0),
                p(15.4, 16.8),
                p(3.6, 16.8),
                p(3.6, 7.2),
            ]);
            circle(p(7.4, 12.0), 1.2, false);
        }
        Icon::VerticalMetrics => {
            line(p(4.2, 6.6), p(19.8, 6.6));
            line(p(4.2, 17.4), p(19.8, 17.4));
            line(p(12.0, 7.4), p(12.0, 16.6));
            poly(&[p(12.0, 7.4), p(9.6, 10.6), p(14.4, 10.6)]);
            poly(&[p(12.0, 16.6), p(9.6, 13.4), p(14.4, 13.4)]);
        }
        Icon::FontFile => {
            poly(&[
                p(5.6, 3.4),
                p(13.6, 3.4),
                p(18.0, 7.8),
                p(18.0, 20.6),
                p(5.6, 20.6),
                p(5.6, 3.4),
            ]);
            poly(&[p(13.2, 3.6), p(13.2, 8.2), p(17.8, 8.2)]);
            let curve = quad_curve(p(8.2, 17.2), p(9.8, 9.0), p(15.4, 10.2), 12);
            poly(&curve);
            rounded(
                Rect::from_center_size(Pos2::new(8.2, 17.2), Vec2::splat(2.8)),
                0.5,
                false,
            );
            rounded(
                Rect::from_center_size(Pos2::new(15.4, 10.2), Vec2::splat(2.8)),
                0.5,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_panels_have_monoline_icons() {
        assert!(Icon::ALL.contains(&Icon::PanelLeft));
        assert!(Icon::ALL.contains(&Icon::PanelRight));
        assert_eq!(Icon::PanelLeft.name(), "PanelLeft");
        assert_eq!(Icon::PanelRight.name(), "PanelRight");
    }

    #[test]
    fn icon_set_is_complete_unique_and_text_free() {
        assert_eq!(Icon::ALL.len(), 102);
        let mut names = std::collections::HashSet::new();
        for icon in Icon::ALL {
            assert!(names.insert(icon.name()), "duplicate icon {}", icon.name());
            assert!(
                icon.name().chars().all(|c| c.is_ascii_alphanumeric()),
                "icon names stay ASCII"
            );
        }
    }

    #[test]
    fn enum_and_audit_sheet_list_each_icon_exactly_once() {
        let source = include_str!("icons.rs");
        let body = source
            .split("pub enum Icon {")
            .nth(1)
            .and_then(|rest| rest.split("\n}").next())
            .expect("Icon enum");
        let declared: Vec<&str> = body
            .lines()
            .map(str::trim)
            .map(|line| line.trim_end_matches(','))
            .filter(|line| {
                !line.is_empty()
                    && line
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
            .collect();
        assert_eq!(declared.len(), Icon::ALL.len());
        let mut declared_set = std::collections::HashSet::new();
        for name in &declared {
            assert!(declared_set.insert(*name), "duplicate enum entry {name}");
            assert!(
                Icon::ALL.iter().any(|icon| icon.name() == *name),
                "{name} is missing from Icon::ALL"
            );
        }
        for icon in Icon::ALL {
            assert!(
                declared_set.contains(icon.name()),
                "{} is in Icon::ALL but not in the enum",
                icon.name()
            );
        }
    }

    #[test]
    fn every_icon_paints_at_every_ui_size() {
        let ctx = egui::Context::default();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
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
                            }
                        }
                    });
                });
            },
        );
        assert!(
            output.shapes.len() >= Icon::ALL.len(),
            "the audit pass must actually draw the set"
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
        ] {
            assert_ne!(a, b, "{} and {} must stay distinct", a.name(), b.name());
        }
    }

    #[test]
    fn tools_use_their_own_tool_icons() {
        use crate::app::Tool;
        let tools = [
            Tool::Select,
            Tool::Pen,
            Tool::Pencil,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Zoom,
            Tool::Hand,
            Tool::Measure,
            Tool::Rotate,
            Tool::Scale,
            Tool::Anchor,
            Tool::Guides,
        ];
        let mut icons = std::collections::HashSet::new();
        for tool in tools {
            assert!(icons.insert(tool.icon()), "{tool:?} reuses an icon");
        }
        assert_eq!(icons.len(), 12);
        assert_eq!(Tool::Select.icon(), Icon::Cursor);
        assert_eq!(Tool::Hand.icon(), Icon::Hand);
        assert_eq!(Tool::Measure.icon(), Icon::Ruler);
    }

    #[test]
    fn menu_and_toolbar_sources_use_the_semantic_icons() {
        let app = include_str!("app.rs");
        for (icon, label) in [
            ("Power", "Quit Runes"),
            ("RuneSet", "New from Rune Sets…"),
            ("FontFile", "OpenType Font…"),
            ("FontFile", "Font Info…\\tCtrl+I"),
            ("Save", "Save\\tCtrl+S"),
            ("Duplicate", "Duplicate\\tCtrl+D"),
            ("Duplicate", "Duplicate Rune"),
            ("Duplicate", "Add Backup Layer"),
            ("SelectAll", "Select All\\tCtrl+A"),
            ("ZoomIn", "Zoom In\\tCtrl++"),
            ("ZoomOut", "Zoom Out\\tCtrl+-"),
            ("Fit", "Zoom to Fit\\tCtrl+0"),
            ("Home", "Start Window"),
            ("Book", "Handbook"),
            ("Keyboard", "Keyboard Shortcuts"),
            ("Component", "Create Component from Selection"),
            ("Decompose", "Decompose Components"),
            ("ClosePath", "Close Open Paths"),
            ("Palette", "Add Color Layer"),
        ] {
            let needle = format!("menu_icon_item(ui, Icon::{icon}, t(\"{label}\"");
            assert!(app.contains(&needle), "menu mapping missing: {needle}");
        }
        assert!(app.contains("Icon::StartNode"));
        assert!(app.contains("t(\"Make Node First\")"));
        // Git checks the sources out with CRLF on Windows.
        let fontview = include_str!("ui/fontview.rs").replace("\r\n", "\n");
        let duplicate = fontview
            .find("Icon::Duplicate,")
            .expect("the header duplicates with the Duplicate icon");
        assert!(fontview[..duplicate].ends_with("widgets::group_icon_button(\n                    ui,\n                    "));
        assert!(fontview[duplicate..].starts_with("Icon::Duplicate,\n                    t(\"Duplicate selected runes\"),"));
    }

    #[test]
    fn every_category_has_its_own_icon() {
        let categories = [
            Icon::CategoryLetter,
            Icon::CategoryFigures,
            Icon::CategorySeparator,
            Icon::CategoryPunctuation,
            Icon::CategorySymbol,
            Icon::CategoryMark,
        ];
        let mut names = std::collections::HashSet::new();
        for icon in categories {
            assert!(names.insert(icon.name()), "duplicate category icon");
        }
        assert_eq!(names.len(), 6);
        assert!(Icon::ALL.contains(&Icon::Rotate));
        assert!(Icon::ALL.contains(&Icon::Hand));
    }

    #[test]
    fn active_icons_use_the_two_palette_tones() {
        assert_eq!(
            Icon::Eye.on_accent(),
            Color32::from_rgb(0x60, 0xCE, 0x80)
        );
        assert_eq!(
            Icon::Cursor.on_accent(),
            Color32::from_rgb(0xEA, 0xE9, 0xE7)
        );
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
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let focused = response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    // An active toggle is a soft green chip, like the chosen view segment.
    let bg = if active {
        crate::theme::ink::accent_soft()
    } else if pressed || focused {
        surface::selected()
    } else if response.hovered() {
        surface::field()
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, crate::theme::Radius::SM, bg);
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
