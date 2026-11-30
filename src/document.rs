//! An open document: font data plus editing history.

use std::path::{Path, PathBuf};

use crate::model::{DocumentFile, Font, Layer, LayerKind, RPath, Rune, Shape, P};

const UNDO_LIMIT: usize = 80;

pub struct Document {
    pub font: Font,
    /// Font state at the last successful save/open. Undo/redo and edits are
    /// compared against it so the dirty flag always means "differs from disk".
    saved_font: Font,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    undo: Vec<Font>,
    redo: Vec<Font>,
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
        format!("{} — Runes", self.font.family_name)
    }

    /// Takes a snapshot before a mutation. Consecutive calls within a drag are
    /// prevented by the caller.
    pub fn snapshot(&mut self) {
        self.undo.push(self.font.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn touch(&mut self) {
        self.refresh_dirty();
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
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.font, previous));
        self.refresh_dirty();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.font, next));
        self.refresh_dirty();
        true
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), String> {
        let json = DocumentFile::wrap(self.font.clone()).to_json()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("runes.tmp");
        std::fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        self.path = Some(path.to_path_buf());
        self.saved_font = self.font.clone();
        self.dirty = false;
        Ok(())
    }

    pub fn save(&mut self) -> Result<bool, String> {
        match self.path.clone() {
            Some(path) => {
                self.save_as(&path)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not read {}: {}", path.display(), e))?;
        let mut font = DocumentFile::from_json(&text)?;
        font.repair_layers();
        let mut doc = Self::new(font);
        doc.path = Some(path.to_path_buf());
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

    // -- path operations ---------------------------------------------------

    pub fn reverse_paths(&mut self, rune_id: u64, layer_id: u64, all: bool, selection: &[usize]) {
        self.snapshot();
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for (index, shape) in layer.shapes.iter_mut().enumerate() {
                if let Shape::Path { path } = shape {
                    if all || selection.contains(&index) {
                        path.reverse();
                    }
                }
            }
        }
        self.dirty = true;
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

    pub fn set_width(&mut self, rune_id: u64, layer_id: u64, width: f64) {
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            layer.width = width;
            self.dirty = true;
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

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
    fn save_and_reload() {
        let dir = std::env::temp_dir().join("runes-test-save");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("Roundtrip.runes");
        let mut doc = Document::new(build_demo_font());
        doc.save_as(&path).unwrap();
        let reopened = Document::open(&path).unwrap();
        assert_eq!(reopened.font.runes.len(), doc.font.runes.len());
        assert_eq!(reopened.font.family_name, "Runes Sans");
        let _ = std::fs::remove_file(path);
    }

    impl Document {
        fn rune_by_name_id(&self, name: &str) -> u64 {
            self.font.rune_by_name(name).unwrap().id
        }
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
