//! Kerning pairs and groups, and metric keys.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricField {
    Width,
    Lsb,
    Rsb,
}

impl MetricField {
    pub const ALL: [MetricField; 3] = [MetricField::Width, MetricField::Lsb, MetricField::Rsb];

    /// The key a rune stores for this metric.
    pub fn key(self, rune: &Rune) -> &str {
        match self {
            MetricField::Width => rune.width_key.trim(),
            MetricField::Lsb => rune.lsb_key.trim(),
            MetricField::Rsb => rune.rsb_key.trim(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetricKey {
    pub target: String,
    pub offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricKeyError {
    Syntax,
    UnknownTarget,
    Cycle,
}

impl MetricKey {
    /// Parses `=A` and `=A+20` / `=A-20`.
    pub fn parse(text: &str) -> Result<Self, MetricKeyError> {
        let body = text
            .trim()
            .strip_prefix('=')
            .ok_or(MetricKeyError::Syntax)?
            .trim();
        if body.is_empty() {
            return Err(MetricKeyError::Syntax);
        }
        if let Some((index, _)) = body
            .char_indices()
            .rev()
            .find(|(index, ch)| *index > 0 && (*ch == '+' || *ch == '-'))
        {
            if let Ok(offset) = body[index..].parse::<f64>() {
                let target = body[..index].trim();
                if !target.is_empty() && offset.is_finite() {
                    return Ok(Self {
                        target: target.to_string(),
                        offset,
                    });
                }
            }
        }
        Ok(Self {
            target: body.to_string(),
            offset: 0.0,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MetricKeyReport {
    pub changed: usize,
    pub unresolved: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KerningPair {
    pub left: String,
    pub right: String,
    pub value: f64,
    /// `left` names a kerning group instead of a glyph. Optional in the file so
    /// existing documents load unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub left_is_group: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub right_is_group: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl KerningPair {
    pub fn glyph(left: impl Into<String>, right: impl Into<String>, value: f64) -> Self {
        Self {
            left: left.into(),
            right: right.into(),
            value,
            left_is_group: false,
            right_is_group: false,
        }
    }

    pub fn group_pair(left: impl Into<String>, right: impl Into<String>, value: f64) -> Self {
        Self {
            left: left.into(),
            right: right.into(),
            value,
            left_is_group: true,
            right_is_group: true,
        }
    }

    pub fn is_group(&self) -> bool {
        self.left_is_group || self.right_is_group
    }

    /// Whether both entries address the same pair, whatever their values.
    pub fn same_key(&self, other: &KerningPair) -> bool {
        self.left == other.left
            && self.right == other.right
            && self.left_is_group == other.left_is_group
            && self.right_is_group == other.right_is_group
    }
}

impl Font {
    fn kerning_group_name(&self, rune: &str, left: bool) -> String {
        self.rune_by_name(rune)
            .map(|rune| {
                if left {
                    rune.left_group.clone()
                } else {
                    rune.right_group.clone()
                }
            })
            .unwrap_or_default()
    }

    /// Finds an entry with exactly these names and group flags.
    pub fn kerning_entry(
        &self,
        left: &str,
        right: &str,
        left_is_group: bool,
        right_is_group: bool,
    ) -> Option<&KerningPair> {
        self.kerning.iter().find(|pair| {
            pair.left == left
                && pair.right == right
                && pair.left_is_group == left_is_group
                && pair.right_is_group == right_is_group
        })
    }

    /// The entry that applies to a glyph pair. An exact glyph pair is an
    /// exception and wins over group pairs; the most specific group match wins
    /// next (glyph/group, group/glyph, group/group).
    pub fn kerning_entry_for(&self, left: &str, right: &str) -> Option<&KerningPair> {
        if let Some(pair) = self.kerning_entry(left, right, false, false) {
            return Some(pair);
        }
        let left_group = self.kerning_group_name(left, true);
        let right_group = self.kerning_group_name(right, false);
        if !right_group.is_empty() {
            if let Some(pair) = self.kerning_entry(left, &right_group, false, true) {
                return Some(pair);
            }
        }
        if !left_group.is_empty() {
            if let Some(pair) = self.kerning_entry(&left_group, right, true, false) {
                return Some(pair);
            }
        }
        if !left_group.is_empty() && !right_group.is_empty() {
            if let Some(pair) = self.kerning_entry(&left_group, &right_group, true, true) {
                return Some(pair);
            }
        }
        None
    }

    /// The kerning of a glyph pair: its pair or group value, otherwise the
    /// default kerning when both glyphs take it.
    pub fn kerning_value(&self, left: &str, right: &str) -> f64 {
        match self.kerning_entry_for(left, right) {
            Some(pair) => pair.value,
            None if self.default_kerning != 0.0
                && self.takes_default_kerning(left)
                && self.takes_default_kerning(right) =>
            {
                self.default_kerning
            }
            None => 0.0,
        }
    }

    /// Whether a glyph is kerned by the default kerning. Marks sit on other
    /// glyphs, separators such as the space and glyphs without width are not
    /// letters next to each other, so none of them take it.
    pub fn takes_default_kerning(&self, name: &str) -> bool {
        self.rune_by_name(name)
            .is_some_and(Rune::takes_default_kerning)
    }

    /// Updates, inserts or removes one entry. Returns `true` when the font
    /// actually changed. Callers that need history snapshot first.
    ///
    /// Zero normally removes the entry. It is kept as an explicit exception
    /// when a broader group pair would otherwise apply, because "no kerning
    /// here" is a different statement than "use the group value". With a
    /// default kerning every zero is kept, since it overrides the default.
    pub fn set_kerning_entry(&mut self, entry: KerningPair) -> bool {
        let index = self.kerning.iter().position(|pair| pair.same_key(&entry));
        let redundant = entry.value == 0.0
            && self.default_kerning == 0.0
            && !self.overrides_group_kerning(&entry);
        match index {
            Some(index) if redundant => {
                self.kerning.remove(index);
                true
            }
            Some(index) if self.kerning[index].value == entry.value => false,
            Some(index) => {
                self.kerning[index].value = entry.value;
                true
            }
            None if redundant => false,
            None => {
                self.kerning.push(entry);
                true
            }
        }
    }

    /// Whether a less specific entry with a value applies to the same pair.
    fn overrides_group_kerning(&self, entry: &KerningPair) -> bool {
        let groups = |name: &str, is_group: bool, left: bool| {
            let mut names = vec![(name.to_string(), is_group)];
            if !is_group {
                let group = self.kerning_group_name(name, left);
                if !group.is_empty() {
                    names.push((group, true));
                }
            }
            names
        };
        let lefts = groups(&entry.left, entry.left_is_group, true);
        let rights = groups(&entry.right, entry.right_is_group, false);
        lefts.iter().any(|(left, left_group)| {
            rights.iter().any(|(right, right_group)| {
                (*left_group, *right_group) != (entry.left_is_group, entry.right_is_group)
                    && self
                        .kerning_entry(left, right, *left_group, *right_group)
                        .is_some_and(|pair| pair.value != 0.0)
            })
        })
    }

    pub fn remove_kerning_at(&mut self, index: usize) -> Option<KerningPair> {
        if index < self.kerning.len() {
            Some(self.kerning.remove(index))
        } else {
            None
        }
    }

    pub fn set_kerning(&mut self, left: &str, right: &str, value: f64) {
        self.set_kerning_entry(KerningPair::glyph(left, right, value));
    }

    fn resolve_metric_key(
        &self,
        rune_id: u64,
        master: usize,
        field: MetricField,
        stack: &mut Vec<u64>,
    ) -> Result<f64, MetricKeyError> {
        if stack.contains(&rune_id) {
            return Err(MetricKeyError::Cycle);
        }
        let rune = self
            .runes
            .iter()
            .find(|rune| rune.id == rune_id)
            .ok_or(MetricKeyError::UnknownTarget)?;
        let layer = rune
            .master_layer(master)
            .ok_or(MetricKeyError::UnknownTarget)?;
        let key = field.key(rune);
        if key.is_empty() {
            return Ok(self.metric_value(layer, master, field));
        }
        let key = MetricKey::parse(key)?;
        let target = self
            .rune_by_name(&key.target)
            .ok_or(MetricKeyError::UnknownTarget)?;
        stack.push(rune_id);
        let resolved = self.resolve_metric_key(target.id, master, field, stack);
        stack.pop();
        Ok(resolved? + key.offset)
    }

    /// Resolves a metric key for display: the value it produces, or why it
    /// cannot be resolved.
    pub fn metric_key_state(
        &self,
        rune_id: u64,
        master: usize,
        field: MetricField,
    ) -> Result<f64, MetricKeyError> {
        self.resolve_metric_key(rune_id, master, field, &mut Vec::new())
    }

    /// The current value of a metric. Sidebearings come from the outline.
    pub fn metric_value(&self, layer: &Layer, master: usize, field: MetricField) -> f64 {
        match field {
            MetricField::Width => layer.width,
            MetricField::Lsb => self.sidebearings(layer, master).0,
            MetricField::Rsb => self.sidebearings(layer, master).1,
        }
    }

    /// Applies all metric keys of every master layer. Invalid, unknown or cyclic
    /// keys are left untouched and reported.
    ///
    /// A sidebearing key moves the outline and thereby changes the advance, so
    /// the keys are applied in passes until nothing changes. A width key wins
    /// over a right sidebearing key on the same rune.
    pub fn apply_metric_keys(&mut self) -> MetricKeyReport {
        const MAX_PASSES: usize = 4;
        let mut changed = std::collections::HashSet::new();
        let mut unresolved = 0;
        for _ in 0..MAX_PASSES {
            let mut updates = Vec::new();
            unresolved = 0;
            for rune in &self.runes {
                if MetricField::ALL
                    .iter()
                    .all(|field| field.key(rune).is_empty())
                {
                    continue;
                }
                for layer in &rune.layers {
                    if layer.kind != LayerKind::Master {
                        continue;
                    }
                    for field in [MetricField::Lsb, MetricField::Rsb, MetricField::Width] {
                        if field.key(rune).is_empty()
                            || (field == MetricField::Rsb && !rune.width_key.trim().is_empty())
                        {
                            continue;
                        }
                        match self.metric_key_state(rune.id, layer.master, field) {
                            Ok(value) => {
                                let value = if field == MetricField::Width {
                                    value.max(0.0)
                                } else {
                                    value
                                };
                                let current = self.metric_value(layer, layer.master, field);
                                if (current - value).abs() > 1e-6 {
                                    updates.push((rune.id, layer.id, layer.master, field, value));
                                }
                            }
                            Err(_) => unresolved += 1,
                        }
                    }
                }
            }
            if updates.is_empty() {
                break;
            }
            for (rune_id, layer_id, master, field, value) in updates {
                changed.insert((rune_id, master, field as u8));
                self.set_layer_metric(rune_id, layer_id, field, value);
            }
        }
        MetricKeyReport {
            changed: changed.len(),
            unresolved,
        }
    }

    /// Sets one metric of one layer and keeps the opposite side where it is.
    pub fn set_layer_metric(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        field: MetricField,
        value: f64,
    ) -> bool {
        if field == MetricField::Lsb {
            return self.set_layer_lsb(rune_id, layer_id, value);
        }
        let Some(layer) = self
            .runes
            .iter()
            .find(|rune| rune.id == rune_id)
            .and_then(|rune| rune.layers.iter().find(|layer| layer.id == layer_id))
        else {
            return false;
        };
        let width = match field {
            MetricField::Rsb => {
                layer.width + value - self.metric_value(layer, layer.master, MetricField::Rsb)
            }
            _ => value,
        }
        .max(0.0);
        if (layer.width - width).abs() < 1e-9 {
            return false;
        }
        let Some(layer) = self
            .runes
            .iter_mut()
            .find(|rune| rune.id == rune_id)
            .and_then(|rune| rune.layers.iter_mut().find(|layer| layer.id == layer_id))
        else {
            return false;
        };
        layer.width = width;
        true
    }
}
