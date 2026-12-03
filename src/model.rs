//! Core document model for Runes.
//!
//! Coordinate system: font units, y pointing **up**, origin on the baseline at
//! the left side bearing. All geometry is stored in `f64` so that large
//! coordinate spaces and interpolation stay precise.

use serde::{Deserialize, Serialize};

use crate::shared::Shared;

pub const FORMAT_VERSION: u32 = 4;
pub const FILE_EXTENSION: &str = "runes";

// ---------------------------------------------------------------------------
// Points & transforms
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn add(self, o: P) -> P {
        P::new(self.x + o.x, self.y + o.y)
    }

    pub fn sub(self, o: P) -> P {
        P::new(self.x - o.x, self.y - o.y)
    }

    pub fn mul(self, k: f64) -> P {
        P::new(self.x * k, self.y * k)
    }

    pub fn dot(self, o: P) -> f64 {
        self.x * o.x + self.y * o.y
    }

    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn dist(self, o: P) -> f64 {
        self.sub(o).len()
    }

    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }

    pub fn lerp(self, o: P, t: f64) -> P {
        P::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    pub fn round_to(self, step: f64) -> P {
        if step <= 0.0 {
            return self;
        }
        P::new(
            (self.x / step).round() * step,
            (self.y / step).round() * step,
        )
    }

    /// Angle of the vector in radians, measured from the positive x axis.
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }

    pub fn rotate(self, radians: f64) -> P {
        let (s, c) = radians.sin_cos();
        P::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }
}

/// 2D affine transform stored row-wise: `x' = a*x + c*y + tx`,
/// `y' = b*x + d*y + ty`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn translate(x: f64, y: f64) -> Self {
        Self {
            tx: x,
            ty: y,
            ..Self::IDENTITY
        }
    }

    pub fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            d: sy,
            ..Self::IDENTITY
        }
    }

    pub fn apply(self, p: P) -> P {
        P::new(
            self.a * p.x + self.c * p.y + self.tx,
            self.b * p.x + self.d * p.y + self.ty,
        )
    }

    /// Applies the linear part only (used for handle vectors).
    pub fn apply_vec(self, p: P) -> P {
        P::new(self.a * p.x + self.c * p.y, self.b * p.x + self.d * p.y)
    }

    pub fn mul(self, o: Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    pub fn is_identity(self) -> bool {
        self == Self::IDENTITY
    }
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub pos: P,
    /// Incoming handle, relative to `pos`.
    pub hin: P,
    /// Outgoing handle, relative to `pos`.
    pub hout: P,
    /// Smooth nodes keep the two handles collinear.
    pub smooth: bool,
}

impl Node {
    pub fn corner(x: f64, y: f64) -> Self {
        Self {
            pos: P::new(x, y),
            hin: P::ZERO,
            hout: P::ZERO,
            smooth: false,
        }
    }

    pub fn curve(pos: P, hin: P, hout: P) -> Self {
        Self {
            pos,
            hin,
            hout,
            smooth: true,
        }
    }

    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        let mut n = self.clone();
        n.pos = P::new(n.pos.x + dx, n.pos.y + dy);
        n
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct RPath {
    pub nodes: Vec<Node>,
    pub closed: bool,
}

impl RPath {
    pub fn new(nodes: Vec<Node>, closed: bool) -> Self {
        Self { nodes, closed }
    }

    pub fn rectangle(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self::new(
            vec![
                Node::corner(x, y),
                Node::corner(x + w, y),
                Node::corner(x + w, y + h),
                Node::corner(x, y + h),
            ],
            true,
        )
    }

    /// A circle approximated with the classic 0.5523 kappa value.
    pub fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Self {
        let k = 0.552_284_749_8;
        let (kx, ky) = (rx * k, ry * k);
        let mut nodes = Vec::with_capacity(4);
        let mut add = |pos: P, hin: P, hout: P| nodes.push(Node::curve(pos, hin, hout));
        add(P::new(cx, cy + ry), P::new(-kx, 0.0), P::new(kx, 0.0));
        add(P::new(cx + rx, cy), P::new(0.0, ky), P::new(0.0, -ky));
        add(P::new(cx, cy - ry), P::new(kx, 0.0), P::new(-kx, 0.0));
        add(P::new(cx - rx, cy), P::new(0.0, -ky), P::new(0.0, ky));
        Self::new(nodes, true)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn segment_count(&self) -> usize {
        if self.nodes.len() < 2 {
            0
        } else if self.closed {
            self.nodes.len()
        } else {
            self.nodes.len() - 1
        }
    }

    /// Returns the (from, to) node indices for every segment.
    pub fn segments(&self) -> Vec<(usize, usize)> {
        let n = self.nodes.len();
        if n < 2 {
            return vec![];
        }
        let line_to = if self.closed { n } else { n - 1 };
        (0..line_to).map(|i| (i, (i + 1) % n)).collect()
    }

    pub fn is_line_segment(&self, from: usize, to: usize) -> bool {
        if from >= self.nodes.len() || to >= self.nodes.len() {
            return true;
        }
        self.nodes[from].hout.is_zero() && self.nodes[to].hin.is_zero()
    }

    /// Cubic control points for a segment (for line segments the controls sit on
    /// the end points, which renders identically).
    pub fn segment_points(&self, from: usize, to: usize) -> [P; 4] {
        let a = &self.nodes[from];
        let b = &self.nodes[to];
        [
            a.pos,
            a.pos.add(if a.hout.is_zero() { P::ZERO } else { a.hout }),
            b.pos.add(if b.hin.is_zero() { P::ZERO } else { b.hin }),
            b.pos,
        ]
    }

    pub fn point_at(&self, from: usize, to: usize, t: f64) -> P {
        let [p0, p1, p2, p3] = self.segment_points(from, to);
        let mt = 1.0 - t;
        p0.mul(mt * mt * mt)
            .add(p1.mul(3.0 * mt * mt * t))
            .add(p2.mul(3.0 * mt * t * t))
            .add(p3.mul(t * t * t))
    }

    /// Exact bounds of the drawn curve. Off-curve handles are construction aids
    /// and never enlarge the box; curve extremes inside a segment do.
    pub fn bbox(&self) -> Option<(P, P)> {
        let first = self.nodes.first()?.pos;
        let mut min = first;
        let mut max = first;
        let mut include = |p: P| {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        };
        for node in &self.nodes {
            include(node.pos);
        }
        for (a, b) in self.segments() {
            if self.is_line_segment(a, b) {
                continue;
            }
            for t in extremum_params(self.segment_points(a, b)) {
                include(self.point_at(a, b, t));
            }
        }
        Some((min, max))
    }

    pub fn translated(&mut self, dx: f64, dy: f64) {
        for n in &mut self.nodes {
            n.pos = n.pos.add(P::new(dx, dy));
        }
    }

    pub fn transform(&mut self, m: Affine) {
        for n in &mut self.nodes {
            n.pos = m.apply(n.pos);
            n.hin = m.apply_vec(n.hin);
            n.hout = m.apply_vec(n.hout);
        }
    }

    /// Reverses contour direction and swaps handles accordingly.
    pub fn reverse(&mut self) {
        self.nodes.reverse();
        for n in &mut self.nodes {
            std::mem::swap(&mut n.hin, &mut n.hout);
        }
    }

    /// Whether the contour encloses an area: three nodes, or two nodes joined
    /// by at least one real curve. Anything less is an invisible remnant.
    pub fn is_fillable(&self) -> bool {
        self.closed
            && (self.nodes.len() >= 3
                || (self.nodes.len() == 2
                    && !(self.is_line_segment(0, 1) && self.is_line_segment(1, 0))))
    }

    /// Whether a contour has enough nodes for a meaningful direction change.
    pub fn can_reverse_direction(&self) -> bool {
        self.is_fillable() || (!self.closed && self.nodes.len() >= 2)
    }

    /// Reverses traversal while keeping the start node of a closed contour, so
    /// the direction arrow stays at the same point and selected nodes remain
    /// recognisable. Open contours simply swap their endpoints.
    pub fn reverse_direction(&mut self) {
        if !self.can_reverse_direction() {
            return;
        }
        self.reverse();
        if self.closed {
            self.nodes.rotate_right(1);
        }
    }

    /// Index of `index` after `reverse_direction`. Closed contours keep node 0
    /// in place; every other node moves to its mirrored slot.
    pub fn direction_reversed_index(&self, index: usize) -> Option<usize> {
        let count = self.nodes.len();
        if index >= count {
            return None;
        }
        if self.closed {
            Some(if index == 0 { 0 } else { count - index })
        } else {
            Some(count - 1 - index)
        }
    }

    /// Joins neighbouring nodes that lie on the same point. The joined node
    /// enters like the first and leaves like the last of them. A segment that
    /// loops back to its own start is a drawing, not a duplicate.
    pub fn merge_coincident_nodes(&mut self, tolerance: f64) -> bool {
        let before = self.nodes.len();
        let mut merged: Vec<Node> = Vec::with_capacity(before);
        for node in self.nodes.drain(..) {
            match merged.last_mut() {
                Some(previous) if joinable(previous, &node, tolerance) => {
                    previous.hout = node.hout;
                    previous.smooth = false;
                }
                _ => merged.push(node),
            }
        }
        self.nodes = merged;
        if self.closed {
            self.merge_closing_node(tolerance);
        }
        self.nodes.len() != before
    }

    /// Joins the last node of a closed path with the first when both lie on the
    /// same point.
    pub fn merge_closing_node(&mut self, tolerance: f64) -> bool {
        if !self.closed || self.nodes.len() < 3 {
            return false;
        }
        let last = self.nodes.len() - 1;
        if !joinable(&self.nodes[last], &self.nodes[0], tolerance) {
            return false;
        }
        let hin = self.nodes[last].hin;
        self.nodes.pop();
        self.nodes[0].hin = hin;
        self.nodes[0].smooth = handles_are_collinear(hin, self.nodes[0].hout);
        true
    }

    /// Rotates a closed contour so the given node becomes its start point.
    /// Open contours keep their endpoints and return `false`.
    pub fn make_first(&mut self, index: usize) -> bool {
        if !self.closed || index == 0 || index >= self.nodes.len() {
            return false;
        }
        self.nodes.rotate_left(index);
        true
    }

    /// Fits smooth Bézier handles onto every selected segment. Both end nodes
    /// of a segment must be selected. Node positions, the open/closed state
    /// and the endpoints of open paths never change; only handles and the
    /// smooth flag are written. Segments that stay geometrically straight are
    /// skipped, so a pure line path is a no-op. Returns the number of segments
    /// whose shape actually changed.
    pub fn fit_curve_segments(&mut self, selected: &[usize]) -> usize {
        let count = self.nodes.len();
        if count < 3 {
            return 0;
        }
        let mut chosen: Vec<usize> = selected.to_vec();
        chosen.sort_unstable();
        chosen.dedup();
        chosen.retain(|index| *index < count);
        if chosen.len() < 2 {
            return 0;
        }

        let original = self.clone();
        let mut touched: Vec<usize> = Vec::new();
        let mut changed = 0;
        for (from, to) in self.segments() {
            if !chosen.contains(&from) || !chosen.contains(&to) {
                continue;
            }
            let chord = original.nodes[to].pos.sub(original.nodes[from].pos);
            let length = chord.len();
            if length < 1e-9 {
                continue;
            }
            let direction = chord.mul(1.0 / length);
            let start = original.fit_tangent(from).unwrap_or(direction);
            let end = original.fit_tangent(to).unwrap_or(direction);
            let out = start.mul(length / 3.0);
            let inn = end.mul(-length / 3.0);
            if !original.segment_curve_changes(from, to, out, inn) {
                continue;
            }
            self.nodes[from].hout = out;
            self.nodes[to].hin = inn;
            touched.push(from);
            touched.push(to);
            changed += 1;
        }

        if changed > 0 {
            touched.sort_unstable();
            touched.dedup();
            for index in touched {
                let node = &mut self.nodes[index];
                let scale = node.hin.len() * node.hout.len();
                let cross = node.hin.x * node.hout.y - node.hin.y * node.hout.x;
                node.smooth =
                    scale > 1e-12 && node.hin.dot(node.hout) < 0.0 && cross.abs() <= scale * 1e-6;
            }
        }
        changed
    }

    /// Unit tangent used for fitting: the direction through the neighbouring
    /// nodes on a closed contour, or the adjacent chord at an open end.
    fn fit_tangent(&self, index: usize) -> Option<P> {
        let count = self.nodes.len();
        if count < 3 || index >= count {
            return None;
        }
        let prev = if self.closed {
            Some((index + count - 1) % count)
        } else {
            index.checked_sub(1)
        };
        let next = if self.closed {
            Some((index + 1) % count)
        } else if index + 1 < count {
            Some(index + 1)
        } else {
            None
        };
        let vector = match (prev, next) {
            (Some(prev), Some(next)) => self.nodes[next].pos.sub(self.nodes[prev].pos),
            (Some(prev), None) => self.nodes[index].pos.sub(self.nodes[prev].pos),
            (None, Some(next)) => self.nodes[next].pos.sub(self.nodes[index].pos),
            (None, None) => P::ZERO,
        };
        let length = vector.len();
        if length < 1e-9 {
            return None;
        }
        Some(P::new(vector.x / length, vector.y / length))
    }

    /// Whether replacing a segment's controls with `out`/`inn` changes its
    /// rendered shape. Distances between the two curves (rather than samples at
    /// equal `t`) keep reparameterised straight segments from counting as a
    /// change, so pure line selections stay out of the undo history.
    fn segment_curve_changes(&self, from: usize, to: usize, out: P, inn: P) -> bool {
        let [p0, _, _, p3] = self.segment_points(from, to);
        let p1 = p0.add(out);
        let p2 = p3.add(inn);
        let old: Vec<P> = (0..=16)
            .map(|step| self.point_at(from, to, step as f64 / 16.0))
            .collect();
        let new: Vec<P> = (0..=16)
            .map(|step| cubic_point([p0, p1, p2, p3], step as f64 / 16.0))
            .collect();
        let tolerance = 1e-4;
        new.iter()
            .any(|point| distance_to_open_polyline(*point, &old) > tolerance)
            || old
                .iter()
                .any(|point| distance_to_open_polyline(*point, &new) > tolerance)
    }

    /// Inserts on-curve nodes at every interior horizontal and vertical
    /// extremum of the cubic segments, splitting the curves without changing
    /// their shape. Segments whose control polygon is shorter than
    /// `min_segment_length` are left alone (Force Extremes passes `0.0`).
    /// Returns the number of inserted nodes.
    pub fn add_extremes(&mut self, min_segment_length: f64) -> usize {
        let segments = self.segments();
        let mut inserted = 0;
        // Work backwards so inserting nodes never shifts the indices of the
        // segments that are still to be processed.
        for (from, to) in segments.into_iter().rev() {
            let [mut p0, mut p1, mut p2, p3] = self.segment_points(from, to);
            if control_polygon_length([p0, p1, p2, p3]) < min_segment_length {
                continue;
            }
            let ts = extremum_params([p0, p1, p2, p3]);
            if ts.is_empty() {
                continue;
            }
            let mut previous_t = 0.0;
            let mut new_nodes: Vec<Node> = Vec::new();
            for t in ts {
                let local = (t - previous_t) / (1.0 - previous_t);
                let a = p0.lerp(p1, local);
                let b = p1.lerp(p2, local);
                let c = p2.lerp(p3, local);
                let d = a.lerp(b, local);
                let e = b.lerp(c, local);
                let point = d.lerp(e, local);
                if let Some(last) = new_nodes.last_mut() {
                    // The previous split's outgoing segment now ends here, so
                    // its control point moves closer to the new node.
                    last.hout = a.sub(last.pos);
                } else {
                    self.nodes[from].hout = a.sub(p0);
                }
                new_nodes.push(Node {
                    pos: point,
                    hin: d.sub(point),
                    hout: e.sub(point),
                    smooth: true,
                });
                p0 = point;
                p1 = e;
                p2 = c;
                previous_t = t;
            }
            self.nodes[to].hin = p2.sub(p3);
            let at = from + 1;
            inserted += new_nodes.len();
            for (offset, node) in new_nodes.into_iter().enumerate() {
                self.nodes.insert(at + offset, node);
            }
        }
        inserted
    }

    pub fn signed_area(&self) -> f64 {
        let mut area = 0.0;
        for (a, b) in self.segments() {
            // Green's theorem for a cubic curve. Straight lines come out exactly.
            let [p0, p1, p2, p3] = self.segment_points(a, b);
            let cross = |a: P, b: P| a.x * b.y - b.x * a.y;
            area += 6.0 * (cross(p0, p1) + cross(p2, p3))
                + 3.0 * (cross(p0, p2) + cross(p1, p2) + cross(p1, p3))
                + cross(p0, p3);
        }
        area / 20.0
    }
}

/// Whether `next` only repeats `previous`: same point, no loop in between.
fn joinable(previous: &Node, next: &Node, tolerance: f64) -> bool {
    previous.pos.dist(next.pos) < tolerance
        && previous.hout.len() < tolerance
        && next.hin.len() < tolerance
}

/// Whether two handles leave a node in opposite directions, so the outline
/// passes through it without a corner.
pub fn handles_are_collinear(hin: P, hout: P) -> bool {
    let (a, b) = (hin.len(), hout.len());
    if a < 1e-6 || b < 1e-6 {
        return false;
    }
    let cross = (hin.x * hout.y - hin.y * hout.x) / (a * b);
    cross.abs() < 0.02 && hin.dot(hout) < 0.0
}

fn control_polygon_length([p0, p1, p2, p3]: [P; 4]) -> f64 {
    p0.dist(p1) + p1.dist(p2) + p2.dist(p3)
}

fn distance_to_open_polyline(point: P, points: &[P]) -> f64 {
    points
        .windows(2)
        .map(|pair| distance_to_segment(point, pair[0], pair[1]))
        .fold(f64::INFINITY, f64::min)
}

fn distance_to_segment(point: P, a: P, b: P) -> f64 {
    let ab = b.sub(a);
    let length_squared = ab.dot(ab);
    if length_squared < 1e-12 {
        return point.dist(a);
    }
    let t = (point.sub(a).dot(ab) / length_squared).clamp(0.0, 1.0);
    point.dist(a.add(ab.mul(t)))
}

fn cubic_point([p0, p1, p2, p3]: [P; 4], t: f64) -> P {
    let mt = 1.0 - t;
    p0.mul(mt * mt * mt)
        .add(p1.mul(3.0 * mt * mt * t))
        .add(p2.mul(3.0 * mt * t * t))
        .add(p3.mul(t * t * t))
}

/// Parameters in `(0, 1)` where the tangent of a cubic is horizontal or
/// vertical. The endpoints are excluded so that on-curve nodes are not
/// duplicated. Roots closer than 1e-5 are merged (an x and a y extremum at the
/// same place is still one node).
fn extremum_params([p0, p1, p2, p3]: [P; 4]) -> Vec<f64> {
    let mut ts = Vec::new();
    for axis in [0, 1] {
        let a0 = if axis == 0 { p0.x } else { p0.y };
        let a1 = if axis == 0 { p1.x } else { p1.y };
        let a2 = if axis == 0 { p2.x } else { p2.y };
        let a3 = if axis == 0 { p3.x } else { p3.y };
        let a = -a0 + 3.0 * a1 - 3.0 * a2 + a3;
        let b = 2.0 * (a0 - 2.0 * a1 + a2);
        let c = a1 - a0;
        let mut push = |t: f64| {
            if t > 1e-6
                && t < 1.0 - 1e-6
                && !ts.iter().any(|existing: &f64| (existing - t).abs() < 1e-5)
            {
                ts.push(t);
            }
        };
        if a.abs() < 1e-12 {
            if b.abs() > 1e-12 {
                push(-c / b);
            }
        } else {
            let discriminant = b * b - 4.0 * a * c;
            if discriminant >= 0.0 {
                let root = discriminant.sqrt();
                push((-b - root) / (2.0 * a));
                push((-b + root) / (2.0 * a));
            }
        }
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ts
}

// ---------------------------------------------------------------------------
// Shapes
// ---------------------------------------------------------------------------

/// How a component relates to the outlines around it. Plain components are
/// simply transformed; smart components follow a target anchor; cap and corner
/// components keep their shape rigid so a cap does not become thicker and a
/// corner does not shear when the component is transformed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ComponentSemantic {
    #[default]
    Plain,
    Smart,
    Cap,
    Corner,
}

impl ComponentSemantic {
    pub const ALL: [ComponentSemantic; 4] = [
        ComponentSemantic::Plain,
        ComponentSemantic::Smart,
        ComponentSemantic::Cap,
        ComponentSemantic::Corner,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ComponentSemantic::Plain => "plain",
            ComponentSemantic::Smart => "smart",
            ComponentSemantic::Cap => "cap",
            ComponentSemantic::Corner => "corner",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ComponentSemantic::Plain => crate::i18n::t("Plain"),
            ComponentSemantic::Smart => crate::i18n::t("Smart"),
            ComponentSemantic::Cap => crate::i18n::t("Cap"),
            ComponentSemantic::Corner => crate::i18n::t("Corner"),
        }
    }

    /// Cap, corner and smart components preserve their proportions under a
    /// non-uniform transform. Plain components keep the exact affine matrix.
    pub fn keeps_shape(self) -> bool {
        !matches!(self, ComponentSemantic::Plain)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub base: String,
    #[serde(default)]
    pub transform: Affine,
    /// Older files only contain base and transform and load as plain.
    #[serde(default)]
    pub semantic: ComponentSemantic,
    /// Optional anchor in the base rune. It marks the attachment point and
    /// acts as the pivot when the component is rotated or scaled.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub anchor: String,
    /// Optional anchor in the parent layer. Smart components fall back to the
    /// anchor with the same name; cap and corner components only use an
    /// explicitly named target.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent_anchor: String,
    /// Placed from the anchors of the components before it, like automatic
    /// alignment in Glyphs: a mark's `_top` sits on the `top` of the letter
    /// before it, and a component without a matching anchor follows the
    /// advance width of the ones before. Such a layer takes the width of
    /// its letters. See [`Font::align_components`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
}

impl Default for Component {
    fn default() -> Self {
        Self {
            base: String::new(),
            transform: Affine::IDENTITY,
            semantic: ComponentSemantic::Plain,
            anchor: String::new(),
            parent_anchor: String::new(),
            automatic: false,
        }
    }
}

impl Component {
    /// A plain reference at the position of the base rune.
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            transform: Affine::IDENTITY,
            semantic: ComponentSemantic::Plain,
            anchor: String::new(),
            parent_anchor: String::new(),
            automatic: false,
        }
    }

    /// The anchor that keeps a cap, corner or smart component attached. If the
    /// named anchor is missing, the visual centre of the base layer is used so
    /// the component still transforms around a stable point.
    pub fn attachment(&self, base: &Layer) -> P {
        if !self.anchor.is_empty() {
            if let Some(anchor) = base.anchors.iter().find(|a| a.name == self.anchor) {
                return anchor.pos;
            }
        }
        base.bbox()
            .map(|(min, max)| P::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5))
            .unwrap_or(P::ZERO)
    }

    /// Target anchor for a smart component, or an explicit target for a cap or
    /// corner. A smart component falls back to the base anchor name so equal
    /// anchor names on base and parent align automatically.
    pub fn target_anchor(&self, parent: &Layer) -> Option<P> {
        let name = if !self.parent_anchor.is_empty() {
            self.parent_anchor.as_str()
        } else if self.semantic == ComponentSemantic::Smart {
            self.anchor.as_str()
        } else {
            return None;
        };
        if name.is_empty() {
            return None;
        }
        parent
            .anchors
            .iter()
            .find(|anchor| anchor.name == name)
            .map(|anchor| anchor.pos)
    }

    /// Transform used for drawing, decomposition and export. Plain components
    /// keep `transform` exactly. The other semantics remove shear and
    /// non-uniform scaling around the attachment anchor; smart components then
    /// move that anchor onto the parent target. Cap and corner components keep
    /// the position the original transform would give the anchor, so a visible
    /// cap does not jump while its outline stays undistorted.
    pub fn resolved_transform(&self, base: &Layer, parent: &Layer) -> Affine {
        if !self.semantic.keeps_shape() {
            return self.transform;
        }
        let pivot = self.attachment(base);
        let target = self
            .target_anchor(parent)
            .unwrap_or_else(|| self.transform.apply(pivot));
        rigid_transform(self.transform, pivot, target)
    }

    /// Resolves a component against its base rune and the layer that contains
    /// it. Returns `None` when the base rune or master layer is missing.
    pub fn resolved_transform_in(&self, font: &Font, parent: &Layer, master: usize) -> Option<Affine> {
        let base = font.rune_by_name(&self.base)?;
        let base_layer = base.master_layer(master)?;
        Some(self.resolved_transform(base_layer, parent))
    }

    /// Where the attachment marker is drawn after resolution. Used by the
    /// canvas overlay and the component tests.
    pub fn placed_anchor(&self, font: &Font, parent: &Layer, master: usize) -> Option<P> {
        let base = font.rune_by_name(&self.base)?;
        let base_layer = base.master_layer(master)?;
        Some(self.resolved_transform(base_layer, parent).apply(self.attachment(base_layer)))
    }
}

/// Removes shear and non-uniform scale while retaining rotation, reflection
/// and translation. Degenerate transforms fall back to a translation-only
/// matrix instead of collapsing the component to a point.
fn rigid_transform(transform: Affine, pivot: P, target: P) -> Affine {
    let sx = (transform.a * transform.a + transform.b * transform.b).sqrt();
    let sy = (transform.c * transform.c + transform.d * transform.d).sqrt();
    let determinant = transform.a * transform.d - transform.b * transform.c;
    let scale = if sx > 1e-9 && sy > 1e-9 {
        (sx * sy).sqrt()
    } else {
        sx.max(sy)
    };
    if scale <= 1e-9 {
        return Affine {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: target.x - pivot.x,
            ty: target.y - pivot.y,
        };
    }
    let angle = if sx > 1e-9 {
        transform.b.atan2(transform.a)
    } else {
        (-transform.c).atan2(transform.d)
    };
    let (sin, cos) = angle.sin_cos();
    let mirror = if determinant < 0.0 { -1.0 } else { 1.0 };
    let a = cos * scale;
    let b = sin * scale;
    let c = -sin * scale * mirror;
    let d = cos * scale * mirror;
    Affine {
        a,
        b,
        c,
        d,
        tx: target.x - (a * pivot.x + c * pivot.y),
        ty: target.y - (b * pivot.x + d * pivot.y),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    Path { path: RPath },
    Component { component: Component },
}

impl Shape {
    pub fn bbox(&self) -> Option<(P, P)> {
        match self {
            Shape::Path { path } => path.bbox(),
            Shape::Component { .. } => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Anchors & guides
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub name: String,
    pub pos: P,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideAxis {
    Horizontal,
    Vertical,
    Angled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub pos: P,
    pub angle: f64,
    pub axis: GuideAxis,
    pub name: String,
    pub global: bool,
    pub locked: bool,
}

impl Guide {
    pub fn horizontal(y: f64) -> Self {
        Self {
            pos: P::new(0.0, y),
            angle: 0.0,
            axis: GuideAxis::Horizontal,
            name: String::new(),
            global: false,
            locked: false,
        }
    }

    pub fn vertical(x: f64) -> Self {
        Self {
            pos: P::new(x, 0.0),
            angle: 90.0,
            axis: GuideAxis::Vertical,
            name: String::new(),
            global: false,
            locked: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Layers & runes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerKind {
    Master,
    Backup,
    Intermediate,
    Alternate,
    Color,
    Background,
}

impl LayerKind {
    pub fn label(self) -> &'static str {
        match self {
            LayerKind::Master => crate::i18n::t("Master"),
            LayerKind::Backup => crate::i18n::t("Backup"),
            LayerKind::Intermediate => crate::i18n::t("Intermediate"),
            LayerKind::Alternate => crate::i18n::t("Alternate"),
            LayerKind::Color => crate::i18n::t("Color"),
            LayerKind::Background => crate::i18n::t("Background"),
        }
    }

    pub fn is_special(self) -> bool {
        matches!(
            self,
            LayerKind::Intermediate | LayerKind::Alternate | LayerKind::Color
        )
    }

    pub fn all() -> [LayerKind; 6] {
        [
            LayerKind::Master,
            LayerKind::Backup,
            LayerKind::Intermediate,
            LayerKind::Alternate,
            LayerKind::Color,
            LayerKind::Background,
        ]
    }
}

/// A reference image placed behind a layer's outlines. Positions and sizes use
/// font units; the source file stays outside the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundImage {
    /// Absolute path to the image file. Missing files are reported by the
    /// inspector instead of being dropped from the document.
    pub path: String,
    /// Font-unit position of the image's top-left corner.
    pub x: f64,
    pub y: f64,
    /// Font units per image pixel.
    pub scale: f64,
    #[serde(default = "default_background_opacity")]
    pub opacity: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
}

fn default_background_opacity() -> f32 {
    0.4
}

fn default_true() -> bool {
    true
}

/// The direction a manual TrueType hint aligns. A horizontal hint snaps an
/// edge at a y coordinate; a vertical hint snaps an edge at an x coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintAxis {
    Horizontal,
    Vertical,
}

impl HintAxis {
    pub fn label(self) -> &'static str {
        match self {
            HintAxis::Horizontal => crate::i18n::t("Horizontal"),
            HintAxis::Vertical => crate::i18n::t("Vertical"),
        }
    }
}

/// A manual hint stored with a layer. Export snaps the closest outline edge at
/// `position` and the opposite edge `width` font units away to the pixel grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hint {
    pub axis: HintAxis,
    pub position: f64,
    pub width: f64,
}

impl Hint {
    pub fn new(axis: HintAxis, position: f64, width: f64) -> Self {
        Self {
            axis,
            position,
            width: width.max(0.0),
        }
    }
}

impl BackgroundImage {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            opacity: default_background_opacity(),
            visible: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    /// Index into `Font::masters`.
    pub master: usize,
    /// The layer this one is based on (used for intermediate / alternate shapes).
    pub associated_master: Option<usize>,
    /// Additional brace/bracket label, e.g. `{700}` or `[bracket.alt]`.
    pub condition: String,
    pub width: f64,
    pub lsb: f64,
    pub color: Option<String>,
    pub shapes: Vec<Shape>,
    pub anchors: Vec<Anchor>,
    pub guides: Vec<Guide>,
    pub visible: bool,
    pub locked: bool,
    /// When set, this layer is not drawn: its outlines clip every visible
    /// layer below it in the rune's layer list.
    #[serde(default)]
    pub mask: bool,
    /// Optional tracing reference drawn behind this layer's outlines.
    #[serde(default)]
    pub background: Option<BackgroundImage>,
    /// Manual TrueType hints. Older documents simply have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<Hint>,
}

impl Layer {
    pub fn new_master(id: u64, name: &str, master: usize, width: f64) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind: LayerKind::Master,
            master,
            associated_master: None,
            condition: String::new(),
            width,
            lsb: 0.0,
            color: None,
            shapes: Vec::new(),
            anchors: Vec::new(),
            guides: Vec::new(),
            visible: true,
            locked: false,
            mask: false,
            background: None,
            hints: Vec::new(),
        }
    }

    pub fn bbox(&self) -> Option<(P, P)> {
        let mut result: Option<(P, P)> = None;
        for shape in &self.shapes {
            if let Some((min, max)) = shape.bbox() {
                result = Some(match result {
                    None => (min, max),
                    Some((amin, amax)) => (
                        P::new(amin.x.min(min.x), amin.y.min(min.y)),
                        P::new(amax.x.max(max.x), amax.y.max(max.y)),
                    ),
                });
            }
        }
        result
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.anchors.is_empty()
    }

    pub fn path_count(&self) -> usize {
        self.shapes
            .iter()
            .filter(|s| matches!(s, Shape::Path { .. }))
            .count()
    }

    pub fn point_count(&self) -> usize {
        self.shapes
            .iter()
            .map(|s| match s {
                Shape::Path { path } => path.nodes.len(),
                Shape::Component { .. } => 0,
            })
            .sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Letter,
    Number,
    Separator,
    Punctuation,
    Symbol,
    Mark,
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Letter,
        Category::Number,
        Category::Separator,
        Category::Punctuation,
        Category::Symbol,
        Category::Mark,
        Category::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Letter => crate::i18n::t("Letter"),
            Category::Number => crate::i18n::t("Number"),
            Category::Separator => crate::i18n::t("Separator"),
            Category::Punctuation => crate::i18n::t("Punctuation"),
            Category::Symbol => crate::i18n::t("Symbol"),
            Category::Mark => crate::i18n::t("Mark"),
            Category::Other => crate::i18n::t("Other"),
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            Category::Letter => crate::i18n::t("Letters"),
            Category::Number => crate::i18n::t("Numbers"),
            Category::Separator => crate::i18n::t("Separators"),
            Category::Punctuation => crate::i18n::t("Punctuation"),
            Category::Symbol => crate::i18n::t("Symbols"),
            Category::Mark => crate::i18n::t("Marks"),
            Category::Other => crate::i18n::t("Other"),
        }
    }

    /// Stable ASCII identifier for widget keys and persistence.
    pub fn key(self) -> &'static str {
        match self {
            Category::Letter => "letter",
            Category::Number => "number",
            Category::Separator => "separator",
            Category::Punctuation => "punctuation",
            Category::Symbol => "symbol",
            Category::Mark => "mark",
            Category::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuneColor {
    None,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Gray,
}

impl RuneColor {
    pub const ALL: [RuneColor; 9] = [
        RuneColor::None,
        RuneColor::Red,
        RuneColor::Orange,
        RuneColor::Yellow,
        RuneColor::Green,
        RuneColor::Blue,
        RuneColor::Purple,
        RuneColor::Pink,
        RuneColor::Gray,
    ];

    /// Solid sRGB colors used by the COLR/CPAL export. `None` is not painted.
    pub fn rgb(self) -> Option<[u8; 3]> {
        match self {
            RuneColor::None => None,
            RuneColor::Red => Some([0xE0, 0x4B, 0x4B]),
            RuneColor::Orange => Some([0xE8, 0x8B, 0x2E]),
            RuneColor::Yellow => Some([0xE6, 0xC2, 0x2E]),
            RuneColor::Green => Some([0x1A, 0xB8, 0x4E]),
            RuneColor::Blue => Some([0x2D, 0x7F, 0xD1]),
            RuneColor::Purple => Some([0x7C, 0x5C, 0xC6]),
            RuneColor::Pink => Some([0xD9, 0x5C, 0x9B]),
            RuneColor::Gray => Some([0x82, 0x82, 0x80]),
        }
    }

    pub fn palette_index(self) -> Option<u8> {
        match self {
            RuneColor::None => None,
            RuneColor::Red => Some(0),
            RuneColor::Orange => Some(1),
            RuneColor::Yellow => Some(2),
            RuneColor::Green => Some(3),
            RuneColor::Blue => Some(4),
            RuneColor::Purple => Some(5),
            RuneColor::Pink => Some(6),
            RuneColor::Gray => Some(7),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rune {
    pub id: u64,
    pub name: String,
    pub unicode: Option<u32>,
    pub category: Category,
    pub script: String,
    pub sub_category: String,
    pub export: bool,
    pub color: RuneColor,
    pub tags: Vec<String>,
    pub note: String,
    pub production_name: String,
    pub left_group: String,
    pub right_group: String,
    /// Optional metric keys (`=A` or `=A+20`). Empty means the stored value is
    /// independent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub width_key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lsb_key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rsb_key: String,
    /// Further code points that map to this rune besides `unicode`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_unicodes: Vec<u32>,
    pub locked: bool,
    pub layers: Shared<Layer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricField {
    Width,
    Lsb,
    Rsb,
}

impl MetricField {
    pub const ALL: [MetricField; 3] = [MetricField::Width, MetricField::Lsb, MetricField::Rsb];

    /// The key a rune stores for this metric.
    pub fn key(self, rune: &Rune) -> &str {
        match self {
            MetricField::Width => rune.width_key.trim(),
            MetricField::Lsb => rune.lsb_key.trim(),
            MetricField::Rsb => rune.rsb_key.trim(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetricKey {
    pub target: String,
    pub offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricKeyError {
    Syntax,
    UnknownTarget,
    Cycle,
}

impl MetricKey {
    /// Parses `=A` and `=A+20` / `=A-20`.
    pub fn parse(text: &str) -> Result<Self, MetricKeyError> {
        let body = text
            .trim()
            .strip_prefix('=')
            .ok_or(MetricKeyError::Syntax)?
            .trim();
        if body.is_empty() {
            return Err(MetricKeyError::Syntax);
        }
        if let Some((index, _)) = body
            .char_indices()
            .rev()
            .find(|(index, ch)| *index > 0 && (*ch == '+' || *ch == '-'))
        {
            if let Ok(offset) = body[index..].parse::<f64>() {
                let target = body[..index].trim();
                if !target.is_empty() && offset.is_finite() {
                    return Ok(Self {
                        target: target.to_string(),
                        offset,
                    });
                }
            }
        }
        Ok(Self {
            target: body.to_string(),
            offset: 0.0,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MetricKeyReport {
    pub changed: usize,
    pub unresolved: usize,
}

impl Rune {
    pub fn new(id: u64, name: impl Into<String>, unicode: Option<u32>) -> Self {
        Self {
            id,
            name: name.into(),
            unicode,
            category: Category::Other,
            script: String::new(),
            sub_category: String::new(),
            export: true,
            color: RuneColor::None,
            tags: Vec::new(),
            note: String::new(),
            production_name: String::new(),
            left_group: String::new(),
            right_group: String::new(),
            width_key: String::new(),
            lsb_key: String::new(),
            rsb_key: String::new(),
            extra_unicodes: Vec::new(),
            locked: false,
            layers: Shared::new(),
        }
    }

    /// Changes the category and drops a reference subcategory that belonged to
    /// the previous category. Manual category edits must not leave a rune in a
    /// subcategory its new category cannot contain.
    pub fn set_category(&mut self, category: Category) {
        if self.category != category {
            self.category = category;
            self.sub_category.clear();
        }
    }

    /// Every code point mapped to this rune, primary value first.
    pub fn codepoints(&self) -> impl Iterator<Item = u32> + '_ {
        self.unicode
            .into_iter()
            .chain(self.extra_unicodes.iter().copied())
    }

    pub fn display_char(&self) -> Option<char> {
        self.unicode.and_then(char::from_u32)
    }

    pub fn unicode_string(&self) -> String {
        match self.unicode {
            Some(cp) => format!("U+{:04X}", cp),
            None => crate::i18n::t("Unencoded").to_string(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.layers.iter().all(|l| l.is_empty())
    }

    pub fn master_layer(&self, master: usize) -> Option<&Layer> {
        self.layers
            .iter()
            .find(|l| l.kind == LayerKind::Master && l.master == master)
    }

    pub fn master_layer_mut(&mut self, master: usize) -> Option<&mut Layer> {
        self.layers
            .iter_mut()
            .find(|l| l.kind == LayerKind::Master && l.master == master)
    }

    pub fn base_width(&self, master: usize) -> f64 {
        self.master_layer(master).map(|l| l.width).unwrap_or(0.0)
    }

    /// See `Font::takes_default_kerning`.
    pub fn takes_default_kerning(&self) -> bool {
        !matches!(self.category, Category::Mark | Category::Separator) && self.base_width(0) > 0.0
    }
}

// ---------------------------------------------------------------------------
// Masters & font
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    pub id: u64,
    pub name: String,
    pub weight: f64,
    pub width: f64,
    pub ascender: f64,
    pub cap_height: f64,
    pub x_height: f64,
    pub descender: f64,
    pub italic_angle: f64,
    /// Coordinates for `Font::axes.custom`, in the same order. Older documents
    /// default to each axis's default coordinate.
    #[serde(default)]
    pub custom_axis_values: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalMetric {
    Ascender,
    CapHeight,
    XHeight,
    Descender,
}

impl VerticalMetric {
    pub const ALL: [Self; 4] = [
        Self::Ascender,
        Self::CapHeight,
        Self::XHeight,
        Self::Descender,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Ascender => "ascender",
            Self::CapHeight => "cap-height",
            Self::XHeight => "x-height",
            Self::Descender => "descender",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ascender => crate::i18n::t("Ascender"),
            Self::CapHeight => crate::i18n::t("Cap Height"),
            Self::XHeight => crate::i18n::t("x-Height"),
            Self::Descender => crate::i18n::t("Descender"),
        }
    }

    pub fn value(self, master: &Master) -> f64 {
        match self {
            Self::Ascender => master.ascender,
            Self::CapHeight => master.cap_height,
            Self::XHeight => master.x_height,
            Self::Descender => master.descender,
        }
    }

    pub fn set(self, master: &mut Master, value: f64) {
        match self {
            Self::Ascender => master.ascender = value,
            Self::CapHeight => master.cap_height = value,
            Self::XHeight => master.x_height = value,
            Self::Descender => master.descender = value,
        }
    }
}

impl Master {
    pub fn regular(id: u64) -> Self {
        Self {
            id,
            name: "Regular".to_string(),
            weight: 400.0,
            width: 100.0,
            ascender: 750.0,
            cap_height: 700.0,
            x_height: 500.0,
            descender: -250.0,
            italic_angle: 0.0,
            custom_axis_values: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Axes {
    pub weight: bool,
    pub width: bool,
    pub custom: Vec<CustomAxis>,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            weight: true,
            width: true,
            custom: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomAxis {
    pub tag: String,
    pub name: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

impl CustomAxis {
    /// Axis tags use the OpenType convention: one to four ASCII letters or
    /// digits. The editor accepts shorter tags while the user is typing.
    pub fn is_valid_tag(&self) -> bool {
        let tag = self.tag.trim();
        (1..=4).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_alphanumeric())
    }

    pub fn is_valid(&self) -> bool {
        self.is_valid_tag()
            && !self.name.trim().is_empty()
            && self.min.is_finite()
            && self.default.is_finite()
            && self.max.is_finite()
            && self.min <= self.default
            && self.default <= self.max
    }

    /// Keeps a draft axis usable even if the user left an empty field or
    /// changed the range in an order that would otherwise invalidate it.
    pub fn normalize(&mut self) {
        self.tag = normalize_axis_tag(&self.tag);
        if self.name.trim().is_empty() {
            self.name = crate::i18n::t("Custom axis").to_string();
        }
        self.normalize_range();
    }

    /// Keeps min, default and max ordered without touching tag or name.
    pub fn normalize_range(&mut self) {
        if !self.min.is_finite() {
            self.min = 0.0;
        }
        if !self.max.is_finite() {
            self.max = self.min + 1.0;
        }
        if !self.default.is_finite() {
            self.default = self.min;
        }
        if self.min > self.max {
            std::mem::swap(&mut self.min, &mut self.max);
        }
        self.default = self.default.clamp(self.min, self.max);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomParameter {
    pub name: String,
    pub value: String,
}

/// Settings used by exports. The family name is optional; an empty value
/// falls back to the project family, so old files need no migration data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    pub family_name: String,
    pub style_name: String,
    pub include_metadata: bool,
    pub decimals: u32,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            family_name: String::new(),
            style_name: "Regular".to_string(),
            include_metadata: true,
            decimals: 2,
        }
    }
}

impl ExportSettings {
    pub fn family<'a>(&'a self, font: &'a Font) -> &'a str {
        if self.family_name.trim().is_empty() {
            &font.family_name
        } else {
            &self.family_name
        }
    }

    pub fn style(&self) -> &str {
        if self.style_name.trim().is_empty() {
            "Regular"
        } else {
            &self.style_name
        }
    }

    pub fn precision(&self) -> usize {
        self.decimals.min(4) as usize
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FontFeature {
    pub tag: String,
    pub code: String,
}

impl FontFeature {
    /// OpenType feature tags are one to four ASCII letters or digits.
    pub fn is_valid_tag(&self) -> bool {
        let tag = self.tag.trim();
        (1..=4).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_alphanumeric())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: u64,
    pub name: String,
    pub active: bool,
    pub weight: f64,
    pub width: f64,
    pub is_bold: bool,
    pub is_italic: bool,
    pub link_style: String,
    pub axes: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridSettings {
    pub spacing: f64,
    pub subdivision: u32,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            spacing: 50.0,
            subdivision: 10,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KerningPair {
    pub left: String,
    pub right: String,
    pub value: f64,
    /// `left` names a kerning group instead of a glyph. Optional in the file so
    /// existing documents load unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub left_is_group: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub right_is_group: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero_value(value: &f64) -> bool {
    *value == 0.0
}

impl KerningPair {
    pub fn glyph(left: impl Into<String>, right: impl Into<String>, value: f64) -> Self {
        Self {
            left: left.into(),
            right: right.into(),
            value,
            left_is_group: false,
            right_is_group: false,
        }
    }

    pub fn group_pair(
        left: impl Into<String>,
        right: impl Into<String>,
        value: f64,
    ) -> Self {
        Self {
            left: left.into(),
            right: right.into(),
            value,
            left_is_group: true,
            right_is_group: true,
        }
    }

    pub fn is_group(&self) -> bool {
        self.left_is_group || self.right_is_group
    }

    /// Whether both entries address the same pair, whatever their values.
    pub fn same_key(&self, other: &KerningPair) -> bool {
        self.left == other.left
            && self.right == other.right
            && self.left_is_group == other.left_is_group
            && self.right_is_group == other.right_is_group
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub family_name: String,
    pub units_per_em: f64,
    pub version_major: u32,
    pub version_minor: u32,
    pub copyright: String,
    pub designer: String,
    pub designer_url: String,
    pub license: String,
    pub note: String,
    pub creation_date: String,
    pub master_order: Vec<u64>,
    #[serde(default)]
    pub axes: Axes,
    pub grid: GridSettings,
    pub custom_parameters: Vec<CustomParameter>,
    #[serde(default)]
    pub export_settings: ExportSettings,
    #[serde(default)]
    pub features: Vec<FontFeature>,
    pub masters: Vec<Master>,
    #[serde(default)]
    pub instances: Vec<Instance>,
    pub runes: Shared<Rune>,
    pub kerning: Shared<KerningPair>,
    /// Kerning of every pair that has no pair or group value, in font units.
    /// Marks, separators such as the space and glyphs without width are left
    /// out; see `Font::takes_default_kerning`. Older documents load with 0.
    #[serde(default, skip_serializing_if = "is_zero_value")]
    pub default_kerning: f64,
    pub next_id: u64,
}

impl Font {
    /// A read-only export view of the font for Runes Lite. The document keeps
    /// every master, layer, feature and hint; this copy only removes what the
    /// Lite workspace does not expose, so OTF export matches what Lite shows.
    pub fn lite_export(&self) -> Font {
        let mut font = self.clone();
        font.masters.truncate(1);
        font.master_order = font.masters.first().map(|m| vec![m.id]).unwrap_or_default();
        font.instances.clear();
        font.axes = Axes::default();
        font.features.clear();
        font.custom_parameters.clear();
        if let Some(master) = font.masters.first_mut() {
            master.custom_axis_values.clear();
        }
        for rune in &mut font.runes {
            rune.layers
                .retain(|layer| layer.kind == LayerKind::Master && layer.master == 0);
            for layer in &mut rune.layers {
                layer.hints.clear();
                layer.mask = false;
                layer.color = None;
            }
        }
        font.kerning.retain(|pair| !pair.is_group());
        font
    }

    pub fn new(family: &str) -> Self {
        let mut font = Self {
            family_name: family.to_string(),
            units_per_em: 1000.0,
            version_major: 1,
            version_minor: 0,
            copyright: String::new(),
            designer: String::new(),
            designer_url: String::new(),
            license: String::new(),
            note: String::new(),
            creation_date: String::new(),
            master_order: Vec::new(),
            axes: Axes::default(),
            grid: GridSettings::default(),
            custom_parameters: Vec::new(),
            export_settings: ExportSettings::default(),
            features: Vec::new(),
            masters: Vec::new(),
            instances: Vec::new(),
            runes: Shared::new(),
            kerning: Shared::new(),
            default_kerning: 0.0,
            next_id: 1,
        };
        let master = Master::regular(font.take_id());
        font.master_order.push(master.id);
        font.masters.push(master);
        font
    }

    pub fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn master(&self) -> &Master {
        &self.masters[0]
    }

    pub fn master_at(&self, index: usize) -> &Master {
        self.masters.get(index).unwrap_or(&self.masters[0])
    }

    pub fn master_index_by_id(&self, id: u64) -> Option<usize> {
        self.masters.iter().position(|m| m.id == id)
    }

    /// Returns a display name that no existing master uses. An empty base
    /// falls back to `Master`, so the dialog never creates unnamed entries.
    pub fn unique_master_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Master" } else { base };
        if !self.masters.iter().any(|master| master.name == base) {
            return base.to_string();
        }
        for number in 2..10_000 {
            let candidate = format!("{base} {number}");
            if !self
                .masters
                .iter()
                .any(|master| master.name == candidate)
            {
                return candidate;
            }
        }
        base.to_string()
    }

    /// Adds an empty master with one fresh master layer for every rune.
    pub fn add_master(&mut self) -> usize {
        let id = self.take_id();
        let mut master = Master::regular(id);
        master.name = self.unique_master_name("Master");
        self.insert_master(master, None)
    }

    /// Copies a master's metrics and every layer belonging to it. The copy is
    /// independent: later edits to either master do not affect the other.
    pub fn duplicate_master(&mut self, index: usize) -> Option<usize> {
        let mut master = self.masters.get(index)?.clone();
        master.id = self.take_id();
        master.name = self.unique_master_name(&format!("{} copy", master.name));
        Some(self.insert_master(master, Some(index)))
    }

    fn insert_master(&mut self, master: Master, source: Option<usize>) -> usize {
        let mut master = master;
        while master.custom_axis_values.len() < self.axes.custom.len() {
            let axis = master.custom_axis_values.len();
            master
                .custom_axis_values
                .push(self.axes.custom[axis].default);
        }
        master.custom_axis_values.truncate(self.axes.custom.len());
        let index = self.masters.len();
        let master_name = master.name.clone();
        self.master_order.push(master.id);
        self.masters.push(master);

        // Layer ids are allocated locally so the borrow checker can keep the
        // rune list borrowed for the whole copy.
        let mut next_id = self.next_id;
        for rune in &mut self.runes {
            let mut layers = Vec::new();
            if let Some(source) = source {
                layers = rune
                    .layers
                    .iter()
                    .filter(|layer| {
                        layer.master == source && layer.kind != LayerKind::Background
                    })
                    .cloned()
                    .collect();
                for layer in &mut layers {
                    layer.id = next_id;
                    next_id += 1;
                    layer.master = index;
                    if layer.kind == LayerKind::Master {
                        layer.name = master_name.clone();
                    }
                    if layer.associated_master == Some(source) {
                        layer.associated_master = Some(index);
                    }
                }
            }
            if !layers.iter().any(|layer| layer.kind == LayerKind::Master) {
                let mut layer =
                    Layer::new_master(next_id, &master_name, index, self.units_per_em * 0.5);
                layer.id = next_id;
                next_id += 1;
                layers.push(layer);
            }
            rune.layers.extend(layers);
        }
        self.next_id = next_id;
        index
    }

    /// Removes a master and all of its layers, reindexing the remaining
    /// masters. The last master cannot be removed.
    pub fn remove_master(&mut self, index: usize) -> bool {
        if self.masters.len() <= 1 || index >= self.masters.len() {
            return false;
        }
        let removed_id = self.masters.remove(index).id;
        self.master_order.retain(|id| *id != removed_id);
        for rune in &mut self.runes {
            rune.layers.retain(|layer| layer.master != index);
            for layer in &mut rune.layers {
                if layer.master > index {
                    layer.master -= 1;
                }
                match layer.associated_master {
                    Some(associated) if associated == index => layer.associated_master = None,
                    Some(associated) if associated > index => {
                        layer.associated_master = Some(associated - 1)
                    }
                    _ => {}
                }
            }
        }
        self.repair_layers();
        true
    }

    /// Moves a master in the visible order and remaps every layer reference so
    /// indices stay valid. `master_order` follows the new order.
    pub fn move_master(&mut self, from: usize, to: usize) -> bool {
        if from >= self.masters.len() || to >= self.masters.len() || from == to {
            return false;
        }
        let old_ids: Vec<u64> = self.masters.iter().map(|master| master.id).collect();
        let master = self.masters.remove(from);
        self.masters.insert(to, master);
        let new_ids: Vec<u64> = self.masters.iter().map(|master| master.id).collect();
        for rune in &mut self.runes {
            for layer in &mut rune.layers {
                if let Some(old_id) = old_ids.get(layer.master) {
                    if let Some(new_index) = new_ids.iter().position(|id| id == old_id) {
                        layer.master = new_index;
                    }
                }
                if let Some(associated) = layer.associated_master {
                    if let Some(old_id) = old_ids.get(associated) {
                        layer.associated_master = new_ids.iter().position(|id| id == old_id);
                    }
                }
            }
        }
        self.master_order = new_ids;
        true
    }

    /// Keeps the master layer labels in sync after a rename in Font Info.
    pub fn sync_master_layer_names(&mut self, index: usize) {
        let Some(name) = self.masters.get(index).map(|master| master.name.clone()) else {
            return;
        };
        for rune in &mut self.runes {
            if let Some(layer) = rune.master_layer_mut(index) {
                layer.name = name.clone();
            }
        }
    }

    /// Builds an intermediate master from two compatible source masters.
    ///
    /// The result is a normal static master, so it uses the existing master
    /// and layer format and needs no new format version. Every rune must have
    /// compatible master layers; a mismatch aborts before anything is changed.
    pub fn interpolate_master(
        &mut self,
        a: usize,
        b: usize,
        t: f64,
        name: &str,
    ) -> Result<usize, String> {
        if self.masters.len() < 2
            || a >= self.masters.len()
            || b >= self.masters.len()
            || a == b
        {
            return Err(crate::i18n::t("Choose two different masters.").to_string());
        }
        let t = t.clamp(0.0, 1.0);
        let base = name.trim();
        let base = if base.is_empty() {
            format!(
                "{} {}%",
                crate::i18n::t("Interpolated"),
                (t * 100.0).round() as i32
            )
        } else {
            base.to_string()
        };
        let master_name = self.unique_master_name(&base);
        let a_master = self.masters[a].clone();
        let b_master = self.masters[b].clone();
        let new_index = self.masters.len();

        // Build every layer before touching the font, so an incompatible rune
        // leaves the document completely unchanged.
        let mut prepared = Vec::with_capacity(self.runes.len());
        for rune in &self.runes {
            let mut layer = self.interpolate_layer_for_rune(a, b, rune, t)?;
            layer.master = new_index;
            layer.name = master_name.clone();
            prepared.push((rune.id, layer));
        }

        let id = self.take_id();
        let custom_axis_values = (0..self.axes.custom.len())
            .map(|axis| {
                mix(
                    a_master
                        .custom_axis_values
                        .get(axis)
                        .copied()
                        .unwrap_or(self.axes.custom[axis].default),
                    b_master
                        .custom_axis_values
                        .get(axis)
                        .copied()
                        .unwrap_or(self.axes.custom[axis].default),
                    t,
                )
            })
            .collect();
        let mut next_id = self.next_id;
        for (_, layer) in &mut prepared {
            layer.id = next_id;
            next_id += 1;
        }
        self.masters.push(Master {
            id,
            name: master_name,
            weight: mix(a_master.weight, b_master.weight, t),
            width: mix(a_master.width, b_master.width, t),
            ascender: mix(a_master.ascender, b_master.ascender, t),
            cap_height: mix(a_master.cap_height, b_master.cap_height, t),
            x_height: mix(a_master.x_height, b_master.x_height, t),
            descender: mix(a_master.descender, b_master.descender, t),
            italic_angle: mix(a_master.italic_angle, b_master.italic_angle, t),
            custom_axis_values,
        });
        self.master_order.push(id);
        self.next_id = next_id;
        for (rune_id, layer) in prepared {
            if let Some(rune) = self.runes.iter_mut().find(|rune| rune.id == rune_id) {
                rune.layers.push(layer);
            }
        }
        Ok(new_index)
    }

    /// Interpolates one rune for a live preview. No document state changes.
    pub fn interpolate_layer_for_rune(
        &self,
        a: usize,
        b: usize,
        rune: &Rune,
        t: f64,
    ) -> Result<Layer, String> {
        if a == b || a >= self.masters.len() || b >= self.masters.len() {
            return Err(crate::i18n::t("Choose two different masters.").to_string());
        }
        let a_layer = rune
            .master_layer(a)
            .ok_or_else(|| interpolation_error(rune, "missing master layer"))?;
        let b_layer = rune
            .master_layer(b)
            .ok_or_else(|| interpolation_error(rune, "missing master layer"))?;
        interpolate_layers(a_layer, b_layer, t.clamp(0.0, 1.0))
            .map_err(|reason| interpolation_error(rune, reason))
    }

    /// Adds a named instance at the first master's weight and width, with
    /// every custom-axis coordinate at its default value.
    pub fn add_instance(&mut self) -> usize {
        let id = self.take_id();
        let name = self.unique_instance_name("Instance");
        let master = self
            .masters
            .first()
            .cloned()
            .unwrap_or_else(|| Master::regular(0));
        let axes = self.axes.custom.iter().map(|axis| axis.default).collect();
        self.instances.push(Instance {
            id,
            name,
            active: true,
            weight: master.weight,
            width: master.width,
            is_bold: false,
            is_italic: false,
            link_style: String::new(),
            axes,
        });
        self.instances.len() - 1
    }

    pub fn duplicate_instance(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.instances.get(index)?.clone();
        copy.id = self.take_id();
        copy.name = self.unique_instance_name(&format!("{} copy", copy.name));
        self.instances.insert(index + 1, copy);
        Some(index + 1)
    }

    pub fn remove_instance(&mut self, index: usize) -> bool {
        if index >= self.instances.len() {
            return false;
        }
        self.instances.remove(index);
        true
    }

    pub fn unique_instance_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Instance" } else { base };
        if !self
            .instances
            .iter()
            .any(|instance| instance.name == base)
        {
            return base.to_string();
        }
        for number in 2..10_000 {
            let candidate = format!("{base} {number}");
            if !self
                .instances
                .iter()
                .any(|instance| instance.name == candidate)
            {
                return candidate;
            }
        }
        base.to_string()
    }

    pub fn add_custom_axis(&mut self) -> usize {
        let mut used_tags: Vec<String> = self
            .axes
            .custom
            .iter()
            .map(|axis| axis.tag.clone())
            .collect();
        let tag = unique_axis_tag("CSTM", &used_tags);
        used_tags.push(tag.clone());
        let axis = CustomAxis {
            tag,
            name: crate::i18n::t("Custom axis").to_string(),
            min: 0.0,
            default: 0.0,
            max: 1.0,
        };
        self.axes.custom.push(axis);
        let default = self.axes.custom.last().map(|axis| axis.default).unwrap_or(0.0);
        for master in &mut self.masters {
            master.custom_axis_values.push(default);
        }
        for instance in &mut self.instances {
            instance.axes.push(0.0);
        }
        self.axes.custom.len() - 1
    }

    pub fn remove_custom_axis(&mut self, index: usize) -> bool {
        if index >= self.axes.custom.len() {
            return false;
        }
        self.axes.custom.remove(index);
        for master in &mut self.masters {
            if index < master.custom_axis_values.len() {
                master.custom_axis_values.remove(index);
            }
        }
        for instance in &mut self.instances {
            if index < instance.axes.len() {
                instance.axes.remove(index);
            }
        }
        true
    }

    /// Repairs a variable design space before it is written: valid unique axis
    /// tags and names, ordered ranges, and instance coordinates matching the
    /// current custom axes. Existing values are preserved where possible.
    pub fn normalize_variable_space(&mut self) {
        let mut used_tags: Vec<String> = Vec::new();
        for axis in &mut self.axes.custom {
            axis.normalize();
            axis.tag = unique_axis_tag(&axis.tag, &used_tags);
            used_tags.push(axis.tag.clone());
        }

        for master in &mut self.masters {
            while master.custom_axis_values.len() < self.axes.custom.len() {
                let axis_index = master.custom_axis_values.len();
                master
                    .custom_axis_values
                    .push(self.axes.custom[axis_index].default);
            }
            master.custom_axis_values.truncate(self.axes.custom.len());
            for (coordinate, axis) in master
                .custom_axis_values
                .iter_mut()
                .zip(&self.axes.custom)
            {
                if !coordinate.is_finite() {
                    *coordinate = axis.default;
                }
                *coordinate = coordinate.clamp(axis.min, axis.max);
            }
        }

        let mut next_id = self.next_id;
        let mut used_ids: Vec<u64> = Vec::new();
        for instance in &mut self.instances {
            if instance.name.trim().is_empty() {
                instance.name = crate::i18n::t("Instance").to_string();
            }
            if !instance.weight.is_finite() {
                instance.weight = 400.0;
            }
            if !instance.width.is_finite() {
                instance.width = 100.0;
            }
            while instance.axes.len() < self.axes.custom.len() {
                let index = instance.axes.len();
                instance.axes.push(self.axes.custom[index].default);
            }
            instance.axes.truncate(self.axes.custom.len());
            for (coordinate, axis) in instance.axes.iter_mut().zip(&self.axes.custom) {
                if !coordinate.is_finite() {
                    *coordinate = axis.default;
                }
                *coordinate = coordinate.clamp(axis.min, axis.max);
            }
            if instance.id == 0 || used_ids.contains(&instance.id) {
                instance.id = next_id;
                next_id += 1;
            }
            used_ids.push(instance.id);
        }
        if let Some(max_id) = used_ids.iter().copied().max() {
            next_id = next_id.max(max_id + 1);
        }
        self.next_id = self.next_id.max(next_id);
    }

    pub fn has_variable_axes(&self) -> bool {
        self.axes.weight || self.axes.width || !self.axes.custom.is_empty()
    }

    pub fn rune_index_by_id(&self, id: u64) -> Option<usize> {
        self.runes.iter().position(|r| r.id == id)
    }

    pub fn rune_by_name(&self, name: &str) -> Option<&Rune> {
        self.runes.iter().find(|r| r.name == name)
    }

    pub fn rune_by_unicode(&self, cp: u32) -> Option<&Rune> {
        self.runes
            .iter()
            .find(|r| r.unicode == Some(cp))
            .or_else(|| self.runes.iter().find(|r| r.extra_unicodes.contains(&cp)))
    }

    /// Advance of a newly created rune, relative to the em.
    pub fn default_width(&self) -> f64 {
        (self.units_per_em * 0.5).round()
    }

    /// Adds a rune with one empty master layer per master.
    pub fn add_rune(&mut self, mut rune: Rune) -> usize {
        if rune.layers.is_empty() {
            for (index, master) in self.masters.clone().iter().enumerate() {
                let width = self.default_width();
                let layer = Layer::new_master(self.take_id(), &master.name, index, width);
                rune.layers.push(layer);
            }
        }
        self.runes.push(rune);
        self.runes.len() - 1
    }

    pub fn unique_name(&self, base: &str) -> String {
        if self.rune_by_name(base).is_none() {
            return base.to_string();
        }
        for i in 1..10000 {
            let candidate = format!("{}.{:03}", base, i);
            if self.rune_by_name(&candidate).is_none() {
                return candidate;
            }
        }
        base.to_string()
    }

    /// Anchors a layer offers to the marks after it: those of its components
    /// in order, a later one replacing an earlier one of the same name (an
    /// accent's `top` replaces the letter's), then the layer's own. Names
    /// with a leading underscore are attachment points and stay out.
    pub fn offered_anchors(&self, layer: &Layer, master: usize) -> Vec<Anchor> {
        self.offered_anchors_at(layer, master, 0)
    }

    fn offered_anchors_at(&self, layer: &Layer, master: usize, depth: usize) -> Vec<Anchor> {
        let mut offered: Vec<Anchor> = Vec::new();
        let offer = |offered: &mut Vec<Anchor>, anchor: Anchor| {
            if anchor.name.starts_with('_') {
                return;
            }
            match offered.iter_mut().find(|own| own.name == anchor.name) {
                Some(own) => own.pos = anchor.pos,
                None => offered.push(anchor),
            }
        };
        if depth < 8 {
            for shape in &layer.shapes {
                let Shape::Component { component } = shape else { continue };
                let Some(base) = self
                    .rune_by_name(&component.base)
                    .and_then(|rune| rune.master_layer(master))
                else {
                    continue;
                };
                let transform = component.resolved_transform(base, layer);
                for anchor in self.offered_anchors_at(base, master, depth + 1) {
                    let pos = transform.apply(anchor.pos);
                    offer(&mut offered, Anchor { pos, ..anchor });
                }
            }
        }
        for anchor in &layer.anchors {
            offer(&mut offered, anchor.clone());
        }
        offered
    }

    /// Where the automatic components of `layer` belong, and the width the
    /// layer takes from them. `None` when the layer has none.
    fn aligned_layout(&self, layer: &Layer) -> Option<(Vec<(usize, Affine)>, Option<f64>)> {
        if !layer.shapes.iter().any(
            |shape| matches!(shape, Shape::Component { component } if component.automatic),
        ) {
            return None;
        }
        let master = layer.master;
        let mut offered: Vec<Anchor> = Vec::new();
        let mut placed = Vec::new();
        let mut pen = 0.0;
        let mut advanced = false;
        for (index, shape) in layer.shapes.iter().enumerate() {
            let Shape::Component { component } = shape else { continue };
            let Some(base) = self
                .rune_by_name(&component.base)
                .and_then(|rune| rune.master_layer(master))
            else {
                continue;
            };
            let base_anchors = self.offered_anchors_at(base, master, 1);
            let transform = if component.automatic {
                let linear = Affine { tx: 0.0, ty: 0.0, ..component.transform };
                // The first attachment point of the base that the components
                // before it offer a partner for.
                let attachment = base
                    .anchors
                    .iter()
                    .filter_map(|own| Some((own, own.name.strip_prefix('_')?)))
                    .find_map(|(own, name)| {
                        let target = offered.iter().find(|anchor| anchor.name == name)?;
                        Some((own.pos, target.pos))
                    });
                let at = match attachment {
                    Some((own, target)) => target.sub(linear.apply(own)),
                    None => {
                        let at = P::new(pen, 0.0);
                        pen += base.width;
                        advanced = true;
                        at
                    }
                };
                let transform = Affine { tx: at.x.round(), ty: at.y.round(), ..linear };
                placed.push((index, transform));
                transform
            } else {
                component.resolved_transform(base, layer)
            };
            for anchor in base_anchors {
                let pos = transform.apply(anchor.pos);
                match offered.iter_mut().find(|own| own.name == anchor.name) {
                    Some(own) => own.pos = pos,
                    None => offered.push(Anchor { pos, ..anchor }),
                }
            }
        }
        Some((placed, advanced.then_some(pen)))
    }

    /// Moves every automatic component onto the anchors of the components
    /// before it and gives its layer the width of its letters, so that a
    /// composite such as Aacute follows when A or the acute changes. Runs
    /// until composites of composites have settled; returns whether anything
    /// moved.
    pub fn align_components(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..8 {
            let mut updates = Vec::new();
            for (rune_index, rune) in self.runes.iter().enumerate() {
                for (layer_index, layer) in rune.layers.iter().enumerate() {
                    let Some((placed, width)) = self.aligned_layout(layer) else { continue };
                    let moved = placed.iter().any(|(index, transform)| {
                        matches!(&layer.shapes[*index], Shape::Component { component } if component.transform != *transform)
                    });
                    let widened = width.is_some_and(|width| width != layer.width);
                    if moved || widened {
                        updates.push((rune_index, layer_index, placed, width));
                    }
                }
            }
            if updates.is_empty() {
                break;
            }
            changed = true;
            for (rune_index, layer_index, placed, width) in updates {
                let layer = &mut self.runes[rune_index].layers[layer_index];
                for (index, transform) in placed {
                    if let Shape::Component { component } = &mut layer.shapes[index] {
                        component.transform = transform;
                    }
                }
                if let Some(width) = width {
                    layer.width = width;
                }
            }
        }
        changed
    }

    pub fn sorted_scripts(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .runes
            .iter()
            .map(|r| r.script.clone())
            .filter(|s| !s.is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn count_category(&self, category: Category) -> usize {
        self.runes.iter().filter(|r| r.category == category).count()
    }

    fn kerning_group_name(&self, rune: &str, left: bool) -> String {
        self.rune_by_name(rune)
            .map(|rune| {
                if left {
                    rune.left_group.clone()
                } else {
                    rune.right_group.clone()
                }
            })
            .unwrap_or_default()
    }

    /// Finds an entry with exactly these names and group flags.
    pub fn kerning_entry(
        &self,
        left: &str,
        right: &str,
        left_is_group: bool,
        right_is_group: bool,
    ) -> Option<&KerningPair> {
        self.kerning.iter().find(|pair| {
            pair.left == left
                && pair.right == right
                && pair.left_is_group == left_is_group
                && pair.right_is_group == right_is_group
        })
    }

    /// The entry that applies to a glyph pair. An exact glyph pair is an
    /// exception and wins over group pairs; the most specific group match wins
    /// next (glyph/group, group/glyph, group/group).
    pub fn kerning_entry_for(&self, left: &str, right: &str) -> Option<&KerningPair> {
        if let Some(pair) = self.kerning_entry(left, right, false, false) {
            return Some(pair);
        }
        let left_group = self.kerning_group_name(left, true);
        let right_group = self.kerning_group_name(right, false);
        if !right_group.is_empty() {
            if let Some(pair) = self.kerning_entry(left, &right_group, false, true) {
                return Some(pair);
            }
        }
        if !left_group.is_empty() {
            if let Some(pair) = self.kerning_entry(&left_group, right, true, false) {
                return Some(pair);
            }
        }
        if !left_group.is_empty() && !right_group.is_empty() {
            if let Some(pair) = self.kerning_entry(&left_group, &right_group, true, true) {
                return Some(pair);
            }
        }
        None
    }

    /// The kerning of a glyph pair: its pair or group value, otherwise the
    /// default kerning when both glyphs take it.
    pub fn kerning_value(&self, left: &str, right: &str) -> f64 {
        match self.kerning_entry_for(left, right) {
            Some(pair) => pair.value,
            None if self.default_kerning != 0.0
                && self.takes_default_kerning(left)
                && self.takes_default_kerning(right) =>
            {
                self.default_kerning
            }
            None => 0.0,
        }
    }

    /// Whether a glyph is kerned by the default kerning. Marks sit on other
    /// glyphs, separators such as the space and glyphs without width are not
    /// letters next to each other, so none of them take it.
    pub fn takes_default_kerning(&self, name: &str) -> bool {
        self.rune_by_name(name).is_some_and(Rune::takes_default_kerning)
    }

    /// Updates, inserts or removes one entry. Returns `true` when the font
    /// actually changed. Callers that need history snapshot first.
    ///
    /// Zero normally removes the entry. It is kept as an explicit exception
    /// when a broader group pair would otherwise apply, because "no kerning
    /// here" is a different statement than "use the group value". With a
    /// default kerning every zero is kept, since it overrides the default.
    pub fn set_kerning_entry(&mut self, entry: KerningPair) -> bool {
        let index = self.kerning.iter().position(|pair| pair.same_key(&entry));
        let redundant = entry.value == 0.0
            && self.default_kerning == 0.0
            && !self.overrides_group_kerning(&entry);
        match index {
            Some(index) if redundant => {
                self.kerning.remove(index);
                true
            }
            Some(index) if self.kerning[index].value == entry.value => false,
            Some(index) => {
                self.kerning[index].value = entry.value;
                true
            }
            None if redundant => false,
            None => {
                self.kerning.push(entry);
                true
            }
        }
    }

    /// Whether a less specific entry with a value applies to the same pair.
    fn overrides_group_kerning(&self, entry: &KerningPair) -> bool {
        let groups = |name: &str, is_group: bool, left: bool| {
            let mut names = vec![(name.to_string(), is_group)];
            if !is_group {
                let group = self.kerning_group_name(name, left);
                if !group.is_empty() {
                    names.push((group, true));
                }
            }
            names
        };
        let lefts = groups(&entry.left, entry.left_is_group, true);
        let rights = groups(&entry.right, entry.right_is_group, false);
        lefts.iter().any(|(left, left_group)| {
            rights.iter().any(|(right, right_group)| {
                (*left_group, *right_group) != (entry.left_is_group, entry.right_is_group)
                    && self
                        .kerning_entry(left, right, *left_group, *right_group)
                        .is_some_and(|pair| pair.value != 0.0)
            })
        })
    }

    pub fn remove_kerning_at(&mut self, index: usize) -> Option<KerningPair> {
        if index < self.kerning.len() {
            Some(self.kerning.remove(index))
        } else {
            None
        }
    }

    pub fn set_kerning(&mut self, left: &str, right: &str, value: f64) {
        self.set_kerning_entry(KerningPair::glyph(left, right, value));
    }

    fn resolve_metric_key(
        &self,
        rune_id: u64,
        master: usize,
        field: MetricField,
        stack: &mut Vec<u64>,
    ) -> Result<f64, MetricKeyError> {
        if stack.contains(&rune_id) {
            return Err(MetricKeyError::Cycle);
        }
        let rune = self
            .runes
            .iter()
            .find(|rune| rune.id == rune_id)
            .ok_or(MetricKeyError::UnknownTarget)?;
        let layer = rune
            .master_layer(master)
            .ok_or(MetricKeyError::UnknownTarget)?;
        let key = field.key(rune);
        if key.is_empty() {
            return Ok(self.metric_value(layer, master, field));
        }
        let key = MetricKey::parse(key)?;
        let target = self
            .rune_by_name(&key.target)
            .ok_or(MetricKeyError::UnknownTarget)?;
        stack.push(rune_id);
        let resolved = self.resolve_metric_key(target.id, master, field, stack);
        stack.pop();
        Ok(resolved? + key.offset)
    }

    /// Resolves a metric key for display: the value it produces, or why it
    /// cannot be resolved.
    pub fn metric_key_state(
        &self,
        rune_id: u64,
        master: usize,
        field: MetricField,
    ) -> Result<f64, MetricKeyError> {
        self.resolve_metric_key(rune_id, master, field, &mut Vec::new())
    }

    /// The current value of a metric. Sidebearings come from the outline.
    pub fn metric_value(&self, layer: &Layer, master: usize, field: MetricField) -> f64 {
        match field {
            MetricField::Width => layer.width,
            MetricField::Lsb => self.sidebearings(layer, master).0,
            MetricField::Rsb => self.sidebearings(layer, master).1,
        }
    }

    /// Applies all metric keys of every master layer. Invalid, unknown or cyclic
    /// keys are left untouched and reported.
    ///
    /// A sidebearing key moves the outline and thereby changes the advance, so
    /// the keys are applied in passes until nothing changes. A width key wins
    /// over a right sidebearing key on the same rune.
    pub fn apply_metric_keys(&mut self) -> MetricKeyReport {
        const MAX_PASSES: usize = 4;
        let mut changed = std::collections::HashSet::new();
        let mut unresolved = 0;
        for _ in 0..MAX_PASSES {
            let mut updates = Vec::new();
            unresolved = 0;
            for rune in &self.runes {
                if MetricField::ALL.iter().all(|field| field.key(rune).is_empty()) {
                    continue;
                }
                for layer in &rune.layers {
                    if layer.kind != LayerKind::Master {
                        continue;
                    }
                    for field in [MetricField::Lsb, MetricField::Rsb, MetricField::Width] {
                        if field.key(rune).is_empty()
                            || (field == MetricField::Rsb && !rune.width_key.trim().is_empty())
                        {
                            continue;
                        }
                        match self.metric_key_state(rune.id, layer.master, field) {
                            Ok(value) => {
                                let value = if field == MetricField::Width {
                                    value.max(0.0)
                                } else {
                                    value
                                };
                                let current = self.metric_value(layer, layer.master, field);
                                if (current - value).abs() > 1e-6 {
                                    updates.push((rune.id, layer.id, layer.master, field, value));
                                }
                            }
                            Err(_) => unresolved += 1,
                        }
                    }
                }
            }
            if updates.is_empty() {
                break;
            }
            for (rune_id, layer_id, master, field, value) in updates {
                changed.insert((rune_id, master, field as u8));
                self.set_layer_metric(rune_id, layer_id, field, value);
            }
        }
        MetricKeyReport {
            changed: changed.len(),
            unresolved,
        }
    }

    /// Sets one metric of one layer and keeps the opposite side where it is.
    pub fn set_layer_metric(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        field: MetricField,
        value: f64,
    ) -> bool {
        if field == MetricField::Lsb {
            return self.set_layer_lsb(rune_id, layer_id, value);
        }
        let Some(layer) = self
            .runes
            .iter()
            .find(|rune| rune.id == rune_id)
            .and_then(|rune| rune.layers.iter().find(|layer| layer.id == layer_id))
        else {
            return false;
        };
        let width = match field {
            MetricField::Rsb => {
                layer.width + value - self.metric_value(layer, layer.master, MetricField::Rsb)
            }
            _ => value,
        }
        .max(0.0);
        if (layer.width - width).abs() < 1e-9 {
            return false;
        }
        let Some(layer) = self
            .runes
            .iter_mut()
            .find(|rune| rune.id == rune_id)
            .and_then(|rune| rune.layers.iter_mut().find(|layer| layer.id == layer_id))
        else {
            return false;
        };
        layer.width = width;
        true
    }

    /// All layers of a rune that belong to the given master (master layer first,
    /// then the special layers associated with it).
    pub fn layers_for_master<'a>(&'a self, rune: &'a Rune, master: usize) -> Vec<&'a Layer> {
        rune.layers
            .iter()
            .filter(|l| l.master == master && l.kind != LayerKind::Background)
            .collect()
    }

    /// Ensures every rune has exactly one master layer per master and a
    /// background layer, and drops layers of removed masters.
    pub fn repair_layers(&mut self) {
        let master_count = self.masters.len();
        for i in 0..self.runes.len() {
            let missing: Vec<usize> = (0..master_count)
                .filter(|m| {
                    !self.runes[i]
                        .layers
                        .iter()
                        .any(|l| l.kind == LayerKind::Master && l.master == *m)
                })
                .collect();
            for m in missing {
                let name = self.masters[m].name.clone();
                let width = self.default_width();
                let id = self.take_id();
                let mut layer = Layer::new_master(id, &name, m, width);
                layer.id = id;
                self.runes[i].layers.push(layer);
            }
            self.runes[i].layers.retain(|l| l.master < master_count);
        }
    }

    /// Brings a font from outside (file, plug-in, import) into a state every
    /// editor function can rely on: unique identifiers and names, a fresh id
    /// counter, one master layer per master and matching axis coordinates.
    pub fn repair(&mut self) {
        let highest = self
            .masters
            .iter()
            .map(|master| master.id)
            .chain(self.instances.iter().map(|instance| instance.id))
            .chain(self.runes.iter().map(|rune| rune.id))
            .chain(
                self.runes
                    .iter()
                    .flat_map(|rune| rune.layers.iter().map(|layer| layer.id)),
            )
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(highest.saturating_add(1)).max(1);

        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        let mut damaged = Vec::new();
        for (index, rune) in self.runes.iter().enumerate() {
            let mut layer_ids = std::collections::HashSet::new();
            let id_ok = ids.insert(rune.id);
            let name_ok = !rune.name.trim().is_empty() && names.insert(rune.name.clone());
            let layers_ok = rune.layers.iter().all(|layer| layer_ids.insert(layer.id));
            if !(id_ok && name_ok && layers_ok) {
                damaged.push((index, id_ok, name_ok, layers_ok));
            }
        }
        for (index, id_ok, name_ok, layers_ok) in damaged {
            if !id_ok {
                self.runes[index].id = self.take_id();
            }
            if !name_ok {
                let name = self.runes[index].name.trim().to_string();
                let base = if name.is_empty() {
                    "rune".to_string()
                } else {
                    name
                };
                self.runes[index].name = self.unique_name(&base);
            }
            if !layers_ok {
                for layer in 0..self.runes[index].layers.len() {
                    let id = self.take_id();
                    self.runes[index].layers[layer].id = id;
                }
            }
        }

        let defaults: Vec<f64> = self.axes.custom.iter().map(|axis| axis.default).collect();
        for master in &mut self.masters {
            master.custom_axis_values.truncate(defaults.len());
            let known = master.custom_axis_values.len();
            master.custom_axis_values.extend(&defaults[known..]);
        }
        self.repair_layers();
    }

    /// Renames a rune together with everything that refers to it by name:
    /// components, kerning pairs, metric keys and feature code. Returns the
    /// name that was actually used, or `None` when nothing changed.
    pub fn rename_rune(&mut self, rune_id: u64, name: &str) -> Option<String> {
        let name: String = name.split_whitespace().collect();
        let index = self.runes.iter().position(|rune| rune.id == rune_id)?;
        let old = self.runes[index].name.clone();
        if name.is_empty() || name == old {
            return None;
        }
        let name = self.unique_name(&name);
        self.runes[index].name = name.clone();

        let uses = |shape: &Shape| matches!(shape, Shape::Component { component } if component.base == old);
        for index in 0..self.runes.len() {
            if self.runes[index]
                .layers
                .iter()
                .any(|layer| layer.shapes.iter().any(uses))
            {
                for layer in &mut self.runes[index].layers {
                    for shape in &mut layer.shapes {
                        if let Shape::Component { component } = shape {
                            if component.base == old {
                                component.base = name.clone();
                            }
                        }
                    }
                }
            }
            for field in MetricField::ALL {
                let Ok(key) = MetricKey::parse(field.key(&self.runes[index])) else {
                    continue;
                };
                if key.target != old {
                    continue;
                }
                let text = if key.offset == 0.0 {
                    format!("={name}")
                } else {
                    format!("={name}{:+}", key.offset)
                };
                let rune = &mut self.runes[index];
                match field {
                    MetricField::Width => rune.width_key = text,
                    MetricField::Lsb => rune.lsb_key = text,
                    MetricField::Rsb => rune.rsb_key = text,
                }
            }
        }
        if self.kerning.iter().any(|pair| {
            (!pair.left_is_group && pair.left == old) || (!pair.right_is_group && pair.right == old)
        }) {
            for pair in &mut self.kerning {
                if !pair.left_is_group && pair.left == old {
                    pair.left = name.clone();
                }
                if !pair.right_is_group && pair.right == old {
                    pair.right = name.clone();
                }
            }
        }
        for feature in &mut self.features {
            feature.code = rename_in_feature_code(&feature.code, &old, &name);
        }
        Some(name)
    }
}

// ---------------------------------------------------------------------------
// Master interpolation
// ---------------------------------------------------------------------------

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Replaces a glyph name in feature code. Class names, comments and keywords
/// that merely look like the glyph name stay untouched.
fn rename_in_feature_code(code: &str, old: &str, new: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "sub", "substitute", "by", "from", "pos", "position", "feature", "lookup", "script",
        "language", "ignore", "mark", "table", "include", "rsub", "enum", "anchor", "name",
    ];
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let mut out = String::with_capacity(code.len());
    for line in code.split_inclusive('\n') {
        let (text, comment) = line.split_at(line.find('#').unwrap_or(line.len()));
        let mut rest = text;
        let mut previous = ' ';
        while let Some(first) = rest.chars().next() {
            if !is_name(first) {
                out.push(first);
                previous = first;
                rest = &rest[first.len_utf8()..];
                continue;
            }
            let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let token = &rest[..end];
            let replace = token == old
                && previous != '@'
                && (previous == '\\' || !KEYWORDS.contains(&token));
            out.push_str(if replace { new } else { token });
            previous = 'x';
            rest = &rest[end..];
        }
        out.push_str(comment);
    }
    out
}

fn normalize_axis_tag(tag: &str) -> String {
    let tag: String = tag
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(4)
        .collect();
    if tag.is_empty() {
        "CSTM".to_string()
    } else {
        tag
    }
}

fn unique_axis_tag(base: &str, used: &[String]) -> String {
    let base = normalize_axis_tag(base);
    if !used.contains(&base) {
        return base;
    }
    for number in 2..10_000 {
        let suffix = number.to_string();
        let prefix: String = base.chars().take(4usize.saturating_sub(suffix.len())).collect();
        let candidate = format!("{prefix}{suffix}");
        if !used.contains(&candidate) {
            return candidate;
        }
    }
    base
}

fn mix_point(a: P, b: P, t: f64) -> P {
    P::new(mix(a.x, b.x, t), mix(a.y, b.y, t))
}

fn interpolation_error(rune: &Rune, reason: &'static str) -> String {
    format!("{}: {}", rune.name, crate::i18n::t(reason))
}

fn interpolate_layers(a: &Layer, b: &Layer, t: f64) -> Result<Layer, &'static str> {
    if a.shapes.len() != b.shapes.len() {
        return Err("shapes are not interpolation-compatible");
    }
    let mut shapes = Vec::with_capacity(a.shapes.len());
    for (a_shape, b_shape) in a.shapes.iter().zip(&b.shapes) {
        match (a_shape, b_shape) {
            (Shape::Path { path: a_path }, Shape::Path { path: b_path }) => {
                shapes.push(Shape::Path {
                    path: interpolate_path(a_path, b_path, t)?,
                });
            }
            (
                Shape::Component {
                    component: a_component,
                },
                Shape::Component {
                    component: b_component,
                },
            ) if a_component.base == b_component.base
                && a_component.semantic == b_component.semantic
                && a_component.anchor == b_component.anchor
                && a_component.parent_anchor == b_component.parent_anchor =>
            {
                shapes.push(Shape::Component {
                    component: Component {
                        base: a_component.base.clone(),
                        semantic: a_component.semantic,
                        anchor: a_component.anchor.clone(),
                        parent_anchor: a_component.parent_anchor.clone(),
                        automatic: a_component.automatic && b_component.automatic,
                        transform: Affine {
                            a: mix(a_component.transform.a, b_component.transform.a, t),
                            b: mix(a_component.transform.b, b_component.transform.b, t),
                            c: mix(a_component.transform.c, b_component.transform.c, t),
                            d: mix(a_component.transform.d, b_component.transform.d, t),
                            tx: mix(a_component.transform.tx, b_component.transform.tx, t),
                            ty: mix(a_component.transform.ty, b_component.transform.ty, t),
                        },
                    },
                });
            }
            (Shape::Component { .. }, Shape::Component { .. }) => {
                return Err("component bases differ");
            }
            _ => return Err("shapes are not interpolation-compatible"),
        }
    }
    // Anchors pair by name, their order carries no meaning. An anchor that only
    // one source has cannot be interpolated and must not block the outline.
    let anchors = a
        .anchors
        .iter()
        .filter_map(|anchor| {
            let other = b.anchors.iter().find(|other| other.name == anchor.name)?;
            Some(Anchor {
                name: anchor.name.clone(),
                pos: mix_point(anchor.pos, other.pos, t),
            })
        })
        .collect();

    let mut layer = a.clone();
    layer.id = 0;
    layer.name.clear();
    layer.associated_master = None;
    layer.condition = a.condition.clone();
    layer.width = mix(a.width, b.width, t);
    layer.lsb = mix(a.lsb, b.lsb, t);
    layer.shapes = shapes;
    layer.anchors = anchors;
    // Guides are construction aids; the intermediate master inherits the first
    // source's guides instead of trying to pair arbitrary guide lists.
    layer.guides = a.guides.clone();
    if a.hints.len() == b.hints.len()
        && a.hints.iter().zip(&b.hints).all(|(a, b)| a.axis == b.axis)
    {
        for (hint, other) in layer.hints.iter_mut().zip(&b.hints) {
            hint.position = mix(hint.position, other.position, t);
            hint.width = mix(hint.width, other.width, t);
        }
    }
    layer.background = None;
    layer.mask = false;
    Ok(layer)
}

fn interpolate_path(a: &RPath, b: &RPath, t: f64) -> Result<RPath, &'static str> {
    if a.nodes.len() != b.nodes.len() {
        return Err("path node counts differ");
    }
    if a.closed != b.closed {
        return Err("path open/closed state differs");
    }
    let nodes = a
        .nodes
        .iter()
        .zip(&b.nodes)
        .map(|(a_node, b_node)| Node {
            pos: mix_point(a_node.pos, b_node.pos, t),
            hin: mix_point(a_node.hin, b_node.hin, t),
            hout: mix_point(a_node.hout, b_node.hout, t),
            smooth: a_node.smooth && b_node.smooth,
        })
        .collect();
    Ok(RPath {
        nodes,
        closed: a.closed,
    })
}

// ---------------------------------------------------------------------------
// Document wrapper
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentParseError {
    Damaged(String),
    WrongFormat,
    MissingFormat,
    MissingVersion,
    FutureVersion(u64),
    UnsupportedVersion(u32),
    NoMasters,
}

impl std::fmt::Display for DocumentParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::t;
        let text = match self {
            Self::Damaged(detail) => {
                crate::tr!("The document is damaged or incomplete: {}", detail)
            }
            Self::WrongFormat => t("This file is not a Runes document.").to_string(),
            Self::MissingFormat => t("The file has no Runes format marker.").to_string(),
            Self::MissingVersion => t("The file has no Runes format version.").to_string(),
            Self::FutureVersion(version) => crate::tr!(
                "This document was created with a newer version of Runes (file format {}).",
                version
            ),
            Self::UnsupportedVersion(version) => {
                crate::tr!("The file uses an unsupported Runes format version ({}).", version)
            }
            Self::NoMasters => t("The document does not contain a valid master.").to_string(),
        };
        f.write_str(&text)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentFile {
    pub format: String,
    pub format_version: u32,
    /// Master selected when the project was saved. Older files default to the
    /// first master; the value is clamped while opening if the master list is
    /// shorter than the stored index.
    #[serde(default)]
    pub active_master: usize,
    pub font: Font,
}

impl DocumentFile {
    pub fn wrap(font: Font) -> Self {
        Self::wrap_document(font, 0)
    }

    pub fn wrap_document(font: Font, active_master: usize) -> Self {
        Self {
            format: "runes-document".to_string(),
            format_version: FORMAT_VERSION,
            active_master,
            font,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Parses the container header before the font body. This keeps a future
    /// version error understandable even when that version changed the shape
    /// of the font payload.
    pub fn parse(text: &str) -> Result<Self, DocumentParseError> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| DocumentParseError::Damaged(error.to_string()))?;
        let object = value
            .as_object()
            .ok_or_else(|| DocumentParseError::Damaged("top-level JSON is not an object".into()))?;
        match object.get("format") {
            Some(serde_json::Value::String(format)) if format == "runes-document" => {}
            Some(_) => return Err(DocumentParseError::WrongFormat),
            None => return Err(DocumentParseError::MissingFormat),
        }
        let version = object
            .get("format_version")
            .ok_or(DocumentParseError::MissingVersion)?
            .as_u64()
            .ok_or_else(|| {
                DocumentParseError::Damaged("format_version is not an integer".into())
            })?;
        if version > FORMAT_VERSION as u64 {
            return Err(DocumentParseError::FutureVersion(version));
        }
        if version == 0 {
            return Err(DocumentParseError::UnsupportedVersion(0));
        }
        let file: DocumentFile = serde_json::from_value(value)
            .map_err(|error| DocumentParseError::Damaged(error.to_string()))?;
        if file.font.masters.is_empty() {
            return Err(DocumentParseError::NoMasters);
        }
        if !file.font.units_per_em.is_finite() || file.font.units_per_em <= 0.0 {
            return Err(DocumentParseError::Damaged(
                "units_per_em must be a positive finite number".into(),
            ));
        }
        Ok(file)
    }

    pub fn from_json(text: &str) -> Result<Font, String> {
        Self::parse(text)
            .map(|file| file.font)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_bbox() {
        let path = RPath::rectangle(10.0, -20.0, 100.0, 50.0);
        let (min, max) = path.bbox().unwrap();
        assert_eq!(min, P::new(10.0, -20.0));
        assert_eq!(max, P::new(110.0, 30.0));
    }

    #[test]
    fn ellipse_is_round() {
        let path = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
        assert_eq!(path.nodes.len(), 4);
        let right = path.nodes[1].pos;
        assert!(right.x > 99.0);
        let area = path.signed_area().abs();
        assert!(
            (area - std::f64::consts::PI * 10_000.0).abs() < 10.0,
            "{area}"
        );
    }

    #[test]
    fn reverse_direction_preserves_closed_geometry_and_start_node() {
        let mut path = RPath::ellipse(0.0, 0.0, 120.0, 80.0);
        let before = path.clone();
        let area = path.signed_area();
        let start = path.nodes[0].pos;
        let last = path.nodes[path.nodes.len() - 1].pos;
        path.reverse_direction();
        assert_eq!(path.nodes[0].pos, start, "closed start node stays put");
        assert_eq!(path.nodes[1].pos, last, "the contour now runs backwards");
        assert!((area + path.signed_area()).abs() < 1e-6);
        assert!(path.closed);
        assert!(shape_is_preserved(&before, &path));
        assert_eq!(
            (0..before.nodes.len())
                .map(|index| before.direction_reversed_index(index).unwrap())
                .collect::<Vec<_>>(),
            vec![0, 3, 2, 1]
        );
    }

    #[test]
    fn reverse_direction_swaps_open_endpoints_without_moving_curves() {
        let mut path = RPath::new(
            vec![
                Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(30.0, 0.0)),
                Node::curve(
                    P::new(100.0, 0.0),
                    P::new(-20.0, 30.0),
                    P::new(20.0, 30.0),
                ),
                Node::curve(P::new(200.0, 0.0), P::new(-30.0, 0.0), P::ZERO),
            ],
            false,
        );
        let before = path.clone();
        let start = path.nodes[0].pos;
        let end = path.nodes[2].pos;
        path.reverse_direction();
        assert!(!path.closed);
        assert_eq!(path.nodes[0].pos, end);
        assert_eq!(path.nodes[2].pos, start);
        assert_eq!(
            (0..3)
                .map(|index| before.direction_reversed_index(index).unwrap())
                .collect::<Vec<_>>(),
            vec![2, 1, 0]
        );
        assert!(shape_is_preserved(&before, &path));
    }

    #[test]
    fn reverse_direction_needs_a_real_contour() {
        let mut single = RPath::new(vec![Node::corner(0.0, 0.0)], false);
        assert!(!single.can_reverse_direction());
        let before = single.clone();
        single.reverse_direction();
        assert_eq!(single, before);

        let mut two_closed = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)],
            true,
        );
        assert!(!two_closed.can_reverse_direction());
        let before = two_closed.clone();
        two_closed.reverse_direction();
        assert_eq!(two_closed, before);

        let mut two_open = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)],
            false,
        );
        assert!(two_open.can_reverse_direction());
        two_open.reverse_direction();
        assert_eq!(two_open.nodes[0].pos, P::new(100.0, 0.0));

        let closed = RPath::rectangle(0.0, 0.0, 10.0, 10.0);
        assert!(closed.can_reverse_direction());
    }

    #[test]
    fn reverse_flips_area_sign() {
        let mut path = RPath::rectangle(0.0, 0.0, 10.0, 10.0);
        let before = path.signed_area();
        path.reverse();
        assert!((before + path.signed_area()).abs() < 1e-6);
        let (min, max) = path.bbox().unwrap();
        assert_eq!(min, P::new(0.0, 0.0));
        assert_eq!(max, P::new(10.0, 10.0));
    }

    #[test]
    fn affine_composition() {
        let m = Affine::translate(10.0, 0.0).mul(Affine::scale(2.0, 2.0));
        assert_eq!(m.apply(P::new(1.0, 1.0)), P::new(12.0, 2.0));
    }

    #[test]
    fn add_extremes_splits_at_vertical_bounds() {
        let mut path = RPath::new(
            vec![
                Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(0.0, 100.0)),
                Node::curve(P::new(100.0, 0.0), P::new(0.0, 100.0), P::ZERO),
            ],
            false,
        );
        let before = path.clone();
        let top = path.point_at(0, 1, 0.5);
        assert_eq!(path.add_extremes(0.0), 1);
        assert_eq!(path.nodes.len(), 3);
        let inserted = &path.nodes[1];
        assert!((inserted.pos.x - top.x).abs() < 1e-9);
        assert!((inserted.pos.y - top.y).abs() < 1e-9);
        assert!(inserted.smooth);
        assert!(inserted.hin.y.abs() < 1e-9 && inserted.hout.y.abs() < 1e-9);
        assert!(inserted.hin.x < 0.0 && inserted.hout.x > 0.0);
        assert!(shape_is_preserved(&before, &path));
    }

    #[test]
    fn add_extremes_inserts_all_bounds_in_one_segment() {
        let mut path = RPath::new(
            vec![
                Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(200.0, 0.0)),
                Node::curve(P::new(100.0, 100.0), P::new(-100.0, 100.0), P::ZERO),
            ],
            false,
        );
        let before = path.clone();
        let inserted = path.add_extremes(0.0);
        assert_eq!(inserted, 3);
        assert_eq!(path.nodes.len(), 5);
        for node in &path.nodes[1..4] {
            assert!(node.smooth);
        }
        assert!(shape_is_preserved(&before, &path));
    }

    /// Checks that every sampled point of `after` lies on the densely sampled
    /// `before` curve. Splitting may only redistribute control points, never
    /// move the outline.
    fn shape_is_preserved(before: &RPath, after: &RPath) -> bool {
        let mut samples = Vec::new();
        for (from, to) in before.segments() {
            for i in 0..=4000 {
                samples.push(before.point_at(from, to, i as f64 / 4000.0));
            }
        }
        for (from, to) in after.segments() {
            for i in 0..=64 {
                let point = after.point_at(from, to, i as f64 / 64.0);
                let nearest = samples
                    .iter()
                    .map(|sample| sample.dist(point))
                    .fold(f64::INFINITY, f64::min);
                if nearest > 0.25 {
                    return false;
                }
            }
        }
        true
    }

    #[test]
    fn make_first_rotates_closed_contours_only() {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(100.0, 0.0),
                Node::corner(100.0, 100.0),
                Node::corner(0.0, 100.0),
            ],
            true,
        );
        assert!(path.make_first(2));
        assert_eq!(path.nodes[0].pos, P::new(100.0, 100.0));
        assert_eq!(path.nodes[1].pos, P::new(0.0, 100.0));
        assert_eq!(path.nodes[3].pos, P::new(100.0, 0.0));
        assert!(!path.make_first(0));
        assert!(!path.make_first(99));

        let mut open = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(10.0, 10.0)],
            false,
        );
        assert!(!open.make_first(1));
        assert_eq!(open.nodes[0].pos, P::new(0.0, 0.0));
    }

    #[test]
    fn force_extremes_splits_short_curves() {
        let mut path = RPath::new(
            vec![
                Node::curve(P::new(100.0, 100.0), P::ZERO, P::new(0.0, 0.3)),
                Node::curve(P::new(100.6, 100.0), P::new(0.0, 0.3), P::ZERO),
            ],
            false,
        );
        let mut forced = path.clone();
        assert_eq!(path.add_extremes(2.0), 0);
        assert_eq!(path.nodes.len(), 2);
        assert_eq!(forced.add_extremes(0.0), 1);
        assert_eq!(forced.nodes.len(), 3);
        assert!(shape_is_preserved(&path, &forced));
    }

    #[test]
    fn fit_curve_smooths_closed_contours_without_moving_nodes() {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(100.0, 0.0),
                Node::corner(100.0, 100.0),
                Node::corner(0.0, 100.0),
            ],
            true,
        );
        let positions: Vec<P> = path.nodes.iter().map(|node| node.pos).collect();
        let changed = path.fit_curve_segments(&[0, 1, 2, 3]);
        assert_eq!(changed, 4, "every selected segment is fitted");
        assert!(path.closed, "fit curve never opens or closes a path");
        assert_eq!(
            path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
            positions,
            "on-curve positions stay exactly where they were"
        );
        for node in &path.nodes {
            assert!(node.smooth);
            assert!(!node.hin.is_zero() && !node.hout.is_zero());
        }
        for (from, to) in path.segments() {
            for step in 0..=8 {
                let point = path.point_at(from, to, step as f64 / 8.0);
                let distance = distance_to_polyline(point, &positions, true);
                assert!(
                    distance < 20.0,
                    "fitted curve stays near the square: {distance}"
                );
            }
        }
    }

    #[test]
    fn fit_curve_on_an_open_path_keeps_the_endpoints() {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(40.0, 60.0),
                Node::corner(100.0, 50.0),
                Node::corner(140.0, 0.0),
            ],
            false,
        );
        let positions: Vec<P> = path.nodes.iter().map(|node| node.pos).collect();
        let changed = path.fit_curve_segments(&[0, 1, 2, 3]);
        assert_eq!(changed, 3);
        assert!(!path.closed);
        assert_eq!(path.point_at(0, 1, 0.0), positions[0]);
        assert_eq!(path.point_at(2, 3, 1.0), positions[3]);
        assert_eq!(
            path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
            positions
        );
        assert!(path.nodes[0].hin.is_zero() && path.nodes[3].hout.is_zero());
        assert!(!path.nodes[0].hout.is_zero() && !path.nodes[3].hin.is_zero());
        assert!(!path.nodes[0].smooth && !path.nodes[3].smooth);
        assert!(path.nodes[1].smooth && path.nodes[2].smooth);
    }

    #[test]
    fn fit_curve_only_changes_selected_segments_including_the_closed_seam() {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(100.0, 0.0),
                Node::corner(120.0, 80.0),
                Node::corner(50.0, 120.0),
                Node::corner(-20.0, 70.0),
            ],
            true,
        );
        let changed = path.fit_curve_segments(&[4, 0]);
        assert_eq!(changed, 1, "the selected seam segment is fitted");
        assert!(!path.nodes[4].hout.is_zero());
        assert!(!path.nodes[0].hin.is_zero());
        assert!(
            path.nodes[0].hout.is_zero(),
            "unselected segments keep their handles"
        );
        assert!(path.nodes[1].hin.is_zero());
        assert!(path.nodes[4].hin.is_zero());
    }

    #[test]
    fn fit_curve_is_a_noop_for_short_straight_or_thin_selections() {
        let mut short = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)],
            false,
        );
        let before = short.clone();
        assert_eq!(short.fit_curve_segments(&[0, 1]), 0);
        assert_eq!(short, before, "fewer than three nodes never changes");

        let mut line = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(50.0, 0.0),
                Node::corner(100.0, 0.0),
            ],
            false,
        );
        let before = line.clone();
        assert_eq!(line.fit_curve_segments(&[0, 1, 2]), 0);
        assert_eq!(line, before, "collinear points stay a straight line");

        let mut square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let before = square.clone();
        assert_eq!(square.fit_curve_segments(&[0]), 0);
        assert_eq!(square, before, "one node does not select a segment");
    }

    fn distance_to_polyline(point: P, points: &[P], closed: bool) -> f64 {
        let count = points.len();
        let segments = if closed {
            count
        } else {
            count.saturating_sub(1)
        };
        (0..segments)
            .map(|index| distance_to_segment(point, points[index], points[(index + 1) % count]))
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn add_extremes_ignores_straight_outlines() {
        let mut path = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        assert_eq!(path.add_extremes(0.0), 0);
        assert_eq!(path.nodes.len(), 4);
    }

    #[test]
    fn kerning_resolves_exceptions_before_groups() {
        let mut font = Font::new("Kerning Test");
        let t = font.take_id();
        font.add_rune(Rune::new(t, "T", Some(84)));
        let o = font.take_id();
        font.add_rune(Rune::new(o, "o", Some(111)));
        font.set_kerning_entry(KerningPair::glyph("T", "o", -60.0));
        font.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0));

        font.runes.iter_mut().find(|r| r.name == "T").unwrap().left_group = "Round".into();
        font.runes.iter_mut().find(|r| r.name == "o").unwrap().right_group = "Round".into();

        assert_eq!(
            font.kerning_value("T", "o"),
            -60.0,
            "a glyph pair is an exception and wins"
        );
        assert!(!font.kerning_entry_for("T", "o").unwrap().is_group());

        // Zero is an exception of its own while a group pair applies.
        assert!(font.set_kerning_entry(KerningPair::glyph("T", "o", 0.0)));
        assert_eq!(font.kerning_value("T", "o"), 0.0);
        assert!(!font.kerning_entry_for("T", "o").unwrap().is_group());

        // Removing the exception brings the group pair back.
        let index = font
            .kerning
            .iter()
            .position(|pair| !pair.is_group())
            .unwrap();
        assert!(font.remove_kerning_at(index).is_some());
        assert_eq!(font.kerning_value("T", "o"), -40.0);
        assert!(font.kerning_entry_for("T", "o").unwrap().is_group());

        // A glyph/group pair is more specific than the group/group pair.
        font.set_kerning_entry(KerningPair {
            left: "T".into(),
            right: "Round".into(),
            value: -25.0,
            left_is_group: false,
            right_is_group: true,
        });
        assert_eq!(font.kerning_value("T", "o"), -25.0);
        let index = font
            .kerning
            .iter()
            .position(|pair| pair.left == "T" && pair.right == "Round")
            .unwrap();
        font.remove_kerning_at(index);

        // A group/glyph pair is likewise more specific.
        font.set_kerning_entry(KerningPair {
            left: "Round".into(),
            right: "o".into(),
            value: -15.0,
            left_is_group: true,
            right_is_group: false,
        });
        assert_eq!(font.kerning_value("T", "o"), -15.0);

        let mut other = Rune::new(font.take_id(), "A", Some(65));
        other.left_group = "Round".into();
        font.add_rune(other);
        assert_eq!(font.kerning_value("A", "o"), -15.0);
        assert_eq!(font.kerning_value("A", "A"), 0.0);
    }

    #[test]
    fn default_kerning_fills_pairs_without_a_rule_but_not_marks_or_spaces() {
        let mut font = Font::new("Default");
        for (name, category) in [
            ("T", Category::Letter),
            ("o", Category::Letter),
            ("A", Category::Letter),
            ("space", Category::Separator),
            ("acutecomb", Category::Mark),
            ("blank", Category::Letter),
        ] {
            let mut rune = Rune::new(font.take_id(), name, None);
            rune.category = category;
            font.add_rune(rune);
        }
        font.runes.iter_mut().find(|r| r.name == "blank").unwrap().layers[0].width = 0.0;
        font.runes.iter_mut().find(|r| r.name == "o").unwrap().right_group = "Round".into();
        font.set_kerning("T", "o", -60.0);
        font.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0));
        font.runes.iter_mut().find(|r| r.name == "A").unwrap().left_group = "Round".into();

        // Without a default nothing changes.
        assert_eq!(font.kerning_value("o", "T"), 0.0);
        font.default_kerning = -10.0;
        assert_eq!(font.kerning_value("o", "T"), -10.0, "no rule: the default");
        assert_eq!(font.kerning_value("T", "o"), -60.0, "the pair wins");
        assert_eq!(font.kerning_value("A", "o"), -40.0, "the group wins");
        for other in ["space", "acutecomb", "blank", "missing"] {
            assert_eq!(font.kerning_value("T", other), 0.0, "{other}");
            assert_eq!(font.kerning_value(other, "T"), 0.0, "{other}");
        }

        // A zero pair is kept and switches the default off for that pair.
        font.set_kerning("o", "T", 0.0);
        assert!(font.kerning_entry("o", "T", false, false).is_some());
        assert_eq!(font.kerning_value("o", "T"), 0.0);

        // Stored only when set; older files load with 0.
        let json = serde_json::to_value(&font).unwrap();
        assert_eq!(json.get("default_kerning"), Some(&serde_json::json!(-10.0)));
        let mut map = json.as_object().unwrap().clone();
        map.remove("default_kerning");
        let old: Font = serde_json::from_value(serde_json::Value::Object(map)).unwrap();
        assert_eq!(old.default_kerning, 0.0);
        assert!(serde_json::to_value(&old).unwrap().get("default_kerning").is_none());
    }

    #[test]
    fn kerning_group_flags_are_optional_in_the_file() {
        let old: KerningPair =
            serde_json::from_str(r#"{"left":"A","right":"V","value":-80}"#).unwrap();
        assert!(!old.left_is_group && !old.right_is_group);
        assert!(!old.is_group());

        let group = KerningPair::group_pair("Round", "Round", -40.0);
        let json = serde_json::to_value(&group).unwrap();
        assert_eq!(json.get("leftIsGroup"), Some(&serde_json::Value::Bool(true)));
        let loaded: KerningPair = serde_json::from_value(json).unwrap();
        assert_eq!(loaded, group);

        let glyph = KerningPair::glyph("A", "V", -80.0);
        let json = serde_json::to_value(&glyph).unwrap();
        assert!(json.get("leftIsGroup").is_none());
        assert!(json.get("rightIsGroup").is_none());
    }

    #[test]
    fn vertical_metric_accessors_cover_all_master_fields_and_roundtrip() {
        let mut master = Master::regular(1);
        for (index, metric) in VerticalMetric::ALL.into_iter().enumerate() {
            let value = 300.0 + index as f64 * 25.0;
            metric.set(&mut master, value);
            assert_eq!(metric.value(&master), value);
        }
        // Keys are stored and labels shown: each must name one metric.
        let keys: std::collections::HashSet<_> = VerticalMetric::ALL.iter().map(|m| m.key()).collect();
        let labels: std::collections::HashSet<_> = VerticalMetric::ALL.iter().map(|m| m.label()).collect();
        assert!(!keys.contains("") && !labels.contains(""));
        assert_eq!((keys.len(), labels.len()), (VerticalMetric::ALL.len(), VerticalMetric::ALL.len()));
        let loaded: Master = serde_json::from_value(serde_json::to_value(&master).unwrap()).unwrap();
        assert_eq!(loaded, master);
    }

    #[test]
    fn font_info_fields_roundtrip_and_version_one_files_migrate() {
        let mut font = Font::new("Test");
        font.export_settings.family_name = "Export Sans".to_string();
        font.export_settings.style_name = "Book".to_string();
        font.export_settings.include_metadata = false;
        font.export_settings.decimals = 3;
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: "sub f i by fi;".to_string(),
        });
        font.custom_parameters.push(CustomParameter {
            name: "vendorID".to_string(),
            value: "RNES".to_string(),
        });

        let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
        assert!(json.contains("\"format_version\": 4"));
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.export_settings, font.export_settings);
        assert_eq!(loaded.features, font.features);
        assert_eq!(loaded.custom_parameters, font.custom_parameters);

        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["format_version"] = serde_json::json!(1);
        let old_font = old["font"].as_object_mut().unwrap();
        old_font.remove("export_settings");
        old_font.remove("features");
        let migrated = DocumentFile::from_json(&old.to_string()).unwrap();
        assert_eq!(migrated.export_settings, ExportSettings::default());
        assert!(migrated.features.is_empty());
        assert_eq!(migrated.custom_parameters.len(), 1);

        let mut version_two: serde_json::Value = serde_json::from_str(&json).unwrap();
        version_two["format_version"] = serde_json::json!(2);
        for master in version_two["font"]["masters"].as_array_mut().unwrap() {
            master.as_object_mut().unwrap().remove("custom_axis_values");
        }
        let migrated = DocumentFile::from_json(&version_two.to_string()).unwrap();
        assert!(migrated
            .masters
            .iter()
            .all(|master| master.custom_axis_values.is_empty()));

        assert!(FontFeature {
            tag: "liga".to_string(),
            code: String::new()
        }
        .is_valid_tag());
        assert!(!FontFeature {
            tag: "toolong".to_string(),
            code: String::new()
        }
        .is_valid_tag());
    }

    #[test]
    fn master_management_adds_duplicates_removes_reorders_and_roundtrips() {
        let mut font = crate::demo::build_demo_font();
        let regular_width = font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width;
        let regular_shapes = font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .shapes
            .len();

        let blank = font.add_master();
        assert_eq!(font.masters.len(), 2);
        assert_eq!(font.master_order.len(), 2);
        assert_eq!(font.masters[blank].name, "Master");
        for rune in &font.runes {
            let layers: Vec<&Layer> = rune
                .layers
                .iter()
                .filter(|layer| layer.kind == LayerKind::Master && layer.master == blank)
                .collect();
            assert_eq!(layers.len(), 1, "one master layer for {}", rune.name);
            assert!(layers[0].shapes.is_empty(), "a new master starts empty");
        }

        let duplicate = font.duplicate_master(0).expect("duplicate regular");
        assert_eq!(font.masters.len(), 3);
        assert_eq!(font.masters[duplicate].name, "Regular copy");
        let copied = font
            .rune_by_name("A")
            .unwrap()
            .master_layer(duplicate)
            .unwrap();
        assert_eq!(copied.shapes.len(), regular_shapes);
        assert_eq!(copied.width, regular_width);

        if let Some(layer) = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(duplicate))
        {
            layer.width = 777.0;
        }
        assert_eq!(
            font.rune_by_name("A")
                .unwrap()
                .master_layer(0)
                .unwrap()
                .width,
            regular_width,
            "duplicated layers are independent"
        );

        let duplicate_id = font.masters[duplicate].id;
        assert!(font.move_master(duplicate, 0));
        assert_eq!(font.masters[0].id, duplicate_id);
        assert_eq!(font.master_order[0], duplicate_id);
        assert_eq!(
            font.rune_by_name("A")
                .unwrap()
                .master_layer(0)
                .unwrap()
                .width,
            777.0,
            "layer references follow the reordered master"
        );

        let removed_id = font.masters[1].id;
        assert!(font.remove_master(1));
        assert_eq!(font.masters.len(), 2);
        assert!(font.master_index_by_id(removed_id).is_none());
        assert_eq!(font.master_order.len(), 2);
        for rune in &font.runes {
            assert!(rune.layers.iter().all(|layer| layer.master < 2));
            assert!(rune.master_layer(0).is_some());
            assert!(rune.master_layer(1).is_some());
        }

        let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.masters.len(), 2);
        assert_eq!(loaded.master_order.len(), 2);
        assert_eq!(loaded.masters[0].id, duplicate_id);
        assert_eq!(loaded.masters[0].name, "Regular copy");
        assert!(loaded.runes.iter().all(|rune| {
            rune.master_layer(0).is_some() && rune.master_layer(1).is_some()
        }));

        let mut single = Font::new("Single");
        assert!(!single.remove_master(0), "the last master stays");
    }

    #[test]
    fn interpolation_blends_geometry_metrics_anchors_and_roundtrips() {
        let mut font = crate::demo::build_demo_font();
        let regular_width = font
            .rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width;
        let regular_ascender = font.masters[0].ascender;
        let regular_x = match &font.rune_by_name("A").unwrap().master_layer(0).unwrap().shapes[0]
        {
            Shape::Path { path } => path.nodes[0].pos.x,
            Shape::Component { .. } => panic!("demo A starts with a path"),
        };

        let duplicate = font.duplicate_master(0).expect("duplicate regular");
        font.masters[duplicate].name = "Bold".to_string();
        font.masters[duplicate].weight = 700.0;
        font.masters[duplicate].ascender = 800.0;
        font.sync_master_layer_names(duplicate);
        {
            let source = font
                .runes
                .iter_mut()
                .find(|rune| rune.name == "A")
                .and_then(|rune| rune.master_layer_mut(0))
                .unwrap();
            source.anchors.push(Anchor {
                name: "top".to_string(),
                pos: P::new(120.0, 600.0),
            });
            let target = font
                .runes
                .iter_mut()
                .find(|rune| rune.name == "A")
                .and_then(|rune| rune.master_layer_mut(duplicate))
                .unwrap();
            target.width = regular_width + 60.0;
            if let Some(Shape::Path { path }) = target.shapes.first_mut() {
                for node in &mut path.nodes {
                    node.pos.x += 100.0;
                }
            }
            target.anchors.push(Anchor {
                name: "top".to_string(),
                pos: P::new(220.0, 700.0),
            });
        }

        let intermediate = font
            .interpolate_master(0, duplicate, 0.5, "Semi Bold")
            .expect("interpolate masters");
        assert_eq!(font.masters.len(), 3);
        assert_eq!(font.masters[intermediate].name, "Semi Bold");
        assert_eq!(font.masters[intermediate].weight, 550.0);
        assert_eq!(
            font.masters[intermediate].ascender,
            (regular_ascender + 800.0) * 0.5
        );
        let layer = font
            .rune_by_name("A")
            .unwrap()
            .master_layer(intermediate)
            .unwrap();
        assert_eq!(layer.master, intermediate);
        assert_eq!(layer.name, "Semi Bold");
        assert_eq!(layer.width, regular_width + 30.0);
        match &layer.shapes[0] {
            Shape::Path { path } => assert_eq!(path.nodes[0].pos.x, regular_x + 50.0),
            Shape::Component { .. } => panic!("interpolated A should keep its path"),
        }
        assert_eq!(layer.anchors[0].pos, P::new(170.0, 650.0));

        let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.masters.len(), 3);
        assert_eq!(loaded.masters[intermediate].name, "Semi Bold");
        let loaded_layer = loaded
            .rune_by_name("A")
            .unwrap()
            .master_layer(intermediate)
            .unwrap();
        assert_eq!(loaded_layer.width, regular_width + 30.0);
        assert_eq!(loaded_layer.anchors[0].pos, P::new(170.0, 650.0));
    }

    #[test]
    fn interpolation_rejects_incompatible_layers_without_changing_the_font() {
        let mut font = crate::demo::build_demo_font();
        let duplicate = font.duplicate_master(0).expect("duplicate regular");
        if let Some(Shape::Path { path }) = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(duplicate))
            .and_then(|layer| layer.shapes.first_mut())
        {
            path.nodes.push(Node::corner(640.0, 0.0));
        }
        let masters_before = font.masters.len();
        let next_id_before = font.next_id;
        let layers_before = font.rune_by_name("A").unwrap().layers.len();

        let error = font
            .interpolate_master(0, duplicate, 0.5, "Broken")
            .expect_err("incompatible node counts must fail");
        assert!(error.contains('A'), "error names the rune: {error}");
        assert_eq!(font.masters.len(), masters_before);
        assert_eq!(font.next_id, next_id_before);
        assert_eq!(
            font.rune_by_name("A").unwrap().layers.len(),
            layers_before
        );
        assert!(font.interpolate_master(0, 0, 0.5, "Nope").is_err());
    }

    #[test]
    fn variable_space_normalizes_axes_instances_and_roundtrips() {
        let mut font = crate::demo::build_demo_font();
        let axis = font.add_custom_axis();
        font.axes.custom[axis].tag = " opsz ".to_string();
        font.axes.custom[axis].name = "Optical size".to_string();
        font.axes.custom[axis].min = 200.0;
        font.axes.custom[axis].default = -5.0;
        font.axes.custom[axis].max = 100.0;

        let text = font.add_instance();
        font.instances[text].name = "Text".to_string();
        font.instances[text].weight = 400.0;
        font.instances[text].width = 100.0;
        font.instances[text].axes[axis] = 500.0;
        font.instances[text].id = 0;
        let display = font.duplicate_instance(text).expect("duplicate instance");
        font.instances[display].name = "Display".to_string();
        font.instances[display].weight = 700.0;
        font.instances[display].axes[axis] = 500.0;

        font.normalize_variable_space();
        assert_eq!(font.axes.custom[axis].tag, "opsz");
        assert_eq!(font.axes.custom[axis].name, "Optical size");
        assert_eq!(font.axes.custom[axis].min, 100.0);
        assert_eq!(font.axes.custom[axis].max, 200.0);
        assert_eq!(font.axes.custom[axis].default, 100.0);
        assert!(font.instances[text].id > 0);
        assert_eq!(font.instances[text].axes, vec![200.0]);
        assert_eq!(font.instances[display].axes, vec![200.0]);
        assert_eq!(font.instances[display].name, "Display");

        let file = DocumentFile::wrap(font.clone());
        assert_eq!(file.format_version, FORMAT_VERSION);
        let json = file.to_json().unwrap();
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.axes, font.axes);
        assert_eq!(loaded.instances, font.instances);

        assert!(font.remove_custom_axis(axis));
        assert!(font.instances.iter().all(|instance| instance.axes.is_empty()));

        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["format_version"] = serde_json::json!(1);
        let old_font = old["font"].as_object_mut().unwrap();
        old_font.remove("axes");
        old_font.remove("instances");
        let migrated = DocumentFile::from_json(&old.to_string()).unwrap();
        assert_eq!(migrated.axes, Axes::default());
        assert!(migrated.instances.is_empty());
    }

    #[test]
    fn current_format_roundtrips_master_axis_positions_and_legacy_defaults() {
        let mut font = crate::demo::build_demo_font();
        let axis = font.add_custom_axis();
        font.axes.custom[axis].tag = "opsz".to_string();
        font.axes.custom[axis].name = "Optical size".to_string();
        font.axes.custom[axis].min = 0.0;
        font.axes.custom[axis].default = 0.0;
        font.axes.custom[axis].max = 144.0;
        font.masters[0].custom_axis_values[axis] = 12.0;
        let bold = font.duplicate_master(0).expect("second master");
        font.masters[bold].name = "Bold".to_string();
        font.masters[bold].weight = 700.0;
        font.masters[bold].custom_axis_values[axis] = 72.0;
        let instance = font.add_instance();
        font.instances[instance].name = "Display".to_string();
        font.instances[instance].weight = 700.0;
        font.instances[instance].axes[axis] = 72.0;
        font.normalize_variable_space();

        let file = DocumentFile::wrap(font.clone());
        assert_eq!(file.format_version, FORMAT_VERSION);
        let json = file.to_json().unwrap();
        assert!(json.contains("\"custom_axis_values\""));
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.axes, font.axes);
        assert_eq!(loaded.instances, font.instances);
        assert_eq!(loaded.masters[0].custom_axis_values, vec![12.0]);
        assert_eq!(loaded.masters[bold].custom_axis_values, vec![72.0]);

        let mut version_two: serde_json::Value = serde_json::from_str(&json).unwrap();
        version_two["format_version"] = serde_json::json!(2);
        for master in version_two["font"]["masters"].as_array_mut().unwrap() {
            master.as_object_mut().unwrap().remove("custom_axis_values");
        }
        let mut migrated = DocumentFile::from_json(&version_two.to_string()).unwrap();
        assert!(migrated
            .masters
            .iter()
            .all(|master| master.custom_axis_values.is_empty()));
        migrated.normalize_variable_space();
        assert!(migrated
            .masters
            .iter()
            .all(|master| master.custom_axis_values == vec![0.0]));

        let mut version_one: serde_json::Value = serde_json::from_str(&json).unwrap();
        version_one["format_version"] = serde_json::json!(1);
        let version_one_font = version_one["font"].as_object_mut().unwrap();
        version_one_font.remove("axes");
        version_one_font.remove("instances");
        for master in version_one_font["masters"].as_array_mut().unwrap() {
            master.as_object_mut().unwrap().remove("custom_axis_values");
        }
        let migrated = DocumentFile::from_json(&version_one.to_string()).unwrap();
        assert_eq!(migrated.axes, Axes::default());
        assert!(migrated.instances.is_empty());
        assert!(migrated
            .masters
            .iter()
            .all(|master| master.custom_axis_values.is_empty()));
    }

    #[test]
    fn current_format_roundtrips_active_master_and_optional_container_fields() {
        let mut font = crate::demo::build_demo_font();
        let bold = font.duplicate_master(0).expect("second master");
        font.masters[bold].name = "Bold".to_string();
        let file = DocumentFile::wrap_document(font.clone(), bold);
        assert_eq!(file.active_master, bold);
        let json = file.to_json().unwrap();
        let loaded = DocumentFile::parse(&json).unwrap();
        assert_eq!(loaded.active_master, bold);
        assert_eq!(loaded.font, font);

        // Version 3 files predate active_master and still open on master 0.
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["format_version"] = serde_json::json!(3);
        old.as_object_mut().unwrap().remove("active_master");
        assert_eq!(DocumentFile::parse(&old.to_string()).unwrap().active_master, 0);
    }

    #[test]
    fn parse_errors_are_typed_and_future_versions_win_over_the_body() {
        let json = DocumentFile::wrap(Font::new("Test")).to_json().unwrap();
        let base: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert!(matches!(
            DocumentFile::parse("{\"format\":"),
            Err(DocumentParseError::Damaged(_))
        ));

        let mut wrong = base.clone();
        wrong["format"] = serde_json::json!("other-document");
        assert!(matches!(
            DocumentFile::parse(&wrong.to_string()),
            Err(DocumentParseError::WrongFormat)
        ));

        let mut missing = base.clone();
        missing.as_object_mut().unwrap().remove("format");
        assert!(matches!(
            DocumentFile::parse(&missing.to_string()),
            Err(DocumentParseError::MissingFormat)
        ));

        let mut no_version = base.clone();
        no_version.as_object_mut().unwrap().remove("format_version");
        assert!(matches!(
            DocumentFile::parse(&no_version.to_string()),
            Err(DocumentParseError::MissingVersion)
        ));

        // The header is checked before the font body, so a future file with an
        // incompatible body still reports the useful version error.
        let future = serde_json::json!({
            "format": "runes-document",
            "format_version": 99
        });
        assert!(matches!(
            DocumentFile::parse(&future.to_string()),
            Err(DocumentParseError::FutureVersion(99))
        ));

        let mut unsupported = base.clone();
        unsupported["format_version"] = serde_json::json!(0);
        assert!(matches!(
            DocumentFile::parse(&unsupported.to_string()),
            Err(DocumentParseError::UnsupportedVersion(0))
        ));

        let mut no_masters = base.clone();
        no_masters["font"]["masters"] = serde_json::json!([]);
        assert!(matches!(
            DocumentFile::parse(&no_masters.to_string()),
            Err(DocumentParseError::NoMasters)
        ));

        let mut bad_units = base;
        bad_units["font"]["units_per_em"] = serde_json::json!(0);
        assert!(matches!(
            DocumentFile::parse(&bad_units.to_string()),
            Err(DocumentParseError::Damaged(_))
        ));
    }

    #[test]
    fn lite_export_keeps_only_the_visible_lite_view() {
        let mut font = crate::demo::build_demo_font();
        let second = font.duplicate_master(0).expect("second master");
        font.masters[second].name = "Bold".to_string();
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: "sub f i by fi;".to_string(),
        });
        font.custom_parameters.push(CustomParameter {
            name: "Kept in the project".to_string(),
            value: "yes".to_string(),
        });
        font.add_instance();
        font.kerning
            .push(KerningPair::group_pair("A", "V", -40.0));
        let glyph_pair = KerningPair::glyph("A", "V", -70.0);
        font.kerning.push(glyph_pair.clone());
        let rune_id = font.rune_by_name("A").unwrap().id;
        let mut backup = Layer::new_master(font.take_id(), "Backup", 0, 500.0);
        backup.kind = LayerKind::Backup;
        backup.hints.push(Hint::new(HintAxis::Vertical, 50.0, 60.0));
        font.runes
            .iter_mut()
            .find(|rune| rune.id == rune_id)
            .unwrap()
            .layers
            .push(backup);
        let original = font.clone();

        let lite = font.lite_export();
        assert_eq!(lite.masters.len(), 1);
        assert_eq!(lite.master_order, vec![lite.masters[0].id]);
        assert!(lite.instances.is_empty());
        assert!(lite.features.is_empty());
        assert!(lite.custom_parameters.is_empty());
        assert!(lite.axes.custom.is_empty());
        assert!(lite.kerning.iter().all(|pair| !pair.is_group()));
        assert!(lite.kerning.contains(&glyph_pair));
        let rune = lite.rune_by_name("A").unwrap();
        assert!(
            rune.layers.iter().all(|layer| {
                layer.kind == LayerKind::Master && layer.master == 0 && layer.hints.is_empty()
            }),
            "Lite export only carries the visible master layer"
        );
        assert_eq!(font.features.len(), 1, "the document itself is unchanged");
        assert_eq!(font.custom_parameters.len(), 1);
        assert_eq!(font.masters.len(), 2);
        assert_eq!(
            font.rune_by_name("A")
                .unwrap()
                .layers
                .iter()
                .filter(|layer| layer.kind == LayerKind::Backup)
                .count(),
            1
        );
        assert_eq!(font, original);
    }

    #[test]
    fn json_roundtrip() {
        let mut font = Font::new("Runes Test");
        let id = font.take_id();
        font.add_rune(Rune::new(id, "A", Some(65)));
        let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
        let loaded = DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.family_name, "Runes Test");
        assert_eq!(loaded.runes.len(), 1);
        assert_eq!(loaded.runes[0].layers.len(), 1);
    }

    #[test]
    fn unique_names() {
        let mut font = Font::new("Test");
        let id = font.take_id();
        font.add_rune(Rune::new(id, "A", Some(65)));
        assert_eq!(font.unique_name("A"), "A.001");
        assert_eq!(font.unique_name("B"), "B");
    }

    #[test]
    fn layers_without_a_mask_field_default_to_unmasked() {
        let layer = Layer::new_master(7, "Regular", 0, 500.0);
        let mut value = serde_json::to_value(&layer).unwrap();
        assert_eq!(value.get("mask"), Some(&serde_json::Value::Bool(false)));
        value.as_object_mut().unwrap().remove("mask");
        let old: Layer = serde_json::from_value(value).unwrap();
        assert!(!old.mask);
    }

    #[test]
    fn layers_without_a_background_load_as_plain_layers() {
        let layer = Layer::new_master(8, "Regular", 0, 500.0);
        let mut value = serde_json::to_value(&layer).unwrap();
        assert!(value.get("background").is_some());
        value.as_object_mut().unwrap().remove("background");
        let old: Layer = serde_json::from_value(value).unwrap();
        assert_eq!(old.background, None);
    }

    #[test]
    fn layer_hints_roundtrip_and_old_layers_have_none() {
        let mut layer = Layer::new_master(11, "Regular", 0, 500.0);
        assert!(serde_json::to_value(&layer).unwrap().get("hints").is_none());
        layer
            .hints
            .push(Hint::new(HintAxis::Horizontal, 618.0, 82.0));
        let mut value = serde_json::to_value(&layer).unwrap();
        let loaded: Layer = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(loaded.hints, layer.hints);
        value.as_object_mut().unwrap().remove("hints");
        let old: Layer = serde_json::from_value(value).unwrap();
        assert!(old.hints.is_empty());
    }

    #[test]
    fn background_images_roundtrip_and_default_their_optional_fields() {
        let mut image = BackgroundImage::new("C:/scans/reference.png");
        image.x = 24.0;
        image.y = 760.0;
        image.scale = 0.75;
        image.opacity = 0.55;
        let layer = Layer {
            background: Some(image.clone()),
            ..Layer::new_master(9, "Regular", 0, 500.0)
        };
        let json = serde_json::to_value(&layer).unwrap();
        let loaded: Layer = serde_json::from_value(json).unwrap();
        assert_eq!(loaded.background, Some(image));

        // Fields added later keep loading old image records.
        let mut minimal = serde_json::json!({
            "path": "C:/scans/reference.png",
            "x": 0.0,
            "y": 0.0,
            "scale": 1.0
        });
        let image: BackgroundImage = serde_json::from_value(minimal.take()).unwrap();
        assert_eq!(image.opacity, 0.4);
        assert!(image.visible);
    }

    #[test]
    fn metric_keys_parse_targets_offsets_and_reject_bad_syntax() {
        assert_eq!(
            MetricKey::parse("=H").unwrap(),
            MetricKey {
                target: "H".into(),
                offset: 0.0
            }
        );
        assert_eq!(
            MetricKey::parse(" =H+20 ").unwrap(),
            MetricKey {
                target: "H".into(),
                offset: 20.0
            }
        );
        assert_eq!(
            MetricKey::parse("=H-12.5").unwrap(),
            MetricKey {
                target: "H".into(),
                offset: -12.5
            }
        );
        assert_eq!(MetricKey::parse("H"), Err(MetricKeyError::Syntax));
        assert_eq!(MetricKey::parse("="), Err(MetricKeyError::Syntax));
        assert_eq!(MetricKey::parse(" = "), Err(MetricKeyError::Syntax));
    }

    fn metric_font() -> Font {
        let mut font = crate::demo::build_demo_font();
        let h = font.rune_by_name("H").unwrap();
        let (id, layer) = (h.id, h.master_layer(0).unwrap().id);
        let width = h.master_layer(0).unwrap().width;
        font.set_layer_lsb(id, layer, 40.0);
        font.set_layer_metric(id, layer, MetricField::Width, width);
        font
    }

    fn metric(font: &Font, name: &str, field: MetricField) -> f64 {
        let rune = font.rune_by_name(name).unwrap();
        let layer = rune.master_layer(0).unwrap();
        font.metric_value(layer, 0, field)
    }

    #[test]
    fn metric_keys_apply_offsets_and_follow_chains() {
        let mut font = metric_font();
        font.runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .unwrap()
            .width_key = "=I+20".into();
        let report = font.apply_metric_keys();
        assert_eq!(report.changed, 1);
        assert_eq!(report.unresolved, 0);
        assert_eq!(metric(&font, "A", MetricField::Width), 202.0);

        // H now follows I; A follows H and keeps its offset.
        font.runes
            .iter_mut()
            .find(|rune| rune.name == "H")
            .unwrap()
            .width_key = "=I".into();
        let report = font.apply_metric_keys();
        assert_eq!(report.changed, 1, "only H changes; A already resolves to 202");
        assert_eq!(metric(&font, "H", MetricField::Width), 182.0);
        assert_eq!(metric(&font, "A", MetricField::Width), 202.0);
    }

    #[test]
    fn metric_keys_apply_lsb_and_report_unknown_or_cyclic_keys() {
        let mut font = metric_font();
        {
            let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
            a.lsb_key = "=H".into();
        }
        assert_eq!(font.apply_metric_keys().changed, 1);
        assert_eq!(metric(&font, "A", MetricField::Lsb), 40.0);

        // A cycle and an unknown target are reported and leave values alone.
        let mut before = font.clone();
        {
            let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
            a.width_key = "=H".into();
            a.lsb_key = "nonsense".into();
            let h = font.runes.iter_mut().find(|rune| rune.name == "H").unwrap();
            h.width_key = "=A".into();
        }
        let width = metric(&font, "A", MetricField::Width);
        let report = font.apply_metric_keys();
        assert_eq!(report.changed, 0);
        assert_eq!(report.unresolved, 3, "cycle on A, cycle on H, bad syntax on A");
        assert_eq!(metric(&font, "A", MetricField::Width), width);
        assert_eq!(metric(&font, "H", MetricField::Width), 580.0);
        assert_eq!(metric(&font, "A", MetricField::Lsb), 40.0);
        assert_eq!(
            font.runes
                .iter()
                .find(|rune| rune.name == "A")
                .unwrap()
                .lsb_key,
            "nonsense"
        );
        assert_eq!(before.apply_metric_keys().changed, 0);
    }

    #[test]
    fn metric_keys_roundtrip_and_old_files_load_with_empty_keys() {
        let mut font = metric_font();
        {
            let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
            a.width_key = "=H+20".into();
            a.lsb_key = "=H".into();
        }
        let json = serde_json::to_value(&font).unwrap();
        let loaded: Font = serde_json::from_value(json.clone()).unwrap();
        let a = loaded.rune_by_name("A").unwrap();
        assert_eq!(a.width_key, "=H+20");
        assert_eq!(a.lsb_key, "=H");
        let record = json["runes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|rune| rune["name"] == "A")
            .expect("A in JSON");
        assert_eq!(record["width_key"], "=H+20");
        assert_eq!(record["lsb_key"], "=H");

        // Older files have no key fields at all.
        let mut old = serde_json::to_value(&metric_font().runes[0]).unwrap();
        let object = old.as_object_mut().unwrap();
        object.remove("width_key");
        object.remove("lsb_key");
        let rune: Rune = serde_json::from_value(old).unwrap();
        assert!(rune.width_key.is_empty());
        assert!(rune.lsb_key.is_empty());
    }

    #[test]
    fn changing_the_category_drops_a_stale_subcategory() {
        let mut rune = Rune::new(1, "spacecomb", Some(0x02C6));
        rune.category = Category::Mark;
        rune.sub_category = "Spacing".to_string();
        rune.set_category(Category::Mark);
        assert_eq!(rune.sub_category, "Spacing", "same category keeps the value");
        rune.set_category(Category::Letter);
        assert_eq!(rune.category, Category::Letter);
        assert!(rune.sub_category.is_empty());
    }

    fn component_layer(anchors: Vec<Anchor>) -> Layer {
        let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
        layer.shapes = vec![Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
        }];
        layer.anchors = anchors;
        layer
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn plain_components_keep_the_exact_transform() {
        let base = component_layer(Vec::new());
        let parent = component_layer(Vec::new());
        let component = Component {
            base: "part".to_string(),
            transform: Affine { a: 2.0, b: 0.0, c: 1.0, d: 1.0, tx: 7.0, ty: 9.0 },
            ..Component::default()
        };
        assert_eq!(component.resolved_transform(&base, &parent), component.transform);
    }

    #[test]
    fn cap_and_corner_components_keep_shape_and_anchor_position() {
        let anchor = P::new(10.0, 20.0);
        let base = component_layer(vec![Anchor {
            name: "corner".to_string(),
            pos: anchor,
        }]);
        let parent = component_layer(Vec::new());
        let transform = Affine { a: 2.0, b: 0.0, c: 1.0, d: 1.0, tx: 5.0, ty: 7.0 };
        for semantic in [ComponentSemantic::Cap, ComponentSemantic::Corner] {
            let component = Component {
                base: "part".to_string(),
                transform,
                semantic,
                anchor: "corner".to_string(),
                ..Component::default()
            };
            let resolved = component.resolved_transform(&base, &parent);
            let original_anchor = transform.apply(anchor);
            let resolved_anchor = resolved.apply(anchor);
            assert_close(resolved_anchor.x, original_anchor.x);
            assert_close(resolved_anchor.y, original_anchor.y);
            let x_scale = resolved.a.hypot(resolved.b);
            let y_scale = resolved.c.hypot(resolved.d);
            assert_close(x_scale, y_scale);
            assert_close(resolved.a * resolved.c + resolved.b * resolved.d, 0.0);
        }
    }

    #[test]
    fn smart_components_align_equal_anchor_names() {
        let base = component_layer(vec![Anchor {
            name: "top".to_string(),
            pos: P::new(10.0, 20.0),
        }]);
        let parent = component_layer(vec![Anchor {
            name: "top".to_string(),
            pos: P::new(300.0, 700.0),
        }]);
        let component = Component {
            base: "part".to_string(),
            semantic: ComponentSemantic::Smart,
            anchor: "top".to_string(),
            ..Component::default()
        };
        let resolved = component.resolved_transform(&base, &parent);
        let placed = resolved.apply(P::new(10.0, 20.0));
        assert_close(placed.x, 300.0);
        assert_close(placed.y, 700.0);
    }

    #[test]
    fn component_semantics_survive_json_and_old_files_become_plain() {
        let component = Component {
            base: "corner".to_string(),
            transform: Affine::translate(12.0, 34.0),
            semantic: ComponentSemantic::Corner,
            anchor: "corner".to_string(),
            parent_anchor: "bottom".to_string(),
            automatic: false,
        };
        let json = serde_json::to_value(&component).unwrap();
        let loaded: Component = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(loaded, component);

        let mut old = json;
        let object = old.as_object_mut().unwrap();
        object.remove("semantic");
        object.remove("anchor");
        object.remove("parentAnchor");
        let loaded: Component = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.semantic, ComponentSemantic::Plain);
        assert!(loaded.anchor.is_empty());
        assert!(loaded.parent_anchor.is_empty());
    }

    #[test]
    fn missing_anchor_and_degenerate_scale_stay_finite() {
        let base = component_layer(Vec::new());
        let parent = component_layer(Vec::new());
        let component = Component {
            base: "part".to_string(),
            semantic: ComponentSemantic::Cap,
            anchor: "missing".to_string(),
            transform: Affine { a: 0.0, b: 0.0, c: 0.0, d: 0.0, tx: 3.0, ty: 4.0 },
            ..Component::default()
        };
        let resolved = component.resolved_transform(&base, &parent);
        for value in [resolved.a, resolved.b, resolved.c, resolved.d, resolved.tx, resolved.ty] {
            assert!(value.is_finite());
        }
        let placed = resolved.apply(P::new(50.0, 50.0));
        assert_close(placed.x, 3.0);
        assert_close(placed.y, 4.0);
    }

    /// A font with a letter and accents for the automatic alignment tests:
    /// A (width 600, top at 300/700), acutecomb (_top at 100/500, top at
    /// 100/800) and gravecomb (_top at 50/500).
    fn accent_font() -> Font {
        let mut font = Font::new("Accents");
        let mut add = |font: &mut Font, name: &str, width: f64, anchors: &[(&str, f64, f64)]| {
            let id = font.take_id();
            let mut rune = Rune::new(id, name, None);
            let mut layer = Layer::new_master(font.take_id(), "Regular", 0, width);
            layer.shapes.push(Shape::Path { path: RPath::rectangle(0.0, 0.0, width.max(100.0), 100.0) });
            layer.anchors = anchors
                .iter()
                .map(|(name, x, y)| Anchor { name: name.to_string(), pos: P::new(*x, *y) })
                .collect();
            rune.layers.push(layer);
            font.runes.push(rune);
        };
        add(&mut font, "A", 600.0, &[("top", 300.0, 700.0)]);
        add(&mut font, "acutecomb", 0.0, &[("_top", 100.0, 500.0), ("top", 100.0, 800.0)]);
        add(&mut font, "gravecomb", 0.0, &[("_top", 50.0, 500.0)]);
        font
    }

    fn composite(font: &mut Font, name: &str, parts: &[&str]) {
        let id = font.take_id();
        let mut rune = Rune::new(id, name, None);
        let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 0.0);
        for part in parts {
            layer.shapes.push(Shape::Component {
                component: Component { automatic: true, ..Component::new(*part) },
            });
        }
        rune.layers.push(layer);
        font.runes.push(rune);
    }

    fn offsets(font: &Font, name: &str) -> Vec<(f64, f64)> {
        let layer = font.rune_by_name(name).unwrap().master_layer(0).unwrap();
        layer
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Component { component } => Some((component.transform.tx, component.transform.ty)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn automatic_components_sit_on_the_anchors_and_follow_them() {
        let mut font = accent_font();
        composite(&mut font, "Aacute", &["A", "acutecomb"]);
        assert!(font.align_components());
        // _top (100, 500) of the acute lands on top (300, 700) of the A.
        assert_eq!(offsets(&font, "Aacute"), [(0.0, 0.0), (200.0, 200.0)]);
        let width = |font: &Font| font.rune_by_name("Aacute").unwrap().master_layer(0).unwrap().width;
        assert_eq!(width(&font), 600.0);
        assert!(!font.align_components(), "aligned layers stay put");

        // Moving the anchor of the A or widening it moves the composite along.
        let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
        let layer = a.master_layer_mut(0).unwrap();
        layer.anchors[0].pos = P::new(320.0, 720.0);
        layer.width = 640.0;
        assert!(font.align_components());
        assert_eq!(offsets(&font, "Aacute"), [(0.0, 0.0), (220.0, 220.0)]);
        assert_eq!(width(&font), 640.0);
    }

    #[test]
    fn stacked_accents_sit_on_each_other_and_composites_nest() {
        let mut font = accent_font();
        // The grave sits on the top anchor the acute brings along.
        composite(&mut font, "Aacutegrave", &["A", "acutecomb", "gravecomb"]);
        // A composite built on a composite takes its propagated anchors.
        composite(&mut font, "Aacute", &["A", "acutecomb"]);
        composite(&mut font, "Aacute_grave", &["Aacute", "gravecomb"]);
        font.align_components();
        assert_eq!(offsets(&font, "Aacutegrave"), [(0.0, 0.0), (200.0, 200.0), (250.0, 500.0)]);
        assert_eq!(offsets(&font, "Aacute_grave"), [(0.0, 0.0), (250.0, 500.0)]);
        let anchors = font.offered_anchors(font.rune_by_name("Aacute").unwrap().master_layer(0).unwrap(), 0);
        assert_eq!(anchors.iter().find(|anchor| anchor.name == "top").unwrap().pos, P::new(300.0, 1000.0));
    }

    #[test]
    fn components_without_anchors_follow_the_advance_and_manual_ones_stay() {
        let mut font = accent_font();
        composite(&mut font, "A_A", &["A", "A"]);
        composite(&mut font, "Amanual", &["A", "acutecomb"]);
        if let Some(Shape::Component { component }) = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "Amanual")
            .unwrap()
            .layers[0]
            .shapes
            .get_mut(1)
        {
            component.automatic = false;
            component.transform = Affine::translate(5.0, 6.0);
        }
        font.align_components();
        assert_eq!(offsets(&font, "A_A"), [(0.0, 0.0), (600.0, 0.0)]);
        assert_eq!(font.rune_by_name("A_A").unwrap().layers[0].width, 1200.0);
        assert_eq!(offsets(&font, "Amanual"), [(0.0, 0.0), (5.0, 6.0)]);
        // Saved files only mention the flag where it is set.
        let json = serde_json::to_string(&Component::new("A")).unwrap();
        assert!(!json.contains("automatic"), "{json}");
    }
}
