//! Outlines as they are actually drawn and exported.
//!
//! Every consumer (canvas, previews, SVG, UFO, TrueType and CFF) needs the same
//! answer to "which contours does this layer produce?". The component expansion
//! lives here once, so the views can never disagree with the export.

use crate::model::{Affine, Font, HintAxis, Layer, LayerKind, RPath, Rune, Shape, P};

/// A contour after component expansion.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedPath {
    pub path: RPath,
    /// Index of the shape in the layer that was expanded. Contours that come
    /// out of a component carry the component's index.
    pub shape: usize,
    /// Whether the contour came out of a component instead of the layer itself.
    pub from_component: bool,
}

/// Nesting beyond this is a damaged document, not a design.
const MAX_DEPTH: usize = 16;

impl Font {
    /// Expands all components of a layer. Missing bases are skipped and
    /// reference cycles stop at the repeated rune.
    pub fn placed_paths(&self, layer: &Layer, master: usize) -> Vec<PlacedPath> {
        let mut out = Vec::new();
        for (index, shape) in layer.shapes.iter().enumerate() {
            match shape {
                Shape::Path { path } => out.push(PlacedPath {
                    path: self.path_with_serifs(path, master).into_owned(),
                    shape: index,
                    from_component: false,
                }),
                Shape::Component { component } => {
                    let Some(transform) = component.resolved_transform_in(self, layer, master)
                    else {
                        continue;
                    };
                    let mut paths = Vec::new();
                    self.expand_base(
                        &component.base,
                        master,
                        transform,
                        &mut Vec::new(),
                        &mut paths,
                    );
                    out.extend(paths.into_iter().map(|path| PlacedPath {
                        path,
                        shape: index,
                        from_component: true,
                    }));
                }
            }
        }
        out
    }

    /// The outlines of one component in its parent's coordinates, or `None`
    /// when a base is missing or the reference is cyclic, so callers can leave
    /// the component untouched.
    pub fn component_paths(
        &self,
        layer: &Layer,
        shape: usize,
        master: usize,
    ) -> Option<Vec<RPath>> {
        let Some(Shape::Component { component }) = layer.shapes.get(shape) else {
            return None;
        };
        let transform = component.resolved_transform_in(self, layer, master)?;
        let mut paths = Vec::new();
        self.expand_base(
            &component.base,
            master,
            transform,
            &mut Vec::new(),
            &mut paths,
        )
        .then_some(paths)
    }

    /// Appends the outlines of `base`. Returns whether every nested reference
    /// could be resolved.
    fn expand_base<'a>(
        &'a self,
        base: &'a str,
        master: usize,
        transform: Affine,
        stack: &mut Vec<&'a str>,
        out: &mut Vec<RPath>,
    ) -> bool {
        if stack.len() >= MAX_DEPTH || stack.contains(&base) {
            return false;
        }
        let Some(layer) = self
            .rune_by_name(base)
            .and_then(|rune| rune.master_layer(master))
        else {
            return false;
        };
        stack.push(base);
        let mut complete = true;
        let mirrored = transform.a * transform.d - transform.b * transform.c < 0.0;
        for shape in &layer.shapes {
            match shape {
                Shape::Path { path } => {
                    let mut path = self.path_with_serifs(path, master).into_owned();
                    if !transform.is_identity() {
                        path.transform(transform);
                    }
                    if mirrored {
                        // Mirroring flips the winding. Without this a flipped
                        // component would cut holes into whatever it overlaps.
                        path.reverse_direction();
                    }
                    out.push(path);
                }
                Shape::Component { component } => {
                    match component.resolved_transform_in(self, layer, master) {
                        Some(inner) => {
                            complete &= self.expand_base(
                                &component.base,
                                master,
                                transform.mul(inner),
                                stack,
                                out,
                            );
                        }
                        None => complete = false,
                    }
                }
            }
        }
        stack.pop();
        complete
    }

    /// Whether `rune` is `other` or uses it through components.
    pub fn depends_on(&self, rune: &str, other: &str) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut open = vec![rune];
        while let Some(name) = open.pop() {
            if name == other {
                return true;
            }
            if !seen.insert(name) {
                continue;
            }
            let layers = self
                .rune_by_name(name)
                .into_iter()
                .flat_map(|rune| &rune.layers);
            for shape in layers.flat_map(|layer| &layer.shapes) {
                if let Shape::Component { component } = shape {
                    open.push(&component.base);
                }
            }
        }
        false
    }

    /// Exact bounds of everything a layer draws, components included.
    pub fn layer_bounds(&self, layer: &Layer, master: usize) -> Option<(P, P)> {
        self.placed_paths(layer, master)
            .iter()
            .filter_map(|placed| placed.path.bbox())
            .reduce(|(a, b), (min, max)| {
                (
                    P::new(a.x.min(min.x), a.y.min(min.y)),
                    P::new(b.x.max(max.x), b.y.max(max.y)),
                )
            })
    }

    /// Left and right sidebearing. They follow from the outline and the
    /// advance width; only layers without outlines fall back to stored values.
    pub fn sidebearings(&self, layer: &Layer, master: usize) -> (f64, f64) {
        match self.layer_bounds(layer, master) {
            Some((min, max)) => (min.x, layer.width - max.x),
            None => (layer.lsb, layer.width - layer.lsb),
        }
    }

    /// Moves a rune so the given layer gets `lsb`. The advance grows or shrinks
    /// by the same amount, which keeps the right sidebearing. Colour and mask
    /// layers of the same master move along, because they overlay the drawing.
    pub fn set_layer_lsb(&mut self, rune_id: u64, layer_id: u64, lsb: f64) -> bool {
        let Some(rune) = self.runes.iter().find(|rune| rune.id == rune_id) else {
            return false;
        };
        let Some(layer) = rune.layers.iter().find(|layer| layer.id == layer_id) else {
            return false;
        };
        let (kind, master) = (layer.kind, layer.master);
        let has_outline = self.layer_bounds(layer, master).is_some();
        let delta = lsb - self.sidebearings(layer, master).0;
        if delta.abs() < 1e-9 {
            return false;
        }
        let Some(rune) = self.runes.iter_mut().find(|rune| rune.id == rune_id) else {
            return false;
        };
        for layer in &mut rune.layers {
            let follows = kind == LayerKind::Master
                && layer.master == master
                && (layer.kind == LayerKind::Color || layer.mask);
            if layer.id != layer_id && !follows {
                continue;
            }
            if has_outline {
                layer.shift_x(delta);
                layer.width = (layer.width + delta).max(0.0);
            }
            if layer.id == layer_id {
                layer.lsb = lsb;
            }
        }
        true
    }

    /// Writes the derived sidebearing into the stored field, so files carry the
    /// value other readers expect to find there.
    pub fn sync_sidebearings(&mut self) {
        let mut updates = Vec::new();
        for (rune_index, rune) in self.runes.iter().enumerate() {
            for (layer_index, layer) in rune.layers.iter().enumerate() {
                let lsb = self.sidebearings(layer, layer.master).0;
                if (lsb - layer.lsb).abs() > 1e-9 {
                    updates.push((rune_index, layer_index, lsb));
                }
            }
        }
        for (rune, layer, lsb) in updates {
            self.runes[rune].layers[layer].lsb = lsb;
        }
    }
}

impl Layer {
    /// The solid fill of a colour layer. Other layers use the text colour.
    pub fn fill_rgb(&self) -> Option<[u8; 3]> {
        if self.kind != LayerKind::Color {
            return None;
        }
        let digits = self.color.as_deref()?.strip_prefix('#')?;
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
    }

    /// Moves the drawing horizontally, with everything that belongs to it.
    pub fn shift_x(&mut self, delta: f64) {
        for shape in &mut self.shapes {
            match shape {
                Shape::Path { path } => path.translated(delta, 0.0),
                Shape::Component { component } => component.transform.tx += delta,
            }
        }
        for anchor in &mut self.anchors {
            anchor.pos.x += delta;
        }
        for hint in &mut self.hints {
            if hint.axis == HintAxis::Vertical {
                hint.position += delta;
            }
        }
        if let Some(image) = &mut self.background {
            image.x += delta;
        }
    }
}

/// Whether a layer takes part in drawing and export. Backups and design space
/// layers are working copies; they only become visible when used as masks.
pub fn is_drawn(layer: &Layer, master: usize) -> bool {
    layer.master == master
        && layer.visible
        && (layer.mask || matches!(layer.kind, LayerKind::Master | LayerKind::Color))
}

/// Visible layers of one master in painting order, bottom to top.
pub fn layer_stack(rune: &Rune, master: usize) -> Vec<&Layer> {
    rune.layers
        .iter()
        .filter(|layer| is_drawn(layer, master))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Component;

    fn font_with(names: &[&str]) -> Font {
        let mut font = Font::new("Outline");
        for name in names {
            let id = font.take_id();
            font.add_rune(Rune::new(id, *name, None));
        }
        font
    }

    fn push(font: &mut Font, name: &str, shape: Shape) {
        font.runes
            .iter_mut()
            .find(|rune| rune.name == name)
            .unwrap()
            .layers[0]
            .shapes
            .push(shape);
    }

    fn stem(x: f64, width: f64) -> Shape {
        Shape::Path {
            path: RPath::rectangle(x, 0.0, width, 700.0),
        }
    }

    fn component(base: &str, transform: Affine) -> Shape {
        Shape::Component {
            component: Component {
                base: base.to_string(),
                transform,
                ..Component::default()
            },
        }
    }

    #[test]
    fn handles_do_not_enlarge_the_bounds() {
        let circle = RPath::ellipse(100.0, 100.0, 50.0, 50.0);
        let (min, max) = circle.bbox().unwrap();
        assert!((min.x - 50.0).abs() < 1e-9 && (max.y - 150.0).abs() < 1e-9);
        // A lone arch peaks at three quarters of its handle height.
        let mut arch = RPath::rectangle(0.0, 0.0, 100.0, 0.0);
        arch.nodes.truncate(2);
        arch.nodes[0].hout = P::new(0.0, 100.0);
        arch.nodes[1].hin = P::new(0.0, 100.0);
        let (_, max) = arch.bbox().unwrap();
        assert!((max.y - 75.0).abs() < 1e-6, "{max:?}");
    }

    #[test]
    fn sidebearings_come_from_the_outline_and_include_components() {
        let mut font = font_with(&["stem", "twin"]);
        push(&mut font, "stem", stem(40.0, 60.0));
        push(
            &mut font,
            "twin",
            component("stem", Affine::translate(100.0, 0.0)),
        );
        let twin = font.rune_by_name("twin").unwrap();
        assert_eq!(font.sidebearings(&twin.layers[0], 0), (140.0, 300.0));
        let (rune_id, layer_id) = (twin.id, twin.layers[0].id);
        assert!(font.set_layer_lsb(rune_id, layer_id, 50.0));
        let twin = font.rune_by_name("twin").unwrap();
        assert_eq!(font.sidebearings(&twin.layers[0], 0), (50.0, 300.0));
        assert_eq!(twin.layers[0].width, 410.0);
    }

    #[test]
    fn mirrored_components_keep_their_winding() {
        let mut font = font_with(&["stem", "flip"]);
        push(&mut font, "stem", stem(0.0, 60.0));
        push(
            &mut font,
            "flip",
            component("stem", Affine::scale(-1.0, 1.0)),
        );
        let area = |name: &str| {
            let rune = font.rune_by_name(name).unwrap();
            font.placed_paths(&rune.layers[0], 0)[0].path.signed_area()
        };
        assert!((area("stem") - area("flip")).abs() < 1e-6);
    }

    #[test]
    fn cyclic_components_end_instead_of_recursing() {
        let mut font = font_with(&["a", "b"]);
        for (name, base) in [("a", "b"), ("a", "b"), ("b", "a"), ("b", "a")] {
            push(&mut font, name, component(base, Affine::IDENTITY));
        }
        push(&mut font, "b", stem(0.0, 10.0));
        let layer = &font.rune_by_name("a").unwrap().layers[0];
        // What is drawn is the stem of b, reached through a component.
        let placed = font.placed_paths(layer, 0);
        assert!(!placed.is_empty());
        let stem_path = stem(0.0, 10.0);
        assert!(
            placed.iter().all(|p| p.from_component
                && Shape::Path {
                    path: p.path.clone()
                } == stem_path),
            "only copies of the stem come out"
        );
        assert!(font.component_paths(layer, 0, 0).is_none());
    }

    #[test]
    fn backup_layers_are_not_part_of_the_drawing() {
        let mut font = font_with(&["a"]);
        let mut backup = Layer::new_master(900, "Backup", 0, 500.0);
        backup.kind = LayerKind::Backup;
        font.runes[0].layers.push(backup);
        assert_eq!(layer_stack(&font.runes[0], 0).len(), 1);
        font.runes[0].layers[1].mask = true;
        assert_eq!(layer_stack(&font.runes[0], 0).len(), 2);
    }
}
