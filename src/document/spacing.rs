//! Metrics, metric keys and kerning.

use super::*;

impl Document {
    /// Sets one metric of several runes in the active master as one undo step.
    /// Metrics that follow a key stay with their key.
    pub fn set_metric_for(&mut self, ids: &[u64], field: MetricField, value: f64) -> usize {
        if !value.is_finite() {
            return 0;
        }
        let targets: Vec<(u64, u64)> = self
            .font
            .runes
            .iter()
            .filter(|rune| ids.contains(&rune.id) && field.key(rune).is_empty() && !rune.locked)
            .filter_map(|rune| Some((rune.id, rune.master_layer(self.active_master)?.id)))
            .collect();
        let mut font = self.font.clone();
        let mut changed = 0;
        for (rune, layer) in targets {
            changed += usize::from(font.set_layer_metric(rune, layer, field, value));
        }
        if changed == 0 {
            return 0;
        }
        font.apply_metric_keys();
        self.snapshot_as(StepName::new("Metrics"));
        self.font = font;
        self.refresh_dirty();
        changed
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

    /// Sets the advance width. The outline stays in place.
    pub fn set_width(&mut self, rune_id: u64, layer_id: u64, width: f64) -> bool {
        self.set_metric(rune_id, layer_id, MetricField::Width, width)
    }

    /// Sets one metric and keeps keyed followers aligned. Changing the left
    /// sidebearing moves the outline, changing the right one moves the advance
    /// edge; the opposite side never changes. Running edits of the same field
    /// share one undo step.
    pub fn set_metric(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        field: MetricField,
        value: f64,
    ) -> bool {
        if !value.is_finite() || self.is_locked(rune_id, layer_id) {
            return false;
        }
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let current = self.font.metric_value(layer, layer.master, field);
        let target = if field == MetricField::Width {
            value.max(0.0)
        } else {
            value
        };
        if (current - target).abs() < 1e-9 {
            return false;
        }
        self.snapshot_coalesced(format!("metric-{rune_id}-{layer_id}-{field:?}"));
        self.font.set_layer_metric(rune_id, layer_id, field, target);
        self.font.apply_metric_keys();
        self.refresh_dirty();
        true
    }

    /// Sets advance and left sidebearing together, so the layer ends up with
    /// exactly these two values. The caller owns the undo step.
    pub fn set_metrics(&mut self, rune_id: u64, layer_id: u64, width: f64, lsb: f64) {
        if self.is_locked(rune_id, layer_id) || !width.is_finite() || !lsb.is_finite() {
            return;
        }
        let moved = self.font.set_layer_lsb(rune_id, layer_id, lsb);
        let sized =
            self.font
                .set_layer_metric(rune_id, layer_id, MetricField::Width, width.max(0.0));
        if moved || sized {
            self.align_metric_keys();
            self.refresh_dirty();
        }
    }

    /// Stores the metric keys of a rune and applies them immediately, all as
    /// one undo step. Invalid keys are kept so the UI can explain them.
    pub fn set_metric_keys(
        &mut self,
        rune_id: u64,
        width_key: &str,
        lsb_key: &str,
        rsb_key: &str,
    ) -> bool {
        let Some(rune) = self.font.runes.iter().find(|rune| rune.id == rune_id) else {
            return false;
        };
        let width_key = width_key.trim();
        let lsb_key = lsb_key.trim();
        let rsb_key = rsb_key.trim();
        if rune.width_key == width_key && rune.lsb_key == lsb_key && rune.rsb_key == rsb_key {
            return false;
        }
        self.snapshot_as(StepName::new("Metric keys"));
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.width_key = width_key.to_string();
            rune.lsb_key = lsb_key.to_string();
            rune.rsb_key = rsb_key.to_string();
        }
        self.font.apply_metric_keys();
        self.refresh_dirty();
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
        self.snapshot_as(StepName::new("Metric keys"));
        self.font = font;
        self.dirty = true;
        report
    }

    /// Adds, updates or removes a kerning entry as one undo step. A glyph pair
    /// that overrides a group pair is the exception; flags mark group names.
    pub fn set_kerning_entry(&mut self, entry: KerningPair) -> bool {
        let mut font = self.font.clone();
        if !font.set_kerning_entry(entry) {
            return false;
        }
        self.snapshot_as(StepName::new("Kerning"));
        self.font = font;
        self.refresh_dirty();
        true
    }

    pub fn remove_kerning_entry(&mut self, index: usize) -> bool {
        if index >= self.font.kerning.len() {
            return false;
        }
        self.snapshot_as(StepName::new("Kerning"));
        self.font.remove_kerning_at(index);
        self.dirty = true;
        true
    }

    /// Sets the kerning of pairs without their own value. One undo step.
    pub fn set_default_kerning(&mut self, value: f64) -> bool {
        let value = value.round();
        if !value.is_finite() || self.font.default_kerning == value {
            return false;
        }
        self.snapshot_as(StepName::new("Default Kerning"));
        self.font.default_kerning = value;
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
        self.snapshot_as(StepName::new("Kerning"));
        if let Some(rune) = self.rune_mut(rune_id) {
            rune.left_group = left.to_string();
            rune.right_group = right.to_string();
        }
        self.dirty = true;
        true
    }

    /// Puts runes into kerning groups of one pair side as one undo step: the
    /// left group (`pair_left`, used where the rune stands on the left of a
    /// pair) or the right group. An empty name takes the rune out of its
    /// group. Returns how many runes changed.
    pub fn set_kerning_groups(&mut self, pair_left: bool, groups: &[(u64, String)]) -> usize {
        let changes: Vec<(u64, String)> = groups
            .iter()
            .filter(|(id, name)| {
                self.rune(*id).is_some_and(|rune| {
                    let own = if pair_left {
                        &rune.left_group
                    } else {
                        &rune.right_group
                    };
                    own != name.trim()
                })
            })
            .map(|(id, name)| (*id, name.trim().to_string()))
            .collect();
        if changes.is_empty() {
            return 0;
        }
        self.snapshot_as(StepName::new("Kerning Groups"));
        for (id, name) in &changes {
            if let Some(rune) = self.rune_mut(*id) {
                if pair_left {
                    rune.left_group = name.clone();
                } else {
                    rune.right_group = name.clone();
                }
            }
        }
        self.refresh_dirty();
        changes.len()
    }
}
