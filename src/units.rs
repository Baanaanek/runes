//! Changes how many units the em square has, with everything drawn in it.

use crate::drawing::round_node;
use crate::model::{Font, Layer, MetricKey, Shape, P};

/// Parameters that are measured in font units.
const MEASURED_PARAMETERS: [&str; 12] = [
    "typoAscender",
    "typoDescender",
    "typoLineGap",
    "hheaAscender",
    "hheaDescender",
    "hheaLineGap",
    "winAscent",
    "winDescent",
    "underlinePosition",
    "underlineThickness",
    "strikeoutPosition",
    "strikeoutSize",
];

impl Font {
    /// Scales the whole font to a new number of units per em. The result lies
    /// on whole units; numbers inside feature code stay as they are written.
    pub fn scale_to_units(&mut self, units_per_em: f64) {
        let factor = units_per_em / self.units_per_em;
        if !factor.is_finite() || factor <= 0.0 || factor == 1.0 {
            return;
        }
        let scaled = |value: f64| (value * factor).round();
        self.units_per_em = units_per_em;
        self.grid.spacing = (self.grid.spacing * factor).max(1.0);
        for master in &mut self.masters {
            for value in [
                &mut master.ascender,
                &mut master.cap_height,
                &mut master.x_height,
                &mut master.descender,
            ] {
                *value = scaled(*value);
            }
        }
        for pair in &mut self.kerning {
            pair.value = scaled(pair.value);
        }
        for parameter in &mut self.custom_parameters {
            if MEASURED_PARAMETERS.contains(&parameter.name.trim()) {
                if let Ok(value) = parameter.value.trim().parse::<f64>() {
                    parameter.value = format!("{}", scaled(value));
                }
            }
        }
        for rune in &mut self.runes {
            for key in [&mut rune.width_key, &mut rune.lsb_key, &mut rune.rsb_key] {
                match MetricKey::parse(key) {
                    Ok(parsed) if parsed.offset != 0.0 => {
                        *key = format!("={}{:+}", parsed.target, scaled(parsed.offset));
                    }
                    _ => {}
                }
            }
            for layer in &mut rune.layers {
                scale_layer(layer, factor);
            }
        }
    }
}

fn scale_layer(layer: &mut Layer, factor: f64) {
    let scaled = |value: f64| (value * factor).round();
    let point = |value: P| P::new(scaled(value.x), scaled(value.y));
    layer.width = scaled(layer.width);
    layer.lsb = scaled(layer.lsb);
    for shape in &mut layer.shapes {
        match shape {
            Shape::Path { path } => {
                for node in &mut path.nodes {
                    node.pos = node.pos.mul(factor);
                    node.hin = node.hin.mul(factor);
                    node.hout = node.hout.mul(factor);
                    round_node(node, 1.0);
                }
            }
            // The base is scaled on its own; only the place changes.
            Shape::Component { component } => {
                component.transform.tx = scaled(component.transform.tx);
                component.transform.ty = scaled(component.transform.ty);
            }
        }
    }
    for anchor in &mut layer.anchors {
        anchor.pos = point(anchor.pos);
    }
    for hint in &mut layer.hints {
        hint.position = scaled(hint.position);
        hint.width = scaled(hint.width);
    }
    for guide in &mut layer.guides {
        guide.pos = point(guide.pos);
    }
    if let Some(image) = &mut layer.background {
        image.x *= factor;
        image.y *= factor;
        image.scale *= factor;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;
    use crate::model::{Anchor, CustomParameter};

    #[test]
    fn everything_grows_with_the_em_square() {
        let mut font = build_demo_font();
        font.custom_parameters = vec![
            CustomParameter {
                name: "winAscent".to_string(),
                value: "900".to_string(),
            },
            CustomParameter {
                name: "weightClass".to_string(),
                value: "400".to_string(),
            },
        ];
        let a = font.runes.iter().position(|rune| rune.name == "A").unwrap();
        font.runes[a].lsb_key = "=H-20".to_string();
        font.runes[a].width_key = "=H".to_string();
        font.runes[a].layers[0].anchors.push(Anchor {
            name: "top".to_string(),
            pos: P::new(300.0, 700.0),
        });
        let before = font.clone();
        font.scale_to_units(2000.0);
        assert_eq!(font.units_per_em, 2000.0);
        assert_eq!(
            font.masters[0].cap_height,
            before.masters[0].cap_height * 2.0
        );
        assert_eq!(font.kerning[0].value, before.kerning[0].value * 2.0);
        assert_eq!(font.custom_parameters[0].value, "1800");
        assert_eq!(font.custom_parameters[1].value, "400");
        let (old, new) = (&before.runes[a], &font.runes[a]);
        assert_eq!(
            (new.lsb_key.as_str(), new.width_key.as_str()),
            ("=H-40", "=H")
        );
        assert_eq!(new.layers[0].anchors[0].pos, P::new(600.0, 1400.0));
        assert_eq!(new.layers[0].width, old.layers[0].width * 2.0);
        for (old, new) in before.runes.iter().zip(&font.runes) {
            let (old, new) = (&old.layers[0], &new.layers[0]);
            let boxes = (before.layer_bounds(old, 0), font.layer_bounds(new, 0));
            if let (Some((low, high)), Some((min, max))) = boxes {
                assert!(low.mul(2.0).dist(min) < 1.5 && high.mul(2.0).dist(max) < 1.5);
            }
        }
        font.scale_to_units(1000.0);
        assert_eq!(font.rune_by_name("H"), before.rune_by_name("H"));
        assert_eq!(font.rune_by_name("colon"), before.rune_by_name("colon"));
    }

    #[test]
    fn impossible_sizes_change_nothing() {
        let mut font = build_demo_font();
        let before = font.clone();
        for size in [0.0, -5.0, f64::NAN, 1000.0] {
            font.scale_to_units(size);
        }
        assert_eq!(font, before);
    }
}
