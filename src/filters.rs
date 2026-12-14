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

pub(crate) fn left_of(direction: P) -> P {
    P::new(-direction.y, direction.x)
}

/// Direction in which the outline leaves node `from` and arrives at node `to`.
pub(crate) fn directions(path: &RPath, from: usize, to: usize) -> Option<(P, P)> {
    let [p0, p1, p2, p3] = path.segment_points(from, to);
    let start = unit(p1.sub(p0))
        .or_else(|| unit(p2.sub(p0)))
        .or_else(|| unit(p3.sub(p0)))?;
    let end = unit(p3.sub(p2))
        .or_else(|| unit(p3.sub(p1)))
        .or_else(|| unit(p3.sub(p0)))?;
    Some((start, end))
}

/// Moves an outline sideways. Positive distances go to the right of the
/// drawing direction, which is the outside of a counter-clockwise contour.
/// Keeps one node for every node, so compatible masters stay compatible; the
/// result is not cleaned and may cross itself.
pub fn offset_path(path: &RPath, distance: f64) -> RPath {
    offset_raw(path, P::new(distance, distance), Join::Miter, true, false).0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    #[default]
    Butt,
    Square,
    Round,
}

/// How the offset outline goes around the outside of a corner. The inside of
/// a corner always meets in one point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    /// A sharp corner. Beyond the miter limit it is cut off straight, or,
    /// while the outline is kept compatible, shortened to the limit.
    #[default]
    Miter,
    /// An arc around the corner.
    Round,
    /// A straight cut across the corner.
    Bevel,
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
    /// inserted first and curves are split where one curve cannot follow
    /// the offset closely enough.
    pub keep_compatible: bool,
    /// How the ends of an open stroke look.
    pub cap: Cap,
    /// How the outline goes around the outside of corners.
    pub join: Join,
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
            join: Join::Miter,
        }
    }
}

/// Direction to the right of the drawing direction.
fn right_of(direction: P) -> P {
    P::new(direction.y, -direction.x)
}

/// The step from a point of the outline to the offset outline. The two axes
/// are scaled independently, so stems become wider or narrower than bars.
/// It is linear in `direction`, which the round join relies on.
fn offset_vector(direction: P, horizontal: f64, vertical: f64) -> P {
    let right = right_of(direction);
    P::new(right.x * horizontal, right.y * vertical)
}

fn shift(direction: P, offset: P) -> P {
    offset_vector(direction, offset.x, offset.y)
}

fn bezier(c: &[P; 4], t: f64) -> P {
    let u = 1.0 - t;
    c[0].mul(u * u * u)
        .add(c[1].mul(3.0 * u * u * t))
        .add(c[2].mul(3.0 * u * t * t))
        .add(c[3].mul(t * t * t))
}

fn bezier_slope(c: &[P; 4], t: f64) -> P {
    let u = 1.0 - t;
    c[1].sub(c[0])
        .mul(3.0 * u * u)
        .add(c[2].sub(c[1]).mul(6.0 * u * t))
        .add(c[3].sub(c[2]).mul(3.0 * t * t))
}

fn bezier_bend(c: &[P; 4], t: f64) -> P {
    let first = c[2].sub(c[1].mul(2.0)).add(c[0]);
    let second = c[3].sub(c[2].mul(2.0)).add(c[1]);
    first.mul(6.0 * (1.0 - t)).add(second.mul(6.0 * t))
}

/// Splits a cubic at `t` (de Casteljau).
fn split_bezier(c: &[P; 4], t: f64) -> ([P; 4], [P; 4]) {
    let ab = c[0].lerp(c[1], t);
    let bc = c[1].lerp(c[2], t);
    let cd = c[2].lerp(c[3], t);
    let abc = ab.lerp(bc, t);
    let bcd = bc.lerp(cd, t);
    let middle = abc.lerp(bcd, t);
    ([c[0], ab, abc, middle], [middle, bcd, cd, c[3]])
}

/// Distance from `point` to the curve, searched from parameter `guess`.
fn distance_to_bezier(curve: &[P; 4], point: P, guess: f64) -> f64 {
    let t = nearest_parameter(curve, point, guess);
    [bezier(curve, t), curve[0], curve[3]]
        .iter()
        .map(|candidate| candidate.dist(point))
        .fold(f64::INFINITY, f64::min)
}

/// The parameter of the point on the curve nearest to `point`, by Newton
/// steps from `guess`.
fn nearest_parameter(curve: &[P; 4], point: P, guess: f64) -> f64 {
    let mut t = guess.clamp(0.0, 1.0);
    for _ in 0..6 {
        let offset = bezier(curve, t).sub(point);
        let slope = bezier_slope(curve, t);
        let numerator = offset.dot(slope);
        let denominator = slope.dot(slope) + offset.dot(bezier_bend(curve, t));
        if denominator.abs() < 1e-12 {
            break;
        }
        t = (t - numerator / denominator).clamp(0.0, 1.0);
    }
    t
}

/// Points of the exact offset of `curve` at a few parameters, for fitting
/// and for measuring how closely a fit follows it.
const SAMPLES: usize = 16;

fn offset_samples(curve: &[P; 4], start: P, end: P, offset: P) -> Vec<(f64, P)> {
    (1..SAMPLES)
        .map(|step| {
            let t = step as f64 / SAMPLES as f64;
            let direction = unit(bezier_slope(curve, t))
                .or_else(|| {
                    unit(bezier(curve, (t + 1e-3).min(1.0)).sub(bezier(curve, (t - 1e-3).max(0.0))))
                })
                .unwrap_or(if t < 0.5 { start } else { end });
            (t, bezier(curve, t).add(shift(direction, offset)))
        })
        .collect()
}

/// A cubic from `q0` to `q3` leaving along `start` and arriving along `end`,
/// with the two handle lengths that follow `samples` best (least squares).
fn fit_handles(curve: &[P; 4], q0: P, q3: P, start: P, end: P, samples: &[(f64, P)]) -> [P; 4] {
    let (mut c11, mut c12, mut c22, mut x1, mut x2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for &(t, point) in samples {
        let u = 1.0 - t;
        let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let a1 = start.mul(b1);
        let a2 = end.mul(-b2);
        let rest = point.sub(q0.mul(b0 + b1)).sub(q3.mul(b2 + b3));
        c11 += a1.dot(a1);
        c12 += a1.dot(a2);
        c22 += a2.dot(a2);
        x1 += a1.dot(rest);
        x2 += a2.dot(rest);
    }
    let determinant = c11 * c22 - c12 * c12;
    let chord = q0.dist(q3);
    let solved = (determinant.abs() > 1e-12).then(|| {
        (
            (x1 * c22 - x2 * c12) / determinant,
            (c11 * x2 - c12 * x1) / determinant,
        )
    });
    let (alpha, beta) = match solved {
        Some((alpha, beta))
            if alpha >= 0.0 && beta >= 0.0 && alpha <= chord * 3.0 && beta <= chord * 3.0 =>
        {
            (alpha, beta)
        }
        // Where the offset turns back on itself no positive handles fit; the
        // handles then grow with their segment, which the clean-up trims.
        _ => {
            let old = curve[0].dist(curve[3]);
            let ratio = if old > 1e-6 { chord / old } else { 1.0 };
            (
                curve[0].dist(curve[1]) * ratio,
                curve[2].dist(curve[3]) * ratio,
            )
        }
    };
    [q0, q0.add(start.mul(alpha)), q3.sub(end.mul(beta)), q3]
}

/// Cubic pieces that run parallel to `curve`. A curve keeps its direction at
/// both ends, so the handles keep theirs and only their lengths are fitted.
/// Where one cubic misses the exact offset by more than `tolerance` and
/// `split` allows it, the curve is halved and each half fitted again.
#[allow(clippy::too_many_arguments)]
fn offset_bezier(
    curve: [P; 4],
    start: P,
    end: P,
    offset: P,
    tolerance: f64,
    split: bool,
    depth: usize,
    out: &mut Vec<[P; 4]>,
) {
    let q0 = curve[0].add(shift(start, offset));
    let q3 = curve[3].add(shift(end, offset));
    let mut samples = offset_samples(&curve, start, end, offset);
    let error_of = |fitted: &[P; 4], samples: &[(f64, P)]| {
        samples
            .iter()
            .map(|&(t, point)| distance_to_bezier(fitted, point, t))
            .fold(0.0, f64::max)
    };
    let mut fitted = fit_handles(&curve, q0, q3, start, end, &samples);
    let mut error = error_of(&fitted, &samples);
    // The offset runs faster or slower than its source, so the parameters
    // of the samples are found again on the fitted curve and fitted anew.
    for _ in 0..6 {
        if error <= tolerance * 0.25 {
            break;
        }
        for sample in &mut samples {
            sample.0 = nearest_parameter(&fitted, sample.1, sample.0);
        }
        let again = fit_handles(&curve, q0, q3, start, end, &samples);
        let again_error = error_of(&again, &samples);
        if again_error >= error {
            break;
        }
        (fitted, error) = (again, again_error);
    }
    if split && depth < 4 {
        let middle = unit(bezier_slope(&curve, 0.5));
        if let (true, Some(middle)) = (error > tolerance, middle) {
            let (first, second) = split_bezier(&curve, 0.5);
            offset_bezier(
                first,
                start,
                middle,
                offset,
                tolerance,
                split,
                depth + 1,
                out,
            );
            offset_bezier(
                second,
                middle,
                end,
                offset,
                tolerance,
                split,
                depth + 1,
                out,
            );
            return;
        }
    }
    out.push(fitted);
}

/// Nodes of a round join: the offset of every direction between `a` and `b`
/// traces an arc (an ellipse when the two axes differ).
fn round_join(center: P, a: P, b: P, offset: P) -> Vec<Node> {
    let mut angle = (a.x * b.y - a.y * b.x).atan2(a.dot(b));
    if std::f64::consts::PI - angle.abs() < 1e-6 {
        // A hairpin: go round the tip, on the side the offset grows to.
        angle = if offset.x + offset.y >= 0.0 {
            std::f64::consts::PI
        } else {
            -std::f64::consts::PI
        };
    }
    let pieces = (angle.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = angle / pieces as f64;
    let reach = 4.0 / 3.0 * (step / 4.0).tan();
    let rotate = |theta: f64| {
        let (sin, cos) = theta.sin_cos();
        P::new(a.x * cos - a.y * sin, a.x * sin + a.y * cos)
    };
    let even = offset.x == offset.y;
    (0..=pieces)
        .map(|index| {
            let direction = rotate(step * index as f64);
            let handle = shift(left_of(direction).mul(reach), offset);
            let mut node = Node::corner(0.0, 0.0);
            node.pos = center.add(shift(direction, offset));
            if index > 0 {
                node.hin = handle.mul(-1.0);
            }
            if index < pieces {
                node.hout = handle;
            }
            node.smooth = even || (index > 0 && index < pieces);
            node
        })
        .collect()
}

/// Offsets one contour segment by segment. Lines move along their normal;
/// curves are fitted to their exact offset. Corners are joined as `join`
/// asks on their outside. On their inside the two edges meet in one point,
/// which keeps one node per node; with `exact` they run back through the
/// corner instead, so that filling by winding sign trims them exactly, also
/// where the offset eats up a whole part. The result may cross itself; see
/// [`offset_curve`] for the cleaned outline.
///
/// Also says whether every segment still runs the way its source does. A
/// segment that turned round means the meeting points folded the outline
/// over, which only the exact offset can resolve.
fn offset_raw(
    path: &RPath,
    offset: P,
    join: Join,
    keep_compatible: bool,
    exact: bool,
) -> (RPath, bool) {
    let mut path = path.clone();
    path.merge_coincident_nodes(1e-6);
    let count = path.nodes.len();
    if count < 2 || offset.is_zero() {
        return (path, true);
    }
    let segments = path.segments();
    let Some(directions): Option<Vec<(P, P)>> = segments
        .iter()
        .map(|&(from, to)| directions(&path, from, to))
        .collect()
    else {
        return (path, true);
    };
    let reach = offset.x.abs().max(offset.y.abs());
    let limit = MITER_LIMIT * reach;
    // Coordinates are rounded to whole units afterwards; a tighter fit than
    // half a percent of the offset would not show.
    let tolerance = (reach * 0.005).max(0.05);
    let pieces: Vec<Vec<[P; 4]>> = segments
        .iter()
        .zip(&directions)
        .map(|(&(from, to), &(start, end))| {
            let curve = path.segment_points(from, to);
            if path.is_line_segment(from, to) {
                let a = curve[0].add(shift(start, offset));
                let b = curve[3].add(shift(end, offset));
                vec![[a, a, b, b]]
            } else {
                let mut out = Vec::new();
                offset_bezier(
                    curve,
                    start,
                    end,
                    offset,
                    tolerance,
                    !keep_compatible,
                    0,
                    &mut out,
                );
                out
            }
        })
        .collect();

    let mut nodes: Vec<Node> = Vec::with_capacity(count);
    // The first and the last output node of every source node.
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(count);
    for index in 0..count {
        let source = &path.nodes[index];
        let arriving =
            (path.closed || index > 0).then(|| (index + segments.len() - 1) % segments.len());
        let leaving = (path.closed || index + 1 < count).then_some(index);
        let arriving_end = arriving.map(|segment| pieces[segment][pieces[segment].len() - 1]);
        let leaving_start = leaving.map(|segment| pieces[segment][0]);
        let mut joined: Vec<Node> = match (arriving_end, leaving_start) {
            (Some(curve), None) => vec![Node::corner(curve[3].x, curve[3].y)],
            (None, Some(curve)) => vec![Node::corner(curve[0].x, curve[0].y)],
            (None, None) => vec![source.clone()],
            (Some(before), Some(after)) => {
                let (e, s) = (before[3], after[0]);
                let a = directions[arriving.unwrap_or(0)].1;
                let b = directions[leaving.unwrap_or(0)].0;
                let point = |pos: P| {
                    let mut node = Node::corner(pos.x, pos.y);
                    node.smooth = source.smooth;
                    node
                };
                if e.dist(s) < 1e-6 {
                    vec![point(e)]
                } else {
                    let cross = a.x * b.y - a.y * b.x;
                    let gap = s.sub(e);
                    // How far along `a` the two offset edges meet; behind the
                    // corner (negative) they overlap, which is the inside.
                    let along = (cross.abs() > 1e-9).then(|| (gap.x * b.y - gap.y * b.x) / cross);
                    let corner = source.pos;
                    match along {
                        Some(along) if along <= 0.0 && exact => {
                            vec![
                                Node::corner(e.x, e.y),
                                Node::corner(corner.x, corner.y),
                                Node::corner(s.x, s.y),
                            ]
                        }
                        Some(along) if along <= 0.0 => {
                            let meet = e.add(a.mul(along));
                            let pos = if meet.dist(corner) <= limit {
                                meet
                            } else {
                                corner.add(unit(meet.sub(corner)).unwrap_or(a).mul(limit))
                            };
                            vec![point(pos)]
                        }
                        _ => {
                            let meet = along.map(|along| e.add(a.mul(along)));
                            let within = meet.filter(|meet| meet.dist(corner) <= limit);
                            match (join, within) {
                                (Join::Miter, Some(meet)) => vec![point(meet)],
                                (Join::Miter, None) if keep_compatible && !exact => {
                                    let towards =
                                        meet.and_then(|meet| unit(meet.sub(corner))).unwrap_or(a);
                                    vec![point(corner.add(towards.mul(limit)))]
                                }
                                (Join::Round, _) => round_join(corner, a, b, offset),
                                _ => vec![Node::corner(e.x, e.y), Node::corner(s.x, s.y)],
                            }
                        }
                    }
                }
            }
        };
        if let (Some(curve), Some(first)) = (arriving_end, joined.first_mut()) {
            first.hin = curve[2].sub(curve[3]);
        }
        if let (Some(curve), Some(last)) = (leaving_start, joined.last_mut()) {
            last.hout = curve[1].sub(curve[0]);
        }
        spans.push((nodes.len(), nodes.len() + joined.len() - 1));
        nodes.extend(joined);
        // Further pieces of a segment that had to be split.
        if let Some(segment) = leaving {
            let parts = &pieces[segment];
            for part in 1..parts.len() {
                let mut node = Node::corner(parts[part][0].x, parts[part][0].y);
                node.hin = parts[part - 1][2].sub(parts[part][0]);
                node.hout = parts[part][1].sub(parts[part][0]);
                node.smooth = true;
                nodes.push(node);
            }
        }
    }
    for node in &mut nodes {
        // Line pieces carry their end points as controls.
        if node.hin.len() < 1e-9 {
            node.hin = P::ZERO;
        }
        if node.hout.len() < 1e-9 {
            node.hout = P::ZERO;
        }
    }
    let upright = segments.iter().all(|&(from, to)| {
        let source = path.nodes[to].pos.sub(path.nodes[from].pos);
        let moved = nodes[spans[to].0].pos.sub(nodes[spans[from].1].pos);
        source.len() < 1e-6 || moved.dot(source) > 0.0
    });
    (RPath::new(nodes, path.closed), upright)
}

/// Chooses between the two ways of offsetting. `quick` keeps one node per
/// node and is taken when it runs the way its source does and crosses
/// nothing. Otherwise `exact` is cleaned: loops, turned-over parts and
/// bridges across narrow places go, and a part the offset eats up
/// disappears. `positive` names the winding of the filled area.
fn settle(
    quick: Vec<(RPath, bool)>,
    exact: impl FnOnce() -> Vec<RPath>,
    positive: bool,
) -> Vec<RPath> {
    let upright = quick.iter().all(|(_, upright)| *upright);
    let paths: Vec<RPath> = quick.into_iter().map(|(path, _)| path).collect();
    if paths.is_empty() || paths.iter().any(|path| !path.closed) {
        return paths;
    }
    if upright && crate::boolean::clean_signed(&paths, positive, CLEAN_UPEM).is_none() {
        return paths;
    }
    let exact = exact();
    crate::boolean::clean_signed(&exact, positive, CLEAN_UPEM).unwrap_or(exact)
}

/// Flattening fineness of the clean-up, as for a font of 1000 units.
const CLEAN_UPEM: f64 = 1000.0;

/// Joins the two sides of an open stroke with its caps. `left` already runs
/// backwards. `start` and `end` are the directions of the path at its ends.
fn open_stroke(right: RPath, left: RPath, start: P, end: P, cap: Cap) -> Option<RPath> {
    let right_start = right.nodes.first()?.pos;
    let right_end = right.nodes.last()?.pos;
    let left_end = left.nodes.first()?.pos;
    let left_start = left.nodes.last()?.pos;
    let end_half = right_end.dist(left_end) * 0.5;
    let start_half = right_start.dist(left_start) * 0.5;
    // The sides can have different numbers of nodes: corners are joined on
    // the outside only.
    let (turn, left_count) = (right.nodes.len(), left.nodes.len());
    let mut nodes = right.nodes;
    add_cap(&mut nodes, left_end, end, cap);
    let back = nodes.len();
    nodes.extend(left.nodes);
    add_cap(&mut nodes, right_start, start.mul(-1.0), cap);
    if cap == Cap::Round {
        nodes[back].hin = end.mul(end_half * KAPPA);
        nodes[0].hin = start.mul(-start_half * KAPPA);
        for index in [0, turn - 1, back, back + left_count - 1] {
            nodes[index].smooth = true;
        }
    }
    let mut outline = RPath::new(nodes, true);
    if outline.signed_area() < 0.0 {
        outline.reverse_direction();
    }
    Some(outline)
}

/// Offsets a closed or open outline by an independent horizontal and vertical
/// distance. Positive values expand the outline. Closed results are cleaned
/// of loops and overlaps; a contour that the offset eats up disappears.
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
    let compatible = settings.keep_compatible;
    let join = settings.join;
    let side = |offset: P, exact: bool| offset_raw(&source, offset, join, compatible, exact);
    if !settings.make_stroke {
        let offset = P::new(settings.horizontal, settings.vertical);
        if offset.is_zero() {
            return vec![source];
        }
        return settle(
            vec![side(offset, false)],
            || vec![side(offset, true).0],
            source.signed_area() >= 0.0,
        );
    }
    // A stroke has a width, whatever sign it was typed with.
    let (horizontal, vertical) = (settings.horizontal.abs(), settings.vertical.abs());
    if horizontal == 0.0 && vertical == 0.0 {
        return vec![source];
    }
    let position = (settings.position / 100.0).clamp(0.0, 1.0);
    let placed = (
        P::new(-(1.0 - position) * horizontal, -(1.0 - position) * vertical),
        P::new(position * horizontal, position * vertical),
    );
    if source.closed {
        let outward = source.signed_area() >= 0.0;
        // 0 % puts the stroke left of the path, 100 % to its right. Auto
        // Stroke keeps the outside of every contour where it is and grows
        // inwards; with the centred horizontal band this keeps the vertical
        // dimensions of the drawing.
        let (low, high) = match (settings.auto_stroke, outward) {
            (false, _) => placed,
            (true, true) => (
                P::new(-horizontal * 0.5, -vertical),
                P::new(horizontal * 0.5, 0.0),
            ),
            (true, false) => (
                P::new(-horizontal * 0.5, 0.0),
                P::new(horizontal * 0.5, vertical),
            ),
        };
        // Both rings wind so that the stroke between them counts positive.
        let rings = |exact: bool| {
            let (boundary, fine) = side(high, exact);
            let (mut other, other_fine) = side(low, exact);
            other.reverse();
            if outward {
                vec![(boundary, fine), (other, other_fine)]
            } else {
                vec![(other, other_fine), (boundary, fine)]
            }
        };
        let exact = || rings(true).into_iter().map(|(path, _)| path).collect();
        return settle(rings(false), exact, true);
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
        placed
    };
    let segments = source.segments();
    let first = segments
        .first()
        .and_then(|(from, to)| directions(&source, *from, *to));
    let last = segments
        .last()
        .and_then(|(from, to)| directions(&source, *from, *to));
    let (Some((start, _)), Some((_, end))) = (first, last) else {
        return vec![source];
    };
    let outline = |exact: bool| {
        let (right, right_fine) = side(high, exact);
        let (mut left, left_fine) = side(low, exact);
        left.reverse();
        open_stroke(right, left, start, end, settings.cap)
            .map(|outline| (outline, right_fine && left_fine))
    };
    let Some(quick) = outline(false) else {
        return vec![source];
    };
    settle(
        vec![quick],
        || outline(true).map(|(path, _)| path).into_iter().collect(),
        true,
    )
}

/// Turns a line into the outline of a stroke along it.
pub fn expand_stroke(path: &RPath, width: f64, cap: Cap) -> Vec<RPath> {
    let mut spine = path.clone();
    spine.merge_coincident_nodes(1e-6);
    if spine.nodes.len() < 2 || width <= 0.0 {
        return Vec::new();
    }
    offset_curve(
        &spine,
        OffsetCurveSettings {
            horizontal: width,
            vertical: width,
            make_stroke: true,
            auto_stroke: false,
            position: 50.0,
            keep_compatible: true,
            cap,
            join: Join::Miter,
        },
    )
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
        let angle = match (
            directions(path, before.0, before.1),
            directions(path, after.0, after.1),
        ) {
            (Some((_, arriving)), Some((leaving, _))) => arriving.dot(leaving),
            _ => 1.0,
        };
        // A serif already shapes its corner.
        chosen && !node.smooth && node.serif.is_none() && angle < 0.999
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
                curve = [
                    start,
                    start.lerp(end, 1.0 / 3.0),
                    start.lerp(end, 2.0 / 3.0),
                    end,
                ];
            }
            let length = curve_length(&curve);
            // Two rounded ends share the segment.
            let share = if corner[from] && corner[to] {
                0.5
            } else {
                0.95
            };
            let cut = radius.min(length * share);
            let low = if corner[from] {
                param_at(&curve, cut)
            } else {
                0.0
            };
            let high = if corner[to] {
                param_at(&curve, length - cut)
            } else {
                1.0
            };
            Cut {
                curve: part_of(&curve, low, high.max(low)),
                is_line,
            }
        })
        .collect();

    let mut nodes: Vec<Node> = Vec::new();
    for index in 0..count {
        let before = segments
            .iter()
            .position(|segment| segment.1 == index)
            .map(|at| &cuts[at]);
        let after = segments
            .iter()
            .position(|segment| segment.0 == index)
            .map(|at| &cuts[at]);
        let arriving = |cut: &Cut| {
            if cut.is_line {
                P::ZERO
            } else {
                cut.curve[2].sub(cut.curve[3])
            }
        };
        let leaving = |cut: &Cut| {
            if cut.is_line {
                P::ZERO
            } else {
                cut.curve[1].sub(cut.curve[0])
            }
        };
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
    let (a, b, c) = (
        curve[0].lerp(curve[1], t),
        curve[1].lerp(curve[2], t),
        curve[2].lerp(curve[3], t),
    );
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}

const LENGTH_STEPS: usize = 64;

pub(crate) fn curve_length(curve: &[P; 4]) -> f64 {
    (0..LENGTH_STEPS)
        .map(|step| {
            let t = |step: usize| step as f64 / LENGTH_STEPS as f64;
            at(curve, t(step)).dist(at(curve, t(step + 1)))
        })
        .sum()
}

/// Parameter after `length` units of the curve.
pub(crate) fn param_at(curve: &[P; 4], length: f64) -> f64 {
    let mut walked = 0.0;
    for step in 0..LENGTH_STEPS {
        let t = |step: usize| step as f64 / LENGTH_STEPS as f64;
        let part = at(curve, t(step)).dist(at(curve, t(step + 1)));
        if walked + part >= length {
            let inside = if part > 0.0 {
                (length - walked) / part
            } else {
                0.0
            };
            return (step as f64 + inside.clamp(0.0, 1.0)) / LENGTH_STEPS as f64;
        }
        walked += part;
    }
    1.0
}

pub(crate) fn part_of(curve: &[P; 4], from: f64, to: f64) -> [P; 4] {
    let split = |curve: &[P; 4], t: f64| {
        let (a, b, c) = (
            curve[0].lerp(curve[1], t),
            curve[1].lerp(curve[2], t),
            curve[2].lerp(curve[3], t),
        );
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
        let extreme = [
            (node.pos.x, min.x),
            (node.pos.x, max.x),
            (node.pos.y, min.y),
            (node.pos.y, max.y),
        ]
        .iter()
        .any(|(value, limit)| (value - limit).abs() < 1e-6);
        let next_to_line = path
            .segments()
            .iter()
            .any(|&(from, to)| (from == index || to == index) && is_line(from, to));
        !node.smooth
            || node.serif.is_some()
            || extreme
            || next_to_line
            || (!path.closed && (index == 0 || index + 1 == count))
    };
    let mut fixed: Vec<usize> = (0..count).filter(|index| keeps(*index)).collect();
    if fixed.is_empty() {
        fixed.push(0);
    }
    let mut nodes: Vec<Node> = Vec::new();
    let pieces = if path.closed {
        fixed.len()
    } else {
        fixed.len() - 1
    };
    for piece in 0..pieces {
        let from = fixed[piece];
        let to = fixed[(piece + 1) % fixed.len()];
        let steps = if to > from {
            to - from
        } else {
            to + count - from
        };
        let mut first = path.nodes[from].clone();
        first.hout = P::ZERO;
        match nodes.last_mut() {
            Some(last) if piece > 0 => last.hout = P::ZERO,
            _ => nodes.push(first),
        }
        let through: Vec<usize> = (0..=steps).map(|step| (from + step) % count).collect();
        let old = || {
            through
                .windows(2)
                .map(|pair| path.segment_points(pair[0], pair[1]))
        };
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
            if fitted.len() < steps {
                fitted
            } else {
                old().collect()
            }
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
        let (a, b, node) = (
            path.nodes[before].pos,
            path.nodes[after].pos,
            path.nodes[index].pos,
        );
        let along = unit(b.sub(a));
        let distance = along.map_or(f64::INFINITY, |along| left_of(along).dot(node.sub(a)).abs());
        let between = node.sub(a).dot(b.sub(node)) >= 0.0;
        let plain = path.nodes[index].serif.is_none();
        if plain && lines && between && distance <= tolerance.min(1.0) {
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
        assert_eq!(
            bigger.bbox(),
            Some((P::new(-10.0, -10.0), P::new(110.0, 110.0)))
        );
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
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(500.0, 1.0),
                Node::corner(0.0, 2.0),
            ],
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
        assert_eq!(
            wider[0].bbox(),
            Some((P::new(-10.0, -20.0), P::new(110.0, 120.0)))
        );
        assert_eq!(wider[0].nodes.len(), 4);

        let smaller = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: -5.0,
                vertical: -10.0,
                ..Default::default()
            },
        );
        assert_eq!(
            smaller[0].bbox(),
            Some((P::new(5.0, 10.0), P::new(95.0, 90.0)))
        );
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
            .reduce(|(min, max), (a, b)| {
                (
                    P::new(min.x.min(a.x), min.y.min(a.y)),
                    P::new(max.x.max(b.x), max.y.max(b.y)),
                )
            })
            .unwrap();
        assert_eq!(min, P::new(-10.0, 0.0));
        assert_eq!(max, P::new(110.0, 100.0));
        assert!((area(&auto) - 7200.0).abs() < 1e-6, "{}", area(&auto));

        let line = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(200.0, 0.0)],
            false,
        );
        let open = offset_curve(
            &line,
            OffsetCurveSettings {
                horizontal: 20.0,
                vertical: 20.0,
                make_stroke: true,
                ..Default::default()
            },
        );
        assert_eq!(
            open[0].bbox(),
            Some((P::new(0.0, -10.0), P::new(200.0, 10.0)))
        );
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
        assert_eq!(
            left[0].bbox(),
            Some((P::new(0.0, 0.0), P::new(200.0, 20.0)))
        );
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
        assert_eq!(
            right[0].bbox(),
            Some((P::new(0.0, -20.0), P::new(200.0, 0.0)))
        );
    }

    /// Flattened points of a path, for measuring.
    fn flattened(path: &RPath, steps: usize) -> Vec<P> {
        path.segments()
            .iter()
            .flat_map(|&(from, to)| {
                (0..steps).map(move |step| (from, to, step as f64 / steps as f64))
            })
            .map(|(from, to, t)| path.point_at(from, to, t))
            .collect()
    }

    /// Winding number of `point` against the flattened paths.
    fn winding(paths: &[RPath], point: P) -> i32 {
        let mut total = 0;
        for path in paths {
            let points = flattened(path, 64);
            for index in 0..points.len() {
                let (a, b) = (points[index], points[(index + 1) % points.len()]);
                let side = (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y);
                if a.y <= point.y && b.y > point.y && side > 0.0 {
                    total += 1;
                } else if a.y > point.y && b.y <= point.y && side < 0.0 {
                    total -= 1;
                }
            }
        }
        total
    }

    /// Whether two edges of the flattened paths cross anywhere.
    fn crossings(paths: &[RPath]) -> usize {
        let edges: Vec<(P, P)> = paths
            .iter()
            .flat_map(|path| {
                let points = flattened(path, 16);
                (0..points.len())
                    .map(|index| (points[index], points[(index + 1) % points.len()]))
                    .collect::<Vec<_>>()
            })
            .collect();
        let cross = |o: P, a: P, b: P| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
        let mut count = 0;
        for i in 0..edges.len() {
            for j in (i + 1)..edges.len() {
                let ((a, b), (c, d)) = (edges[i], edges[j]);
                let touching = [a, b].iter().any(|p| p.dist(c) < 1e-6 || p.dist(d) < 1e-6);
                if touching {
                    continue;
                }
                let (d1, d2) = (cross(c, d, a), cross(c, d, b));
                let (d3, d4) = (cross(a, b, c), cross(a, b, d));
                if d1 * d2 < -1e-9 && d3 * d4 < -1e-9 {
                    count += 1;
                }
            }
        }
        count
    }

    fn polygon(points: &[(f64, f64)]) -> RPath {
        RPath::new(
            points.iter().map(|&(x, y)| Node::corner(x, y)).collect(),
            true,
        )
    }

    fn offset_by(path: &RPath, distance: f64, join: Join, keep_compatible: bool) -> Vec<RPath> {
        offset_curve(
            path,
            OffsetCurveSettings {
                horizontal: distance,
                vertical: distance,
                join,
                keep_compatible,
                ..Default::default()
            },
        )
    }

    /// #48: curves are offset in parallel, measured along the whole curve
    /// against the exact offset, not only at the nodes or the bounding box.
    #[test]
    fn offset_curves_run_parallel_to_the_source() {
        // A lopsided S curve, as an open path.
        let mut wave = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(400.0, 0.0)],
            false,
        );
        wave.nodes[0].hout = P::new(180.0, 160.0);
        wave.nodes[1].hin = P::new(-120.0, -200.0);
        for distance in [12.0, -12.0, 30.0] {
            for keep_compatible in [true, false] {
                let result = &offset_by(&wave, distance, Join::Miter, keep_compatible)[0];
                if keep_compatible {
                    assert_eq!(result.nodes.len(), 2);
                }
                let curve = wave.segment_points(0, 1);
                let mut worst = 0.0f64;
                for step in 1..200 {
                    let t = step as f64 / 200.0;
                    let direction = unit(bezier_slope(&curve, t)).unwrap();
                    let exact = bezier(&curve, t).add(right_of(direction).mul(distance));
                    let nearest = result
                        .segments()
                        .iter()
                        .map(|&(from, to)| {
                            let part = result.segment_points(from, to);
                            (0..=20)
                                .map(|guess| distance_to_bezier(&part, exact, guess as f64 / 20.0))
                                .fold(f64::INFINITY, f64::min)
                        })
                        .fold(f64::INFINITY, f64::min);
                    worst = worst.max(nearest);
                }
                let allowed = if keep_compatible { 0.1 } else { 0.01 } * distance.abs();
                assert!(worst <= allowed, "{distance} {keep_compatible}: {worst}");
            }
        }
        // A circle grows into a circle.
        let circle = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
        let bigger = offset_path(&circle, -20.0);
        for point in flattened(&bigger, 32) {
            assert!((point.len() - 120.0).abs() < 0.2, "{}", point.len());
        }
    }

    /// #48: corners can be mitred, rounded or bevelled.
    #[test]
    fn offset_corners_follow_the_join() {
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let pi = std::f64::consts::PI;
        for (join, expected, nodes) in [
            (Join::Miter, 120.0 * 120.0, 4),
            (
                Join::Round,
                100.0 * 100.0 + 4.0 * 100.0 * 10.0 + pi * 100.0,
                8,
            ),
            (
                Join::Bevel,
                100.0 * 100.0 + 4.0 * 100.0 * 10.0 + 4.0 * 50.0,
                8,
            ),
        ] {
            let result = offset_by(&square, 10.0, join, true);
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].nodes.len(), nodes, "{join:?}");
            assert!(
                (area(&result) - expected).abs() < 1.0,
                "{join:?} {}",
                area(&result)
            );
        }
        // The inside of a corner is never rounded: shrinking stays square.
        let smaller = offset_by(&square, -10.0, Join::Round, true);
        assert_eq!(
            smaller[0].bbox(),
            Some((P::new(10.0, 10.0), P::new(90.0, 90.0)))
        );
        assert_eq!(smaller[0].nodes.len(), 4);
        // Beyond the miter limit a spike is cut off, or kept at the limit
        // while the outline stays compatible.
        let spike = polygon(&[(0.0, 0.0), (500.0, 1.0), (0.0, 2.0)]);
        let cut = offset_by(&spike, 10.0, Join::Miter, false);
        assert!(cut[0].bbox().unwrap().1.x < 512.0, "{:?}", cut[0].bbox());
        let kept = offset_by(&spike, 10.0, Join::Miter, true);
        assert_eq!(kept[0].nodes.len(), 3);
    }

    /// #49 and #51: what an offset leaves crossing itself is cleaned, a part
    /// that is eaten up disappears and a narrow place separates the parts.
    #[test]
    fn offsets_are_cleaned_of_loops_and_bridges() {
        // #51: the dumbbell from the report, counter-clockwise.
        let dumbbell = polygon(&[
            (0.0, 0.0),
            (260.0, 0.0),
            (260.0, 100.0),
            (160.0, 100.0),
            (160.0, 40.0),
            (100.0, 40.0),
            (100.0, 100.0),
            (0.0, 100.0),
        ]);
        assert!(dumbbell.signed_area() > 0.0);
        for keep_compatible in [true, false] {
            let eroded = offset_by(&dumbbell, -30.0, Join::Miter, keep_compatible);
            assert_eq!(eroded.len(), 2, "{eroded:?}");
            assert!((area(&eroded) - 3200.0).abs() < 1.0, "{}", area(&eroded));
            assert_eq!(winding(&eroded, P::new(72.0, 12.0)), 0);
            assert_eq!(winding(&eroded, P::new(50.0, 50.0)), 1);
            assert_eq!(winding(&eroded, P::new(210.0, 50.0)), 1);
            assert_eq!(crossings(&eroded), 0);
        }
        // The same works on a counter, which winds the other way: growing
        // the ink around it narrows the hole, which splits in two and stays
        // a hole.
        let mut counter = dumbbell.clone();
        counter.reverse_direction();
        let parts = offset_by(&counter, 30.0, Join::Miter, true);
        assert_eq!(parts.len(), 2);
        assert!((area(&parts) + 3200.0).abs() < 1.0, "{}", area(&parts));

        // #48: shrinking past the middle leaves nothing instead of a
        // turned-over contour.
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        assert!(offset_by(&square, -60.0, Join::Miter, true).is_empty());

        // #49: growing an L fills its inner corner without overlapping, and a
        // thin notch closes instead of folding over.
        let notched = polygon(&[
            (0.0, 0.0),
            (200.0, 0.0),
            (200.0, 200.0),
            (110.0, 200.0),
            (110.0, 60.0),
            (90.0, 60.0),
            (90.0, 200.0),
            (0.0, 200.0),
        ]);
        for join in [Join::Miter, Join::Round, Join::Bevel] {
            let grown = offset_by(&notched, 15.0, join, true);
            assert_eq!(crossings(&grown), 0, "{join:?}");
            assert_eq!(grown.len(), 1, "{join:?}");
            assert_eq!(winding(&grown, P::new(100.0, 150.0)), 1, "the notch closes");
            assert!(grown[0].signed_area() > 0.0);
        }
        // A clean result keeps its nodes.
        let grown = offset_by(&square, 10.0, Join::Miter, true);
        assert_eq!(grown[0].nodes.len(), 4);
    }

    /// #49: a stroke too wide for its contour is one filled shape, not two
    /// rings that cross.
    #[test]
    fn strokes_are_cleaned_of_crossing_rings() {
        let small = RPath::rectangle(0.0, 0.0, 20.0, 20.0);
        let stroke = expand_stroke(&small, 40.0, Cap::Butt);
        assert_eq!(stroke.len(), 1, "{stroke:?}");
        assert!((area(&stroke) - 3600.0).abs() < 1.0, "{}", area(&stroke));
        assert_eq!(crossings(&stroke), 0);
        // A negative width is still a width.
        let square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
        let negative = offset_curve(
            &square,
            OffsetCurveSettings {
                horizontal: -20.0,
                vertical: -20.0,
                make_stroke: true,
                ..Default::default()
            },
        );
        assert!(
            (area(&negative) - 8000.0).abs() < 1e-6,
            "{}",
            area(&negative)
        );
        // A tight open hook does not fold over itself.
        let hook = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(100.0, 0.0),
                Node::corner(100.0, 10.0),
                Node::corner(0.0, 10.0),
            ],
            false,
        );
        let folded = expand_stroke(&hook, 30.0, Cap::Butt);
        assert_eq!(crossings(&folded), 0);
        assert!(folded
            .iter()
            .all(|path| path.signed_area() > 0.0 || winding(&folded, P::new(50.0, 5.0)) == 1));
    }

    #[test]
    fn strokes_have_their_width_and_caps() {
        let line = RPath::new(
            vec![Node::corner(0.0, 0.0), Node::corner(200.0, 0.0)],
            false,
        );
        let butt = expand_stroke(&line, 40.0, Cap::Butt);
        assert_eq!(
            butt[0].bbox(),
            Some((P::new(0.0, -20.0), P::new(200.0, 20.0)))
        );
        let square = expand_stroke(&line, 40.0, Cap::Square);
        assert_eq!(
            square[0].bbox(),
            Some((P::new(-20.0, -20.0), P::new(220.0, 20.0)))
        );
        let round = expand_stroke(&line, 40.0, Cap::Round);
        let expected = 200.0 * 40.0 + std::f64::consts::PI * 400.0;
        assert!(
            (area(&round) - expected).abs() < 15.0,
            "{} {expected}",
            area(&round)
        );
        assert!(round[0]
            .nodes
            .iter()
            .all(|node| node.smooth || !node.hout.is_zero()));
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
        assert!(
            (round.signed_area() - expected).abs() < 1.0,
            "{}",
            round.signed_area()
        );
        assert_eq!(round.bbox(), square.bbox());
        let one = round_corners(&square, 20.0, &[2]);
        assert_eq!(one.nodes.len(), 5);
        assert_eq!(one.nodes[0].pos, P::ZERO);
        // The largest possible radius turns the square into a circle.
        let full = round_corners(&square, 500.0, &[]);
        assert!((full.signed_area() - std::f64::consts::PI * 2500.0).abs() < 10.0);
        assert_eq!(
            round_corners(&round, 20.0, &[]),
            round,
            "smooth nodes are no corners"
        );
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
        assert_eq!(
            simplify(&square, 1.0),
            RPath::rectangle(0.0, 0.0, 100.0, 100.0)
        );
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
