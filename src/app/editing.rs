//! Clipboard and selection commands, and the conditions that enable the
//! path commands in menus and the inspector.

use super::*;

impl RunesApp {
    pub(super) fn copy_selection(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.doc.as_ref() else { return };
        let (clip, message) = match self.mode {
            Mode::Edit => {
                let Some(tab) = self.editor.current() else {
                    return;
                };
                let clip = doc
                    .layer(tab.rune_id, tab.layer_id)
                    .and_then(|layer| Clip::from_layer(layer, &tab.selection, tab.anchor));
                (clip, t("Outlines copied").to_string())
            }
            Mode::Font => {
                let selected = self.font_view.selection_set();
                let runes: Vec<_> = doc
                    .font
                    .runes
                    .iter()
                    .filter(|rune| selected.contains(&rune.id))
                    .cloned()
                    .collect();
                let count = runes.len();
                let message = tr!("{} {} copied", count, t(tn(count, "rune", "runes")));
                ((count > 0).then_some(Clip::Runes(runes)), message)
            }
            _ => return,
        };
        if let Some(clip) = clip {
            ctx.copy_text(clip.to_text());
            self.clipboard = Some(clip);
            self.notify(message);
        }
    }

    pub(super) fn paste(&mut self, clip: Clip) {
        let Some(doc) = self.doc.as_mut() else { return };
        match (self.mode, clip) {
            (Mode::Edit, clip) => {
                let Some(tab) = self.editor.current().cloned() else {
                    return;
                };
                if doc.is_locked(tab.rune_id, tab.layer_id) {
                    self.notify(t("This layer is locked."));
                    return;
                }
                let (shapes, anchors) = match clip {
                    Clip::Outline { shapes, anchors } => (shapes, anchors),
                    // Copied runes add what they draw in this master.
                    Clip::Runes(runes) => {
                        let master = doc.active_master;
                        let layers = || runes.iter().filter_map(|rune| rune.master_layer(master));
                        (
                            layers().flat_map(|layer| layer.shapes.clone()).collect(),
                            layers().flat_map(|layer| layer.anchors.clone()).collect(),
                        )
                    }
                };
                let selection = doc.paste_outline(tab.rune_id, tab.layer_id, &shapes, &anchors);
                if let Some(tab) = self.editor.current_mut() {
                    tab.selection = selection;
                    tab.anchor = None;
                }
            }
            (Mode::Font, Clip::Runes(runes)) => {
                let created = doc.paste_runes(&runes);
                let count = created.len();
                if count > 0 {
                    self.font_view.scroll_to = created.first().copied();
                    self.font_view.selected = created;
                    self.notify(tr!("{} {} pasted", count, t(tn(count, "rune", "runes"))));
                }
            }
            (Mode::Font, Clip::Outline { .. }) => {
                self.notify(t("Open a rune to paste outlines into it."));
            }
            _ => {}
        }
    }

    pub(super) fn duplicate_runes(&mut self) {
        let ids = self.selected_or_current_rune_ids();
        let Some(doc) = self.doc.as_mut() else { return };
        let created = doc.duplicate_runes(&ids);
        if !created.is_empty() {
            self.mode = Mode::Font;
            self.font_view.scroll_to = created.first().copied();
            self.font_view.selected = created;
            self.notify(t("Rune duplicated"));
        }
    }

    pub(super) fn build_composites(&mut self) {
        let ids = self.selected_or_current_rune_ids();
        // One rune on its own is rebuilt; of many, only empty ones are filled.
        let replace = ids.len() == 1;
        let Some(doc) = self.doc.as_mut() else { return };
        let report = doc.build_composites(&ids, replace);
        let message = if report.built > 0 {
            tr!(
                "{} {} built",
                report.built,
                t(tn(report.built, "rune", "runes"))
            )
        } else if report.missing.is_empty() {
            t("There is nothing to build here.").to_string()
        } else {
            tr!("Missing: {}", report.missing.join(", "))
        };
        self.notify(message);
        self.repair_editor_tabs();
    }

    pub(super) fn delete_selection(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        match self.mode {
            Mode::Edit => {
                let guides = self.editor.tool == Tool::Guides;
                let Some(tab) = self.editor.current_mut() else {
                    return;
                };
                let (rune, layer) = (tab.rune_id, tab.layer_id);
                if doc.is_locked(rune, layer) {
                    self.notify(t("This layer is locked."));
                } else if let Some(index) = tab.guide.take().filter(|_| guides) {
                    if doc.remove_guide(rune, layer, index) {
                        self.notify(t("Guide deleted"));
                    }
                } else if let Some(index) = tab.anchor.take() {
                    if doc.remove_anchor(rune, layer, index) {
                        self.notify(t("Anchor deleted"));
                    }
                } else if !tab.selection.is_empty() {
                    let selection = std::mem::take(&mut tab.selection);
                    doc.delete_nodes(rune, layer, &selection);
                }
            }
            Mode::Font => {
                let selected = std::mem::take(&mut self.font_view.selected);
                let removed = doc.delete_runes(&selected);
                if removed > 0 {
                    self.notify(tr!(
                        "{} {} deleted",
                        removed,
                        t(tn(removed, "rune", "runes"))
                    ));
                }
                self.repair_editor_tabs();
            }
            _ => {}
        }
    }

    /// Unique selected shape indices that are closed paths.
    pub fn boolean_shape_indices(&self) -> Vec<usize> {
        let Some(tab) = self.editor.current() else {
            return Vec::new();
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return Vec::new();
        };
        let mut shapes: Vec<usize> = Vec::new();
        for (shape, _) in &tab.selection {
            if !shapes.contains(shape) {
                shapes.push(*shape);
            }
        }
        shapes.retain(|index| {
            matches!(
                layer.shapes.get(*index),
                Some(crate::model::Shape::Path { path }) if path.closed && path.nodes.len() >= 3
            )
        });
        shapes
    }

    pub fn boolean_ready(&self) -> bool {
        self.mode == Mode::Edit && self.boolean_shape_indices().len() >= 2
    }

    /// Remove Overlap works on the selected closed paths, or on every closed
    /// path of the active layer when the selection has none.
    pub fn remove_overlap_ready(&self) -> bool {
        if self.mode != Mode::Edit {
            return false;
        }
        let Some(tab) = self.editor.current() else {
            return false;
        };
        if !self.boolean_shape_indices().is_empty() {
            return true;
        }
        if !tab.selection.is_empty() {
            // A selection without closed paths has nothing to merge; do not
            // fall back to the whole layer behind the user's back.
            return false;
        }
        self.doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .map(|layer| {
                layer.shapes.iter().any(|shape| {
                    matches!(
                        shape,
                        crate::model::Shape::Path { path } if path.closed && path.nodes.len() >= 3
                    )
                })
            })
            .unwrap_or(false)
    }

    /// Selected contours that can meaningfully reverse direction. Closed paths
    /// report their winding; open paths have no fill orientation.
    pub fn path_direction_targets(&self) -> Vec<(usize, Option<bool>)> {
        if self.mode != Mode::Edit {
            return Vec::new();
        }
        let Some(tab) = self.editor.current() else {
            return Vec::new();
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return Vec::new();
        };
        let mut shapes: Vec<usize> = tab.selection.iter().map(|(shape, _)| *shape).collect();
        shapes.sort_unstable();
        shapes.dedup();
        shapes
            .into_iter()
            .filter_map(|index| match layer.shapes.get(index) {
                Some(crate::model::Shape::Path { path }) if path.can_reverse_direction() => {
                    Some((index, path.closed.then(|| path.signed_area() < 0.0)))
                }
                _ => None,
            })
            .collect()
    }

    pub fn path_direction_ready(&self) -> bool {
        !self.path_direction_targets().is_empty()
    }

    /// Fit Curve needs a selected segment, i.e. two adjacent nodes on a path
    /// with at least three nodes. Straight selections stay enabled (the command
    /// is a no-op without history) so the button remains a refit for an already
    /// smooth selection.
    pub fn fit_curve_ready(&self) -> bool {
        if self.mode != Mode::Edit {
            return false;
        }
        let Some(tab) = self.editor.current() else {
            return false;
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return false;
        };
        let mut by_shape: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (shape, node) in &tab.selection {
            by_shape.entry(*shape).or_default().push(*node);
        }
        by_shape.into_iter().any(|(index, mut nodes)| {
            nodes.sort_unstable();
            nodes.dedup();
            match layer.shapes.get(index) {
                Some(crate::model::Shape::Path { path }) if path.nodes.len() >= 3 => path
                    .segments()
                    .iter()
                    .any(|(from, to)| nodes.contains(from) && nodes.contains(to)),
                _ => false,
            }
        })
    }

    pub(super) fn current_selection_snapshot(&self) -> Option<SelectionSnapshot> {
        let tab = self.editor.current()?;
        Some(SelectionSnapshot {
            rune_id: tab.rune_id,
            layer_id: tab.layer_id,
            paths: tab.selection.clone(),
        })
    }

    pub(super) fn apply_selection_snapshot(&mut self, selection: Option<SelectionSnapshot>) {
        let Some(selection) = selection else {
            return;
        };
        if let Some(tab) = self
            .editor
            .tabs
            .iter_mut()
            .find(|tab| tab.rune_id == selection.rune_id)
        {
            tab.layer_id = selection.layer_id;
            tab.selection = selection.paths;
        }
    }

    pub(super) fn selected_path_count(&self) -> usize {
        let Some(tab) = self.editor.current() else {
            return 0;
        };
        let Some(layer) = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
        else {
            return 0;
        };
        let mut selected: Vec<usize> = tab.selection.iter().map(|(shape, _)| *shape).collect();
        selected.sort_unstable();
        selected.dedup();
        selected
            .iter()
            .filter(|index| {
                matches!(
                    layer.shapes.get(**index),
                    Some(crate::model::Shape::Path { .. })
                )
            })
            .count()
    }

    pub(super) fn active_layer_has_components(&self) -> bool {
        let Some(tab) = self.editor.current() else {
            return false;
        };
        self.doc
            .as_ref()
            .and_then(|doc| doc.layer(tab.rune_id, tab.layer_id))
            .map(|layer| {
                layer
                    .shapes
                    .iter()
                    .any(|shape| matches!(shape, crate::model::Shape::Component { .. }))
                    || layer.serifs().next().is_some()
            })
            .unwrap_or(false)
    }

    /// The single selected node that can become a contour's start point.
    pub(super) fn make_node_first_target(&self) -> Option<(usize, usize)> {
        let tab = self.editor.current()?;
        if tab.selection.len() != 1 {
            return None;
        }
        let (shape, node) = tab.selection[0];
        let layer = self.doc.as_ref()?.layer(tab.rune_id, tab.layer_id)?;
        match layer.shapes.get(shape)? {
            crate::model::Shape::Path { path }
                if path.closed && node > 0 && node < path.nodes.len() =>
            {
                Some((shape, node))
            }
            _ => None,
        }
    }

    pub(super) fn with_active_layer(
        &mut self,
        f: impl FnOnce(&mut Document, u64, u64, &[(usize, usize)]),
    ) {
        let Some(tab) = self.editor.current().cloned() else {
            return;
        };
        let selection = tab.selection.clone();
        if let Some(doc) = self.doc.as_mut() {
            f(doc, tab.rune_id, tab.layer_id, &selection);
        }
    }
}
