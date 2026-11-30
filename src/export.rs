//! SVG export of single runes.

use crate::model::{Affine, Font, RPath, Rune, Shape, P};

fn fmt(value: f64) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.2}", value)
    }
}

fn mapped(m: Affine, p: P) -> P {
    m.apply(p)
}

fn path_data(path: &RPath, transform: Affine) -> String {
    let mut out = String::new();
    if path.nodes.is_empty() {
        return out;
    }
    let first = mapped(transform, path.nodes[0].pos);
    out.push_str(&format!("M {} {}", fmt(first.x), fmt(first.y)));
    for (a, b) in path.segments() {
        let [p0, p1, p2, p3] = path.segment_points(a, b);
        let (p0, p1, p2, p3) = (
            mapped(transform, p0),
            mapped(transform, p1),
            mapped(transform, p2),
            mapped(transform, p3),
        );
        if path.is_line_segment(a, b) {
            out.push_str(&format!(" L {} {}", fmt(p3.x), fmt(p3.y)));
        } else {
            let _ = p0;
            out.push_str(&format!(
                " C {} {} {} {} {} {}",
                fmt(p1.x),
                fmt(p1.y),
                fmt(p2.x),
                fmt(p2.y),
                fmt(p3.x),
                fmt(p3.y)
            ));
        }
    }
    if path.closed {
        out.push_str(" Z");
    }
    out
}

fn collect(
    font: &Font,
    layer: &crate::model::Layer,
    master: usize,
    transform: Affine,
    depth: usize,
    out: &mut String,
) {
    if depth > 6 {
        return;
    }
    for shape in &layer.shapes {
        match shape {
            Shape::Path { path } => {
                out.push_str(&path_data(path, transform));
                out.push(' ');
            }
            Shape::Component { component } => {
                let Some(base) = font.rune_by_name(&component.base) else {
                    continue;
                };
                let Some(base_layer) = base.master_layer(master) else {
                    continue;
                };
                collect(
                    font,
                    base_layer,
                    master,
                    transform.mul(component.transform),
                    depth + 1,
                    out,
                );
            }
        }
    }
}

/// Complete SVG document for a rune, with counters cut out using the
/// even-odd fill rule. Visible layers are painted bottom to top; a layer marked
/// as a mask clips every layer below it instead of being drawn itself.
pub fn rune_svg(font: &Font, rune: &Rune, master: usize) -> String {
    let m = font.master_at(master);
    let layer = rune.master_layer(master);
    let width = layer.map(|l| l.width).unwrap_or(font.units_per_em);
    let top = m.ascender.max(font.units_per_em * 0.75);
    let bottom = m.descender.min(-font.units_per_em * 0.2);
    let height = (top - bottom).max(1.0);

    let layers: Vec<&crate::model::Layer> = rune
        .layers
        .iter()
        .filter(|l| {
            l.master == master && l.visible && l.kind != crate::model::LayerKind::Background
        })
        .collect();

    let mut defs = String::new();
    let mut body = String::new();
    let mut mask_id = 0usize;
    for (index, current) in layers.iter().enumerate() {
        if current.mask {
            continue;
        }
        let mut data = String::new();
        collect(font, current, master, Affine::IDENTITY, 0, &mut data);
        let mut content = format!(
            "    <path d=\"{}\" fill=\"#201e1b\" fill-rule=\"evenodd\"/>\n",
            data.trim()
        );
        for mask in layers[index + 1..].iter().filter(|l| l.mask) {
            let id = format!("mask-{mask_id}");
            mask_id += 1;
            let mut mask_data = String::new();
            collect(font, mask, master, Affine::IDENTITY, 0, &mut mask_data);
            defs.push_str(&format!(
                "  <clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\">"
            ));
            if !mask_data.trim().is_empty() {
                defs.push_str(&format!(
                    "<path d=\"{}\" clip-rule=\"nonzero\"/>",
                    mask_data.trim()
                ));
            }
            defs.push_str("</clipPath>\n");
            content = format!("    <g clip-path=\"url(#{id})\">\n{content}    </g>\n");
        }
        body.push_str(&content);
    }

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n\
  <title>{title}</title>\n\
  <defs>\n{defs}  </defs>\n\
  <g transform=\"translate(0 {top}) scale(1 -1)\">\n\
{body}  </g>\n\
</svg>\n",
        w = fmt(width),
        h = fmt(height),
        title = html_escape(&rune.name),
        top = fmt(top),
        defs = defs,
        body = body,
    )
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    #[test]
    fn exports_valid_svg() {
        let font = build_demo_font();
        let rune = font.rune_by_name("o").unwrap();
        let svg = rune_svg(&font, rune, 0);
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("fill-rule=\"evenodd\""));
        assert!(svg.contains(" C "));
        assert!(svg.matches("M ").count() >= 2);
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn component_is_inlined() {
        let font = build_demo_font();
        let rune = font.rune_by_name("colon").unwrap();
        let svg = rune_svg(&font, rune, 0);
        // Two period squares => two contours starting at x = 60.
        assert_eq!(svg.matches("M 60 ").count(), 2);
        assert!(
            svg.contains("M 60 260"),
            "component transform missing: {svg}"
        );
    }

    fn rune_with_mask_layer() -> (Font, Rune) {
        let font = build_demo_font();
        let mut rune = font.rune_by_name("A").unwrap().clone();
        let mut mask = crate::model::Layer::new_master(900, "Mask", 0, 600.0);
        mask.kind = crate::model::LayerKind::Backup;
        mask.mask = true;
        mask.shapes.push(Shape::Path {
            path: RPath::rectangle(100.0, 100.0, 200.0, 200.0),
        });
        rune.layers.push(mask);
        (font, rune)
    }

    #[test]
    fn mask_layers_become_clip_paths() {
        let (font, rune) = rune_with_mask_layer();
        let svg = rune_svg(&font, &rune, 0);
        assert!(svg.contains("<clipPath id=\"mask-0\""), "{svg}");
        assert!(svg.contains("clip-path=\"url(#mask-0)\""), "{svg}");
        assert!(svg.contains("M 100 100"), "{svg}");
        assert!(svg.contains("clip-rule=\"nonzero\""), "{svg}");
    }

    #[test]
    fn an_empty_mask_clips_everything_below() {
        let (font, mut rune) = rune_with_mask_layer();
        rune.layers.last_mut().unwrap().shapes.clear();
        let svg = rune_svg(&font, &rune, 0);
        assert!(
            svg.contains("<clipPath id=\"mask-0\" clipPathUnits=\"userSpaceOnUse\"></clipPath>"),
            "{svg}"
        );
    }

    #[test]
    fn unmasked_runes_have_no_clip_paths() {
        let font = build_demo_font();
        let rune = font.rune_by_name("A").unwrap();
        let svg = rune_svg(&font, rune, 0);
        assert!(!svg.contains("clipPath"), "{svg}");
    }

    #[test]
    fn boolean_results_export_with_holes() {
        let font = build_demo_font();
        let mut rune = font.rune_by_name("A").unwrap().clone();
        let layer = &mut rune.layers[0];
        layer.shapes = vec![
            Shape::Path {
                path: RPath::rectangle(0.0, 0.0, 300.0, 300.0),
            },
            Shape::Path {
                path: RPath::rectangle(100.0, 100.0, 100.0, 100.0),
            },
        ];
        let paths: Vec<RPath> = layer
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Path { path } => Some(path.clone()),
                _ => None,
            })
            .collect();
        let result = crate::boolean::combine(&paths, crate::boolean::BooleanOp::Subtract, 1000.0);
        layer.shapes = result
            .into_iter()
            .map(|path| Shape::Path { path })
            .collect();
        let svg = rune_svg(&font, &rune, 0);
        assert!(
            svg.matches("M ").count() >= 2,
            "outer contour and hole: {svg}"
        );
        assert!(svg.contains("fill-rule=\"evenodd\""), "{svg}");
    }
}
