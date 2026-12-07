//! „Runes Grotesk“: a complete geometric sample typeface for trying the
//! editor by hand.
//!
//! Unlike the small fixture in `demo.rs`, this font draws the whole basic
//! Latin alphabet, figures, punctuation and German umlauts in two masters
//! (Regular and Bold). Every rune is built from the same parametric strokes
//! in both masters, so the masters stay point compatible and interpolate.
//! It also carries kerning, components and anchors, which gives every view
//! of the editor real content to work with.

use std::f64::consts::PI;

use crate::model::{Affine, Anchor, Component, Font, Layer, Node, RPath, Rune, Shape, P};

const CAP: f64 = 700.0;
const XH: f64 = 500.0;
const ASC: f64 = 740.0;
const DESC: f64 = -200.0;

/// Stroke parameters of one master.
#[derive(Clone, Copy)]
struct Pen {
    /// Vertical stem width.
    s: f64,
    /// Thickness of horizontal strokes.
    t: f64,
    /// Extra width the heavier master needs to keep its counters open.
    e: f64,
}

impl Pen {
    const REGULAR: Pen = Pen {
        s: 84.0,
        t: 74.0,
        e: 0.0,
    };
    const BOLD: Pen = Pen {
        s: 150.0,
        t: 128.0,
        e: 50.0,
    };

    /// Horizontal width of a diagonal stroke.
    fn sw(self) -> f64 {
        self.s * 1.18
    }

    fn dot(self) -> f64 {
        self.s * 0.62
    }
}

/// One drawn rune: outlines, advance width and anchors.
struct Drawing {
    shapes: Vec<Shape>,
    width: f64,
    anchors: Vec<(&'static str, f64, f64)>,
}

impl Drawing {
    fn new(width: f64) -> Self {
        Self {
            shapes: Vec::new(),
            width,
            anchors: Vec::new(),
        }
    }

    fn path(mut self, path: RPath) -> Self {
        self.shapes.push(Shape::Path { path });
        self
    }

    fn paths(mut self, paths: impl IntoIterator<Item = RPath>) -> Self {
        for path in paths {
            self.shapes.push(Shape::Path { path });
        }
        self
    }

    fn component(mut self, base: &str, dx: f64, dy: f64) -> Self {
        self.shapes.push(Shape::Component {
            component: Component {
                base: base.to_string(),
                transform: Affine::translate(dx, dy),
                ..Component::default()
            },
        });
        self
    }

    fn anchor(mut self, name: &'static str, x: f64, y: f64) -> Self {
        self.anchors.push((name, x, y));
        self
    }
}

// ---------------------------------------------------------------------------
// Stroke primitives. Filled outlines wind counter-clockwise (positive area),
// counters clockwise, as the direction check expects.

fn rect(x: f64, y: f64, w: f64, h: f64) -> RPath {
    RPath::rectangle(x, y, w, h)
}

fn poly(points: &[(f64, f64)]) -> RPath {
    let mut path = RPath::new(
        points.iter().map(|(x, y)| Node::corner(*x, *y)).collect(),
        true,
    );
    if path.signed_area() < 0.0 {
        path.reverse_direction();
    }
    path
}

/// A stroke of width `sw` (measured horizontally) from `bottom` to `top`.
fn diagonal(bottom: (f64, f64), top: (f64, f64), sw: f64) -> RPath {
    poly(&[
        (bottom.0 - sw * 0.5, bottom.1),
        (bottom.0 + sw * 0.5, bottom.1),
        (top.0 + sw * 0.5, top.1),
        (top.0 - sw * 0.5, top.1),
    ])
}

fn dot(cx: f64, cy: f64, r: f64) -> RPath {
    let mut path = RPath::ellipse(cx, cy, r, r);
    path.reverse_direction();
    path
}

/// A closed elliptical ring: filled outline plus counter.
fn ring(cx: f64, cy: f64, rx: f64, ry: f64, pen: Pen) -> [RPath; 2] {
    let mut outer = RPath::ellipse(cx, cy, rx, ry);
    outer.reverse_direction();
    let inner = RPath::ellipse(cx, cy, rx - pen.s, ry - pen.t);
    [outer, inner]
}

fn arc_point(cx: f64, cy: f64, rx: f64, ry: f64, a: f64) -> P {
    P::new(cx + rx * a.cos(), cy + ry * a.sin())
}

fn arc_tangent(rx: f64, ry: f64, a: f64) -> P {
    P::new(-rx * a.sin(), ry * a.cos())
}

/// Angles along an arc, split at every quarter so the extremes carry nodes.
fn arc_angles(from: f64, to: f64) -> Vec<f64> {
    let mut angles = vec![from];
    let step = 90.0;
    let mut next = (from / step).floor() * step + step;
    while next < to - 1e-6 {
        angles.push(next);
        next += step;
    }
    angles.push(to);
    angles
}

/// Cubic nodes along an elliptical arc. Ends are corners without the outside
/// handle; nodes in between are smooth.
fn arc_nodes(cx: f64, cy: f64, rx: f64, ry: f64, degrees: &[f64]) -> Vec<Node> {
    let radians: Vec<f64> = degrees.iter().map(|d| d * PI / 180.0).collect();
    let count = radians.len();
    (0..count)
        .map(|i| {
            let a = radians[i];
            let tangent = arc_tangent(rx, ry, a);
            let hin = if i > 0 {
                let k = 4.0 / 3.0 * ((a - radians[i - 1]) / 4.0).tan();
                P::new(-tangent.x * k, -tangent.y * k)
            } else {
                P::ZERO
            };
            let hout = if i + 1 < count {
                let k = 4.0 / 3.0 * ((radians[i + 1] - a) / 4.0).tan();
                P::new(tangent.x * k, tangent.y * k)
            } else {
                P::ZERO
            };
            Node {
                pos: arc_point(cx, cy, rx, ry, a),
                hin,
                hout,
                smooth: i > 0 && i + 1 < count,
                ..Node::corner(0.0, 0.0)
            }
        })
        .collect()
}

/// An open bow: the part of a ring between two angles (degrees,
/// counter-clockwise from the right), cut straight at both ends.
fn band(cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64, pen: Pen) -> RPath {
    let angles = arc_angles(from, to);
    let mut nodes = arc_nodes(cx, cy, rx, ry, &angles);
    let reversed: Vec<f64> = angles.iter().rev().copied().collect();
    nodes.extend(arc_nodes(cx, cy, rx - pen.s, ry - pen.t, &reversed));
    let mut path = RPath::new(nodes, true);
    if path.signed_area() < 0.0 {
        path.reverse_direction();
    }
    path
}

// ---------------------------------------------------------------------------
// Capitals

fn cap(name: &str, p: Pen) -> Option<Drawing> {
    let (s, t, e, sw) = (p.s, p.t, p.e, p.sw());
    let mid = (CAP - t) * 0.5;
    let d = match name {
        "A" => {
            let (l, r) = (30.0, 590.0 + e);
            let cx = (l + r) * 0.5;
            let bar = 170.0;
            let f = (bar + t * 0.5) / CAP;
            let inner = l + sw * 0.5 + (cx - l - sw * 0.5) * f;
            Drawing::new(r + 30.0)
                .path(diagonal((l + sw * 0.5, 0.0), (cx, CAP), sw))
                .path(diagonal((r - sw * 0.5, 0.0), (cx, CAP), sw))
                .path(rect(inner, bar, 2.0 * (cx - inner), t))
                .anchor("top", cx, CAP)
                .anchor("bottom", cx, 0.0)
        }
        "B" => {
            let l = 70.0;
            let low = 380.0;
            let ry_low = low * 0.5;
            let ry_up = (CAP - low + t) * 0.5;
            let bx = l + 150.0 + e * 0.5;
            Drawing::new(l + 470.0 + e)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, 0.0, bx - l + 1.0, t))
                .path(rect(l, low - t, bx - l + 1.0, t))
                .path(rect(l, CAP - t, bx - l + 1.0, t))
                .path(band(bx, ry_low, 260.0 + e * 0.5, ry_low, -90.0, 90.0, p))
                .path(band(
                    bx,
                    CAP - ry_up,
                    225.0 + e * 0.5,
                    ry_up,
                    -90.0,
                    90.0,
                    p,
                ))
                .anchor("top", l + 230.0, CAP)
        }
        "C" => {
            let (rx, ry) = (310.0 + e * 0.5, CAP * 0.5 + 8.0);
            let cx = 40.0 + rx;
            Drawing::new(cx + rx + 20.0)
                .path(band(cx, CAP * 0.5, rx, ry, 42.0, 318.0, p))
                .anchor("top", cx, CAP)
        }
        "D" => {
            let l = 70.0;
            let ry = CAP * 0.5;
            let bx = l + 130.0 + e * 0.5;
            let rx = 300.0 + e * 0.5;
            Drawing::new(bx + rx + 40.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, 0.0, bx - l + 1.0, t))
                .path(rect(l, CAP - t, bx - l + 1.0, t))
                .path(band(bx, ry, rx, ry, -90.0, 90.0, p))
                .anchor("top", (l + bx + rx) * 0.5, CAP)
        }
        "E" => {
            let l = 70.0;
            let w = 330.0 + e + s;
            Drawing::new(l + w + 40.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, CAP - t, w, t))
                .path(rect(l, mid, w - 30.0, t))
                .path(rect(l, 0.0, w + 10.0, t))
                .anchor("top", l + w * 0.5, CAP)
        }
        "F" => {
            let l = 70.0;
            let w = 320.0 + e + s;
            Drawing::new(l + w + 20.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, CAP - t, w, t))
                .path(rect(l, mid - 10.0, w - 40.0, t))
        }
        "G" => {
            let (rx, ry) = (320.0 + e * 0.5, CAP * 0.5 + 8.0);
            let cx = 40.0 + rx;
            let cy = CAP * 0.5;
            Drawing::new(cx + rx + 50.0)
                .path(band(cx, cy, rx, ry, 42.0, 360.0, p))
                .path(rect(cx + 20.0, cy - t, rx - 20.0, t + 1.0))
                .anchor("top", cx, CAP)
        }
        "H" => {
            let l = 70.0;
            let r = l + 2.0 * s + 330.0 + e;
            Drawing::new(r + 70.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(r - s, 0.0, s, CAP))
                .path(rect(l, mid, r - l, t))
                .anchor("top", (l + r) * 0.5, CAP)
        }
        "I" => Drawing::new(s + 140.0)
            .path(rect(70.0, 0.0, s, CAP))
            .anchor("top", 70.0 + s * 0.5, CAP),
        "J" => {
            let rx = 190.0 + e * 0.5;
            let ry = 220.0;
            let cx = 40.0 + rx;
            Drawing::new(cx + rx + 70.0)
                .path(band(cx, ry, rx, ry, 190.0, 360.0, p))
                .path(rect(cx + rx - s, ry - 1.0, s, CAP - ry + 1.0))
        }
        "K" => {
            let l = 70.0;
            let r = l + s + 400.0 + e;
            let join = l + s - 6.0;
            let arm_bottom = 230.0;
            let y = 410.0;
            let f = (y - arm_bottom) / (CAP - arm_bottom);
            let on_arm = join + sw * 0.5 + (r - sw * 0.5 - join - sw * 0.5) * f;
            Drawing::new(r + 30.0)
                .path(rect(l, 0.0, s, CAP))
                .path(diagonal(
                    (join + sw * 0.5, arm_bottom),
                    (r - sw * 0.5, CAP),
                    sw,
                ))
                .path(diagonal((r - sw * 0.5, 0.0), (on_arm, y), sw))
        }
        "L" => {
            let l = 70.0;
            let w = 310.0 + e + s;
            Drawing::new(l + w + 30.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, 0.0, w, t))
        }
        "M" => {
            let l = 70.0;
            let r = l + 2.0 * s + 480.0 + e;
            let cx = (l + r) * 0.5;
            Drawing::new(r + 70.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(r - s, 0.0, s, CAP))
                .path(diagonal((cx, 0.0), (l + sw * 0.5, CAP), sw))
                .path(diagonal((cx, 0.0), (r - sw * 0.5, CAP), sw))
        }
        "N" => {
            let l = 70.0;
            let r = l + 2.0 * s + 340.0 + e;
            Drawing::new(r + 70.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(r - s, 0.0, s, CAP))
                .path(diagonal((r - sw * 0.5, 0.0), (l + sw * 0.5, CAP), sw))
                .anchor("top", (l + r) * 0.5, CAP)
        }
        "O" => {
            let (rx, ry) = (330.0 + e * 0.5, CAP * 0.5 + 8.0);
            let cx = 40.0 + rx;
            Drawing::new(cx + rx + 40.0)
                .paths(ring(cx, CAP * 0.5, rx, ry, p))
                .anchor("top", cx, CAP)
                .anchor("bottom", cx, 0.0)
        }
        "P" => {
            let l = 70.0;
            let ry = 200.0;
            let bx = l + 150.0 + e * 0.5;
            let rx = 230.0 + e * 0.5;
            Drawing::new(bx + rx + 30.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, CAP - t, bx - l + 1.0, t))
                .path(rect(l, CAP - 2.0 * ry, bx - l + 1.0, t))
                .path(band(bx, CAP - ry, rx, ry, -90.0, 90.0, p))
        }
        "Q" => {
            let (rx, ry) = (330.0 + e * 0.5, CAP * 0.5 + 8.0);
            let cx = 40.0 + rx;
            let [outer, inner] = ring(cx, CAP * 0.5, rx, ry, p);
            Drawing::new(cx + rx + 40.0)
                .path(outer)
                .path(inner)
                .path(diagonal(
                    (cx + rx * 0.75, -60.0),
                    (cx + rx * 0.25, 190.0),
                    sw,
                ))
        }
        "R" => {
            let l = 70.0;
            let ry = 200.0;
            let bx = l + 150.0 + e * 0.5;
            let rx = 230.0 + e * 0.5;
            let r = bx + rx + 20.0;
            Drawing::new(r + 30.0)
                .path(rect(l, 0.0, s, CAP))
                .path(rect(l, CAP - t, bx - l + 1.0, t))
                .path(rect(l, CAP - 2.0 * ry, bx - l + 1.0, t))
                .path(band(bx, CAP - ry, rx, ry, -90.0, 90.0, p))
                .path(diagonal(
                    (r - sw * 0.5, 0.0),
                    (bx, CAP - 2.0 * ry + t * 0.5),
                    sw,
                ))
        }
        "S" => s_shape(CAP, 270.0 + e * 0.5, p).anchor("top", 40.0 + 270.0 + e * 0.5, CAP),
        "T" => {
            let w = 520.0 + e;
            Drawing::new(w + 60.0)
                .path(rect(30.0, CAP - t, w, t))
                .path(rect(30.0 + (w - s) * 0.5, 0.0, s, CAP - t + 1.0))
        }
        "U" => {
            let l = 70.0;
            let rx = 240.0 + e * 0.5;
            let ry = 260.0;
            let cx = l + rx;
            Drawing::new(cx + rx + 70.0)
                .path(rect(l, ry - 1.0, s, CAP - ry + 1.0))
                .path(rect(cx + rx - s, ry - 1.0, s, CAP - ry + 1.0))
                .path(band(cx, ry, rx, ry + 8.0, 180.0, 360.0, p))
                .anchor("top", cx, CAP)
        }
        "V" => {
            let (l, r) = (30.0, 610.0 + e);
            let cx = (l + r) * 0.5;
            Drawing::new(r + 30.0)
                .path(diagonal((cx, 0.0), (l + sw * 0.5, CAP), sw))
                .path(diagonal((cx, 0.0), (r - sw * 0.5, CAP), sw))
        }
        "W" => {
            let (l, r) = (30.0, 880.0 + 2.0 * e);
            let m = (l + r) * 0.5;
            let b1 = (l + m) * 0.5;
            let b2 = (m + r) * 0.5;
            Drawing::new(r + 30.0)
                .path(diagonal((b1, 0.0), (l + sw * 0.5, CAP), sw))
                .path(diagonal((b1, 0.0), (m, CAP), sw))
                .path(diagonal((b2, 0.0), (m, CAP), sw))
                .path(diagonal((b2, 0.0), (r - sw * 0.5, CAP), sw))
        }
        "X" => {
            let (l, r) = (30.0, 590.0 + e);
            Drawing::new(r + 30.0)
                .path(diagonal((l + sw * 0.5, 0.0), (r - sw * 0.5, CAP), sw))
                .path(diagonal((r - sw * 0.5, 0.0), (l + sw * 0.5, CAP), sw))
        }
        "Y" => {
            let (l, r) = (30.0, 590.0 + e);
            let cx = (l + r) * 0.5;
            let join = 320.0;
            Drawing::new(r + 30.0)
                .path(diagonal((cx, join), (l + sw * 0.5, CAP), sw))
                .path(diagonal((cx, join), (r - sw * 0.5, CAP), sw))
                .path(rect(cx - s * 0.5, 0.0, s, join + t * 0.5))
        }
        "Z" => {
            let (l, w) = (40.0, 500.0 + e);
            Drawing::new(l + w + 40.0)
                .path(rect(l, CAP - t, w, t))
                .path(rect(l, 0.0, w, t))
                .path(diagonal(
                    (l + sw * 0.5, t - 1.0),
                    (l + w - sw * 0.5, CAP - t + 1.0),
                    sw,
                ))
        }
        _ => return None,
    };
    Some(d)
}

/// The S shape for capitals and lowercase: two bows that share the spine.
fn s_shape(height: f64, rx: f64, p: Pen) -> Drawing {
    let t = p.t;
    let cx = 40.0 + rx;
    let ry_low = 0.53 * (height + t) * 0.5;
    let ry_up = (height + t) * 0.5 - ry_low;
    Drawing::new(cx + rx + 40.0)
        .path(band(cx, height - ry_up, rx - 20.0, ry_up, 25.0, 272.0, p))
        .path(band(cx, ry_low - 6.0, rx, ry_low + 6.0, -155.0, 92.0, p))
}

// ---------------------------------------------------------------------------
// Lowercase

fn lower(name: &str, p: Pen) -> Option<Drawing> {
    let (s, t, e, sw) = (p.s, p.t, p.e, p.sw());
    let bowl_rx = 250.0 + e * 0.5;
    let bowl_ry = XH * 0.5 + 8.0;
    let cy = XH * 0.5;
    let arch_ry = 240.0;
    let d = match name {
        "a" | "d" | "q" => {
            let cx = 40.0 + bowl_rx;
            let r = cx + bowl_rx;
            let (bottom, top) = match name {
                "a" => (0.0, XH),
                "d" => (0.0, ASC),
                _ => (DESC, XH),
            };
            Drawing::new(r + 70.0)
                .paths(ring(cx, cy, bowl_rx, bowl_ry, p))
                .path(rect(r - s, bottom, s, top - bottom))
                .anchor("top", cx, XH)
        }
        "b" | "p" => {
            let l = 70.0;
            let cx = l + bowl_rx;
            let (bottom, top) = if name == "b" { (0.0, ASC) } else { (DESC, XH) };
            Drawing::new(cx + bowl_rx + 40.0)
                .path(rect(l, bottom, s, top - bottom))
                .paths(ring(cx, cy, bowl_rx, bowl_ry, p))
        }
        "c" => {
            let cx = 40.0 + bowl_rx;
            Drawing::new(cx + bowl_rx + 20.0).path(band(cx, cy, bowl_rx, bowl_ry, 40.0, 320.0, p))
        }
        "e" => {
            let cx = 40.0 + bowl_rx;
            Drawing::new(cx + bowl_rx + 40.0)
                .path(band(cx, cy, bowl_rx, bowl_ry, 0.0, 325.0, p))
                .path(rect(
                    cx - bowl_rx + s * 0.5,
                    cy - t,
                    2.0 * bowl_rx - s * 0.5,
                    t + 1.0,
                ))
                .anchor("top", cx, XH)
        }
        "f" => {
            let fx = 90.0;
            let r = 70.0 + s;
            Drawing::new(fx + s + 150.0 + e * 0.5)
                .path(rect(fx, 0.0, s, ASC - r + 1.0))
                .path(band(fx + r, ASC - r, r, r, 90.0, 180.0, p))
                .path(rect(fx + r - 1.0, ASC - t, 70.0 + e * 0.5, t))
                .path(rect(fx - 60.0, XH - t, s + 180.0 + e * 0.5, t))
        }
        "g" => {
            let cx = 40.0 + bowl_rx;
            let r = cx + bowl_rx;
            let hook_ry = 170.0;
            let hook_cy = DESC + hook_ry;
            Drawing::new(r + 70.0)
                .paths(ring(cx, cy, bowl_rx, bowl_ry, p))
                .path(rect(r - s, hook_cy - 1.0, s, XH - hook_cy + 1.0))
                .path(band(cx, hook_cy, bowl_rx, hook_ry, 200.0, 360.0, p))
        }
        "h" | "n" | "m" | "u" => {
            let l = 70.0;
            let top = if name == "h" { ASC } else { XH };
            if name == "m" {
                let arch_w = 2.0 * s + 170.0 + e * 0.5;
                let arch_cy = XH - arch_ry;
                let second = l + arch_w - s;
                let r = second + arch_w;
                Drawing::new(r + 70.0)
                    .path(rect(l, 0.0, s, XH))
                    .path(band(
                        l + arch_w * 0.5,
                        arch_cy,
                        arch_w * 0.5,
                        arch_ry,
                        0.0,
                        180.0,
                        p,
                    ))
                    .path(rect(second, 0.0, s, arch_cy + 1.0))
                    .path(band(
                        second + arch_w * 0.5,
                        arch_cy,
                        arch_w * 0.5,
                        arch_ry,
                        0.0,
                        180.0,
                        p,
                    ))
                    .path(rect(r - s, 0.0, s, arch_cy + 1.0))
            } else {
                let w = 2.0 * s + 270.0 + e;
                let r = l + w;
                if name == "u" {
                    let arch_cy = arch_ry;
                    Drawing::new(r + 70.0)
                        .path(rect(l, arch_cy - 1.0, s, XH - arch_cy + 1.0))
                        .path(band(
                            l + w * 0.5,
                            arch_cy,
                            w * 0.5,
                            arch_ry + 8.0,
                            180.0,
                            360.0,
                            p,
                        ))
                        .path(rect(r - s, 0.0, s, XH))
                        .anchor("top", l + w * 0.5, XH)
                } else {
                    let arch_cy = XH - arch_ry;
                    Drawing::new(r + 70.0)
                        .path(rect(l, 0.0, s, top))
                        .path(band(
                            l + w * 0.5,
                            arch_cy,
                            w * 0.5,
                            arch_ry + 8.0,
                            0.0,
                            180.0,
                            p,
                        ))
                        .path(rect(r - s, 0.0, s, arch_cy + 1.0))
                        .anchor("top", l + w * 0.5, XH)
                }
            }
        }
        "i" => {
            let l = 70.0;
            Drawing::new(l + s + 70.0)
                .path(rect(l, 0.0, s, XH))
                .path(dot(l + s * 0.5, XH + 150.0 + p.dot() * 0.5, p.dot()))
        }
        "j" => {
            let r_hook = 120.0 + s;
            let l = r_hook * 1.64 - s + 30.0;
            let hook_cx = l + s - r_hook;
            let hook_cy = DESC + r_hook;
            Drawing::new(l + s + 70.0)
                .path(rect(l, hook_cy - 1.0, s, XH - hook_cy + 1.0))
                .path(band(hook_cx, hook_cy, r_hook, r_hook, 230.0, 360.0, p))
                .path(dot(l + s * 0.5, XH + 150.0 + p.dot() * 0.5, p.dot()))
        }
        "k" => {
            let l = 70.0;
            let r = l + s + 320.0 + e;
            let join = l + s - 6.0;
            let arm_bottom = 150.0;
            let y = 300.0;
            let f = (y - arm_bottom) / (XH - arm_bottom);
            let on_arm = join + sw * 0.5 + (r - sw * 0.5 - join - sw * 0.5) * f;
            Drawing::new(r + 30.0)
                .path(rect(l, 0.0, s, ASC))
                .path(diagonal(
                    (join + sw * 0.5, arm_bottom),
                    (r - sw * 0.5, XH),
                    sw,
                ))
                .path(diagonal((r - sw * 0.5, 0.0), (on_arm, y), sw))
        }
        "l" => Drawing::new(s + 140.0).path(rect(70.0, 0.0, s, ASC)),
        "o" => {
            let cx = 40.0 + bowl_rx;
            Drawing::new(cx + bowl_rx + 40.0)
                .paths(ring(cx, cy, bowl_rx, bowl_ry, p))
                .anchor("top", cx, XH)
                .anchor("bottom", cx, 0.0)
        }
        "r" => {
            let l = 70.0;
            let rr = 110.0 + s;
            Drawing::new(l + rr + rr * 0.5 + 30.0)
                .path(rect(l, 0.0, s, XH - rr + 1.0))
                .path(band(l + rr, XH - rr, rr, rr, 55.0, 180.0, p))
        }
        "s" => s_shape(XH, 200.0 + e * 0.5, p),
        "t" => {
            let tx = 110.0;
            Drawing::new(tx + s + 140.0 + e * 0.5)
                .path(rect(tx, 0.0, s, 650.0))
                .path(rect(tx - 70.0, XH - t, s + 160.0 + e * 0.5, t))
        }
        "v" | "y" => {
            let (l, r) = (30.0, 500.0 + e);
            let cx = (l + r) * 0.5;
            let left = diagonal((cx, 0.0), (l + sw * 0.5, XH), sw);
            if name == "v" {
                Drawing::new(r + 30.0)
                    .path(left)
                    .path(diagonal((cx, 0.0), (r - sw * 0.5, XH), sw))
            } else {
                // The right stroke runs on into the descender.
                let top = r - sw * 0.5;
                let x_at = |y: f64| top + (cx - top) * (XH - y) / XH;
                Drawing::new(r + 30.0)
                    .path(left)
                    .path(diagonal((x_at(DESC), DESC), (top, XH), sw))
            }
        }
        "w" => {
            let (l, r) = (30.0, 760.0 + 2.0 * e);
            let m = (l + r) * 0.5;
            let b1 = (l + m) * 0.5;
            let b2 = (m + r) * 0.5;
            Drawing::new(r + 30.0)
                .path(diagonal((b1, 0.0), (l + sw * 0.5, XH), sw))
                .path(diagonal((b1, 0.0), (m, XH), sw))
                .path(diagonal((b2, 0.0), (m, XH), sw))
                .path(diagonal((b2, 0.0), (r - sw * 0.5, XH), sw))
        }
        "x" => {
            let (l, r) = (30.0, 480.0 + e);
            Drawing::new(r + 30.0)
                .path(diagonal((l + sw * 0.5, 0.0), (r - sw * 0.5, XH), sw))
                .path(diagonal((r - sw * 0.5, 0.0), (l + sw * 0.5, XH), sw))
        }
        "z" => {
            let (l, w) = (40.0, 400.0 + e);
            Drawing::new(l + w + 40.0)
                .path(rect(l, XH - t, w, t))
                .path(rect(l, 0.0, w, t))
                .path(diagonal(
                    (l + sw * 0.5, t - 1.0),
                    (l + w - sw * 0.5, XH - t + 1.0),
                    sw,
                ))
        }
        _ => return None,
    };
    Some(d)
}

// ---------------------------------------------------------------------------
// Figures (tabular) and punctuation

fn figure(name: &str, p: Pen) -> Option<Drawing> {
    let (s, t, e, sw) = (p.s, p.t, p.e, p.sw());
    let width = 600.0 + e;
    let cx = width * 0.5;
    let (l, r) = (60.0, width - 60.0);
    let d = Drawing::new(width);
    let d = match name {
        "zero" => d.paths(ring(cx, CAP * 0.5, cx - 60.0, CAP * 0.5 + 8.0, p)),
        "one" => {
            let x0 = cx - s * 0.5 + 30.0;
            d.path(rect(x0, 0.0, s, CAP)).path(poly(&[
                (x0 - 160.0, CAP - 140.0 - 1.1 * t),
                (x0 + 1.0, CAP - 1.1 * t),
                (x0 + 1.0, CAP),
                (x0 - 160.0, CAP - 140.0),
            ]))
        }
        "two" => {
            let (rx, ry) = (cx - 70.0, 200.0);
            let bowl_cy = CAP - ry;
            let a = -35.0_f64.to_radians();
            let outer = arc_point(cx, bowl_cy, rx, ry, a);
            let inner = arc_point(cx, bowl_cy, rx - s, ry - t, a);
            d.path(band(cx, bowl_cy, rx, ry, -35.0, 160.0, p))
                .path(poly(&[
                    (l, t - 1.0),
                    (l + sw * 1.2, t - 1.0),
                    (outer.x, outer.y),
                    (inner.x, inner.y),
                ]))
                .path(rect(l, 0.0, r - l, t))
        }
        "three" => {
            let ry_low = 0.54 * (CAP + t) * 0.5;
            let ry_up = (CAP + t) * 0.5 - ry_low;
            let rx = cx - 60.0;
            d.path(band(cx, CAP - ry_up, rx - 20.0, ry_up, -90.0, 150.0, p))
                .path(band(cx, ry_low, rx, ry_low + 6.0, -150.0, 90.0, p))
                .path(rect(cx - 110.0, 2.0 * ry_low - t + 6.0, 112.0, t))
        }
        "four" => {
            let xs = r - s - 50.0;
            let bar = 170.0;
            d.path(rect(xs, 0.0, s, CAP))
                .path(rect(l, bar, r - l, t))
                .path(diagonal(
                    (l + sw * 0.6, bar),
                    (xs + s - sw * 0.6, CAP),
                    sw * 1.1,
                ))
        }
        "five" => {
            let ry = 240.0;
            let rx = cx - 60.0;
            let a = 105.0_f64.to_radians();
            let join = arc_point(cx, ry, rx, ry, a);
            let xl = l + 20.0;
            d.path(rect(xl, CAP - t, r - xl - 30.0, t))
                .path(rect(xl, join.y - t, s, CAP - join.y + t))
                .path(rect(xl, join.y - t, join.x - xl + 2.0, t))
                .path(band(cx, ry, rx, ry, -150.0, 105.0, p))
        }
        "six" | "nine" => {
            let ry = 240.0;
            let rx = cx - 60.0;
            let shapes = Drawing::new(width)
                .paths(ring(cx, ry - 8.0, rx, ry, p))
                .path(diagonal((l + sw * 0.5 + 6.0, ry), (cx + 90.0, CAP), sw));
            if name == "six" {
                shapes
            } else {
                rotate_half_turn(shapes, cx, CAP * 0.5)
            }
        }
        "seven" => d.path(rect(l, CAP - t, r - l, t)).path(diagonal(
            (cx - 40.0, 0.0),
            (r - sw * 0.5, CAP - t + 1.0),
            sw,
        )),
        "eight" => {
            let (rx_low, ry_low) = (cx - 55.0, 200.0);
            let (rx_up, ry_up) = (cx - 90.0, 175.0);
            d.paths(ring(cx, ry_low - 8.0, rx_low, ry_low, p))
                .paths(ring(cx, CAP - ry_up + 8.0, rx_up, ry_up, p))
        }
        _ => return None,
    };
    Some(d)
}

fn rotate_half_turn(mut drawing: Drawing, cx: f64, cy: f64) -> Drawing {
    for shape in &mut drawing.shapes {
        if let Shape::Path { path } = shape {
            for node in &mut path.nodes {
                node.pos = P::new(2.0 * cx - node.pos.x, 2.0 * cy - node.pos.y);
                node.hin = P::new(-node.hin.x, -node.hin.y);
                node.hout = P::new(-node.hout.x, -node.hout.y);
            }
        }
    }
    drawing
}

fn punctuation(name: &str, p: Pen) -> Option<Drawing> {
    let (s, t, e, sw) = (p.s, p.t, p.e, p.sw());
    let r = p.dot();
    let d = match name {
        "space" => Drawing::new(260.0 + e * 0.5),
        "period" => Drawing::new(2.0 * r + 140.0).path(dot(70.0 + r, r, r)),
        "comma" => {
            let cx = 70.0 + r;
            Drawing::new(2.0 * r + 140.0)
                .path(dot(cx, r, r))
                .path(poly(&[
                    (cx - r * 0.55, -150.0),
                    (cx - r * 0.05, -150.0),
                    (cx + r, r * 0.9),
                    (cx + r * 0.05, r * 0.5),
                ]))
        }
        "colon" => Drawing::new(2.0 * r + 140.0)
            .component("period", 0.0, 0.0)
            .component("period", 0.0, XH - 2.0 * r),
        "semicolon" => Drawing::new(2.0 * r + 140.0)
            .component("comma", 0.0, 0.0)
            .component("period", 0.0, XH - 2.0 * r),
        "hyphen" => {
            Drawing::new(330.0 + e * 0.5).path(rect(50.0, 250.0 - t * 0.5, 230.0 + e * 0.5, t))
        }
        "exclam" => {
            let cx = 70.0 + r;
            Drawing::new(2.0 * r + 140.0)
                .path(rect(cx - s * 0.5, 2.0 * r + 90.0, s, CAP - 2.0 * r - 90.0))
                .path(dot(cx, r, r))
        }
        "question" => {
            let rx = 150.0 + s * 0.6;
            let ry = 190.0;
            let cx = 40.0 + rx;
            let bowl_cy = CAP - ry;
            Drawing::new(cx + rx + 40.0)
                .path(band(cx, bowl_cy, rx, ry, -90.0, 170.0, p))
                .path(rect(
                    cx - s * 0.5,
                    2.0 * r + 90.0,
                    s,
                    bowl_cy - ry + t - 2.0 * r - 90.0,
                ))
                .path(dot(cx, r, r))
        }
        "quotesingle" => Drawing::new(s + 140.0).path(rect(70.0, CAP - 230.0, s, 230.0)),
        "quotedbl" => Drawing::new(2.0 * s + 200.0)
            .path(rect(70.0, CAP - 230.0, s, 230.0))
            .path(rect(130.0 + s, CAP - 230.0, s, 230.0)),
        "slash" => Drawing::new(400.0 + e * 0.5).path(diagonal(
            (40.0 + sw * 0.5, DESC + 60.0),
            (360.0 + e * 0.5 - sw * 0.5, ASC),
            sw,
        )),
        "parenleft" => Drawing::new(300.0 + e * 0.5).path(band(
            330.0 + e * 0.5,
            270.0,
            270.0 + e * 0.5,
            480.0,
            118.0,
            242.0,
            Pen { s: p.s, t: p.s, e },
        )),
        "parenright" => Drawing::new(300.0 + e * 0.5).path(band(
            -30.0,
            270.0,
            270.0 + e * 0.5,
            480.0,
            -62.0,
            62.0,
            Pen { s: p.s, t: p.s, e },
        )),
        "dieresis" => {
            let gap = 70.0 + e * 0.3;
            let width = 4.0 * r + gap + 120.0;
            Drawing::new(width)
                .path(dot(60.0 + r, XH + 150.0 + r * 0.5, r))
                .path(dot(60.0 + 3.0 * r + gap, XH + 150.0 + r * 0.5, r))
                .anchor("_top", width * 0.5, XH)
        }
        _ => return None,
    };
    Some(d)
}

// ---------------------------------------------------------------------------
// Assembly

const CAPITALS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const FIGURES: [(&str, char); 10] = [
    ("zero", '0'),
    ("one", '1'),
    ("two", '2'),
    ("three", '3'),
    ("four", '4'),
    ("five", '5'),
    ("six", '6'),
    ("seven", '7'),
    ("eight", '8'),
    ("nine", '9'),
];
const PUNCTUATION: [(&str, char); 14] = [
    ("space", ' '),
    ("exclam", '!'),
    ("quotedbl", '"'),
    ("quotesingle", '\''),
    ("parenleft", '('),
    ("parenright", ')'),
    ("comma", ','),
    ("hyphen", '-'),
    ("period", '.'),
    ("slash", '/'),
    ("colon", ':'),
    ("semicolon", ';'),
    ("question", '?'),
    ("dieresis", '\u{A8}'),
];
const UMLAUTS: [(&str, &str, char); 6] = [
    ("Adieresis", "A", 'Ä'),
    ("Odieresis", "O", 'Ö'),
    ("Udieresis", "U", 'Ü'),
    ("adieresis", "a", 'ä'),
    ("odieresis", "o", 'ö'),
    ("udieresis", "u", 'ü'),
];

fn draw(name: &str, pen: Pen) -> Drawing {
    cap(name, pen)
        .or_else(|| lower(name, pen))
        .or_else(|| figure(name, pen))
        .or_else(|| punctuation(name, pen))
        .unwrap_or_else(|| panic!("Runes Grotesk has no drawing for {name}"))
}

fn add_rune(font: &mut Font, name: &str, unicode: char, drawings: &[Drawing]) {
    let id = font.take_id();
    let mut rune = Rune::new(id, name, Some(unicode as u32));
    crate::glyphsets::assign_unicode_info(&mut rune);
    for (index, drawing) in drawings.iter().enumerate() {
        let layer_id = font.take_id();
        let master = font.masters[index].name.clone();
        let mut layer = Layer::new_master(layer_id, &master, index, drawing.width.round());
        layer.shapes = drawing.shapes.clone();
        layer.anchors = drawing
            .anchors
            .iter()
            .map(|(name, x, y)| Anchor {
                name: name.to_string(),
                pos: P::new(x.round(), y.round()),
            })
            .collect();
        rune.layers.push(layer);
    }
    font.runes.push(rune);
}

/// Builds Runes Grotesk with a Regular and a Bold master.
pub fn build_test_font() -> Font {
    let mut font = Font::new("Runes Grotesk");
    font.units_per_em = 1000.0;
    font.version_major = 1;
    font.version_minor = 0;
    font.designer = "Runes".to_string();
    font.copyright = "Sample typeface for testing the Runes font editor".to_string();
    font.note =
        "A geometric sans in two compatible masters. Built in code by src/testfont.rs.".to_string();
    {
        let master = &mut font.masters[0];
        master.name = "Regular".to_string();
        master.weight = 400.0;
        master.ascender = 760.0;
        master.cap_height = CAP;
        master.x_height = XH;
        master.descender = -220.0;
    }
    font.axes.weight = true;
    let bold = font.duplicate_master(0).expect("the regular master exists");
    font.masters[bold].name = "Bold".to_string();
    font.masters[bold].weight = 700.0;

    let pens = [Pen::REGULAR, Pen::BOLD];
    let mut names: Vec<(String, char)> = Vec::new();
    names.extend(CAPITALS.chars().map(|c| (c.to_string(), c)));
    names.extend(LOWERCASE.chars().map(|c| (c.to_string(), c)));
    names.extend(FIGURES.iter().map(|(n, c)| (n.to_string(), *c)));
    names.extend(PUNCTUATION.iter().map(|(n, c)| (n.to_string(), *c)));
    for (name, unicode) in &names {
        let drawings: Vec<Drawing> = pens.iter().map(|pen| draw(name, *pen)).collect();
        add_rune(&mut font, name, *unicode, &drawings);
    }

    // Umlauts are base plus dieresis, placed on the base's "top" anchor.
    for (name, base, unicode) in UMLAUTS {
        let drawings: Vec<Drawing> = pens
            .iter()
            .map(|pen| {
                let base_drawing = draw(base, *pen);
                let mark = draw("dieresis", *pen);
                let (_, top_x, top_y) = *base_drawing
                    .anchors
                    .iter()
                    .find(|(anchor, _, _)| *anchor == "top")
                    .expect("umlaut bases carry a top anchor");
                let (_, mark_x, mark_y) = mark.anchors[0];
                Drawing::new(base_drawing.width)
                    .component(base, 0.0, 0.0)
                    .component(
                        "dieresis",
                        (top_x - mark_x).round(),
                        (top_y - mark_y).round(),
                    )
            })
            .collect();
        add_rune(&mut font, name, unicode, &drawings);
    }

    for (left, right, value) in [
        ("A", "V", -70.0),
        ("V", "A", -70.0),
        ("A", "T", -60.0),
        ("T", "A", -60.0),
        ("A", "Y", -60.0),
        ("Y", "A", -60.0),
        ("A", "W", -40.0),
        ("W", "A", -40.0),
        ("L", "T", -80.0),
        ("L", "V", -70.0),
        ("L", "Y", -70.0),
        ("P", "A", -50.0),
        ("P", "period", -90.0),
        ("P", "comma", -90.0),
        ("T", "a", -80.0),
        ("T", "e", -80.0),
        ("T", "o", -80.0),
        ("T", "r", -50.0),
        ("T", "period", -90.0),
        ("T", "comma", -90.0),
        ("V", "a", -50.0),
        ("V", "o", -50.0),
        ("Y", "o", -70.0),
        ("Y", "a", -70.0),
        ("F", "a", -40.0),
        ("F", "period", -80.0),
        ("r", "period", -60.0),
        ("r", "comma", -60.0),
        ("f", "o", -20.0),
        ("o", "v", -15.0),
        ("v", "o", -15.0),
        ("o", "x", -15.0),
        ("x", "o", -15.0),
    ] {
        font.set_kerning(left, right, value);
    }
    font
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{check_font, Check};

    #[test]
    fn grotesk_draws_the_basic_alphabet() {
        let font = build_test_font();
        assert_eq!(font.masters.len(), 2);
        for c in CAPITALS.chars().chain(LOWERCASE.chars()) {
            let rune = font
                .runes
                .iter()
                .find(|rune| rune.unicode == Some(c as u32))
                .unwrap_or_else(|| panic!("{c} is missing"));
            for master in 0..2 {
                assert!(
                    crate::outline::is_drawn(rune.master_layer(master).unwrap(), master),
                    "{c} is drawn in master {master}"
                );
            }
        }
    }

    #[test]
    fn grotesk_passes_the_font_check() {
        let font = build_test_font();
        let findings: Vec<_> = check_font(&font)
            .into_iter()
            .filter(|finding| finding.check != Check::NotDrawn)
            .collect();
        let report: Vec<String> = findings
            .iter()
            .map(|finding| {
                let rune = finding
                    .rune
                    .and_then(|id| font.runes.iter().find(|rune| rune.id == id))
                    .map(|rune| rune.name.clone())
                    .unwrap_or_default();
                format!("{:?} {} {}", finding.check, rune, finding.detail)
            })
            .collect();
        assert!(report.is_empty(), "{report:#?}");
    }

    #[test]
    fn grotesk_masters_share_their_structure() {
        let font = build_test_font();
        for rune in &font.runes {
            let regular = rune.master_layer(0).unwrap();
            let bold = rune.master_layer(1).unwrap();
            assert_eq!(regular.shapes.len(), bold.shapes.len(), "{}", rune.name);
            for (a, b) in regular.shapes.iter().zip(&bold.shapes) {
                if let (Shape::Path { path: a }, Shape::Path { path: b }) = (a, b) {
                    assert_eq!(a.nodes.len(), b.nodes.len(), "{}", rune.name);
                }
            }
        }
    }

    #[test]
    fn grotesk_roundtrips_through_the_file_format() {
        let font = build_test_font();
        let json = crate::model::DocumentFile::wrap(font.clone())
            .to_json()
            .unwrap();
        let loaded = crate::model::DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.family_name, "Runes Grotesk");
        assert_eq!(loaded.runes.len(), font.runes.len());
    }
}
