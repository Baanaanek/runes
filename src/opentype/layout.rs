//! Writes `GSUB`, `GPOS` and `GDEF` from a list of lookups and features.

use std::collections::{BTreeMap, BTreeSet};

use crate::tr;

use super::variation::Store;
use super::write::{small, Bytes, Pool};

pub type Glyphs = BTreeSet<u16>;

/// Adjustment of one glyph: offset and advance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Value {
    pub x: i16,
    pub y: i16,
    pub advance: i16,
    pub advance_y: i16,
}

impl Value {
    pub fn advance(advance: i16) -> Self {
        Self {
            advance,
            ..Self::default()
        }
    }

    /// Bits of the fields that are stored.
    fn format(&self) -> u16 {
        u16::from(self.x != 0)
            | u16::from(self.y != 0) << 1
            | u16::from(self.advance != 0) << 2
            | u16::from(self.advance_y != 0) << 3
    }

    fn write(&self, format: u16, out: &mut Vec<u8>) {
        for (bit, value) in [self.x, self.y, self.advance, self.advance_y]
            .into_iter()
            .enumerate()
        {
            if format & (1 << bit) != 0 {
                out.i16(value);
            }
        }
    }
}

/// A position, with indices into the variation store when it varies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchor {
    pub x: i16,
    pub y: i16,
    pub vary_x: Option<(u16, u16)>,
    pub vary_y: Option<(u16, u16)>,
}

impl Anchor {
    fn build(&self) -> Result<Vec<u8>, String> {
        let mut out = Table::default();
        let varies = self.vary_x.is_some() || self.vary_y.is_some();
        out.bytes
            .u16(if varies { 3 } else { 1 })
            .i16(self.x)
            .i16(self.y);
        if varies {
            for index in [self.vary_x, self.vary_y] {
                match index {
                    Some((outer, inner)) => {
                        let mut device = Vec::new();
                        device.u16(outer).u16(inner).u16(0x8000);
                        out.link(device);
                    }
                    None => {
                        out.bytes.u16(0);
                    }
                }
            }
        }
        out.finish()
    }
}

/// One contextual rule: surroundings in reading order and the lookups that
/// apply at positions of the input. No lookups means "leave it alone".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub before: Vec<Glyphs>,
    pub input: Vec<Glyphs>,
    pub after: Vec<Glyphs>,
    pub actions: Vec<(usize, usize)>,
}

/// Pairs of classes. The classes of one side never overlap.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassPairs {
    pub pairs: Vec<(Glyphs, Glyphs, Value, Value)>,
    /// First value of every pair no class pair names; default kerning.
    pub fill: Value,
    /// Second glyphs that never get `fill`.
    pub unfilled: Glyphs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rules {
    Single(BTreeMap<u16, u16>),
    Multiple(BTreeMap<u16, Vec<u16>>),
    Alternate(BTreeMap<u16, Vec<u16>>),
    Ligature(BTreeMap<Vec<u16>, u16>),
    Context(Vec<Context>),
    Position(BTreeMap<u16, Value>),
    Pair {
        glyphs: BTreeMap<(u16, u16), (Value, Value)>,
        classes: Vec<ClassPairs>,
    },
    /// Entry and exit of every glyph.
    Cursive(BTreeMap<u16, (Option<Anchor>, Option<Anchor>)>),
    /// Marks and the anchors of the glyphs that carry them. Ligatures have one
    /// anchor per component, all others exactly one.
    Marks {
        target: MarkTarget,
        marks: BTreeMap<u16, Anchor>,
        bases: BTreeMap<u16, Vec<Option<Anchor>>>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkTarget {
    Base,
    Ligature,
    Mark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lookup {
    pub flag: u16,
    /// Only these marks count, all others are skipped.
    pub marks: Option<Glyphs>,
    pub rules: Rules,
}

pub const IGNORE_MARKS: u16 = 0x0008;
const USE_MARK_SET: u16 = 0x0010;

impl Lookup {
    pub fn new(rules: Rules) -> Self {
        Self {
            flag: 0,
            marks: None,
            rules,
        }
    }

    /// Longest sequence the lookup has to see.
    fn context(&self) -> usize {
        match &self.rules {
            Rules::Ligature(rules) => rules.keys().map(Vec::len).max().unwrap_or(0),
            Rules::Context(rules) => rules
                .iter()
                .map(|rule| rule.input.len() + rule.after.len())
                .max()
                .unwrap_or(0),
            Rules::Pair { .. } | Rules::Cursive(_) | Rules::Marks { .. } => 2,
            _ => 1,
        }
    }
}

/// Names shown for a stylistic set.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub tag: [u8; 4],
    pub lookups: Vec<usize>,
    pub name: Option<u16>,
}

/// Features of one script and language. `dflt` stands for the default language.
pub type Systems = BTreeMap<([u8; 4], [u8; 4]), BTreeMap<[u8; 4], Vec<usize>>>;

pub const DEFAULT_SCRIPT: [u8; 4] = *b"DFLT";
pub const DEFAULT_LANGUAGE: [u8; 4] = *b"dflt";

/// Lookups that replace the empty default inside a part of the design space:
/// one box (axis, minimum, maximum) and its lookups per entry.
#[derive(Clone, Debug, Default)]
pub struct Conditional {
    pub tag: [u8; 4],
    pub records: Vec<(Vec<(u16, f64, f64)>, Vec<usize>)>,
}

#[derive(Default)]
pub struct Layout {
    pub lookups: Vec<Lookup>,
    pub systems: Systems,
    /// Name ids of stylistic sets.
    pub names: BTreeMap<[u8; 4], u16>,
    pub conditional: Option<Conditional>,
}

impl Layout {
    pub fn is_empty(&self) -> bool {
        self.lookups.is_empty() || (self.systems.is_empty() && self.conditional.is_none())
    }

    pub fn context(&self) -> usize {
        self.lookups.iter().map(Lookup::context).max().unwrap_or(0)
    }

    /// `mark_sets` collects the glyph sets that end up in `GDEF`.
    pub fn build(
        &self,
        substitution: bool,
        mark_sets: &mut Vec<Glyphs>,
    ) -> Result<Vec<u8>, String> {
        let (features, scripts) = self.feature_indices();
        let mut feature_list = Table::default();
        feature_list.bytes.u16(small(features.len())?);
        for feature in &features {
            feature_list.bytes.raw(&feature.tag);
            feature_list.link(build_feature(feature)?);
        }
        let mut script_list = Table::default();
        script_list.bytes.u16(small(scripts.len())?);
        for (script, languages) in &scripts {
            let mut table = Table::default();
            match languages.get(&DEFAULT_LANGUAGE) {
                Some(indices) => table.link(language_system(indices)?),
                None => {
                    table.bytes.u16(0);
                }
            }
            let others: Vec<_> = languages
                .iter()
                .filter(|(tag, _)| **tag != DEFAULT_LANGUAGE)
                .collect();
            table.bytes.u16(small(others.len())?);
            for (language, indices) in others {
                table.bytes.raw(language);
                table.link(language_system(indices)?);
            }
            script_list.bytes.raw(script);
            script_list.link(table.finish()?);
        }
        let lookups = self.lookup_list(substitution, mark_sets)?;

        let variations = match &self.conditional {
            Some(conditional) => feature_variations(conditional, &features)?,
            None => Vec::new(),
        };
        let mut out = Vec::new();
        let header = if variations.is_empty() { 10 } else { 14 };
        out.u16(1).u16(u16::from(!variations.is_empty()));
        let mut offset = header;
        let parts = [script_list.finish()?, feature_list.finish()?, lookups];
        for part in &parts {
            out.u16(small(offset)?);
            offset += part.len();
        }
        if !variations.is_empty() {
            out.u32(offset as u32);
        }
        for part in &parts {
            out.raw(part);
        }
        out.raw(&variations);
        Ok(out)
    }

    /// Equal features of several languages share one entry. Languages that do
    /// not mention a feature inherit it from their script, and scripts inherit
    /// from the default, so no text loses its kerning by naming its language.
    #[allow(clippy::type_complexity)]
    fn feature_indices(&self) -> (Vec<Feature>, BTreeMap<[u8; 4], BTreeMap<[u8; 4], Vec<u16>>>) {
        let conditional = self.conditional.as_ref().map(|conditional| conditional.tag);
        let mut systems = self.systems.clone();
        // Every script needs an entry for text without a language.
        for (script, _) in self
            .systems
            .keys()
            .chain([&(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)])
        {
            systems.entry((*script, DEFAULT_LANGUAGE)).or_default();
        }
        let complete: Systems = systems
            .keys()
            .map(|(script, language)| {
                let mut all: BTreeMap<[u8; 4], Vec<usize>> = BTreeMap::new();
                for key in [
                    (*script, *language),
                    (*script, DEFAULT_LANGUAGE),
                    (DEFAULT_SCRIPT, DEFAULT_LANGUAGE),
                ] {
                    for (tag, lookups) in systems.get(&key).into_iter().flatten() {
                        all.entry(*tag).or_insert_with(|| lookups.clone());
                    }
                }
                all.retain(|_, lookups| !lookups.is_empty());
                if let Some(tag) = conditional {
                    all.entry(tag).or_default();
                }
                ((*script, *language), all)
            })
            .collect();
        let mut features: Vec<Feature> = Vec::new();
        for (tag, lookups) in complete.values().flatten() {
            let feature = Feature {
                tag: *tag,
                lookups: lookups.clone(),
                name: self.names.get(tag).copied(),
            };
            if !features.contains(&feature) {
                features.push(feature);
            }
        }
        features.sort_by(|a, b| (a.tag, &a.lookups).cmp(&(b.tag, &b.lookups)));
        let mut scripts: BTreeMap<[u8; 4], BTreeMap<[u8; 4], Vec<u16>>> = BTreeMap::new();
        for ((script, language), used) in &complete {
            let indices = features
                .iter()
                .enumerate()
                .filter(|(_, feature)| used.get(&feature.tag) == Some(&feature.lookups))
                .map(|(index, _)| index as u16)
                .collect();
            scripts
                .entry(*script)
                .or_default()
                .insert(*language, indices);
        }
        (features, scripts)
    }

    fn lookup_list(
        &self,
        substitution: bool,
        mark_sets: &mut Vec<Glyphs>,
    ) -> Result<Vec<u8>, String> {
        let mut built = Vec::new();
        for lookup in &self.lookups {
            let (kind, subtables) = build_rules(&lookup.rules, substitution)?;
            let mut flag = lookup.flag;
            let mut set = None;
            if let Some(marks) = &lookup.marks {
                flag |= USE_MARK_SET;
                let index = match mark_sets.iter().position(|known| known == marks) {
                    Some(index) => index,
                    None => {
                        mark_sets.push(marks.clone());
                        mark_sets.len() - 1
                    }
                };
                set = Some(small(index)?);
            }
            built.push((kind, flag, set, subtables));
        }
        let total: usize = built
            .iter()
            .map(|(.., subtables)| {
                10 + subtables.iter().map(|table| table.len() + 2).sum::<usize>()
            })
            .sum();
        // Beyond 64 KB every subtable is reached through a 32-bit offset.
        let extended = total > 0xFFF0;
        let extension: u16 = if substitution { 7 } else { 9 };
        let mut list = Vec::new();
        list.u16(small(built.len())?);
        let mut lookups = Vec::new();
        let mut far: Vec<u8> = Vec::new();
        // Positions of the long offsets, with the data they lead to.
        let mut patches: Vec<(usize, usize)> = Vec::new();
        let start = 2 + built.len() * 2;
        for (kind, flag, set, subtables) in built {
            let at = start + lookups.len();
            list.u16(small(at)?);
            lookups.u16(if extended { extension } else { kind });
            lookups.u16(flag).u16(small(subtables.len())?);
            let header = 6 + subtables.len() * 2 + if set.is_some() { 2 } else { 0 };
            let mut offset = header;
            for subtable in &subtables {
                lookups.u16(small(offset)?);
                offset += if extended { 8 } else { subtable.len() };
            }
            if let Some(set) = set {
                lookups.u16(set);
            }
            for subtable in subtables {
                if extended {
                    patches.push((start + lookups.len(), far.len()));
                    lookups.u16(1).u16(kind).u32(0);
                    far.raw(&subtable);
                } else {
                    lookups.raw(&subtable);
                }
            }
        }
        list.raw(&lookups);
        let far_start = list.len();
        for (position, target) in patches {
            let offset = (far_start + target - position) as u32;
            list[position + 4..position + 8].copy_from_slice(&offset.to_be_bytes());
        }
        list.raw(&far);
        Ok(list)
    }
}

fn build_feature(feature: &Feature) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    match feature.name {
        Some(name) => {
            let mut parameters = Vec::new();
            parameters.u16(0).u16(name);
            out.link(parameters);
        }
        None => {
            out.bytes.u16(0);
        }
    }
    out.bytes.u16(small(feature.lookups.len())?);
    for lookup in &feature.lookups {
        out.bytes.u16(small(*lookup)?);
    }
    out.finish()
}

fn language_system(indices: &[u16]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.u16(0).u16(0xFFFF).u16(small(indices.len())?);
    for index in indices {
        out.u16(*index);
    }
    Ok(out)
}

fn feature_variations(conditional: &Conditional, features: &[Feature]) -> Result<Vec<u8>, String> {
    let Some(feature) = features
        .iter()
        .position(|feature| feature.tag == conditional.tag)
    else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    out.u16(1).u16(0).u32(conditional.records.len() as u32);
    let mut data: Vec<u8> = Vec::new();
    let start = 8 + conditional.records.len() * 8;
    for (ranges, lookups) in &conditional.records {
        out.u32((start + data.len()) as u32);
        let mut set = Vec::new();
        set.u16(small(ranges.len())?);
        for index in 0..ranges.len() {
            set.u32((2 + ranges.len() * 4 + index * 8) as u32);
        }
        for (axis, min, max) in ranges {
            set.u16(1).u16(*axis).f2dot14(*min).f2dot14(*max);
        }
        data.raw(&set);
        out.u32((start + data.len()) as u32);
        // One replacement: the feature with its lookups.
        data.u16(1).u16(0).u16(1).u16(small(feature)?).u32(12);
        data.u16(0).u16(small(lookups.len())?);
        for lookup in lookups {
            data.u16(small(*lookup)?);
        }
    }
    out.raw(&data);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Subtables
// ---------------------------------------------------------------------------

/// A table whose 16-bit offsets are filled in at the end. Equal children are
/// stored once.
#[derive(Default)]
struct Table {
    bytes: Vec<u8>,
    links: Vec<(usize, Vec<u8>)>,
}

impl Table {
    fn link(&mut self, child: Vec<u8>) {
        self.links.push((self.bytes.len(), child));
        self.bytes.u16(0);
    }

    fn finish(mut self) -> Result<Vec<u8>, String> {
        let start = self.bytes.len();
        let mut pool = Pool::default();
        for (position, child) in self.links {
            let offset = small(start + pool.add(child))?;
            self.bytes[position..position + 2].copy_from_slice(&offset.to_be_bytes());
        }
        self.bytes.extend(pool.bytes);
        Ok(self.bytes)
    }
}

fn coverage<'a>(glyphs: impl IntoIterator<Item = &'a u16>) -> Vec<u8> {
    let glyphs: Glyphs = glyphs.into_iter().copied().collect();
    let runs = runs(glyphs.iter().map(|glyph| (*glyph, 0)));
    let mut out = Vec::new();
    if runs.len() * 3 < glyphs.len() {
        out.u16(2).u16(runs.len() as u16);
        let mut index = 0;
        for (start, end, _) in runs {
            out.u16(start).u16(end).u16(index);
            index += end - start + 1;
        }
    } else {
        out.u16(1).u16(glyphs.len() as u16);
        for glyph in glyphs {
            out.u16(glyph);
        }
    }
    out
}

/// Glyph classes; glyphs of class 0 are left out.
fn class_definition(classes: &BTreeMap<u16, u16>) -> Vec<u8> {
    let runs = runs(classes.iter().map(|(glyph, class)| (*glyph, *class)));
    let mut out = Vec::new();
    out.u16(2).u16(runs.len() as u16);
    for (start, end, class) in runs {
        out.u16(start).u16(end).u16(class);
    }
    out
}

fn runs(glyphs: impl Iterator<Item = (u16, u16)>) -> Vec<(u16, u16, u16)> {
    let mut runs: Vec<(u16, u16, u16)> = Vec::new();
    for (glyph, class) in glyphs {
        match runs.last_mut() {
            Some((_, end, known)) if *known == class && u32::from(*end) + 1 == u32::from(glyph) => {
                *end = glyph;
            }
            _ => runs.push((glyph, glyph, class)),
        }
    }
    runs
}

/// Lookup type and subtables of one lookup.
fn build_rules(rules: &Rules, substitution: bool) -> Result<(u16, Vec<Vec<u8>>), String> {
    Ok(match rules {
        Rules::Single(map) => (1, vec![single(map)?]),
        Rules::Multiple(map) => (2, split(map, 4, |part| sequences(part))?),
        Rules::Alternate(map) => (3, split(map, 4, |part| sequences(part))?),
        Rules::Ligature(map) => (4, ligatures(map)?),
        Rules::Context(rules) => (
            if substitution { 6 } else { 8 },
            rules.iter().map(context).collect::<Result<_, _>>()?,
        ),
        Rules::Position(map) => (1, vec![position(map)?]),
        Rules::Pair { glyphs, classes } => {
            let mut tables = glyph_pairs(glyphs)?;
            for classes in classes {
                tables.extend(class_pairs(classes)?);
            }
            (2, tables)
        }
        Rules::Cursive(map) => (3, vec![cursive(map)?]),
        Rules::Marks {
            target,
            marks,
            bases,
        } => match target {
            MarkTarget::Base => (4, split(bases, 16, |part| mark_to_base(marks, part))?),
            MarkTarget::Ligature => (5, split(bases, 32, |part| mark_to_ligature(marks, part))?),
            MarkTarget::Mark => (6, split(bases, 16, |part| mark_to_base(marks, part))?),
        },
    })
}

/// Builds one subtable, or several when the glyphs do not fit into one.
fn split<T: Clone>(
    map: &BTreeMap<u16, T>,
    least: usize,
    build: impl Fn(&BTreeMap<u16, T>) -> Result<Vec<u8>, String> + Copy,
) -> Result<Vec<Vec<u8>>, String> {
    if map.len() * least < 0xFFFF {
        if let Ok(table) = build(map) {
            return Ok(vec![table]);
        }
    }
    if map.len() < 2 {
        return build(map).map(|table| vec![table]);
    }
    let half = map.len() / 2;
    let part = |skip: usize, take: usize| -> BTreeMap<u16, T> {
        map.iter()
            .skip(skip)
            .take(take)
            .map(|(key, value)| (*key, value.clone()))
            .collect()
    };
    let mut tables = split(&part(0, half), least, build)?;
    tables.extend(split(&part(half, map.len()), least, build)?);
    Ok(tables)
}

fn single(map: &BTreeMap<u16, u16>) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    let deltas: BTreeSet<u16> = map
        .iter()
        .map(|(from, to)| to.wrapping_sub(*from))
        .collect();
    if deltas.len() == 1 {
        out.bytes.u16(1);
        out.link(coverage(map.keys()));
        out.bytes.u16(*deltas.first().unwrap_or(&0));
    } else {
        out.bytes.u16(2);
        // Behind the glyph list the coverage could be out of reach, but a
        // list of 32,000 replacements does not occur in one lookup.
        out.link(coverage(map.keys()));
        out.bytes.u16(small(map.len())?);
        for glyph in map.values() {
            out.bytes.u16(*glyph);
        }
    }
    out.finish()
}

fn sequences(map: &BTreeMap<u16, Vec<u16>>) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    out.bytes.u16(1);
    out.link(coverage(map.keys()));
    out.bytes.u16(small(map.len())?);
    for glyphs in map.values() {
        let mut sequence = Vec::new();
        sequence.u16(small(glyphs.len())?);
        for glyph in glyphs {
            sequence.u16(*glyph);
        }
        out.link(sequence);
    }
    out.finish()
}

fn ligatures(map: &BTreeMap<Vec<u16>, u16>) -> Result<Vec<Vec<u8>>, String> {
    let mut sets: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
    for (glyphs, ligature) in map {
        sets.entry(glyphs[0])
            .or_default()
            .push((glyphs.clone(), *ligature));
    }
    for set in sets.values_mut() {
        // The first match wins, so `f f i` has to come before `f f`.
        set.sort_by_key(|(glyphs, _)| std::cmp::Reverse(glyphs.len()));
    }
    split(&sets, 8, |sets| {
        let mut out = Table::default();
        out.bytes.u16(1);
        out.link(coverage(sets.keys()));
        out.bytes.u16(small(sets.len())?);
        for rules in sets.values() {
            let mut set = Table::default();
            set.bytes.u16(small(rules.len())?);
            for (glyphs, ligature) in rules {
                let mut rule = Vec::new();
                rule.u16(*ligature).u16(small(glyphs.len())?);
                for glyph in &glyphs[1..] {
                    rule.u16(*glyph);
                }
                set.link(rule);
            }
            out.link(set.finish()?);
        }
        out.finish()
    })
}

fn context(rule: &Context) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    out.bytes.u16(3);
    // The text before is stored from the nearest glyph outwards.
    let before: Vec<&Glyphs> = rule.before.iter().rev().collect();
    let input: Vec<&Glyphs> = rule.input.iter().collect();
    let after: Vec<&Glyphs> = rule.after.iter().collect();
    for part in [before, input, after] {
        out.bytes.u16(small(part.len())?);
        for glyphs in part {
            out.link(coverage(glyphs));
        }
    }
    out.bytes.u16(small(rule.actions.len())?);
    for (index, lookup) in &rule.actions {
        out.bytes.u16(small(*index)?).u16(small(*lookup)?);
    }
    out.finish()
}

fn position(map: &BTreeMap<u16, Value>) -> Result<Vec<u8>, String> {
    let format = map
        .values()
        .fold(0, |format, value| format | value.format());
    let mut out = Table::default();
    let equal = map.values().all(|value| Some(value) == map.values().next());
    out.bytes.u16(if equal { 1 } else { 2 });
    out.link(coverage(map.keys()));
    out.bytes.u16(format);
    if equal {
        map.values()
            .next()
            .copied()
            .unwrap_or_default()
            .write(format, &mut out.bytes);
    } else {
        out.bytes.u16(small(map.len())?);
        for value in map.values() {
            value.write(format, &mut out.bytes);
        }
    }
    out.finish()
}

fn glyph_pairs(pairs: &BTreeMap<(u16, u16), (Value, Value)>) -> Result<Vec<Vec<u8>>, String> {
    if pairs.is_empty() {
        return Ok(Vec::new());
    }
    let mut sets: BTreeMap<u16, Vec<(u16, Value, Value)>> = BTreeMap::new();
    for ((left, right), (a, b)) in pairs {
        sets.entry(*left).or_default().push((*right, *a, *b));
    }
    split(&sets, 4, |sets| {
        let all = || sets.values().flatten();
        let first = all().fold(0, |format, (_, value, _)| format | value.format());
        let second = all().fold(0, |format, (.., value)| format | value.format());
        // At least one field keeps tables with nothing but zeros valid.
        let first = if first | second == 0 { 4 } else { first };
        let mut out = Table::default();
        out.bytes.u16(1);
        out.link(coverage(sets.keys()));
        out.bytes.u16(first).u16(second).u16(small(sets.len())?);
        for rules in sets.values() {
            let mut set = Vec::new();
            set.u16(small(rules.len())?);
            for (right, a, b) in rules {
                set.u16(*right);
                a.write(first, &mut set);
                b.write(second, &mut set);
            }
            out.link(set);
        }
        out.finish()
    })
}

fn class_pairs(classes: &ClassPairs) -> Result<Vec<Vec<u8>>, String> {
    let mut lefts: Vec<&Glyphs> = Vec::new();
    let mut rights: Vec<Glyphs> = Vec::new();
    for (left, right, ..) in &classes.pairs {
        if !lefts.contains(&left) {
            lefts.push(left);
        }
        if !rights.contains(right) {
            rights.push(right.clone());
        }
    }
    if lefts.is_empty() {
        return Ok(Vec::new());
    }
    // Glyphs that must not get the fill form one more class, kept at zero.
    let filled = classes.fill != Value::default();
    let unfilled: Glyphs = classes
        .unfilled
        .iter()
        .filter(|glyph| filled && !rights.iter().any(|right| right.contains(glyph)))
        .copied()
        .collect();
    let named = rights.len();
    if !unfilled.is_empty() {
        rights.push(unfilled);
    }
    let all = || classes.pairs.iter();
    let first = all().fold(classes.fill.format(), |format, (.., value, _)| {
        format | value.format()
    });
    let second = all().fold(0, |format, (.., value)| format | value.format());
    let first = if first | second == 0 { 4 } else { first };
    let size = 2 * (first.count_ones() + second.count_ones()) as usize;
    let values: BTreeMap<(usize, usize), (Value, Value)> = classes
        .pairs
        .iter()
        .rev()
        .filter_map(|(left, right, a, b)| {
            let left = lefts.iter().position(|known| *known == left)?;
            let right = rights.iter().position(|known| known == right)?;
            Some(((left, right), (*a, *b)))
        })
        .collect();
    let second_classes: BTreeMap<u16, u16> = rights
        .iter()
        .enumerate()
        .flat_map(|(class, glyphs)| glyphs.iter().map(move |glyph| (*glyph, class as u16 + 1)))
        .collect();
    let second_definition = class_definition(&second_classes);
    // The matrix precedes everything it refers to, so wide ones are divided.
    let row = size * (rights.len() + 1);
    let rows = ((60_000usize.saturating_sub(second_definition.len() * 2)) / row).max(1);
    lefts
        .chunks(rows)
        .enumerate()
        .map(|(chunk, lefts)| {
            let mut out = Table::default();
            out.bytes.u16(2);
            out.link(coverage(lefts.iter().copied().flatten()));
            out.bytes.u16(first).u16(second);
            let first_classes: BTreeMap<u16, u16> = lefts
                .iter()
                .enumerate()
                .flat_map(|(class, glyphs)| glyphs.iter().map(move |glyph| (*glyph, class as u16)))
                .filter(|(_, class)| *class > 0)
                .collect();
            out.link(class_definition(&first_classes));
            out.link(second_definition.clone());
            out.bytes
                .u16(small(lefts.len())?)
                .u16(small(rights.len() + 1)?);
            for left in 0..lefts.len() {
                for right in 0..=rights.len() {
                    // Class 0 holds every glyph no class names.
                    let (a, b) = match right.checked_sub(1) {
                        Some(right) if right >= named => Default::default(),
                        Some(right) => values
                            .get(&(chunk * rows + left, right))
                            .copied()
                            .unwrap_or((classes.fill, Value::default())),
                        None => (classes.fill, Value::default()),
                    };
                    a.write(first, &mut out.bytes);
                    b.write(second, &mut out.bytes);
                }
            }
            out.finish()
        })
        .collect()
}

fn cursive(map: &BTreeMap<u16, (Option<Anchor>, Option<Anchor>)>) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    out.bytes.u16(1);
    out.link(coverage(map.keys()));
    out.bytes.u16(small(map.len())?);
    for (entry, exit) in map.values() {
        for anchor in [entry, exit] {
            match anchor {
                Some(anchor) => out.link(anchor.build()?),
                None => {
                    out.bytes.u16(0);
                }
            }
        }
    }
    out.finish()
}

fn mark_array(marks: &BTreeMap<u16, Anchor>) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    out.bytes.u16(small(marks.len())?);
    for anchor in marks.values() {
        out.bytes.u16(0);
        out.link(anchor.build()?);
    }
    out.finish()
}

fn mark_to_base(
    marks: &BTreeMap<u16, Anchor>,
    bases: &BTreeMap<u16, Vec<Option<Anchor>>>,
) -> Result<Vec<u8>, String> {
    let mut array = Table::default();
    array.bytes.u16(small(bases.len())?);
    for anchors in bases.values() {
        match anchors.first().copied().flatten() {
            Some(anchor) => array.link(anchor.build()?),
            None => {
                array.bytes.u16(0);
            }
        }
    }
    mark_table(marks, bases.keys(), array.finish()?)
}

fn mark_to_ligature(
    marks: &BTreeMap<u16, Anchor>,
    bases: &BTreeMap<u16, Vec<Option<Anchor>>>,
) -> Result<Vec<u8>, String> {
    let mut array = Table::default();
    array.bytes.u16(small(bases.len())?);
    for components in bases.values() {
        let mut ligature = Table::default();
        ligature.bytes.u16(small(components.len())?);
        for anchor in components {
            match anchor {
                Some(anchor) => ligature.link(anchor.build()?),
                None => {
                    ligature.bytes.u16(0);
                }
            }
        }
        array.link(ligature.finish()?);
    }
    mark_table(marks, bases.keys(), array.finish()?)
}

fn mark_table<'a>(
    marks: &BTreeMap<u16, Anchor>,
    bases: impl Iterator<Item = &'a u16>,
    array: Vec<u8>,
) -> Result<Vec<u8>, String> {
    let mut out = Table::default();
    out.bytes.u16(1);
    out.link(coverage(marks.keys()));
    out.link(coverage(bases));
    out.bytes.u16(1);
    out.link(mark_array(marks)?);
    out.link(array);
    out.finish()
}

// ---------------------------------------------------------------------------
// GDEF
// ---------------------------------------------------------------------------

pub fn gdef(
    classes: &BTreeMap<u16, u16>,
    mark_sets: &[Glyphs],
    store: &Store,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let minor = match (store.is_empty(), mark_sets.is_empty()) {
        (false, _) => 3,
        (true, false) => 2,
        (true, true) => 0,
    };
    let mut sets = Vec::new();
    if !mark_sets.is_empty() {
        sets.u16(1).u16(small(mark_sets.len())?);
        let mut data: Vec<u8> = Vec::new();
        for set in mark_sets {
            sets.u32((4 + mark_sets.len() * 4 + data.len()) as u32);
            data.raw(&coverage(set));
        }
        sets.raw(&data);
    }
    let definition = class_definition(classes);
    let header = 12 + if minor >= 2 { 2 } else { 0 } + if minor >= 3 { 4 } else { 0 };
    out.u16(1)
        .u16(minor)
        .u16(small(header)?)
        .u16(0)
        .u16(0)
        .u16(0);
    let after = header + definition.len();
    if minor >= 2 {
        out.u16(if sets.is_empty() { 0 } else { small(after)? });
    }
    if minor >= 3 {
        out.u32((after + sets.len()) as u32);
    }
    out.raw(&definition).raw(&sets);
    if minor >= 3 {
        out.raw(&store.build()?);
    }
    Ok(out)
}

/// Four characters, filled with spaces.
pub fn tag(text: &str) -> Result<[u8; 4], String> {
    let text = text.trim();
    if !(1..=4).contains(&text.len()) || !text.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(tr!("\"{}\" is not a valid tag.", text));
    }
    let mut tag = [b' '; 4];
    tag[..text.len()].copy_from_slice(text.as_bytes());
    Ok(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_runs_are_stored_as_ranges() {
        let range: Vec<u16> = (10..30).collect();
        assert_eq!(coverage(&range), [0, 2, 0, 1, 0, 10, 0, 29, 0, 0]);
        assert_eq!(coverage(&[3, 1]), [0, 1, 0, 2, 0, 1, 0, 3]);
    }

    #[test]
    fn large_tables_use_extension_lookups() {
        let pairs = (0..200u16)
            .flat_map(|left| (0..200u16).map(move |right| (left, right)))
            .map(|key| {
                (
                    key,
                    (Value::advance((key.0 + key.1) as i16), Value::default()),
                )
            })
            .collect();
        let mut layout = Layout::default();
        layout.lookups.push(Lookup::new(Rules::Pair {
            glyphs: pairs,
            classes: Vec::new(),
        }));
        layout
            .systems
            .entry((DEFAULT_SCRIPT, DEFAULT_LANGUAGE))
            .or_default()
            .insert(*b"kern", vec![0]);
        let table = layout.build(false, &mut Vec::new()).unwrap();
        let lookup_list = usize::from(u16::from_be_bytes([table[8], table[9]]));
        let lookup = lookup_list
            + usize::from(u16::from_be_bytes([
                table[lookup_list + 2],
                table[lookup_list + 3],
            ]));
        assert_eq!(table[lookup + 1], 9, "extension positioning");
        assert!(table[lookup + 5] > 1, "several subtables");
    }

    #[test]
    fn languages_inherit_features_from_their_script() {
        let mut layout = Layout::default();
        layout.lookups = vec![
            Lookup::new(Rules::Single([(1, 2)].into())),
            Lookup::new(Rules::Single([(1, 3)].into())),
        ];
        layout
            .systems
            .entry((DEFAULT_SCRIPT, DEFAULT_LANGUAGE))
            .or_default()
            .insert(*b"salt", vec![0]);
        layout
            .systems
            .entry((*b"latn", *b"DEU "))
            .or_default()
            .insert(*b"locl", vec![1]);
        let (features, scripts) = layout.feature_indices();
        assert_eq!(features.len(), 2);
        assert_eq!(scripts[b"latn"][b"DEU "], [0, 1]);
        assert_eq!(scripts[b"DFLT"][b"dflt"], [1]);
    }
}
