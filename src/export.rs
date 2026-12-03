//! SVG export of single runes.

use crate::model::{Font, Layer, RPath, Rune, P};

fn fmt(value: f64, decimals: usize) -> String {
    if (value - value.round()).abs() < 0.005 {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.*}", decimals, value)
    }
}

fn path_data(path: &RPath, decimals: usize) -> String {
    let mut out = String::new();
    let Some(first) = path.nodes.first() else {
        return out;
    };
    let mut push = |command: &str, points: &[P]| {
        out.push_str(command);
        for p in points {
            out.push_str(&format!(" {} {}", fmt(p.x, decimals), fmt(p.y, decimals)));
        }
    };
    push("M", &[first.pos]);
    let segments = path.segments();
    for (index, (a, b)) in segments.iter().enumerate() {
        let [_, p1, p2, p3] = path.segment_points(*a, *b);
        if !path.is_line_segment(*a, *b) {
            push(" C", &[p1, p2, p3]);
        } else if !(path.closed && index + 1 == segments.len()) {
            // `Z` draws the closing line itself.
            push(" L", &[p3]);
        }
    }
    out.push_str(" Z");
    out
}

/// Path data of everything the layer fills, components included. Open paths
/// have no inside: the canvas does not fill them and fonts cannot store them.
fn layer_data(font: &Font, layer: &Layer, master: usize, decimals: usize) -> String {
    font.placed_paths(layer, master)
        .iter()
        .filter(|placed| placed.path.is_fillable())
        .map(|placed| path_data(&placed.path, decimals))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Complete SVG document for a rune. Counters are cut out with the non-zero
/// rule, exactly like on the canvas and in font rasterizers; even-odd would
/// punch holes into overlapping strokes. Visible layers are painted bottom to top; a layer marked
/// as a mask clips every layer below it instead of being drawn itself.
pub fn rune_svg(font: &Font, rune: &Rune, master: usize) -> String {
    let m = font.master_at(master);
    let layer = rune.master_layer(master);
    let width = layer.map(|l| l.width).unwrap_or(font.units_per_em);
    let top = m.ascender.max(font.units_per_em * 0.75);
    let bottom = m.descender.min(-font.units_per_em * 0.2);
    let height = (top - bottom).max(1.0);
    let decimals = font.export_settings.precision();
    let description = if font.export_settings.include_metadata {
        let mut parts = vec![format!(
            "{} {}",
            font.export_settings.family(font),
            font.export_settings.style()
        )];
        if !font.designer.trim().is_empty() {
            parts.push(format!("Designer: {}", font.designer.trim()));
        }
        if !font.copyright.trim().is_empty() {
            parts.push(font.copyright.trim().to_string());
        }
        if !font.license.trim().is_empty() {
            parts.push(format!("License: {}", font.license.trim()));
        }
        format!("  <desc>{}</desc>\n", html_escape(&parts.join(" · ")))
    } else {
        String::new()
    };

    let layers = crate::outline::layer_stack(rune, master);

    let mut defs = String::new();
    let mut body = String::new();
    let mut mask_id = 0usize;
    for (index, current) in layers.iter().enumerate() {
        if current.mask {
            continue;
        }
        let data = layer_data(font, current, master, decimals);
        if data.is_empty() {
            continue;
        }
        let [red, green, blue] = current.fill_rgb().unwrap_or([0x20, 0x1e, 0x1b]);
        let mut content = format!(
            "    <path d=\"{data}\" fill=\"#{red:02x}{green:02x}{blue:02x}\" fill-rule=\"nonzero\"/>\n"
        );
        for mask in layers[index + 1..].iter().filter(|l| l.mask) {
            let id = format!("mask-{mask_id}");
            mask_id += 1;
            let mask_data = layer_data(font, mask, master, decimals);
            defs.push_str(&format!(
                "  <clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\">"
            ));
            if !mask_data.is_empty() {
                defs.push_str(&format!(
                    "<path d=\"{mask_data}\" clip-rule=\"nonzero\"/>"
                ));
            }
            defs.push_str("</clipPath>\n");
            content = format!("    <g clip-path=\"url(#{id})\">\n{content}    </g>\n");
        }
        body.push_str(&content);
    }

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" overflow=\"visible\">\n\
  <title>{title}</title>\n\
{description}  <defs>\n{defs}  </defs>\n\
  <g transform=\"translate(0 {top}) scale(1 -1)\">\n\
{body}  </g>\n\
</svg>\n",
        w = fmt(width, decimals),
        h = fmt(height, decimals),
        title = html_escape(&rune.name),
        description = description,
        top = fmt(top, decimals),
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
    use crate::model::Shape;

    #[test]
    fn export_settings_control_metadata_and_precision() {
        let mut font = build_demo_font();
        font.export_settings.family_name = "Runes Export".to_string();
        font.export_settings.style_name = "Book".to_string();
        font.export_settings.include_metadata = true;
        font.export_settings.decimals = 1;
        let rune = font.rune_by_name("A").unwrap();
        let svg = rune_svg(&font, rune, 0);
        assert!(svg.contains("<desc>Runes Export Book"), "{svg}");
        assert!(svg.contains("Designer: Runes"), "{svg}");
        assert_eq!(fmt(10.1234, 1), "10.1");
        assert_eq!(fmt(10.6, 0), "11");

        font.export_settings.include_metadata = false;
        let svg = rune_svg(&font, font.rune_by_name("A").unwrap(), 0);
        assert!(!svg.contains("<desc>"), "{svg}");
    }

    #[test]
    fn exports_valid_svg() {
        let font = build_demo_font();
        let rune = font.rune_by_name("o").unwrap();
        let svg = rune_svg(&font, rune, 0);
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("fill-rule=\"nonzero\""));
        assert!(svg.contains(" C "));
        // The ring of o: one subpath for the outside, one for the counter.
        assert_eq!(svg.matches("M ").count(), 2, "{svg}");
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn overlaps_stay_filled_and_open_paths_are_left_out() {
        let font = build_demo_font();
        let mut rune = font.rune_by_name("A").unwrap().clone();
        let mut open = RPath::rectangle(700.0, 0.0, 50.0, 50.0);
        open.closed = false;
        rune.layers[0].shapes = vec![
            Shape::Path {
                path: RPath::rectangle(0.0, 0.0, 300.0, 300.0),
            },
            Shape::Path {
                path: RPath::rectangle(100.0, 100.0, 300.0, 300.0),
            },
            Shape::Path { path: open },
        ];
        let svg = rune_svg(&font, &rune, 0);
        assert_eq!(svg.matches("M ").count(), 2, "{svg}");
        assert!(!svg.contains("evenodd"), "{svg}");
    }

    #[test]
    fn colour_layers_keep_their_fill_and_backups_stay_out() {
        let font = build_demo_font();
        let mut rune = font.rune_by_name("A").unwrap().clone();
        let mut color = rune.layers[0].clone();
        color.kind = crate::model::LayerKind::Color;
        color.color = Some("#FF8000".into());
        let mut backup = rune.layers[0].clone();
        backup.kind = crate::model::LayerKind::Backup;
        rune.layers.push(color);
        rune.layers.push(backup);
        let svg = rune_svg(&font, &rune, 0);
        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        assert!(svg.contains("fill=\"#ff8000\""), "{svg}");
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
        let result = crate::boolean::combine(
            &paths[..1],
            &paths[1],
            crate::boolean::BooleanOp::Subtract,
            1000.0,
        )
        .unwrap()
        .paths;
        layer.shapes = result
            .into_iter()
            .map(|path| Shape::Path { path })
            .collect();
        let svg = rune_svg(&font, &rune, 0);
        assert_eq!(
            svg.matches("M ").count(),
            2,
            "outer contour and hole: {svg}"
        );
        assert!(svg.contains("fill-rule=\"nonzero\""), "{svg}");
    }
}
