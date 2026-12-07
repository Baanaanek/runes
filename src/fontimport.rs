//! Import an existing OpenType font (CFF or TrueType outlines) as a new Runes
//! document. The parser handles charstring and glyf outlines, cmap mappings,
//! horizontal metrics and kerning; the result is a normal single-master font.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use ttf_parser::gpos::{AnchorMatrix, MarkArray, PairAdjustment, PositioningSubtable};
use ttf_parser::{name_id, Face, GlyphId, OutlineBuilder, Tag};

use crate::i18n::t;
use crate::model::{
    handles_are_collinear, Anchor, Category, Font, KerningPair, Layer, Node, RPath, Rune, Shape, P,
};
use crate::tr;

#[derive(Default)]
struct Builder {
    paths: Vec<RPath>,
    nodes: Vec<Node>,
}

impl Builder {
    fn finish(&mut self, closed: bool) {
        let mut nodes = std::mem::take(&mut self.nodes);
        if closed && nodes.len() > 1 {
            // Formats without an implicit closing segment repeat the first
            // point. Its incoming handle belongs to the curve that closes the
            // contour and must survive the merge.
            let first = nodes[0].pos;
            if nodes.last().is_some_and(|last| last.pos.dist(first) < 1e-6) {
                if let Some(last) = nodes.pop() {
                    nodes[0].hin = last.hin;
                }
            }
        }
        if nodes.len() < 2 {
            return;
        }
        for node in &mut nodes {
            node.smooth = handles_are_collinear(node.hin, node.hout);
        }
        self.paths.push(RPath::new(nodes, closed));
    }

    fn current(&self) -> P {
        self.nodes.last().map(|node| node.pos).unwrap_or(P::ZERO)
    }

    fn cubic(&mut self, c1: P, c2: P, end: P) {
        if let Some(last) = self.nodes.last_mut() {
            last.hout = c1.sub(last.pos);
        }
        self.nodes.push(Node::curve(end, c2.sub(end), P::ZERO));
    }
}

fn point(x: f32, y: f32) -> P {
    P::new(f64::from(x), f64::from(y))
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish(false);
        self.nodes.push(Node::corner(f64::from(x), f64::from(y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.nodes.push(Node::corner(f64::from(x), f64::from(y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (start, control, end) = (self.current(), point(x1, y1), point(x, y));
        self.cubic(
            start.lerp(control, 2.0 / 3.0),
            end.lerp(control, 2.0 / 3.0),
            end,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.cubic(point(x1, y1), point(x2, y2), point(x, y));
    }

    fn close(&mut self) {
        self.finish(true);
    }
}

/// The best text for one of the given name ids, tried in order. English wins
/// over other languages, because it is the one every font carries.
fn face_name(face: &Face, wanted: &[u16]) -> Option<String> {
    wanted.iter().find_map(|id| {
        let names: Vec<_> = face
            .names()
            .into_iter()
            .filter(|name| name.name_id == *id)
            .collect();
        names
            .iter()
            .filter(|name| name.language_id == 0x0409)
            .chain(names.iter())
            .filter_map(|name| name.to_string())
            .map(|text| text.trim().to_string())
            .find(|text| !text.is_empty())
    })
}

fn outlines(face: &Face, glyph: GlyphId) -> Vec<Shape> {
    let mut builder = Builder::default();
    let _ = face.outline_glyph(glyph, &mut builder);
    builder.finish(false);
    builder
        .paths
        .into_iter()
        .map(|path| Shape::Path { path })
        .collect()
}

/// Imports a `.otf`, `.ttf` or `.ttc` face. CFF, CFF2 and TrueType outlines
/// are all supported because ttf-parser expands them through one builder.
pub fn import_font(path: &Path) -> Result<Font, String> {
    let data = std::fs::read(path).map_err(|error| {
        tr!(
            "Could not read {}: {}",
            path.display().to_string(),
            error.to_string()
        )
    })?;
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| t("Imported font").to_string());
    import_bytes(&data, &stem)
}

/// Imports font data that is already in memory.
pub fn import_bytes(data: &[u8], fallback_name: &str) -> Result<Font, String> {
    let face = Face::parse(data, 0)
        .map_err(|error| tr!("Not a readable OpenType font: {}", error.to_string()))?;
    if face.number_of_glyphs() == 0 {
        return Err(t("The font has no glyphs.").to_string());
    }
    let mut font = Font::new(fallback_name);
    import_metadata(&face, &mut font);
    let style = font.masters[0].name.clone();

    let mut unicodes: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
    for subtable in face.tables().cmap.iter().flat_map(|cmap| cmap.subtables) {
        if !subtable.is_unicode() {
            continue;
        }
        subtable.codepoints(|code| {
            if char::from_u32(code).is_none() {
                return;
            }
            if let Some(glyph) = subtable.glyph_index(code).filter(|glyph| glyph.0 != 0) {
                let codes = unicodes.entry(glyph.0).or_default();
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
        });
    }

    let mut used_names = HashSet::new();
    let mut names = vec![None; usize::from(face.number_of_glyphs())];
    for gid in 0..face.number_of_glyphs() {
        let glyph = GlyphId(gid);
        let shapes = outlines(&face, glyph);
        if gid == 0 && shapes.is_empty() {
            continue;
        }
        let mut codes = unicodes.remove(&gid).unwrap_or_default();
        codes.sort_unstable();
        let stored = face.glyph_name(glyph).filter(|name| !name.is_empty());
        let base = match (gid, stored, codes.first()) {
            (0, ..) => ".notdef".to_string(),
            (_, Some(name), _) if name != ".notdef" => name.to_string(),
            (_, _, Some(code)) => crate::glyphsets::name_for(*code),
            _ => format!("glyph{gid:05}"),
        };
        let mut name = base.clone();
        let mut number = 1;
        while !used_names.insert(name.clone()) {
            name = format!("{base}.{number:03}");
            number += 1;
        }
        names[usize::from(gid)] = Some(name.clone());
        let mut codes = codes.into_iter();
        let mut rune = Rune::new(font.take_id(), name, codes.next());
        rune.extra_unicodes = codes.collect();
        crate::glyphsets::assign_unicode_info(&mut rune);
        let advance = face
            .glyph_hor_advance(glyph)
            .map(f64::from)
            .unwrap_or_else(|| font.default_width());
        let mut layer = Layer::new_master(font.take_id(), &style, 0, advance);
        layer.shapes = shapes;
        rune.layers.push(layer);
        font.runes.push(rune);
    }
    if font.runes.iter().all(|rune| rune.name == ".notdef") {
        return Err(t("The font contains only .notdef.").to_string());
    }
    font.master_order = font.masters.iter().map(|master| master.id).collect();
    import_kerning(&face, &names, &mut font);
    import_anchors(&face, &names, &mut font);
    font.sync_sidebearings();
    Ok(font)
}

/// The GPOS features whose pair adjustments are horizontal kerning.
const KERNING_FEATURES: [&[u8; 4]; 2] = [b"kern", b"dist"];

/// A glyph pair and the advance change it gets.
type GlyphPairs = HashMap<(u16, u16), i32>;

/// Reads horizontal kerning: the pair lookups of the `kern` and `dist`
/// features, or the old `kern` table when the font has no such lookups.
///
/// Inside one lookup the first subtable that applies to a pair wins. Separate
/// lookups add up, as they do when a shaper applies them one after another.
fn import_kerning(face: &Face, names: &[Option<String>], font: &mut Font) {
    let count = face.number_of_glyphs();
    let mut reader = KerningReader::new(names);
    // Every pair a lookup touches, with the sum over all lookups. Only needed
    // when more than one lookup kerns, to correct the overlaps.
    let mut totals: Option<GlyphPairs> = None;
    if let Some(gpos) = face.tables().gpos {
        let mut indices: Vec<u16> = gpos
            .features
            .into_iter()
            .filter(|feature| {
                KERNING_FEATURES
                    .iter()
                    .any(|tag| feature.tag == Tag::from_bytes(tag))
            })
            .flat_map(|feature| feature.lookup_indices)
            .collect();
        // A lookup shared by two features still runs once.
        indices.sort_unstable();
        indices.dedup();
        let lookups: Vec<_> = indices
            .into_iter()
            .filter_map(|index| gpos.lookups.get(index))
            .filter(|lookup| {
                (0..lookup.subtables.len()).any(|index| {
                    matches!(
                        lookup.subtables.get::<PositioningSubtable>(index),
                        Some(PositioningSubtable::Pair(_))
                    )
                })
            })
            .collect();
        if lookups.len() > 1 {
            totals = Some(GlyphPairs::new());
        }
        for lookup in &lookups {
            reader.next_lookup();
            let flat = read_pair_lookup(lookup, count, &mut reader, totals.is_some());
            if let Some(totals) = totals.as_mut() {
                for (key, value) in flat {
                    *totals.entry(key).or_default() += value;
                }
            }
        }
    }
    // Zeros alone are no kerning: the old table may still have some.
    if reader.pairs.values().all(|(value, _)| *value == 0) {
        reader.pairs.clear();
        totals = None;
        for subtable in face
            .tables()
            .kern
            .into_iter()
            .flat_map(|kern| kern.subtables)
        {
            if !subtable.horizontal || subtable.variable || subtable.has_cross_stream {
                continue;
            }
            if let ttf_parser::kern::Format::Format0(table) = subtable.format {
                for pair in table.pairs {
                    reader.glyph_pair(pair.left().0, pair.right().0, pair.value);
                }
            }
        }
    }
    reader.finish(font, totals.as_ref());
}

/// Reads the pair subtables of one lookup into `reader`. With `flatten` it
/// also returns the value of every glyph pair the lookup touches.
fn read_pair_lookup(
    lookup: &ttf_parser::opentype_layout::Lookup,
    count: u16,
    reader: &mut KerningReader,
    flatten: bool,
) -> GlyphPairs {
    let mut flat = GlyphPairs::new();
    // A first glyph that a class subtable covers is done for this lookup;
    // later subtables never see it.
    let mut claimed = HashSet::new();
    for index in 0..lookup.subtables.len() {
        match lookup.subtables.get::<PositioningSubtable>(index) {
            Some(PositioningSubtable::Pair(PairAdjustment::Format1 { coverage, sets })) => {
                for first in (0..count).filter(|first| !claimed.contains(first)) {
                    let Some(set) = coverage.get(GlyphId(first)).and_then(|i| sets.get(i)) else {
                        continue;
                    };
                    for second in 0..count {
                        if let Some((record, _)) = set.get(GlyphId(second)) {
                            reader.glyph_pair(first, second, record.x_advance);
                            if flatten {
                                flat.entry((first, second))
                                    .or_insert(i32::from(record.x_advance));
                            }
                        }
                    }
                }
            }
            Some(PositioningSubtable::Pair(PairAdjustment::Format2 {
                coverage,
                classes,
                matrix,
            })) => {
                let mut firsts: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
                let mut seconds: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
                for gid in 0..count {
                    let glyph = GlyphId(gid);
                    if coverage.contains(glyph) && claimed.insert(gid) {
                        firsts.entry(classes.0.get(glyph)).or_default().push(gid);
                    }
                    // Class 0 on the right is every glyph the class
                    // definition leaves out; it kerns like any other class.
                    // `.notdef` never follows a real glyph in text.
                    if gid != 0 {
                        seconds.entry(classes.1.get(glyph)).or_default().push(gid);
                    }
                }
                for (first, lefts) in &firsts {
                    let row: Vec<(&[u16], i16)> = seconds
                        .iter()
                        .filter_map(|(second, rights)| {
                            let (record, _) = matrix.get((*first, *second))?;
                            (record.x_advance != 0).then_some((rights.as_slice(), record.x_advance))
                        })
                        .collect();
                    if row.is_empty() {
                        continue;
                    }
                    if flatten {
                        for (rights, value) in &row {
                            for left in lefts {
                                for right in *rights {
                                    flat.entry((*left, *right)).or_insert(i32::from(*value));
                                }
                            }
                        }
                    }
                    let lefts = reader.sides(0, lefts);
                    for (rights, value) in row {
                        let rights = reader.sides(1, rights);
                        for left in &lefts {
                            for right in &rights {
                                reader.add(left.clone(), right.clone(), value);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    flat
}

/// The marks of one mark class and where each one attaches.
type MarkClass = BTreeMap<u16, P>;

/// Turns the attachment lookups of `GPOS` back into anchors: a mark gets
/// `_top`, the glyph it sits on `top`, a ligature `top_1`, `top_2` …
///
/// OpenType keeps no anchor names, only numbered classes. A class is named
/// after where its marks attach (`top`, `bottom` or `center`), and a class of
/// another lookup with the same marks at the same places gets the same name,
/// so that the `mark` and `mkmk` lookups of one anchor meet again.
fn import_anchors(face: &Face, names: &[Option<String>], font: &mut Font) {
    let Some(gpos) = face.tables().gpos else {
        return;
    };
    let mut reader = AnchorReader {
        classes: Vec::new(),
        anchors: BTreeMap::new(),
        marks: BTreeSet::new(),
        x_height: font.masters[0].x_height,
    };
    let mut indices: Vec<u16> = gpos
        .features
        .into_iter()
        .flat_map(|feature| feature.lookup_indices)
        .collect();
    indices.sort_unstable();
    indices.dedup();
    for lookup in indices
        .into_iter()
        .filter_map(|index| gpos.lookups.get(index))
    {
        for index in 0..lookup.subtables.len() {
            match lookup.subtables.get::<PositioningSubtable>(index) {
                Some(PositioningSubtable::MarkToBase(table)) => {
                    let names = reader.mark_classes(&table.mark_coverage, &table.marks, face);
                    reader.attach(&table.base_coverage, &table.anchors, &names, face);
                }
                Some(PositioningSubtable::MarkToMark(table)) => {
                    let names = reader.mark_classes(&table.mark1_coverage, &table.marks, face);
                    reader.attach(&table.mark2_coverage, &table.mark2_matrix, &names, face);
                }
                Some(PositioningSubtable::MarkToLigature(table)) => {
                    let names = reader.mark_classes(&table.mark_coverage, &table.marks, face);
                    for glyph in 0..face.number_of_glyphs() {
                        let Some(matrix) = table
                            .ligature_coverage
                            .get(GlyphId(glyph))
                            .and_then(|index| table.ligature_array.get(index))
                        else {
                            continue;
                        };
                        // One row per component, numbered from 1.
                        for component in 0..matrix.rows {
                            for (class, name) in names.iter().enumerate() {
                                if let Some(at) = matrix.get(component, class as u16) {
                                    let name = format!("{name}_{}", component + 1);
                                    reader.add(
                                        glyph,
                                        name,
                                        point(f32::from(at.x), f32::from(at.y)),
                                    );
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let index: HashMap<&str, usize> = font
        .runes
        .iter()
        .enumerate()
        .map(|(index, rune)| (rune.name.as_str(), index))
        .collect();
    let mut found = Vec::new();
    for (glyph, anchors) in reader.anchors {
        if let Some(&rune) = names
            .get(usize::from(glyph))
            .and_then(Option::as_ref)
            .and_then(|name| index.get(name.as_str()))
        {
            found.push((rune, reader.marks.contains(&glyph), anchors));
        }
    }
    for (rune, is_mark, anchors) in found {
        let rune = &mut font.runes[rune];
        // Only marks are placed by mark anchors when the font is exported.
        if is_mark && rune.category != Category::Mark {
            rune.category = Category::Mark;
            rune.sub_category.clear();
        }
        if let Some(layer) = rune.layers.first_mut() {
            layer.anchors.extend(anchors);
        }
    }
}

struct AnchorReader {
    /// Every named class so far.
    classes: Vec<(String, MarkClass)>,
    anchors: BTreeMap<u16, Vec<Anchor>>,
    /// Glyphs that attach to others as marks.
    marks: BTreeSet<u16>,
    x_height: f64,
}

impl AnchorReader {
    /// Names the classes of one subtable and gives its marks their `_name`.
    fn mark_classes(
        &mut self,
        coverage: &ttf_parser::opentype_layout::Coverage,
        marks: &MarkArray,
        face: &Face,
    ) -> Vec<String> {
        let mut classes: BTreeMap<u16, MarkClass> = BTreeMap::new();
        for glyph in 0..face.number_of_glyphs() {
            let Some((class, at)) = coverage
                .get(GlyphId(glyph))
                .and_then(|index| marks.get(index))
            else {
                continue;
            };
            classes
                .entry(class)
                .or_default()
                .insert(glyph, point(f32::from(at.x), f32::from(at.y)));
        }
        let count = classes
            .keys()
            .next_back()
            .map_or(0, |last| usize::from(*last) + 1);
        let mut names: Vec<String> = Vec::with_capacity(count);
        for class in 0..count as u16 {
            let marks = classes.remove(&class).unwrap_or_default();
            let name = self.class_name(&marks, &names);
            for (glyph, at) in &marks {
                self.marks.insert(*glyph);
                self.add(*glyph, format!("_{name}"), *at);
            }
            names.push(name);
        }
        names
    }

    /// An earlier class that holds some of these marks at the same places is
    /// the same anchor; otherwise the marks' height picks a new name.
    fn class_name(&mut self, marks: &MarkClass, taken: &[String]) -> String {
        let same = self.classes.iter_mut().find(|(name, known)| {
            !taken.contains(name)
                && marks.iter().any(|(glyph, _)| known.contains_key(glyph))
                && marks
                    .iter()
                    .all(|(glyph, at)| known.get(glyph).is_none_or(|known| known == at))
        });
        if let Some((name, known)) = same {
            known.extend(marks.iter().map(|(glyph, at)| (*glyph, *at)));
            return name.clone();
        }
        let height = if marks.is_empty() {
            0.0
        } else {
            marks.values().map(|at| at.y).sum::<f64>() / marks.len() as f64
        };
        let base = if height >= self.x_height * 0.5 {
            "top"
        } else if height <= self.x_height * 0.15 {
            "bottom"
        } else {
            "center"
        };
        let mut name = base.to_string();
        let mut number = 1;
        while self.classes.iter().any(|(known, _)| *known == name) || taken.contains(&name) {
            name = format!("{base}.{number}");
            number += 1;
        }
        self.classes.push((name.clone(), marks.clone()));
        name
    }

    /// Gives every glyph of `coverage` the anchors of its matrix row.
    fn attach(
        &mut self,
        coverage: &ttf_parser::opentype_layout::Coverage,
        matrix: &AnchorMatrix,
        names: &[String],
        face: &Face,
    ) {
        for glyph in 0..face.number_of_glyphs() {
            let Some(row) = coverage.get(GlyphId(glyph)) else {
                continue;
            };
            for (class, name) in names.iter().enumerate() {
                if let Some(at) = matrix.get(row, class as u16) {
                    self.add(glyph, name.clone(), point(f32::from(at.x), f32::from(at.y)));
                }
            }
        }
    }

    /// The first position of a name on a glyph counts.
    fn add(&mut self, glyph: u16, name: String, pos: P) {
        let anchors = self.anchors.entry(glyph).or_default();
        if !anchors.iter().any(|anchor| anchor.name == name) {
            anchors.push(Anchor { name, pos });
        }
    }
}

/// One side of a kerning pair: a rune name, or a group name with `true`.
type Side = (String, bool);

/// Collects kerning in the order the font applies it and turns OpenType
/// classes into kerning groups. Inside one lookup the first value for a pair
/// wins; the values of separate lookups add up.
struct KerningReader<'a> {
    names: &'a [Option<String>],
    /// The group of each glyph and the glyphs of each group, for the first
    /// (left) and the second (right) side.
    groups: [HashMap<u16, String>; 2],
    members: [BTreeMap<String, BTreeSet<u16>>; 2],
    /// The value of each pair and the lookup that last changed it.
    pairs: BTreeMap<(Side, Side), (i32, usize)>,
    lookup: usize,
}

impl<'a> KerningReader<'a> {
    fn new(names: &'a [Option<String>]) -> Self {
        Self {
            names,
            groups: Default::default(),
            members: Default::default(),
            pairs: BTreeMap::new(),
            lookup: 0,
        }
    }

    /// Starts the next lookup: its values add to those read so far.
    fn next_lookup(&mut self) {
        self.lookup += 1;
    }

    fn name(&self, gid: u16) -> Option<&'a String> {
        self.names.get(usize::from(gid)).and_then(Option::as_ref)
    }

    /// A zero is kept for now: it is an exception that keeps a later group
    /// value from the pair. `finish` drops the zeros that override nothing.
    fn add(&mut self, left: Side, right: Side, value: i16) {
        use std::collections::btree_map::Entry;
        let (lookup, value) = (self.lookup, i32::from(value));
        match self.pairs.entry((left, right)) {
            Entry::Vacant(entry) => {
                entry.insert((value, lookup));
            }
            Entry::Occupied(mut entry) if entry.get().1 != lookup => {
                let sum = entry.get().0 + value;
                entry.insert((sum, lookup));
            }
            Entry::Occupied(_) => {}
        }
    }

    fn glyph_pair(&mut self, first: u16, second: u16, value: i16) {
        if let (Some(left), Some(right)) = (self.name(first), self.name(second)) {
            self.add((left.clone(), false), (right.clone(), false), value);
        }
    }

    /// Stands for the glyphs of one class as exactly as the groups allow:
    /// groups that lie wholly inside the class are reused, glyphs without a
    /// group form a new one named after the first of them, and a glyph whose
    /// group reaches beyond the class kerns on its own.
    fn sides(&mut self, side: usize, glyphs: &[u16]) -> Vec<Side> {
        let class: BTreeSet<u16> = glyphs
            .iter()
            .copied()
            .filter(|g| self.name(*g).is_some())
            .collect();
        let mut sides = Vec::new();
        let mut fresh = Vec::new();
        for glyph in &class {
            match self.groups[side].get(glyph) {
                None => fresh.push(*glyph),
                Some(group) if self.members[side][group].is_subset(&class) => {
                    let group = (group.clone(), true);
                    if !sides.contains(&group) {
                        sides.push(group);
                    }
                }
                Some(_) => sides.extend(self.name(*glyph).map(|name| (name.clone(), false))),
            }
        }
        if let Some(base) = fresh.first().and_then(|first| self.name(*first)) {
            let mut group = base.clone();
            let mut number = 1;
            while self.members[side].contains_key(&group) {
                group = format!("{base}.{number}");
                number += 1;
            }
            for glyph in &fresh {
                self.groups[side].insert(*glyph, group.clone());
            }
            self.members[side].insert(group.clone(), fresh.into_iter().collect());
            sides.push((group, true));
        }
        sides
    }

    /// Writes groups and pairs to `font`. `totals`, when given, holds the
    /// true value of every pair that several lookups touch; pairs the groups
    /// cannot express get an exception of their own.
    fn finish(mut self, font: &mut Font, totals: Option<&GlyphPairs>) {
        let index: HashMap<&str, usize> = font
            .runes
            .iter()
            .enumerate()
            .map(|(index, rune)| (rune.name.as_str(), index))
            .collect();
        let mut assigned = Vec::new();
        for (side, groups) in self.groups.iter().enumerate() {
            for (gid, group) in groups {
                if let Some(&rune) = self.name(*gid).and_then(|name| index.get(name.as_str())) {
                    assigned.push((rune, side, group.clone()));
                }
            }
        }
        for (rune, side, group) in assigned {
            let rune = &mut font.runes[rune];
            if side == 0 {
                rune.left_group = group;
            } else {
                rune.right_group = group;
            }
        }
        let (zeros, values): (Vec<KerningPair>, Vec<KerningPair>) = std::mem::take(&mut self.pairs)
            .into_iter()
            .map(
                |(((left, left_is_group), (right, right_is_group)), (value, _))| KerningPair {
                    left,
                    right,
                    value: f64::from(value),
                    left_is_group,
                    right_is_group,
                },
            )
            .partition(|pair| pair.value == 0.0);
        font.kerning = values.into();
        // Only a zero that overrides a group value is an exception.
        for pair in zeros {
            font.set_kerning_entry(pair);
        }
        let Some(totals) = totals else {
            return;
        };
        // Where lookups overlap on different levels (a group pair in one, a
        // glyph pair in another), the structure above keeps only the most
        // specific value. Compare with the summed values and add exceptions.
        let entries: HashMap<(&str, bool, &str, bool), f64> = font
            .kerning
            .iter()
            .map(|pair| {
                (
                    (
                        pair.left.as_str(),
                        pair.left_is_group,
                        pair.right.as_str(),
                        pair.right_is_group,
                    ),
                    pair.value,
                )
            })
            .collect();
        let resolve = |left: u16, right: u16| -> Option<f64> {
            let (left_name, right_name) = (self.name(left)?, self.name(right)?);
            let left_group = self.groups[0].get(&left);
            let right_group = self.groups[1].get(&right);
            let mut keys = vec![(left_name.as_str(), false, right_name.as_str(), false)];
            if let Some(group) = right_group {
                keys.push((left_name.as_str(), false, group.as_str(), true));
            }
            if let Some(group) = left_group {
                keys.push((group.as_str(), true, right_name.as_str(), false));
            }
            if let (Some(left), Some(right)) = (left_group, right_group) {
                keys.push((left.as_str(), true, right.as_str(), true));
            }
            Some(
                keys.iter()
                    .find_map(|key| entries.get(key).copied())
                    .unwrap_or(0.0),
            )
        };
        let mut corrections: Vec<_> = totals
            .iter()
            .filter_map(|(&(left, right), &value)| {
                if resolve(left, right)? == f64::from(value) {
                    return None;
                }
                Some(KerningPair {
                    left: self.name(left)?.clone(),
                    right: self.name(right)?.clone(),
                    value: f64::from(value),
                    left_is_group: false,
                    right_is_group: false,
                })
            })
            .collect();
        drop(entries);
        corrections.sort_by(|a, b| (&a.left, &a.right).cmp(&(&b.left, &b.right)));
        for pair in corrections {
            font.set_kerning_entry(pair);
        }
    }
}

fn import_metadata(face: &Face, font: &mut Font) {
    if let Some(family) = face_name(face, &[name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]) {
        font.family_name = family;
    }
    let style = face_name(face, &[name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY])
        .unwrap_or_else(|| "Regular".to_string());
    font.units_per_em = f64::from(face.units_per_em().max(16));
    font.export_settings.family_name = font.family_name.clone();
    font.export_settings.style_name = style.clone();
    for (ids, target) in [
        (name_id::COPYRIGHT_NOTICE, &mut font.copyright),
        (name_id::DESIGNER, &mut font.designer),
        (name_id::DESIGNER_URL, &mut font.designer_url),
        (name_id::LICENSE, &mut font.license),
        (name_id::DESCRIPTION, &mut font.note),
    ] {
        if let Some(text) = face_name(face, &[ids]) {
            *target = text;
        }
    }
    if let Some((major, minor)) =
        face_name(face, &[name_id::VERSION]).and_then(|text| parse_version(&text))
    {
        font.version_major = major;
        font.version_minor = minor;
    }
    let master = &mut font.masters[0];
    master.name = style;
    master.weight = f64::from(face.weight().to_number());
    master.width = match face.width().to_number() {
        1 => 50.0,
        2 => 62.5,
        3 => 75.0,
        4 => 87.5,
        6 => 112.5,
        7 => 125.0,
        8 => 150.0,
        9 => 200.0,
        _ => 100.0,
    };
    master.ascender = f64::from(face.ascender());
    master.descender = f64::from(face.descender());
    let positive = |value: Option<i16>| value.filter(|value| *value > 0).map(f64::from);
    master.cap_height = positive(face.capital_height()).unwrap_or((master.ascender * 0.9).round());
    master.x_height = positive(face.x_height()).unwrap_or((master.cap_height * 0.7).round());
    master.italic_angle = f64::from(face.italic_angle());
}

/// `Version 2.005;hotconv 1.0` → 2 and 5.
fn parse_version(text: &str) -> Option<(u32, u32)> {
    let start = text.find(|ch: char| ch.is_ascii_digit())?;
    let number: String = text[start..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    let mut parts = number.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts
        .next()
        .map(|digits| format!("{digits:0<3}"))
        .and_then(|digits| digits[..3].parse().ok())
        .unwrap_or(0);
    Some((major, minor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("runes-import-{stamp}-{name}"))
    }

    #[test]
    fn closing_curves_keep_their_incoming_handle() {
        // A circle written the way fonts do: the last curve ends on the start.
        let k = 55.228_f32;
        let mut builder = Builder::default();
        builder.move_to(100.0, 0.0);
        builder.curve_to(100.0, k, k, 100.0, 0.0, 100.0);
        builder.curve_to(-k, 100.0, -100.0, k, -100.0, 0.0);
        builder.curve_to(-100.0, -k, -k, -100.0, 0.0, -100.0);
        builder.curve_to(k, -100.0, 100.0, -k, 100.0, 0.0);
        builder.close();
        let path = &builder.paths[0];
        assert_eq!(path.nodes.len(), 4);
        assert!((path.nodes[0].hin.y + f64::from(k)).abs() < 1e-3);
        assert!(path.nodes.iter().all(|node| node.smooth));
        let (min, max) = path.bbox().unwrap();
        assert!((min.x + 100.0).abs() < 0.1 && (max.y - 100.0).abs() < 0.1);
    }

    #[test]
    fn version_texts_are_read_in_thousandths() {
        assert_eq!(parse_version("Version 2.005;hotconv"), Some((2, 5)));
        assert_eq!(parse_version("1.1"), Some((1, 100)));
        assert_eq!(parse_version("Version 3"), Some((3, 0)));
        assert_eq!(parse_version("none"), None);
    }

    #[test]
    fn outlines_survive_export_and_import() {
        let font = build_demo_font();
        for bytes in [
            crate::opentype::build_otf(&font, 0).unwrap(),
            crate::opentype::build_ttf(&font, 0).unwrap(),
        ] {
            let imported = import_bytes(&bytes, "Roundtrip").unwrap();
            for rune in font.runes.iter().filter(|rune| rune.export) {
                let Some(copy) = rune.unicode.and_then(|code| imported.rune_by_unicode(code))
                else {
                    continue;
                };
                let area = |font: &Font, rune: &Rune| -> f64 {
                    font.placed_paths(rune.master_layer(0).unwrap(), 0)
                        .iter()
                        .map(|placed| placed.path.signed_area())
                        .sum::<f64>()
                        .abs()
                };
                let (before, after) = (area(&font, rune), area(&imported, copy));
                assert!(
                    (before - after).abs() <= before * 0.01 + 50.0,
                    "{}: {before} → {after}",
                    rune.name
                );
            }
        }
    }

    #[test]
    fn kerning_survives_export_and_import() {
        let mut font = build_demo_font();
        let rune = |font: &Font, name: &str| -> usize {
            font.runes
                .iter()
                .position(|rune| rune.name == name)
                .unwrap()
        };
        for name in ["H", "I", "L"] {
            let index = rune(&font, name);
            font.runes[index].left_group = "straight".to_string();
            font.runes[index].right_group = "stem".to_string();
        }
        let n = rune(&font, "n");
        font.runes[n].right_group = "stem".to_string();
        let pair = |left: &str, right: &str, value: f64, groups: (bool, bool)| KerningPair {
            left: left.to_string(),
            right: right.to_string(),
            value,
            left_is_group: groups.0,
            right_is_group: groups.1,
        };
        font.kerning.extend([
            pair("straight", "stem", -10.0, (true, true)),
            pair("T", "stem", -30.0, (false, true)),
            pair("straight", "o", -15.0, (true, false)),
            pair("L", "T", -80.0, (false, false)),
            pair("L", "H", 5.0, (false, false)),
        ]);
        for bytes in [
            crate::opentype::build_otf(&font, 0).unwrap(),
            crate::opentype::build_ttf(&font, 0).unwrap(),
        ] {
            let imported = import_bytes(&bytes, "Kerning").unwrap();
            for left in font.runes.iter().filter(|rune| rune.export) {
                for right in font.runes.iter().filter(|rune| rune.export) {
                    assert_eq!(
                        imported.kerning_value(&left.name, &right.name),
                        font.kerning_value(&left.name, &right.name),
                        "{} {}",
                        left.name,
                        right.name
                    );
                }
            }
            // Class kerning comes back as groups, not as every single pair.
            let group = |name: &str| imported.rune_by_name(name).unwrap().left_group.clone();
            assert!(!group("H").is_empty());
            assert_eq!((group("H"), group("I")), (group("L"), group("L")));
            assert!(imported
                .kerning
                .iter()
                .any(|pair| pair.left_is_group && pair.right_is_group));
            assert!(imported.kerning.len() < 20, "{}", imported.kerning.len());
        }
    }

    /// Exceptions of zero, glyph pairs against groups and group pairs come
    /// back from an exported font with the values they had.
    #[test]
    fn random_kerning_survives_export_and_import() {
        let names = ["H", "I", "L", "T", "n", "o"];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        };
        for round in 0..200 {
            let mut font = build_demo_font();
            font.kerning.clear();
            for rune in font.runes.iter_mut() {
                rune.left_group.clear();
                rune.right_group.clear();
            }
            let groups = ["", "a", "b"];
            for name in names {
                let rune = font
                    .runes
                    .iter_mut()
                    .find(|rune| rune.name == name)
                    .unwrap();
                rune.left_group = groups[random(3)].to_string();
                rune.right_group = groups[random(3)].to_string();
            }
            for _ in 0..random(10) {
                let (left_is_group, right_is_group) = (random(2) == 0, random(2) == 0);
                let side = |is_group: bool, pick: usize| {
                    if is_group {
                        ["a", "b"][pick % 2]
                    } else {
                        names[pick % names.len()]
                    }
                    .to_string()
                };
                let entry = KerningPair {
                    left: side(left_is_group, random(names.len())),
                    right: side(right_is_group, random(names.len())),
                    value: [0.0, -40.0, 25.0][random(3)],
                    left_is_group,
                    right_is_group,
                };
                if !font.kerning.iter().any(|pair| pair.same_key(&entry)) {
                    font.kerning.push(entry);
                }
            }
            let bytes = crate::opentype::build_otf(&font, 0).unwrap();
            let imported = import_bytes(&bytes, "Kerning").unwrap();
            for left in names {
                for right in names {
                    assert_eq!(
                        imported.kerning_value(left, right),
                        font.kerning_value(left, right),
                        "round {round}: {left} {right}\n{:?}\n{:?}",
                        font.kerning,
                        imported.kerning,
                    );
                }
            }
        }
    }

    /// The advance of every two-letter text, as a shaper applies the font.
    fn pair_advances(bytes: &[u8], chars: &[char]) -> Vec<(char, char, i32)> {
        let face = rustybuzz::Face::from_slice(bytes, 0).expect("shaper reads the font");
        let mut out = Vec::new();
        for &a in chars {
            for &b in chars {
                let mut buffer = rustybuzz::UnicodeBuffer::new();
                buffer.push_str(&format!("{a}{b}"));
                buffer.guess_segment_properties();
                let shaped = rustybuzz::shape(&face, &[], buffer);
                let total = shaped.glyph_positions().iter().map(|p| p.x_advance).sum();
                out.push((a, b, total));
            }
        }
        out
    }

    fn letters(font: &Font) -> Vec<char> {
        font.runes
            .iter()
            .filter(|rune| rune.export && rune.category == crate::model::Category::Letter)
            .filter_map(|rune| rune.unicode.and_then(char::from_u32))
            .take(24)
            .collect()
    }

    /// Exports, imports and exports again; both fonts must kern alike.
    fn assert_kerning_round_trips(font: &Font) {
        let chars = letters(font);
        assert!(chars.len() > 5);
        let before = crate::opentype::build_otf(font, 0).unwrap();
        let imported = import_bytes(&before, "Kerning").unwrap();
        let after = crate::opentype::build_otf(&imported, 0).unwrap();
        let (before, after) = (
            pair_advances(&before, &chars),
            pair_advances(&after, &chars),
        );
        let differences: Vec<_> = before
            .iter()
            .zip(&after)
            .filter(|(a, b)| a != b)
            .take(10)
            .collect();
        assert!(differences.is_empty(), "{differences:?}");
    }

    /// The default kerning is written as the value against class 0, the class
    /// of every glyph no class names. It must survive the import (#37).
    #[test]
    fn kerning_against_class_zero_is_imported() {
        let mut font = build_demo_font();
        font.default_kerning = -12.0;
        for name in ["H", "I"] {
            let rune = font
                .runes
                .iter_mut()
                .find(|rune| rune.name == name)
                .unwrap();
            rune.right_group = "stem".to_string();
        }
        font.kerning.push(KerningPair {
            left: "stem".to_string(),
            right: "o".to_string(),
            value: -20.0,
            left_is_group: true,
            right_is_group: false,
        });
        font.kerning.push(KerningPair {
            left: "T".to_string(),
            right: "o".to_string(),
            value: -60.0,
            left_is_group: false,
            right_is_group: false,
        });
        assert_kerning_round_trips(&font);
        let bytes = crate::opentype::build_otf(&font, 0).unwrap();
        let imported = import_bytes(&bytes, "Kerning").unwrap();
        assert_eq!(imported.kerning_value("E", "L"), -12.0);
        assert_eq!(imported.kerning_value("A", "o"), -40.0);
        assert_eq!(imported.kerning_value("T", "o"), -60.0);
    }

    /// Pair lookups outside `kern` count, and separate lookups add up (#37).
    #[test]
    fn kerning_from_several_lookups_adds_up() {
        let mut font = build_demo_font();
        font.kerning.push(KerningPair {
            left: "T".to_string(),
            right: "o".to_string(),
            value: -60.0,
            left_is_group: false,
            right_is_group: false,
        });
        for name in ["H", "I", "L"] {
            let rune = font
                .runes
                .iter_mut()
                .find(|rune| rune.name == name)
                .unwrap();
            rune.left_group = "straight".to_string();
        }
        font.kerning.push(KerningPair {
            left: "straight".to_string(),
            right: "o".to_string(),
            value: -10.0,
            left_is_group: true,
            right_is_group: false,
        });
        font.features.push(crate::model::FontFeature {
            tag: "dist".to_string(),
            code: "pos T o -15; pos H o 4; pos [L I] [o n] -7;".to_string(),
        });
        assert_kerning_round_trips(&font);
        let bytes = crate::opentype::build_otf(&font, 0).unwrap();
        let imported = import_bytes(&bytes, "Kerning").unwrap();
        assert_eq!(imported.kerning_value("T", "o"), -75.0);
        assert_eq!(imported.kerning_value("H", "o"), -6.0);
        assert_eq!(imported.kerning_value("L", "o"), -17.0);
        assert_eq!(imported.kerning_value("L", "n"), -7.0);
    }

    #[test]
    fn a_rune_in_two_classes_keeps_its_first_group() {
        let names: Vec<Option<String>> = ["A", "B", "C", "D"]
            .iter()
            .map(|name| Some(name.to_string()))
            .collect();
        let mut reader = KerningReader::new(&names);
        assert_eq!(reader.sides(0, &[0, 1]), vec![("A".to_string(), true)]);
        // The same class again reuses the group; a larger one adds a group
        // for the rest.
        assert_eq!(reader.sides(0, &[1, 0]), vec![("A".to_string(), true)]);
        assert_eq!(
            reader.sides(0, &[0, 1, 2]),
            vec![("A".to_string(), true), ("C".to_string(), true)]
        );
        // B's group also holds A, which this class lacks: B kerns alone.
        assert_eq!(
            reader.sides(0, &[1, 3]),
            vec![("B".to_string(), false), ("D".to_string(), true)]
        );
        // A new group never takes a name the side already uses.
        reader.groups[0].clear();
        assert_eq!(reader.sides(0, &[0]), vec![("A.1".to_string(), true)]);
    }

    #[test]
    fn imports_cff_outlines_and_unicode() {
        let font = build_demo_font();
        let bytes = crate::opentype::build_otf(&font, 0).unwrap();
        let path = temp_path("outlines.otf");
        std::fs::write(&path, bytes).unwrap();
        let imported = import_font(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        // Every exported character comes back under its code point.
        for rune in font.runes.iter().filter(|rune| rune.export) {
            if let Some(unicode) = rune.unicode {
                assert!(
                    imported
                        .runes
                        .iter()
                        .any(|back| back.unicode == Some(unicode)),
                    "{} (U+{unicode:04X}) is missing after the round trip",
                    rune.name
                );
            }
        }
        let a = imported.rune_by_name("A").expect("A was imported");
        assert_eq!(a.unicode, Some(0x41));
        assert_eq!(a.category, crate::model::Category::Letter);
        assert_eq!(a.script, "Latin");
        // The outline and the advance survive, up to CFF's rounding.
        let original = font.rune_by_name("A").unwrap().master_layer(0).unwrap();
        let layer = a.master_layer(0).unwrap();
        assert_eq!(layer.width, original.width.round());
        let area = |font: &crate::model::Font, layer: &crate::model::Layer| -> f64 {
            font.placed_paths(layer, 0)
                .iter()
                .map(|p| p.path.signed_area())
                .sum::<f64>()
                .abs()
        };
        let (before, after) = (area(&font, original), area(&imported, layer));
        assert!(
            (after - before).abs() < before * 0.01,
            "area {after} instead of {before}"
        );
    }
}
