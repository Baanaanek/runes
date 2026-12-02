//! An open document: font data plus editing history.

use std::path::{Path, PathBuf};

use crate::boolean::BooleanOp;
use crate::model::{
    Anchor, Component, DocumentFile, DocumentParseError, Font, Guide, GuideAxis, Hint, KerningPair,
    Layer, LayerKind, RPath, Rune, Shape, P,
};

const UNDO_LIMIT: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileErrorKind {
    Read,
    Write,
    Damaged(String),
    WrongFormat,
    MissingFormat,
    MissingVersion,
    FutureVersion(u64),
    UnsupportedVersion(u32),
    NoMasters,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileError {
    pub kind: FileErrorKind,
    pub path: PathBuf,
    pub detail: String,
}

impl FileError {
    pub fn read(path: &Path, error: impl std::fmt::Display) -> Self {
        Self {
            kind: FileErrorKind::Read,
            path: path.to_path_buf(),
            detail: error.to_string(),
        }
    }

    pub fn write(path: &Path, error: impl std::fmt::Display) -> Self {
        Self {
            kind: FileErrorKind::Write,
            path: path.to_path_buf(),
            detail: error.to_string(),
        }
    }

    pub fn parse(path: &Path, error: DocumentParseError) -> Self {
        let (kind, detail) = match error {
            DocumentParseError::Damaged(detail) => (FileErrorKind::Damaged(detail.clone()), detail),
            DocumentParseError::WrongFormat => (FileErrorKind::WrongFormat, String::new()),
            DocumentParseError::MissingFormat => (FileErrorKind::MissingFormat, String::new()),
            DocumentParseError::MissingVersion => (FileErrorKind::MissingVersion, String::new()),
            DocumentParseError::FutureVersion(version) => {
                (FileErrorKind::FutureVersion(version), String::new())
            }
            DocumentParseError::UnsupportedVersion(version) => {
                (FileErrorKind::UnsupportedVersion(version), String::new())
            }
            DocumentParseError::NoMasters => (FileErrorKind::NoMasters, String::new()),
        };
        Self {
            kind,
            path: path.to_path_buf(),
            detail,
        }
    }

    pub fn title(&self) -> String {
        crate::i18n::t(if matches!(self.kind, FileErrorKind::Write) {
            "Could not save document"
        } else {
            "Could not open document"
        })
        .to_string()
    }

    pub fn message(&self) -> String {
        match &self.kind {
            FileErrorKind::Read => crate::i18n::t(
                "The file could not be read. Check that it exists and that you have permission to read it.",
            )
            .to_string(),
            FileErrorKind::Write => crate::i18n::t(
                "The file could not be written. Check the folder and its permissions.",
            )
            .to_string(),
            FileErrorKind::Damaged(_) => {
                crate::i18n::t("The file is damaged or incomplete.").to_string()
            }
            FileErrorKind::WrongFormat => {
                crate::i18n::t("This file is not a Runes document.").to_string()
            }
            FileErrorKind::MissingFormat => {
                crate::i18n::t("The file has no Runes format marker.").to_string()
            }
            FileErrorKind::MissingVersion => {
                crate::i18n::t("The file has no Runes format version.").to_string()
            }
            FileErrorKind::FutureVersion(version) => crate::tr!(
                "This document was created with a newer version of Runes (file format {}).",
                version
            ),
            FileErrorKind::UnsupportedVersion(version) => crate::tr!(
                "The file uses an unsupported Runes format version ({}).",
                version
            ),
            FileErrorKind::NoMasters => {
                crate::i18n::t("The document does not contain a valid master.").to_string()
            }
        }
    }

    pub fn detail(&self) -> Option<&str> {
        if self.detail.is_empty() {
            None
        } else {
            Some(&self.detail)
        }
    }

    pub fn path_label(&self) -> &Path {
        &self.path
    }

    pub fn is_save_error(&self) -> bool {
        matches!(self.kind, FileErrorKind::Write)
    }
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message(), self.path.display())?;
        if let Some(detail) = self.detail() {
            write!(f, ": {detail}")?;
        }
        Ok(())
    }
}

/// Selection to restore with an undo or redo step. The boolean operations use
/// it so the original node selection comes back exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionSnapshot {
    pub rune_id: u64,
    pub layer_id: u64,
    pub paths: Vec<(usize, usize)>,
}

struct HistoryEntry {
    font: Font,
    selection: Option<SelectionSnapshot>,
}

pub struct Document {
    pub font: Font,
    /// Font state at the last successful save/open. Undo/redo and edits are
    /// compared against it so the dirty flag always means "differs from disk".
    saved_font: Font,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    pub clipboard: Vec<Rune>,
    /// Master currently being edited.
    pub active_master: usize,
}

impl Document {
    pub fn new(font: Font) -> Self {
        Self {
            saved_font: font.clone(),
            font,
            path: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Vec::new(),
            active_master: 0,
        }
    }

    pub fn display_name(&self) -> String {
        match &self.path {
            Some(path) => path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.font.family_name.clone()),
            None => format!("{} (unsaved)", self.font.family_name),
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

    fn push_history(&mut self, selection: Option<SelectionSnapshot>) {
        self.undo.push(HistoryEntry {
            font: self.font.clone(),
            selection,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Takes a snapshot before a mutation. Consecutive calls within a drag are
    /// prevented by the caller.
    pub fn snapshot(&mut self) {
        self.push_history(None);
    }

    /// Takes a snapshot that also restores a selection on undo.
    pub fn snapshot_with_selection(&mut self, selection: SelectionSnapshot) {
        self.push_history(Some(selection));
    }

    pub fn touch(&mut self) {
        self.refresh_dirty();
    }

    /// Marks an imported document as unsaved. Its source file is not a Runes
    /// project, so closing it must still offer to save.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Recomputes the dirty flag from the last saved state.
    pub fn refresh_dirty(&mut self) {
        self.dirty = self.font != self.saved_font;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.undo_with_selection(None).is_some()
    }

    /// Undoes one step and returns the selection that belongs to the restored
    /// state, if that step recorded one. `current` is kept for redo.
    pub fn undo_with_selection(
        &mut self,
        current: Option<SelectionSnapshot>,
    ) -> Option<Option<SelectionSnapshot>> {
        let previous = self.undo.pop()?;
        self.redo.push(HistoryEntry {
            font: std::mem::replace(&mut self.font, previous.font),
            selection: current,
        });
        self.refresh_dirty();
        Some(previous.selection)
    }

    pub fn redo(&mut self) -> bool {
        self.redo_with_selection(None).is_some()
    }

    /// Redoes one step and returns its recorded selection, if any.
    pub fn redo_with_selection(
        &mut self,
        current: Option<SelectionSnapshot>,
    ) -> Option<Option<SelectionSnapshot>> {
        let next = self.redo.pop()?;
        self.undo.push(HistoryEntry {
            font: std::mem::replace(&mut self.font, next.font),
            selection: current,
        });
        self.refresh_dirty();
        Some(next.selection)
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), FileError> {
        let json = DocumentFile::wrap_document(self.font.clone(), self.active_master)
            .to_json()
            .map_err(|error| FileError::write(path, error))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| FileError::write(path, error))?;
        }
        let tmp = path.with_extension("runes.tmp");
        std::fs::write(&tmp, json.as_bytes()).map_err(|error| FileError::write(path, error))?;
        if let Err(error) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(FileError::write(path, error));
        }
        self.path = Some(path.to_path_buf());
        self.saved_font = self.font.clone();
        self.dirty = false;
        Ok(())
    }

    pub fn save(&mut self) -> Result<bool, FileError> {
        match self.path.clone() {
            Some(path) => {
                self.save_as(&path)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn open(path: &Path) -> Result<Self, FileError> {
        let text = std::fs::read_to_string(path).map_err(|error| FileError::read(path, error))?;
        let file = DocumentFile::parse(&text).map_err(|error| FileError::parse(path, error))?;
        let mut font = file.font;
        font.repair_layers();
        let mut doc = Self::new(font);
        doc.path = Some(path.to_path_buf());
        doc.active_master = file.active_master.min(doc.font.masters.len().saturating_sub(1));
        Ok(doc)
    }

    // -- rune operations ---------------------------------------------------

    pub fn rune(&self, id: u64) -> Option<&Rune> {
        self.font.runes.iter().find(|r| r.id == id)
    }

    pub fn rune_mut(&mut self, id: u64) -> Option<&mut Rune> {
        self.font.runes.iter_mut().find(|r| r.id == id)
    }

    pub fn add_rune(&mut self, name: &str, unicode: Option<u32>) -> u64 {
        self.snapshot();
        let name = self.font.unique_name(name);
        let id = self.font.take_id();
        let mut rune = Rune::new(id, name, unicode);
        rune.script = "Custom".to_string();
        crate::glyphsets::assign_unicode_info(&mut rune);
        for (index, master) in self.font.masters.clone().iter().enumerate() {
            let layer_id = self.font.take_id();
            rune.layers
                .push(Layer::new_master(layer_id, &master.name, index, 500.0));
        }
        self.font.runes.push(rune);
        self.dirty = true;
        id
    }

    pub fn duplicate_rune(&mut self, id: u64) -> Option<u64> {
        let index = self.font.runes.iter().position(|r| r.id == id)?;
        self.snapshot();
        let mut copy = self.font.runes[index].clone();
        copy.name = self.font.unique_name(&format!("{}.001", copy.name));
        copy.unicode = None;
        copy.id = self.font.take_id();
        for layer in &mut copy.layers {
            layer.id = self.font.take_id();
        }
        self.font.runes.insert(index + 1, copy.clone());
        self.dirty = true;
        Some(copy.id)
    }

    pub fn delete_runes(&mut self, ids: &[u64]) -> usize {
        if ids.is_empty() {
            return 0;
        }
        self.snapshot();
        let before = self.font.runes.len();
        self.font.runes.retain(|r| !ids.contains(&r.id));
        let removed = before - self.font.runes.len();
        self.dirty = true;
        removed
    }

    pub fn copy_runes(&mut self, ids: &[u64]) {
        self.clipboard = ids
            .iter()
            .filter_map(|id| self.rune(*id).cloned())
            .collect();
    }

    pub fn paste_runes(&mut self) -> Vec<u64> {
        if self.clipboard.is_empty() {
            return vec![];
        }
        self.snapshot();
        let mut new_ids = Vec::new();
        for rune in self.clipboard.clone() {
            let mut copy = rune.clone();
            copy.id = self.font.take_id();
            for layer in &mut copy.layers {
                layer.id = self.font.take_id();
            }
            let unique = self.font.unique_name(&copy.name);
            copy.name = unique;
            self.font.runes.push(copy.clone());
            new_ids.push(copy.id);
        }
        self.dirty = true;
        new_ids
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
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.background = image;
        }
        self.touch();
        true
    }

    /// Moves, scales or fades the existing image. Inline adjustments stay out
    /// of the undo history, matching the other numeric inspector fields.
    pub fn update_background_image(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        update: impl FnOnce(&mut crate::model::BackgroundImage),
    ) -> bool {
        let Some(layer) = self.layer_mut(rune_id, layer_id) else {
            return false;
        };
        let Some(image) = layer.background.as_mut() else {
            return false;
        };
        update(image);
        self.touch();
        true
    }

    // -- path operations ---------------------------------------------------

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
                Some(Shape::Path { path }) if path.can_reverse_direction() => {
                    path.direction_reversed_index(*node).map(|index| (*shape, index))
                }
                Some(Shape::Path { .. }) => Some((*shape, *node)),
                _ => None,
            };
            if let Some(mapped) = mapped {
                new_selection.push(mapped);
            }
        }
        self.snapshot_with_selection(before);
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = layer;
        }
        self.refresh_dirty();
        Some((reversed, new_selection))
    }

    /// Makes all outer contours run clockwise and counters counter-clockwise.
    pub fn correct_path_direction(&mut self, rune_id: u64, layer_id: u64) {
        self.snapshot();
        let font = self.font.clone();
        let active_master = self.active_master;
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            let layer_clone = layer.clone();
            let contours = crate::render::layer_contours(&font, &layer_clone, active_master);
            let mut depths = std::collections::HashMap::new();
            for contour in &contours {
                depths.insert((contour.shape, contour.path_index), contour.depth);
            }
            for (index, shape) in layer.shapes.iter_mut().enumerate() {
                if let Shape::Path { path } = shape {
                    let depth = depths.get(&(index, 0)).copied().unwrap_or(0);
                    let area = path.signed_area();
                    let want_positive = depth % 2 == 1;
                    if (area > 0.0) != want_positive {
                        path.reverse();
                    }
                }
            }
        }
        self.dirty = true;
    }

    /// Removes duplicate on-curve points and joins coincident nodes.
    pub fn tidy_paths(&mut self, rune_id: u64, layer_id: u64) {
        self.snapshot();
        let upem = self.font.units_per_em;
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for shape in &mut layer.shapes {
                if let Shape::Path { path } = shape {
                    let mut keep: Vec<usize> = Vec::new();
                    for i in 0..path.nodes.len() {
                        if let Some(&prev) = keep.last() {
                            if path.nodes[prev].pos.dist(path.nodes[i].pos) < upem * 0.002 {
                                continue;
                            }
                        }
                        keep.push(i);
                    }
                    if path.closed && keep.len() > 2 {
                        let first = keep[0];
                        let last = *keep.last().unwrap();
                        if path.nodes[first].pos.dist(path.nodes[last].pos) < upem * 0.002 {
                            keep.pop();
                        }
                    }
                    if keep.len() < path.nodes.len() {
                        path.nodes = keep.iter().map(|&i| path.nodes[i].clone()).collect();
                    }
                }
            }
        }
        self.dirty = true;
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
        self.snapshot();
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
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            target.shapes = shapes;
        }
        self.refresh_dirty();
        Some((base_name, moved))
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
        self.snapshot();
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

    /// Expands every top-level component of the active master layer into the
    /// paths of its base rune, applying the component transform (and nested
    /// transforms). Components with a missing base or a reference cycle are
    /// left untouched. Returns the number of decomposed components.
    pub fn decompose_components(&mut self, rune_id: u64, layer_id: u64) -> usize {
        let Some(layer) = self.layer(rune_id, layer_id).cloned() else {
            return 0;
        };
        let mut shapes = Vec::with_capacity(layer.shapes.len());
        let mut decomposed = 0;
        for shape in &layer.shapes {
            if let Shape::Component { component } = shape {
                let mut paths = Vec::new();
                let resolved = component.resolved_transform_in(
                    &self.font,
                    &layer,
                    self.active_master,
                );
                if let Some(resolved) = resolved {
                    if collect_component_paths(
                        &self.font,
                        &component.base,
                        self.active_master,
                        resolved,
                        0,
                        &mut paths,
                    ) {
                        decomposed += 1;
                        shapes.extend(paths.into_iter().map(|path| Shape::Path { path }));
                        continue;
                    }
                }
            }
            shapes.push(shape.clone());
        }
        if decomposed == 0 {
            return 0;
        }
        self.snapshot();
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            target.shapes = shapes;
        }
        self.refresh_dirty();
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
            self.snapshot();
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
            self.snapshot();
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
        self.snapshot_with_selection(before);
        if let Some(target) = self.layer_mut(rune_id, layer_id) {
            *target = layer;
        }
        self.refresh_dirty();
        changed
    }

    pub fn close_open_paths(&mut self, rune_id: u64, layer_id: u64) {
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for shape in &mut layer.shapes {
                if let Shape::Path { path } = shape {
                    if path.nodes.len() > 2 {
                        path.closed = true;
                    }
                }
            }
        }
        self.dirty = true;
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

    /// Re-applies metric keys without opening a history entry. Automatic
    /// alignment uses this inside an edit that already owns its undo step.
    pub fn align_metric_keys(&mut self) -> crate::model::MetricKeyReport {
        let report = self.font.apply_metric_keys();
        if report.changed > 0 {
            self.dirty = true;
        }
        report
    }

    /// Updates one vertical master metric. The caller owns the undo snapshot,
    /// so a canvas drag can keep the whole gesture in one history step.
    pub fn set_vertical_metric(
        &mut self,
        master_index: usize,
        metric: crate::model::VerticalMetric,
        value: f64,
    ) -> bool {
        let Some(master) = self.font.masters.get_mut(master_index) else {
            return false;
        };
        if (metric.value(master) - value).abs() < 1e-9 {
            return false;
        }
        metric.set(master, value);
        self.dirty = true;
        true
    }

    pub fn set_width(&mut self, rune_id: u64, layer_id: u64, width: f64) {
        let Some(lsb) = self.layer(rune_id, layer_id).map(|layer| layer.lsb) else {
            return;
        };
        self.set_metrics(rune_id, layer_id, width, lsb);
    }

    /// Updates the metrics of one layer and keeps keyed followers aligned.
    /// Numeric inspector fields are live edits, so this adds no history step;
    /// canvas drags snapshot before calling it.
    pub fn set_metrics(&mut self, rune_id: u64, layer_id: u64, width: f64, lsb: f64) {
        let Some(layer) = self.layer_mut(rune_id, layer_id) else {
            return;
        };
        let width = width.max(0.0);
        if (layer.width - width).abs() < 1e-9 && (layer.lsb - lsb).abs() < 1e-9 {
            return;
        }
        layer.width = width;
        layer.lsb = lsb;
        self.align_metric_keys();
        self.dirty = true;
    }

    /// Adds a straight-line rectangle as a new path.
    pub fn add_rectangle(&mut self, rune_id: u64, layer_id: u64, x: f64, y: f64, w: f64, h: f64) {
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.shapes.push(Shape::Path {
                path: RPath::rectangle(x, y, w, h),
            });
        }
        self.dirty = true;
    }

    pub fn add_ellipse(&mut self, rune_id: u64, layer_id: u64, cx: f64, cy: f64, rx: f64, ry: f64) {
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.shapes.push(Shape::Path {
                path: RPath::ellipse(cx, cy, rx, ry),
            });
        }
        self.dirty = true;
    }

    /// Adds an anchor to a layer and returns its index.
    pub fn add_anchor(&mut self, rune_id: u64, layer_id: u64, pos: P) -> Option<usize> {
        self.snapshot();
        let index = {
            let layer = self.layer_mut(rune_id, layer_id)?;
            layer.anchors.push(Anchor {
                name: String::new(),
                pos,
            });
            layer.anchors.len() - 1
        };
        self.dirty = true;
        Some(index)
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

    pub fn rename_anchor(&mut self, rune_id: u64, layer_id: u64, index: usize, name: &str) -> bool {
        let Some(layer) = self.layer_mut(rune_id, layer_id) else {
            return false;
        };
        let Some(anchor) = layer.anchors.get_mut(index) else {
            return false;
        };
        anchor.name = name.to_string();
        self.dirty = true;
        true
    }

    /// Adds a measurement guide to a layer and returns its index.
    pub fn add_guide(&mut self, rune_id: u64, layer_id: u64, guide: Guide) -> Option<usize> {
        self.snapshot();
        let index = {
            let layer = self.layer_mut(rune_id, layer_id)?;
            layer.guides.push(guide);
            layer.guides.len() - 1
        };
        self.dirty = true;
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

    /// Sets the coordinate a guide measures on, as one undo step.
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
        self.snapshot();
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

    /// Stores both metric keys of a rune and applies them immediately, all as
    /// one undo step. Invalid keys are kept so the UI can explain them.
    pub fn set_metric_keys(&mut self, rune_id: u64, width_key: &str, lsb_key: &str) -> bool {
        let Some(rune) = self.font.runes.iter().find(|rune| rune.id == rune_id) else {
            return false;
        };
        let width_key = width_key.trim();
        let lsb_key = lsb_key.trim();
        if rune.width_key == width_key && rune.lsb_key == lsb_key {
            return false;
        }
        self.snapshot();
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.width_key = width_key.to_string();
            rune.lsb_key = lsb_key.to_string();
        }
        self.font.apply_metric_keys();
        self.dirty = true;
        true
    }

    /// Re-applies every metric key after source metrics changed, as one undo
    /// step. Returns the report without creating history when nothing changed.
    pub fn apply_metric_keys(&mut self) -> crate::model::MetricKeyReport {
        let mut font = self.font.clone();
        let report = font.apply_metric_keys();
        if report.changed == 0 {
            return report;
        }
        self.snapshot();
        self.font = font;
        self.dirty = true;
        report
    }

    /// Adds, updates or removes a kerning entry as one undo step. A glyph pair
    /// that overrides a group pair is the exception; flags mark group names.
    pub fn set_kerning_entry(&mut self, entry: KerningPair) -> bool {
        let existing = self
            .font
            .kerning
            .iter()
            .find(|pair| {
                pair.left == entry.left
                    && pair.right == entry.right
                    && pair.left_is_group == entry.left_is_group
                    && pair.right_is_group == entry.right_is_group
            })
            .map(|pair| pair.value);
        let unchanged = match existing {
            Some(value) => (value - entry.value).abs() < 1e-9,
            None => entry.value == 0.0,
        };
        if unchanged {
            return false;
        }
        self.snapshot();
        self.font.set_kerning_entry(entry);
        self.dirty = true;
        true
    }

    pub fn remove_kerning_entry(&mut self, index: usize) -> bool {
        if index >= self.font.kerning.len() {
            return false;
        }
        self.snapshot();
        self.font.remove_kerning_at(index);
        self.dirty = true;
        true
    }

    /// Sets both kerning group names of a rune as one undo step.
    pub fn set_rune_groups(&mut self, rune_id: u64, left: &str, right: &str) -> bool {
        let Some(rune) = self.font.runes.iter().find(|rune| rune.id == rune_id) else {
            return false;
        };
        if rune.left_group == left && rune.right_group == right {
            return false;
        }
        self.snapshot();
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.left_group = left.to_string();
            rune.right_group = right.to_string();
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
        self.snapshot();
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
        self.snapshot();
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
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.visible = visible;
        }
        self.dirty = true;
        true
    }

    /// Replaces the given closed paths with the result of a boolean operation.
    /// Returns the result path indices, or `None` when the input is not valid.
    pub fn boolean_paths(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        shapes: &[usize],
        op: BooleanOp,
        before: SelectionSnapshot,
    ) -> Option<Vec<usize>> {
        let mut unique: Vec<usize> = Vec::new();
        for shape in shapes {
            if !unique.contains(shape) {
                unique.push(*shape);
            }
        }
        if unique.len() < 2 {
            return None;
        }
        let layer_state = self.layer(rune_id, layer_id)?;
        let mut paths = Vec::new();
        for index in &unique {
            match layer_state.shapes.get(*index) {
                Some(Shape::Path { path }) if path.closed && path.nodes.len() >= 3 => {
                    paths.push(path.clone());
                }
                _ => return None,
            }
        }

        let result = crate::boolean::combine(&paths, op, self.font.units_per_em);
        let insert_at = unique.iter().copied().min()?;
        self.snapshot_with_selection(before);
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
                Some(Shape::Path { path }) if path.closed && path.nodes.len() >= 3
            )
        });
        let candidates: Vec<usize> = if selected.is_empty() {
            layer
                .shapes
                .iter()
                .enumerate()
                .filter_map(|(index, shape)| match shape {
                    Shape::Path { path } if path.closed && path.nodes.len() >= 3 => Some(index),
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
                Some(Shape::Path { path }) => Some(path.clone()),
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

        self.snapshot_with_selection(before);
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

    pub fn remove_anchor(&mut self, rune_id: u64, layer_id: u64, index: usize) -> bool {
        let present = self
            .layer(rune_id, layer_id)
            .map(|layer| index < layer.anchors.len())
            .unwrap_or(false);
        if !present {
            return false;
        }
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.anchors.remove(index);
        }
        self.dirty = true;
        true
    }

    pub fn add_backup_layer(&mut self, rune_id: u64) -> Option<u64> {
        self.snapshot();
        let master = self.active_master;
        if !self
            .font
            .masters
            .iter()
            .enumerate()
            .any(|(i, _)| i == master)
        {
            return None;
        }
        let id = self.font.take_id();
        let rune = self.rune_mut(rune_id)?;
        let count = rune
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::Backup)
            .count();
        let mut layer = Layer::new_master(id, &format!("Backup {}", count + 1), master, 500.0);
        layer.kind = LayerKind::Backup;
        if let Some(master_layer) = rune.master_layer(master) {
            layer.width = master_layer.width;
            layer.lsb = master_layer.lsb;
            layer.shapes = master_layer.shapes.clone();
            layer.anchors = master_layer.anchors.clone();
        }
        rune.layers.push(layer);
        self.dirty = true;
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
        self.snapshot();
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.layers.retain(|l| l.id != layer_id);
        }
        self.dirty = true;
        true
    }

    /// Adds a color layer cloned from the active master layer. Color layers are
    /// exported as COLR/CPAL layers and can carry their own outlines.
    pub fn add_color_layer(&mut self, rune_id: u64) -> Option<u64> {
        let master = self.active_master;
        self.snapshot();
        let id = self.font.take_id();
        let rune = self.rune_mut(rune_id)?;
        let count = rune
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::Color)
            .count();
        let mut layer = Layer::new_master(id, &format!("Color {}", count + 1), master, 500.0);
        layer.kind = LayerKind::Color;
        layer.color = Some("#1ab84e".to_string());
        if let Some(master_layer) = rune.master_layer(master) {
            layer.width = master_layer.width;
            layer.lsb = master_layer.lsb;
            layer.shapes = master_layer.shapes.clone();
            layer.anchors = master_layer.anchors.clone();
            layer.hints = master_layer.hints.clone();
        }
        rune.layers.push(layer);
        self.dirty = true;
        Some(id)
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
        self.snapshot();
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
        self.snapshot();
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
        self.snapshot();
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
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.hints.remove(index);
        }
        self.dirty = true;
        true
    }

    /// Replaces the whole font after a plugin ran. The caller is responsible
    /// for closing editor tabs that referenced the previous font.
    pub fn replace_font(&mut self, font: Font) -> bool {
        if font.masters.is_empty() {
            return false;
        }
        if self.font == font {
            return false;
        }
        self.snapshot();
        self.active_master = 0;
        self.font = font;
        self.dirty = true;
        true
    }
}

/// `#RRGGBB` only, so COLR colors are deterministic and locale-independent.
pub fn valid_hex_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Appends the paths of `base`'s master layer, transformed into the parent
/// coordinate space. Returns `false` when the base is missing or the nesting
/// is too deep, so callers can leave the original component in place.
fn collect_component_paths(
    font: &Font,
    base: &str,
    master: usize,
    transform: crate::model::Affine,
    depth: usize,
    out: &mut Vec<RPath>,
) -> bool {
    if depth > 8 {
        return false;
    }
    let Some(rune) = font.rune_by_name(base) else {
        return false;
    };
    let Some(layer) = rune.master_layer(master) else {
        return false;
    };
    let mut paths = Vec::new();
    for shape in &layer.shapes {
        match shape {
            Shape::Path { path } => {
                let mut path = path.clone();
                if !transform.is_identity() {
                    path.transform(transform);
                }
                paths.push(path);
            }
            Shape::Component { component } => {
                let Some(resolved) = component.resolved_transform_in(font, layer, master) else {
                    return false;
                };
                if !collect_component_paths(
                    font,
                    &component.base,
                    master,
                    transform.mul(resolved),
                    depth + 1,
                    &mut paths,
                ) {
                    return false;
                }
            }
        }
    }
    out.extend(paths);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;
    use crate::model::{Affine, Component, Hint, HintAxis, Node};

    #[test]
    fn hints_and_color_layers_are_undoable_and_validated() {
        let mut doc = Document::new(build_demo_font());
        let rune = doc.rune_by_name_id("H");
        let layer = doc.active_layer_id(rune).unwrap();
        assert!(!doc.add_hint(
            rune,
            layer,
            Hint::new(HintAxis::Vertical, f64::NAN, 50.0)
        ));
        assert!(!doc.add_hint(
            rune,
            layer,
            Hint {
                axis: HintAxis::Vertical,
                position: 50.0,
                width: -1.0
            }
        ));
        assert!(doc.add_hint(rune, layer, Hint::new(HintAxis::Vertical, 50.0, 82.0)));
        assert_eq!(doc.layer(rune, layer).unwrap().hints.len(), 1);
        assert!(doc.update_hint(
            rune,
            layer,
            0,
            Hint::new(HintAxis::Vertical, 60.0, 82.0)
        ));
        assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 60.0);
        assert!(doc.undo());
        assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 50.0);
        assert!(doc.redo());
        assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 60.0);
        assert!(doc.remove_hint(rune, layer, 0));
        assert!(doc.layer(rune, layer).unwrap().hints.is_empty());

        let color = doc.add_color_layer(rune).expect("color layer");
        assert_eq!(doc.layer(rune, color).unwrap().kind, LayerKind::Color);
        assert!(!doc.set_layer_color(rune, color, "green"));
        assert!(doc.set_layer_color(rune, color, "#E04B4B"));
        assert_eq!(
            doc.layer(rune, color).unwrap().color.as_deref(),
            Some("#E04B4B")
        );
        assert!(doc.undo());
        assert_eq!(
            doc.layer(rune, color).unwrap().color.as_deref(),
            Some("#1ab84e")
        );
    }

    #[test]
    fn replacing_a_plugin_font_is_safe_and_undoable() {
        let mut doc = Document::new(build_demo_font());
        let old = doc.font.clone();
        let mut empty = old.clone();
        empty.masters.clear();
        assert!(!doc.replace_font(empty));
        let mut changed = old.clone();
        changed.family_name = "Plugin Sans".to_string();
        assert!(doc.replace_font(changed.clone()));
        assert_eq!(doc.font.family_name, "Plugin Sans");
        assert!(doc.undo());
        assert_eq!(doc.font, old);
        assert!(!doc.replace_font(doc.font.clone()));
    }

    #[test]
    fn undo_redo_restores_font() {
        let mut doc = Document::new(build_demo_font());
        let count = doc.font.runes.len();
        doc.add_rune("test", Some(0xE000));
        assert_eq!(doc.font.runes.len(), count + 1);
        assert!(doc.undo());
        assert_eq!(doc.font.runes.len(), count);
        assert!(doc.redo());
        assert_eq!(doc.font.runes.len(), count + 1);
    }

    #[test]
    fn adding_a_rune_assigns_unicode_metadata() {
        let mut doc = Document::new(build_demo_font());
        let vietnamese = doc.add_rune("vietnamese", Some(0x1EAD));
        let rune = doc.rune(vietnamese).unwrap();
        assert_eq!(rune.category, crate::model::Category::Letter);
        assert_eq!(rune.script, "Latin");

        let mark = doc.add_rune("acutecomb", Some(0x0301));
        let rune = doc.rune(mark).unwrap();
        assert_eq!(rune.category, crate::model::Category::Mark);
        assert!(rune.script.is_empty(), "shared marks have no script");

        let custom = doc.add_rune("custom", None);
        let rune = doc.rune(custom).unwrap();
        assert_eq!(rune.category, crate::model::Category::Other);
        assert_eq!(rune.script, "Custom");
    }

    #[test]
    fn duplicate_rune_is_unencoded() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.font.runes[0].id;
        let new_id = doc.duplicate_rune(id).unwrap();
        let copy = doc.rune(new_id).unwrap();
        assert!(copy.unicode.is_none());
        assert!(copy.name.contains(".001"));
    }

    #[test]
    fn copy_paste_renames() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("H");
        doc.copy_runes(&[id]);
        let pasted = doc.paste_runes();
        assert_eq!(pasted.len(), 1);
        assert_ne!(doc.rune(pasted[0]).unwrap().name, "H");
    }

    #[test]
    fn rect_and_ellipse_are_added() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.font.runes[0].id;
        let layer = doc.active_layer_id(id).unwrap();
        doc.add_rectangle(id, layer, 0.0, 0.0, 100.0, 100.0);
        doc.add_ellipse(id, layer, 200.0, 200.0, 50.0, 50.0);
        assert_eq!(doc.layer(id, layer).unwrap().shapes.len(), 2);
    }

    #[test]
    fn create_component_moves_paths_into_a_base_rune() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("n");
        let layer_id = doc.active_layer_id(id).unwrap();
        let before = match &doc.layer(id, layer_id).unwrap().shapes[0] {
            Shape::Path { path } => path.nodes.clone(),
            _ => panic!("expected a path"),
        };
        let rune_count = doc.font.runes.len();

        let (base, moved) = doc
            .create_component_from_selection(id, layer_id, &[(0, 0)])
            .unwrap();
        assert_eq!(moved, 1);
        assert_eq!(base, "n.part");
        assert_eq!(doc.font.runes.len(), rune_count + 1);
        let parent_layer = doc.layer(id, layer_id).unwrap();
        assert_eq!(parent_layer.shapes.len(), 1);
        let Shape::Component { component } = &parent_layer.shapes[0] else {
            panic!("selected path should become a component");
        };
        assert_eq!(component.base, base);
        assert!(component.transform.is_identity());

        let base_rune = doc.font.rune_by_name(&base).unwrap();
        assert!(!base_rune.export);
        let base_layer = base_rune.master_layer(0).unwrap();
        let Shape::Path { path } = &base_layer.shapes[0] else {
            panic!("base rune should contain the path");
        };
        assert_eq!(path.nodes, before);
        assert!(doc.dirty);

        assert!(doc.undo());
        assert!(doc.font.rune_by_name(&base).is_none());
        assert!(matches!(
            doc.layer(id, layer_id).unwrap().shapes[0],
            Shape::Path { .. }
        ));
        assert!(doc.redo());
        assert!(matches!(
            doc.layer(id, layer_id).unwrap().shapes[0],
            Shape::Component { .. }
        ));
    }

    #[test]
    fn create_component_groups_multiple_paths_at_the_first_slot() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("H");
        let layer_id = doc.active_layer_id(id).unwrap();
        assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 3);

        let (base, moved) = doc
            .create_component_from_selection(id, layer_id, &[(0, 0), (2, 0)])
            .unwrap();
        assert_eq!(moved, 2);
        let layer = doc.layer(id, layer_id).unwrap();
        assert_eq!(layer.shapes.len(), 2);
        assert!(matches!(layer.shapes[0], Shape::Component { .. }));
        assert!(matches!(layer.shapes[1], Shape::Path { .. }));
        let base_rune = doc.font.rune_by_name(&base).unwrap();
        assert_eq!(base_rune.master_layer(0).unwrap().shapes.len(), 2);
    }

    #[test]
    fn create_component_without_paths_is_a_clean_noop() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("colon");
        let layer_id = doc.active_layer_id(id).unwrap();
        assert!(doc
            .create_component_from_selection(id, layer_id, &[])
            .is_none());
        let rune_count = doc.font.runes.len();
        let undo_before = doc.undo.len();
        assert!(doc
            .create_component_from_selection(id, layer_id, &[(0, 0)])
            .is_none());
        assert_eq!(doc.font.runes.len(), rune_count);
        assert_eq!(doc.undo.len(), undo_before);
        assert!(!doc.dirty);
    }

    #[test]
    fn component_semantics_are_undoable_and_roundtrip_through_a_file() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("colon");
        let layer_id = doc.active_layer_id(id).unwrap();
        assert!(doc.set_component_semantics(
            id,
            layer_id,
            0,
            crate::model::ComponentSemantic::Corner,
            "corner",
            "top",
        ));
        let component = |doc: &Document| {
            let Shape::Component { component } = &doc.layer(id, layer_id).unwrap().shapes[0]
            else {
                panic!("colon starts with a component");
            };
            component.clone()
        };
        assert_eq!(
            component(&doc).semantic,
            crate::model::ComponentSemantic::Corner
        );
        assert_eq!(component(&doc).anchor, "corner");
        assert_eq!(component(&doc).parent_anchor, "top");
        assert!(!doc.set_component_semantics(
            id,
            layer_id,
            0,
            crate::model::ComponentSemantic::Corner,
            "corner",
            "top",
        ));

        assert!(doc.undo());
        assert_eq!(
            component(&doc).semantic,
            crate::model::ComponentSemantic::Plain
        );
        assert!(doc.redo());

        let dir = std::env::temp_dir().join("runes-component-semantics");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Semantics.runes");
        doc.save_as(&path).unwrap();
        let reopened = Document::open(&path).unwrap();
        let rune = reopened.font.rune_by_name("colon").unwrap();
        let layer = rune.master_layer(reopened.active_master).unwrap();
        let Shape::Component { component } = &layer.shapes[0] else {
            panic!("component missing after reload");
        };
        assert_eq!(
            component.semantic,
            crate::model::ComponentSemantic::Corner
        );
        assert_eq!(component.anchor, "corner");
        assert_eq!(component.parent_anchor, "top");

        // A project written before the semantic fields existed must load as
        // plain components instead of failing.
        fn strip_semantics(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::Object(map) => {
                    map.remove("semantic");
                    map.remove("anchor");
                    map.remove("parentAnchor");
                    for value in map.values_mut() {
                        strip_semantics(value);
                    }
                }
                serde_json::Value::Array(values) => {
                    for value in values {
                        strip_semantics(value);
                    }
                }
                _ => {}
            }
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        strip_semantics(&mut value);
        let legacy_path = dir.join("Legacy.runes");
        std::fs::write(&legacy_path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        let legacy = Document::open(&legacy_path).unwrap();
        let rune = legacy.font.rune_by_name("colon").unwrap();
        let layer = rune.master_layer(legacy.active_master).unwrap();
        let Shape::Component { component } = &layer.shapes[0] else {
            panic!("legacy component missing");
        };
        assert_eq!(
            component.semantic,
            crate::model::ComponentSemantic::Plain
        );
        assert!(component.anchor.is_empty());
        assert!(component.parent_anchor.is_empty());

        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(legacy_path);
    }

    #[test]
    fn decompose_resolves_cap_components_without_distortion() {
        let mut font = Font::new("Cap Test");
        let mut base = Rune::new(font.take_id(), "cap", None);
        let mut base_layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
        base_layer.shapes = vec![Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
        }];
        base_layer.anchors.push(Anchor {
            name: "cap".to_string(),
            pos: P::new(50.0, 50.0),
        });
        base.layers.push(base_layer);
        font.runes.push(base);

        let mut rune = Rune::new(font.take_id(), "capped", None);
        let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
        layer.shapes = vec![Shape::Component {
            component: Component {
                base: "cap".to_string(),
                transform: Affine::scale(2.0, 1.0),
                semantic: crate::model::ComponentSemantic::Cap,
                anchor: "cap".to_string(),
                ..Component::default()
            },
        }];
        rune.layers.push(layer);
        let rune_id = rune.id;
        let layer_id = rune.layers[0].id;
        font.runes.push(rune);

        let mut doc = Document::new(font);
        assert_eq!(doc.decompose_components(rune_id, layer_id), 1);
        let Shape::Path { path } = &doc.layer(rune_id, layer_id).unwrap().shapes[0] else {
            panic!("cap component should decompose into a path");
        };
        let (min, max) = path.bbox().unwrap();
        let width = max.x - min.x;
        let height = max.y - min.y;
        assert!(
            (width - height).abs() < 0.01,
            "cap decomposed with distortion: {width} x {height}"
        );
    }

    #[test]
    fn decompose_expands_components_in_place() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.rune_by_name_id("colon");
        let layer_id = doc.active_layer_id(id).unwrap();
        assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 2);

        assert_eq!(doc.decompose_components(id, layer_id), 2);
        let layer = doc.layer(id, layer_id).unwrap();
        assert_eq!(layer.shapes.len(), 2);
        let mut positions = Vec::new();
        for shape in &layer.shapes {
            let Shape::Path { path } = shape else {
                panic!("component should become a path");
            };
            positions.push(path.nodes[0].pos);
        }
        assert_eq!(positions[0], P::new(60.0, 0.0));
        assert_eq!(positions[1], P::new(60.0, 260.0));
        assert!(doc.dirty);

        assert!(doc.undo());
        assert!(matches!(
            doc.layer(id, layer_id).unwrap().shapes[0],
            Shape::Component { .. }
        ));
        assert!(doc.redo());
        assert!(matches!(
            doc.layer(id, layer_id).unwrap().shapes[0],
            Shape::Path { .. }
        ));
    }

    #[test]
    fn decompose_nested_components_composes_transforms() {
        let mut font = build_demo_font();
        let mut rune = Rune::new(font.take_id(), "nested", None);
        let layer_id = font.take_id();
        let mut layer = Layer::new_master(layer_id, &font.masters[0].name, 0, 500.0);
        layer.shapes = vec![Shape::Component {
            component: Component {
                base: "period".to_string(),
                transform: Affine::translate(0.0, 260.0),
                ..Component::default()
            },
        }];
        rune.layers.push(layer);
        font.runes.push(rune);

        let mut paths = Vec::new();
        assert!(collect_component_paths(
            &font,
            "nested",
            0,
            Affine::translate(100.0, 0.0),
            0,
            &mut paths,
        ));
        assert_eq!(paths.len(), 1);
        let (min, max) = paths[0].bbox().unwrap();
        assert_eq!(min, P::new(160.0, 260.0));
        assert_eq!(max, P::new(242.0, 342.0));
    }

    #[test]
    fn decompose_missing_base_is_a_clean_noop() {
        let mut doc = Document::new(build_demo_font());
        let id = doc.add_rune("orphan", None);
        let layer_id = doc.active_layer_id(id).unwrap();
        {
            let layer = doc.layer_mut(id, layer_id).unwrap();
            layer.shapes = vec![
                Shape::Component {
                    component: Component {
                        base: "does-not-exist".to_string(),
                        transform: Affine::IDENTITY,
                        ..Component::default()
                    },
                },
                Shape::Path {
                    path: RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(10.0, 0.0)], false),
                },
            ];
        }
        doc.save_as(&std::env::temp_dir().join("runes-orphan.runes"))
            .unwrap();
        let undo_before = doc.undo.len();
        assert_eq!(doc.decompose_components(id, layer_id), 0);
        assert_eq!(doc.undo.len(), undo_before);
        assert!(!doc.dirty);
        assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 2);
    }

    #[test]
    fn save_and_reload() {
        let dir = std::env::temp_dir().join("runes-test-save");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("Roundtrip.runes");
        let mut doc = Document::new(build_demo_font());
        doc.save_as(&path).unwrap();
        let reopened = Document::open(&path).unwrap();
        assert_eq!(reopened.font.runes.len(), doc.font.runes.len());
        assert_eq!(reopened.font.family_name, "Runes Test");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn complete_document_state_roundtrips_through_a_real_file() {
        let dir = std::env::temp_dir().join("runes-complete-roundtrip");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Complete.runes");
        let mut font = build_demo_font();
        font.family_name = "Roundtrip Sans".to_string();
        font.units_per_em = 2048.0;
        font.version_major = 2;
        font.version_minor = 3;
        font.copyright = "Copyright".to_string();
        font.designer = "Designer".to_string();
        font.designer_url = "https://example.test".to_string();
        font.license = "OFL".to_string();
        font.note = "Roundtrip note".to_string();
        font.creation_date = "2026-01-02".to_string();
        font.grid.spacing = 64.0;
        font.grid.subdivision = 8;
        font.custom_parameters.push(crate::model::CustomParameter {
            name: "vendorID".to_string(),
            value: "RNES".to_string(),
        });
        font.export_settings.family_name = "Export Sans".to_string();
        font.export_settings.style_name = "Book".to_string();
        font.export_settings.include_metadata = false;
        font.export_settings.decimals = 3;
        font.features.push(crate::model::FontFeature {
            tag: "liga".to_string(),
            code: "sub f i by fi;".to_string(),
        });
        let axis = font.add_custom_axis();
        font.axes.custom[axis].tag = "opsz".to_string();
        font.axes.custom[axis].name = "Optical size".to_string();
        font.axes.custom[axis].min = 8.0;
        font.axes.custom[axis].default = 12.0;
        font.axes.custom[axis].max = 144.0;
        font.masters[0].custom_axis_values[axis] = 12.0;
        let bold = font.duplicate_master(0).expect("second master");
        font.masters[bold].name = "Bold".to_string();
        font.masters[bold].weight = 700.0;
        font.masters[bold].ascender = 900.0;
        font.masters[bold].custom_axis_values[axis] = 72.0;
        let instance = font.add_instance();
        font.instances[instance].name = "Display".to_string();
        font.instances[instance].weight = 700.0;
        font.instances[instance].axes[axis] = 72.0;
        font.normalize_variable_space();

        let a_id = font.rune_by_name("A").expect("A").id;
        let color_id = font.take_id();
        let a = font.runes.iter_mut().find(|rune| rune.id == a_id).unwrap();
        a.unicode = Some(65);
        a.category = crate::model::Category::Letter;
        a.script = "Latin".to_string();
        a.sub_category = "Uppercase".to_string();
        a.export = false;
        a.color = crate::model::RuneColor::Blue;
        a.tags = vec!["display".to_string(), "caps".to_string()];
        a.note = "A note".to_string();
        a.production_name = "A.prod".to_string();
        a.left_group = "Left".to_string();
        a.right_group = "Right".to_string();
        a.width_key = "=H+20".to_string();
        a.lsb_key = "=H".to_string();
        a.locked = true;
        let layer = a.master_layer_mut(0).expect("A master layer");
        layer.name = "Display master".to_string();
        layer.width = 777.0;
        layer.lsb = 33.0;
        layer.visible = false;
        layer.locked = true;
        layer.mask = true;
        layer.hints.push(Hint::new(HintAxis::Horizontal, 700.0, 80.0));
        layer.guides.push(crate::model::Guide::vertical(10.0));
        layer.anchors.push(Anchor {
            name: "top".to_string(),
            pos: P::new(250.0, 700.0),
        });
        let mut background = crate::model::BackgroundImage::new("reference.png");
        background.x = 12.0;
        background.y = 34.0;
        background.scale = 2.0;
        background.opacity = 0.5;
        background.visible = false;
        layer.background = Some(background);

        let mut color_layer = Layer::new_master(color_id, "Fill", 0, 500.0);
        color_layer.kind = LayerKind::Color;
        color_layer.color = Some("#e04b4b".to_string());
        a.layers.push(color_layer);

        font.kerning.clear();
        font.kerning.push(KerningPair::glyph("A", "V", -80.0));
        font.kerning.push(KerningPair::group_pair("Left", "Right", -40.0));

        let mut doc = Document::new(font.clone());
        doc.active_master = bold;
        doc.save_as(&path).expect("complete document saves");
        assert!(!doc.dirty);
        assert_eq!(doc.path.as_deref(), Some(path.as_path()));
        assert!(doc.title().starts_with("Complete.runes"));
        assert!(!doc.title().contains('•'));

        let reopened = Document::open(&path).expect("complete document reopens");
        assert_eq!(reopened.font, font);
        assert_eq!(reopened.active_master, bold);
        assert_eq!(reopened.path.as_deref(), Some(path.as_path()));
        assert!(!reopened.dirty);
        let a = reopened.font.rune_by_name("A").unwrap();
        assert_eq!(a.tags, vec!["display", "caps"]);
        assert_eq!(a.width_key, "=H+20");
        assert_eq!(a.master_layer(0).unwrap().hints.len(), 1);
        assert_eq!(a.master_layer(0).unwrap().guides.len(), 1);
        assert_eq!(a.master_layer(0).unwrap().anchors[0].name, "top");
        assert!(a.master_layer(0).unwrap().background.is_some());
        assert!(a.layers.iter().any(|layer| layer.kind == LayerKind::Color));
        assert_eq!(reopened.font.kerning.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn project_title_marks_unsaved_changes_and_uses_the_file_name() {
        let mut doc = Document::new(build_demo_font());
        assert_eq!(doc.title(), "Runes Test — Runes");
        doc.dirty = true;
        assert_eq!(doc.title(), "Runes Test • — Runes");
        doc.path = Some(PathBuf::from("C:/work/My Font.runes"));
        assert_eq!(doc.title(), "My Font.runes • — Runes");
    }

    #[test]
    fn file_errors_cover_missing_damaged_wrong_and_future_files() {
        let dir = std::env::temp_dir().join("runes-file-errors");
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.runes");
        assert!(matches!(
            Document::open(&missing).err().expect("missing file error").kind,
            FileErrorKind::Read
        ));

        let damaged = dir.join("damaged.runes");
        std::fs::write(&damaged, "{\"format\":\"runes-document").unwrap();
        assert!(matches!(
            Document::open(&damaged).err().expect("damaged file error").kind,
            FileErrorKind::Damaged(_)
        ));

        let wrong = dir.join("wrong.runes");
        std::fs::write(&wrong, "{\"format\":\"other\",\"format_version\":4}").unwrap();
        assert!(matches!(
            Document::open(&wrong).err().expect("wrong format error").kind,
            FileErrorKind::WrongFormat
        ));

        let future = dir.join("future.runes");
        std::fs::write(&future, "{\"format\":\"runes-document\",\"format_version\":99}").unwrap();
        let future_error = Document::open(&future).err().expect("future version error");
        assert!(matches!(
            future_error.kind,
            FileErrorKind::FutureVersion(99)
        ));
        assert!(future_error.message().contains("99"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_save_keeps_the_previous_path_and_dirty_state() {
        let dir = std::env::temp_dir().join("runes-save-failure");
        std::fs::create_dir_all(&dir).unwrap();
        let destination = dir.join("not-a-file");
        std::fs::create_dir_all(&destination).unwrap();
        let mut doc = Document::new(build_demo_font());
        doc.dirty = true;
        let error = doc.save_as(&destination).err().expect("write error");
        assert!(matches!(error.kind, FileErrorKind::Write));
        assert!(doc.path.is_none());
        assert!(doc.dirty);
        assert!(!destination.with_extension("runes.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_reported_without_panicking() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join("runes-unreadable");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("private.runes");
        let mut doc = Document::new(build_demo_font());
        doc.save_as(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        let error = Document::open(&path).err().expect("unreadable file error");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(matches!(error.kind, FileErrorKind::Read));
        let _ = std::fs::remove_dir_all(dir);
    }

    impl Document {
        fn rune_by_name_id(&self, name: &str) -> u64 {
            self.font.rune_by_name(name).unwrap().id
        }
    }
    fn strip_mask_fields(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("mask");
                for child in map.values_mut() {
                    strip_mask_fields(child);
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    strip_mask_fields(child);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn documents_without_mask_fields_load_and_save_again() {
        let dir = std::env::temp_dir().join("runes-mask-legacy");
        std::fs::create_dir_all(&dir).unwrap();
        let current = dir.join("current.runes");
        let mut doc = Document::new(build_demo_font());
        doc.save_as(&current).unwrap();

        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&current).unwrap()).unwrap();
        strip_mask_fields(&mut value);
        let old_path = dir.join("old.runes");
        std::fs::write(&old_path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

        let mut opened = Document::open(&old_path).expect("old document loads");
        assert!(
            opened
                .font
                .runes
                .iter()
                .flat_map(|r| r.layers.iter())
                .all(|l| !l.mask),
            "missing mask fields default to false"
        );
        let resaved = dir.join("resaved.runes");
        opened.save_as(&resaved).expect("old document saves");
        let again = Document::open(&resaved).expect("resaved document loads");
        assert_eq!(again.font.runes.len(), opened.font.runes.len());
    }

    #[test]
    fn boolean_paths_replace_shapes_and_restore_selection_on_undo() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
        doc.add_rectangle(rune_id, layer_id, 50.0, 50.0, 100.0, 100.0);
        let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
        let first = count - 2;
        let second = count - 1;
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(first, 0), (second, 2)],
        };
        let result = doc
            .boolean_paths(
                rune_id,
                layer_id,
                &[first, second],
                BooleanOp::Union,
                before.clone(),
            )
            .expect("valid boolean input");
        assert_eq!(result.len(), 1);
        assert_eq!(
            doc.layer(rune_id, layer_id).unwrap().shapes.len(),
            count - 1
        );
        assert!(doc.dirty);

        let after = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: result.iter().map(|index| (*index, 0)).collect(),
        };
        let restored = doc
            .undo_with_selection(Some(after.clone()))
            .expect("undo works")
            .expect("recorded selection");
        assert_eq!(restored, before);
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);

        let redone = doc.redo_with_selection(Some(before)).expect("redo works");
        assert_eq!(redone, Some(after));

        assert_eq!(
            doc.layer(rune_id, layer_id).unwrap().shapes.len(),
            count - 1
        );
    }

    #[test]
    fn an_empty_boolean_result_can_be_undone_with_its_selection() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.rune_by_name("period").unwrap().id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
        doc.add_rectangle(rune_id, layer_id, -50.0, -50.0, 1000.0, 1200.0);
        let outer = doc.layer(rune_id, layer_id).unwrap().shapes.len() - 1;
        let selected = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(0, 0), (outer, 0)],
        };
        let result = doc
            .boolean_paths(
                rune_id,
                layer_id,
                &[0, outer],
                BooleanOp::Subtract,
                selected.clone(),
            )
            .expect("valid boolean input");
        assert!(result.is_empty());
        assert!(doc.layer(rune_id, layer_id).unwrap().shapes.is_empty());
        let restored = doc
            .undo_with_selection(Some(SelectionSnapshot {
                rune_id,
                layer_id,
                paths: vec![],
            }))
            .expect("undo works")
            .expect("selection restored");
        assert_eq!(restored, selected);
        assert_eq!(
            doc.layer(rune_id, layer_id).unwrap().shapes.len(),
            count + 1
        );
    }

    #[test]
    fn fit_curve_commits_once_and_undo_restores_the_selection() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.rune_by_name_id("A");
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        let font_before = doc.font.clone();
        let selection = vec![(0, 0), (0, 1)];
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.clone(),
        };

        let changed = doc.fit_curve(rune_id, layer_id, &selection, before.clone());
        assert_eq!(changed, 1);
        assert!(doc.dirty);
        match &doc.layer(rune_id, layer_id).unwrap().shapes[0] {
            Shape::Path { path } => {
                assert!(!path.nodes[0].hout.is_zero());
                assert!(!path.nodes[1].hin.is_zero());
                assert_eq!(
                    path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
                    match &font_before.runes.iter().find(|r| r.id == rune_id).unwrap()
                        .master_layer(0)
                        .unwrap()
                        .shapes[0]
                    {
                        Shape::Path { path } => path
                            .nodes
                            .iter()
                            .map(|node| node.pos)
                            .collect::<Vec<_>>(),
                        _ => panic!("expected a path"),
                    },
                    "positions are preserved"
                );
            }
            _ => panic!("expected a path"),
        }

        let restored = doc
            .undo_with_selection(Some(SelectionSnapshot {
                rune_id,
                layer_id,
                paths: selection.clone(),
            }))
            .expect("undo works")
            .expect("recorded selection");
        assert_eq!(restored, before);
        assert_eq!(doc.font, font_before);
    }

    #[test]
    fn fit_curve_noop_keeps_the_history_clean() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        if let Some(layer) = doc.layer_mut(rune_id, layer_id) {
            layer.shapes.push(Shape::Path {
                path: RPath::new(
                    vec![
                        Node::corner(0.0, 0.0),
                        Node::corner(50.0, 0.0),
                        Node::corner(100.0, 0.0),
                    ],
                    false,
                ),
            });
        }
        doc.dirty = false;
        let font_before = doc.font.clone();
        let undo_before = doc.undo.len();
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(0, 0), (0, 1), (0, 2)],
        };
        let selection = before.paths.clone();
        assert_eq!(doc.fit_curve(rune_id, layer_id, &selection, before), 0);
        assert_eq!(doc.font, font_before);
        assert!(!doc.dirty);
        assert_eq!(doc.undo.len(), undo_before);
    }

    #[test]
    fn reverse_direction_reverses_selected_contours_once_and_undo_restores_selection() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.rune_by_name_id("A");
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        let font_before = doc.font.clone();
        let (outer_nodes, counter_nodes) = match &doc.layer(rune_id, layer_id).unwrap().shapes[..] {
            [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
                (outer.nodes.len(), counter.nodes.len())
            }
            _ => panic!("demo A has an outline and a counter"),
        };
        let mut selection: Vec<(usize, usize)> =
            (0..outer_nodes).map(|node| (0, node)).collect();
        selection.extend((0..counter_nodes).map(|node| (1, node)));
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.clone(),
        };
        let areas_before: Vec<f64> = match &doc.layer(rune_id, layer_id).unwrap().shapes[..] {
            [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
                vec![outer.signed_area(), counter.signed_area()]
            }
            _ => panic!("demo A has an outline and a counter"),
        };
        let start = match &doc.layer(rune_id, layer_id).unwrap().shapes[0] {
            Shape::Path { path } => path.nodes[0].pos,
            _ => panic!("outer path"),
        };
        let undo_before = doc.undo.len();

        let (count, new_selection) = doc
            .reverse_path_directions(rune_id, layer_id, &selection, before.clone())
            .expect("both contours reverse");
        assert_eq!(count, 2);
        assert_eq!(doc.undo.len(), undo_before + 1, "one history entry");
        assert!(doc.dirty);
        let font_after = doc.font.clone();
        let layer = doc.layer(rune_id, layer_id).unwrap();
        match &layer.shapes[..] {
            [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
                assert!(outer.closed && counter.closed);
                assert_eq!(outer.nodes.len(), outer_nodes);
                assert_eq!(counter.nodes.len(), counter_nodes);
                assert_eq!(outer.nodes[0].pos, start, "the start node stays put");
                assert!(outer.signed_area() * areas_before[0] < 0.0);
                assert!(counter.signed_area() * areas_before[1] < 0.0);
                assert!(
                    outer.signed_area() * counter.signed_area() < 0.0,
                    "outline and counter keep their relative orientation"
                );
            }
            _ => panic!("both contours remain paths"),
        }
        let mut expected = vec![(0, 0)];
        expected.extend((1..outer_nodes).rev().map(|node| (0, node)));
        expected.push((1, 0));
        expected.extend((1..counter_nodes).rev().map(|node| (1, node)));
        assert_eq!(new_selection, expected, "the same nodes stay selected");

        let restored = doc
            .undo_with_selection(Some(SelectionSnapshot {
                rune_id,
                layer_id,
                paths: new_selection.clone(),
            }))
            .expect("undo works")
            .expect("recorded selection");
        assert_eq!(restored, before);
        assert_eq!(doc.font, font_before);

        let redone = doc
            .redo_with_selection(Some(before.clone()))
            .expect("redo works")
            .expect("recorded selection");
        assert_eq!(redone.paths, new_selection);
        assert_eq!(doc.font, font_after);
    }

    #[test]
    fn reverse_direction_noop_keeps_history_and_dirty_clean() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        if let Some(layer) = doc.layer_mut(rune_id, layer_id) {
            layer.shapes.push(Shape::Path {
                path: RPath::new(vec![Node::corner(0.0, 0.0)], false),
            });
        }
        doc.dirty = false;
        let font_before = doc.font.clone();
        let undo_before = doc.undo.len();
        let index = doc.layer(rune_id, layer_id).unwrap().shapes.len() - 1;
        let selection = vec![(index, 0)];
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.clone(),
        };
        assert!(
            doc.reverse_path_directions(rune_id, layer_id, &selection, before.clone())
                .is_none()
        );
        assert_eq!(doc.font, font_before);
        assert!(!doc.dirty);
        assert_eq!(doc.undo.len(), undo_before);

        let empty = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: Vec::new(),
        };
        assert!(doc
            .reverse_path_directions(rune_id, layer_id, &[], empty)
            .is_none());
        assert_eq!(doc.font, font_before);
        assert_eq!(doc.undo.len(), undo_before);
    }

    #[test]
    fn remove_overlap_merges_only_interacting_paths_and_undo_restores_selection() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
        doc.add_rectangle(rune_id, layer_id, 50.0, 50.0, 100.0, 100.0);
        doc.add_rectangle(rune_id, layer_id, 500.0, 0.0, 40.0, 40.0);
        let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
        let isolated = count - 1;
        let isolated_shape = doc.layer(rune_id, layer_id).unwrap().shapes[isolated].clone();
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(0, 0), (1, 0), (isolated, 0)],
        };

        let result = doc
            .remove_overlap(rune_id, layer_id, &[0, 1, isolated], before.clone())
            .expect("overlapping paths are cleaned");
        let layer = doc.layer(rune_id, layer_id).unwrap();
        assert_eq!(layer.shapes.len(), count - 1, "two paths become one");
        assert_eq!(result.len(), 1);
        match &layer.shapes[result[0]] {
            Shape::Path { path } => {
                let (min, max) = path.bbox().unwrap();
                assert_eq!((min.x, min.y), (0.0, 0.0));
                assert_eq!((max.x, max.y), (150.0, 150.0));
            }
            _ => panic!("the result is a path"),
        }
        assert_eq!(
            layer.shapes.last(),
            Some(&isolated_shape),
            "a path without overlaps keeps its nodes exactly"
        );
        assert!(doc.dirty);

        let after = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: result.iter().map(|index| (*index, 0)).collect(),
        };
        let restored = doc
            .undo_with_selection(Some(after))
            .expect("undo works")
            .expect("recorded selection");
        assert_eq!(restored, before);
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);
    }

    #[test]
    fn remove_overlap_preserves_counters_and_can_be_undone() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
        doc.add_rectangle(rune_id, layer_id, 25.0, 25.0, 50.0, 50.0);
        if let Some(Shape::Path { path }) =
            doc.layer_mut(rune_id, layer_id).unwrap().shapes.get_mut(1)
        {
            path.reverse();
        }
        let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(0, 0), (1, 0)],
        };

        let result = doc
            .remove_overlap(rune_id, layer_id, &[], before.clone())
            .expect("the whole layer is cleaned without a selection");
        assert_eq!(result.len(), 2, "outer plus counter");
        let layer = doc.layer(rune_id, layer_id).unwrap();
        let net: f64 = result
            .iter()
            .filter_map(|index| match layer.shapes.get(*index) {
                Some(Shape::Path { path }) => Some(path.signed_area()),
                _ => None,
            })
            .sum::<f64>()
            .abs();
        assert!((net - 7500.0).abs() < 1.0, "counter stays empty: {net}");

        let restored = doc
            .undo_with_selection(None)
            .expect("undo works")
            .expect("recorded selection");
        assert_eq!(restored, before);
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);
    }

    #[test]
    fn remove_overlap_without_overlaps_leaves_the_document_clean() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
        doc.add_rectangle(rune_id, layer_id, 300.0, 0.0, 100.0, 100.0);
        let font_before = doc.font.clone();
        doc.dirty = false;
        let before = SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![(0, 0)],
        };
        assert!(doc.remove_overlap(rune_id, layer_id, &[], before).is_none());
        assert_eq!(doc.font, font_before, "nothing changed");
        assert!(!doc.dirty, "nothing to merge means no history step");
    }

    #[test]
    fn kerning_edits_are_undo_steps_and_persist() {
        let mut doc = Document::new(build_demo_font());
        let left_id = doc.font.rune_by_name("T").unwrap().id;
        let right_id = doc.font.rune_by_name("o").unwrap().id;
        let before = doc.font.kerning.clone();

        assert!(doc.set_kerning_entry(KerningPair::glyph("T", "o", -75.0)));
        assert_eq!(doc.font.kerning_value("T", "o"), -75.0);
        assert!(doc.dirty);
        assert!(!doc.set_kerning_entry(KerningPair::glyph("T", "o", -75.0)));
        assert!(doc.undo());
        assert_eq!(doc.font.kerning, before);

        assert!(doc.set_rune_groups(left_id, "Round", ""));
        assert!(doc.set_rune_groups(right_id, "", "Round"));
        assert_eq!(
            doc.font.runes.iter().find(|r| r.id == left_id).unwrap().left_group,
            "Round"
        );
        assert!(doc.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0)));
        assert_eq!(
            doc.font.kerning_value("T", "o"),
            -60.0,
            "the demo exception still wins over the group"
        );
        assert!(doc.set_kerning_entry(KerningPair::glyph("T", "o", 0.0)));
        assert_eq!(doc.font.kerning_value("T", "o"), -40.0);

        let group_index = doc
            .font
            .kerning
            .iter()
            .position(|pair| pair.is_group())
            .unwrap();
        assert!(doc.remove_kerning_entry(group_index));
        assert!(doc.font.kerning.iter().all(|pair| !pair.is_group()));
        assert!(doc.undo());
        assert_eq!(doc.font.kerning_value("T", "o"), -40.0);

        let json = serde_json::to_string(&doc.font).unwrap();
        let font: Font = serde_json::from_str(&json).unwrap();
        assert!(font.kerning.iter().any(|pair| pair.is_group()));
        assert_eq!(font.kerning_value("T", "o"), -40.0);
    }

    #[test]
    fn guides_add_move_lock_remove_and_persist() {
        let mut doc = Document::new(build_demo_font());
        let rune_id = doc.font.runes[0].id;
        let layer_id = doc.active_layer_id(rune_id).unwrap();
        doc.dirty = false;

        let index = doc
            .add_guide(rune_id, layer_id, Guide::horizontal(500.0))
            .expect("guide added");
        assert_eq!(index, 0);
        assert!(doc.dirty);
        assert_eq!(doc.undo.len(), 1, "adding a guide is one undo step");

        assert!(doc.move_guide(rune_id, layer_id, index, P::new(0.0, 620.0)));
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 620.0);
        assert_eq!(doc.undo.len(), 1, "dragging stays inside one step");

        doc.layer_mut(rune_id, layer_id).unwrap().guides[0].locked = true;
        assert!(!doc.move_guide(rune_id, layer_id, index, P::new(0.0, 700.0)));
        assert!(!doc.set_guide_position(rune_id, layer_id, index, 700.0));
        doc.layer_mut(rune_id, layer_id).unwrap().guides[0].locked = false;

        assert!(doc.set_guide_position(rune_id, layer_id, index, 540.0));
        assert_eq!(doc.undo.len(), 2);
        assert!(!doc.set_guide_position(rune_id, layer_id, index, 540.0));
        assert_eq!(doc.undo.len(), 2, "an unchanged value adds no history");

        assert!(doc.undo());
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 620.0);
        assert!(doc.redo());
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 540.0);

        assert!(doc.remove_guide(rune_id, layer_id, index));
        assert!(doc.layer(rune_id, layer_id).unwrap().guides.is_empty());
        assert!(doc.undo());
        assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides.len(), 1);

        // Guides are part of the layer JSON and survive a save/load roundtrip.
        let json = serde_json::to_string(&doc.font).expect("serialize font");
        let font: Font = serde_json::from_str(&json).expect("deserialize font");
        let rune = font.runes.iter().find(|r| r.id == rune_id).unwrap();
        let layer = rune.master_layer(0).unwrap();
        assert_eq!(layer.guides.len(), 1);
        assert_eq!(layer.guides[0].axis, GuideAxis::Horizontal);
        assert_eq!(layer.guides[0].pos.y, 540.0);
    }

    #[test]
    fn metric_keys_apply_immediately_as_one_undo_step() {
        let mut doc = Document::new(build_demo_font());
        let a_id = doc.rune_by_name_id("A");
        let h_id = doc.rune_by_name_id("H");
        if let Some(h) = doc.rune_mut(h_id) {
            for layer in &mut h.layers {
                if layer.kind == LayerKind::Master {
                    layer.lsb = 40.0;
                }
            }
        }
        assert!(doc.set_metric_keys(a_id, "=I", "=H"));
        let a = doc.rune(a_id).unwrap();
        assert_eq!(a.master_layer(0).unwrap().width, 182.0);
        assert_eq!(a.master_layer(0).unwrap().lsb, 40.0);
        assert_eq!(a.width_key, "=I");
        assert_eq!(a.lsb_key, "=H");
        assert!(doc.dirty);

        assert!(doc.undo());
        let a = doc.rune(a_id).unwrap();
        assert_eq!(a.master_layer(0).unwrap().width, 600.0);
        assert_eq!(a.master_layer(0).unwrap().lsb, 0.0);
        assert!(a.width_key.is_empty() && a.lsb_key.is_empty());

        assert!(doc.redo());
        let a = doc.rune(a_id).unwrap();
        assert_eq!(a.master_layer(0).unwrap().width, 182.0);
        assert_eq!(a.master_layer(0).unwrap().lsb, 40.0);

        assert!(!doc.set_metric_keys(a_id, "=I", "=H"), "unchanged keys are a no-op");
    }

    #[test]
    fn vertical_metric_edits_are_dirty_and_one_undo_step() {
        use crate::model::VerticalMetric;
        let mut doc = Document::new(build_demo_font());
        let before = doc.font.masters[0].ascender;
        doc.snapshot();
        assert!(doc.set_vertical_metric(0, VerticalMetric::Ascender, before + 42.0));
        assert_eq!(doc.font.masters[0].ascender, before + 42.0);
        assert!(doc.dirty);
        assert!(!doc.set_vertical_metric(0, VerticalMetric::Ascender, before + 42.0));

        assert!(doc.undo());
        assert_eq!(doc.font.masters[0].ascender, before);
        assert!(doc.redo());
        assert_eq!(doc.font.masters[0].ascender, before + 42.0);
    }

    #[test]
    fn editing_a_source_metric_keeps_keyed_runes_aligned() {
        let mut doc = Document::new(build_demo_font());
        let a_id = doc.rune_by_name_id("A");
        let h_id = doc.rune_by_name_id("H");
        let h_layer = doc.active_layer_id(h_id).unwrap();
        assert!(doc.set_metric_keys(a_id, "=H", "=H"));
        assert_eq!(doc.rune(a_id).unwrap().master_layer(0).unwrap().width, 580.0);

        doc.set_metrics(h_id, h_layer, 700.0, 60.0);
        let a = doc.rune(a_id).unwrap().master_layer(0).unwrap();
        assert_eq!(a.width, 700.0, "width follows the edited source");
        assert_eq!(a.lsb, 60.0, "lsb follows the edited source");

        doc.set_width(h_id, h_layer, 640.0);
        assert_eq!(doc.rune(a_id).unwrap().master_layer(0).unwrap().width, 640.0);
    }

    #[test]
    fn reapplying_metric_keys_uses_one_undo_step_and_notifies_changes() {
        let mut doc = Document::new(build_demo_font());
        let a_id = doc.rune_by_name_id("A");
        let h_id = doc.rune_by_name_id("H");
        assert!(doc.set_metric_keys(a_id, "=H", ""));
        let a = doc.rune(a_id).unwrap();
        assert_eq!(a.master_layer(0).unwrap().width, 580.0);

        // Editing the source directly, as another action would, leaves A stale.
        if let Some(h) = doc.rune_mut(h_id) {
            h.master_layer_mut(0).unwrap().width = 500.0;
        }
        let report = doc.apply_metric_keys();
        assert_eq!(report.changed, 1);
        assert_eq!(doc.rune(a_id).unwrap().master_layer(0).unwrap().width, 500.0);

        assert_eq!(doc.apply_metric_keys().changed, 0, "already aligned");
        assert!(doc.undo());
        assert_eq!(
            doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
            580.0,
            "the no-op apply added no history of its own"
        );
        assert!(doc.undo());
        assert_eq!(doc.rune(a_id).unwrap().master_layer(0).unwrap().width, 600.0);
    }
}

impl Document {
    /// Deletes selected nodes. Paths left with fewer than two nodes are removed.
    pub fn delete_nodes(&mut self, rune_id: u64, layer_id: u64, selection: &[(usize, usize)]) {
        if selection.is_empty() {
            return;
        }
        self.snapshot();
        let mut remove_shapes = Vec::new();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for (shape_index, shape) in layer.shapes.iter_mut().enumerate() {
                if let Shape::Path { path } = shape {
                    let mut nodes: Vec<usize> = selection
                        .iter()
                        .filter(|(s, _)| *s == shape_index)
                        .map(|(_, n)| *n)
                        .collect();
                    nodes.sort_unstable();
                    nodes.dedup();
                    if nodes.is_empty() {
                        continue;
                    }
                    let mut index = 0usize;
                    path.nodes.retain(|_| {
                        let keep = !nodes.contains(&index);
                        index += 1;
                        keep
                    });
                    if path.nodes.len() < 2 {
                        remove_shapes.push(shape_index);
                    }
                }
            }
            remove_shapes.sort_unstable();
            for index in remove_shapes.into_iter().rev() {
                layer.shapes.remove(index);
            }
        }
        self.dirty = true;
    }
}
