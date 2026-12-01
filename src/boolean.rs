//! Boolean operations on closed glyph contours.
//!
//! Paths are flattened to polygons and resolved with the non-zero winding rule,
//! which matches the canvas renderer. The result is returned as ordinary paths
//! (one per contour), so every resulting contour stays editable node by node.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;
use i_overlay::float::single::SingleFloatOverlay;

use crate::model::RPath;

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

/// Combines at least two closed paths. The first path is the base; every further
/// path is applied to the accumulated result in order.
pub fn combine(paths: &[RPath], op: BooleanOp, upem: f64) -> Vec<RPath> {
    let contours: Vec<Contour> = paths
        .iter()
        .map(|path| contour(path, upem))
        .filter(|contour| contour.len() >= 3)
        .collect();
    if contours.len() < 2 {
        return Vec::new();
    }

    // Every selected path is one shape. Pairwise operations keep disjoint
    // inputs separate and let unions merge only where they actually overlap.
    let mut result: Shapes = vec![vec![contours[0].clone()]];
    for contour in &contours[1..] {
        let clip: Shape = vec![contour.clone()];
        result = result.overlay(&clip, op.rule(), FillRule::NonZero);
        if result.is_empty() {
            break;
        }
    }

    shapes_to_paths(result)
}

/// Intersects one compound filled shape with another. Every contour of a side
/// belongs to the same shape, so counters survive as holes. Used by binary
/// export to resolve layer masks without changing the editable document.
pub fn intersect_shapes(subject: &[RPath], clip: &[RPath], upem: f64) -> Vec<RPath> {
    let subject: Shape = subject
        .iter()
        .filter(|path| path.closed)
        .map(|path| contour(path, upem))
        .filter(|contour| contour.len() >= 3)
        .collect();
    let clip: Shape = clip
        .iter()
        .filter(|path| path.closed)
        .map(|path| contour(path, upem))
        .filter(|contour| contour.len() >= 3)
        .collect();
    if subject.is_empty() || clip.is_empty() {
        return Vec::new();
    }
    let shapes: Shapes = vec![subject];
    let result = shapes.overlay(&clip, OverlayRule::Intersect, FillRule::NonZero);
    shapes_to_paths(result)
}

fn contour(path: &RPath, upem: f64) -> Contour {
    let mut points: Contour = crate::render::flatten_path(path, upem)
        .into_iter()
        .map(|p| [p.x, p.y])
        .collect();
    // i_overlay closes contours itself; drop the repeated start point.
    if points.len() > 1 {
        let first = points[0];
        let last = *points.last().unwrap();
        if (first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6 {
            points.pop();
        }
    }
    points
}

/// Resolves overlapping and self-intersecting closed contours into clean
/// outlines. All contours form one non-zero filled shape, so a counter wound
/// against its outline stays a hole. The result is ordinary editable paths.
pub fn remove_overlap(paths: &[RPath], upem: f64) -> Vec<RPath> {
    let contours: Vec<Contour> = paths
        .iter()
        .map(|path| contour(path, upem))
        .filter(|contour| contour.len() >= 3)
        .collect();
    if contours.is_empty() {
        return Vec::new();
    }
    shapes_to_paths(resolve(&contours))
}

/// Groups closed paths that share area, including counters nested in an
/// outline, or that intersect themselves. Paths outside every group keep their
/// curve nodes untouched.
pub fn overlap_groups(paths: &[RPath], upem: f64) -> Vec<Vec<usize>> {
    let contours: Vec<Contour> = paths.iter().map(|path| contour(path, upem)).collect();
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

fn shapes_to_paths(shapes: Shapes) -> Vec<RPath> {
    let mut paths = Vec::new();
    for shape in shapes {
        for contour in shape {
            if let Some(path) = contour_path(contour) {
                paths.push(path);
            }
        }
    }
    paths
}

fn contour_path(mut points: Contour) -> Option<RPath> {
    points.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if points.len() > 1 {
        let first = points[0];
        let last = *points.last().unwrap();
        if (first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6 {
            points.pop();
        }
    }
    if points.len() < 3 {
        return None;
    }
    let nodes = points
        .into_iter()
        .map(|p| {
            crate::model::Node::corner(
                (p[0] * 1000.0).round() / 1000.0,
                (p[1] * 1000.0).round() / 1000.0,
            )
        })
        .collect();
    Some(RPath::new(nodes, true))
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

    #[test]
    fn union_merges_overlapping_rectangles() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)],
            BooleanOp::Union,
            1000.0,
        );
        assert_eq!(result.len(), 1);
        let (min, max) = bbox(&result).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (0.0, 0.0, 150.0, 150.0));
    }

    #[test]
    fn union_keeps_disjoint_contours_separate() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(200.0, 0.0, 100.0, 100.0)],
            BooleanOp::Union,
            1000.0,
        );
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn subtract_cuts_a_hole() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(25.0, 25.0, 50.0, 50.0)],
            BooleanOp::Subtract,
            1000.0,
        );
        assert_eq!(result.len(), 2, "outer contour plus hole");
        let outer = signed_area(&result[0]);
        let hole = signed_area(&result[1]);
        assert!(outer.abs() > hole.abs());
        assert!(
            (outer > 0.0) != (hole > 0.0),
            "holes wind against the outer contour"
        );
        assert!((outer.abs() - hole.abs() - 7500.0).abs() < 1.0);
    }

    #[test]
    fn subtract_uses_the_first_path_as_base() {
        let left = rect(0.0, 0.0, 100.0, 100.0);
        let right = rect(50.0, 0.0, 100.0, 100.0);
        let forward = combine(&[left.clone(), right.clone()], BooleanOp::Subtract, 1000.0);
        let reverse = combine(&[right, left], BooleanOp::Subtract, 1000.0);
        let (_, forward_max) = bbox(&forward).unwrap();
        let (reverse_min, reverse_max) = bbox(&reverse).unwrap();
        assert!((forward_max.x - 50.0).abs() < 0.01);
        assert!((reverse_min.x - 100.0).abs() < 0.01);
        assert!((reverse_max.x - 150.0).abs() < 0.01);
    }

    #[test]
    fn subtract_without_overlap_keeps_the_base() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(300.0, 0.0, 50.0, 50.0)],
            BooleanOp::Subtract,
            1000.0,
        );
        assert_eq!(result.len(), 1);
        let (min, max) = bbox(&result).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (0.0, 0.0, 100.0, 100.0));
    }

    #[test]
    fn subtract_everything_leaves_no_paths() {
        let result = combine(
            &[
                rect(0.0, 0.0, 100.0, 100.0),
                rect(-10.0, -10.0, 200.0, 200.0),
            ],
            BooleanOp::Subtract,
            1000.0,
        );
        assert!(result.is_empty());
    }

    #[test]
    fn intersect_keeps_the_shared_area() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 50.0, 100.0, 100.0)],
            BooleanOp::Intersect,
            1000.0,
        );
        assert_eq!(result.len(), 1);
        let (min, max) = bbox(&result).unwrap();
        assert_eq!((min.x, min.y, max.x, max.y), (50.0, 50.0, 100.0, 100.0));
    }

    #[test]
    fn intersect_without_overlap_leaves_nothing() {
        let result = combine(
            &[rect(0.0, 0.0, 50.0, 50.0), rect(100.0, 0.0, 50.0, 50.0)],
            BooleanOp::Intersect,
            1000.0,
        );
        assert!(result.is_empty());
    }

    #[test]
    fn exclude_splits_overlapping_rectangles() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 0.0, 100.0, 100.0)],
            BooleanOp::Exclude,
            1000.0,
        );
        assert_eq!(result.len(), 2, "the overlap is removed");
        let total: f64 = result.iter().map(|p| signed_area(p).abs()).sum();
        assert!((total - 10000.0).abs() < 1.0);
    }

    #[test]
    fn exclude_of_nested_rectangles_creates_a_hole() {
        let result = combine(
            &[rect(0.0, 0.0, 100.0, 100.0), rect(25.0, 25.0, 50.0, 50.0)],
            BooleanOp::Exclude,
            1000.0,
        );
        assert_eq!(result.len(), 2);
        let signs: Vec<bool> = result.iter().map(|p| signed_area(p) > 0.0).collect();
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
