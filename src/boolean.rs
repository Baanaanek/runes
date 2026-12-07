//! Boolean operations on closed glyph contours.
//!
//! Paths are flattened to polygons and resolved with the non-zero winding rule,
//! which matches the canvas renderer. Every flattened point remembers the
//! segment and curve parameter it came from, so the result is drawn again with
//! the original curves: a cut through a bowl keeps its few smooth nodes plus
//! one corner where the cut meets it, instead of a polyline of corner nodes.
//! The result is returned as ordinary paths (one per contour), so every
//! resulting contour stays editable node by node.

use std::collections::HashMap;

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;
use i_overlay::float::single::SingleFloatOverlay;

use crate::model::{Node, RPath, P};

type Point = [f64; 2];
type Contour = Vec<Point>;
type Shape = Vec<Contour>;
type Shapes = Vec<Shape>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Subtract,
    Intersect,
    Exclude,
}

impl BooleanOp {
    pub fn rule(self) -> OverlayRule {
        match self {
            BooleanOp::Union => OverlayRule::Union,
            BooleanOp::Subtract => OverlayRule::Difference,
            BooleanOp::Intersect => OverlayRule::Intersect,
            BooleanOp::Exclude => OverlayRule::Xor,
        }
    }
}

/// What a boolean operation changes: the base paths it consumed and the
/// contours that take their place. Base paths not listed stay as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Combined {
    /// Indices into the base paths that were replaced by `paths`.
    pub replaced: Vec<usize>,
    /// The resulting contours. The operand is always consumed.
    pub paths: Vec<RPath>,
}

/// Applies `operand` to `base` like an illustration tool does with the path
/// on top: the base is filled as the canvas shows it (non-zero winding, so
/// counters stay holes) and only what the operand overlaps takes part.
/// Base contours it does not reach, such as the dot of an i next to a cut
/// stem, keep their nodes and curves; Intersect drops them, as they lie
/// outside the operand. Returns `None` when the operand overlaps nothing.
///
/// Union is the exception: like Unite in an illustration program it merges
/// every given path into one result, also paths that do not touch. Those
/// keep their nodes and curves; only overlapping ones are merged.
pub fn combine(base: &[RPath], operand: &RPath, op: BooleanOp, upem: f64) -> Option<Combined> {
    let mut all: Vec<&RPath> = base.iter().collect();
    all.push(operand);
    let sources = Sources::new(&all, upem);
    let contours = &sources.contours;
    let tool_index = base.len();
    let fillable = |index: usize| contours[index].len() >= 3;
    if !fillable(tool_index) {
        return None;
    }

    if op == BooleanOp::Union {
        return Some(unite(&all, &sources));
    }

    // Base contours the operand reaches, directly or through a contour they
    // share area with, such as the counter inside a cut outline.
    let tool = &contours[tool_index];
    let mut reached: Vec<usize> = (0..base.len())
        .filter(|&index| fillable(index) && contours_interact(&contours[index], tool))
        .collect();
    if reached.is_empty() {
        return None;
    }
    let mut grown = true;
    while grown {
        grown = false;
        for index in 0..base.len() {
            if reached.contains(&index) || !fillable(index) {
                continue;
            }
            if reached
                .iter()
                .any(|&other| contours_interact(&contours[index], &contours[other]))
            {
                reached.push(index);
                grown = true;
            }
        }
    }
    reached.sort_unstable();

    let subject: Shapes = vec![reached
        .iter()
        .map(|&index| contours[index].clone())
        .collect()];
    let clip: Shape = vec![tool.clone()];
    let result = subject.overlay(&clip, op.rule(), FillRule::NonZero);
    let replaced = if op == BooleanOp::Intersect {
        (0..base.len()).collect()
    } else {
        reached
    };
    Some(Combined {
        replaced,
        paths: sources.to_paths(result),
    })
}

/// Union of every path: overlapping groups are merged, the rest stays as
/// drawn, all in the original order.
fn unite(all: &[&RPath], sources: &Sources) -> Combined {
    let groups = groups_of(&sources.contours);
    let mut first_of_group: HashMap<usize, &Vec<usize>> = HashMap::new();
    let mut grouped = vec![false; all.len()];
    for group in &groups {
        first_of_group.insert(group[0], group);
        for &index in group {
            grouped[index] = true;
        }
    }
    let mut paths = Vec::new();
    for (index, path) in all.iter().enumerate() {
        if let Some(group) = first_of_group.get(&index) {
            let shape: Shape = group.iter().map(|&i| sources.contours[i].clone()).collect();
            paths.extend(sources.to_paths(resolve(&shape)));
        } else if !grouped[index] {
            paths.push((*path).clone());
        }
    }
    Combined {
        replaced: (0..all.len() - 1).collect(),
        paths,
    }
}

/// Intersects one compound filled shape with another. Every contour of a side
/// belongs to the same shape, so counters survive as holes. Used by binary
/// export to resolve layer masks without changing the editable document.
pub fn intersect_shapes(subject: &[RPath], clip: &[RPath], upem: f64) -> Vec<RPath> {
    let closed: Vec<&RPath> = subject
        .iter()
        .chain(clip.iter())
        .filter(|path| path.closed)
        .collect();
    let subject_count = subject.iter().filter(|path| path.closed).count();
    let sources = Sources::new(&closed, upem);
    let usable = |contours: &[Contour]| -> Shape {
        contours.iter().filter(|c| c.len() >= 3).cloned().collect()
    };
    let subject: Shape = usable(&sources.contours[..subject_count]);
    let clip: Shape = usable(&sources.contours[subject_count..]);
    if subject.is_empty() || clip.is_empty() {
        return Vec::new();
    }
    let shapes: Shapes = vec![subject];
    let result = shapes.overlay(&clip, OverlayRule::Intersect, FillRule::NonZero);
    sources.to_paths(result)
}

/// Resolves overlapping and self-intersecting closed contours into clean
/// outlines. All contours form one non-zero filled shape, so a counter wound
/// against its outline stays a hole. The result is ordinary editable paths.
pub fn remove_overlap(paths: &[RPath], upem: f64) -> Vec<RPath> {
    let all: Vec<&RPath> = paths.iter().collect();
    let sources = Sources::new(&all, upem);
    let contours: Vec<Contour> = sources
        .contours
        .iter()
        .filter(|contour| contour.len() >= 3)
        .cloned()
        .collect();
    if contours.is_empty() {
        return Vec::new();
    }
    sources.to_paths(resolve(&contours))
}

/// Cleans contours whose filled area is where their winding number has one
/// sign: positive for counter-clockwise outlines, negative for clockwise
/// ones. Loops that turn the other way, such as the inside of an offset that
/// grew past a narrow place, are dropped instead of filled, and parts that
/// overlap become one. Returns `None` when the contours already fill exactly
/// that area, so a clean outline keeps its nodes. The result winds the same
/// way as the area it fills, with holes against it.
pub fn clean_signed(paths: &[RPath], positive: bool, upem: f64) -> Option<Vec<RPath>> {
    let all: Vec<&RPath> = paths.iter().collect();
    let sources = Sources::new(&all, upem);
    let contours: Shape = sources
        .contours
        .iter()
        .filter(|contour| contour.len() >= 3)
        .cloned()
        .collect();
    let sign = if positive { 1.0 } else { -1.0 };
    let expected = contours.iter().map(polygon_area).sum::<f64>() * sign;
    let shapes: Shapes = if contours.is_empty() {
        Vec::new()
    } else {
        // i_overlay counts counter-clockwise windings as negative.
        let rule = if positive {
            FillRule::Negative
        } else {
            FillRule::Positive
        };
        FloatOverlay::<[f64; 2], f64>::with_subj(&contours).overlay(OverlayRule::Subject, rule)
    };
    let actual = filled_area(&shapes);
    if (actual - expected).abs() <= area_tolerance(actual.max(expected.abs())) {
        return None;
    }
    let mut result = Vec::new();
    for shape in shapes {
        for (index, contour) in shape.into_iter().enumerate() {
            if let Some(mut path) = sources.contour_path(contour) {
                let wanted = if index == 0 { sign } else { -sign };
                if path.signed_area() * wanted < 0.0 {
                    path.reverse_direction();
                }
                result.push(path);
            }
        }
    }
    Some(result)
}

/// Groups closed paths that share area, including counters nested in an
/// outline, or that intersect themselves. Paths outside every group keep their
/// curve nodes untouched.
pub fn overlap_groups(paths: &[RPath], upem: f64) -> Vec<Vec<usize>> {
    let all: Vec<&RPath> = paths.iter().collect();
    groups_of(&Sources::new(&all, upem).contours)
}

fn groups_of(contours: &[Contour]) -> Vec<Vec<usize>> {
    let count = contours.len();
    if count == 0 {
        return Vec::new();
    }
    let mut parent: Vec<usize> = (0..count).collect();
    for a in 0..count {
        for b in (a + 1)..count {
            if contours[a].len() >= 3
                && contours[b].len() >= 3
                && contours_interact(&contours[a], &contours[b])
            {
                join_sets(&mut parent, a, b);
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for index in 0..count {
        let root = find_set(&mut parent, index);
        groups.entry(root).or_default().push(index);
    }
    groups
        .into_values()
        .filter(|group| {
            group.len() > 1
                || (contours[group[0]].len() >= 3 && self_intersects(&contours[group[0]]))
        })
        .collect()
}

/// Resolves one non-zero filled shape built from every contour.
fn resolve(contours: &[Contour]) -> Shapes {
    let shape: Shape = contours.to_vec();
    FloatOverlay::<[f64; 2], f64>::with_subj(&shape)
        .overlay(OverlayRule::Subject, FillRule::NonZero)
}

fn contours_interact(a: &Contour, b: &Contour) -> bool {
    let expected = polygon_area(a).abs() + polygon_area(b).abs();
    let actual = filled_area(&resolve(&[a.clone(), b.clone()]));
    actual < expected - area_tolerance(expected)
}

fn self_intersects(contour: &Contour) -> bool {
    let expected = polygon_area(contour).abs();
    let actual = filled_area(&resolve(std::slice::from_ref(contour)));
    (expected - actual).abs() > area_tolerance(expected)
}

fn area_tolerance(area: f64) -> f64 {
    (area.abs() * 1e-5).max(0.5)
}

/// Filled area of resolved shapes: the outer contour minus its holes.
fn filled_area(shapes: &Shapes) -> f64 {
    shapes
        .iter()
        .map(|shape| {
            let mut contours = shape.iter();
            let outer = contours
                .next()
                .map(|contour| polygon_area(contour).abs())
                .unwrap_or(0.0);
            let holes: f64 = contours.map(|contour| polygon_area(contour).abs()).sum();
            (outer - holes).max(0.0)
        })
        .sum()
}

fn polygon_area(contour: &Contour) -> f64 {
    let mut area = 0.0;
    for i in 0..contour.len() {
        let a = contour[i];
        let b = contour[(i + 1) % contour.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    area * 0.5
}

fn find_set(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

fn join_sets(parent: &mut [usize], a: usize, b: usize) {
    let root_a = find_set(parent, a);
    let root_b = find_set(parent, b);
    if root_a != root_b {
        parent[root_b] = root_a;
    }
}

// ---------------------------------------------------------------------------
// Flattening with origins, and drawing the result with the original curves
// ---------------------------------------------------------------------------

/// How close a result point must lie to a flattened source point or chord to
/// count as coming from it, in font units. The overlay works on a much finer
/// integer grid, so this only absorbs its rounding.
const SNAP: f64 = 0.01;

/// Where a flattened point lies: on segment `seg` of input path `path`, at
/// curve parameter `t`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tag {
    path: usize,
    seg: usize,
    t: f64,
}

/// One straight piece of a flattened segment.
struct Chord {
    a: P,
    b: P,
    path: usize,
    seg: usize,
    ta: f64,
    tb: f64,
}

/// One segment of an input path.
struct Segment {
    curve: [P; 4],
    line: bool,
    /// Number of equal parameter steps it was flattened with.
    steps: usize,
}

/// The input paths of one operation, flattened so that every point knows the
/// curve it came from.
struct Sources {
    /// The flattened contour of every input path, in input order.
    contours: Vec<Contour>,
    segments: Vec<Vec<Segment>>,
    vertices: Vec<(P, Vec<Tag>)>,
    grid: HashMap<(i64, i64), Vec<usize>>,
    chords: Vec<Chord>,
}

impl Sources {
    fn new(paths: &[&RPath], upem: f64) -> Self {
        let mut sources = Sources {
            contours: Vec::with_capacity(paths.len()),
            segments: Vec::with_capacity(paths.len()),
            vertices: Vec::new(),
            grid: HashMap::new(),
            chords: Vec::new(),
        };
        let steps_base = (upem / 55.0).clamp(6.0, 30.0);
        for (index, path) in paths.iter().enumerate() {
            let mut segments = Vec::new();
            // Points with every origin they have: a node joins two segments.
            let mut points: Vec<(P, Vec<Tag>)> = Vec::new();
            let pairs = path.segments();
            if let Some(first) = path.nodes.first() {
                points.push((
                    first.pos,
                    vec![Tag {
                        path: index,
                        seg: 0,
                        t: 0.0,
                    }],
                ));
            }
            for (seg, &(a, b)) in pairs.iter().enumerate() {
                let curve = path.segment_points(a, b);
                let line = path.is_line_segment(a, b);
                let steps = if line {
                    1
                } else {
                    let length =
                        curve[0].dist(curve[1]) + curve[1].dist(curve[2]) + curve[2].dist(curve[3]);
                    ((length / upem * steps_base).ceil() as usize).clamp(4, 48)
                };
                for step in 1..=steps {
                    let t = step as f64 / steps as f64;
                    let point = if step == steps {
                        curve[3]
                    } else {
                        cubic_at(&curve, t)
                    };
                    let mut tags = vec![Tag {
                        path: index,
                        seg,
                        t,
                    }];
                    if step == steps && seg + 1 < pairs.len() {
                        tags.push(Tag {
                            path: index,
                            seg: seg + 1,
                            t: 0.0,
                        });
                    }
                    points.push((point, tags));
                }
                segments.push(Segment { curve, line, steps });
            }
            if path.closed && points.len() > 1 {
                // The last point is the first node again.
                let (_, tags) = points.pop().unwrap();
                points[0].1.extend(tags);
            }
            // Zero-length pieces would only add duplicate points.
            let mut merged: Vec<(P, Vec<Tag>)> = Vec::with_capacity(points.len());
            for (point, tags) in points {
                match merged.last_mut() {
                    Some((last, last_tags)) if last.dist(point) < 1e-6 => last_tags.extend(tags),
                    _ => merged.push((point, tags)),
                }
            }
            if path.closed
                && merged.len() > 1
                && merged[0].0.dist(merged[merged.len() - 1].0) < 1e-6
            {
                let (_, tags) = merged.pop().unwrap();
                merged[0].1.extend(tags);
            }

            let count = merged.len();
            let links = if path.closed {
                count
            } else {
                count.saturating_sub(1)
            };
            for i in 0..links {
                let (a, ta) = &merged[i];
                let (b, tb) = &merged[(i + 1) % count];
                // The segment both ends share; its parameter rises from a to b.
                let shared = ta.iter().find_map(|x| {
                    tb.iter()
                        .find(|y| y.seg == x.seg && y.t > x.t)
                        .map(|y| (x.seg, x.t, y.t))
                });
                if let Some((seg, ta, tb)) = shared {
                    sources.chords.push(Chord {
                        a: *a,
                        b: *b,
                        path: index,
                        seg,
                        ta,
                        tb,
                    });
                }
            }
            sources
                .contours
                .push(merged.iter().map(|(p, _)| [p.x, p.y]).collect());
            for (point, tags) in merged {
                let at = sources.vertices.len();
                sources.grid.entry(cell(point)).or_default().push(at);
                sources.vertices.push((point, tags));
            }
            sources.segments.push(segments);
        }
        sources
    }

    /// Every source position the point lies on.
    fn origins(&self, point: P) -> Vec<Tag> {
        let mut tags = Vec::new();
        let (cx, cy) = cell(point);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = self.grid.get(&(cx + dx, cy + dy)) {
                    for &at in list {
                        let (vertex, vertex_tags) = &self.vertices[at];
                        if vertex.dist(point) <= SNAP {
                            tags.extend(vertex_tags.iter().copied());
                        }
                    }
                }
            }
        }
        for chord in &self.chords {
            let span = chord.b.sub(chord.a);
            let length = span.dot(span);
            if length <= 0.0 {
                continue;
            }
            let along = point.sub(chord.a).dot(span) / length;
            if !(-1e-9..=1.0 + 1e-9).contains(&along) {
                continue;
            }
            if chord.a.lerp(chord.b, along).dist(point) <= SNAP {
                tags.push(Tag {
                    path: chord.path,
                    seg: chord.seg,
                    t: chord.ta + (chord.tb - chord.ta) * along.clamp(0.0, 1.0),
                });
            }
        }
        tags
    }

    /// The source segment an edge of the result runs along, with the curve
    /// parameters of its two ends. The two ends must lie within one chord of
    /// the segment, otherwise the straight edge does not follow it.
    fn edge_origin(&self, from: &[Tag], to: &[Tag]) -> Option<(usize, usize, f64, f64)> {
        let mut best: Option<(usize, usize, f64, f64)> = None;
        for a in from {
            for b in to {
                if a.path != b.path || a.seg != b.seg || (a.t - b.t).abs() < 1e-12 {
                    continue;
                }
                let segment = &self.segments[a.path][a.seg];
                let steps = segment.steps as f64;
                let (low, high) = (a.t.min(b.t) * steps, a.t.max(b.t) * steps);
                // No flattened point strictly between the two ends. A
                // crossing moved onto the true curves may reach a little
                // into the neighbouring chord.
                if (low + 0.25).floor() + 1.0 < high - 0.25 {
                    continue;
                }
                let better = match best {
                    None => true,
                    // Prefer a straight source, it describes the edge exactly.
                    Some((path, seg, ..)) => !self.segments[path][seg].line && segment.line,
                };
                if better {
                    best = Some((a.path, a.seg, a.t, b.t));
                }
            }
        }
        best
    }

    /// Moves a point where two source curves cross from the crossing of
    /// their chords onto the crossing of the curves themselves. Chords cut a
    /// little inside a bowl, and where curves meet at a shallow angle that
    /// shifts the crossing along them by several units.
    fn refine_crossing(&self, point: &mut P, tags: &mut [Tag]) {
        let on_node = tags.iter().any(|tag| tag.t <= 0.0 || tag.t >= 1.0);
        if on_node {
            return;
        }
        let Some(first) = tags.first().copied() else {
            return;
        };
        let Some(second) = tags
            .iter()
            .copied()
            .find(|tag| tag.path != first.path || tag.seg != first.seg)
        else {
            return;
        };
        let a = &self.segments[first.path][first.seg].curve;
        let b = &self.segments[second.path][second.seg].curve;
        let (mut s, mut u) = (first.t, second.t);
        let mut converged = false;
        for _ in 0..24 {
            let gap = cubic_at(a, s).sub(cubic_at(b, u));
            if gap.len() < 1e-9 {
                converged = true;
                break;
            }
            let (da, db) = (cubic_slope(a, s), cubic_slope(b, u).mul(-1.0));
            let det = da.x * db.y - da.y * db.x;
            if det.abs() < 1e-12 {
                return;
            }
            // Solve da * ds + db * du = -gap.
            let ds = (-gap.x * db.y + gap.y * db.x) / det;
            let du = (-da.x * gap.y + da.y * gap.x) / det;
            s = (s + ds).clamp(0.0, 1.0);
            u = (u + du).clamp(0.0, 1.0);
        }
        if !converged && cubic_at(a, s).dist(cubic_at(b, u)) > 1e-6 {
            return;
        }
        let exact = cubic_at(a, s);
        if exact.dist(*point) > 8.0 {
            return;
        }
        *point = exact;
        for tag in tags.iter_mut() {
            if tag.path == first.path && tag.seg == first.seg {
                tag.t = s;
            } else if tag.path == second.path && tag.seg == second.seg {
                tag.t = u;
            }
        }
    }

    fn to_paths(&self, shapes: Shapes) -> Vec<RPath> {
        let mut paths = Vec::new();
        for shape in shapes {
            for contour in shape {
                if let Some(path) = self.contour_path(contour) {
                    paths.push(path);
                }
            }
        }
        paths
    }

    /// Draws one result contour with the source curves it follows.
    fn contour_path(&self, mut points: Contour) -> Option<RPath> {
        points.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        if points.len() > 1 {
            let first = points[0];
            let last = *points.last().unwrap();
            if (first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6 {
                points.pop();
            }
        }
        let count = points.len();
        if count < 3 {
            return None;
        }
        let mut points: Vec<P> = points.into_iter().map(|p| P::new(p[0], p[1])).collect();
        let mut origins: Vec<Vec<Tag>> = points.iter().map(|&p| self.origins(p)).collect();
        for (point, tags) in points.iter_mut().zip(origins.iter_mut()) {
            self.refine_crossing(point, tags);
        }
        // The source of every edge i → i + 1.
        let edges: Vec<Option<(usize, usize, f64, f64)>> = (0..count)
            .map(|i| self.edge_origin(&origins[i], &origins[(i + 1) % count]))
            .collect();

        // Edges along the same curve in one go become one piece.
        let continues = |previous: &Option<(usize, usize, f64, f64)>,
                         next: &Option<(usize, usize, f64, f64)>| {
            match (previous, next) {
                (Some((pa, sa, ta0, ta1)), Some((pb, sb, tb0, tb1))) => {
                    pa == pb
                        && sa == sb
                        && (ta1 - tb0).abs() < 1e-6
                        && ((ta1 > ta0) == (tb1 > tb0))
                        && !self.segments[*pa][*sa].line
                }
                _ => false,
            }
        };
        let start = (0..count)
            .find(|&i| !continues(&edges[(i + count - 1) % count], &edges[i]))
            .unwrap_or(0);

        struct Piece {
            from: P,
            /// Outgoing and incoming handle; zero on straight pieces.
            hout: P,
            hin: P,
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let mut i = 0;
        while i < count {
            let first = (start + i) % count;
            let mut last = first;
            let mut length = 1;
            while i + length < count && continues(&edges[last], &edges[(last + 1) % count]) {
                last = (last + 1) % count;
                length += 1;
            }
            let from = points[first];
            let to = points[(last + 1) % count];
            let (hout, hin) = match (edges[first], edges[last]) {
                (Some((path, seg, t0, _)), Some((_, _, _, t1)))
                    if !self.segments[path][seg].line =>
                {
                    let curve = &self.segments[path][seg].curve;
                    let part = if t0 <= t1 {
                        part_of(curve, t0, t1)
                    } else {
                        let p = part_of(curve, t1, t0);
                        [p[3], p[2], p[1], p[0]]
                    };
                    let hout = part[1].sub(part[0]);
                    let hin = part[2].sub(part[3]);
                    // A part too short to bend is a line.
                    if from.dist(to) < 1e-3 || (hout.len() < 1e-4 && hin.len() < 1e-4) {
                        (P::ZERO, P::ZERO)
                    } else {
                        (hout, hin)
                    }
                }
                _ => (P::ZERO, P::ZERO),
            };
            pieces.push(Piece { from, hout, hin });
            i += length;
        }

        // Nodes that only divide a straight line go.
        let direction = |from: P, handle: P, to: P| {
            let v = if handle.is_zero() {
                to.sub(from)
            } else {
                handle
            };
            let length = v.len();
            if length > 0.0 {
                v.mul(1.0 / length)
            } else {
                P::ZERO
            }
        };
        let mut index = 0;
        while pieces.len() > 3 && index < pieces.len() {
            let n = pieces.len();
            let before = &pieces[(index + n - 1) % n];
            let here = &pieces[index];
            let after = &pieces[(index + 1) % n];
            let straight = before.hout.is_zero()
                && before.hin.is_zero()
                && here.hout.is_zero()
                && here.hin.is_zero();
            let incoming = direction(before.from, P::ZERO, here.from);
            let outgoing = direction(here.from, P::ZERO, after.from);
            if straight && incoming.dot(outgoing) > 1.0 - 1e-9 {
                pieces.remove(index);
            } else {
                index += 1;
            }
        }

        let n = pieces.len();
        if n < 2 {
            return None;
        }
        let round = |p: P| {
            P::new(
                (p.x * 1000.0).round() / 1000.0,
                (p.y * 1000.0).round() / 1000.0,
            )
        };
        let nodes: Vec<Node> = (0..n)
            .map(|k| {
                let before = &pieces[(k + n - 1) % n];
                let here = &pieces[k];
                let after = &pieces[(k + 1) % n];
                let incoming = direction(here.from, before.hin, before.from).mul(-1.0);
                let outgoing = direction(here.from, here.hout, after.from);
                // Tangents in line: a smooth node, like the source had there.
                let smooth = incoming.dot(outgoing) > 0.9998
                    && !(before.hin.is_zero() && here.hout.is_zero());
                Node {
                    pos: round(here.from),
                    hin: round(before.hin),
                    hout: round(here.hout),
                    smooth,
                    ..Node::corner(0.0, 0.0)
                }
            })
            .collect();
        if n < 3
            && nodes
                .iter()
                .all(|node| node.hin.is_zero() && node.hout.is_zero())
        {
            return None;
        }
        Some(RPath::new(nodes, true))
    }
}

fn cell(point: P) -> (i64, i64) {
    let size = SNAP * 4.0;
    (
        (point.x / size).floor() as i64,
        (point.y / size).floor() as i64,
    )
}

fn cubic_at(curve: &[P; 4], t: f64) -> P {
    let mt = 1.0 - t;
    curve[0]
        .mul(mt * mt * mt)
        .add(curve[1].mul(3.0 * mt * mt * t))
        .add(curve[2].mul(3.0 * mt * t * t))
        .add(curve[3].mul(t * t * t))
}

/// Derivative of a cubic.
fn cubic_slope(curve: &[P; 4], t: f64) -> P {
    let mt = 1.0 - t;
    curve[1]
        .sub(curve[0])
        .mul(3.0 * mt * mt)
        .add(curve[2].sub(curve[1]).mul(6.0 * mt * t))
        .add(curve[3].sub(curve[2]).mul(3.0 * t * t))
}

/// The part of a cubic between two parameters.
fn part_of(curve: &[P; 4], from: f64, to: f64) -> [P; 4] {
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
    if to <= 1e-12 {
        return [curve[0]; 4];
    }
    let left = split(curve, to).0;
    split(&left, (from / to).clamp(0.0, 1.0)).1
}

/// Signed contour area; the sign tells the winding direction.
pub fn signed_area(path: &RPath) -> f64 {
    let nodes = &path.nodes;
    if nodes.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..nodes.len() {
        let a = nodes[i].pos;
        let b = nodes[(i + 1) % nodes.len()].pos;
        area += a.x * b.y - b.x * a.y;
    }
    area * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::P;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> RPath {
        RPath::rectangle(x, y, w, h)
    }

    fn bbox(paths: &[RPath]) -> Option<(P, P)> {
        let mut min = P::new(f64::INFINITY, f64::INFINITY);
        let mut max = P::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut any = false;
        for path in paths {
            for node in &path.nodes {
                any = true;
                min.x = min.x.min(node.pos.x);
                min.y = min.y.min(node.pos.y);
                max.x = max.x.max(node.pos.x);
                max.y = max.y.max(node.pos.y);
            }
        }
        any.then_some((min, max))
    }

    #[test]
    fn intersect_shapes_keeps_counters_as_holes() {
        let mut hole = rect(30.0, 30.0, 40.0, 40.0);
        hole.reverse();
        let subject = [rect(0.0, 0.0, 100.0, 100.0), hole];
        let clip = [rect(-10.0, -10.0, 200.0, 200.0)];
        let result = intersect_shapes(&subject, &clip, 1000.0);
        let total: f64 = result.iter().map(signed_area).map(f64::abs).sum();
        assert!((total - 10_000.0 - 1_600.0).abs() < 1.0, "{total}");
        assert_eq!(result.len(), 2, "outline and counter");
    }

    fn apply(base: &[RPath], operand: RPath, op: BooleanOp) -> Combined {
        combine(base, &operand, op, 1000.0).expect("the operand overlaps the base")
    }

    fn net_area(paths: &[RPath]) -> f64 {
        paths.iter().map(signed_area).sum::<f64>().abs()
    }

    #[test]
    fn union_merges_overlapping_rectangles() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(50.0, 50.0, 100.0, 100.0),
            BooleanOp::Union,
        );
        assert_eq!(result.replaced, vec![0]);
        assert_eq!(result.paths.len(), 1);
        let (min, max) = bbox(&result.paths).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (0.0, 0.0, 150.0, 150.0));
    }

    #[test]
    fn an_operand_that_overlaps_nothing_changes_nothing() {
        let base = [rect(0.0, 0.0, 100.0, 100.0)];
        let away = rect(300.0, 0.0, 50.0, 50.0);
        for op in [
            BooleanOp::Subtract,
            BooleanOp::Intersect,
            BooleanOp::Exclude,
        ] {
            assert_eq!(combine(&base, &away, op, 1000.0), None, "{op:?}");
        }
    }

    #[test]
    fn union_joins_paths_that_do_not_touch_and_keeps_them_as_drawn() {
        let base = [rect(0.0, 0.0, 100.0, 100.0)];
        let away = RPath::ellipse(400.0, 50.0, 50.0, 50.0);
        let result = apply(&base, away.clone(), BooleanOp::Union);
        assert_eq!(result.replaced, vec![0]);
        assert_eq!(result.paths, vec![base[0].clone(), away]);
    }

    #[test]
    fn union_merges_every_selected_path_not_only_those_the_operand_touches() {
        // Two overlapping stems and a separate dot; the dot is drawn last.
        let base = [rect(0.0, 0.0, 100.0, 300.0), rect(50.0, 0.0, 100.0, 300.0)];
        let dot = rect(0.0, 400.0, 100.0, 100.0);
        let result = apply(&base, dot.clone(), BooleanOp::Union);
        assert_eq!(result.replaced, vec![0, 1]);
        assert_eq!(result.paths.len(), 2, "merged stem and the dot");
        assert_eq!(
            result.paths[0].nodes.len(),
            4,
            "the merged stem is a plain rectangle"
        );
        assert_eq!(result.paths[1], dot);
    }

    fn corner_count(path: &RPath) -> usize {
        path.nodes.iter().filter(|node| !node.smooth).count()
    }

    fn curve_area(paths: &[RPath]) -> f64 {
        paths
            .iter()
            .map(|path| {
                let mut points = Vec::new();
                for (a, b) in path.segments() {
                    points.extend((0..2000).map(|i| path.point_at(a, b, i as f64 / 2000.0)));
                }
                let mut area = 0.0;
                for i in 0..points.len() {
                    let (a, b) = (points[i], points[(i + 1) % points.len()]);
                    area += a.x * b.y - b.x * a.y;
                }
                area * 0.5
            })
            .sum::<f64>()
            .abs()
    }

    #[test]
    fn union_of_rectangles_has_only_the_corners_it_needs() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(50.0, 50.0, 100.0, 100.0),
            BooleanOp::Union,
        );
        assert_eq!(result.paths[0].nodes.len(), 8);
    }

    #[test]
    fn subtract_keeps_the_curves_of_a_bowl() {
        // A circle cut in half by a rectangle: two quarter arcs stay curves.
        let circle = RPath::ellipse(0.0, 0.0, 200.0, 200.0);
        let result = apply(
            &[circle],
            rect(0.0, -300.0, 300.0, 600.0),
            BooleanOp::Subtract,
        );
        assert_eq!(result.paths.len(), 1);
        let half = &result.paths[0];
        assert_eq!(
            half.nodes.len(),
            3,
            "top, left and bottom of the circle: {half:?}"
        );
        assert_eq!(corner_count(half), 2, "where the cut meets the circle");
        let expected = std::f64::consts::PI * 200.0 * 200.0 / 2.0;
        let area = curve_area(&result.paths);
        assert!(
            (area - expected).abs() < expected * 0.002,
            "{area} vs {expected}: {half:?}"
        );
    }

    #[test]
    fn union_of_two_circles_draws_arcs_not_polylines() {
        let left = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
        let right = RPath::ellipse(120.0, 0.0, 100.0, 100.0);
        let result = apply(&[left], right, BooleanOp::Union);
        assert_eq!(result.paths.len(), 1);
        let merged = &result.paths[0];
        assert!(merged.nodes.len() <= 8, "few nodes: {}", merged.nodes.len());
        assert_eq!(
            corner_count(merged),
            2,
            "only the two crossings are corners"
        );
        let lens = 2.0 * 100.0f64.powi(2) * (60.0f64 / 100.0).acos()
            - 60.0 * (4.0 * 100.0f64.powi(2) - 120.0f64.powi(2)).sqrt();
        let expected = 2.0 * std::f64::consts::PI * 100.0 * 100.0 - lens;
        let area = curve_area(&result.paths);
        assert!(
            (area - expected).abs() < expected * 0.002,
            "{area} vs {expected}: {merged:?}"
        );
    }

    #[test]
    fn remove_overlap_keeps_curves() {
        let mut circle = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
        circle.reverse();
        let result = remove_overlap(&[circle, rect(-20.0, -300.0, 40.0, 600.0)], 1000.0);
        assert_eq!(result.len(), 1);
        assert!(result[0].nodes.len() <= 12, "{}", result[0].nodes.len());
    }

    #[test]
    fn subtract_cuts_a_hole() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(25.0, 25.0, 50.0, 50.0),
            BooleanOp::Subtract,
        );
        let paths = result.paths;
        assert_eq!(paths.len(), 2, "outer contour plus hole");
        let outer = signed_area(&paths[0]);
        let hole = signed_area(&paths[1]);
        assert!(outer.abs() > hole.abs());
        assert!(
            (outer > 0.0) != (hole > 0.0),
            "holes wind against the outer contour"
        );
        assert!((outer.abs() - hole.abs() - 7500.0).abs() < 1.0);
    }

    #[test]
    fn subtract_removes_the_operand_from_the_base() {
        let left = rect(0.0, 0.0, 100.0, 100.0);
        let right = rect(50.0, 0.0, 100.0, 100.0);
        let forward = apply(&[left.clone()], right.clone(), BooleanOp::Subtract).paths;
        let reverse = apply(&[right], left, BooleanOp::Subtract).paths;
        let (forward_min, forward_max) = bbox(&forward).unwrap();
        let (reverse_min, reverse_max) = bbox(&reverse).unwrap();
        assert!((forward_min.x - 0.0).abs() < 0.01);
        assert!((forward_max.x - 50.0).abs() < 0.01);
        assert!((reverse_min.x - 100.0).abs() < 0.01);
        assert!((reverse_max.x - 150.0).abs() < 0.01);
    }

    #[test]
    fn subtract_leaves_base_contours_it_does_not_reach() {
        // An i: the cut takes a notch out of the stem; the dot stays as drawn.
        let stem = rect(0.0, 0.0, 100.0, 500.0);
        let dot = rect(0.0, 600.0, 100.0, 100.0);
        let result = apply(
            &[stem, dot],
            rect(50.0, 200.0, 200.0, 100.0),
            BooleanOp::Subtract,
        );
        assert_eq!(result.replaced, vec![0], "only the stem is cut");
        assert!((net_area(&result.paths) - (50_000.0 - 5_000.0)).abs() < 1.0);
    }

    #[test]
    fn subtract_keeps_the_counters_of_the_base() {
        // An O cut on its right side, away from the counter.
        let outer = rect(0.0, 0.0, 300.0, 300.0);
        let mut counter = rect(100.0, 100.0, 100.0, 100.0);
        counter.reverse();
        let result = apply(
            &[outer, counter],
            rect(250.0, -50.0, 100.0, 400.0),
            BooleanOp::Subtract,
        );
        assert_eq!(
            result.replaced,
            vec![0, 1],
            "the counter belongs to the outline"
        );
        assert_eq!(result.paths.len(), 2, "outline and counter");
        let expected = 300.0 * 300.0 - 100.0 * 100.0 - 50.0 * 300.0;
        let filled: f64 = result.paths.iter().map(signed_area).sum::<f64>().abs();
        assert!(
            (filled - expected).abs() < 1.0,
            "the counter stays open: {filled}"
        );
    }

    #[test]
    fn subtract_everything_leaves_no_paths() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(-10.0, -10.0, 200.0, 200.0),
            BooleanOp::Subtract,
        );
        assert_eq!(result.replaced, vec![0]);
        assert!(result.paths.is_empty());
    }

    #[test]
    fn intersect_keeps_the_shared_area() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(50.0, 50.0, 100.0, 100.0),
            BooleanOp::Intersect,
        );
        assert_eq!(result.paths.len(), 1);
        let (min, max) = bbox(&result.paths).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (50.0, 50.0, 100.0, 100.0));
    }

    #[test]
    fn intersect_drops_base_contours_outside_the_operand() {
        let stem = rect(0.0, 0.0, 100.0, 500.0);
        let dot = rect(0.0, 600.0, 100.0, 100.0);
        let result = apply(
            &[stem, dot],
            rect(0.0, 0.0, 100.0, 100.0),
            BooleanOp::Intersect,
        );
        assert_eq!(result.replaced, vec![0, 1]);
        assert!((net_area(&result.paths) - 10_000.0).abs() < 1.0);
    }

    #[test]
    fn exclude_splits_overlapping_rectangles() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(50.0, 0.0, 100.0, 100.0),
            BooleanOp::Exclude,
        );
        assert_eq!(result.paths.len(), 2, "the overlap is removed");
        let total: f64 = result.paths.iter().map(|p| signed_area(p).abs()).sum();
        assert!((total - 10000.0).abs() < 1.0);
    }

    #[test]
    fn exclude_of_nested_rectangles_creates_a_hole() {
        let result = apply(
            &[rect(0.0, 0.0, 100.0, 100.0)],
            rect(25.0, 25.0, 50.0, 50.0),
            BooleanOp::Exclude,
        );
        assert_eq!(result.paths.len(), 2);
        let signs: Vec<bool> = result.paths.iter().map(|p| signed_area(p) > 0.0).collect();
        assert_ne!(signs[0], signs[1]);
    }

    #[test]
    fn remove_overlap_merges_overlapping_rectangles() {
        let result = remove_overlap(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)],
            1000.0,
        );
        assert_eq!(result.len(), 1);
        let (min, max) = bbox(&result).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (0.0, 0.0, 150.0, 150.0));
    }

    #[test]
    fn remove_overlap_keeps_counters_as_holes() {
        let mut hole = rect(25.0, 25.0, 50.0, 50.0);
        hole.reverse();
        let result = remove_overlap(&[rect(0.0, 0.0, 100.0, 100.0), hole], 1000.0);
        assert_eq!(result.len(), 2, "outer contour plus counter");
        let signs: Vec<bool> = result.iter().map(|path| signed_area(path) > 0.0).collect();
        assert_ne!(signs[0], signs[1]);
        let net: f64 = result
            .iter()
            .map(|path| signed_area(path))
            .sum::<f64>()
            .abs();
        assert!((net - 7500.0).abs() < 1.0, "hole area stays empty: {net}");
    }

    #[test]
    fn remove_overlap_resolves_a_self_intersecting_contour() {
        let bowtie = RPath::new(
            vec![
                crate::model::Node::corner(0.0, 0.0),
                crate::model::Node::corner(100.0, 0.0),
                crate::model::Node::corner(0.0, 100.0),
                crate::model::Node::corner(100.0, 100.0),
            ],
            true,
        );
        let result = remove_overlap(&[bowtie], 1000.0);
        assert_eq!(result.len(), 2, "the crossed contour becomes two lobes");
        let total: f64 = result.iter().map(|path| signed_area(path).abs()).sum();
        assert!((total - 5000.0).abs() < 1.0, "both lobes stay filled");
    }

    #[test]
    fn overlap_groups_skips_disjoint_paths_and_finds_counters() {
        let disjoint = [rect(0.0, 0.0, 100.0, 100.0), rect(200.0, 0.0, 100.0, 100.0)];
        assert!(overlap_groups(&disjoint, 1000.0).is_empty());

        let mut hole = rect(25.0, 25.0, 50.0, 50.0);
        hole.reverse();
        let nested = [rect(0.0, 0.0, 100.0, 100.0), hole];
        assert_eq!(overlap_groups(&nested, 1000.0), vec![vec![0, 1]]);
    }
}
