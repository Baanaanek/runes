//! Vector icons drawn with the egui painter.
//!
//! All icons share a 24×24 design grid with rounded caps so they read as one
//! family and stay crisp at any DPI.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use crate::theme::surface;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Cursor,
    Pen,
    Pencil,
    Square,
    Circle,
    Eraser,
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
    Mask,
    Guides,
    Kerning,
    MetricKey,
    Dot,
    Align,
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
}

impl Icon {
    /// Every icon in the set, for the visual audit sheet.
    pub const ALL: &'static [Icon] = &[
        Icon::Cursor,
        Icon::Pen,
        Icon::Pencil,
        Icon::Square,
        Icon::Circle,
        Icon::Eraser,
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
        Icon::Mask,
        Icon::Guides,
        Icon::Kerning,
        Icon::MetricKey,
        Icon::Dot,
        Icon::Align,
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
            Icon::Eraser => "Eraser",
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
            Icon::Mask => "Mask",
            Icon::Guides => "Guides",
            Icon::Kerning => "Kerning",
            Icon::MetricKey => "MetricKey",
            Icon::Dot => "Dot",
            Icon::Align => "Align",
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
        }
    }
}

fn p(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Paints an icon centered in `rect`, using a 24×24 design space.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, weight: f32) {
    let size = rect.width().min(rect.height());
    let scale = size / 24.0;
    let origin = rect.center() - Vec2::splat(size * 0.5);
    let to = |v: Vec2| Pos2::new(origin.x + v.x * scale, origin.y + v.y * scale);
    let stroke = Stroke::new((weight * scale).max(1.0), color);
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
        if filled {
            let _ = painter.rect_filled(r, radius, color);
        } else {
            painter.rect_stroke(
                r,
                egui::CornerRadius::same((radius * scale).round().max(1.0) as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        let _ = &painter;
    };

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
            poly(&[
                p(5.0, 19.0),
                p(5.6, 12.6),
                p(15.4, 2.8),
                p(21.2, 8.6),
                p(11.4, 18.4),
                p(5.0, 19.0),
            ]);
            line(p(13.6, 4.6), p(19.4, 10.4));
        }
        Icon::Pencil => {
            poly(&[
                p(4.4, 19.6),
                p(5.8, 14.4),
                p(15.2, 5.0),
                p(19.0, 8.8),
                p(9.6, 18.2),
                p(4.4, 19.6),
            ]);
            circle(p(17.1, 6.9), 0.9, true);
        }
        Icon::Square => rounded(
            Rect::from_min_max(Pos2::new(4.5, 5.5), Pos2::new(19.5, 18.5)),
            2.0,
            false,
        ),
        Icon::Circle => circle(p(12.0, 12.0), 7.0, false),
        Icon::Eraser => {
            poly(&[
                p(3.6, 16.4),
                p(11.6, 8.4),
                p(17.6, 14.4),
                p(13.6, 18.4),
                p(6.6, 18.4),
                p(3.6, 16.4),
            ]);
            line(p(9.6, 6.4), p(19.4, 16.2));
        }
        Icon::Rotate => {
            let center = p(12.0, 12.2);
            let radius = 6.4;
            let start = 0.9_f32;
            let end = 5.3_f32;
            let mut arc = Vec::new();
            for i in 0..=30 {
                let t = i as f32 / 30.0;
                let a = start + (end - start) * t;
                arc.push(p(center.x + radius * a.cos(), center.y + radius * a.sin()));
            }
            poly(&arc);
            let tip = p(
                center.x + (radius + 1.6) * end.cos(),
                center.y + (radius + 1.6) * end.sin(),
            );
            let tangent = Vec2::new(-end.sin(), end.cos());
            let normal = Vec2::new(-tangent.y, tangent.x);
            let back = tip - tangent * 4.6;
            painter.add(egui::Shape::convex_polygon(
                vec![to(tip), to(back + normal * 2.6), to(back - normal * 2.6)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Scale => {
            rounded(
                Rect::from_min_max(Pos2::new(4.0, 10.0), Pos2::new(14.0, 20.0)),
                1.2,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 4.0), Pos2::new(20.0, 14.0)),
                1.2,
                false,
            );
        }
        Icon::Text => {
            line(p(5.0, 5.0), p(19.0, 5.0));
            line(p(12.0, 5.0), p(12.0, 19.0));
            line(p(8.6, 19.0), p(15.4, 19.0));
        }
        Icon::Hand => {
            poly(&[
                p(7.4, 20.2),
                p(5.0, 16.4),
                p(4.8, 14.2),
                p(6.2, 13.6),
                p(6.2, 4.8),
                p(8.2, 4.8),
                p(8.2, 11.4),
                p(8.2, 3.2),
                p(10.2, 3.2),
                p(10.2, 11.4),
                p(10.2, 4.0),
                p(12.2, 4.0),
                p(12.2, 11.4),
                p(12.2, 6.4),
                p(14.2, 6.4),
                p(14.2, 13.4),
                p(15.4, 16.2),
                p(14.4, 18.6),
                p(12.6, 20.2),
                p(7.4, 20.2),
            ]);
        }
        Icon::Zoom => {
            circle(p(10.6, 10.6), 6.2, false);
            line(p(15.2, 15.2), p(20.4, 20.4));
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
            circle(p(7.2, 12.0), 3.2, false);
            line(p(10.4, 12.0), p(20.0, 12.0));
            line(p(16.2, 12.0), p(16.2, 16.4));
            line(p(19.2, 12.0), p(19.2, 15.2));
            circle(p(7.2, 12.0), 1.1, true);
        }
        Icon::Kerning => {
            line(p(5.4, 4.8), p(5.4, 19.2));
            line(p(18.6, 4.8), p(18.6, 19.2));
            poly(&[p(9.0, 8.4), p(11.4, 12.0), p(9.0, 15.6)]);
            poly(&[p(15.0, 8.4), p(12.6, 12.0), p(15.0, 15.6)]);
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
            for y in [6.0, 12.0, 18.0] {
                line(p(4.0, y), p(20.0, y));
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
                p(3.4, 7.4),
                p(9.6, 7.4),
                p(11.6, 9.6),
                p(20.6, 9.6),
                p(20.6, 18.4),
                p(3.4, 18.4),
                p(3.4, 7.4),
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
            poly(&[
                p(3.0, 12.0),
                p(7.2, 6.6),
                p(16.8, 6.6),
                p(21.0, 12.0),
                p(16.8, 17.4),
                p(7.2, 17.4),
                p(3.0, 12.0),
            ]);
            circle(p(12.0, 12.0), 2.8, false);
        }
        Icon::Lock => {
            rounded(
                Rect::from_min_max(Pos2::new(5.6, 10.6), Pos2::new(18.4, 20.0)),
                2.0,
                false,
            );
            poly(&[
                p(8.4, 10.4),
                p(8.4, 8.0),
                p(12.0, 5.2),
                p(15.6, 8.0),
                p(15.6, 10.4),
            ]);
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
            rounded(
                Rect::from_min_max(Pos2::new(3.4, 8.0), Pos2::new(13.4, 18.0)),
                1.5,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 5.0), Pos2::new(20.0, 15.0)),
                1.5,
                false,
            );
            circle(p(11.7, 11.5), 2.3, true);
        }
        Icon::BooleanSubtract => {
            rounded(
                Rect::from_min_max(Pos2::new(3.4, 8.0), Pos2::new(13.4, 18.0)),
                1.5,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 5.0), Pos2::new(20.0, 15.0)),
                1.5,
                false,
            );
            line(p(7.8, 11.5), p(15.6, 11.5));
        }
        Icon::BooleanIntersect => {
            rounded(
                Rect::from_min_max(Pos2::new(3.4, 8.0), Pos2::new(13.4, 18.0)),
                1.5,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 5.0), Pos2::new(20.0, 15.0)),
                1.5,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(9.4, 9.4), Pos2::new(14.0, 14.0)),
                0.6,
                true,
            );
        }
        Icon::BooleanExclude => {
            rounded(
                Rect::from_min_max(Pos2::new(3.4, 8.0), Pos2::new(13.4, 18.0)),
                1.5,
                false,
            );
            rounded(
                Rect::from_min_max(Pos2::new(10.0, 5.0), Pos2::new(20.0, 15.0)),
                1.5,
                false,
            );
            line(p(8.8, 9.0), p(14.6, 14.8));
            line(p(14.6, 9.0), p(8.8, 14.8));
        }
        Icon::RemoveOverlap => {
            // Two overlapping outlines with a cleanup sparkle: one clean shape.
            circle(p(9.2, 13.0), 5.2, false);
            circle(p(14.8, 11.0), 5.2, false);
            line(p(19.0, 3.2), p(19.0, 7.6));
            line(p(16.8, 5.4), p(21.2, 5.4));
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
                Rect::from_min_max(Pos2::new(3.4, 4.6), Pos2::new(17.0, 18.2)),
                2.2,
                false,
            );
            circle(p(16.2, 15.4), 4.2, true);
        }
        Icon::Dot => circle(p(12.0, 12.0), 2.4, true),
        Icon::Align => {
            line(p(12.0, 3.4), p(12.0, 20.6));
            line(p(6.4, 8.0), p(17.6, 8.0));
            line(p(8.2, 16.0), p(15.8, 16.0));
        }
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
            circle(p(12.0, 5.0), 2.2, false);
            circle(p(12.0, 19.0), 2.2, false);
            line(p(12.0, 7.4), p(12.0, 16.6));
            line(p(8.4, 12.0), p(15.6, 12.0));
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
            circle(p(12.0, 12.0), 3.2, false);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::TAU / 8.0;
                let inner = 6.0;
                let outer = 8.6;
                line(
                    p(12.0 + inner * angle.cos(), 12.0 + inner * angle.sin()),
                    p(12.0 + outer * angle.cos(), 12.0 + outer * angle.sin()),
                );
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
        assert_eq!(Icon::ALL.len(), 56);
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
    let bg = if active {
        crate::theme::ink::accent()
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
        icon.on_accent()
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
