//! Interpolating layers and masters between two masters.

use super::*;

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn mix_point(a: P, b: P, t: f64) -> P {
    P::new(mix(a.x, b.x, t), mix(a.y, b.y, t))
}

fn interpolation_error(rune: &Rune, reason: &'static str) -> String {
    format!("{}: {}", rune.name, crate::i18n::t(reason))
}

fn interpolate_layers(a: &Layer, b: &Layer, t: f64) -> Result<Layer, &'static str> {
    if a.shapes.len() != b.shapes.len() {
        return Err("shapes are not interpolation-compatible");
    }
    let mut shapes = Vec::with_capacity(a.shapes.len());
    for (a_shape, b_shape) in a.shapes.iter().zip(&b.shapes) {
        match (a_shape, b_shape) {
            (Shape::Path { path: a_path }, Shape::Path { path: b_path }) => {
                shapes.push(Shape::Path {
                    path: interpolate_path(a_path, b_path, t)?,
                });
            }
            (
                Shape::Component {
                    component: a_component,
                },
                Shape::Component {
                    component: b_component,
                },
            ) if a_component.base == b_component.base
                && a_component.semantic == b_component.semantic
                && a_component.anchor == b_component.anchor
                && a_component.parent_anchor == b_component.parent_anchor =>
            {
                shapes.push(Shape::Component {
                    component: Component {
                        base: a_component.base.clone(),
                        semantic: a_component.semantic,
                        anchor: a_component.anchor.clone(),
                        parent_anchor: a_component.parent_anchor.clone(),
                        automatic: a_component.automatic && b_component.automatic,
                        transform: Affine {
                            a: mix(a_component.transform.a, b_component.transform.a, t),
                            b: mix(a_component.transform.b, b_component.transform.b, t),
                            c: mix(a_component.transform.c, b_component.transform.c, t),
                            d: mix(a_component.transform.d, b_component.transform.d, t),
                            tx: mix(a_component.transform.tx, b_component.transform.tx, t),
                            ty: mix(a_component.transform.ty, b_component.transform.ty, t),
                        },
                    },
                });
            }
            (Shape::Component { .. }, Shape::Component { .. }) => {
                return Err("component bases differ");
            }
            _ => return Err("shapes are not interpolation-compatible"),
        }
    }
    // Anchors pair by name, their order carries no meaning. An anchor that only
    // one source has cannot be interpolated and must not block the outline.
    let anchors = a
        .anchors
        .iter()
        .filter_map(|anchor| {
            let other = b.anchors.iter().find(|other| other.name == anchor.name)?;
            Some(Anchor {
                name: anchor.name.clone(),
                pos: mix_point(anchor.pos, other.pos, t),
            })
        })
        .collect();

    let mut layer = a.clone();
    layer.id = 0;
    layer.name.clear();
    layer.associated_master = None;
    layer.condition = a.condition.clone();
    layer.width = mix(a.width, b.width, t);
    layer.lsb = mix(a.lsb, b.lsb, t);
    layer.shapes = shapes;
    layer.anchors = anchors;
    // Guides are construction aids; the intermediate master inherits the first
    // source's guides instead of trying to pair arbitrary guide lists.
    layer.guides = a.guides.clone();
    if a.hints.len() == b.hints.len() && a.hints.iter().zip(&b.hints).all(|(a, b)| a.axis == b.axis)
    {
        for (hint, other) in layer.hints.iter_mut().zip(&b.hints) {
            hint.position = mix(hint.position, other.position, t);
            hint.width = mix(hint.width, other.width, t);
        }
    }
    layer.background = None;
    layer.mask = false;
    Ok(layer)
}

fn interpolate_path(a: &RPath, b: &RPath, t: f64) -> Result<RPath, &'static str> {
    if a.nodes.len() != b.nodes.len() {
        return Err("path node counts differ");
    }
    if a.closed != b.closed {
        return Err("path open/closed state differs");
    }
    let same_serif =
        |(a, b): (&Node, &Node)| Serif::same_drawing(a.serif.as_ref(), b.serif.as_ref());
    if !a.nodes.iter().zip(&b.nodes).all(same_serif) {
        return Err("serifs differ");
    }
    let nodes = a
        .nodes
        .iter()
        .zip(&b.nodes)
        .map(|(a_node, b_node)| Node {
            pos: mix_point(a_node.pos, b_node.pos, t),
            hin: mix_point(a_node.hin, b_node.hin, t),
            hout: mix_point(a_node.hout, b_node.hout, t),
            smooth: a_node.smooth && b_node.smooth,
            // A lock or orientation that only one master has says nothing
            // about the shape in between.
            locked: a_node.locked && b_node.locked,
            orientation: if a_node.orientation == b_node.orientation {
                a_node.orientation
            } else {
                NodeOrientation::Left
            },
            serif: match (&a_node.serif, &b_node.serif) {
                (Some(a), Some(b)) => Some(Serif {
                    scale: mix(a.scale, b.scale, t),
                    ..a.clone()
                }),
                _ => None,
            },
        })
        .collect();
    Ok(RPath {
        nodes,
        closed: a.closed,
    })
}

impl Font {
    /// Builds an intermediate master from two compatible source masters.
    ///
    /// The result is a normal static master, so it uses the existing master
    /// and layer format and needs no new format version. Every rune must have
    /// compatible master layers; a mismatch aborts before anything is changed.
    pub fn interpolate_master(
        &mut self,
        a: usize,
        b: usize,
        t: f64,
        name: &str,
    ) -> Result<usize, String> {
        if self.masters.len() < 2 || a >= self.masters.len() || b >= self.masters.len() || a == b {
            return Err(crate::i18n::t("Choose two different masters.").to_string());
        }
        let t = t.clamp(0.0, 1.0);
        let base = name.trim();
        let base = if base.is_empty() {
            format!(
                "{} {}%",
                crate::i18n::t("Interpolated"),
                (t * 100.0).round() as i32
            )
        } else {
            base.to_string()
        };
        let master_name = self.unique_master_name(&base);
        let a_master = self.masters[a].clone();
        let b_master = self.masters[b].clone();
        let new_index = self.masters.len();

        // Build every layer before touching the font, so an incompatible rune
        // leaves the document completely unchanged.
        let mut prepared = Vec::with_capacity(self.runes.len());
        for rune in &self.runes {
            let mut layer = self.interpolate_layer_for_rune(a, b, rune, t)?;
            layer.master = new_index;
            layer.name = master_name.clone();
            prepared.push((rune.id, layer));
        }

        let id = self.take_id();
        let custom_axis_values = (0..self.axes.custom.len())
            .map(|axis| {
                mix(
                    a_master
                        .custom_axis_values
                        .get(axis)
                        .copied()
                        .unwrap_or(self.axes.custom[axis].default),
                    b_master
                        .custom_axis_values
                        .get(axis)
                        .copied()
                        .unwrap_or(self.axes.custom[axis].default),
                    t,
                )
            })
            .collect();
        let mut next_id = self.next_id;
        for (_, layer) in &mut prepared {
            layer.id = next_id;
            next_id += 1;
        }
        self.masters.push(Master {
            id,
            name: master_name,
            weight: mix(a_master.weight, b_master.weight, t),
            width: mix(a_master.width, b_master.width, t),
            ascender: mix(a_master.ascender, b_master.ascender, t),
            cap_height: mix(a_master.cap_height, b_master.cap_height, t),
            x_height: mix(a_master.x_height, b_master.x_height, t),
            descender: mix(a_master.descender, b_master.descender, t),
            italic_angle: mix(a_master.italic_angle, b_master.italic_angle, t),
            custom_axis_values,
            // Zones set by hand blend like the metrics when both masters
            // have the same number; otherwise the new master's are automatic.
            alignment_zones: if a_master.alignment_zones.len() == b_master.alignment_zones.len() {
                a_master
                    .alignment_zones
                    .iter()
                    .zip(&b_master.alignment_zones)
                    .map(|(a, b)| AlignmentZone {
                        position: mix(a.position, b.position, t),
                        size: mix(a.size, b.size, t),
                    })
                    .collect()
            } else {
                Vec::new()
            },
        });
        self.master_order.push(id);
        self.next_id = next_id;
        for (rune_id, layer) in prepared {
            if let Some(rune) = self.runes.iter_mut().find(|rune| rune.id == rune_id) {
                rune.layers.push(layer);
            }
        }
        Ok(new_index)
    }

    /// Interpolates one rune for a live preview. No document state changes.
    pub fn interpolate_layer_for_rune(
        &self,
        a: usize,
        b: usize,
        rune: &Rune,
        t: f64,
    ) -> Result<Layer, String> {
        if a == b || a >= self.masters.len() || b >= self.masters.len() {
            return Err(crate::i18n::t("Choose two different masters.").to_string());
        }
        let a_layer = rune
            .master_layer(a)
            .ok_or_else(|| interpolation_error(rune, "missing master layer"))?;
        let b_layer = rune
            .master_layer(b)
            .ok_or_else(|| interpolation_error(rune, "missing master layer"))?;
        interpolate_layers(a_layer, b_layer, t.clamp(0.0, 1.0))
            .map_err(|reason| interpolation_error(rune, reason))
    }
}
