//! Adding, duplicating, renaming, deleting and pasting runes.

use super::*;

impl Document {
    pub fn add_rune(&mut self, name: &str, unicode: Option<u32>) -> u64 {
        self.snapshot_as(StepName::new("Add Rune"));
        let name = self.font.unique_name(name);
        let id = self.font.take_id();
        let mut rune = Rune::new(id, name, unicode);
        rune.script = "Custom".to_string();
        crate::glyphsets::assign_unicode_info(&mut rune);
        let width = self.font.default_width();
        for (index, master) in self.font.masters.clone().iter().enumerate() {
            let layer_id = self.font.take_id();
            rune.layers
                .push(Layer::new_master(layer_id, &master.name, index, width));
        }
        self.font.runes.push(rune);
        self.refresh_dirty();
        id
    }

    /// Adds an empty rune for every character of the sets the font does not
    /// have yet, as one undo step, and returns them.
    pub fn add_sets(&mut self, ids: &[String]) -> Vec<u64> {
        let mut font = self.font.clone();
        let known = font.runes.len();
        crate::glyphsets::apply_sets(&mut font, ids);
        let created: Vec<u64> = font.runes.iter().skip(known).map(|rune| rune.id).collect();
        if !created.is_empty() {
            self.snapshot_as(StepName::new("Add Runes"));
            self.font = font;
            self.refresh_dirty();
        }
        created
    }

    pub fn duplicate_rune(&mut self, id: u64) -> Option<u64> {
        self.duplicate_runes(&[id]).first().copied()
    }

    /// Duplicates several runes as one undo step. Each copy follows its
    /// original and is unencoded, because a code point maps to one rune only.
    pub fn duplicate_runes(&mut self, ids: &[u64]) -> Vec<u64> {
        if !self.font.runes.iter().any(|rune| ids.contains(&rune.id)) {
            return Vec::new();
        }
        self.snapshot_as(StepName::new("Duplicate"));
        let mut created = Vec::new();
        let mut index = 0;
        while index < self.font.runes.len() {
            if ids.contains(&self.font.runes[index].id) {
                let mut copy = self.font.runes[index].clone();
                copy.name = format!("{}.001", copy.name);
                copy.unicode = None;
                copy.extra_unicodes.clear();
                self.make_independent(&mut copy);
                created.push(copy.id);
                index += 1;
                self.font.runes.insert(index, copy);
            }
            index += 1;
        }
        self.refresh_dirty();
        created
    }

    /// Gives a copied rune its own identifiers and name. A code point that is
    /// already taken stays with the rune that has it.
    fn make_independent(&mut self, rune: &mut Rune) {
        rune.id = self.font.take_id();
        for layer in &mut rune.layers {
            layer.id = self.font.take_id();
        }
        rune.name = self.font.unique_name(&rune.name);
        if rune
            .codepoints()
            .any(|code| self.font.rune_by_unicode(code).is_some())
        {
            rune.unicode = None;
            rune.extra_unicodes.clear();
        }
    }

    /// Renames a rune and every reference to it as one undo step. Returns the
    /// name that was used, which may carry a suffix to stay unique.
    pub fn rename_rune(&mut self, rune_id: u64, name: &str) -> Option<String> {
        let mut font = self.font.clone();
        let name = font.rename_rune(rune_id, name)?;
        self.snapshot_as(StepName::new("Rename Rune"));
        self.font = font;
        self.refresh_dirty();
        Some(name)
    }

    /// Deletes runes together with their kerning pairs, which could never
    /// apply again. Components keep their base name, so the gap stays visible.
    pub fn delete_runes(&mut self, ids: &[u64]) -> usize {
        let names: Vec<String> = self
            .font
            .runes
            .iter()
            .filter(|rune| ids.contains(&rune.id))
            .map(|rune| rune.name.clone())
            .collect();
        if names.is_empty() {
            return 0;
        }
        self.snapshot_as(StepName::new("Delete"));
        self.font.runes.retain(|r| !ids.contains(&r.id));
        let orphaned = |pair: &KerningPair| {
            (!pair.left_is_group && names.contains(&pair.left))
                || (!pair.right_is_group && names.contains(&pair.right))
        };
        if self.font.kerning.iter().any(orphaned) {
            self.font.kerning.retain(|pair| !orphaned(pair));
        }
        self.refresh_dirty();
        names.len()
    }

    /// Adds copied runes as new, independent runes.
    pub fn paste_runes(&mut self, runes: &[Rune]) -> Vec<u64> {
        if runes.is_empty() {
            return vec![];
        }
        self.snapshot_as(StepName::new("Paste"));
        let mut new_ids = Vec::new();
        for rune in runes {
            let mut rune = rune.clone();
            self.make_independent(&mut rune);
            new_ids.push(rune.id);
            self.font.runes.push(rune);
        }
        // Copies may come from a state with other masters.
        self.font.repair_layers();
        self.refresh_dirty();
        new_ids
    }

    /// Adds outlines and anchors to a layer, at the coordinates they were
    /// copied from, and returns the selection of the new shapes. Components
    /// that would contain themselves are left out.
    pub fn paste_outline(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shapes: &[Shape],
        anchors: &[Anchor],
    ) -> Vec<(usize, usize)> {
        let name = match self.rune(rune_id) {
            Some(rune) => rune.name.clone(),
            None => return Vec::new(),
        };
        let usable: Vec<Shape> = shapes
            .iter()
            .filter(|shape| match shape {
                Shape::Component { component } => !self.font.depends_on(&component.base, &name),
                Shape::Path { .. } => true,
            })
            .cloned()
            .collect();
        let first = self
            .layer(rune_id, layer_id)
            .map_or(0, |layer| layer.shapes.len());
        let changed = self.edit_layer_as(StepName::new("Paste"), rune_id, layer_id, |layer| {
            layer.shapes.extend(usable);
            for anchor in anchors {
                // A name marks one place. Pasting it again moves the anchor.
                let same = layer.anchors.iter_mut().find(|own| own.name == anchor.name);
                match same {
                    Some(own) if !anchor.name.is_empty() => own.pos = anchor.pos,
                    _ => layer.anchors.push(anchor.clone()),
                }
            }
        });
        match self.layer(rune_id, layer_id) {
            Some(layer) if changed => {
                let mut selection = layer.full_selection();
                selection.retain(|(shape, _)| *shape >= first);
                selection
            }
            _ => Vec::new(),
        }
    }

    /// Maps code points to a rune; the first one is the primary value. Fails
    /// with the code point and its owner when another rune already has one.
    pub fn set_unicodes(&mut self, rune_id: u64, codes: &[u32]) -> Result<bool, (u32, String)> {
        for code in codes {
            if let Some(owner) = self.font.rune_by_unicode(*code) {
                if owner.id != rune_id {
                    return Err((*code, owner.name.clone()));
                }
            }
        }
        Ok(
            self.edit_rune_as(StepName::new("Unicode"), rune_id, |rune| {
                let primary = codes.first().copied();
                let reclassify = rune.unicode != primary;
                rune.unicode = primary;
                rune.extra_unicodes = codes.iter().skip(1).copied().collect();
                if reclassify {
                    crate::glyphsets::assign_unicode_info(rune);
                }
            }),
        )
    }

    /// Adds a ligature rune made of its parts as components, placed one after
    /// another in every master, as one undo step. Its width is the sum of the
    /// parts. Returns `None` when the name is taken or a part is missing.
    pub fn add_ligature(&mut self, name: &str, parts: &[String]) -> Option<u64> {
        if parts.len() < 2
            || self.font.rune_by_name(name).is_some()
            || parts
                .iter()
                .any(|part| self.font.rune_by_name(part).is_none())
        {
            return None;
        }
        self.snapshot_as(StepName::new("Add Ligature"));
        let id = self.font.take_id();
        let mut rune = Rune::new(id, name, None);
        rune.category = crate::model::Category::Letter;
        rune.sub_category = "Ligature".to_string();
        rune.script = self
            .font
            .rune_by_name(&parts[0])
            .map(|first| first.script.clone())
            .unwrap_or_default();
        for (index, master) in self.font.masters.clone().iter().enumerate() {
            let mut x = 0.0;
            let mut shapes = Vec::new();
            for part in parts {
                shapes.push(Shape::Component {
                    component: Component {
                        transform: crate::model::Affine::translate(x, 0.0),
                        ..Component::new(part.as_str())
                    },
                });
                x += self
                    .font
                    .rune_by_name(part)
                    .map_or(0.0, |rune| rune.base_width(index));
            }
            let layer_id = self.font.take_id();
            let mut layer = Layer::new_master(layer_id, &master.name, index, x);
            layer.shapes = shapes;
            rune.layers.push(layer);
        }
        self.font.runes.push(rune);
        self.refresh_dirty();
        Some(id)
    }
}
