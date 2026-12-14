//! The font: runes, masters and everything shared between them.

use super::*;

fn is_zero_value(value: &f64) -> bool {
    *value == 0.0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Font {
    pub family_name: String,
    pub units_per_em: f64,
    pub version_major: u32,
    pub version_minor: u32,
    pub copyright: String,
    pub designer: String,
    pub designer_url: String,
    pub license: String,
    pub note: String,
    pub creation_date: String,
    pub master_order: Vec<u64>,
    #[serde(default)]
    pub axes: Axes,
    pub grid: GridSettings,
    pub custom_parameters: Vec<CustomParameter>,
    #[serde(default)]
    pub export_settings: ExportSettings,
    #[serde(default)]
    pub features: Vec<FontFeature>,
    pub masters: Vec<Master>,
    #[serde(default)]
    pub instances: Vec<Instance>,
    pub runes: Shared<Rune>,
    pub kerning: Shared<KerningPair>,
    /// Kerning of every pair that has no pair or group value, in font units.
    /// Marks, separators such as the space and glyphs without width are left
    /// out; see `Font::takes_default_kerning`. Older documents load with 0.
    #[serde(default, skip_serializing_if = "is_zero_value")]
    pub default_kerning: f64,
    pub next_id: u64,
}

/// Replaces a glyph name in feature code. Class names, comments and keywords
/// that merely look like the glyph name stay untouched.
fn rename_in_feature_code(code: &str, old: &str, new: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "sub",
        "substitute",
        "by",
        "from",
        "pos",
        "position",
        "feature",
        "lookup",
        "script",
        "language",
        "ignore",
        "mark",
        "table",
        "include",
        "rsub",
        "enum",
        "anchor",
        "name",
    ];
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let mut out = String::with_capacity(code.len());
    for line in code.split_inclusive('\n') {
        let (text, comment) = line.split_at(line.find('#').unwrap_or(line.len()));
        let mut rest = text;
        let mut previous = ' ';
        while let Some(first) = rest.chars().next() {
            if !is_name(first) {
                out.push(first);
                previous = first;
                rest = &rest[first.len_utf8()..];
                continue;
            }
            let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let token = &rest[..end];
            let replace =
                token == old && previous != '@' && (previous == '\\' || !KEYWORDS.contains(&token));
            out.push_str(if replace { new } else { token });
            previous = 'x';
            rest = &rest[end..];
        }
        out.push_str(comment);
    }
    out
}

impl Font {
    /// A read-only export view of the font for Runes Lite. The document keeps
    /// every master, layer, feature and hint; this copy only removes what the
    /// Lite workspace does not expose, so OTF export matches what Lite shows.
    pub fn lite_export(&self) -> Font {
        let mut font = self.clone();
        font.masters.truncate(1);
        font.master_order = font.masters.first().map(|m| vec![m.id]).unwrap_or_default();
        font.instances.clear();
        font.axes = Axes::default();
        font.features.clear();
        font.custom_parameters.clear();
        if let Some(master) = font.masters.first_mut() {
            master.custom_axis_values.clear();
        }
        for rune in &mut font.runes {
            rune.layers
                .retain(|layer| layer.kind == LayerKind::Master && layer.master == 0);
            for layer in &mut rune.layers {
                layer.hints.clear();
                layer.mask = false;
                layer.color = None;
            }
        }
        font.kerning.retain(|pair| !pair.is_group());
        font
    }

    pub fn new(family: &str) -> Self {
        let mut font = Self {
            family_name: family.to_string(),
            units_per_em: 1000.0,
            version_major: 1,
            version_minor: 0,
            copyright: String::new(),
            designer: String::new(),
            designer_url: String::new(),
            license: String::new(),
            note: String::new(),
            creation_date: String::new(),
            master_order: Vec::new(),
            axes: Axes::default(),
            grid: GridSettings::default(),
            custom_parameters: Vec::new(),
            export_settings: ExportSettings::default(),
            features: Vec::new(),
            masters: Vec::new(),
            instances: Vec::new(),
            runes: Shared::new(),
            kerning: Shared::new(),
            default_kerning: 0.0,
            next_id: 1,
        };
        let master = Master::regular(font.take_id());
        font.master_order.push(master.id);
        font.masters.push(master);
        font
    }

    pub fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn rune_index_by_id(&self, id: u64) -> Option<usize> {
        self.runes.iter().position(|r| r.id == id)
    }

    pub fn rune_by_name(&self, name: &str) -> Option<&Rune> {
        self.runes.iter().find(|r| r.name == name)
    }

    pub fn rune_by_unicode(&self, cp: u32) -> Option<&Rune> {
        self.runes
            .iter()
            .find(|r| r.unicode == Some(cp))
            .or_else(|| self.runes.iter().find(|r| r.extra_unicodes.contains(&cp)))
    }

    /// Advance of a newly created rune, relative to the em.
    pub fn default_width(&self) -> f64 {
        (self.units_per_em * 0.5).round()
    }

    /// Adds a rune with one empty master layer per master.
    pub fn add_rune(&mut self, mut rune: Rune) -> usize {
        if rune.layers.is_empty() {
            for (index, master) in self.masters.clone().iter().enumerate() {
                let width = self.default_width();
                let layer = Layer::new_master(self.take_id(), &master.name, index, width);
                rune.layers.push(layer);
            }
        }
        self.runes.push(rune);
        self.runes.len() - 1
    }

    pub fn unique_name(&self, base: &str) -> String {
        if self.rune_by_name(base).is_none() {
            return base.to_string();
        }
        for i in 1..10000 {
            let candidate = format!("{}.{:03}", base, i);
            if self.rune_by_name(&candidate).is_none() {
                return candidate;
            }
        }
        base.to_string()
    }

    /// Anchors a layer offers to the marks after it: those of its components
    /// in order, a later one replacing an earlier one of the same name (an
    /// accent's `top` replaces the letter's), then the layer's own. Names
    /// with a leading underscore are attachment points and stay out.
    pub fn offered_anchors(&self, layer: &Layer, master: usize) -> Vec<Anchor> {
        self.offered_anchors_at(layer, master, 0)
    }

    fn offered_anchors_at(&self, layer: &Layer, master: usize, depth: usize) -> Vec<Anchor> {
        let mut offered: Vec<Anchor> = Vec::new();
        let offer = |offered: &mut Vec<Anchor>, anchor: Anchor| {
            if anchor.name.starts_with('_') {
                return;
            }
            match offered.iter_mut().find(|own| own.name == anchor.name) {
                Some(own) => own.pos = anchor.pos,
                None => offered.push(anchor),
            }
        };
        if depth < 8 {
            for shape in &layer.shapes {
                let Shape::Component { component } = shape else {
                    continue;
                };
                let Some(base) = self
                    .rune_by_name(&component.base)
                    .and_then(|rune| rune.master_layer(master))
                else {
                    continue;
                };
                let transform = component.resolved_transform(base, layer);
                for anchor in self.offered_anchors_at(base, master, depth + 1) {
                    let pos = transform.apply(anchor.pos);
                    offer(&mut offered, Anchor { pos, ..anchor });
                }
            }
        }
        for anchor in &layer.anchors {
            offer(&mut offered, anchor.clone());
        }
        offered
    }

    /// Where the automatic components of `layer` belong, and the width the
    /// layer takes from them. `None` when the layer has none.
    fn aligned_layout(&self, layer: &Layer) -> Option<(Vec<(usize, Affine)>, Option<f64>)> {
        if !layer
            .shapes
            .iter()
            .any(|shape| matches!(shape, Shape::Component { component } if component.automatic))
        {
            return None;
        }
        let master = layer.master;
        let mut offered: Vec<Anchor> = Vec::new();
        let mut placed = Vec::new();
        let mut pen = 0.0;
        let mut advanced = false;
        for (index, shape) in layer.shapes.iter().enumerate() {
            let Shape::Component { component } = shape else {
                continue;
            };
            let Some(base) = self
                .rune_by_name(&component.base)
                .and_then(|rune| rune.master_layer(master))
            else {
                continue;
            };
            let base_anchors = self.offered_anchors_at(base, master, 1);
            let transform = if component.automatic {
                let linear = Affine {
                    tx: 0.0,
                    ty: 0.0,
                    ..component.transform
                };
                // The first attachment point of the base that the components
                // before it offer a partner for.
                let attachment = base
                    .anchors
                    .iter()
                    .filter_map(|own| Some((own, own.name.strip_prefix('_')?)))
                    .find_map(|(own, name)| {
                        let target = offered.iter().find(|anchor| anchor.name == name)?;
                        Some((own.pos, target.pos))
                    });
                let at = match attachment {
                    Some((own, target)) => target.sub(linear.apply(own)),
                    None => {
                        let at = P::new(pen, 0.0);
                        pen += base.width;
                        advanced = true;
                        at
                    }
                };
                let transform = Affine {
                    tx: at.x.round(),
                    ty: at.y.round(),
                    ..linear
                };
                placed.push((index, transform));
                transform
            } else {
                component.resolved_transform(base, layer)
            };
            for anchor in base_anchors {
                let pos = transform.apply(anchor.pos);
                match offered.iter_mut().find(|own| own.name == anchor.name) {
                    Some(own) => own.pos = pos,
                    None => offered.push(Anchor { pos, ..anchor }),
                }
            }
        }
        Some((placed, advanced.then_some(pen)))
    }

    /// Moves every automatic component onto the anchors of the components
    /// before it and gives its layer the width of its letters, so that a
    /// composite such as Aacute follows when A or the acute changes. Runs
    /// until composites of composites have settled; returns whether anything
    /// moved.
    pub fn align_components(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..8 {
            let mut updates = Vec::new();
            for (rune_index, rune) in self.runes.iter().enumerate() {
                for (layer_index, layer) in rune.layers.iter().enumerate() {
                    let Some((placed, width)) = self.aligned_layout(layer) else {
                        continue;
                    };
                    let moved = placed.iter().any(|(index, transform)| {
                        matches!(&layer.shapes[*index], Shape::Component { component } if component.transform != *transform)
                    });
                    let widened = width.is_some_and(|width| width != layer.width);
                    if moved || widened {
                        updates.push((rune_index, layer_index, placed, width));
                    }
                }
            }
            if updates.is_empty() {
                break;
            }
            changed = true;
            for (rune_index, layer_index, placed, width) in updates {
                let layer = &mut self.runes[rune_index].layers[layer_index];
                for (index, transform) in placed {
                    if let Shape::Component { component } = &mut layer.shapes[index] {
                        component.transform = transform;
                    }
                }
                if let Some(width) = width {
                    layer.width = width;
                }
            }
        }
        changed
    }

    pub fn sorted_scripts(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .runes
            .iter()
            .map(|r| r.script.clone())
            .filter(|s| !s.is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn count_category(&self, category: Category) -> usize {
        self.runes.iter().filter(|r| r.category == category).count()
    }

    /// All layers of a rune that belong to the given master (master layer first,
    /// then the special layers associated with it).
    pub fn layers_for_master<'a>(&'a self, rune: &'a Rune, master: usize) -> Vec<&'a Layer> {
        rune.layers
            .iter()
            .filter(|l| l.master == master && l.kind != LayerKind::Background)
            .collect()
    }

    /// Ensures every rune has exactly one master layer per master and a
    /// background layer, and drops layers of removed masters.
    pub fn repair_layers(&mut self) {
        let master_count = self.masters.len();
        for i in 0..self.runes.len() {
            let missing: Vec<usize> = (0..master_count)
                .filter(|m| {
                    !self.runes[i]
                        .layers
                        .iter()
                        .any(|l| l.kind == LayerKind::Master && l.master == *m)
                })
                .collect();
            for m in missing {
                let name = self.masters[m].name.clone();
                let width = self.default_width();
                let id = self.take_id();
                let mut layer = Layer::new_master(id, &name, m, width);
                layer.id = id;
                self.runes[i].layers.push(layer);
            }
            self.runes[i].layers.retain(|l| l.master < master_count);
        }
    }

    /// Brings a font from outside (file, plug-in, import) into a state every
    /// editor function can rely on: unique identifiers and names, a fresh id
    /// counter, one master layer per master and matching axis coordinates.
    pub fn repair(&mut self) {
        let highest = self
            .masters
            .iter()
            .map(|master| master.id)
            .chain(self.instances.iter().map(|instance| instance.id))
            .chain(self.runes.iter().map(|rune| rune.id))
            .chain(
                self.runes
                    .iter()
                    .flat_map(|rune| rune.layers.iter().map(|layer| layer.id)),
            )
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(highest.saturating_add(1)).max(1);

        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        let mut damaged = Vec::new();
        for (index, rune) in self.runes.iter().enumerate() {
            let mut layer_ids = std::collections::HashSet::new();
            let id_ok = ids.insert(rune.id);
            let name_ok = !rune.name.trim().is_empty() && names.insert(rune.name.clone());
            let layers_ok = rune.layers.iter().all(|layer| layer_ids.insert(layer.id));
            if !(id_ok && name_ok && layers_ok) {
                damaged.push((index, id_ok, name_ok, layers_ok));
            }
        }
        for (index, id_ok, name_ok, layers_ok) in damaged {
            if !id_ok {
                self.runes[index].id = self.take_id();
            }
            if !name_ok {
                let name = self.runes[index].name.trim().to_string();
                let base = if name.is_empty() {
                    "rune".to_string()
                } else {
                    name
                };
                self.runes[index].name = self.unique_name(&base);
            }
            if !layers_ok {
                for layer in 0..self.runes[index].layers.len() {
                    let id = self.take_id();
                    self.runes[index].layers[layer].id = id;
                }
            }
        }

        let defaults: Vec<f64> = self.axes.custom.iter().map(|axis| axis.default).collect();
        for master in &mut self.masters {
            master.custom_axis_values.truncate(defaults.len());
            let known = master.custom_axis_values.len();
            master.custom_axis_values.extend(&defaults[known..]);
        }
        self.repair_layers();
    }

    /// Renames a rune together with everything that refers to it by name:
    /// components, kerning pairs, metric keys and feature code. Returns the
    /// name that was actually used, or `None` when nothing changed.
    pub fn rename_rune(&mut self, rune_id: u64, name: &str) -> Option<String> {
        let name: String = name.split_whitespace().collect();
        let index = self.runes.iter().position(|rune| rune.id == rune_id)?;
        let old = self.runes[index].name.clone();
        if name.is_empty() || name == old {
            return None;
        }
        let name = self.unique_name(&name);
        self.runes[index].name = name.clone();

        let uses = |shape: &Shape| match shape {
            Shape::Component { component } => component.base == old,
            Shape::Path { path } => path.serifs().any(|(_, serif)| serif.base == old),
        };
        for index in 0..self.runes.len() {
            if self.runes[index]
                .layers
                .iter()
                .any(|layer| layer.shapes.iter().any(uses))
            {
                for layer in &mut self.runes[index].layers {
                    for shape in &mut layer.shapes {
                        match shape {
                            Shape::Component { component } => {
                                if component.base == old {
                                    component.base = name.clone();
                                }
                            }
                            Shape::Path { path } => {
                                let serifs = path.nodes.iter_mut().filter_map(|n| n.serif.as_mut());
                                for serif in serifs.filter(|serif| serif.base == old) {
                                    serif.base = name.clone();
                                }
                            }
                        }
                    }
                }
            }
            for field in MetricField::ALL {
                let Ok(key) = MetricKey::parse(field.key(&self.runes[index])) else {
                    continue;
                };
                if key.target != old {
                    continue;
                }
                let text = if key.offset == 0.0 {
                    format!("={name}")
                } else {
                    format!("={name}{:+}", key.offset)
                };
                let rune = &mut self.runes[index];
                match field {
                    MetricField::Width => rune.width_key = text,
                    MetricField::Lsb => rune.lsb_key = text,
                    MetricField::Rsb => rune.rsb_key = text,
                }
            }
        }
        if self.kerning.iter().any(|pair| {
            (!pair.left_is_group && pair.left == old) || (!pair.right_is_group && pair.right == old)
        }) {
            for pair in &mut self.kerning {
                if !pair.left_is_group && pair.left == old {
                    pair.left = name.clone();
                }
                if !pair.right_is_group && pair.right == old {
                    pair.right = name.clone();
                }
            }
        }
        for feature in &mut self.features {
            feature.code = rename_in_feature_code(&feature.code, &old, &name);
        }
        Some(name)
    }
}
