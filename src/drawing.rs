//! Geometry behind the drawing tools.
//!
//! Every function works on paths and layers alone, so the editor only has to
//! decide which of them a gesture means.

use crate::model::{handles_are_collinear, Affine, Layer, Node, RPath, Shape, P};

/// Nodes by shape and node index. A component is selected as node 0.
pub type Selection = [(usize, usize)];

/// The closest place on an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineHit {
    pub shape: usize,
    /// First node of the segment.
    pub from: usize,
    /// Last node of the segment.
    pub to: usize,
    pub t: f64,
    pub distance: f64,
}

/// Finds the place on the paths of `layer` that is closest to `pos`. Of
/// contours lying on top of each other, such as a fresh copy and its original,
/// the one drawn last wins.
pub fn closest_on_outline(layer: &Layer, pos: P, max_distance: f64) -> Option<OutlineHit> {
    let mut best: Option<OutlineHit> = None;
    for (shape, path) in paths(layer) {
        for (from, to) in path.segments() {
            let (t, distance) = closest_on_segment(path, from, to, pos);
            let closer = |best: OutlineHit| {
                distance < best.distance || (distance == best.distance && shape > best.shape)
            };
            if distance <= max_distance && best.is_none_or(closer) {
                best = Some(OutlineHit {
                    shape,
                    from,
                    to,
                    t,
                    distance,
                });
            }
        }
    }
    best
}

fn paths(layer: &Layer) -> impl Iterator<Item = (usize, &RPath)> {
    layer
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(index, shape)| match shape {
            Shape::Path { path } => Some((index, path)),
            Shape::Component { .. } => None,
        })
}

fn closest_on_segment(path: &RPath, from: usize, to: usize, pos: P) -> (f64, f64) {
    if path.is_line_segment(from, to) {
        let (a, b) = (path.nodes[from].pos, path.nodes[to].pos);
        let ab = b.sub(a);
        let length = ab.dot(ab);
        let t = if length > 0.0 {
            (pos.sub(a).dot(ab) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return (t, a.lerp(b, t).dist(pos));
    }
    let distance = |t: f64| path.point_at(from, to, t).dist(pos);
    const STEPS: usize = 32;
    let coarse = (0..=STEPS)
        .map(|step| step as f64 / STEPS as f64)
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        .unwrap_or(0.0);
    let mut low = (coarse - 1.0 / STEPS as f64).max(0.0);
    let mut high = (coarse + 1.0 / STEPS as f64).min(1.0);
    for _ in 0..30 {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if distance(a) < distance(b) {
            high = b;
        } else {
            low = a;
        }
    }
    let t = (low + high) * 0.5;
    (t, distance(t))
}

impl RPath {
    /// Inserts a node into the segment that starts at `from` without changing
    /// the drawing, and returns its index.
    pub fn split_segment(&mut self, from: usize, t: f64) -> Option<usize> {
        let (from, to) = self
            .segments()
            .into_iter()
            .find(|segment| segment.0 == from)?;
        let [p0, p1, p2, p3] = self.segment_points(from, to);
        let node = if self.is_line_segment(from, to) {
            let pos = p0.lerp(p3, t);
            Node::corner(pos.x, pos.y)
        } else {
            let (a, b, c) = (p0.lerp(p1, t), p1.lerp(p2, t), p2.lerp(p3, t));
            let (d, e) = (a.lerp(b, t), b.lerp(c, t));
            let pos = d.lerp(e, t);
            self.nodes[from].hout = a.sub(p0);
            self.nodes[to].hin = c.sub(p3);
            Node::curve(pos, d.sub(pos), e.sub(pos))
        };
        self.nodes.insert(from + 1, node);
        Some(from + 1)
    }

    /// Turns a line into a curve that still looks straight, so its handles can
    /// be pulled. Returns whether the segment was a line.
    pub fn line_to_curve(&mut self, from: usize, to: usize) -> bool {
        if !self.is_line_segment(from, to) || from == to {
            return false;
        }
        let third = self.nodes[to].pos.sub(self.nodes[from].pos).mul(1.0 / 3.0);
        if third.is_zero() {
            return false;
        }
        self.nodes[from].hout = third;
        self.nodes[to].hin = third.mul(-1.0);
        true
    }

    pub fn curve_to_line(&mut self, from: usize, to: usize) -> bool {
        if self.is_line_segment(from, to) {
            return false;
        }
        self.nodes[from].hout = P::ZERO;
        self.nodes[to].hin = P::ZERO;
        self.nodes[from].smooth = false;
        self.nodes[to].smooth = false;
        true
    }

    fn neighbours(&self, index: usize) -> (Option<usize>, Option<usize>) {
        let count = self.nodes.len();
        if count < 2 {
            return (None, None);
        }
        let previous = index.checked_sub(1).or(self.closed.then_some(count - 1));
        let next = if index + 1 < count {
            Some(index + 1)
        } else {
            self.closed.then_some(0)
        };
        (previous, next)
    }

    /// Changes a corner into a smooth node and back. A corner without handles
    /// gets some, because smoothness means nothing between two lines.
    pub fn toggle_smooth(&mut self, index: usize) {
        let Some(node) = self.nodes.get(index).cloned() else {
            return;
        };
        if node.smooth {
            self.nodes[index].smooth = false;
            return;
        }
        let (previous, next) = self.neighbours(index);
        let towards = |other: Option<usize>| {
            other
                .map(|other| self.nodes[other].pos.sub(node.pos))
                .filter(|vector| vector.len() > 1e-9)
        };
        let (before, after) = (towards(previous), towards(next));
        let unit = |vector: P| vector.mul(1.0 / vector.len());
        // Direction in which the outline leaves the node.
        let direction = match (node.hin.is_zero(), node.hout.is_zero(), before, after) {
            // A single handle continues the line on its other side.
            (true, false, Some(before), _) => Some(unit(before).mul(-1.0)),
            (false, true, _, Some(after)) => Some(unit(after)),
            (false, false, _, _) => {
                let through = unit(node.hout).sub(unit(node.hin));
                (through.len() > 1e-9).then(|| unit(through))
            }
            (true, true, Some(before), Some(after)) => {
                let through = after.sub(before);
                (through.len() > 1e-9).then(|| unit(through))
            }
            _ => None,
        };
        let Some(direction) = direction else { return };
        let target = &mut self.nodes[index];
        target.smooth = true;
        if node.hin.is_zero() && node.hout.is_zero() {
            let length = |vector: Option<P>| vector.map_or(0.0, |vector| vector.len() / 3.0);
            target.hin = direction.mul(-length(before));
            target.hout = direction.mul(length(after));
        } else {
            target.hin = direction.mul(-node.hin.len());
            target.hout = direction.mul(node.hout.len());
        }
    }

    /// Moves one handle. A smooth node turns the opposite handle along and
    /// keeps its length; `symmetric` gives both the same length, and
    /// `proportional` lengthens the opposite handle by the same factor.
    pub fn set_handle(&mut self, index: usize, outgoing: bool, handle: P, mode: HandleMode) {
        let (previous, next) = self.neighbours(index);
        let line_end = if outgoing { previous } else { next }.map(|other| self.nodes[other].pos);
        let Some(node) = self.nodes.get_mut(index) else {
            return;
        };
        let opposite = if outgoing { node.hin } else { node.hout };
        let before = if outgoing { node.hout } else { node.hin };
        // Both handles grow alike. A handle pulled into the node leaves the
        // other one as it is, so no curve turns into a line by accident.
        let opposite = match mode {
            HandleMode::Proportional if before.len() > 1e-9 && handle.len() > 1e-9 => {
                opposite.mul(handle.len() / before.len())
            }
            _ => opposite,
        };
        let mut handle = handle;
        let mut other = opposite;
        match mode {
            HandleMode::Symmetric => {
                other = handle.mul(-1.0);
                node.smooth = true;
            }
            HandleMode::Free => {
                node.smooth = node.smooth && handles_are_collinear(handle, opposite);
            }
            HandleMode::Keep | HandleMode::Proportional if node.smooth => {
                if !opposite.is_zero() {
                    if handle.len() > 1e-9 {
                        other = handle.mul(-opposite.len() / handle.len());
                    }
                } else if let Some(end) = line_end {
                    // A line on the other side fixes the direction.
                    let line = node.pos.sub(end);
                    let length = line.len();
                    if length > 1e-9 {
                        let direction = line.mul(1.0 / length);
                        handle = direction.mul(handle.dot(direction).max(0.0));
                    }
                }
            }
            HandleMode::Keep | HandleMode::Proportional => {}
        }
        let (hin, hout) = if outgoing {
            (other, handle)
        } else {
            (handle, other)
        };
        node.hin = hin;
        node.hout = hout;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleMode {
    /// Follow the type of the node.
    Keep,
    /// Move this handle alone, even on a smooth node.
    Free,
    /// Mirror the handle on the other side.
    Symmetric,
    /// Follow the type of the node, and scale the handle on the other side
    /// by the same factor as this one.
    Proportional,
}

impl Layer {
    /// All nodes and components, for "Select All".
    pub fn full_selection(&self) -> Vec<(usize, usize)> {
        let nodes = |shape: &Shape| match shape {
            Shape::Path { path } => path.nodes.len(),
            Shape::Component { .. } => 1,
        };
        self.shapes
            .iter()
            .enumerate()
            .flat_map(|(index, shape)| (0..nodes(shape)).map(move |node| (index, node)))
            .collect()
    }

    /// Drops everything a selection can no longer point at.
    pub fn valid_selection(&self, selection: &Selection) -> Vec<(usize, usize)> {
        let exists = |&(shape, node): &(usize, usize)| match self.shapes.get(shape) {
            Some(Shape::Path { path }) => node < path.nodes.len(),
            Some(Shape::Component { .. }) => node == 0,
            None => false,
        };
        selection.iter().copied().filter(exists).collect()
    }

    /// Transforms the selected nodes with their handles, and the selected
    /// components.
    pub fn transform_selection(&mut self, selection: &Selection, transform: Affine) {
        let mirrored = transform.a * transform.d - transform.b * transform.c < 0.0;
        if mirrored {
            // A mirrored contour runs the other way round. Turning it back
            // keeps counters open and the direction as it was drawn.
            for (shape, entry) in self.shapes.iter_mut().enumerate() {
                let Shape::Path { path } = entry else {
                    continue;
                };
                let whole = (0..path.nodes.len()).all(|node| selection.contains(&(shape, node)));
                if path.closed && whole {
                    path.reverse_direction();
                }
            }
        }
        // A serif keeps its proportions, like cap and corner components do.
        let size = (transform.a * transform.d - transform.b * transform.c)
            .abs()
            .sqrt();
        let resizes = size > 1e-6 && (size - 1.0).abs() > 1e-9;
        for &(shape, node) in selection {
            match self.shapes.get_mut(shape) {
                Some(Shape::Path { path }) => {
                    if let Some(node) = path.nodes.get_mut(node) {
                        node.pos = transform.apply(node.pos);
                        node.hin = transform.apply_vec(node.hin);
                        node.hout = transform.apply_vec(node.hout);
                        if let (true, Some(serif)) = (resizes, &mut node.serif) {
                            serif.scale *= size;
                        }
                    }
                }
                Some(Shape::Component { component }) => {
                    component.transform = transform.mul(component.transform);
                }
                None => {}
            }
        }
    }

    pub fn transform_anchors(&mut self, transform: Affine) {
        for anchor in &mut self.anchors {
            anchor.pos = transform.apply(anchor.pos);
        }
    }

    /// Box around the selected nodes, without components.
    pub fn selected_node_bounds(&self, selection: &Selection) -> Option<(P, P)> {
        let nodes = selection
            .iter()
            .filter_map(|(shape, node)| match self.shapes.get(*shape)? {
                Shape::Path { path } => path.nodes.get(*node),
                Shape::Component { .. } => None,
            });
        bounds(nodes.map(|node| node.pos))
    }

    /// Rounds the nodes and handles of a selection to the unit grid.
    pub fn round_selection(&mut self, selection: &Selection, step: f64) {
        for &(shape, node) in selection {
            if let Some(Shape::Path { path }) = self.shapes.get_mut(shape) {
                if let Some(node) = path.nodes.get_mut(node) {
                    round_node(node, step);
                }
            }
        }
    }
}

/// Rounds the position and the ends of the handles. A handle never vanishes,
/// because that would turn its curve into a line.
pub fn round_node(node: &mut Node, step: f64) {
    let pos = node.pos.round_to(step);
    for handle in [&mut node.hin, &mut node.hout] {
        let rounded = node.pos.add(*handle).round_to(step).sub(pos);
        if !handle.is_zero() && !rounded.is_zero() {
            *handle = rounded;
        }
    }
    node.pos = pos;
}

pub fn bounds(points: impl Iterator<Item = P>) -> Option<(P, P)> {
    points
        .map(|point| (point, point))
        .reduce(|(min, max), (point, _)| {
            (
                P::new(min.x.min(point.x), min.y.min(point.y)),
                P::new(max.x.max(point.x), max.y.max(point.y)),
            )
        })
}

/// `transform` applied around `origin` instead of the baseline start.
pub fn around(origin: P, transform: Affine) -> Affine {
    Affine::translate(origin.x, origin.y)
        .mul(transform)
        .mul(Affine::translate(-origin.x, -origin.y))
}

pub fn rotation(radians: f64) -> Affine {
    let (sin, cos) = radians.sin_cos();
    Affine {
        a: cos,
        b: sin,
        c: -sin,
        d: cos,
        tx: 0.0,
        ty: 0.0,
    }
}

// ---------------------------------------------------------------------------
// Freehand strokes
// ---------------------------------------------------------------------------

/// Turns a freehand stroke into as few curves as keep within `tolerance`.
/// Sharp turns of the stroke become corners. A stroke that returns to its
/// start becomes a closed path.
pub fn fit_stroke(points: &[P], tolerance: f64, closing_distance: f64) -> Option<RPath> {
    let mut points: Vec<P> = points.to_vec();
    points.dedup_by(|a, b| a.dist(*b) < 1e-9);
    let (first, last) = (*points.first()?, *points.last()?);
    let length: f64 = points.windows(2).map(|pair| pair[0].dist(pair[1])).sum();
    let closed =
        points.len() > 3 && first.dist(last) <= closing_distance && length > 4.0 * closing_distance;
    if closed {
        *points.last_mut()? = first;
    }
    if points.len() < 2 {
        return None;
    }
    let corners = stroke_corners(&points, tolerance);
    let mut curves: Vec<[P; 4]> = Vec::new();
    for pair in corners.windows(2) {
        let part = &points[pair[0]..=pair[1]];
        // A closed stroke without a corner at its start is smooth there too.
        let start = tangent(part, false);
        let end = tangent(part, true);
        fit_cubic(part, start, end, tolerance, 0, &mut curves);
    }
    let mut nodes: Vec<Node> = Vec::with_capacity(curves.len() + 1);
    for [a, b, c, d] in curves {
        if nodes.is_empty() {
            nodes.push(Node::corner(a.x, a.y));
        }
        if let Some(previous) = nodes.last_mut() {
            previous.hout = b.sub(a);
        }
        let mut node = Node::corner(d.x, d.y);
        node.hin = c.sub(d);
        nodes.push(node);
    }
    if closed && nodes.len() > 2 {
        let end = nodes.pop()?;
        nodes[0].hin = end.hin;
    }
    for node in &mut nodes {
        node.smooth = handles_are_collinear(node.hin, node.hout);
    }
    Some(RPath::new(nodes, closed))
}

/// Curves through a row of points. The directions at both ends are estimated
/// where they are not given; `end` points back into the curve.
pub fn fit_points(points: &[P], start: Option<P>, end: Option<P>, tolerance: f64) -> Vec<[P; 4]> {
    let mut points = points.to_vec();
    points.dedup_by(|a, b| a.dist(*b) < 1e-9);
    let mut curves = Vec::new();
    if points.len() > 1 {
        let start = start.unwrap_or_else(|| tangent(&points, false));
        let end = end.unwrap_or_else(|| tangent(&points, true));
        fit_cubic(&points, start, end, tolerance, 0, &mut curves);
    }
    curves
}

/// Indices of both ends and of every sharp turn in between.
fn stroke_corners(points: &[P], tolerance: f64) -> Vec<usize> {
    let reach = tolerance * 4.0;
    let away = |index: usize, forward: bool| {
        let mut steps: Box<dyn Iterator<Item = usize>> = if forward {
            Box::new(index + 1..points.len())
        } else {
            Box::new((0..index).rev())
        };
        steps.find(|other| points[*other].dist(points[index]) >= reach)
    };
    let mut corners = vec![0];
    let mut sharpest: Option<(usize, f64)> = None;
    for index in 1..points.len().saturating_sub(1) {
        let turn = match (away(index, false), away(index, true)) {
            (Some(before), Some(after)) => {
                let a = points[index].sub(points[before]);
                let b = points[after].sub(points[index]);
                (a.dot(b) / (a.len() * b.len())).clamp(-1.0, 1.0).acos()
            }
            _ => 0.0,
        };
        if turn > 60_f64.to_radians() {
            // Neighbouring samples see the same corner; the sharpest wins.
            if sharpest.is_none_or(|(_, best)| turn > best) {
                sharpest = Some((index, turn));
            }
        } else if let Some((corner, _)) = sharpest.take() {
            corners.push(corner);
        }
    }
    corners.extend(sharpest.map(|(corner, _)| corner));
    corners.push(points.len() - 1);
    corners
}

/// Direction of a stroke at one of its ends, pointing into the stroke.
fn tangent(points: &[P], at_end: bool) -> P {
    let end = if at_end { points.len() - 1 } else { 0 };
    let total: f64 = points.windows(2).map(|pair| pair[0].dist(pair[1])).sum();
    let reach = total * 0.08;
    let other = if at_end {
        (0..end)
            .rev()
            .find(|index| points[*index].dist(points[end]) >= reach)
    } else {
        (1..points.len()).find(|index| points[*index].dist(points[end]) >= reach)
    };
    let fallback = if at_end { 0 } else { points.len() - 1 };
    let vector = points[other.unwrap_or(fallback)].sub(points[end]);
    let length = vector.len();
    if length > 1e-9 {
        vector.mul(1.0 / length)
    } else {
        P::new(1.0, 0.0)
    }
}

/// Least-squares fit after Philip J. Schneider, "An Algorithm for Automatically
/// Fitting Digitized Curves", Graphics Gems (1990).
fn fit_cubic(points: &[P], start: P, end: P, tolerance: f64, depth: usize, out: &mut Vec<[P; 4]>) {
    let (first, last) = (points[0], points[points.len() - 1]);
    if points.len() == 2 || depth > 24 {
        let third = first.dist(last) / 3.0;
        out.push([
            first,
            first.add(start.mul(third)),
            last.add(end.mul(third)),
            last,
        ]);
        return;
    }
    let mut params = chord_lengths(points);
    let mut curve = [P::ZERO; 4];
    let mut worst = (0, f64::INFINITY);
    for _ in 0..6 {
        curve = least_squares(points, &params, start, end);
        worst = largest_error(points, &curve, &params);
        if worst.1 <= tolerance {
            out.push(curve);
            return;
        }
        for (param, point) in params.iter_mut().zip(points) {
            *param = newton(&curve, *point, *param);
        }
    }
    let split = worst.0.clamp(1, points.len() - 2);
    let _ = curve;
    // The tangent in the middle uses both neighbours, so the parts join
    // smoothly.
    let reach = split.min(points.len() - 1 - split).clamp(1, 4);
    let through = points[split - reach].sub(points[split + reach]);
    let middle = if through.len() > 1e-9 {
        through.mul(1.0 / through.len())
    } else {
        tangent(&points[..=split], true)
    };
    fit_cubic(&points[..=split], start, middle, tolerance, depth + 1, out);
    fit_cubic(
        &points[split..],
        middle.mul(-1.0),
        end,
        tolerance,
        depth + 1,
        out,
    );
}

fn chord_lengths(points: &[P]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut params = vec![0.0];
    for pair in points.windows(2) {
        sum += pair[0].dist(pair[1]);
        params.push(sum);
    }
    params.iter().map(|value| value / sum.max(1e-9)).collect()
}

fn bernstein(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

fn cubic_at(curve: &[P; 4], t: f64) -> P {
    let weights = bernstein(t);
    (0..4).fold(P::ZERO, |sum, index| {
        sum.add(curve[index].mul(weights[index]))
    })
}

fn least_squares(points: &[P], params: &[f64], start: P, end: P) -> [P; 4] {
    let (first, last) = (points[0], points[points.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (point, t) in points.iter().zip(params) {
        let b = bernstein(*t);
        let (a0, a1) = (start.mul(b[1]), end.mul(b[2]));
        c00 += a0.dot(a0);
        c01 += a0.dot(a1);
        c11 += a1.dot(a1);
        let rest = point.sub(first.mul(b[0] + b[1])).sub(last.mul(b[2] + b[3]));
        x0 += a0.dot(rest);
        x1 += a1.dot(rest);
    }
    let determinant = c00 * c11 - c01 * c01;
    let chord = first.dist(last);
    let mut left = (x0 * c11 - x1 * c01) / determinant;
    let mut right = (c00 * x1 - c01 * x0) / determinant;
    // Without a usable solution a third of the chord is a fair guess.
    let smallest = chord * 1e-3;
    if determinant.abs() < 1e-12 || !(left > smallest && right > smallest) {
        left = chord / 3.0;
        right = chord / 3.0;
    }
    [
        first,
        first.add(start.mul(left)),
        last.add(end.mul(right)),
        last,
    ]
}

fn largest_error(points: &[P], curve: &[P; 4], params: &[f64]) -> (usize, f64) {
    points
        .iter()
        .zip(params)
        .enumerate()
        .map(|(index, (point, t))| (index, cubic_at(curve, *t).dist(*point)))
        .fold(
            (0, 0.0),
            |worst, next| if next.1 > worst.1 { next } else { worst },
        )
}

/// One Newton step towards the parameter of the curve point next to `point`.
fn newton(curve: &[P; 4], point: P, t: f64) -> f64 {
    let first: [P; 3] = std::array::from_fn(|index| curve[index + 1].sub(curve[index]).mul(3.0));
    let second: [P; 2] = std::array::from_fn(|index| first[index + 1].sub(first[index]).mul(2.0));
    let s = 1.0 - t;
    let offset = cubic_at(curve, t).sub(point);
    let d1 = first[0]
        .mul(s * s)
        .add(first[1].mul(2.0 * s * t))
        .add(first[2].mul(t * t));
    let d2 = second[0].mul(s).add(second[1].mul(t));
    let denominator = d1.dot(d1) + offset.dot(d2);
    if denominator.abs() < 1e-12 {
        t
    } else {
        (t - offset.dot(d1) / denominator).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Component;

    fn arch() -> RPath {
        let mut path = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(300.0, 0.0),
                Node::corner(300.0, -100.0),
            ],
            true,
        );
        path.nodes[0].hout = P::new(0.0, 200.0);
        path.nodes[1].hin = P::new(0.0, 200.0);
        path
    }

    fn layer(path: RPath) -> Layer {
        let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
        layer.shapes.push(Shape::Path { path });
        layer
    }

    #[test]
    fn splitting_a_segment_keeps_the_drawing() {
        let path = arch();
        let mut split = path.clone();
        assert_eq!(split.split_segment(0, 0.3), Some(1));
        assert_eq!(split.nodes.len(), 4);
        assert!(split.nodes[1].smooth);
        for step in 0..=10 {
            let t = step as f64 / 10.0;
            let expected = path.point_at(0, 1, 0.3 * t);
            assert!(split.point_at(0, 1, t).dist(expected) < 1e-9);
            let expected = path.point_at(0, 1, 0.3 + 0.7 * t);
            assert!(split.point_at(1, 2, t).dist(expected) < 1e-9);
        }
        // The closing segment of a closed path can be split as well.
        assert_eq!(split.split_segment(3, 0.5), Some(4));
        assert_eq!(split.nodes[4].pos, P::new(150.0, -50.0));
        assert!(!split.nodes[4].smooth, "a node in a line is a corner");
        assert_eq!(split.split_segment(9, 0.5), None);
        let mut open = RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(9.0, 0.0)], false);
        assert_eq!(
            open.split_segment(1, 0.5),
            None,
            "open paths end at their last node"
        );
    }

    #[test]
    fn the_closest_outline_point_is_found_on_curves_and_lines() {
        let layer = layer(arch());
        let hit = closest_on_outline(&layer, P::new(150.0, 160.0), 20.0).unwrap();
        assert_eq!((hit.shape, hit.from, hit.to), (0, 0, 1));
        assert!(
            (hit.t - 0.5).abs() < 1e-6 && (hit.distance - 10.0).abs() < 1e-6,
            "{hit:?}"
        );
        let hit = closest_on_outline(&layer, P::new(305.0, -40.0), 20.0).unwrap();
        assert_eq!((hit.from, hit.to), (1, 2));
        assert!((hit.t - 0.4).abs() < 1e-9);
        assert_eq!(closest_on_outline(&layer, P::new(150.0, 100.0), 20.0), None);
    }

    #[test]
    fn segments_change_between_line_and_curve() {
        let mut path = arch();
        assert!(!path.line_to_curve(0, 1), "it already is a curve");
        assert!(path.line_to_curve(1, 2));
        assert!(!path.is_line_segment(1, 2));
        assert!(path.point_at(1, 2, 0.5).dist(P::new(300.0, -50.0)) < 1e-9);
        assert!(path.curve_to_line(1, 2));
        assert!(path.curve_to_line(0, 1));
        assert!(path.is_line_segment(0, 1) && path.is_line_segment(1, 2));
    }

    #[test]
    fn smooth_nodes_keep_their_handles_in_line() {
        let mut path = arch();
        path.nodes[0].hin = P::new(30.0, -40.0);
        path.toggle_smooth(0);
        assert!(path.nodes[0].smooth);
        assert!(handles_are_collinear(path.nodes[0].hin, path.nodes[0].hout));
        assert!(
            (path.nodes[0].hin.len() - 50.0).abs() < 1e-9,
            "lengths stay"
        );
        path.set_handle(0, true, P::new(100.0, 0.0), HandleMode::Keep);
        assert!(
            path.nodes[0].hin.dist(P::new(-50.0, 0.0)) < 1e-9,
            "it turns, not stretches"
        );
        path.set_handle(0, true, P::new(0.0, 80.0), HandleMode::Symmetric);
        assert_eq!(path.nodes[0].hin, P::new(0.0, -80.0));
        path.set_handle(0, true, P::new(70.0, 70.0), HandleMode::Free);
        assert_eq!(path.nodes[0].hin, P::new(0.0, -80.0));
        assert!(!path.nodes[0].smooth, "a broken node is a corner");
    }

    #[test]
    fn a_smooth_node_next_to_a_line_stays_tangential() {
        let mut path = arch();
        // Node 1 has the curve before it and the line down to node 2 after it.
        path.toggle_smooth(1);
        assert!(path.nodes[1].smooth);
        assert_eq!(path.nodes[1].hout, P::ZERO, "the line stays a line");
        path.set_handle(1, false, P::new(60.0, 90.0), HandleMode::Keep);
        assert!(
            path.nodes[1].hin.dist(P::new(0.0, 90.0)) < 1e-9,
            "{:?}",
            path.nodes[1].hin
        );
    }

    #[test]
    fn corners_between_lines_get_handles_when_they_become_smooth() {
        let mut path = RPath::rectangle(0.0, 0.0, 300.0, 300.0);
        path.toggle_smooth(1);
        let node = &path.nodes[1];
        assert!(node.smooth && handles_are_collinear(node.hin, node.hout));
        path.toggle_smooth(1);
        assert!(!path.nodes[1].smooth);
        assert!(!path.nodes[1].hin.is_zero(), "the drawing does not jump");
    }

    #[test]
    fn transforms_take_handles_and_components_along() {
        let mut layer = layer(arch());
        layer.shapes.push(Shape::Component {
            component: Component::new("A"),
        });
        let all = layer.full_selection();
        assert_eq!(all, [(0, 0), (0, 1), (0, 2), (1, 0)]);
        let quarter = around(P::new(100.0, 0.0), rotation(std::f64::consts::FRAC_PI_2));
        layer.transform_selection(&all, quarter);
        let Shape::Path { path } = &layer.shapes[0] else {
            panic!()
        };
        assert!(path.nodes[0].pos.dist(P::new(100.0, -100.0)) < 1e-9);
        assert!(path.nodes[0].hout.dist(P::new(-200.0, 0.0)) < 1e-9);
        let Shape::Component { component } = &layer.shapes[1] else {
            panic!()
        };
        assert!(
            component
                .transform
                .apply(P::new(100.0, 0.0))
                .dist(P::new(100.0, 0.0))
                < 1e-9
        );
        assert!(
            component
                .transform
                .apply(P::new(200.0, 0.0))
                .dist(P::new(100.0, 100.0))
                < 1e-9
        );
        layer.shapes.pop();
        assert_eq!(layer.valid_selection(&all), [(0, 0), (0, 1), (0, 2)]);
    }

    #[test]
    fn rounding_never_turns_a_curve_into_a_line() {
        let mut node = Node::curve(P::new(10.4, 20.6), P::new(-0.2, 0.1), P::new(30.2, 0.0));
        round_node(&mut node, 1.0);
        assert_eq!(node.pos, P::new(10.0, 21.0));
        assert_eq!(node.hin, P::new(-0.2, 0.1));
        assert_eq!(node.hout, P::new(31.0, 0.0));
    }

    fn distance_to(path: &RPath, point: P) -> f64 {
        path.segments()
            .into_iter()
            .map(|(from, to)| closest_on_segment(path, from, to, point).1)
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn strokes_become_few_curves() {
        let wave: Vec<P> = (0..=200)
            .map(|step| step as f64)
            .map(|step| P::new(step * 3.0, (step / 30.0).sin() * 100.0))
            .collect();
        let path = fit_stroke(&wave, 2.0, 5.0).unwrap();
        assert!(!path.closed);
        assert!(path.nodes.len() <= 9, "{} nodes", path.nodes.len());
        assert!(path.nodes[1..path.nodes.len() - 1]
            .iter()
            .all(|node| node.smooth));
        assert!(wave.iter().all(|point| distance_to(&path, *point) < 2.5));
        assert_eq!(path.nodes[0].pos, wave[0]);
    }

    #[test]
    fn strokes_keep_corners_and_close_themselves() {
        let mut square = Vec::new();
        for (from, to) in [
            ((0.0, 0.0), (200.0, 0.0)),
            ((200.0, 0.0), (200.0, 200.0)),
            ((200.0, 200.0), (0.0, 200.0)),
            ((0.0, 200.0), (0.0, 2.0)),
        ] {
            let (from, to) = (P::new(from.0, from.1), P::new(to.0, to.1));
            square.extend((0..40).map(|step| from.lerp(to, step as f64 / 40.0)));
        }
        square.push(P::new(0.0, 2.0));
        let path = fit_stroke(&square, 2.0, 5.0).unwrap();
        assert!(path.closed);
        assert_eq!(path.nodes.len(), 4, "{:?}", path.nodes);
        for corner in [P::new(200.0, 0.0), P::new(200.0, 200.0), P::new(0.0, 200.0)] {
            assert!(path.nodes.iter().any(|node| node.pos.dist(corner) < 6.0));
        }
        assert_eq!(
            fit_stroke(&[P::ZERO, P::ZERO], 2.0, 5.0),
            None,
            "a click is no stroke"
        );
    }
}
