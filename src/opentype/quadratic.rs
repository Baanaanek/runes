//! Cubic to quadratic conversion for `glyf` outlines.
//!
//! Every curve is replaced by the shortest quadratic spline that stays within a
//! tolerance. All sources of a variable glyph are converted together and get
//! the same number of points, so their outlines remain compatible.

use crate::model::{RPath, P};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: i16,
    pub y: i16,
    pub on_curve: bool,
}

pub type Contour = Vec<Point>;

/// Splines longer than this mean a broken contour, not a detailed one.
const MAX_SEGMENTS: usize = 64;

/// Converts the same contour of several sources. Returns `None` when the
/// sources do not share their structure.
pub fn convert(sources: &[&RPath], tolerance: f64) -> Option<Vec<Contour>> {
    let first = sources.first()?;
    if sources
        .iter()
        .any(|path| path.nodes.len() != first.nodes.len() || !path.closed)
    {
        return None;
    }
    let mut contours: Vec<Contour> = vec![Vec::new(); sources.len()];
    for (from, to) in first.segments() {
        for (path, contour) in sources.iter().zip(&mut contours) {
            contour.push(point(path.nodes[from].pos, true));
        }
        // A straight segment stays straight only if it is so in every source.
        if sources.iter().all(|path| path.is_line_segment(from, to)) {
            continue;
        }
        let cubics: Vec<[P; 4]> = sources
            .iter()
            .map(|path| {
                let [p0, p1, p2, p3] = path.segment_points(from, to);
                if path.is_line_segment(from, to) {
                    [p0, p0.lerp(p3, 1.0 / 3.0), p0.lerp(p3, 2.0 / 3.0), p3]
                } else {
                    [p0, p1, p2, p3]
                }
            })
            .collect();
        for (controls, contour) in spline_controls(&cubics, tolerance)
            .iter()
            .zip(&mut contours)
        {
            contour.extend(controls.iter().map(|control| point(*control, false)));
        }
    }
    Some(contours)
}

/// Off-curve points for each cubic; the same count for all of them.
fn spline_controls(cubics: &[[P; 4]], tolerance: f64) -> Vec<Vec<P>> {
    for count in 1..=MAX_SEGMENTS {
        let splines: Option<Vec<Vec<P>>> = cubics
            .iter()
            .map(|cubic| approximate(cubic, count, tolerance))
            .collect();
        if let Some(splines) = splines {
            return splines;
        }
    }
    cubics
        .iter()
        .map(|cubic| {
            split(cubic, MAX_SEGMENTS)
                .iter()
                .enumerate()
                .map(|(i, part)| control(part, i as f64 / (MAX_SEGMENTS - 1) as f64))
                .collect()
        })
        .collect()
}

/// Approximates one cubic with `count` quadratics that join smoothly halfway
/// between neighbouring controls. `None` when the result strays too far.
fn approximate(cubic: &[P; 4], count: usize, tolerance: f64) -> Option<Vec<P>> {
    if count == 1 {
        let q = intersection(cubic)?;
        let d1 = cubic[0].lerp(q, 2.0 / 3.0).sub(cubic[1]);
        let d2 = cubic[3].lerp(q, 2.0 / 3.0).sub(cubic[2]);
        return fits(P::ZERO, d1, d2, P::ZERO, tolerance, 0).then(|| vec![q]);
    }
    let parts = split(cubic, count);
    let controls: Vec<P> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| control(part, index as f64 / (count - 1) as f64))
        .collect();
    let mut start = cubic[0];
    let mut start_error = P::ZERO;
    for (index, part) in parts.iter().enumerate() {
        let q = controls[index];
        let end = match controls.get(index + 1) {
            Some(next) => q.lerp(*next, 0.5),
            None => part[3],
        };
        let end_error = end.sub(part[3]);
        let d1 = start.lerp(q, 2.0 / 3.0).sub(part[1]);
        let d2 = end.lerp(q, 2.0 / 3.0).sub(part[2]);
        if end_error.len() > tolerance || !fits(start_error, d1, d2, end_error, tolerance, 0) {
            return None;
        }
        start = end;
        start_error = end_error;
    }
    Some(controls)
}

/// Where the two handles meet, or a point on the line for straight curves.
fn intersection(cubic: &[P; 4]) -> Option<P> {
    let ab = cubic[1].sub(cubic[0]);
    let cd = cubic[3].sub(cubic[2]);
    let cross = ab.x * cd.y - ab.y * cd.x;
    if cross.abs() < 1e-9 {
        let chord = cubic[3].sub(cubic[0]);
        let flat = |p: P| (chord.x * p.y - chord.y * p.x).abs() <= 1e-6 * chord.len().max(1.0);
        return (flat(cubic[1].sub(cubic[0])) && flat(cubic[2].sub(cubic[0])))
            .then(|| cubic[0].lerp(cubic[3], 0.5));
    }
    let ac = cubic[2].sub(cubic[0]);
    let t = (ac.x * cd.y - ac.y * cd.x) / cross;
    Some(cubic[0].add(ab.mul(t)))
}

/// Control of the quadratic that matches a cubic part, weighted from the start
/// tangent to the end tangent.
fn control(part: &[P; 4], t: f64) -> P {
    let from_start = part[0].add(part[1].sub(part[0]).mul(1.5));
    let from_end = part[3].add(part[2].sub(part[3]).mul(1.5));
    from_start.lerp(from_end, t)
}

/// Whether a cubic error curve stays within `tolerance` of the origin.
fn fits(p0: P, p1: P, p2: P, p3: P, tolerance: f64, depth: usize) -> bool {
    if p1.len() <= tolerance && p2.len() <= tolerance {
        return true;
    }
    let middle = p0.add(p1.add(p2).mul(3.0)).add(p3).mul(0.125);
    if middle.len() > tolerance || depth > 16 {
        return false;
    }
    let slope = p3.add(p2).sub(p1).sub(p0).mul(0.125);
    fits(
        p0,
        p0.lerp(p1, 0.5),
        middle.sub(slope),
        middle,
        tolerance,
        depth + 1,
    ) && fits(
        middle,
        middle.add(slope),
        p2.lerp(p3, 0.5),
        p3,
        tolerance,
        depth + 1,
    )
}

/// Splits a cubic into equal parameter ranges.
fn split(cubic: &[P; 4], count: usize) -> Vec<[P; 4]> {
    let mut rest = *cubic;
    let mut parts = Vec::with_capacity(count);
    for remaining in (2..=count).rev() {
        let t = 1.0 / remaining as f64;
        let a = rest[0].lerp(rest[1], t);
        let b = rest[1].lerp(rest[2], t);
        let c = rest[2].lerp(rest[3], t);
        let d = a.lerp(b, t);
        let e = b.lerp(c, t);
        let f = d.lerp(e, t);
        parts.push([rest[0], a, d, f]);
        rest = [f, e, c, rest[3]];
    }
    parts.push(rest);
    parts
}

fn point(p: P, on_curve: bool) -> Point {
    Point {
        x: super::write::to_i16(p.x),
        y: super::write::to_i16(p.y),
        on_curve,
    }
}

/// Exact bounds of rounded quadratic contours, as `glyf` and `hmtx` need them.
pub fn bounds(contours: &[Contour]) -> Option<(i16, i16, i16, i16)> {
    let mut low = P::new(f64::INFINITY, f64::INFINITY);
    let mut high = P::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut include = |p: P| {
        low = P::new(low.x.min(p.x), low.y.min(p.y));
        high = P::new(high.x.max(p.x), high.y.max(p.y));
    };
    for contour in contours {
        let at = |index: usize| {
            let p = contour[index % contour.len()];
            (P::new(f64::from(p.x), f64::from(p.y)), p.on_curve)
        };
        for index in 0..contour.len() {
            let (p, on_curve) = at(index);
            if on_curve {
                include(p);
                continue;
            }
            let neighbour = |(other, other_on): (P, bool)| {
                if other_on {
                    other
                } else {
                    p.lerp(other, 0.5)
                }
            };
            let start = neighbour(at(index + contour.len() - 1));
            let end = neighbour(at(index + 1));
            include(start);
            include(end);
            for (a, b, c) in [(start.x, p.x, end.x), (start.y, p.y, end.y)] {
                let denominator = a - 2.0 * b + c;
                let t = (a - b) / denominator;
                if denominator != 0.0 && t > 0.0 && t < 1.0 {
                    include(start.lerp(p, t).lerp(p.lerp(end, t), t));
                }
            }
        }
    }
    (low.x <= high.x).then(|| {
        (
            low.x.floor() as i16,
            low.y.floor() as i16,
            high.x.ceil() as i16,
            high.y.ceil() as i16,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Node;

    #[test]
    fn circles_stay_round_with_few_points() {
        let circle = RPath::ellipse(500.0, 500.0, 400.0, 400.0);
        let contour = convert(&[&circle], 1.0).unwrap().remove(0);
        assert!(contour.len() <= 20, "{}", contour.len());
        let (x_min, y_min, x_max, y_max) = bounds(&[contour]).unwrap();
        for (value, wanted) in [(x_min, 100), (y_min, 100), (x_max, 900), (y_max, 900)] {
            assert!((value - wanted).abs() <= 1, "{value} {wanted}");
        }
    }

    #[test]
    fn all_sources_get_the_same_structure() {
        let light = RPath::ellipse(250.0, 250.0, 200.0, 240.0);
        let mut bold = RPath::ellipse(300.0, 250.0, 290.0, 250.0);
        bold.nodes[0].hout = bold.nodes[0].hout.mul(1.3);
        // One source has a straight segment where the other one curves.
        bold.nodes[1].hout = P::ZERO;
        bold.nodes[2].hin = P::ZERO;
        let contours = convert(&[&light, &bold], 0.6).unwrap();
        assert_eq!(contours[0].len(), contours[1].len());
        assert!(contours[0]
            .iter()
            .zip(&contours[1])
            .all(|(a, b)| a.on_curve == b.on_curve));
        let triangle = RPath::new(
            vec![
                Node::corner(0.0, 0.0),
                Node::corner(9.0, 0.0),
                Node::corner(0.0, 9.0),
            ],
            true,
        );
        assert!(convert(&[&light, &triangle], 0.6).is_none());
    }

    #[test]
    fn bounds_follow_the_curve_instead_of_the_control_point() {
        let contour = vec![
            Point {
                x: 0,
                y: 0,
                on_curve: true,
            },
            Point {
                x: 50,
                y: 100,
                on_curve: false,
            },
            Point {
                x: 100,
                y: 0,
                on_curve: true,
            },
        ];
        assert_eq!(bounds(&[contour]), Some((0, 0, 100, 50)));
    }
}
