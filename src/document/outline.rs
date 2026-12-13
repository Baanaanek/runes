//! Commands on the outline: drawing shapes, path direction, components,
//! extremes, curve fitting, boolean operations and deleting nodes.

use std::borrow::Cow;

use super::*;

impl Document {
    /// Reverses the travel direction of every selected contour. Node positions
    /// and curve geometry stay in place; closed contours keep their start node
    /// and open contours swap endpoints. Returns the number of reversed
    /// contours together with a selection that refers to the same nodes.
    /// A no-op creates no history entry.
    pub fn reverse_path_directions(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &[(usize, usize)],
        before: SelectionSnapshot,
    ) -> Option<(usize, Vec<(usize, usize)>)> {
        if selection.is_empty() {
            return None;
        }
        let mut layer = self.layer(rune_id, layer_id)?.clone();
        let mut shapes: Vec<usize> = selection.iter().map(|(shape, _)| *shape).collect();
        shapes.sort_unstable();
        shapes.dedup();
        let mut reversed = 0;
        for index in shapes {
            if let Some(Shape::Path { path }) = layer.shapes.get_mut(index) {
                if path.can_reverse_direction() {
                    path.reverse_direction();
                    reversed += 1;
                }
            }
        }
        if reversed == 0 {
            return None;
        }
        let mut new_selection = Vec::with_capacity(selection.len());
        for (shape, node) in selection {
            let mapped = match layer.shapes.get(*shape) {
                Some(Shape::Path { path }) if path.can_reverse_direction() => path
                    .direction_reversed_index(*node)
                    .map(|index| (*shape, index)),
                Some(Shape::Path { .. }) => Some((*shape, *node)),
                _ => None,
            };
            if let Some(mapped) = mapped {
                new_selection.push(mapped);
            }
        }
        self.snapshot_with_selection(before, StepName::new("Reverse Direction"));
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = layer;
        }
        self.refresh_dirty();
        Some((reversed, new_selection))
    }

    /// Makes all outer contours run counter-clockwise and counters clockwise,
    /// the PostScript convention the layers are drawn in. Open paths have no
    /// inside and keep their direction. Start nodes stay where they are.
    pub fn correct_path_direction(&mut self, rune_id: u64, layer_id: u64) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let reverse = crate::check::turned_contours(&self.font, layer);
        self.edit_layer_as(
            StepName::new("Correct Path Direction"),
            rune_id,
            layer_id,
            |layer| {
                for index in reverse {
                    if let Some(Shape::Path { path }) = layer.shapes.get_mut(index) {
                        path.reverse_direction();
                    }
                }
            },
        )
    }

    /// Joins coincident on-curve points without changing the visible curve and
    /// removes contours that collapsed to a single point.
    pub fn tidy_paths(&mut self, rune_id: u64, layer_id: u64) -> bool {
        let tolerance = self.font.units_per_em * 0.002;
        self.edit_layer_as(StepName::new("Tidy up Paths"), rune_id, layer_id, |layer| {
            for shape in &mut layer.shapes {
                if let Shape::Path { path } = shape {
                    path.merge_coincident_nodes(tolerance);
                }
            }
            layer
                .shapes
                .retain(|shape| !matches!(shape, Shape::Path { path } if path.nodes.len() < 2));
        })
    }

    /// Moves the selected paths of the active master layer into a new,
    /// non-exporting base rune and replaces them with one component at the
    /// position of the first selected path. Only the active master layer is
    /// touched. Returns the base rune's name and the number of moved paths.
    pub fn create_component_from_selection(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &[(usize, usize)],
    ) -> Option<(String, usize)> {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return None;
        };
        let mut selected: Vec<usize> = selection.iter().map(|(shape, _)| *shape).collect();
        selected.sort_unstable();
        selected.dedup();
        let paths: Vec<RPath> = selected
            .iter()
            .filter_map(|index| match layer.shapes.get(*index) {
                Some(Shape::Path { path }) => Some(path.clone()),
                _ => None,
            })
            .collect();
        if paths.is_empty() {
            return None;
        }

        let parent = self.rune(rune_id)?;
        let base_name = self.font.unique_name(&format!("{}.part", parent.name));
        let script = parent.script.clone();
        let master_name = self.font.master_at(self.active_master).name.clone();
        let width = layer.width;
        let lsb = layer.lsb;

        let mut shapes = Vec::with_capacity(layer.shapes.len());
        let mut inserted = false;
        for (index, shape) in layer.shapes.iter().enumerate() {
            if selected.contains(&index) && matches!(shape, Shape::Path { .. }) {
                if !inserted {
                    shapes.push(Shape::Component {
                        component: Component {
                            base: base_name.clone(),
                            transform: crate::model::Affine::IDENTITY,
                            ..Component::default()
                        },
                    });
                    inserted = true;
                }
                continue;
            }
            shapes.push(shape.clone());
        }

        let moved = paths.len();
        self.snapshot_as(StepName::new("Create Component"));
        let base_id = self.font.take_id();
        let base_layer_id = self.font.take_id();
        let mut base = Rune::new(base_id, base_name.clone(), None);
        base.export = false;
        base.script = script;
        let mut base_layer =
            Layer::new_master(base_layer_id, &master_name, self.active_master, width);
        base_layer.lsb = lsb;
        base_layer.shapes = paths.into_iter().map(|path| Shape::Path { path }).collect();
        base.layers.push(base_layer);
        self.font.runes.push(base);
        // The other masters need a layer too, or the part would break the
        // compatibility of the whole design space.
        self.font.repair_layers();
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            target.shapes = shapes;
        }
        self.refresh_dirty();
        Some((base_name, moved))
    }

    /// Switches automatic alignment of one component on or off as one undo
    /// step. Switched on, it moves onto the anchors right away.
    pub fn set_component_automatic(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shape_index: usize,
        automatic: bool,
    ) -> bool {
        self.edit_layer_as(
            StepName::new("Automatic Alignment"),
            rune_id,
            layer_id,
            |layer| {
                if let Some(Shape::Component { component }) = layer.shapes.get_mut(shape_index) {
                    component.automatic = automatic;
                }
            },
        )
    }

    /// Stores smart/cap/corner semantics on one component of a layer. The
    /// anchor names refer to anchors on the base and parent layers. Returns
    /// whether anything changed; an unchanged call creates no undo step.
    pub fn set_component_semantics(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shape_index: usize,
        semantic: crate::model::ComponentSemantic,
        anchor: &str,
        parent_anchor: &str,
    ) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let Some(Shape::Component { component }) = layer.shapes.get(shape_index) else {
            return false;
        };
        let anchor = anchor.trim();
        let parent_anchor = parent_anchor.trim();
        if component.semantic == semantic
            && component.anchor == anchor
            && component.parent_anchor == parent_anchor
        {
            return false;
        }
        self.snapshot_as(StepName::new("Component Settings"));
        if let Some(Shape::Component { component }) = self
            .layer_mut(rune_id, layer_id)
            .and_then(|layer| layer.shapes.get_mut(shape_index))
        {
            component.semantic = semantic;
            component.anchor = anchor.to_string();
            component.parent_anchor = parent_anchor.to_string();
        }
        self.refresh_dirty();
        true
    }

    /// Expands every component of a layer into the paths of its base rune,
    /// applying the component transform (and nested transforms), and works
    /// the serifs on its nodes into the contours. Components with a missing
    /// base or a reference cycle are left untouched. Returns the number of
    /// decomposed components and contours.
    pub fn decompose_components(&mut self, rune_id: u64, layer_id: u64) -> usize {
        self.decompose_selected(rune_id, layer_id, None)
    }

    /// Like [`Document::decompose_components`], limited to the given shapes.
    pub fn decompose_selected(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        only: Option<&[usize]>,
    ) -> usize {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return 0;
        };
        let mut shapes = Vec::with_capacity(layer.shapes.len());
        let mut decomposed = 0;
        for (index, shape) in layer.shapes.iter().enumerate() {
            let wanted = only.is_none_or(|only| only.contains(&index));
            let paths = match shape {
                _ if !wanted => None,
                Shape::Component { .. } => self.font.component_paths(layer, index, layer.master),
                Shape::Path { path } => match self.font.path_with_serifs(path, layer.master) {
                    Cow::Owned(path) => Some(vec![path]),
                    Cow::Borrowed(_) => None,
                },
            };
            match paths {
                Some(paths) => {
                    decomposed += 1;
                    shapes.extend(paths.into_iter().map(|path| Shape::Path { path }));
                }
                None => shapes.push(shape.clone()),
            }
        }
        if decomposed == 0
            || !self.edit_layer_as(
                StepName::new("Decompose Components"),
                rune_id,
                layer_id,
                |layer| layer.shapes = shapes,
            )
        {
            return 0;
        }
        decomposed
    }

    /// Makes `node` the start point of a closed contour. Returns whether the
    /// contour order actually changed.
    pub fn make_node_first(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shape_index: usize,
        node_index: usize,
    ) -> bool {
        let Some(mut layer) = self.layer(rune_id, layer_id).cloned() else {
            return false;
        };
        let changed = if let Some(Shape::Path { path }) = layer.shapes.get_mut(shape_index) {
            path.make_first(node_index)
        } else {
            false
        };
        if changed {
            self.snapshot_as(StepName::new("Make Node First"));
            if let Some(target) = self.layer_mut(rune_id, layer_id) {
                *target = layer;
            }
            self.refresh_dirty();
        }
        changed
    }

    /// Inserts extreme points into the selected paths, or into every path when
    /// nothing is selected. The curve shape is preserved exactly. Regular Add
    /// Extremes skips very short segments; `force` also splits those.
    pub fn add_extremes(&mut self, rune_id: u64, layer_id: u64, selection: &[usize], force: bool) {
        let min_segment = if force {
            0.0
        } else {
            self.font.units_per_em * 0.002
        };
        let Some(mut layer) = self.layer(rune_id, layer_id).cloned() else {
            return;
        };
        let mut changed = false;
        for (index, shape) in layer.shapes.iter_mut().enumerate() {
            if let Shape::Path { path } = shape {
                if selection.is_empty() || selection.contains(&index) {
                    changed |= path.add_extremes(min_segment) > 0;
                }
            }
        }
        if changed {
            self.snapshot_as(StepName::new("Add Extremes"));
            if let Some(target) = self.layer_mut(rune_id, layer_id) {
                *target = layer;
            }
            self.refresh_dirty();
        }
    }

    /// Fits smooth Bézier handles onto the selected segments of the active
    /// layer. Only segments with both end nodes selected are touched; node
    /// positions and the open/closed state stay as they are. Returns the
    /// number of segments whose shape changed. A no-op creates no history.
    pub fn fit_curve(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &[(usize, usize)],
        before: SelectionSnapshot,
    ) -> usize {
        if selection.is_empty() {
            return 0;
        }
        let Some(mut layer) = self.layer(rune_id, layer_id).cloned() else {
            return 0;
        };
        let mut by_shape: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (shape, node) in selection {
            by_shape.entry(*shape).or_default().push(*node);
        }
        let mut changed = 0;
        for (index, nodes) in by_shape {
            if let Some(Shape::Path { path }) = layer.shapes.get_mut(index) {
                changed += path.fit_curve_segments(&nodes);
            }
        }
        if changed == 0 {
            return 0;
        }
        self.snapshot_with_selection(before, StepName::new("Fit Curve"));
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = layer;
        }
        self.refresh_dirty();
        changed
    }

    /// Closes every open path that encloses an area. When the end already lies
    /// on the start, both nodes become one.
    pub fn close_open_paths(&mut self, rune_id: u64, layer_id: u64) -> bool {
        let tolerance = self.font.units_per_em * 0.002;
        self.edit_layer_as(
            StepName::new("Close Open Paths"),
            rune_id,
            layer_id,
            |layer| {
                for shape in &mut layer.shapes {
                    if let Shape::Path { path } = shape {
                        if !path.closed && path.nodes.len() > 2 {
                            path.closed = true;
                            path.merge_closing_node(tolerance);
                        }
                    }
                }
            },
        )
    }

    /// Moves the selection by a delta in font units.
    pub fn move_selection(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shapes: &[(usize, usize)],
        dx: f64,
        dy: f64,
    ) {
        if shapes.is_empty() || (dx == 0.0 && dy == 0.0) {
            return;
        }
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for (shape_index, node_index) in shapes {
                if let Some(Shape::Path { path }) = layer.shapes.get_mut(*shape_index) {
                    if let Some(node) = path.nodes.get_mut(*node_index) {
                        node.pos = P::new(node.pos.x + dx, node.pos.y + dy);
                    }
                }
            }
        }
        self.dirty = true;
    }

    /// Adds a straight-line rectangle as a new path.
    pub fn add_rectangle(&mut self, rune_id: u64, layer_id: u64, x: f64, y: f64, w: f64, h: f64) {
        self.add_path(rune_id, layer_id, RPath::rectangle(x, y, w, h));
    }

    /// Adds one path as an undo step and returns its shape index.
    pub fn add_path(&mut self, rune_id: u64, layer_id: u64, path: RPath) -> Option<usize> {
        let index = self.layer(rune_id, layer_id)?.shapes.len();
        self.edit_layer_as(StepName::new("Add Path"), rune_id, layer_id, |layer| {
            layer.shapes.push(Shape::Path { path });
        })
        .then_some(index)
    }

    pub fn add_ellipse(&mut self, rune_id: u64, layer_id: u64, cx: f64, cy: f64, rx: f64, ry: f64) {
        self.add_path(rune_id, layer_id, RPath::ellipse(cx, cy, rx, ry));
    }

    /// Applies the frontmost of the given closed paths (drawn last) to the
    /// others with a boolean operation; see [`crate::boolean::combine`].
    /// Returns the result path indices, or `None` when the input is not valid
    /// or the frontmost path overlaps none of the others.
    pub fn boolean_paths(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shapes: &[usize],
        op: BooleanOp,
        before: SelectionSnapshot,
    ) -> Option<Vec<usize>> {
        let (base, operand) = self.boolean_operands(rune_id, layer_id, shapes)?;
        let base_paths: Vec<RPath> = base.iter().map(|(_, path)| path.clone()).collect();
        let combined =
            crate::boolean::combine(&base_paths, &operand.1, op, self.font.units_per_em)?;
        let mut unique: Vec<usize> = combined
            .replaced
            .iter()
            .map(|position| base[*position].0)
            .collect();
        unique.push(operand.0);
        let result = combined.paths;
        let insert_at = unique.iter().copied().min()?;
        let name = match op {
            BooleanOp::Union => StepName::new("Union"),
            BooleanOp::Subtract => StepName::new("Subtract"),
            BooleanOp::Intersect => StepName::new("Intersect"),
            BooleanOp::Exclude => StepName::new("Exclude"),
        };
        self.snapshot_with_selection(before, name);
        let layer = self.layer_mut(rune_id, layer_id)?;
        let mut remove = unique.clone();
        remove.sort_unstable();
        for index in remove.into_iter().rev() {
            if index < layer.shapes.len() {
                layer.shapes.remove(index);
            }
        }
        let mut indices = Vec::new();
        for (offset, path) in result.into_iter().enumerate() {
            let index = insert_at + offset;
            layer.shapes.insert(index, Shape::Path { path });
            indices.push(index);
        }
        self.dirty = true;
        Some(indices)
    }

    /// Splits the given closed paths into the base and the operand of a
    /// boolean operation: the operand is the frontmost path, the one drawn
    /// last; the base is every other one. Each comes with its shape index.
    /// `None` unless there are at least two distinct closed paths.
    pub fn boolean_operands(
        &self,
        rune_id: u64,
        layer_id: u64,
        shapes: &[usize],
    ) -> Option<(Vec<(usize, RPath)>, (usize, RPath))> {
        let mut unique: Vec<usize> = shapes.to_vec();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() < 2 {
            return None;
        }
        let layer = self.layer(rune_id, layer_id)?;
        let mut paths = Vec::new();
        for index in unique {
            match layer.shapes.get(index) {
                Some(Shape::Path { path }) if path.is_fillable() => {
                    let drawn = self.font.path_with_serifs(path, layer.master);
                    paths.push((index, drawn.into_owned()));
                }
                _ => return None,
            }
        }
        let operand = paths.pop()?;
        Some((paths, operand))
    }

    /// Resolves overlapping and self-intersecting contours of the selected
    /// closed paths, or of every closed path on the layer when the selection
    /// contains none. Open and non-overlapping paths are left untouched.
    /// Returns the result path indices, or `None` when nothing needed merging.
    pub fn remove_overlap(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &[usize],
        before: SelectionSnapshot,
    ) -> Option<Vec<usize>> {
        let upem = self.font.units_per_em;
        let layer = self.layer(rune_id, layer_id)?;
        let mut selected: Vec<usize> = selection.to_vec();
        selected.sort_unstable();
        selected.dedup();
        selected.retain(|index| {
            matches!(
                layer.shapes.get(*index),
                Some(Shape::Path { path }) if path.is_fillable()
            )
        });
        let candidates: Vec<usize> = if selected.is_empty() {
            layer
                .shapes
                .iter()
                .enumerate()
                .filter_map(|(index, shape)| match shape {
                    Shape::Path { path } if path.is_fillable() => Some(index),
                    _ => None,
                })
                .collect()
        } else {
            selected
        };
        if candidates.is_empty() {
            return None;
        }
        let paths: Vec<RPath> = candidates
            .iter()
            .filter_map(|index| match layer.shapes.get(*index) {
                Some(Shape::Path { path }) => {
                    Some(self.font.path_with_serifs(path, layer.master).into_owned())
                }
                _ => None,
            })
            .collect();
        if paths.len() != candidates.len() {
            return None;
        }
        let groups = crate::boolean::overlap_groups(&paths, upem);
        if groups.is_empty() {
            return None;
        }

        let mut replacements: std::collections::HashMap<usize, Vec<Shape>> =
            std::collections::HashMap::new();
        let mut removed: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for group in groups {
            let group_paths: Vec<RPath> = group
                .iter()
                .filter_map(|position| paths.get(*position).cloned())
                .collect();
            let resolved = crate::boolean::remove_overlap(&group_paths, upem);
            if resolved.is_empty() {
                continue;
            }
            let mut indices: Vec<usize> = group
                .iter()
                .filter_map(|p| candidates.get(*p).copied())
                .collect();
            indices.sort_unstable();
            let Some(insert_at) = indices.first().copied() else {
                continue;
            };
            for index in indices {
                removed.insert(index);
            }
            replacements.insert(
                insert_at,
                resolved
                    .into_iter()
                    .map(|path| Shape::Path { path })
                    .collect(),
            );
        }
        if replacements.is_empty() {
            return None;
        }

        self.snapshot_with_selection(before, StepName::new("Remove Overlap"));
        let layer = self.layer_mut(rune_id, layer_id)?;
        let mut shapes = Vec::with_capacity(layer.shapes.len());
        let mut result = Vec::new();
        for (index, shape) in layer.shapes.drain(..).enumerate() {
            if let Some(replacement) = replacements.remove(&index) {
                for shape in replacement {
                    result.push(shapes.len());
                    shapes.push(shape);
                }
            } else if !removed.contains(&index) {
                shapes.push(shape);
            }
        }
        layer.shapes = shapes;
        self.dirty = true;
        Some(result)
    }

    /// Deletes nodes and whole components (selected as node 0). A closed path
    /// that no longer encloses an area goes with its last nodes, because its
    /// remains would be invisible but still count as a contour.
    pub fn delete_nodes(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        selection: &[(usize, usize)],
    ) -> bool {
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.to_vec(),
        };
        self.edit_layer_with(
            rune_id,
            layer_id,
            Some(before),
            StepName::new("Delete"),
            |layer| {
                let mut index = 0;
                layer.shapes.retain_mut(|shape| {
                    let shape_index = index;
                    index += 1;
                    let nodes: std::collections::HashSet<usize> = selection
                        .iter()
                        .filter(|(shape, _)| *shape == shape_index)
                        .map(|(_, node)| *node)
                        .collect();
                    if nodes.is_empty() {
                        return true;
                    }
                    let Shape::Path { path } = shape else {
                        return false;
                    };
                    let mut node = 0;
                    path.nodes.retain(|_| {
                        node += 1;
                        !nodes.contains(&(node - 1))
                    });
                    if path.closed {
                        path.is_fillable()
                    } else {
                        path.nodes.len() >= 2
                    }
                });
            },
        )
    }
}
