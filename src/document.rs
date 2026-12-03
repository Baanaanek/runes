//! An open document: font data plus editing history.

use std::path::{Path, PathBuf};

use crate::boolean::BooleanOp;
use crate::model::{
    Anchor, Component, DocumentFile, DocumentParseError, Font, Guide, GuideAxis, Hint, KerningPair,
    Layer, LayerKind, MetricField, RPath, Rune, Shape, P,
};

const UNDO_LIMIT: usize = 80;

mod files;
mod history;
mod layers;
mod outline;
mod runes;
mod spacing;

pub use files::*;
pub use history::*;
pub use layers::*;

pub struct Document {
    pub font: Font,
    /// Font state at the last successful save/open. Undo/redo and edits are
    /// compared against it so the dirty flag always means "differs from disk".
    /// `None` for imported or generated fonts that were never saved: they stay
    /// dirty no matter how far the history is undone.
    saved_font: Option<Font>,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    /// Field whose running edit shares the newest undo step.
    coalescing: Option<String>,
    /// What the user is doing; it names the steps instead of the operation
    /// that carries it out.
    step_name: Option<StepName>,
    /// The oldest steps were dropped to stay within the undo limit.
    history_cut: bool,
    /// Master currently being edited.
    pub active_master: usize,
}

impl Document {
    pub fn new(font: Font) -> Self {
        Self {
            saved_font: Some(font.clone()),
            font,
            path: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            coalescing: None,
            step_name: None,
            history_cut: false,
            active_master: 0,
        }
    }

    pub fn display_name(&self) -> String {
        match &self.path {
            Some(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.font.family_name.clone()),
            None => crate::tr!("{} (unsaved)", self.font.family_name),
        }
    }

    pub fn title(&self) -> String {
        let name = self
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| self.font.family_name.clone());
        let marker = if self.dirty { " •" } else { "" };
        format!("{name}{marker} — Runes")
    }

    // -- rune operations ---------------------------------------------------

    pub fn rune(&self, id: u64) -> Option<&Rune> {
        self.font.runes.iter().find(|r| r.id == id)
    }

    pub fn rune_mut(&mut self, id: u64) -> Option<&mut Rune> {
        self.font.runes.iter_mut().find(|r| r.id == id)
    }

    /// Applies `change` to a copy of the layer and stores it as one undo step.
    /// Locked layers and changes without effect leave the history alone.
    pub fn edit_layer(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        change: impl FnOnce(&mut Layer),
    ) -> bool {
        self.edit_layer_with(rune_id, layer_id, None, StepName::EDIT, change)
    }

    /// Like [`Document::edit_layer`], for a step called `name`.
    pub fn edit_layer_as(
        &mut self,
        name: StepName,
        rune_id: u64,
        layer_id: u64,
        change: impl FnOnce(&mut Layer),
    ) -> bool {
        self.edit_layer_with(rune_id, layer_id, None, name, change)
    }

    /// Like [`Document::edit_layer_as`], with the selection to restore on undo.
    pub fn edit_layer_with(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        before: Option<SelectionSnapshot>,
        name: StepName,
        change: impl FnOnce(&mut Layer),
    ) -> bool {
        if self.is_locked(rune_id, layer_id) {
            return false;
        }
        let Some(current) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let mut edited = current.clone();
        change(&mut edited);
        if edited == *current {
            return false;
        }
        self.push_history(before, name);
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = edited;
        }
        self.refresh_dirty();
        true
    }

    /// Changes properties of one rune as an undo step. Changes without effect
    /// leave the history alone.
    pub fn edit_rune(&mut self, rune_id: u64, change: impl FnOnce(&mut Rune)) -> bool {
        self.edit_rune_as(StepName::EDIT, rune_id, change)
    }

    /// Like [`Document::edit_rune`], for a step called `name`.
    pub fn edit_rune_as(
        &mut self,
        name: StepName,
        rune_id: u64,
        change: impl FnOnce(&mut Rune),
    ) -> bool {
        let Some(current) = self.rune(rune_id) else {
            return false;
        };
        let mut edited = current.clone();
        change(&mut edited);
        if edited == *current {
            return false;
        }
        self.snapshot_as(name);
        if let Some(target) = self.rune_mut(rune_id) {
            *target = edited;
        }
        self.refresh_dirty();
        true
    }

    /// Changes properties of several runes as one undo step and returns how
    /// many of them really changed.
    pub fn edit_runes(&mut self, ids: &[u64], mut change: impl FnMut(&mut Rune)) -> usize {
        let edited: Vec<Rune> = self
            .font
            .runes
            .iter()
            .filter(|rune| ids.contains(&rune.id))
            .filter_map(|rune| {
                let mut edited = rune.clone();
                change(&mut edited);
                (edited != *rune).then_some(edited)
            })
            .collect();
        if edited.is_empty() {
            return 0;
        }
        self.snapshot();
        let count = edited.len();
        for rune in edited {
            if let Some(target) = self.rune_mut(rune.id) {
                *target = rune;
            }
        }
        self.refresh_dirty();
        count
    }

    /// Whether a lock on the rune or on the layer forbids drawing changes.
    pub fn is_locked(&self, rune_id: u64, layer_id: u64) -> bool {
        self.rune(rune_id).is_some_and(|rune| {
            rune.locked
                || rune
                    .layers
                    .iter()
                    .any(|layer| layer.id == layer_id && layer.locked)
        })
    }

    pub fn layer_mut(&mut self, rune_id: u64, layer_id: u64) -> Option<&mut Layer> {
        self.rune_mut(rune_id)?
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id)
    }

    pub fn layer(&self, rune_id: u64, layer_id: u64) -> Option<&Layer> {
        self.rune(rune_id)?.layers.iter().find(|l| l.id == layer_id)
    }

    /// Finds the layer used for editing: the master layer of the active master.
    pub fn active_layer_id(&self, rune_id: u64) -> Option<u64> {
        let rune = self.rune(rune_id)?;
        let layer = rune
            .master_layer(self.active_master)
            .or_else(|| rune.layers.first())?;
        Some(layer.id)
    }

    // -- background images -------------------------------------------------

    // -- path operations ---------------------------------------------------

    /// Replaces the whole font after a plugin ran. The caller is responsible
    /// for closing editor tabs that referenced the previous font.
    pub fn replace_font(&mut self, mut font: Font) -> bool {
        if font.masters.is_empty() {
            return false;
        }
        font.repair();
        if self.font == font {
            return false;
        }
        self.snapshot_as(StepName::new("Run Plug-in"));
        self.active_master = self.active_master.min(font.masters.len() - 1);
        self.font = font;
        self.dirty = true;
        true
    }
}

#[cfg(test)]
mod tests;
