//! Filters that change the outline itself.
//!
//! They work node by node instead of on flattened polygons. Curves stay curves,
//! and masters that are compatible stay compatible.

use crate::drawing::{bounds, fit_points};
use crate::model::{Affine, Node, RPath, P};

/// A miter longer than this many times the distance is cut off.
const MITER_LIMIT: f64 = 4.0;
/// Handle length of a quarter circle, relative to its radius.
const KAPPA: f64 = 0.552_284_749_8;

fn unit(vector: P) -> Option<P> {
    let length = vector.len();
    (length > 1e-9).then(|| vector.mul(1.0 / length))
}

fn left_of(direction: P) -> P {
    P::new(-direction.y, direction.x)
}

/// Direction in which the outline leaves node `from` and arrives at node `to`.
fn directions(path: &RPath, from: usize, to: usize) -> Option<(P, P)> {
    let [p0, p1, p2, p3] = path.segment_points(from, to);
    let start = unit(p1.sub(p0)).or_else(|| unit(p2.sub(p0))).or_else(|| unit(p3.sub(p0)))?;
    let end = unit(p3.sub(p2)).or_else(|| unit(p3.sub(p1))).or_else(|| unit(p3.sub(p0)))?;
    Some((start, end))
}

/// Moves an outline sideways. Positive distances go to the right of the
/// drawing direction, which is the outside of a counter-clockwise contour.
pub fn offset_path(path: &RPath, distance: f64) -> RPath {
    let mut path = path.clone();
    path.merge_coincident_nodes(1e-6);
    let count = path.nodes.len();
    if count < 2 || distance == 0.0 {
        return path;
    }
    let mut arriving: Vec<Option<P>> = vec![None; count];
    let mut leaving: Vec<Option<P>> = vec![None; count];
    for (from, to) in path.segments() {
        if let Some((start, end)) = directions(&path, from, to) {
            leaving[from] = Some(start);
            arriving[to] = Some(end);
        }
    }
    let moved: Vec<P> = (0..count)
        .map(|index| {
            let outward = |direction: P| left_of(direction).mul(-1.0);
            let node = path.nodes[index].pos;
            match (arriving[index].map(outward), leaving[index].map(outward)) {
                (Some(a), Some(b)) => {
                    // The point both moved edges share.
                    let sum = a.add(b);
                    let scale = 1.0 + a.dot(b);
                    if scale > 1e-6 && sum.len() / scale <= MITER_LIMIT {
                        node.add(sum.mul(distance / scale))
                    } else {
                        let direction = unit(sum).unwrap_or(a);
                        node.add(direction.mul(distance * MITER_LIMIT))
                    }
                }
                (Some(side), None) | (None, Some(side)) => node.add(side.mul(distance)),
                (None, None) => node,
            }
        })
        .collect();
    let mut result = path.clone();
    for (node, pos) in result.nodes.iter_mut().zip(&moved) {
        node.pos = *pos;
    }
    for (from, to) in path.segments() {
        if path.is_line_segment(from, to) {
            continue;
        }
        // Handles grow with their segment, which keeps the curve parallel.
        let [p0, p1, p2, p3] = path.segment_points(from, to);
        let (Some((start, end)), old) = (directions(&path, from, to), p0.dist(p3)) else {
            continue;
        };
        let new = moved[from].dist(moved[to]);
        let radius = if old > 1e-6 { new / old } else { 1.0 };
        result.nodes[from].hout = start.mul(p0.dist(p1) * radius);
        result.nodes[to].hin = end.mul(-p2.dist(p3) * radius);
    }
    result
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    #[default]
    Butt,
    Square,
    Round,
}

/// The Offset Curve filter, as its dialog asks for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetCurveSettings {
    /// Distance the outline grows horizontally. Negative values shrink it.
    pub horizontal: f64,
    /// Distance the outline grows vertically. Negative values shrink it.
    pub vertical: f64,
    /// Offsets both sides and joins them into the outline of a stroke.
    pub make_stroke: bool,
    /// Keeps the vertical outer bounds in place when making a stroke.
    pub auto_stroke: bool,
    /// Where the stroke sits: 0 is left of the path, 100 is right of it.
    pub position: f64,
    /// Keeps one node for every node of the source. Otherwise extremes are
    /// inserted first, which follows the shape more closely.
    pub keep_compatible: bool,
    /// How the ends of an open stroke look.
    pub cap: Cap,
}

impl Default for OffsetCurveSettings {
    fn default() -> Self {
        Self {
            horizontal: 20.0,
            vertical: 20.0,
            make_stroke: false,
            auto_stroke: false,
            position: 50.0,
            keep_compatible: true,
            cap: Cap::Butt,
        }
    }
}

/// Direction to the right of the drawing direction.
fn right_of(direction: P) -> P {
    P::new(direction.y, -direction.x)
}

/// The step from a point of the outline to the offset outline. The two axes
/// are scaled independently, so stems become wider or narrower than bars.
fn offset_vector(direction: P, horizontal: f64, vertical: f64) -> P {
    let right = right_of(direction);
    P::new(right.x * horizontal, right.y * vertical)
}

/// Moves every node by `offset`, where the two components of `offset` are the
/// horizontal and vertical distances. Handles follow their segment.
fn offset_with_vector(path: &RPath, offset: P) -> RPath {
    let mut path = path.clone();
    path.merge_coincident_nodes(1e-6);
    let count = path.nodes.len();
    if count < 2 || offset.is_zero() {
        return path;
    }
    let mut arriving: Vec<Option<P>> = vec![None; count];
    let mut leaving: Vec<Option<P>> = vec![None; count];
    for (from, to) in path.segments() {
        if let Some((start, end)) = directions(&path, from, to) {
            leaving[from] = Some(start);
            arriving[to] = Some(end);
        }
    }
    let limit = MITER_LIMIT * offset.x.abs().max(offset.y.abs()).max(1e-9);
    let moved: Vec<P> = (0..count)
        .map(|index| {
            let node = path.nodes[index].pos;
            match (arriving[index], leaving[index]) {
                (Some(a), Some(b)) => {
                    // Where the two moved lines meet again.
                    let (oa, ob) = (
                        offset_vector(a, offset.x, offset.y),
                        offset_vector(b, offset.x, offset.y),
                    );
                    let cross = a.x * b.y - a.y * b.x;
                    if cross.abs() > 1e-9 {
                        let r = ob.sub(oa);
                        let t = (r.x * b.y - r.y * b.x) / cross;
                        let shift = a.mul(t).add(oa);
                        if shift.len() <= limit {
                            node.add(shift)
                        } else {
                            node.add(oa.lerp(ob, 0.5))
                        }
                    } else {
                        node.add(oa.lerp(ob, 0.5))
                    }
                }
                (Some(side), None) | (None, Some(side)) => {
                    node.add(offset_vector(side, offset.x, offset.y))
                }
                (None, None) => node,
            }
        })
        .collect();
    let mut result = path.clone();
    for (node, pos) in result.nodes.iter_mut().zip(&moved) {
        node.pos = *pos;
    }
    for (from, to) in path.segments() {
        if path.is_line_segment(from, to) {
            continue;
        }
        let (Some(start), Some(end)) = (leaving[from], arriving[to]) else {
            continue;
        };
        let [p0, p1, p2, p3] = path.segment_points(from, to);
        let old = p0.dist(p3);
        let new = moved[from].dist(moved[to]);
        let radius = if old > 1e-6 { new / old } else { 1.0 };
        let start_offset = offset_vector(start, offset.x, offset.y);
        let end_offset = offset_vector(end, offset.x, offset.y);
        let out = unit(p1.add(start_offset).sub(moved[from])).unwrap_or(start);
        let into = unit(p2.add(end_offset).sub(moved[to])).unwrap_or(end);
        result.nodes[from].hout = out.mul(p0.dist(p1) * radius);
        result.nodes[to].hin = into.mul(-p2.dist(p3) * radius);
    }
    result
}

/// Offsets a closed or open outline by an independent horizontal and vertical
/// distance. Positive values expand the outline.
pub fn offset_curve(path: &RPath, settings: OffsetCurveSettings) -> Vec<RPath> {
    let mut source = path.clone();
    source.merge_coincident_nodes(1e-6);
    if source.nodes.len() < 2 {
        return vec![source];
    }
    if !settings.keep_compatible {
        // Extremes make the two offset directions meet at the right places.
        source.add_extremes(0.0);
    }
    let (horizontal, vertical) = (settings.horizontal, settings.vertical);
    if !settings.make_stroke {
        return vec![offset_with_vector(&source, P::new(horizontal, vertical))];
    }
    if horizontal == 0.0 && vertical == 0.0 {
        return vec![source];
    }
    let position = (settings.position / 100.0).clamp(0.0, 1.0);
    if source.closed {
        let (low, high) = if settings.auto_stroke {
            // Keep the outside of every contour where it is and grow inwards.
            // Together with the centred horizontal band this keeps the
            // vertical dimensions of the drawing.
            let low = if source.signed_area() >= 0.0 {
                P::new(-horizontal * 0.5, -vertical)
            } else {
                P::new(-horizontal * 0.5, 0.0)
            };
            let high = if source.signed_area() >= 0.0 {
                P::new(horizontal * 0.5, 0.0)
            } else {
                P::new(horizontal * 0.5, vertical)
            };
            (low, high)
        } else {
            // 0 % puts the stroke left of the path, 100 % to its right.
            (
                P::new(-(1.0 - position) * horizontal, -(1.0 - position) * vertical),
                P::new(position * horizontal, position * vertical),
            )
        };
        let boundary = offset_with_vector(&source, high);
        let mut other = offset_with_vector(&source, low);
        other.reverse();
        return if source.signed_area() >= 0.0 {
            vec![boundary, other]
        } else {
            vec![other, boundary]
        };
    }

    let (low, high) = if settings.auto_stroke {
        // A path on the baseline grows upwards, one at the top grows down.
        let center = source
            .bbox()
            .map(|(min, max)| (min.y + max.y) * 0.5)
            .unwrap_or(0.0);
        if center <= 0.0 {
            (
                P::new(-horizontal * 0.5, -vertical),
                P::new(horizontal * 0.5, 0.0),
            )
        } else {
            (
                P::new(-horizontal * 0.5, 0.0),
                P::new(horizontal * 0.5, vertical),
            )
        }
    } else {
        (
            P::new(-(1.0 - position) * horizontal, -(1.0 - position) * vertical),
            P::new(position * horizontal, position * vertical),
        )
    };
    let mut right = offset_with_vector(&source, high);
    let mut left = offset_with_vector(&source, low);
    left.reverse();
    let segments = source.segments();
    let first = segments.first().and_then(|(from, to)| directions(&source, *from, *to));
    let last = segments.last().and_then(|(from, to)| directions(&source, *from, *to));
    let (Some((start, _)), Some((_, end))) = (first, last) else {
        return vec![source];
    };
    let Some(right_start) = right.nodes.first().map(|node| node.pos) else {
        return vec![source];
    };
    let Some(right_end) = right.nodes.last().map(|node| node.pos) else {
        return vec![source];
    };
    let Some(left_end) = left.nodes.first().map(|node| node.pos) else {
        return vec![source];
    };
    let Some(left_start) = left.nodes.last().map(|node| node.pos) else {
        return vec![source];
    };
    let end_half = right_end.dist(left_end) * 0.5;
    let start_half = right_start.dist(left_start) * 0.5;
    let turn = right.nodes.len();
    let mut nodes = std::mem::take(&mut right.nodes);
    add_cap(&mut nodes, left_end, end, settings.cap);
    let back = nodes.len();
    nodes.extend(left.nodes);
    add_cap(&mut nodes, right_start, start.mul(-1.0), settings.cap);
    if settings.cap == Cap::Round {
        nodes[back].hin = end.mul(end_half * KAPPA);
        nodes[0].hin = start.mul(-start_half * KAPPA);
        for index in [0, turn - 1, back, back + turn - 1] {
            nodes[index].smooth = true;
        }
    }
    let mut outline = RPath::new(nodes, true);
    if outline.signed_area() < 0.0 {
        outline.reverse_direction();
    }
    vec![outline]
}

/// Turns a line into the outline of a stroke along it.
pub fn expand_stroke(path: &RPath, width: f64, cap: Cap) -> Vec<RPath> {
    let half = width * 0.5;
    let mut spine = path.clone();
    spine.merge_coincident_nodes(1e-6);
    if spine.nodes.len() < 2 || half <= 0.0 {
        return Vec::new();
    }
    let right = offset_path(&spine, half);
    let mut left = offset_path(&spine, -half);
    left.reverse();
    if spine.closed {
        // Two contours in opposite directions leave the middle empty.
        return if spine.signed_area() >= 0.0 {
            vec![right, left]
        } else {
            vec![left, right]
        };
    }
    let segments = spine.segments();
    let first = segments.first().and_then(|(from, to)| directions(&spine, *from, *to));
    let last = segments.last().and_then(|(from, to)| directions(&spine, *from, *to));
    let (Some((start, _)), Some((_, end))) = (first, last) else {
        return Vec::new();
    };
    let mut nodes = right.nodes;
    let turn = nodes.len();
    add_cap(&mut nodes, left.nodes[0].pos, end, cap);
    let back = nodes.len();
    nodes.extend(left.nodes);
    let opening = nodes[0].pos;
    add_cap(&mut nodes, opening, start.mul(-1.0), cap);
    if cap == Cap::Round {
        // A round cap also arrives with a handle.
        nodes[back].hin = end.mul(half * KAPPA);
        nodes[0].hin = start.mul(-half * KAPPA);
        for index in [0, turn - 1, back, back + turn - 1] {
            nodes[index].smooth = true;
        }
    }
    let mut outline = RPath::new(nodes, true);
    if outline.signed_area() < 0.0 {
        outline.reverse_direction();
    }
    vec![outline]
}

/// Continues the nodes around an end of the stroke, towards the node at `next`.
/// `direction` points out of the stroke.
fn add_cap(nodes: &mut Vec<Node>, next: P, direction: P, cap: Cap) {
    let Some(last) = nodes.last_mut() else { return };
    let half = last.pos.dist(next) * 0.5;
    match cap {
        Cap::Butt => {}
        Cap::Square => {
            let shift = direction.mul(half);
            let (a, b) = (last.pos.add(shift), next.add(shift));
            nodes.push(Node::corner(a.x, a.y));
            nodes.push(Node::corner(b.x, b.y));
        }
        Cap::Round => {
            let center = last.pos.lerp(next, 0.5);
            let across = next.sub(last.pos).mul(0.5);
            let handle = across.mul(KAPPA);
            last.hout = direction.mul(half * KAPPA);
            let tip = center.add(direction.mul(half));
            nodes.push(Node::curve(tip, handle.mul(-1.0), handle));
        }
    }
}

/// Rounds the corners in `selected`, or every corner when it is empty. The
/// radius shrinks where the neighbouring segments are too short for it.
pub fn round_corners(path: &RPath, radius: f64, selected: &[usize]) -> RPath {
    let count = path.nodes.len();
    if count < 3 || radius <= 0.0 {
        return path.clone();
    }
    let segments = path.segments();
    let into = |index: usize| segments.iter().copied().find(|segment| segment.1 == index);
    let out_of = |index: usize| segments.iter().copied().find(|segment| segment.0 == index);
    let is_corner = |index: usize| {
        let node = &path.nodes[index];
        let chosen = selected.is_empty() || selected.contains(&index);
        let (Some(before), Some(after)) = (into(index), out_of(index)) else {
            return false;
        };
        let angle = match (directions(path, before.0, before.1), directions(path, after.0, after.1)) {
            (Some((_, arriving)), Some((leaving, _))) => arriving.dot(leaving),
            _ => 1.0,
        };
        chosen && !node.smooth && angle < 0.999
    };
    let corner: Vec<bool> = (0..count).map(is_corner).collect();
    if !corner.contains(&true) {
        return path.clone();
    }

    // Cut every segment first. Both its ends may lose a piece.
    struct Cut {
        curve: [P; 4],
        is_line: bool,
    }
    let cuts: Vec<Cut> = segments
        .iter()
        .map(|&(from, to)| {
            let is_line = path.is_line_segment(from, to);
            let mut curve = path.segment_points(from, to);
            if is_line {
                // Evenly spread handles make the cuts on a line exact.
                let (start, end) = (curve[0], curve[3]);
                curve = [start, start.lerp(end, 1.0 / 3.0), start.lerp(end, 2.0 / 3.0), end];
            }
            let length = curve_length(&curve);
            // Two rounded ends share the segment.
            let share = if corner[from] && corner[to] { 0.5 } else { 0.95 };
            let cut = radius.min(length * share);
            let low = if corner[from] { param_at(&curve, cut) } else { 0.0 };
            let high = if corner[to] { param_at(&curve, length - cut) } else { 1.0 };
            Cut {
                curve: part_of(&curve, low, high.max(low)),
                is_line,
            }
        })
        .collect();

    let mut nodes: Vec<Node> = Vec::new();
    for index in 0..count {
        let before = segments.iter().position(|segment| segment.1 == index).map(|at| &cuts[at]);
        let after = segments.iter().position(|segment| segment.0 == index).map(|at| &cuts[at]);
        let arriving = |cut: &Cut| if cut.is_line { P::ZERO } else { cut.curve[2].sub(cut.curve[3]) };
        let leaving = |cut: &Cut| if cut.is_line { P::ZERO } else { cut.curve[1].sub(cut.curve[0]) };
        if let (true, Some(before), Some(after)) = (corner[index], before, after) {
            let tip = path.nodes[index].pos;
            let (a, b) = (before.curve[3], after.curve[0]);
            nodes.push(Node {
                pos: a,
                hin: arriving(before),
                hout: tip.sub(a).mul(KAPPA),
                smooth: true,
                ..Node::corner(0.0, 0.0)
            });
            nodes.push(Node {
                pos: b,
                hin: tip.sub(b).mul(KAPPA),
                hout: leaving(after),
                smooth: true,
                ..Node::corner(0.0, 0.0)
            });
        } else {
            let mut node = path.nodes[index].clone();
            node.hin = before.map_or(P::ZERO, arriving);
            node.hout = after.map_or(P::ZERO, leaving);
            nodes.push(node);
        }
    }
    RPath::new(nodes, path.closed)
}

fn at(curve: &[P; 4], t: f64) -> P {
    let (a, b, c) = (curve[0].lerp(curve[1], t), curve[1].lerp(curve[2], t), curve[2].lerp(curve[3], t));
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}

const LENGTH_STEPS: usize = 64;

fn curve_length(curve: &[P; 4]) -> f64 {
    (0..LENGTH_STEPS)
        .map(|step| {
            let t = |step: usize| step as f64 / LENGTH_STEPS as f64;
            at(curve, t(step)).dist(at(curve, t(step + 1)))
        })
        .sum()
}

/// Parameter after `length` units of the curve.
fn param_at(curve: &[P; 4], length: f64) -> f64 {
    let mut walked = 0.0;
    for step in 0..LENGTH_STEPS {
        let t = |step: usize| step as f64 / LENGTH_STEPS as f64;
        let part = at(curve, t(step)).dist(at(curve, t(step + 1)));
        if walked + part >= length {
            let inside = if part > 0.0 { (length - walked) / part } else { 0.0 };
            return (step as f64 + inside.clamp(0.0, 1.0)) / LENGTH_STEPS as f64;
        }
        walked += part;
    }
    1.0
}

fn part_of(curve: &[P; 4], from: f64, to: f64) -> [P; 4] {
    let split = |curve: &[P; 4], t: f64| {
        let (a, b, c) =
            (curve[0].lerp(curve[1], t), curve[1].lerp(curve[2], t), curve[2].lerp(curve[3], t));
        let (d, e) = (a.lerp(b, t), b.lerp(c, t));
        let middle = d.lerp(e, t);
        ([curve[0], a, d, middle], [middle, e, c, curve[3]])
    };
    let left = split(curve, to).0;
    if to <= 1e-9 {
        return [curve[0]; 4];
    }
    split(&left, from / to).1
}

/// Draws the outline again with as few nodes as keep within `tolerance`.
/// Corners, extremes of the whole contour and lines stay.
pub fn simplify(path: &RPath, tolerance: f64) -> RPath {
    let mut path = path.clone();
    path.merge_coincident_nodes(1e-6);
    let count = path.nodes.len();
    if count < 3 || tolerance <= 0.0 {
        return path;
    }
    drop_nodes_in_lines(&mut path, tolerance);
    let count_before = count;
    let Some((min, max)) = bounds(path.nodes.iter().map(|node| node.pos)) else {
        return path;
    };
    let is_line = |from, to| path.is_line_segment(from, to);
    let count = path.nodes.len();
    let keeps = |index: usize| {
        let node = &path.nodes[index];
        let extreme = [(node.pos.x, min.x), (node.pos.x, max.x), (node.pos.y, min.y), (node.pos.y, max.y)]
            .iter()
            .any(|(value, limit)| (value - limit).abs() < 1e-6);
        let next_to_line = path
            .segments()
            .iter()
            .any(|&(from, to)| (from == index || to == index) && is_line(from, to));
        !node.smooth || extreme || next_to_line || (!path.closed && (index == 0 || index + 1 == count))
    };
    let mut fixed: Vec<usize> = (0..count).filter(|index| keeps(*index)).collect();
    if fixed.is_empty() {
        fixed.push(0);
    }
    let mut nodes: Vec<Node> = Vec::new();
    let pieces = if path.closed { fixed.len() } else { fixed.len() - 1 };
    for piece in 0..pieces {
        let from = fixed[piece];
        let to = fixed[(piece + 1) % fixed.len()];
        let steps = if to > from { to - from } else { to + count - from };
        let mut first = path.nodes[from].clone();
        first.hout = P::ZERO;
        match nodes.last_mut() {
            Some(last) if piece > 0 => last.hout = P::ZERO,
            _ => nodes.push(first),
        }
        let through: Vec<usize> = (0..=steps).map(|step| (from + step) % count).collect();
        let old = || through.windows(2).map(|pair| path.segment_points(pair[0], pair[1]));
        let curves = if steps == 1 {
            old().collect()
        } else {
            let mut points = vec![path.nodes[from].pos];
            for curve in old() {
                points.extend((1..=16).map(|step| at(&curve, step as f64 / 16.0)));
            }
            let start = old().next().and_then(|c| unit(c[1].sub(c[0])));
            let end = old().last().and_then(|c| unit(c[2].sub(c[3])));
            let fitted = fit_points(&points, start, end, tolerance);
            // A fit that needs as many curves is no improvement.
            if fitted.len() < steps { fitted } else { old().collect() }
        };
        let line = steps == 1 && is_line(from, to);
        for [a, b, c, d] in curves {
            if let Some(last) = nodes.last_mut() {
                last.hout = if line { P::ZERO } else { b.sub(a) };
            }
            let mut node = Node::corner(d.x, d.y);
            node.hin = if line { P::ZERO } else { c.sub(d) };
            node.smooth = true;
            nodes.push(node);
        }
        if let Some(last) = nodes.last_mut() {
            last.smooth = path.nodes[to].smooth;
        }
    }
    if path.closed && nodes.len() > 1 {
        if let Some(end) = nodes.pop() {
            nodes[0].hin = end.hin;
        }
    }
    if nodes.len() < count_before && nodes.len() >= 2 {
        RPath::new(nodes, path.closed)
    } else {
        path
    }
}

/// Removes nodes that only divide a straight line.
fn drop_nodes_in_lines(path: &mut RPath, tolerance: f64) {
    let mut index = 0;
    while path.nodes.len() > 3 && index < path.nodes.len() {
        let count = path.nodes.len();
        if !path.closed && (index == 0 || index + 1 == count) {
            index += 1;
            continue;
        }
        let (before, after) = ((index + count - 1) % count, (index + 1) % count);
        let lines = path.is_line_segment(before, index) && path.is_line_segment(index, after);
        let (a, b, node) = (path.nodes[before].pos, path.nodes[after].pos, path.nodes[index].pos);
        let along = unit(b.sub(a));
        let distance = along.map_or(f64::INFINITY, |along| left_of(along).dot(node.sub(a)).abs());
        let between = node.sub(a).dot(b.sub(node)) >= 0.0;
        if lines && between && distance <= tolerance.min(1.0) {
            path.nodes.remove(index);
        } else {
            index += 1;
        }
    }
}

/// Slant around the baseline by `degrees` to the right.
pub fn slant(degrees: f64) -> Affine {
    Affine {
        c: degrees.clamp(-60.0, 60.0).to_radians().tan(),
        ..Affine::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(paths: &[RPath]) -> f64 {
        paths.iter().map(RPath::signed_area).sum()
    }

    #[test]
    fn offsetting_keeps_the_structure_and_the_shape() {
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let bigger = offset_path(&square, 10.0);
        assert_eq!(bigger.bbox(), Some((P::new(-10.0, -10.0), P::new(110.0, 110.0))));
        assert_eq!(bigger.nodes.len(), 4);
        assert_eq!(offset_path(&bigger, -10.0).bbox(), square.bbox());

        // RPath::ellipse runs clockwise, so its outside is on the left.
        let circle = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
        let bigger = offset_path(&circle, -20.0);
        for (from, to) in bigger.segments() {
            for step in 0..=8 {
                let radius = bigger.point_at(from, to, step as f64 / 8.0).len();
                assert!((radius - 120.0).abs() < 0.1, "{radius}");
            }
        }
        // A hairpin must not shoot off into the distance.
        let spike = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(500.0, 1.0), Node::corner(0.0, 2.0)],
            true,
        );
        let (_, max) = offset_path(&spike, 10.0).bbox().unwrap();
        assert!(max.x <= 540.1);
    }

    #[test]
    fn offset_curve_offsets_horizontally_and_vertically_on_its_own() {
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let wider = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: 10.0,
                vertical: 20.0,
                ..Default::default()
            },
        );
        assert_eq!(wider.len(), 1);
        assert_eq!(wider[0].bbox(), Some((P::new(-10.0, -20.0), P::new(110.0, 120.0))));
        assert_eq!(wider[0].nodes.len(), 4);

        let smaller = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: -5.0,
                vertical: -10.0,
                ..Default::default()
            },
        );
        assert_eq!(smaller[0].bbox(), Some((P::new(5.0, 10.0), P::new(95.0, 90.0))));
    }

    #[test]
    fn offset_curve_makes_strokes_with_a_position_and_without_overshoot() {
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let stroke = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                ..Default::default()
            },
        );
        assert_eq!(stroke.len(), 2);
        assert!((area(&stroke) - 8000.0).abs() < 1e-6, "{}", area(&stroke));

        let auto = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                auto_stroke: true,
                ..Default::default()
            },
        );
        let (min, max) = auto
            .iter()
            .flat_map(|path| path.bbox())
            .reduce(|(min, max), (a, b)| (P::new(min.x.min(a.x), min.y.min(a.y)), P::new(max.x.max(b.x), max.y.max(b.y))))
            .unwrap();
        assert_eq!(min, P::new(-10.0, 0.0));
        assert_eq!(max, P::new(110.0, 100.0));
        assert!((area(&auto) - 7200.0).abs() < 1e-6, "{}", area(&auto));

        let line = RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(200.0, 0.0)], false);
        let open = offset_curve(
            &line,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                ..Default::default()
            },
        );
        assert_eq!(open[0].bbox(), Some((P::new(0.0, -10.0), P::new(200.0, 10.0))));
        let left = offset_curve(
            &line,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                position: 0.0,
                ..Default::default()
            },
        );
        assert_eq!(left[0].bbox(), Some((P::new(0.0, 0.0), P::new(200.0, 20.0))));
        let right = offset_curve(
            &line,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                position: 100.0,
                ..Default::default()
            },
        );
        assert_eq!(right[0].bbox(), Some((P::new(0.0, -20.0), P::new(200.0, 0.0))));
    }

    #[test]
    fn strokes_have_their_width_and_caps() {
        let line = RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(200.0, 0.0)], false);
        let butt = expand_stroke(&line, 40.0, Cap::Butt);
        assert_eq!(butt[0].bbox(), Some((P::new(0.0, -20.0), P::new(200.0, 20.0))));
        let square = expand_stroke(&line, 40.0, Cap::Square);
        assert_eq!(square[0].bbox(), Some((P::new(-20.0, -20.0), P::new(220.0, 20.0))));
        let round = expand_stroke(&line, 40.0, Cap::Round);
        let expected = 200.0 * 40.0 + std::f64::consts::PI * 400.0;
        assert!((area(&round) - expected).abs() < 15.0, "{} {expected}", area(&round));
        assert!(round[0].nodes.iter().all(|node| node.smooth || !node.hout.is_zero()));
        let ring = expand_stroke(&RPath::rectangle(0.0, 0.0, 100.0, 100.0), 20.0, Cap::Butt);
        assert!((area(&ring) - (120.0 * 120.0 - 80.0 * 80.0)).abs() < 1e-6);
        assert!(expand_stroke(&line, 0.0, Cap::Butt).is_empty());
    }

    #[test]
    fn corners_become_quarter_circles() {
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let round = round_corners(&square, 20.0, &[]);
        assert_eq!(round.nodes.len(), 8);
        let expected = 10_000.0 - (4.0 - std::f64::consts::PI) * 400.0;
        assert!((round.signed_area() - expected).abs() < 1.0, "{}", round.signed_area());
        assert_eq!(round.bbox(), square.bbox());
        let one = round_corners(&square, 20.0, &[2]);
        assert_eq!(one.nodes.len(), 5);
        assert_eq!(one.nodes[0].pos, P::ZERO);
        // The largest possible radius turns the square into a circle.
        let full = round_corners(&square, 500.0, &[]);
        assert!((full.signed_area() - std::f64::consts::PI * 2500.0).abs() < 10.0);
        assert_eq!(round_corners(&round, 20.0, &[]), round, "smooth nodes are no corners");
    }

    #[test]
    fn simplifying_removes_what_the_shape_does_not_need() {
        let mut circle = RPath::ellipse(0.0, 0.0, 200.0, 200.0);
        for index in (0..4).rev() {
            circle.split_segment(index, 0.3);
            circle.split_segment(index + 1, 0.6);
        }
        assert_eq!(circle.nodes.len(), 12);
        let simple = simplify(&circle, 1.0);
        assert_eq!(simple.nodes.len(), 4, "{:?}", simple.nodes);
        assert!(simple.nodes.iter().all(|node| node.smooth));
        assert!((simple.signed_area() - circle.signed_area()).abs() < 700.0);

        let mut square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        square.split_segment(0, 0.5);
        square.split_segment(4, 0.5);
        assert_eq!(simplify(&square, 1.0), RPath::rectangle(0.0, 0.0, 100.0, 100.0));
        let open = RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(9.0, 0.0)], false);
        assert_eq!(simplify(&open, 1.0), open);
    }

    #[test]
    fn slanting_leans_to_the_right() {
        let top = slant(45.0).apply(P::new(0.0, 100.0));
        assert!((top.x - 100.0).abs() < 1e-9 && top.y == 100.0);
        assert_eq!(slant(10.0).apply(P::new(30.0, 0.0)), P::new(30.0, 0.0));
    }
}
