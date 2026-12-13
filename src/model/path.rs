//! Nodes and paths (contours) with their geometric operations.

use super::*;

/// How Glyphs 3 orients a node. The orientation does not change the outline;
/// Runes keeps it so a source retains its intent when it is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeOrientation {
    #[default]
    Left,
    Right,
    Center,
}

impl NodeOrientation {
    pub fn key(self) -> &'static str {
        match self {
            NodeOrientation::Left => "left",
            NodeOrientation::Right => "right",
            NodeOrientation::Center => "center",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [
            NodeOrientation::Left,
            NodeOrientation::Right,
            NodeOrientation::Center,
        ]
        .into_iter()
        .find(|orientation| orientation.key() == key)
    }

    pub fn is_left(&self) -> bool {
        matches!(self, NodeOrientation::Left)
    }
}

/// A serif that hangs on a node. It is drawn once, as an open contour in a
/// rune of its own, and follows the node: its place, the direction of the two
/// segments and the size all come from there when the outline is resolved. See
/// [`Font::path_with_serifs`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Serif {
    /// Name of the rune that holds the drawing.
    pub base: String,
    /// The foot runs along the segment that arrives at the node instead of
    /// the one that leaves it: the other side of the same stem.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirrored: bool,
    #[serde(default = "full_size", skip_serializing_if = "is_full_size")]
    pub scale: f64,
}

fn full_size() -> f64 {
    1.0
}

fn is_full_size(scale: &f64) -> bool {
    *scale == 1.0
}

impl Serif {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            mirrored: false,
            scale: 1.0,
        }
    }

    /// Whether both draw the same nodes, so that masters stay compatible.
    /// Only the size may differ.
    pub fn same_drawing(a: Option<&Serif>, b: Option<&Serif>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => a.base == b.base && a.mirrored == b.mirrored,
            (None, None) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub pos: P,
    /// Incoming handle, relative to `pos`.
    pub hin: P,
    /// Outgoing handle, relative to `pos`.
    pub hout: P,
    /// Smooth nodes keep the two handles collinear.
    pub smooth: bool,
    /// Glyphs 3 can lock a node. The outline is unaffected; the flag is kept
    /// so nothing is lost when such a source is opened and saved again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Glyphs 3's node orientation, left by default.
    #[serde(default, skip_serializing_if = "NodeOrientation::is_left")]
    pub orientation: NodeOrientation,
    /// The serif that hangs on this node, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serif: Option<Serif>,
}

impl Node {
    pub fn corner(x: f64, y: f64) -> Self {
        Self {
            pos: P::new(x, y),
            hin: P::ZERO,
            hout: P::ZERO,
            smooth: false,
            locked: false,
            orientation: NodeOrientation::Left,
            serif: None,
        }
    }

    pub fn curve(pos: P, hin: P, hout: P) -> Self {
        Self {
            pos,
            hin,
            hout,
            smooth: true,
            locked: false,
            orientation: NodeOrientation::Left,
            serif: None,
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

    /// The serifs on this contour with the nodes they hang on.
    pub fn serifs(&self) -> impl Iterator<Item = (usize, &Serif)> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| Some((index, node.serif.as_ref()?)))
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
            // The foot of a serif stays on the side where it is drawn.
            if let Some(serif) = &mut n.serif {
                serif.mirrored = !serif.mirrored;
            }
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
                    if previous.serif.is_none() {
                        previous.serif = node.serif;
                    }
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
        let joined = self.nodes.pop();
        self.nodes[0].hin = hin;
        if self.nodes[0].serif.is_none() {
            self.nodes[0].serif = joined.and_then(|node| node.serif);
        }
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
                    ..Node::corner(0.0, 0.0)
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

pub(super) fn distance_to_segment(point: P, a: P, b: P) -> f64 {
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
