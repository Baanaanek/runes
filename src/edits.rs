//! Edits the inspector offers for the selection of the Edit View.

use std::collections::BTreeSet;

use crate::check::turned_contours;
use crate::document::{Document, SelectionSnapshot, StepName};
use crate::drawing::{around, bounds, round_node, Selection};
use crate::filters::{expand_stroke, offset_path, round_corners, simplify, Cap};
use crate::model::{Affine, Component, Font, Layer, LayerKind, RPath, Shape, P};

/// Edge or middle that selected objects share after aligning them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

impl Align {
    pub const ALL: [Align; 6] = [
        Align::Left,
        Align::Center,
        Align::Right,
        Align::Top,
        Align::Middle,
        Align::Bottom,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    /// Moves the outline outwards, or inwards with a negative distance.
    Offset(f64),
    RoundCorners(f64),
    Simplify(f64),
    Stroke(f64, Cap),
}

impl Filter {
    /// Called like the filter's row in the inspector.
    pub fn step_name(self) -> StepName {
        match self {
            Filter::Offset(_) => StepName::filter("Offset"),
            Filter::RoundCorners(_) => StepName::filter("Round corners"),
            Filter::Simplify(_) => StepName::filter("Simplify"),
            Filter::Stroke(..) => StepName::filter("Stroke"),
        }
    }
}

/// Position, size and turn of a component as people think of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    /// Scale in percent.
    pub width: f64,
    pub height: f64,
    /// Degrees, counter-clockwise.
    pub rotation: f64,
    skew: f64,
}

impl Placement {
    pub fn of(transform: Affine) -> Self {
        let width = transform.a.hypot(transform.b);
        let determinant = transform.a * transform.d - transform.b * transform.c;
        let (height, skew) = if width > 1e-9 {
            let skew = (transform.a * transform.c + transform.b * transform.d) / width;
            (determinant / width, skew)
        } else {
            (transform.c.hypot(transform.d), 0.0)
        };
        Self {
            x: transform.tx,
            y: transform.ty,
            width: width * 100.0,
            height: height * 100.0,
            rotation: transform.b.atan2(transform.a).to_degrees(),
            skew,
        }
    }

    pub fn transform(self) -> Affine {
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let (width, height) = (self.width / 100.0, self.height / 100.0);
        Affine {
            a: width * cos,
            b: width * sin,
            c: self.skew * cos - height * sin,
            d: self.skew * sin + height * cos,
            tx: self.x,
            ty: self.y,
        }
    }
}

/// Box around the selected nodes and components of a layer.
pub fn selection_box(
    font: &Font,
    layer: &Layer,
    master: usize,
    selection: &Selection,
) -> Option<(P, P)> {
    let nodes = layer.selected_node_bounds(selection);
    let components = selection
        .iter()
        .filter_map(|(shape, _)| font.component_paths(layer, *shape, master))
        .flatten()
        .filter_map(|path| path.bbox());
    bounds(nodes.into_iter().chain(components).flat_map(|(min, max)| [min, max]))
}

fn shapes_of(selection: &Selection) -> BTreeSet<usize> {
    selection.iter().map(|(shape, _)| *shape).collect()
}

impl Document {
    /// The selection, or everything when nothing is selected.
    pub fn effective_selection(
        &self,
        rune_id: u64,
        layer_id: u64,
        selection: &Selection,
    ) -> Vec<(usize, usize)> {
        match self.layer(rune_id, layer_id) {
            Some(layer) if selection.is_empty() => layer.full_selection(),
            Some(layer) => layer.valid_selection(selection),
            None => Vec::new(),
        }
    }

    /// Transforms the selection around the middle of its box. Fields that are
    /// typed into pass a `key`, so a running edit stays one undo step.
    pub fn transform_selected(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &Selection,
        key: Option<&str>,
        transform: impl Fn((P, P)) -> Affine,
    ) -> bool {
        // Without a selection the whole drawing moves, and its anchors with it.
        let everything = selection.is_empty();
        let selection = self.effective_selection(rune_id, layer_id, selection);
        let key = key.map(|key| format!("{key}-{rune_id}-{layer_id}"));
        // Typing "200" passes through "2" and "20". Every keystroke starts from
        // the drawing the edit began with, so nothing is rounded away.
        let start = key
            .as_deref()
            .and_then(|key| self.running_edit(key))
            .and_then(|font| font.runes.iter().find(|rune| rune.id == rune_id))
            .and_then(|rune| rune.layers.iter().find(|layer| layer.id == layer_id))
            .or_else(|| self.layer(rune_id, layer_id))
            .cloned();
        let Some(mut layer) = start else {
            return false;
        };
        let Some(area) = selection_box(&self.font, &layer, layer.master, &selection) else {
            return false;
        };
        let transform = transform(area);
        let values = [transform.a, transform.b, transform.c, transform.d, transform.tx, transform.ty];
        if !values.iter().all(|value| value.is_finite()) {
            return false;
        }
        layer.transform_selection(&selection, transform);
        if everything {
            layer.transform_anchors(transform);
        }
        let Some(key) = key else {
            return self.edit_layer(rune_id, layer_id, |target| *target = layer);
        };
        if self.is_locked(rune_id, layer_id) || self.layer(rune_id, layer_id) == Some(&layer) {
            return false;
        }
        self.snapshot_coalesced(key);
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = layer;
        }
        self.refresh_dirty();
        true
    }

    /// Lines up the selected contours and components. Within a single contour
    /// the nodes themselves are lined up.
    pub fn align_selected(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &Selection,
        align: Align,
    ) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let selection = layer.valid_selection(selection);
        let shapes = shapes_of(&selection);
        let groups: Vec<Vec<(usize, usize)>> = if shapes.len() > 1 {
            let of = |shape| selection.iter().copied().filter(|key| key.0 == shape).collect();
            shapes.into_iter().map(of).collect()
        } else {
            selection.iter().map(|key| vec![*key]).collect()
        };
        let area = |keys: &Selection| selection_box(&self.font, layer, layer.master, keys);
        let Some((min, max)) = area(&selection) else {
            return false;
        };
        let moves: Vec<(Vec<(usize, usize)>, Affine)> = groups
            .into_iter()
            .filter_map(|keys| {
                let (low, high) = area(&keys)?;
                let (x, y) = match align {
                    Align::Left => (min.x - low.x, 0.0),
                    Align::Center => ((min.x + max.x - low.x - high.x) * 0.5, 0.0),
                    Align::Right => (max.x - high.x, 0.0),
                    Align::Top => (0.0, max.y - high.y),
                    Align::Middle => (0.0, (min.y + max.y - low.y - high.y) * 0.5),
                    Align::Bottom => (0.0, min.y - low.y),
                };
                Some((keys, Affine::translate(x.round(), y.round())))
            })
            .collect();
        self.edit_layer_as(StepName::new("Align"), rune_id, layer_id, |layer| {
            for (keys, shift) in moves {
                layer.transform_selection(&keys, shift);
            }
        })
    }

    /// Runs a filter on the selected contours, or on all of them, and returns
    /// the selection of the result. `None` means that nothing changed.
    pub fn apply_filter(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &Selection,
        filter: Filter,
    ) -> Option<Vec<(usize, usize)>> {
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.to_vec(),
        };
        let chosen = shapes_of(&self.effective_selection(rune_id, layer_id, selection));
        // Outwards depends on the direction a contour should have, not on the
        // one it was drawn in.
        let turned: BTreeSet<usize> = match self.layer(rune_id, layer_id) {
            Some(layer) => turned_contours(&self.font, layer).into_iter().collect(),
            None => return None,
        };
        let mut result = Vec::new();
        let changed = self.edit_layer_with(rune_id, layer_id, Some(before), filter.step_name(), |layer| {
            let mut shapes = Vec::with_capacity(layer.shapes.len());
            for (index, shape) in std::mem::take(&mut layer.shapes).into_iter().enumerate() {
                let Shape::Path { path } = shape else {
                    shapes.push(shape);
                    continue;
                };
                if !chosen.contains(&index) {
                    shapes.push(Shape::Path { path });
                    continue;
                }
                let nodes: Vec<usize> = selection
                    .iter()
                    .filter(|key| key.0 == index)
                    .map(|key| key.1)
                    .collect();
                let filter = match filter {
                    Filter::Offset(distance) if turned.contains(&index) => Filter::Offset(-distance),
                    filter => filter,
                };
                for mut outline in filtered(&path, &nodes, filter) {
                    // What the filter leaves alone keeps its exact coordinates.
                    if outline != path {
                        for node in &mut outline.nodes {
                            round_node(node, 1.0);
                        }
                    }
                    result.extend((0..outline.nodes.len()).map(|node| (shapes.len(), node)));
                    shapes.push(Shape::Path { path: outline });
                }
            }
            layer.shapes = shapes;
        });
        changed.then_some(result)
    }

    /// Adds a component at the position of its base and returns its shape
    /// index. A rune cannot contain itself, not even through other runes.
    pub fn add_component(&mut self, rune_id: u64, layer_id: u64, base: &str) -> Option<usize> {
        let name = self.rune(rune_id)?.name.clone();
        self.font.rune_by_name(base)?;
        if self.font.depends_on(base, &name) {
            return None;
        }
        let index = self.layer(rune_id, layer_id)?.shapes.len();
        self.edit_layer_as(StepName::new("Add Component"), rune_id, layer_id, |layer| {
            layer.shapes.push(Shape::Component {
                component: Component::new(base),
            });
        })
        .then_some(index)
    }

    /// Places a component; typing into a field is one undo step.
    pub fn place_component(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shape: usize,
        placement: Placement,
    ) -> bool {
        let transform = placement.transform();
        let known = match self.layer(rune_id, layer_id).and_then(|layer| layer.shapes.get(shape)) {
            Some(Shape::Component { component }) => component.transform != transform,
            _ => false,
        };
        let finite = [transform.a, transform.b, transform.c, transform.d, transform.tx, transform.ty]
            .iter()
            .all(|value| value.is_finite());
        // A component without any size could never be selected again.
        let visible = placement.width.abs() >= 0.1 && placement.height.abs() >= 0.1;
        if !known || !finite || !visible || self.is_locked(rune_id, layer_id) {
            return false;
        }
        self.snapshot_coalesced(format!("component-{rune_id}-{layer_id}-{shape}"));
        if let Some(Shape::Component { component }) = self
            .layer_mut(rune_id, layer_id)
            .and_then(|layer| layer.shapes.get_mut(shape))
        {
            component.transform = transform;
        }
        self.refresh_dirty();
        true
    }

    /// Adds a layer that sets the drawing at a place between the masters.
    pub fn add_intermediate_layer(&mut self, rune_id: u64) -> Option<u64> {
        let space = self.font.design_space().ok()?;
        let rune = self.rune(rune_id)?;
        let used: Vec<Vec<f64>> = self
            .font
            .rune_sources(&space, rune)
            .ok()?
            .into_iter()
            .map(|(location, _)| location)
            .collect();
        let mut location = space.default_location();
        let axis = space.axes.first()?;
        // The middle of the widest gap on the first axis is the likeliest wish.
        let mut stops: Vec<f64> = used.iter().map(|location| location[0]).collect();
        stops.extend([axis.min, axis.max]);
        stops.sort_by(f64::total_cmp);
        let gap = stops
            .windows(2)
            .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
        location[0] = ((gap[0] + gap[1]) * 0.5).round();
        let drawing = self.font.layer_at(&space, rune, &location).ok();
        let source = rune.master_layer(self.active_master)?.clone();
        let mut layer = drawing.unwrap_or(source);
        layer.kind = LayerKind::Intermediate;
        layer.master = space.default_master;
        layer.associated_master = Some(space.default_master);
        layer.condition = format!(
            "{{{}}}",
            location.iter().map(|value| format!("{value}")).collect::<Vec<_>>().join(", ")
        );
        layer.name = layer.condition.clone();
        self.snapshot_as(StepName::new("Add Intermediate Layer"));
        let id = self.font.take_id();
        layer.id = id;
        self.rune_mut(rune_id)?.layers.push(layer);
        self.refresh_dirty();
        Some(id)
    }

    /// Adds a layer per master that replaces the drawing in a part of the
    /// design space, and returns the one of the active master.
    pub fn add_alternate_layers(&mut self, rune_id: u64) -> Option<u64> {
        let space = self.font.design_space().ok()?;
        let axis = space.axes.first()?;
        let start = ((axis.default + axis.max) * 0.5).round();
        let condition = format!("[{}>={start}]", axis.tag_text());
        let rune = self.rune(rune_id)?;
        if rune.layers.iter().any(|layer| layer.condition == condition) {
            return None;
        }
        let sources: Vec<Layer> = (0..self.font.masters.len())
            .filter_map(|master| rune.master_layer(master).cloned())
            .collect();
        self.snapshot_as(StepName::new("Add Alternate Layers"));
        let mut active = None;
        for mut layer in sources {
            let id = self.font.take_id();
            if layer.master == self.active_master {
                active = Some(id);
            }
            layer.id = id;
            layer.kind = LayerKind::Alternate;
            layer.associated_master = Some(layer.master);
            layer.name = format!("{} {condition}", layer.name);
            layer.condition = condition.clone();
            self.rune_mut(rune_id)?.layers.push(layer);
        }
        self.refresh_dirty();
        active
    }

    /// Changes where an intermediate or alternate layer applies. The alternate
    /// layers of the other masters belong together and follow.
    pub fn set_layer_condition(&mut self, rune_id: u64, layer_id: u64, text: &str) -> bool {
        let text = text.trim();
        let Some(space) = self.font.design_space().ok() else {
            return false;
        };
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let (kind, old) = (layer.kind, layer.condition.clone());
        let body = text.trim_matches(['{', '}', '[', ']']).trim();
        let condition = match kind {
            LayerKind::Intermediate => format!("{{{body}}}"),
            // `]600]` means "below 600" and keeps its first bracket.
            LayerKind::Alternate if text.starts_with(']') => format!("]{body}]"),
            LayerKind::Alternate => format!("[{body}]"),
            _ => return false,
        };
        let valid = match kind {
            LayerKind::Intermediate => {
                crate::designspace::parse_position(&condition, &space).is_some()
            }
            _ => crate::designspace::parse_range(&condition, &space).is_some(),
        };
        if !valid {
            return false;
        }
        self.edit_rune_as(StepName::new("Layer Condition"), rune_id, |rune| {
            for layer in &mut rune.layers {
                let together = kind == LayerKind::Alternate
                    && layer.kind == kind
                    && layer.condition.trim() == old.trim();
                if layer.id == layer_id || together {
                    layer.name = layer.name.replace(old.trim(), &condition);
                    layer.condition = condition.clone();
                }
            }
        });
        true
    }

    pub fn rename_layer(&mut self, rune_id: u64, layer_id: u64, name: &str) -> bool {
        let name = name.trim().to_string();
        !name.is_empty() && self.edit_layer_as(StepName::new("Rename Layer"), rune_id, layer_id, |layer| layer.name = name)
    }
}

fn filtered(path: &RPath, nodes: &[usize], filter: Filter) -> Vec<RPath> {
    match filter {
        Filter::Offset(distance) => {
            // Counters run the other way round, so they shrink by themselves.
            vec![offset_path(path, distance)]
        }
        Filter::RoundCorners(radius) => vec![round_corners(path, radius, nodes)],
        Filter::Simplify(tolerance) => vec![simplify(path, tolerance)],
        Filter::Stroke(width, cap) => {
            let outlines = expand_stroke(path, width, cap);
            if outlines.is_empty() {
                vec![path.clone()]
            } else {
                outlines
            }
        }
    }
}

/// `transform` around the middle of a box.
pub fn around_middle((min, max): (P, P), transform: Affine) -> Affine {
    around(min.lerp(max, 0.5), transform)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;
    use crate::filters::slant;

    fn open(name: &str) -> (Document, u64, u64) {
        let doc = Document::new(build_demo_font());
        let rune = doc.font.rune_by_name(name).unwrap();
        let ids = (rune.id, rune.master_layer(0).unwrap().id);
        (doc, ids.0, ids.1)
    }

    fn area(doc: &Document, rune: u64, layer: u64) -> (P, P) {
        let layer = doc.layer(rune, layer).unwrap();
        doc.font.layer_bounds(layer, layer.master).unwrap()
    }

    #[test]
    fn placements_describe_every_transform() {
        for transform in [
            Affine::IDENTITY,
            Affine::translate(40.0, -20.0).mul(crate::drawing::rotation(0.7)),
            Affine::scale(-1.0, 0.5),
            slant(12.0).mul(Affine::scale(2.0, 3.0)),
        ] {
            let back = Placement::of(transform).transform();
            for (a, b) in [
                (back.a, transform.a),
                (back.b, transform.b),
                (back.c, transform.c),
                (back.d, transform.d),
                (back.tx, transform.tx),
            ] {
                assert!((a - b).abs() < 1e-9, "{back:?} {transform:?}");
            }
        }
        let mut placement = Placement::of(Affine::IDENTITY);
        placement.rotation = 90.0;
        placement.x = 10.0;
        assert!(placement.transform().apply(P::new(5.0, 0.0)).dist(P::new(10.0, 5.0)) < 1e-9);
    }

    #[test]
    fn selections_turn_and_align_as_one_step() {
        let (mut doc, rune, layer) = open("o");
        let before = area(&doc, rune, layer);
        let quarter = crate::drawing::rotation(std::f64::consts::FRAC_PI_2);
        assert!(doc.transform_selected(rune, layer, &[], None, |area| around_middle(area, quarter)));
        let after = area(&doc, rune, layer);
        assert!((after.1.x - after.0.x - (before.1.y - before.0.y)).abs() < 1e-6);
        assert!(doc.undo() && !doc.can_undo());

        // Every keystroke counts from the start, and the step can be undone.
        for width in [3.0, 30.0, 300.0] {
            assert!(doc.transform_selected(rune, layer, &[], Some("width"), |(min, max)| {
                around(min, Affine::scale(width / (max.x - min.x), 1.0))
            }));
        }
        let typed = area(&doc, rune, layer);
        assert!((typed.1.x - typed.0.x - 300.0).abs() < 1e-9 && (typed.0.x - before.0.x).abs() < 1e-9);
        doc.end_coalescing();
        assert!(doc.undo() && !doc.can_undo());

        // Mirroring keeps the direction of every contour.
        let areas = |doc: &Document| -> Vec<f64> {
            let paths = doc.layer(rune, layer).unwrap().shapes.iter();
            paths
                .map(|shape| match shape {
                    Shape::Path { path } => path.signed_area(),
                    _ => 0.0,
                })
                .collect()
        };
        let drawn = areas(&doc);
        let counter = [(1, 0), (1, 1), (1, 2), (1, 3)];
        doc.transform_selected(rune, layer, &counter, None, |area| {
            around_middle(area, Affine::scale(-1.0, 1.0))
        });
        assert!(areas(&doc).iter().zip(&drawn).all(|(a, b)| (a - b).abs() < 1e-6));

        // The ring and its counter share the left edge afterwards.
        let all = doc.layer(rune, layer).unwrap().full_selection();
        assert!(doc.align_selected(rune, layer, &all, Align::Left));
        let edges: Vec<f64> = doc.layer(rune, layer).unwrap().shapes.iter()
            .map(|shape| shape.bbox().unwrap().0.x)
            .collect();
        assert!(edges.iter().all(|edge| (edge - edges[0]).abs() < 1e-9), "{edges:?}");
        // Single nodes of one contour line up with each other.
        assert!(doc.align_selected(rune, layer, &[(0, 0), (0, 2)], Align::Bottom));
        let Shape::Path { path } = &doc.layer(rune, layer).unwrap().shapes[0] else { panic!() };
        assert_eq!(path.nodes[0].pos.y, path.nodes[2].pos.y);
    }

    #[test]
    fn a_filter_thickens_a_ring_on_both_sides() {
        let (mut doc, rune, layer) = open("o");
        let outer = area(&doc, rune, layer);
        let selected = doc.apply_filter(rune, layer, &[], Filter::Offset(10.0)).unwrap();
        assert_eq!(selected.len(), 8);
        let after = area(&doc, rune, layer);
        assert!((after.0.x - outer.0.x + 10.0).abs() <= 1.0, "{after:?} {outer:?}");
        let hole = |doc: &Document| doc.layer(rune, layer).unwrap().shapes[1].bbox().unwrap();
        let shrunken = hole(&doc);
        doc.undo();
        assert!((shrunken.0.x - hole(&doc).0.x - 10.0).abs() <= 1.0, "the counter shrinks");
        assert_eq!(doc.apply_filter(rune, layer, &[], Filter::Simplify(0.0)), None);
    }

    #[test]
    fn components_are_added_without_cycles_and_placed() {
        let (mut doc, rune, layer) = open("A");
        let shape = doc.add_component(rune, layer, "o").unwrap();
        let o = doc.font.rune_by_name("o").unwrap();
        let (o, o_layer) = (o.id, o.master_layer(0).unwrap().id);
        assert_eq!(doc.add_component(o, o_layer, "A"), None, "A already contains o");
        assert_eq!(doc.add_component(o, o_layer, "o"), None);
        assert_eq!(doc.add_component(rune, layer, "missing"), None);
        let mut placement = Placement::of(Affine::IDENTITY);
        placement.width = 50.0;
        assert!(doc.place_component(rune, layer, shape, placement));
        placement.x = 30.0;
        assert!(doc.place_component(rune, layer, shape, placement));
        placement.width = 0.0;
        assert!(!doc.place_component(rune, layer, shape, placement));
        doc.undo();
        let Shape::Component { component } = &doc.layer(rune, layer).unwrap().shapes[shape] else {
            panic!()
        };
        assert_eq!(component.transform, Affine::IDENTITY, "typing is one step");
    }

    fn two_masters() -> (Document, u64) {
        let mut font = build_demo_font();
        font.axes.weight = true;
        font.masters[0].weight = 400.0;
        let bold = font.duplicate_master(0).unwrap();
        font.masters[bold].weight = 800.0;
        let rune = font.rune_by_name("o").unwrap().id;
        (Document::new(font), rune)
    }

    #[test]
    fn design_space_layers_start_with_a_valid_condition() {
        let (mut doc, rune) = two_masters();
        let between = doc.add_intermediate_layer(rune).unwrap();
        assert_eq!(doc.layer(rune, between).unwrap().condition, "{600}");
        assert!(doc.set_layer_condition(rune, between, "500"));
        assert_eq!(doc.layer(rune, between).unwrap().condition, "{500}");
        assert!(!doc.set_layer_condition(rune, between, "bold"));

        let alternate = doc.add_alternate_layers(rune).unwrap();
        let layers = |doc: &Document, condition: &str| {
            let rune = doc.rune(rune).unwrap();
            rune.layers.iter().filter(|layer| layer.condition == condition).count()
        };
        assert_eq!(layers(&doc, "[wght>=600]"), 2, "one for each master");
        assert_eq!(doc.add_alternate_layers(rune), None, "the range is taken");
        assert!(doc.set_layer_condition(rune, alternate, "wght>=700"));
        assert_eq!(layers(&doc, "[wght>=700]"), 2);
        assert!(doc.font.compatibility_issues().is_empty());
        assert!(crate::opentype::build_variable_ttf(&doc.font).is_ok());

        let mut single = Document::new(build_demo_font());
        let rune = single.font.runes[0].id;
        assert_eq!(single.add_intermediate_layer(rune), None, "nothing to interpolate");
    }
}
