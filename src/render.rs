//! Converts font outlines into egui shapes.
//!
//! Paths are flattened into polygons, counters are detected by nesting depth and
//! painted in the surrounding colour so that letters such as `o` show real
//! holes. Components are expanded by `crate::outline`.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke};

use crate::model::{Font, Layer, RPath, Rune, P};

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

    /// How far, in font units, a flattened outline may stray from the curve
    /// before it looks angular in this view.
    pub fn flatten_tolerance(&self) -> f64 {
        SCREEN_TOLERANCE / f64::from(self.scale.abs().max(1e-6))
    }

    /// The part of the font plane that `rect` shows, with a few pixels to
    /// spare for strokes.
    pub fn font_area(&self, rect: Rect) -> (P, P) {
        let rect = rect.expand(4.0);
        let (a, b) = (
            self.to_font(rect.left_top()),
            self.to_font(rect.right_bottom()),
        );
        (
            P::new(a.x.min(b.x), a.y.min(b.y)),
            P::new(a.x.max(b.x), a.y.max(b.y)),
        )
    }
}

/// How far a drawn outline may stray from the true curve, in screen pixels.
pub const SCREEN_TOLERANCE: f64 = 0.2;

/// Most straight pieces for one curve, however far the view zooms in.
const MAX_CURVE_STEPS: usize = 256;

#[derive(Clone, Debug)]
pub struct Contour {
    /// Flattened points in font units.
    pub points: Vec<P>,
    pub closed: bool,
    /// Nesting depth: even = filled, odd = counter.
    pub depth: usize,
    /// Index into `Layer::shapes`.
    pub shape: usize,
    /// The contour came out of the component at `shape`.
    pub from_component: bool,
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

/// Flattens a path into a polyline in font units.
pub fn flatten_path(path: &RPath, upem: f64) -> Vec<P> {
    flatten(path, upem)
}

/// Straight pieces that keep a cubic within `tolerance` of the true curve.
///
/// Cut at `n` equal parameter steps, a cubic strays at most |B''| / (8 n²)
/// from its chords, and |B''| never exceeds six times the larger second
/// difference of the control points.
fn curve_steps([p0, p1, p2, p3]: [P; 4], tolerance: f64) -> usize {
    let bend = p0
        .sub(p1.mul(2.0))
        .add(p2)
        .len()
        .max(p1.sub(p2.mul(2.0)).add(p3).len());
    let steps = (0.75 * bend / tolerance.max(1e-9)).sqrt().ceil();
    if steps.is_finite() {
        (steps as usize).clamp(1, MAX_CURVE_STEPS)
    } else {
        MAX_CURVE_STEPS
    }
}

fn cubic_at([p0, p1, p2, p3]: [P; 4], t: f64) -> P {
    let mt = 1.0 - t;
    p0.mul(mt * mt * mt)
        .add(p1.mul(3.0 * mt * mt * t))
        .add(p2.mul(3.0 * mt * t * t))
        .add(p3.mul(t * t * t))
}

/// Flattens a path so the polyline stays within `tolerance` font units of the
/// curve. A curve whose control points all lie outside `area` becomes its
/// chord: chord and curve both stay inside the control hull, so nothing
/// within `area` changes.
pub fn flatten_within(path: &RPath, tolerance: f64, area: Option<(P, P)>) -> Vec<P> {
    let Some(first) = path.nodes.first() else {
        return Vec::new();
    };
    let mut points = vec![first.pos];
    for (a, b) in path.segments() {
        let controls = path.segment_points(a, b);
        let hidden = area.is_some_and(|(min, max)| {
            controls.iter().all(|p| p.x < min.x)
                || controls.iter().all(|p| p.x > max.x)
                || controls.iter().all(|p| p.y < min.y)
                || controls.iter().all(|p| p.y > max.y)
        });
        let steps = if hidden || path.is_line_segment(a, b) {
            1
        } else {
            curve_steps(controls, tolerance)
        };
        points.extend((1..=steps).map(|i| cubic_at(controls, i as f64 / steps as f64)));
    }
    points
}

/// Flattens a path just finely enough to look smooth where `clip` shows it.
pub fn flatten_for_view(path: &RPath, view: &ViewTransform, clip: Rect) -> Vec<P> {
    flatten_within(path, view.flatten_tolerance(), Some(view.font_area(clip)))
}

pub fn point_in_polygon(pt: P, poly: &[P]) -> bool {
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

/// Flattens every shape of a layer, components included, without nesting.
fn flat_contours(
    font: &Font,
    layer: &Layer,
    master: usize,
    flatten: impl Fn(&RPath) -> Vec<P>,
) -> Vec<Contour> {
    font.placed_paths(layer, master)
        .into_iter()
        .filter_map(|placed| {
            let points = flatten(&placed.path);
            (points.len() >= 2).then(|| Contour {
                points,
                closed: placed.path.closed,
                depth: 0,
                shape: placed.shape,
                from_component: placed.from_component,
            })
        })
        .collect()
}

/// A layer's contours for painting in `view`: smooth at any zoom where `clip`
/// shows them. Painting uses the winding rule, so the nesting depth is left
/// at zero.
pub fn view_contours(
    font: &Font,
    layer: &Layer,
    master: usize,
    view: &ViewTransform,
    clip: Rect,
) -> Vec<Contour> {
    flat_contours(font, layer, master, |path| {
        flatten_for_view(path, view, clip)
    })
}

/// Flattens all shapes of a layer including components.
pub fn layer_contours(font: &Font, layer: &Layer, master: usize) -> Vec<Contour> {
    let mut out = flat_contours(font, layer, master, |path| flatten(path, font.units_per_em));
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
            // A contour whose edges cross the other one overlaps it, like a
            // crossbar laid over the stems; only a contour wholly inside is
            // a counter.
            if encloses && point_in_polygon(probe, polygon) && !outlines_cross(points, polygon) {
                depth += 1;
            }
        }
        out[index].depth = depth;
    }

    out
}

/// Whether an edge of one closed polygon properly crosses an edge of the
/// other. Edges that only touch do not count.
fn outlines_cross(a: &[P], b: &[P]) -> bool {
    let turn = |o: P, p: P, q: P| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    fn edges(points: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
        let count = points.len();
        (0..count).map(move |i| (points[i], points[(i + 1) % count]))
    }
    let b_edges: Vec<(P, P)> = edges(b).collect();
    edges(a).any(|(p1, p2)| {
        b_edges.iter().any(|&(q1, q2)| {
            let separate = p1.x.max(p2.x) < q1.x.min(q2.x)
                || q1.x.max(q2.x) < p1.x.min(p2.x)
                || p1.y.max(p2.y) < q1.y.min(q2.y)
                || q1.y.max(q2.y) < p1.y.min(p2.y);
            !separate
                && turn(p1, p2, q1) * turn(p1, p2, q2) < -1e-9
                && turn(q1, q2, p1) * turn(q1, q2, p2) < -1e-9
        })
    })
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
    fill_masked(painter, polygons, &[], color);
}

/// A horizontal run between a left and a right edge at a given y band.
#[derive(Clone, Copy, Debug)]
struct Span {
    left: (Pos2, Pos2),
    right: (Pos2, Pos2),
}

fn edge_x(edge: (Pos2, Pos2), y: f32) -> f32 {
    let (a, b) = edge;
    if (b.y - a.y).abs() < 1e-6 {
        a.x
    } else {
        a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)
    }
}

/// Winding-rule spans for one horizontal band.
fn spans(polygons: &[Vec<Pos2>], y0: f32, y1: f32) -> Vec<Span> {
    let mid = (y0 + y1) * 0.5;
    struct Crossing {
        x: f32,
        direction: i32,
        edge: (Pos2, Pos2),
    }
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
        return Vec::new();
    }
    crossings.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));

    let mut out = Vec::new();
    let mut winding = 0i32;
    let mut start: Option<(Pos2, Pos2)> = None;
    for crossing in &crossings {
        let before = winding;
        winding += crossing.direction;
        if before == 0 && winding != 0 {
            start = Some(crossing.edge);
        } else if before != 0 && winding == 0 {
            if let Some(left) = start.take() {
                out.push(Span {
                    left,
                    right: crossing.edge,
                });
            }
        }
    }
    out
}

/// Intersects every fill span with every clip span. Only boundaries that are
/// actually kept are reused, so the emitted trapezoids stay exact.
fn clip_spans(mut spans: Vec<Span>, clip: &[Span], y0: f32, y1: f32) -> Vec<Span> {
    if spans.is_empty() || clip.is_empty() {
        return Vec::new();
    }
    let mid = (y0 + y1) * 0.5;
    let mut out = Vec::new();
    for span in spans.drain(..) {
        let sl = edge_x(span.left, mid);
        let sr = edge_x(span.right, mid);
        for c in clip {
            let cl = edge_x(c.left, mid);
            let cr = edge_x(c.right, mid);
            let left = sl.max(cl);
            let right = sr.min(cr);
            if right - left <= 0.01 {
                continue;
            }
            let left_edge = if sl >= cl { span.left } else { c.left };
            let right_edge = if sr <= cr { span.right } else { c.right };
            out.push(Span {
                left: left_edge,
                right: right_edge,
            });
        }
    }
    out
}

/// Paints closed polygons, optionally clipped by any number of mask shapes.
/// Multiple masks intersect, and an empty mask hides everything.
/// Heights inside the band `y0..y1` where two edges cross. Bands are split at
/// every vertex, so each edge that touches the band spans all of it and is a
/// straight line there; two such edges cross if their order differs at the
/// top and the bottom of the band.
fn edge_crossings(polygons: &[&Vec<Pos2>], y0: f32, y1: f32, out: &mut Vec<f32>) {
    if y1 - y0 < 0.5 {
        return;
    }
    let mid = (y0 + y1) * 0.5;
    let mut active: Vec<(f32, f32)> = Vec::new();
    for polygon in polygons {
        let n = polygon.len();
        for i in 0..n {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            if (a.y <= mid) != (b.y <= mid) {
                active.push((edge_x((a, b), y0), edge_x((a, b), y1)));
            }
        }
    }
    for (i, &(a0, a1)) in active.iter().enumerate() {
        for &(b0, b1) in &active[i + 1..] {
            let (d0, d1) = (a0 - b0, a1 - b1);
            if (d0 > 0.05 && d1 < -0.05) || (d0 < -0.05 && d1 > 0.05) {
                out.push(y0 + (y1 - y0) * d0 / (d0 - d1));
            }
        }
    }
}

fn fill_masked(
    painter: &Painter,
    polygons: &[Vec<Pos2>],
    masks: &[Vec<Vec<Pos2>>],
    color: Color32,
) {
    if polygons.is_empty() {
        return;
    }
    let mut ys: Vec<f32> = Vec::new();
    for polygon in polygons {
        for p in polygon {
            ys.push(p.y);
        }
    }
    for mask in masks {
        for polygon in mask {
            for p in polygon {
                ys.push(p.y);
            }
        }
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.25);
    if ys.len() < 2 {
        return;
    }
    // Edges that cross inside a band (the two strokes of an X) swap their
    // order, so a single trapezoid per span would be wrong: split there too.
    let all: Vec<&Vec<Pos2>> = polygons.iter().chain(masks.iter().flatten()).collect();
    let mut crossings = Vec::new();
    for band in ys.windows(2) {
        edge_crossings(&all, band[0], band[1], &mut crossings);
    }
    if !crossings.is_empty() {
        ys.extend(crossings);
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.25);
    }

    let mut mesh = egui::epaint::Mesh::default();
    for band in ys.windows(2) {
        let (y0, y1) = (band[0], band[1]);
        if y1 - y0 < 0.2 {
            continue;
        }
        let mut band_spans = spans(polygons, y0, y1);
        for mask in masks {
            if band_spans.is_empty() {
                break;
            }
            let clip = spans(mask, y0, y1);
            band_spans = clip_spans(band_spans, &clip, y0, y1);
        }
        for span in band_spans {
            let left0 = edge_x(span.left, y0);
            let left1 = edge_x(span.left, y1);
            let right0 = edge_x(span.right, y0);
            let right1 = edge_x(span.right, y1);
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
            mesh.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Outlines of a layer in screen space, ready to be used as a mask.
pub fn screen_polygons(view: &ViewTransform, contours: &[Contour]) -> Vec<Vec<Pos2>> {
    contours
        .iter()
        .filter(|c| c.closed && c.points.len() >= 3)
        .map(|c| c.points.iter().map(|p| view.to_screen(*p)).collect())
        .collect()
}

/// Paints a layer's outlines clipped by the given mask shapes.
pub fn draw_outlines_masked(
    painter: &Painter,
    view: &ViewTransform,
    contours: &[Contour],
    masks: &[Vec<Vec<Pos2>>],
    fill: Color32,
    stroke: Option<Stroke>,
) {
    let polygons = screen_polygons(view, contours);
    fill_masked(painter, &polygons, masks, fill);

    if masks.is_empty() {
        if let Some(stroke) = stroke {
            for contour in contours {
                if !contour.closed {
                    let pts: Vec<Pos2> =
                        contour.points.iter().map(|p| view.to_screen(*p)).collect();
                    if pts.len() >= 2 {
                        painter.add(Shape::line(pts, stroke));
                    }
                    continue;
                }
                let mut pts: Vec<Pos2> =
                    contour.points.iter().map(|p| view.to_screen(*p)).collect();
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
}

pub use crate::outline::layer_stack;

/// Fills a glyph with all visible layers of its master, applying masks.
pub fn draw_rune(
    painter: &Painter,
    font: &Font,
    rune: &Rune,
    master: usize,
    view: &ViewTransform,
    fill: Color32,
) {
    let stack = layer_stack(rune, master);
    for (index, layer) in stack.iter().enumerate() {
        if layer.mask {
            continue;
        }
        let contours = view_contours(font, layer, master, view, painter.clip_rect());
        let masks: Vec<Vec<Vec<Pos2>>> = stack[index + 1..]
            .iter()
            .filter(|l| l.mask)
            .map(|mask| {
                let mask_contours = view_contours(font, mask, master, view, painter.clip_rect());
                screen_polygons(view, &mask_contours)
            })
            .collect();
        let fill = layer
            .fill_rgb()
            .map(|[red, green, blue]| {
                // The caller's opacity still applies, as in ghosted previews.
                Color32::from_rgb(red, green, blue).gamma_multiply(fill.a() as f32 / 255.0)
            })
            .unwrap_or(fill);
        draw_outlines_masked(painter, view, &contours, &masks, fill, None);
    }
}

/// Fills only the master layer. Runes Lite uses this so backup, colour and
/// masked layers stay in the document but are not part of the drawing surface.
pub fn draw_rune_master(
    painter: &Painter,
    font: &Font,
    rune: &Rune,
    master: usize,
    view: &ViewTransform,
    fill: Color32,
) {
    let Some(layer) = rune.master_layer(master) else {
        return;
    };
    let contours = view_contours(font, layer, master, view, painter.clip_rect());
    draw_outlines_masked(painter, view, &contours, &[], fill, None);
}

/// Computes a transform that fits the font's em box (plus overshoot) into `rect`.
pub fn em_transform(font: &Font, master: usize, rect: Rect, padding: f32) -> ViewTransform {
    let (top, bottom) = em_span(font, master);
    let usable = (rect.height() - padding * 2.0).max(1.0);
    let scale = usable / (top - bottom).max(1.0);
    let baseline_y = rect.top() + padding + top * scale;
    ViewTransform::new(Pos2::new(rect.left() + padding.max(0.0), baseline_y), scale)
}

/// Top and bottom of the em box in font units, with room for overshoot.
fn em_span(font: &Font, master: usize) -> (f32, f32) {
    let m = font.master_at(master);
    let upem = font.units_per_em.max(1.0) as f32;
    let top = (m.ascender as f32).max(upem * 0.75);
    let bottom = (m.descender as f32).min(-upem * 0.2);
    (top, bottom)
}

/// Fits one rune into `rect`: the em box sets the size and the baseline,
/// the advance is centred, and a rune wider than the rect shrinks to fit.
/// Runes without a width, such as combining marks, centre their drawing.
pub fn rune_transform(
    font: &Font,
    rune: &Rune,
    master: usize,
    rect: Rect,
    padding: f32,
) -> ViewTransform {
    let (top, bottom) = em_span(font, master);
    let inner = rect.shrink(padding.max(0.0));
    let width = rune.base_width(master);
    let (left, right) = if width > 0.0 {
        (0.0, width)
    } else {
        rune.master_layer(master)
            .and_then(|layer| font.layer_bounds(layer, master))
            .map_or((0.0, 0.0), |(min, max)| (min.x, max.x))
    };
    let span = (right - left) as f32;
    let mut scale = inner.height().max(1.0) / (top - bottom).max(1.0);
    if span * scale > inner.width() {
        scale = inner.width().max(1.0) / span;
    }
    let centre = (left + right) as f32 * 0.5;
    ViewTransform::new(
        Pos2::new(
            inner.center().x - centre * scale,
            inner.center().y + (top + bottom) * 0.5 * scale,
        ),
        scale,
    )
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
    use crate::model::{Affine, Font, Layer, Node, Rune, Shape as FontShape};

    #[test]
    fn crossing_strokes_split_the_band_where_they_meet() {
        // The two strokes of an X: no vertex lies between y 0 and 100, but
        // the strokes swap sides at y 50.
        let rising = vec![
            Pos2::new(0.0, 100.0),
            Pos2::new(20.0, 100.0),
            Pos2::new(100.0, 0.0),
            Pos2::new(80.0, 0.0),
        ];
        let falling = vec![
            Pos2::new(80.0, 100.0),
            Pos2::new(100.0, 100.0),
            Pos2::new(20.0, 0.0),
            Pos2::new(0.0, 0.0),
        ];
        let mut ys = Vec::new();
        edge_crossings(&[&rising, &falling], 0.0, 100.0, &mut ys);
        assert!(
            ys.iter().any(|y| (y - 50.0).abs() < 1.0),
            "crossings at {ys:?}"
        );
        // Each half of the split band is one span covering both strokes'
        // union, so nothing is painted outside the X.
        for (y0, y1) in [(0.0, 50.0), (50.0, 100.0)] {
            for span in spans(&[rising.clone(), falling.clone()], y0, y1) {
                for y in [y0, y1] {
                    assert!(edge_x(span.left, y) <= edge_x(span.right, y) + 0.01);
                }
            }
        }
        // A plain rectangle has no crossings.
        let square = vec![
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        let mut none = Vec::new();
        edge_crossings(&[&square], 0.0, 10.0, &mut none);
        assert!(none.is_empty());
    }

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
    fn a_crossbar_over_a_notch_is_no_counter() {
        // A "U" open at the top with a bar laid across both stems: the bar's
        // first corner lies inside a stem, but the bar overlaps the outline.
        let u = [
            (0.0, 0.0),
            (600.0, 0.0),
            (600.0, 700.0),
            (400.0, 700.0),
            (400.0, 200.0),
            (200.0, 200.0),
            (200.0, 700.0),
            (0.0, 700.0),
        ];
        let bar = [
            (100.0, 400.0),
            (500.0, 400.0),
            (500.0, 500.0),
            (100.0, 500.0),
        ];
        let path = |points: &[(f64, f64)]| FontShape::Path {
            path: RPath::new(
                points.iter().map(|&(x, y)| Node::corner(x, y)).collect(),
                true,
            ),
        };
        let mut font = Font::new("Test");
        let mut rune = Rune::new(font.take_id(), "A", Some(65));
        let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 600.0);
        layer.shapes = vec![path(&u), path(&bar)];
        rune.layers.push(layer);
        font.runes.push(rune);
        let contours = layer_contours(&font, &font.runes[0].layers[0], 0);
        assert!(contours.iter().all(|c| c.kind() == ContourKind::Fill));
        assert!(crate::check::turned_contours(&font, &font.runes[0].layers[0]).is_empty());

        // The same bar inside the bowl, clear of the outline, is a counter.
        font.runes[0].layers[0].shapes[1] = path(&[
            (250.0, 300.0),
            (350.0, 300.0),
            (350.0, 400.0),
            (250.0, 400.0),
        ]);
        font.runes[0].layers[0].shapes[0] =
            path(&[(0.0, 0.0), (600.0, 0.0), (600.0, 700.0), (0.0, 700.0)]);
        let contours = layer_contours(&font, &font.runes[0].layers[0], 0);
        assert_eq!(contours[1].kind(), ContourKind::Counter);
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
                ..crate::model::Component::default()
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
    fn cap_component_is_drawn_rigid_while_plain_keeps_the_affine_scale() {
        let mut font = Font::new("Components");
        let base_id = font.take_id();
        let mut base = Rune::new(base_id, "cap", None);
        let mut base_layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
        base_layer.shapes = vec![FontShape::Path {
            path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
        }];
        base_layer.anchors.push(crate::model::Anchor {
            name: "cap".to_string(),
            pos: P::new(50.0, 50.0),
        });
        base.layers.push(base_layer);
        font.runes.push(base);

        let mut rune = Rune::new(font.take_id(), "test", None);
        let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
        layer.shapes.push(FontShape::Component {
            component: crate::model::Component {
                base: "cap".to_string(),
                transform: Affine::scale(2.0, 1.0),
                semantic: crate::model::ComponentSemantic::Cap,
                anchor: "cap".to_string(),
                ..crate::model::Component::default()
            },
        });
        rune.layers.push(layer.clone());
        font.runes.push(rune);

        let rigid = layer_contours(&font, &font.runes[1].layers[0], 0);
        let (rmin, rmax) = rigid[0].bbox();
        let rigid_w = rmax.x - rmin.x;
        let rigid_h = rmax.y - rmin.y;
        assert!(
            (rigid_w - rigid_h).abs() < 0.01,
            "cap distorted: {rigid_w} x {rigid_h}"
        );

        let mut rune = Rune::new(font.take_id(), "plain", None);
        let mut plain_layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
        plain_layer.shapes = vec![layer.shapes[0].clone()];
        if let FontShape::Component { component } = &mut plain_layer.shapes[0] {
            component.semantic = crate::model::ComponentSemantic::Plain;
        }
        rune.layers.push(plain_layer.clone());
        font.runes.push(rune);
        let plain = layer_contours(&font, &font.runes[2].layers[0], 0);
        let (pmin, pmax) = plain[0].bbox();
        assert!((pmax.x - pmin.x - 200.0).abs() < 0.01);
        assert!((pmax.y - pmin.y - 100.0).abs() < 0.01);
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
        let first = points[0];
        let last = *points.last().unwrap();
        assert!(first.dist(last) < 1e-6);
        // Every point lies on the triangle, and all three corners are hit.
        let corners = [P::new(0.0, 0.0), P::new(100.0, 0.0), P::new(100.0, 100.0)];
        let on_edge = |p: P| {
            (0..3).any(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 3]);
                (p.dist(a) + p.dist(b) - a.dist(b)).abs() < 1e-6
            })
        };
        assert!(points.iter().all(|p| on_edge(*p)), "{points:?}");
        for corner in corners {
            assert!(
                points.iter().any(|p| p.dist(corner) < 1e-6),
                "{corner:?} in {points:?}"
            );
        }
    }

    /// Largest distance from the true curve to the polyline, in font units.
    fn worst_deviation(path: &RPath, points: &[P]) -> f64 {
        let to_polyline = |p: P| {
            points
                .windows(2)
                .map(|pair| {
                    let (a, b) = (pair[0], pair[1]);
                    let ab = b.sub(a);
                    let t = (p.sub(a).x * ab.x + p.sub(a).y * ab.y) / ab.len().powi(2).max(1e-12);
                    p.dist(a.lerp(b, t.clamp(0.0, 1.0)))
                })
                .fold(f64::INFINITY, f64::min)
        };
        path.segments()
            .into_iter()
            .flat_map(|(a, b)| (0..=2000).map(move |i| path.point_at(a, b, i as f64 / 2000.0)))
            .map(to_polyline)
            .fold(0.0, f64::max)
    }

    #[test]
    fn curves_stay_smooth_on_screen_at_every_zoom() {
        // A bowl like the one of an "a", a tight S-bend and a long flat curve.
        let mut bend = RPath::new(
            vec![
                Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(400.0, 0.0)),
                Node::curve(P::new(100.0, 300.0), P::new(-400.0, 0.0), P::ZERO),
            ],
            false,
        );
        bend.nodes.push(Node::curve(
            P::new(700.0, 20.0),
            P::new(-10.0, 300.0),
            P::ZERO,
        ));
        let paths = [RPath::ellipse(250.0, 250.0, 230.0, 260.0), bend];
        for scale in [0.03_f32, 0.08, 0.5, 2.0, 12.0] {
            let view = ViewTransform::new(Pos2::ZERO, scale);
            for path in &paths {
                let points = flatten_within(path, view.flatten_tolerance(), None);
                let pixels = worst_deviation(path, &points) * f64::from(scale);
                assert!(pixels <= SCREEN_TOLERANCE, "{pixels} px at scale {scale}");
            }
        }
        // Small views stay cheap: a grid tile needs only a few points per curve.
        let tile = ViewTransform::new(Pos2::ZERO, 0.06);
        let points = flatten_within(&paths[0], tile.flatten_tolerance(), None);
        assert!(points.len() <= 4 * 12, "{}", points.len());
        // Extreme zoom caps every curve, and curves out of sight are chords.
        let huge = ViewTransform::new(Pos2::ZERO, 1000.0);
        let points = flatten_within(&paths[0], huge.flatten_tolerance(), None);
        assert!(points.len() <= 4 * MAX_CURVE_STEPS + 1);
        let corner = (P::new(400.0, 400.0), P::new(500.0, 500.0));
        let points = flatten_within(&paths[0], huge.flatten_tolerance(), Some(corner));
        assert!(points.len() <= MAX_CURVE_STEPS + 4, "{}", points.len());
    }

    #[test]
    fn mask_intersects_fill_spans() {
        let square = |x0: f32, y0: f32, x1: f32, y1: f32| {
            vec![
                Pos2::new(x0, y0),
                Pos2::new(x1, y0),
                Pos2::new(x1, y1),
                Pos2::new(x0, y1),
            ]
        };
        let fill = vec![square(0.0, 0.0, 100.0, 100.0)];
        let mask = vec![square(25.0, 25.0, 75.0, 75.0)];
        let clipped = clip_spans(
            spans(&fill, 25.0, 75.0),
            &spans(&mask, 25.0, 75.0),
            25.0,
            75.0,
        );
        assert_eq!(clipped.len(), 1);
        assert!((edge_x(clipped[0].left, 50.0) - 25.0).abs() < 0.01);
        assert!((edge_x(clipped[0].right, 50.0) - 75.0).abs() < 0.01);
    }

    #[test]
    fn empty_mask_clips_every_span() {
        let fill = vec![vec![
            Pos2::new(0.0, 0.0),
            Pos2::new(100.0, 0.0),
            Pos2::new(100.0, 100.0),
        ]];
        assert!(clip_spans(spans(&fill, 10.0, 90.0), &[], 10.0, 90.0).is_empty());
    }

    #[test]
    fn layer_stack_orders_layers_and_skips_hidden_ones() {
        let (mut font, _) = font_with_ring();
        let rune = &mut font.runes[0];
        let id = 99;
        let mut extra = Layer::new_master(id, "Mask", 0, 500.0);
        extra.kind = crate::model::LayerKind::Backup;
        extra.mask = true;
        rune.layers.push(extra);
        let mut hidden = Layer::new_master(100, "Hidden", 0, 500.0);
        hidden.kind = crate::model::LayerKind::Backup;
        hidden.visible = false;
        rune.layers.push(hidden);
        let stack = layer_stack(rune, 0);
        assert_eq!(stack.len(), 2);
        assert!(stack[1].mask);
        assert_eq!(stack[1].id, id);
    }

    #[test]
    fn a_rune_sits_in_the_middle_of_its_cell() {
        let (mut font, mut rune) = font_with_ring();
        let cell = Rect::from_min_size(Pos2::new(40.0, 10.0), egui::vec2(100.0, 100.0));
        let view = rune_transform(&font, &rune, 0, cell, 3.0);
        let em = em_transform(&font, 0, cell, 3.0);
        let (left, right) = (
            view.to_screen(P::new(0.0, 0.0)),
            view.to_screen(P::new(500.0, 0.0)),
        );
        assert!(((left.x + right.x) * 0.5 - cell.center().x).abs() < 0.01);
        assert_eq!(
            (view.scale, left.y),
            (em.scale, em.origin.y),
            "the em box sets size and baseline"
        );

        // Too wide for the cell: it shrinks until the advance fits.
        rune.layers[0].width = 3000.0;
        let view = rune_transform(&font, &rune, 0, cell, 3.0);
        let (left, right) = (
            view.to_screen(P::new(0.0, 0.0)),
            view.to_screen(P::new(3000.0, 0.0)),
        );
        assert!(left.x >= cell.left() + 2.99 && right.x <= cell.right() - 2.99);

        // No width: the drawing itself is centred.
        rune.layers[0].width = 0.0;
        font.runes[0] = rune.clone();
        let view = rune_transform(&font, &rune, 0, cell, 3.0);
        let middle = view.to_screen(P::new(250.0, 0.0));
        assert!((middle.x - cell.center().x).abs() < 0.01);
    }
}
