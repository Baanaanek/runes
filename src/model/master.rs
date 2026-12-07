//! Masters, axes, instances, export settings and features, and the
//! font's commands that add, move and remove masters, instances and axes.

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    pub id: u64,
    pub name: String,
    pub weight: f64,
    pub width: f64,
    pub ascender: f64,
    pub cap_height: f64,
    pub x_height: f64,
    pub descender: f64,
    pub italic_angle: f64,
    /// Coordinates for `Font::axes.custom`, in the same order. Older documents
    /// default to each axis's default coordinate.
    #[serde(default)]
    pub custom_axis_values: Vec<f64>,
    /// Alignment zones set by hand. Empty means automatic: see `zones`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alignment_zones: Vec<AlignmentZone>,
}

/// A band in which hinting keeps overshooting curves on the line they
/// overshoot (PostScript `BlueValues` and `OtherBlues`). The zone reaches
/// from `position` by `size`: upwards for a positive size (x-height, cap
/// height), downwards for a negative one (baseline, descender).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlignmentZone {
    pub position: f64,
    pub size: f64,
}

impl AlignmentZone {
    /// The lower and the upper edge.
    pub fn edges(self) -> (f64, f64) {
        let other = self.position + self.size;
        (self.position.min(other), self.position.max(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalMetric {
    Ascender,
    CapHeight,
    XHeight,
    Descender,
}

impl VerticalMetric {
    pub const ALL: [Self; 4] = [
        Self::Ascender,
        Self::CapHeight,
        Self::XHeight,
        Self::Descender,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Ascender => "ascender",
            Self::CapHeight => "cap-height",
            Self::XHeight => "x-height",
            Self::Descender => "descender",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ascender => crate::i18n::t("Ascender"),
            Self::CapHeight => crate::i18n::t("Cap Height"),
            Self::XHeight => crate::i18n::t("x-Height"),
            Self::Descender => crate::i18n::t("Descender"),
        }
    }

    pub fn value(self, master: &Master) -> f64 {
        match self {
            Self::Ascender => master.ascender,
            Self::CapHeight => master.cap_height,
            Self::XHeight => master.x_height,
            Self::Descender => master.descender,
        }
    }

    pub fn set(self, master: &mut Master, value: f64) {
        match self {
            Self::Ascender => master.ascender = value,
            Self::CapHeight => master.cap_height = value,
            Self::XHeight => master.x_height = value,
            Self::Descender => master.descender = value,
        }
    }
}

impl Master {
    pub fn regular(id: u64) -> Self {
        Self {
            id,
            name: "Regular".to_string(),
            weight: 400.0,
            width: 100.0,
            ascender: 750.0,
            cap_height: 700.0,
            x_height: 500.0,
            descender: -250.0,
            italic_angle: 0.0,
            custom_axis_values: Vec::new(),
            alignment_zones: Vec::new(),
        }
    }

    /// The overshoot of the automatic zones: 16 units for 1000 per em.
    pub fn default_overshoot(units_per_em: f64) -> f64 {
        (units_per_em * 0.016).round().max(1.0)
    }

    /// The zones that apply, from bottom to top: those set by hand, or else
    /// one per vertical metric with the usual overshoot, reaching below the
    /// baseline and the descender and above the other lines.
    pub fn zones(&self, units_per_em: f64) -> Vec<AlignmentZone> {
        let mut zones = if self.alignment_zones.is_empty() {
            let overshoot = Self::default_overshoot(units_per_em);
            let mut zones = vec![
                AlignmentZone {
                    position: self.descender,
                    size: -overshoot,
                },
                AlignmentZone {
                    position: 0.0,
                    size: -overshoot,
                },
            ];
            for line in [self.x_height, self.cap_height, self.ascender] {
                if line > 0.0 && !zones.iter().any(|zone| zone.position == line) {
                    zones.push(AlignmentZone {
                        position: line,
                        size: overshoot,
                    });
                }
            }
            zones
        } else {
            self.alignment_zones.clone()
        };
        zones.retain(|zone| zone.position.is_finite() && zone.size.is_finite());
        zones.sort_by(|a, b| a.edges().0.total_cmp(&b.edges().0));
        zones
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Axes {
    pub weight: bool,
    pub width: bool,
    pub custom: Vec<CustomAxis>,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            weight: true,
            width: true,
            custom: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomAxis {
    pub tag: String,
    pub name: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

impl CustomAxis {
    /// Axis tags use the OpenType convention: one to four ASCII letters or
    /// digits. The editor accepts shorter tags while the user is typing.
    pub fn is_valid_tag(&self) -> bool {
        let tag = self.tag.trim();
        (1..=4).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_alphanumeric())
    }

    pub fn is_valid(&self) -> bool {
        self.is_valid_tag()
            && !self.name.trim().is_empty()
            && self.min.is_finite()
            && self.default.is_finite()
            && self.max.is_finite()
            && self.min <= self.default
            && self.default <= self.max
    }

    /// Keeps a draft axis usable even if the user left an empty field or
    /// changed the range in an order that would otherwise invalidate it.
    pub fn normalize(&mut self) {
        self.tag = normalize_axis_tag(&self.tag);
        if self.name.trim().is_empty() {
            self.name = crate::i18n::t("Custom axis").to_string();
        }
        self.normalize_range();
    }

    /// Keeps min, default and max ordered without touching tag or name.
    pub fn normalize_range(&mut self) {
        if !self.min.is_finite() {
            self.min = 0.0;
        }
        if !self.max.is_finite() {
            self.max = self.min + 1.0;
        }
        if !self.default.is_finite() {
            self.default = self.min;
        }
        if self.min > self.max {
            std::mem::swap(&mut self.min, &mut self.max);
        }
        self.default = self.default.clamp(self.min, self.max);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomParameter {
    pub name: String,
    pub value: String,
}

/// Settings used by exports. The family name is optional; an empty value
/// falls back to the project family, so old files need no migration data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    pub family_name: String,
    pub style_name: String,
    pub include_metadata: bool,
    pub decimals: u32,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            family_name: String::new(),
            style_name: "Regular".to_string(),
            include_metadata: true,
            decimals: 2,
        }
    }
}

impl ExportSettings {
    pub fn family<'a>(&'a self, font: &'a Font) -> &'a str {
        if self.family_name.trim().is_empty() {
            &font.family_name
        } else {
            &self.family_name
        }
    }

    pub fn style(&self) -> &str {
        if self.style_name.trim().is_empty() {
            "Regular"
        } else {
            &self.style_name
        }
    }

    pub fn precision(&self) -> usize {
        self.decimals.min(4) as usize
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FontFeature {
    pub tag: String,
    pub code: String,
}

impl FontFeature {
    /// OpenType feature tags are one to four ASCII letters or digits.
    pub fn is_valid_tag(&self) -> bool {
        let tag = self.tag.trim();
        (1..=4).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_alphanumeric())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: u64,
    pub name: String,
    pub active: bool,
    pub weight: f64,
    pub width: f64,
    pub is_bold: bool,
    pub is_italic: bool,
    pub link_style: String,
    pub axes: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridSettings {
    pub spacing: f64,
    pub subdivision: u32,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            spacing: 50.0,
            subdivision: 10,
        }
    }
}

fn normalize_axis_tag(tag: &str) -> String {
    let tag: String = tag
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(4)
        .collect();
    if tag.is_empty() {
        "CSTM".to_string()
    } else {
        tag
    }
}

fn unique_axis_tag(base: &str, used: &[String]) -> String {
    let base = normalize_axis_tag(base);
    if !used.contains(&base) {
        return base;
    }
    for number in 2..10_000 {
        let suffix = number.to_string();
        let prefix: String = base
            .chars()
            .take(4usize.saturating_sub(suffix.len()))
            .collect();
        let candidate = format!("{prefix}{suffix}");
        if !used.contains(&candidate) {
            return candidate;
        }
    }
    base
}

impl Font {
    pub fn master(&self) -> &Master {
        &self.masters[0]
    }

    pub fn master_at(&self, index: usize) -> &Master {
        self.masters.get(index).unwrap_or(&self.masters[0])
    }

    pub fn master_index_by_id(&self, id: u64) -> Option<usize> {
        self.masters.iter().position(|m| m.id == id)
    }

    /// Returns a display name that no existing master uses. An empty base
    /// falls back to `Master`, so the dialog never creates unnamed entries.
    pub fn unique_master_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Master" } else { base };
        if !self.masters.iter().any(|master| master.name == base) {
            return base.to_string();
        }
        for number in 2..10_000 {
            let candidate = format!("{base} {number}");
            if !self.masters.iter().any(|master| master.name == candidate) {
                return candidate;
            }
        }
        base.to_string()
    }

    /// Adds an empty master with one fresh master layer for every rune.
    pub fn add_master(&mut self) -> usize {
        let id = self.take_id();
        let mut master = Master::regular(id);
        master.name = self.unique_master_name("Master");
        self.insert_master(master, None)
    }

    /// Copies a master's metrics and every layer belonging to it. The copy is
    /// independent: later edits to either master do not affect the other.
    pub fn duplicate_master(&mut self, index: usize) -> Option<usize> {
        let mut master = self.masters.get(index)?.clone();
        master.id = self.take_id();
        master.name = self.unique_master_name(&format!("{} copy", master.name));
        Some(self.insert_master(master, Some(index)))
    }

    fn insert_master(&mut self, master: Master, source: Option<usize>) -> usize {
        let mut master = master;
        while master.custom_axis_values.len() < self.axes.custom.len() {
            let axis = master.custom_axis_values.len();
            master
                .custom_axis_values
                .push(self.axes.custom[axis].default);
        }
        master.custom_axis_values.truncate(self.axes.custom.len());
        let index = self.masters.len();
        let master_name = master.name.clone();
        self.master_order.push(master.id);
        self.masters.push(master);

        // Layer ids are allocated locally so the borrow checker can keep the
        // rune list borrowed for the whole copy.
        let mut next_id = self.next_id;
        for rune in &mut self.runes {
            let mut layers = Vec::new();
            if let Some(source) = source {
                layers = rune
                    .layers
                    .iter()
                    .filter(|layer| layer.master == source && layer.kind != LayerKind::Background)
                    .cloned()
                    .collect();
                for layer in &mut layers {
                    layer.id = next_id;
                    next_id += 1;
                    layer.master = index;
                    if layer.kind == LayerKind::Master {
                        layer.name = master_name.clone();
                    }
                    if layer.associated_master == Some(source) {
                        layer.associated_master = Some(index);
                    }
                }
            }
            if !layers.iter().any(|layer| layer.kind == LayerKind::Master) {
                let mut layer =
                    Layer::new_master(next_id, &master_name, index, self.units_per_em * 0.5);
                layer.id = next_id;
                next_id += 1;
                layers.push(layer);
            }
            rune.layers.extend(layers);
        }
        self.next_id = next_id;
        index
    }

    /// Removes a master and all of its layers, reindexing the remaining
    /// masters. The last master cannot be removed.
    pub fn remove_master(&mut self, index: usize) -> bool {
        if self.masters.len() <= 1 || index >= self.masters.len() {
            return false;
        }
        let removed_id = self.masters.remove(index).id;
        self.master_order.retain(|id| *id != removed_id);
        for rune in &mut self.runes {
            rune.layers.retain(|layer| layer.master != index);
            for layer in &mut rune.layers {
                if layer.master > index {
                    layer.master -= 1;
                }
                match layer.associated_master {
                    Some(associated) if associated == index => layer.associated_master = None,
                    Some(associated) if associated > index => {
                        layer.associated_master = Some(associated - 1)
                    }
                    _ => {}
                }
            }
        }
        self.repair_layers();
        true
    }

    /// Moves a master in the visible order and remaps every layer reference so
    /// indices stay valid. `master_order` follows the new order.
    pub fn move_master(&mut self, from: usize, to: usize) -> bool {
        if from >= self.masters.len() || to >= self.masters.len() || from == to {
            return false;
        }
        let old_ids: Vec<u64> = self.masters.iter().map(|master| master.id).collect();
        let master = self.masters.remove(from);
        self.masters.insert(to, master);
        let new_ids: Vec<u64> = self.masters.iter().map(|master| master.id).collect();
        for rune in &mut self.runes {
            for layer in &mut rune.layers {
                if let Some(old_id) = old_ids.get(layer.master) {
                    if let Some(new_index) = new_ids.iter().position(|id| id == old_id) {
                        layer.master = new_index;
                    }
                }
                if let Some(associated) = layer.associated_master {
                    if let Some(old_id) = old_ids.get(associated) {
                        layer.associated_master = new_ids.iter().position(|id| id == old_id);
                    }
                }
            }
        }
        self.master_order = new_ids;
        true
    }

    /// Keeps the master layer labels in sync after a rename in Font Info.
    pub fn sync_master_layer_names(&mut self, index: usize) {
        let Some(name) = self.masters.get(index).map(|master| master.name.clone()) else {
            return;
        };
        for rune in &mut self.runes {
            if let Some(layer) = rune.master_layer_mut(index) {
                layer.name = name.clone();
            }
        }
    }

    /// Adds a named instance at the first master's weight and width, with
    /// every custom-axis coordinate at its default value.
    pub fn add_instance(&mut self) -> usize {
        let id = self.take_id();
        let name = self.unique_instance_name("Instance");
        let master = self
            .masters
            .first()
            .cloned()
            .unwrap_or_else(|| Master::regular(0));
        let axes = self.axes.custom.iter().map(|axis| axis.default).collect();
        self.instances.push(Instance {
            id,
            name,
            active: true,
            weight: master.weight,
            width: master.width,
            is_bold: false,
            is_italic: false,
            link_style: String::new(),
            axes,
        });
        self.instances.len() - 1
    }

    pub fn duplicate_instance(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.instances.get(index)?.clone();
        copy.id = self.take_id();
        copy.name = self.unique_instance_name(&format!("{} copy", copy.name));
        self.instances.insert(index + 1, copy);
        Some(index + 1)
    }

    pub fn remove_instance(&mut self, index: usize) -> bool {
        if index >= self.instances.len() {
            return false;
        }
        self.instances.remove(index);
        true
    }

    pub fn unique_instance_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Instance" } else { base };
        if !self.instances.iter().any(|instance| instance.name == base) {
            return base.to_string();
        }
        for number in 2..10_000 {
            let candidate = format!("{base} {number}");
            if !self
                .instances
                .iter()
                .any(|instance| instance.name == candidate)
            {
                return candidate;
            }
        }
        base.to_string()
    }

    pub fn add_custom_axis(&mut self) -> usize {
        let mut used_tags: Vec<String> = self
            .axes
            .custom
            .iter()
            .map(|axis| axis.tag.clone())
            .collect();
        let tag = unique_axis_tag("CSTM", &used_tags);
        used_tags.push(tag.clone());
        let axis = CustomAxis {
            tag,
            name: crate::i18n::t("Custom axis").to_string(),
            min: 0.0,
            default: 0.0,
            max: 1.0,
        };
        self.axes.custom.push(axis);
        let default = self
            .axes
            .custom
            .last()
            .map(|axis| axis.default)
            .unwrap_or(0.0);
        for master in &mut self.masters {
            master.custom_axis_values.push(default);
        }
        for instance in &mut self.instances {
            instance.axes.push(0.0);
        }
        self.axes.custom.len() - 1
    }

    pub fn remove_custom_axis(&mut self, index: usize) -> bool {
        if index >= self.axes.custom.len() {
            return false;
        }
        self.axes.custom.remove(index);
        for master in &mut self.masters {
            if index < master.custom_axis_values.len() {
                master.custom_axis_values.remove(index);
            }
        }
        for instance in &mut self.instances {
            if index < instance.axes.len() {
                instance.axes.remove(index);
            }
        }
        true
    }

    /// Repairs a variable design space before it is written: valid unique axis
    /// tags and names, ordered ranges, and instance coordinates matching the
    /// current custom axes. Existing values are preserved where possible.
    pub fn normalize_variable_space(&mut self) {
        let mut used_tags: Vec<String> = Vec::new();
        for axis in &mut self.axes.custom {
            axis.normalize();
            axis.tag = unique_axis_tag(&axis.tag, &used_tags);
            used_tags.push(axis.tag.clone());
        }

        for master in &mut self.masters {
            while master.custom_axis_values.len() < self.axes.custom.len() {
                let axis_index = master.custom_axis_values.len();
                master
                    .custom_axis_values
                    .push(self.axes.custom[axis_index].default);
            }
            master.custom_axis_values.truncate(self.axes.custom.len());
            for (coordinate, axis) in master.custom_axis_values.iter_mut().zip(&self.axes.custom) {
                if !coordinate.is_finite() {
                    *coordinate = axis.default;
                }
                *coordinate = coordinate.clamp(axis.min, axis.max);
            }
        }

        let mut next_id = self.next_id;
        let mut used_ids: Vec<u64> = Vec::new();
        for instance in &mut self.instances {
            if instance.name.trim().is_empty() {
                instance.name = crate::i18n::t("Instance").to_string();
            }
            if !instance.weight.is_finite() {
                instance.weight = 400.0;
            }
            if !instance.width.is_finite() {
                instance.width = 100.0;
            }
            while instance.axes.len() < self.axes.custom.len() {
                let index = instance.axes.len();
                instance.axes.push(self.axes.custom[index].default);
            }
            instance.axes.truncate(self.axes.custom.len());
            for (coordinate, axis) in instance.axes.iter_mut().zip(&self.axes.custom) {
                if !coordinate.is_finite() {
                    *coordinate = axis.default;
                }
                *coordinate = coordinate.clamp(axis.min, axis.max);
            }
            if instance.id == 0 || used_ids.contains(&instance.id) {
                instance.id = next_id;
                next_id += 1;
            }
            used_ids.push(instance.id);
        }
        if let Some(max_id) = used_ids.iter().copied().max() {
            next_id = next_id.max(max_id + 1);
        }
        self.next_id = self.next_id.max(next_id);
    }

    pub fn has_variable_axes(&self) -> bool {
        self.axes.weight || self.axes.width || !self.axes.custom.is_empty()
    }
}
