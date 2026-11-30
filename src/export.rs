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
/// even-odd fill rule.
pub fn rune_svg(font: &Font, rune: &Rune, master: usize) -> String {
    let m = font.master_at(master);
    let layer = rune.master_layer(master);
    let width = layer.map(|l| l.width).unwrap_or(font.units_per_em);
    let top = m.ascender.max(font.units_per_em * 0.75);
    let bottom = m.descender.min(-font.units_per_em * 0.2);
    let height = (top - bottom).max(1.0);
    let mut data = String::new();
    if let Some(layer) = layer {
        collect(font, layer, master, Affine::IDENTITY, 0, &mut data);
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n\
  <title>{title}</title>\n\
  <g transform=\"translate(0 {top}) scale(1 -1)\">\n\
    <path d=\"{data}\" fill=\"#201e1b\" fill-rule=\"evenodd\"/>\n\
  </g>\n\
</svg>\n",
        w = fmt(width),
        h = fmt(height),
        title = html_escape(&rune.name),
        top = fmt(top),
        data = data.trim()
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
}
