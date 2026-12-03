//! Layers and what sits on them besides the outline: background images,
//! anchors, guides, masks, backup and colour layers, and hints.

use super::*;

/// `#RRGGBB` only, so COLR colors are deterministic and locale-independent.
pub fn valid_hex_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl Document {
    /// Replaces or removes the tracing image of one layer. Changing the image
    /// is one undo step; placing an identical image again is a no-op.
    pub fn set_background_image(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        image: Option<crate::model::BackgroundImage>,
    ) -> bool {
        match self.layer(rune_id, layer_id) {
            Some(layer) if layer.background == image => return false,
            Some(_) => {}
            None => return false,
        }
        self.snapshot_as(StepName::new("Background image"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.background = image;
        }
        self.touch();
        true
    }

    /// Moves, scales or fades the existing image. A running drag of one value
    /// is a single undo step.
    pub fn update_background_image(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        update: impl FnOnce(&mut crate::model::BackgroundImage),
    ) -> bool {
        let Some(image) = self
            .layer(rune_id, layer_id)
            .and_then(|layer| layer.background.as_ref())
        else {
            return false;
        };
        let mut changed = image.clone();
        update(&mut changed);
        if changed == *image {
            return false;
        }
        self.snapshot_coalesced(format!("background-{rune_id}-{layer_id}"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.background = Some(changed);
        }
        self.refresh_dirty();
        true
    }

    /// Adds an anchor to a layer and returns its index.
    pub fn add_anchor(&mut self, rune_id: u64, layer_id: u64, pos: P) -> Option<usize> {
        let index = self.layer(rune_id, layer_id)?.anchors.len();
        self.edit_layer_as(StepName::new("Add Anchor"), rune_id, layer_id, |layer| {
            layer.anchors.push(Anchor {
                name: String::new(),
                pos,
            });
        })
        .then_some(index)
    }

    /// Types a new anchor position; a running edit is one undo step.
    pub fn set_anchor_position(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        index: usize,
        pos: P,
    ) -> bool {
        let known = self
            .layer(rune_id, layer_id)
            .and_then(|layer| layer.anchors.get(index))
            .is_some_and(|anchor| anchor.pos != pos);
        if !known || self.is_locked(rune_id, layer_id) {
            return false;
        }
        self.snapshot_coalesced(format!("anchor-{rune_id}-{layer_id}-{index}"));
        self.move_anchor(rune_id, layer_id, index, pos)
    }

    pub fn move_anchor(&mut self, rune_id: u64, layer_id: u64, index: usize, pos: P) -> bool {
        let Some(layer) = self.layer_mut(rune_id, layer_id) else {
            return false;
        };
        let Some(anchor) = layer.anchors.get_mut(index) else {
            return false;
        };
        anchor.pos = pos;
        self.dirty = true;
        true
    }

    /// Renames an anchor as one undo step.
    pub fn rename_anchor(&mut self, rune_id: u64, layer_id: u64, index: usize, name: &str) -> bool {
        let name = name.trim().to_string();
        self.edit_layer_as(StepName::new("Rename Anchor"), rune_id, layer_id, |layer| {
            if let Some(anchor) = layer.anchors.get_mut(index) {
                anchor.name = name;
            }
        })
    }

    /// Adds a measurement guide to a layer and returns its index.
    pub fn add_guide(&mut self, rune_id: u64, layer_id: u64, guide: Guide) -> Option<usize> {
        let index = self.layer(rune_id, layer_id)?.guides.len();
        self.snapshot_as(StepName::new("Add Guide"));
        self.layer_mut(rune_id, layer_id)?.guides.push(guide);
        self.refresh_dirty();
        Some(index)
    }

    /// Moves a guide along its axis without creating a history step; the drag
    /// takes one snapshot when it starts. Locked guides stay where they are.
    pub fn move_guide(&mut self, rune_id: u64, layer_id: u64, index: usize, pos: P) -> bool {
        let Some(layer) = self.layer_mut(rune_id, layer_id) else {
            return false;
        };
        let Some(guide) = layer.guides.get_mut(index) else {
            return false;
        };
        if guide.locked || guide.pos == pos {
            return false;
        }
        guide.pos = pos;
        self.dirty = true;
        true
    }

    /// Sets the coordinate a guide measures on, a running edit
    /// being one undo step.
    pub fn set_guide_position(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        index: usize,
        value: f64,
    ) -> bool {
        let Some(guide) = self
            .layer(rune_id, layer_id)
            .and_then(|layer| layer.guides.get(index))
        else {
            return false;
        };
        if guide.locked {
            return false;
        }
        let axis = guide.axis;
        let current = if axis == GuideAxis::Horizontal {
            guide.pos.y
        } else {
            guide.pos.x
        };
        if (current - value).abs() < 1e-9 {
            return false;
        }
        self.snapshot_coalesced(format!("guide-{rune_id}-{layer_id}-{index}"));
        if let Some(guide) = self
            .layer_mut(rune_id, layer_id)
            .and_then(|layer| layer.guides.get_mut(index))
        {
            if axis == GuideAxis::Horizontal {
                guide.pos.y = value;
            } else {
                guide.pos.x = value;
            }
        }
        self.dirty = true;
        true
    }

    pub fn remove_guide(&mut self, rune_id: u64, layer_id: u64, index: usize) -> bool {
        let present = self
            .layer(rune_id, layer_id)
            .map(|layer| index < layer.guides.len())
            .unwrap_or(false);
        if !present {
            return false;
        }
        self.snapshot_as(StepName::new("Remove Guide"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.guides.remove(index);
        }
        self.dirty = true;
        true
    }

    /// Marks or unmarks a layer as a mask. Returns `true` when the state
    /// actually changed; the change is undoable and marks the document dirty.
    pub fn set_layer_mask(&mut self, rune_id: u64, layer_id: u64, mask: bool) -> bool {
        let current = self
            .layer(rune_id, layer_id)
            .map(|layer| layer.mask)
            .unwrap_or(mask);
        if current == mask {
            return false;
        }
        self.snapshot_as(StepName::new("Mask"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.mask = mask;
        }
        self.dirty = true;
        true
    }

    /// Shows or hides a layer. Visibility is a document property and is part of
    /// the undo history, exactly like masks and colours.
    pub fn set_layer_visible(&mut self, rune_id: u64, layer_id: u64, visible: bool) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        if layer.visible == visible {
            return false;
        }
        self.snapshot_as(StepName::new("Layer Visibility"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.visible = visible;
        }
        self.dirty = true;
        true
    }

    pub fn remove_anchor(&mut self, rune_id: u64, layer_id: u64, index: usize) -> bool {
        let present = self
            .layer(rune_id, layer_id)
            .map(|layer| index < layer.anchors.len())
            .unwrap_or(false);
        if !present {
            return false;
        }
        self.snapshot_as(StepName::new("Remove Anchor"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.anchors.remove(index);
        }
        self.dirty = true;
        true
    }

    /// Stores a copy of the active master layer and returns its id.
    pub fn add_backup_layer(&mut self, rune_id: u64) -> Option<u64> {
        self.add_layer_copy(rune_id, LayerKind::Backup, "Backup")
    }

    fn add_layer_copy(&mut self, rune_id: u64, kind: LayerKind, label: &str) -> Option<u64> {
        let master = self.active_master;
        let source = self.rune(rune_id)?.master_layer(master)?.clone();
        self.snapshot_as(if kind == LayerKind::Color {
            StepName::new("Add Color Layer")
        } else {
            StepName::new("Add Backup Layer")
        });
        let id = self.font.take_id();
        let rune = self.rune_mut(rune_id)?;
        let mut number = rune.layers.iter().filter(|l| l.kind == kind).count() + 1;
        while rune
            .layers
            .iter()
            .any(|l| l.name == format!("{label} {number}"))
        {
            number += 1;
        }
        let mut layer =
            Layer::new_master(id, &format!("{label} {number}"), master, source.width);
        layer.kind = kind;
        layer.lsb = source.lsb;
        layer.shapes = source.shapes;
        layer.anchors = source.anchors;
        layer.hints = source.hints;
        if kind == LayerKind::Color {
            layer.color = Some("#1ab84e".to_string());
        }
        rune.layers.push(layer);
        self.refresh_dirty();
        Some(id)
    }

    pub fn remove_layer(&mut self, rune_id: u64, layer_id: u64) -> bool {
        let Some(rune) = self.rune(rune_id) else {
            return false;
        };
        let Some(layer) = rune.layers.iter().find(|l| l.id == layer_id) else {
            return false;
        };
        if layer.kind == LayerKind::Master {
            return false;
        }
        self.snapshot_as(StepName::new("Remove Layer"));
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.layers.retain(|l| l.id != layer_id);
        }
        self.dirty = true;
        true
    }

    /// Adds a color layer cloned from the active master layer. Color layers are
    /// exported as COLR/CPAL layers and can carry their own outlines.
    pub fn add_color_layer(&mut self, rune_id: u64) -> Option<u64> {
        self.add_layer_copy(rune_id, LayerKind::Color, "Color")
    }

    /// Sets a color layer's solid fill. Invalid hex strings are rejected so a
    /// malformed document can never reach the COLR writer.
    pub fn set_layer_color(&mut self, rune_id: u64, layer_id: u64, color: &str) -> bool {
        if !valid_hex_color(color) {
            return false;
        }
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        if layer.kind != LayerKind::Color || layer.color.as_deref() == Some(color) {
            return false;
        }
        self.snapshot_as(StepName::new("Layer Color"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.color = Some(color.to_string());
        }
        self.dirty = true;
        true
    }

    pub fn add_hint(&mut self, rune_id: u64, layer_id: u64, hint: Hint) -> bool {
        if !hint.position.is_finite() || !hint.width.is_finite() || hint.width < 0.0 {
            return false;
        }
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        if layer.locked {
            return false;
        }
        self.snapshot_as(StepName::new("Add Hint"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.hints.push(hint);
        }
        self.dirty = true;
        true
    }

    pub fn update_hint(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        index: usize,
        hint: Hint,
    ) -> bool {
        if !hint.position.is_finite() || !hint.width.is_finite() || hint.width < 0.0 {
            return false;
        }
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        if layer.locked || index >= layer.hints.len() || layer.hints[index] == hint {
            return false;
        }
        self.snapshot_coalesced(format!("hint-{rune_id}-{layer_id}-{index}"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.hints[index] = hint;
        }
        self.dirty = true;
        true
    }

    pub fn remove_hint(&mut self, rune_id: u64, layer_id: u64, index: usize) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        if layer.locked || index >= layer.hints.len() {
            return false;
        }
        self.snapshot_as(StepName::new("Remove Hint"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.hints.remove(index);
        }
        self.dirty = true;
        true
    }
}
