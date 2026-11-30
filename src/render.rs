//! Converts font outlines into egui shapes.
//!
//! Paths are flattened into polygons, counters are detected by nesting depth and
//! painted in the surrounding colour so that letters such as `o` show real
//! holes. Components are expanded recursively.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke};

use crate::model::{Affine, Font, Layer, RPath, Rune, Shape as FontShape, P};

/// Maps font units (y up) to screen pixels (y down).
#[derive(Clone, Copy, Debug)]
pub struct ViewTransform {
    pub origin: Pos2,
    pub scale: f32,
}

impl ViewTransform {
    pub fn new(origin: Pos2, scale: f32) -> Self {
        Self { origin, scale }
    }

    pub fn to_screen(&self, p: P) -> Pos2 {
        Pos2::new(
            self.origin.x + p.x as f32 * self.scale,
            self.origin.y - p.y as f32 * self.scale,
        )
    }

    pub fn to_font(&self, p: Pos2) -> P {
        P::new(
            ((p.x - self.origin.x) / self.scale) as f64,
            ((self.origin.y - p.y) / self.scale) as f64,
        )
    }

    pub fn font_len(&self, len: f32) -> f32 {
        len / self.scale
    }
}

#[derive(Clone, Debug)]
pub struct Contour {
    /// Flattened points in font units.
    pub points: Vec<P>,
    pub closed: bool,
    /// Nesting depth: even = filled, odd = counter.
    pub depth: usize,
    /// Index into `Layer::shapes`.
    pub shape: usize,
    /// Index into `RPath::nodes` of the node that starts this contour.
    pub path_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContourKind {
    Fill,
    Counter,
    Open,
}

impl Contour {
    pub fn kind(&self) -> ContourKind {
        if !self.closed {
            ContourKind::Open
        } else if self.depth % 2 == 0 {
            ContourKind::Fill
        } else {
            ContourKind::Counter
        }
    }

    pub fn bbox(&self) -> (P, P) {
        let mut min = self.points[0];
        let mut max = self.points[0];
        for p in &self.points {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        (min, max)
    }
}

fn flatten(path: &RPath, upem: f64) -> Vec<P> {
    let mut points = Vec::new();
    if path.nodes.is_empty() {
        return points;
    }
    if path.nodes.len() == 1 {
        points.push(path.nodes[0].pos);
        return points;
    }
    points.push(path.nodes[0].pos);
    let steps_base = (upem / 55.0).clamp(6.0, 30.0);
    for (a, b) in path.segments() {
        let [p0, p1, p2, p3] = path.segment_points(a, b);
        let length = p0.dist(p1) + p1.dist(p2) + p2.dist(p3);
        let steps = ((length / upem * steps_base).ceil() as usize).clamp(4, 48);
        for i in 1..=steps {
            points.push(path.point_at(a, b, i as f64 / steps as f64));
        }
    }
    points
}

fn point_in_polygon(pt: P, poly: &[P]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        if (pi.y > pt.y) != (pj.y > pt.y) {
            let t = (pt.y - pi.y) / (pj.y - pi.y);
            let x = pi.x + t * (pj.x - pi.x);
            if pt.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Flattens all shapes of a layer including components.
pub fn layer_contours(font: &Font, layer: &Layer, master: usize) -> Vec<Contour> {
    let mut out = Vec::new();
    collect_contours(font, layer, master, Affine::IDENTITY, 0, &mut out);
    // Nesting depth against every other closed contour.
    let closed_indices: Vec<usize> = out
        .iter()
        .enumerate()
        .filter(|(_, c)| c.closed)
        .map(|(i, _)| i)
        .collect();
    let polygons: Vec<Vec<P>> = closed_indices
        .iter()
        .map(|&i| out[i].points.clone())
        .collect();
    let bounds: Vec<(P, P)> = polygons.iter().map(|poly| bbox_of(poly)).collect();
    for (k, &index) in closed_indices.iter().enumerate() {
        let points = &out[index].points;
        if points.len() < 3 {
            continue;
        }
        let (amin, amax) = bounds[k];
        let probe = points[0];
        let mut depth = 0;
        for (j, polygon) in polygons.iter().enumerate() {
            if j == k || polygon.len() < 3 {
                continue;
            }
            let (bmin, bmax) = bounds[j];
            // The candidate must enclose this contour, not merely overlap it.
            let encloses = bmin.x <= amin.x - 0.01
                && bmin.y <= amin.y - 0.01
                && bmax.x >= amax.x + 0.01
                && bmax.y >= amax.y + 0.01;
            if encloses && point_in_polygon(probe, polygon) {
                depth += 1;
            }
        }
        out[index].depth = depth;
    }

    out
}

fn bbox_of(points: &[P]) -> (P, P) {
    let mut min = points[0];
    let mut max = points[0];
    for p in points {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    }
    (min, max)
}

fn collect_contours(
    font: &Font,
    layer: &Layer,
    master: usize,
    transform: Affine,
    depth: usize,
    out: &mut Vec<Contour>,
) {
    if depth > 6 {
        return;
    }
    for (shape_index, shape) in layer.shapes.iter().enumerate() {
        match shape {
            FontShape::Path { path } => {
                let mut path = path.clone();
                if !transform.is_identity() {
                    path.transform(transform);
                }
                let points = flatten(&path, font.units_per_em);
                if points.len() >= 2 {
                    out.push(Contour {
                        points,
                        closed: path.closed,
                        depth: 0,
                        shape: shape_index,
                        path_index: 0,
                    });
                }
            }
            FontShape::Component { component } => {
                let Some(base) = font.rune_by_name(&component.base) else {
                    continue;
                };
                let Some(base_layer) = base.master_layer(master) else {
                    continue;
                };
                collect_contours(
                    font,
                    base_layer,
                    master,
                    transform.mul(component.transform),
                    depth + 1,
                    out,
                );
            }
        }
    }
}

/// Paints a layer's outlines using a non-zero winding scanline fill so that
/// concave shapes, overlaps and counters all render correctly.
pub fn draw_outlines(
    painter: &Painter,
    view: &ViewTransform,
    contours: &[Contour],
    fill: Color32,
    stroke: Option<Stroke>,
) {
    let polygons: Vec<Vec<Pos2>> = contours
        .iter()
        .filter(|c| c.closed && c.points.len() >= 3)
        .map(|c| c.points.iter().map(|p| view.to_screen(*p)).collect())
        .collect();
    fill_nonzero(painter, &polygons, fill);

    if let Some(stroke) = stroke {
        for contour in contours {
            if !contour.closed {
                let pts: Vec<Pos2> = contour.points.iter().map(|p| view.to_screen(*p)).collect();
                if pts.len() >= 2 {
                    painter.add(Shape::line(pts, stroke));
                }
                continue;
            }
            let mut pts: Vec<Pos2> = contour.points.iter().map(|p| view.to_screen(*p)).collect();
            if let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied()) {
                if first.distance(last) > 0.35 {
                    pts.push(first);
                }
            }
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, stroke));
            }
        }
    }
}

/// Scanline fill of closed polygons using the non-zero winding rule.
///
/// Each horizontal band is split at every vertex y, crossings of all edges are
/// sorted by x and filled by winding state. The result is a list of convex
/// quads, which epaint tessellates reliably, and it handles concave outlines
/// and overlapping shapes without relying on triangulation.
fn fill_nonzero(painter: &Painter, polygons: &[Vec<Pos2>], color: Color32) {
    if polygons.is_empty() {
        return;
    }
    let mut ys: Vec<f32> = Vec::new();
    for polygon in polygons {
        for p in polygon {
            ys.push(p.y);
        }
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.25);
    if ys.len() < 2 {
        return;
    }

    struct Crossing {
        x: f32,
        direction: i32,
        edge: (Pos2, Pos2),
    }

    let mut mesh = egui::epaint::Mesh::default();
    for band in ys.windows(2) {
        let (y0, y1) = (band[0], band[1]);
        if y1 - y0 < 0.2 {
            continue;
        }
        let mid = (y0 + y1) * 0.5;
        let mut crossings: Vec<Crossing> = Vec::new();
        for polygon in polygons {
            let n = polygon.len();
            for i in 0..n {
                let a = polygon[i];
                let b = polygon[(i + 1) % n];
                if (a.y <= mid) == (b.y <= mid) {
                    continue;
                }
                let t = (mid - a.y) / (b.y - a.y);
                let x = a.x + t * (b.x - a.x);
                crossings.push(Crossing {
                    x,
                    direction: if b.y > a.y { 1 } else { -1 },
                    edge: (a, b),
                });
            }
        }
        if crossings.len() < 2 {
            continue;
        }
        crossings.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));

        let x_at = |edge: (Pos2, Pos2), y: f32| -> f32 {
            let (a, b) = edge;
            if (b.y - a.y).abs() < 1e-6 {
                a.x
            } else {
                a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)
            }
        };

        let mut winding = 0i32;
        let mut start: Option<(f32, f32, f32)> = None;
        for crossing in &crossings {
            let before = winding;
            winding += crossing.direction;
            if before == 0 && winding != 0 {
                let left = (x_at(crossing.edge, y0), x_at(crossing.edge, y1));
                start = Some((crossing.x, left.0, left.1));
            } else if before != 0 && winding == 0 {
                if let Some((_, left0, left1)) = start.take() {
                    let right0 = x_at(crossing.edge, y0);
                    let right1 = x_at(crossing.edge, y1);
                    // Emit a trapezoid as two triangles in one mesh: triangles
                    // share vertices, so no anti-aliased seams appear between
                    // scanlines.
                    let base = mesh.vertices.len() as u32;
                    for pos in [
                        Pos2::new(left0, y0),
                        Pos2::new(right0, y0),
                        Pos2::new(right1, y1),
                        Pos2::new(left1, y1),
                    ] {
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos,
                            uv: egui::epaint::WHITE_UV,
                            color,
                        });
                    }
                    mesh.indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base,
                        base + 2,
                        base + 3,
                    ]);
                }
            }
        }
    }

    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Fills a glyph using its first master layer.
pub fn draw_rune(
    painter: &Painter,
    font: &Font,
    rune: &Rune,
    master: usize,
    view: &ViewTransform,
    fill: Color32,
) {
    if let Some(layer) = rune.master_layer(master) {
        let contours = layer_contours(font, layer, master);
        draw_outlines(painter, view, &contours, fill, None);
    }
}

/// Computes a transform that fits the font's em box (plus overshoot) into `rect`.
pub fn em_transform(font: &Font, master: usize, rect: Rect, padding: f32) -> ViewTransform {
    let m = font.master_at(master);
    let upem = font.units_per_em.max(1.0) as f32;
    let top = (m.ascender as f32).max(upem * 0.75);
    let bottom = (m.descender as f32).min(-upem * 0.2);
    let height = (top - bottom).max(1.0);
    let usable = (rect.height() - padding * 2.0).max(1.0);
    let scale = usable / height;
    let baseline_y = rect.top() + padding + top * scale;
    ViewTransform::new(Pos2::new(rect.left() + padding.max(0.0), baseline_y), scale)
}

/// Fits a specific glyph tightly (used by the start window tiles).
pub fn glyph_bounds(rune: &Rune, master: usize) -> Option<(P, P)> {
    rune.master_layer(master)?.bbox()
}

/// Draws a line of text with kerning, scaled to fit `rect` horizontally.
pub fn draw_text_line(
    painter: &Painter,
    font: &Font,
    text: &str,
    master: usize,
    rect: Rect,
    color: Color32,
    padding: f32,
) {
    let mut glyphs = Vec::new();
    let mut pen = 0.0f64;
    let mut prev: Option<&Rune> = None;
    for ch in text.chars() {
        let Some(rune) = font.rune_by_unicode(ch as u32) else {
            pen += font.units_per_em * 0.28;
            prev = None;
            continue;
        };
        if let Some(previous) = prev {
            pen += font.kerning_value(&previous.name, &rune.name);
        }
        glyphs.push((rune, pen));
        pen += rune.base_width(master);
        prev = Some(rune);
    }
    if glyphs.is_empty() {
        return;
    }
    let width = pen.max(1.0);
    let m = font.master_at(master);
    let height = (m.ascender - m.descender).max(1.0);
    let scale_x = (rect.width() - padding * 2.0) as f64 / width;
    let scale_y = (rect.height() - padding * 2.0) as f64 / height;
    let scale = scale_x.min(scale_y) as f32;
    let used_width = width as f32 * scale;
    let origin_x = rect.center().x - used_width * 0.5;
    let baseline = rect.center().y + (m.ascender + m.descender) as f32 * 0.5 * scale;
    for (rune, x) in glyphs {
        let view = ViewTransform::new(Pos2::new(origin_x + x as f32 * scale, baseline), scale);
        draw_rune(painter, font, rune, master, &view, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Font, Layer, Node, Rune};

    fn font_with_ring() -> (Font, Rune) {
        let mut font = Font::new("Test");
        let mut rune = Rune::new(font.take_id(), "o", Some(111));
        let mut layer = Layer::new_master(2, "Regular", 0, 500.0);
        let mut inner = RPath::ellipse(250.0, 250.0, 120.0, 120.0);
        inner.reverse();
        layer.shapes.push(FontShape::Path {
            path: RPath::ellipse(250.0, 250.0, 200.0, 200.0),
        });
        layer.shapes.push(FontShape::Path { path: inner });
        rune.layers.push(layer);
        let stored = rune.clone();
        font.runes.push(rune);
        (font, stored)
    }

    #[test]
    fn ring_has_counter() {
        let (font, _rune) = font_with_ring();
        let contours = layer_contours(&font, &font.runes[0].layers[0], 0);
        assert_eq!(contours.len(), 2);
        let fills = contours
            .iter()
            .filter(|c| c.kind() == ContourKind::Fill)
            .count();
        let counters = contours
            .iter()
            .filter(|c| c.kind() == ContourKind::Counter)
            .count();
        assert_eq!(fills, 1);
        assert_eq!(counters, 1);
    }

    #[test]
    fn component_expands() {
        let (mut font, _) = font_with_ring();
        let base_shapes = font.runes[0].layers[0].shapes.clone();
        let id = font.take_id();
        let layer_id = font.take_id();
        let mut composite = Rune::new(id, "ocomb", None);
        let mut layer = Layer::new_master(layer_id, "Regular", 0, 500.0);
        layer.shapes.push(FontShape::Component {
            component: crate::model::Component {
                base: "o".to_string(),
                transform: Affine::translate(100.0, 0.0),
            },
        });
        composite.layers.push(layer);
        font.runes.push(composite);
        let contours = layer_contours(&font, &font.runes[1].layers[0], 0);
        assert_eq!(contours.len(), base_shapes.len());
        let (min, _) = contours[0].bbox();
        assert!((min.x - 150.0).abs() < 1.0);
    }

    #[test]
    fn transform_maps_correctly() {
        let view = ViewTransform::new(Pos2::new(100.0, 500.0), 0.5);
        let screen = view.to_screen(P::new(200.0, 400.0));
        assert_eq!(screen, Pos2::new(200.0, 300.0));
        let back = view.to_font(screen);
        assert!((back.x - 200.0).abs() < 1e-4 && (back.y - 400.0).abs() < 1e-4);
    }

    #[test]
    fn flatten_closed_path_repeats_start() {
        let path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(100.0, 0.0),
                Node::corner(100.0, 100.0),
            ],
            true,
        );
        let points = flatten(&path, 1000.0);
        assert!(points.len() >= 4);
        let first = points[0];
        let last = *points.last().unwrap();
        assert!(first.dist(last) < 1e-6);
    }
}
