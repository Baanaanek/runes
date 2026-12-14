//! Undo history: named steps, coalesced edits, selections that come
//! back with undo and redo, and the dirty flag.

use super::*;

/// Selection to restore with an undo or redo step. The boolean operations use
/// it so the original node selection comes back exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionSnapshot {
    pub rune_id: u64,
    pub layer_id: u64,
    pub paths: Vec<(usize, usize)>,
}

/// Name of a history step. It holds English keys and is translated when it is
/// shown, so the history follows a change of the language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepName {
    key: &'static str,
    /// Fills the `{}` of `key`; translated as well.
    detail: Option<&'static str>,
}

impl StepName {
    /// Anything nobody gave a better name.
    pub const EDIT: Self = Self::new("Edit");

    pub const fn new(key: &'static str) -> Self {
        Self { key, detail: None }
    }

    pub const fn filter(name: &'static str) -> Self {
        Self {
            key: "Filter: {}",
            detail: Some(name),
        }
    }

    pub fn key(self) -> &'static str {
        self.key
    }

    pub fn label(self) -> String {
        match self.detail {
            Some(detail) => crate::tr!(self.key, crate::i18n::t(detail)),
            None => crate::i18n::t(self.key).to_string(),
        }
    }

    /// A running field edit is named after the kind of value in its key.
    fn of_running_edit(key: &str) -> Self {
        const NAMES: [(&str, StepName); 13] = [
            ("nudge", StepName::new("Move")),
            ("selection-x-", StepName::new("Move")),
            ("selection-y-", StepName::new("Move")),
            ("selection-width-", StepName::new("Scale")),
            ("selection-height-", StepName::new("Scale")),
            ("metric-", StepName::new("Metrics")),
            ("vertical-", StepName::new("Vertical metrics")),
            ("anchor-", StepName::new("Move Anchor")),
            ("guide-", StepName::new("Move Guide")),
            ("hint-", StepName::new("Hint")),
            ("background-", StepName::new("Background image")),
            ("component-", StepName::new("Place Component")),
            ("serif-scale-", StepName::new("Scale Serif")),
        ];
        NAMES
            .iter()
            .find(|(prefix, _)| key.starts_with(prefix))
            .map_or(Self::EDIT, |(_, name)| *name)
    }
}

pub(super) struct HistoryEntry {
    font: Font,
    selection: Option<SelectionSnapshot>,
    /// The step from this state to the next one.
    name: StepName,
}

impl Document {
    pub(super) fn push_history(&mut self, selection: Option<SelectionSnapshot>, name: StepName) {
        self.coalescing = None;
        self.undo.push(HistoryEntry {
            font: self.font.clone(),
            selection,
            name: self.step_name.unwrap_or(name),
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
            self.history_cut = true;
        }
        self.redo.clear();
    }

    /// Takes a snapshot before a mutation. Consecutive calls within a drag are
    /// prevented by the caller.
    pub fn snapshot(&mut self) {
        self.push_history(None, StepName::EDIT);
    }

    /// Takes a snapshot for a step called `name`, unless the running action
    /// has a name of its own.
    pub fn snapshot_as(&mut self, name: StepName) {
        self.push_history(None, name);
    }

    /// Names every step taken until [`Document::name_steps`] is called with
    /// `None` again.
    pub fn name_steps(&mut self, name: Option<StepName>) {
        self.step_name = name;
    }

    /// Runs `change` with its steps named `name`, unless the running action
    /// already has a name.
    pub fn named<R>(&mut self, name: StepName, change: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.step_name;
        self.step_name = Some(outer.unwrap_or(name));
        let result = change(self);
        self.step_name = outer;
        result
    }

    /// Takes one snapshot for a running edit of a single field. Typing three
    /// digits or dragging a value is one step for the user, so further calls
    /// with the same key extend the newest step. Any other snapshot, undo,
    /// redo or [`Document::end_coalescing`] closes it.
    pub fn snapshot_coalesced(&mut self, key: impl Into<String>) {
        let key = key.into();
        if self.coalescing.as_deref() != Some(key.as_str()) || self.undo.is_empty() {
            self.push_history(None, StepName::of_running_edit(&key));
            self.coalescing = Some(key);
        }
    }

    /// Names of all steps from the oldest to the newest, including the ones
    /// that were undone, and how many of them are done.
    pub fn history(&self) -> (Vec<StepName>, usize) {
        let done = self.undo.iter().map(|entry| entry.name);
        let undone = self.redo.iter().rev().map(|entry| entry.name);
        (done.chain(undone).collect(), self.undo.len())
    }

    /// Whether the oldest state in the history is the one that was opened.
    pub fn history_is_complete(&self) -> bool {
        !self.history_cut
    }

    /// Undoes or redoes one step on the way to the state where `done` steps
    /// are done, exactly like [`Document::undo_with_selection`] and
    /// [`Document::redo_with_selection`]. `None` once it is there.
    pub fn step_towards(
        &mut self,
        done: usize,
        current: Option<SelectionSnapshot>,
    ) -> Option<Option<SelectionSnapshot>> {
        // An unchanged running edit is no step; dropping it first keeps undo
        // from going one step too far.
        self.end_coalescing();
        let done = done.min(self.undo.len() + self.redo.len());
        match self.undo.len().cmp(&done) {
            std::cmp::Ordering::Greater => self.undo_with_selection(current),
            std::cmp::Ordering::Less => self.redo_with_selection(current),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// The font a running field edit started from.
    pub(crate) fn running_edit(&self, key: &str) -> Option<&Font> {
        let running = self.coalescing.as_deref() == Some(key);
        self.undo
            .last()
            .filter(|_| running)
            .map(|entry| &entry.font)
    }

    /// The running field edit is finished; the next one is its own step. A
    /// value that returned to its start leaves no empty step behind.
    pub fn end_coalescing(&mut self) {
        if self.coalescing.take().is_some() {
            self.discard_unchanged_snapshot();
        }
    }

    /// Drops the newest step when the gesture it was taken for changed nothing.
    pub fn discard_unchanged_snapshot(&mut self) -> bool {
        let unchanged = self
            .undo
            .last()
            .is_some_and(|entry| entry.font == self.font);
        if unchanged {
            self.undo.pop();
            self.refresh_dirty();
        }
        unchanged
    }

    /// Returns to the newest step without keeping the current state for redo,
    /// for a gesture that is cancelled halfway.
    pub fn cancel_gesture(&mut self) -> bool {
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        self.coalescing = None;
        self.font = entry.font;
        self.after_history_jump();
        true
    }

    fn after_history_jump(&mut self) {
        self.active_master = self
            .active_master
            .min(self.font.masters.len().saturating_sub(1));
        self.refresh_dirty();
    }

    /// Takes a snapshot that also restores a selection on undo.
    pub fn snapshot_with_selection(&mut self, selection: SelectionSnapshot, name: StepName) {
        self.push_history(Some(selection), name);
    }

    pub fn touch(&mut self) {
        self.refresh_dirty();
    }

    /// Marks an imported document as unsaved. Its source file is not a Runes
    /// project, so closing it must still offer to save.
    pub fn mark_dirty(&mut self) {
        self.saved_font = None;
        self.dirty = true;
    }

    /// Recomputes the dirty flag from the last saved state, after automatic
    /// components have followed the change.
    pub fn refresh_dirty(&mut self) {
        if self.font.align_components() {
            self.font.sync_sidebearings();
        }
        self.dirty = self.saved_font.as_ref() != Some(&self.font);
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
        self.end_coalescing();
        let previous = self.undo.pop()?;
        self.redo.push(HistoryEntry {
            font: std::mem::replace(&mut self.font, previous.font),
            selection: current,
            name: previous.name,
        });
        self.after_history_jump();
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
        self.coalescing = None;
        let next = self.redo.pop()?;
        self.undo.push(HistoryEntry {
            font: std::mem::replace(&mut self.font, next.font),
            selection: current,
            name: next.name,
        });
        self.after_history_jump();
        Some(next.selection)
    }
}
