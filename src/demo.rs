//! A compact typeface fixture used by tests and UI screenshot tooling.
//!
//! It is not shipped as a sample document; it only keeps geometry, components
//! and metrics covered by the test suite.

use crate::model::{Affine, Category, Component, Font, Layer, Node, RPath, Rune, Shape, P};

const STEM: f64 = 82.0;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape {
    Shape::Path {
        path: RPath::rectangle(x, y, w, h),
    }
}

fn polygon(points: &[(f64, f64)]) -> Shape {
    Shape::Path {
        path: RPath::new(
            points.iter().map(|(x, y)| Node::corner(*x, *y)).collect(),
            true,
        ),
    }
}

fn ring(cx: f64, cy: f64, rx: f64, ry: f64, inner_rx: f64, inner_ry: f64) -> Vec<Shape> {
    let mut outer = RPath::ellipse(cx, cy, rx, ry);
    outer.reverse_direction();
    let inner = RPath::ellipse(cx, cy, inner_rx, inner_ry);
    vec![Shape::Path { path: outer }, Shape::Path { path: inner }]
}

fn glyph(font: &mut Font, name: &str, cp: Option<u32>, width: f64, shapes: Vec<Shape>) -> usize {
    let id = font.take_id();
    let mut rune = Rune::new(id, name, cp);
    rune.category = match cp {
        Some(0x2E) | Some(0x3A) => Category::Punctuation,
        Some(0x20) => Category::Separator,
        _ => Category::Letter,
    };
    rune.script = if cp == Some(0x20) || cp == Some(0x2E) || cp == Some(0x3A) {
        "Common".to_string()
    } else {
        "Latin".to_string()
    };
    for (index, master) in font.masters.clone().iter().enumerate() {
        let layer_id = font.take_id();
        let mut layer = Layer::new_master(layer_id, &master.name, index, width);
        layer.shapes = shapes.clone();
        rune.layers.push(layer);
    }
    font.runes.push(rune);
    font.runes.len() - 1
}

/// Builds the test fixture font.
pub fn build_demo_font() -> Font {
    let mut font = Font::new("Runes Test");
    font.units_per_em = 1000.0;
    font.version_major = 1;
    font.version_minor = 2;
    font.copyright = "Sample design for the Runes font editor".to_string();
    font.designer = "Runes".to_string();
    font.creation_date = "2026-11-30".to_string();
    font.note = "A tiny geometric sample. Draw the rest of the alphabet yourself.".to_string();
    {
        let master = &mut font.masters[0];
        master.ascender = 780.0;
        master.descender = -220.0;
        master.cap_height = 700.0;
        master.x_height = 520.0;
        master.weight = 400.0;
    }

    glyph(&mut font, "space", Some(0x20), 260.0, vec![]);
    glyph(
        &mut font,
        "period",
        Some(0x2E),
        220.0,
        vec![rect(60.0, 0.0, STEM, STEM)],
    );
    glyph(
        &mut font,
        "colon",
        Some(0x3A),
        220.0,
        vec![
            Shape::Component {
                component: Component {
                    base: "period".to_string(),
                    transform: Affine::IDENTITY,
                    ..Component::default()
                },
            },
            Shape::Component {
                component: Component {
                    base: "period".to_string(),
                    transform: Affine::translate(0.0, 260.0),
                    ..Component::default()
                },
            },
        ],
    );
    glyph(
        &mut font,
        "H",
        Some(0x48),
        580.0,
        vec![
            rect(50.0, 0.0, STEM, 700.0),
            rect(448.0, 0.0, STEM, 700.0),
            rect(132.0, 309.0, 316.0, STEM),
        ],
    );
    glyph(
        &mut font,
        "I",
        Some(0x49),
        182.0,
        vec![rect(50.0, 0.0, STEM, 700.0)],
    );
    glyph(
        &mut font,
        "L",
        Some(0x4C),
        540.0,
        vec![rect(50.0, 0.0, STEM, 700.0), rect(132.0, 0.0, 358.0, STEM)],
    );
    glyph(
        &mut font,
        "T",
        Some(0x54),
        580.0,
        vec![
            rect(50.0, 618.0, 480.0, STEM),
            rect(249.0, 0.0, STEM, 618.0),
        ],
    );
    glyph(
        &mut font,
        "E",
        Some(0x45),
        560.0,
        vec![
            rect(50.0, 0.0, STEM, 700.0),
            rect(132.0, 618.0, 348.0, STEM),
            rect(132.0, 309.0, 306.0, STEM),
            rect(132.0, 0.0, 388.0, STEM),
        ],
    );
    glyph(
        &mut font,
        "A",
        Some(0x41),
        600.0,
        vec![
            polygon(&[
                (300.0, 700.0),
                (100.0, 0.0),
                (196.0, 0.0),
                (244.0, 132.0),
                (336.0, 132.0),
                (384.0, 0.0),
                (480.0, 0.0),
            ]),
            {
                // Counter above the crossbar, wound against the outline.
                let counter = RPath::new(
                    vec![
                        Node::corner(300.0, 620.0),
                        Node::corner(368.0, 212.0),
                        Node::corner(232.0, 212.0),
                    ],
                    true,
                );
                Shape::Path { path: counter }
            },
        ],
    );
    glyph(
        &mut font,
        "o",
        Some(0x6F),
        580.0,
        ring(290.0, 258.0, 240.0, 258.0, 158.0, 176.0),
    );
    glyph(
        &mut font,
        "r",
        Some(0x72),
        380.0,
        vec![
            rect(50.0, 0.0, STEM, 520.0),
            rect(132.0, 438.0, 168.0, STEM),
        ],
    );
    glyph(
        &mut font,
        "n",
        Some(0x6E),
        580.0,
        vec![Shape::Path {
            path: RPath::new(
                vec![
                    Node::corner(50.0, 0.0),
                    Node::corner(132.0, 0.0),
                    Node::curve(P::new(132.0, 290.0), P::ZERO, P::new(0.0, 86.0)),
                    Node::curve(P::new(290.0, 446.0), P::new(-87.0, 0.0), P::new(87.0, 0.0)),
                    Node::curve(P::new(448.0, 290.0), P::new(0.0, 86.0), P::ZERO),
                    Node::corner(448.0, 0.0),
                    Node::corner(530.0, 0.0),
                    Node::curve(P::new(530.0, 290.0), P::ZERO, P::new(0.0, 132.0)),
                    Node::curve(P::new(290.0, 520.0), P::new(132.0, 0.0), P::new(-62.0, 0.0)),
                    Node::curve(P::new(132.0, 462.0), P::new(28.0, 32.0), P::ZERO),
                    Node::corner(132.0, 520.0),
                    Node::corner(50.0, 520.0),
                ],
                true,
            ),
        }],
    );

    font.runes.sort_by(|a, b| match (a.unicode, b.unicode) {
        (Some(x), Some(y)) => x.cmp(&y),
        _ => a.name.cmp(&b.name),
    });

    font.set_kerning("T", "o", -60.0);
    font.set_kerning("A", "o", -40.0);
    font
}

/// Renders a short string from a font, returning per-glyph placement, used by
/// the start window and the sample text preview.
pub fn sample_text(font: &Font, text: &str, master: usize) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    let mut x = 0.0;
    for ch in text.chars() {
        let Some(index) = font.runes.iter().position(|r| r.unicode == Some(ch as u32)) else {
            x += font.units_per_em * 0.3;
            continue;
        };
        out.push((index, x));
        x += font.runes[index].base_width(master);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_font_is_well_formed() {
        let font = build_demo_font();
        assert_eq!(font.masters.len(), 1);
        // The runes the interaction tests and documentation scenes open.
        for name in ["A", "E", "H", "T", "n", "o", "period", "colon", "space"] {
            assert!(
                font.rune_by_name(name).is_some(),
                "{name} is part of the demo"
            );
        }
        let mut names = std::collections::HashSet::new();
        assert!(
            font.runes.iter().all(|rune| names.insert(&rune.name)),
            "rune names are unique"
        );
        for rune in &font.runes {
            assert_eq!(rune.layers.len(), 1, "{}", rune.name);
            assert_eq!(rune.layers[0].kind, crate::model::LayerKind::Master);
        }
        let o = font.rune_by_name("o").unwrap();
        assert_eq!(o.layers[0].shapes.len(), 2);
        let colon = font.rune_by_name("colon").unwrap();
        assert_eq!(colon.layers[0].shapes.len(), 2);
        assert!(matches!(colon.layers[0].shapes[0], Shape::Component { .. }));
    }

    #[test]
    fn demo_font_roundtrips() {
        let font = build_demo_font();
        let json = crate::model::DocumentFile::wrap(font).to_json().unwrap();
        let loaded = crate::model::DocumentFile::from_json(&json).unwrap();
        assert_eq!(loaded.family_name, "Runes Test");
        assert_eq!(loaded.runes.len(), 12);
    }
}

#[cfg(test)]
mod shape_structure {
    use super::*;

    #[test]
    fn n_is_a_single_concave_contour() {
        let font = build_demo_font();
        let rune = font.rune_by_name("n").unwrap();
        let layer = rune.master_layer(0).unwrap();
        let contours = crate::render::layer_contours(&font, layer, 0);
        assert_eq!(contours.len(), 1);
        assert!(contours[0].closed);
        let (min, max) = contours[0].bbox();
        assert_eq!(min.x.round(), 50.0);
        assert_eq!(max.x.round(), 530.0);
        assert_eq!(max.y.round(), 520.0);
    }

    #[test]
    fn counter_has_opposite_winding() {
        let font = build_demo_font();
        let rune = font.rune_by_name("A").unwrap();
        let layer = rune.master_layer(0).unwrap();
        let contours = crate::render::layer_contours(&font, layer, 0);
        assert_eq!(contours.len(), 2);
        let areas: Vec<f64> = contours
            .iter()
            .map(|c| {
                let n = c.points.len();
                let mut area = 0.0;
                for i in 0..n {
                    let a = c.points[i];
                    let b = c.points[(i + 1) % n];
                    area += a.x * b.y - b.x * a.y;
                }
                area
            })
            .collect();
        assert!(
            areas[0].signum() != areas[1].signum(),
            "the counter must wind against the outline: {areas:?}"
        );
        assert_eq!(
            contours
                .iter()
                .filter(|c| c.kind() == crate::render::ContourKind::Counter)
                .count(),
            1
        );
    }
}

/// Writes a blueprint-like reference scan used by documentation captures. It
/// is generated on demand and never committed, so the repository carries no
/// demo image.
pub fn write_reference_scan(path: &std::path::Path) -> std::io::Result<()> {
    const W: u32 = 640;
    const H: u32 = 800;
    let mut image = image::RgbImage::from_pixel(W, H, image::Rgb([247, 244, 238]));
    for x in (0..W).step_by(40) {
        for y in 0..H {
            image.put_pixel(x, y, image::Rgb([227, 234, 232]));
        }
    }
    for y in (0..H).step_by(40) {
        for x in 0..W {
            image.put_pixel(x, y, image::Rgb([227, 234, 232]));
        }
    }
    let ink = image::Rgb([74, 88, 96]);
    for points in [
        [
            (322.0, 108.0),
            (298.0, 108.0),
            (212.0, 690.0),
            (270.0, 690.0),
        ],
        [
            (322.0, 108.0),
            (346.0, 108.0),
            (432.0, 690.0),
            (374.0, 690.0),
        ],
        [
            (252.0, 462.0),
            (388.0, 462.0),
            (388.0, 510.0),
            (252.0, 510.0),
        ],
    ] {
        fill_polygon(&mut image, &points, ink);
    }
    image
        .save(path)
        .map_err(|error| std::io::Error::other(error.to_string()))
}

fn fill_polygon(image: &mut image::RgbImage, points: &[(f64, f64)], color: image::Rgb<u8>) {
    let (width, height) = image.dimensions();
    for y in 0..height {
        for x in 0..width {
            let px = x as f64 + 0.5;
            let py = y as f64 + 0.5;
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (xi, yi) = points[i];
                let (xj, yj) = points[j];
                if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            if inside {
                image.put_pixel(x, y, color);
            }
        }
    }
}
