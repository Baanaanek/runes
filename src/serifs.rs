//! Serifs that hang on nodes, like corner components in Glyphs.
//!
//! A serif is drawn once, in a rune of its own (`_corner.serif`): an open
//! contour around the corner at the origin, as it looks at the bottom left of
//! a stem. The stem rises along the y axis, the foot runs along the x axis.
//! A node only names that rune. Where the serif sits, which way it turns and
//! how far it leans follow from the two segments at the node whenever the
//! outline is resolved, so it goes along with every change of the node.

use std::borrow::Cow;

use crate::designspace::check_structure;
use crate::document::{Document, StepName};
use crate::filters::{curve_length, directions, left_of, param_at, part_of};
use crate::model::{
    handles_are_collinear, Font, Layer, LayerKind, Node, RPath, Rune, Serif, Shape, P,
};

/// Runes whose name starts like this are offered as serifs.
pub const PREFIX: &str = "_corner.";
/// The end of a serif counts as lying on the stem or foot within this many
/// units and then takes the exact place on the segment.
const ON_AXIS: f64 = 1.0;
/// A serif leans with its stem, but not further than this (about 27 degrees
/// above the foot). Sharper corners would tear it apart.
const MAX_LEAN: f64 = 2.0;

/// One end of a serif, seen from its node.
#[derive(Clone, Copy)]
struct End {
    /// How far along the segment it lies. Negative beyond the corner.
    along: f64,
    /// It lies on the segment, not beside it.
    on_axis: bool,
}

impl End {
    fn cut(self) -> f64 {
        self.along.max(0.0)
    }
}

/// A serif turned to its node, before it is moved there and fitted in.
struct Placed {
    /// In drawing direction of the contour, relative to the node.
    nodes: Vec<Node>,
    arriving: End,
    leaving: End,
}

/// A segment without the parts that the serifs at its ends replace.
struct Cut {
    curve: [P; 4],
    is_line: bool,
}

impl Cut {
    /// The way back from its end. Lines have no handle that tells.
    fn back(&self) -> P {
        if self.is_line {
            self.curve[0].sub(self.curve[3])
        } else {
            self.arriving()
        }
    }

    /// The way on from its start.
    fn on(&self) -> P {
        if self.is_line {
            self.curve[3].sub(self.curve[0])
        } else {
            self.leaving()
        }
    }

    fn arriving(&self) -> P {
        if self.is_line {
            P::ZERO
        } else {
            self.curve[2].sub(self.curve[3])
        }
    }

    fn leaving(&self) -> P {
        if self.is_line {
            P::ZERO
        } else {
            self.curve[1].sub(self.curve[0])
        }
    }
}

impl Font {
    /// The outline `path` really draws: every serif is worked into it. Paths
    /// without serifs are handed back as they are. A serif whose rune is
    /// missing or has no open contour leaves its corner alone.
    ///
    /// Compatible masters stay compatible, because how many nodes a serif
    /// adds does not depend on where its node lies.
    pub fn path_with_serifs<'a>(&self, path: &'a RPath, master: usize) -> Cow<'a, RPath> {
        if path.serifs().next().is_none() {
            return Cow::Borrowed(path);
        }
        let count = path.nodes.len();
        let placed: Vec<Option<Placed>> = (0..count)
            .map(|index| self.place_serif(path, index, master))
            .collect();
        if placed.iter().all(Option::is_none) {
            return Cow::Borrowed(path);
        }
        let segments = path.segments();
        let arriving_cut = |index: usize| placed[index].as_ref().map_or(0.0, |p| p.arriving.cut());
        let leaving_cut = |index: usize| placed[index].as_ref().map_or(0.0, |p| p.leaving.cut());

        // A serif gets smaller where its segments have no room for it.
        let lengths: Vec<f64> = segments
            .iter()
            .map(|&(from, to)| segment_length(path, from, to))
            .collect();
        let mut fit = vec![1.0f64; count];
        for (&(from, to), length) in segments.iter().zip(&lengths) {
            let wanted = leaving_cut(from) + arriving_cut(to);
            if wanted > *length {
                let factor = length / wanted;
                for (index, cut) in [(from, leaving_cut(from)), (to, arriving_cut(to))] {
                    if cut > 0.0 {
                        fit[index] = fit[index].min(factor);
                    }
                }
            }
        }

        let cuts: Vec<Cut> = segments
            .iter()
            .zip(&lengths)
            .map(|(&(from, to), length)| {
                let start = leaving_cut(from) * fit[from];
                let end = length - arriving_cut(to) * fit[to];
                let curve = path.segment_points(from, to);
                let is_line = path.is_line_segment(from, to);
                let curve = if is_line {
                    let at = |walked: f64| {
                        let part = if *length > 0.0 { walked / length } else { 0.0 };
                        curve[0].lerp(curve[3], part.clamp(0.0, 1.0))
                    };
                    let (a, b) = (at(start), at(end));
                    [a, a, b, b]
                } else {
                    let low = if start > 0.0 {
                        param_at(&curve, start)
                    } else {
                        0.0
                    };
                    let high = if end < *length {
                        param_at(&curve, end)
                    } else {
                        1.0
                    };
                    part_of(&curve, low, high.max(low))
                };
                Cut { curve, is_line }
            })
            .collect();

        let mut nodes: Vec<Node> = Vec::with_capacity(count);
        for (index, serif) in placed.iter().enumerate() {
            let before = match index {
                0 if !path.closed => None,
                0 => cuts.last(),
                _ => cuts.get(index - 1),
            };
            let after = cuts.get(index);
            let source = &path.nodes[index];
            let (Some(serif), Some(before), Some(after)) = (serif, before, after) else {
                let mut node = source.clone();
                node.serif = None;
                // Serifs at the other ends may have shortened the curves.
                if let Some(before) = before.filter(|cut| !cut.is_line) {
                    node.hin = before.arriving();
                }
                if let Some(after) = after.filter(|cut| !cut.is_line) {
                    node.hout = after.leaving();
                }
                nodes.push(node);
                continue;
            };
            push_serif(&mut nodes, source.pos, serif, fit[index], before, after);
        }
        Cow::Owned(RPath::new(nodes, path.closed))
    }

    /// The contour of a serif, from its end on the stem to the one on the
    /// foot, whichever way it was drawn.
    pub fn serif_drawing(&self, base: &str, master: usize) -> Option<RPath> {
        let layer = self.rune_by_name(base)?.master_layer(master)?;
        let mut path = layer.shapes.iter().find_map(|shape| match shape {
            Shape::Path { path } if !path.closed && path.nodes.len() >= 2 => Some(path.clone()),
            _ => None,
        })?;
        let from_stem = |node: &Node| node.pos.x.abs() - node.pos.y.abs();
        if from_stem(&path.nodes[path.nodes.len() - 1]) < from_stem(&path.nodes[0]) {
            path.reverse();
        }
        for node in &mut path.nodes {
            node.serif = None;
        }
        Some(path)
    }

    /// Names of the runes that can hang on a node, in the order of the font.
    pub fn serif_names(&self) -> Vec<String> {
        self.runes
            .iter()
            .filter(|rune| rune.name.starts_with(PREFIX))
            .map(|rune| rune.name.clone())
            .collect()
    }

    /// Whether the open contours of a rune are meant to be open.
    pub fn is_serif(&self, name: &str) -> bool {
        name.starts_with(PREFIX)
            || self
                .runes
                .iter()
                .flat_map(|rune| &rune.layers)
                .flat_map(|layer| layer.serifs())
                .any(|(_, serif)| serif.base == name)
    }

    /// Turns the serif of one node to the segments there.
    fn place_serif(&self, path: &RPath, index: usize, master: usize) -> Option<Placed> {
        let serif = path.nodes[index].serif.as_ref()?;
        let (back, out) = corner_directions(path, index)?;
        let mut drawing = self.serif_drawing(&serif.base, master)?;
        let (foot, stem) = if serif.mirrored {
            (back, out)
        } else {
            (out, back)
        };
        // The height of a serif is measured away from its foot and stays the
        // same when the stem leans. On a straight line there is no corner;
        // the serif then stands on the side of the ink.
        let across = left_of(foot).dot(stem);
        let side = if across.abs() > 1e-6 {
            across.signum()
        } else if serif.mirrored {
            -1.0
        } else {
            1.0
        };
        let lean = (foot.dot(stem) / across.abs().max(1e-6)).clamp(-MAX_LEAN, MAX_LEAN);
        let rise = left_of(foot).mul(side).add(foot.mul(lean));
        let map = |p: P| foot.mul(p.x).add(rise.mul(p.y)).mul(serif.scale);

        let (first, last) = (drawing.nodes.first()?.pos, drawing.nodes.last()?.pos);
        let on_stem = End {
            along: first.y * rise.len() * serif.scale,
            on_axis: first.x.abs() <= ON_AXIS,
        };
        let on_foot = End {
            along: last.x * serif.scale,
            on_axis: last.y.abs() <= ON_AXIS,
        };
        for node in &mut drawing.nodes {
            node.pos = map(node.pos);
            node.hin = map(node.hin);
            node.hout = map(node.hout);
        }
        let (arriving, leaving) = if serif.mirrored {
            drawing.reverse();
            (on_foot, on_stem)
        } else {
            (on_stem, on_foot)
        };
        Some(Placed {
            nodes: drawing.nodes,
            arriving,
            leaving,
        })
    }
}

/// Appends a serif between the two segments at its node.
fn push_serif(
    nodes: &mut Vec<Node>,
    corner: P,
    serif: &Placed,
    fit: f64,
    before: &Cut,
    after: &Cut,
) {
    let mut drawn: Vec<Node> = serif
        .nodes
        .iter()
        .map(|node| Node {
            pos: corner.add(node.pos.mul(fit)),
            hin: node.hin.mul(fit),
            hout: node.hout.mul(fit),
            ..node.clone()
        })
        .collect();
    // A line runs on to an end beyond the corner by itself. A curve has to
    // reach the corner first, or it would change its shape.
    let joins = |end: End, cut: &Cut| end.on_axis && (end.along >= 0.0 || cut.is_line);

    let (start, end) = (before.curve[3], after.curve[0]);
    let first = &mut drawn[0];
    first.hin = P::ZERO;
    if joins(serif.arriving, before) {
        if serif.arriving.along >= 0.0 {
            first.pos = start;
        }
        first.hin = before.arriving();
        first.smooth = handles_are_collinear(before.back(), first.hout);
    } else {
        let mut node = Node::corner(start.x, start.y);
        node.hin = before.arriving();
        nodes.push(node);
    }
    let mut tail = None;
    if let Some(last) = drawn.last_mut() {
        last.hout = P::ZERO;
        if joins(serif.leaving, after) {
            if serif.leaving.along >= 0.0 {
                last.pos = end;
            }
            last.hout = after.leaving();
            last.smooth = handles_are_collinear(last.hin, after.on());
        } else {
            let mut node = Node::corner(end.x, end.y);
            node.hout = after.leaving();
            tail = Some(node);
        }
    }
    nodes.extend(drawn);
    nodes.extend(tail);
}

/// Directions from a node back along the segment that arrives there and on
/// along the one that leaves. `None` at the end of an open contour.
fn corner_directions(path: &RPath, index: usize) -> Option<(P, P)> {
    let count = path.nodes.len();
    if count < 2 || (!path.closed && (index == 0 || index + 1 == count)) {
        return None;
    }
    let (_, arriving) = directions(path, (index + count - 1) % count, index)?;
    let (leaving, _) = directions(path, index, (index + 1) % count)?;
    Some((arriving.mul(-1.0), leaving))
}

fn segment_length(path: &RPath, from: usize, to: usize) -> f64 {
    if path.is_line_segment(from, to) {
        path.nodes[from].pos.dist(path.nodes[to].pos)
    } else {
        curve_length(&path.segment_points(from, to))
    }
}

impl Layer {
    /// Every serif of the layer with the node it hangs on.
    pub fn serifs(&self) -> impl Iterator<Item = ((usize, usize), &Serif)> {
        self.shapes
            .iter()
            .enumerate()
            .filter_map(|(shape, entry)| match entry {
                Shape::Path { path } => Some((shape, path)),
                Shape::Component { .. } => None,
            })
            .flat_map(|(shape, path)| {
                path.serifs()
                    .map(move |(node, serif)| ((shape, node), serif))
            })
    }

    fn node_mut(&mut self, (shape, node): (usize, usize)) -> Option<&mut Node> {
        match self.shapes.get_mut(shape)? {
            Shape::Path { path } => path.nodes.get_mut(node),
            Shape::Component { .. } => None,
        }
    }
}

/// Whether a serif can hang on a node: it needs a segment on both sides.
pub fn takes_serif(layer: &Layer, (shape, node): (usize, usize)) -> bool {
    match layer.shapes.get(shape) {
        Some(Shape::Path { path }) if node < path.nodes.len() => {
            corner_directions(path, node).is_some()
        }
        _ => false,
    }
}

/// The side the foot goes to when a serif is set: along the flatter of the
/// two segments, because most serifs stand at the top and bottom of stems.
fn foot_arrives(layer: &Layer, (shape, node): (usize, usize)) -> bool {
    let Some(Shape::Path { path }) = layer.shapes.get(shape) else {
        return false;
    };
    corner_directions(path, node).is_some_and(|(back, out)| back.x.abs() > out.x.abs() + 1e-6)
}

impl Document {
    /// Hangs the serif `base` on the given nodes, in this layer and in every
    /// compatible master, as one undo step. Serifs that hang there already
    /// are replaced. Returns how many nodes took it.
    pub fn attach_serif(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        nodes: &[(usize, usize)],
        base: &str,
    ) -> usize {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return 0;
        };
        let itself = self.rune(rune_id).is_some_and(|rune| rune.name == base);
        if itself || self.font.rune_by_name(base).is_none() {
            return 0;
        }
        let set: Vec<((usize, usize), Option<Serif>)> = nodes
            .iter()
            .filter(|key| takes_serif(layer, **key))
            .map(|key| {
                let serif = Serif {
                    mirrored: foot_arrives(layer, *key),
                    ..Serif::new(base)
                };
                (*key, Some(serif))
            })
            .collect();
        let count = set.len();
        if self.set_serifs(StepName::new("Attach Serif"), rune_id, layer_id, &set) {
            count
        } else {
            0
        }
    }

    /// Takes the serifs off the given nodes, in every compatible master.
    pub fn detach_serifs(&mut self, rune_id: u64, layer_id: u64, nodes: &[(usize, usize)]) -> bool {
        let set: Vec<_> = nodes.iter().map(|key| (*key, None)).collect();
        self.set_serifs(StepName::new("Detach Serif"), rune_id, layer_id, &set)
    }

    /// Turns the foot of the serifs to the other segment, in every compatible
    /// master.
    pub fn mirror_serifs(&mut self, rune_id: u64, layer_id: u64, nodes: &[(usize, usize)]) -> bool {
        let Some(layer) = self.layer(rune_id, layer_id) else {
            return false;
        };
        let set: Vec<_> = layer
            .serifs()
            .filter(|(key, _)| nodes.contains(key))
            .map(|(key, serif)| {
                let serif = Serif {
                    mirrored: !serif.mirrored,
                    ..serif.clone()
                };
                (key, Some(serif))
            })
            .collect();
        self.set_serifs(StepName::new("Mirror Serif"), rune_id, layer_id, &set)
    }

    /// Sets the size of the serifs on the given nodes. Every master has its
    /// own size, so only this layer changes. Typing is one undo step.
    pub fn scale_serifs(
        &mut self,
        rune_id: u64,
        layer_id: u64,
        nodes: &[(usize, usize)],
        scale: f64,
    ) -> bool {
        if !scale.is_finite() || scale <= 0.0 || self.is_locked(rune_id, layer_id) {
            return false;
        }
        let changes = self.layer(rune_id, layer_id).is_some_and(|layer| {
            layer
                .serifs()
                .any(|(key, serif)| nodes.contains(&key) && serif.scale != scale)
        });
        if !changes {
            return false;
        }
        self.snapshot_coalesced(format!("serif-scale-{rune_id}-{layer_id}"));
        if let Some(layer) = self.layer_mut(rune_id, layer_id) {
            for key in nodes {
                if let Some(serif) = layer.node_mut(*key).and_then(|node| node.serif.as_mut()) {
                    serif.scale = scale;
                }
            }
        }
        self.refresh_dirty();
        true
    }

    fn set_serifs(
        &mut self,
        name: StepName,
        rune_id: u64,
        layer_id: u64,
        set: &[((usize, usize), Option<Serif>)],
    ) -> bool {
        if set.is_empty() || self.is_locked(rune_id, layer_id) {
            return false;
        }
        let Some(edited) = self.layer(rune_id, layer_id).cloned() else {
            return false;
        };
        let source = |layer: &Layer| {
            matches!(
                layer.kind,
                LayerKind::Master | LayerKind::Intermediate | LayerKind::Alternate
            )
        };
        self.edit_rune_as(name, rune_id, |rune| {
            for layer in &mut rune.layers {
                let follows = source(&edited)
                    && source(layer)
                    && !layer.locked
                    && check_structure(&edited, layer).is_ok();
                if layer.id != layer_id && !follows {
                    continue;
                }
                for (key, serif) in set {
                    let Some(node) = layer.node_mut(*key) else {
                        continue;
                    };
                    let mut serif = serif.clone();
                    // The size belongs to the master.
                    if let (Some(new), Some(old)) = (&mut serif, &node.serif) {
                        new.scale = old.scale;
                    }
                    node.serif = serif;
                }
            }
        })
    }

    /// Adds a rune with a simple bracketed serif, drawn in every master, and
    /// returns its name. It is not exported; its drawing can be changed like
    /// any other, and every node that uses it follows.
    pub fn add_serif_rune(&mut self) -> String {
        self.snapshot_as(StepName::new("Add Serif"));
        let name = self.font.unique_name(&format!("{PREFIX}serif"));
        let unit = self.font.units_per_em / 1000.0;
        let id = self.font.take_id();
        let mut rune = Rune::new(id, name.clone(), None);
        rune.export = false;
        let masters: Vec<String> = self
            .font
            .masters
            .iter()
            .map(|master| master.name.clone())
            .collect();
        for (index, master) in masters.iter().enumerate() {
            let layer_id = self.font.take_id();
            let mut layer = Layer::new_master(layer_id, master, index, 0.0);
            layer.shapes.push(Shape::Path {
                path: default_drawing(unit),
            });
            rune.layers.push(layer);
        }
        self.font.runes.push(rune);
        self.refresh_dirty();
        name
    }
}

/// A foot that reaches 60 units beyond the stem, with a soft bracket.
fn default_drawing(unit: f64) -> RPath {
    let at = |x: f64, y: f64| P::new((x * unit).round(), (y * unit).round());
    let mut stem = Node::corner(0.0, 0.0);
    stem.pos = at(0.0, 80.0);
    stem.hout = at(0.0, -32.0);
    let mut tip = Node::corner(0.0, 0.0);
    tip.pos = at(-60.0, 24.0);
    tip.hin = at(36.0, 4.0);
    let mut heel = Node::corner(0.0, 0.0);
    heel.pos = at(-60.0, 0.0);
    RPath::new(vec![stem, tip, heel], false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Affine, Component};

    const NAME: &str = "_corner.serif";

    /// An "I" whose stem stands from 50 to 150, up to 700, and one serif.
    fn stem_font() -> Document {
        let mut font = Font::new("Serifs");
        let id = font.take_id();
        font.add_rune(Rune::new(id, "I", Some(0x49)));
        font.runes[0].layers[0].shapes.push(Shape::Path {
            path: RPath::rectangle(50.0, 0.0, 100.0, 700.0),
        });
        let mut doc = Document::new(font);
        assert_eq!(doc.add_serif_rune(), NAME);
        doc
    }

    fn ids(doc: &Document) -> (u64, u64) {
        (doc.font.runes[0].id, doc.font.runes[0].layers[0].id)
    }

    fn attach(doc: &mut Document, nodes: &[usize]) -> usize {
        let (rune, layer) = ids(doc);
        let keys: Vec<_> = nodes.iter().map(|node| (0, *node)).collect();
        doc.attach_serif(rune, layer, &keys, NAME)
    }

    fn path(layer: &Layer) -> &RPath {
        match &layer.shapes[0] {
            Shape::Path { path } => path,
            Shape::Component { .. } => panic!("no path"),
        }
    }

    fn path_mut(doc: &mut Document) -> &mut RPath {
        match &mut doc.font.runes[0].layers[0].shapes[0] {
            Shape::Path { path } => path,
            Shape::Component { .. } => panic!("no path"),
        }
    }

    fn drawn(doc: &Document) -> RPath {
        let layer = &doc.font.runes[0].layers[0];
        doc.font.path_with_serifs(path(layer), 0).into_owned()
    }

    fn points(path: &RPath) -> Vec<(f64, f64)> {
        let round = |value: f64| (value * 10.0).round() / 10.0 + 0.0;
        path.nodes
            .iter()
            .map(|node| (round(node.pos.x), round(node.pos.y)))
            .collect()
    }

    #[test]
    fn a_serif_stands_at_every_corner_of_a_stem() {
        let mut doc = stem_font();
        assert_eq!(attach(&mut doc, &[0, 1, 2, 3]), 4);
        let outline = drawn(&doc);
        assert_eq!(
            points(&outline),
            [
                (50.0, 80.0),
                (-10.0, 24.0),
                (-10.0, 0.0),
                (210.0, 0.0),
                (210.0, 24.0),
                (150.0, 80.0),
                (150.0, 620.0),
                (210.0, 676.0),
                (210.0, 700.0),
                (-10.0, 700.0),
                (-10.0, 676.0),
                (50.0, 620.0),
            ]
        );
        // The bracket leaves the stem along it, whichever way it was drawn.
        for (node, below) in [(0, true), (5, true), (6, false), (11, false)] {
            let node = &outline.nodes[node];
            let handle = if node.hout.len() > 0.0 {
                node.hout
            } else {
                node.hin
            };
            assert!(handle.x.abs() < 1e-9, "{handle:?}");
            assert_eq!(handle.y < 0.0, below);
            assert!(node.smooth);
        }
    }

    #[test]
    fn the_direction_of_the_contour_does_not_matter() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 2]);
        let mut forwards = points(&drawn(&doc));
        path_mut(&mut doc).reverse();
        let mut backwards = points(&drawn(&doc));
        let order = |a: &(f64, f64), b: &(f64, f64)| a.partial_cmp(b).unwrap();
        forwards.sort_by(order);
        backwards.sort_by(order);
        assert_eq!(forwards, backwards);

        // Set on the reversed contour, the foot finds the base line as well.
        let mut doc = stem_font();
        path_mut(&mut doc).reverse();
        attach(&mut doc, &[0, 1, 2, 3]);
        let (low, high) = drawn(&doc).bbox().unwrap();
        assert_eq!((low.x, high.x), (-10.0, 210.0));
        assert_eq!((low.y, high.y), (0.0, 700.0));
    }

    #[test]
    fn mirroring_puts_the_foot_on_the_other_segment() {
        let mut doc = stem_font();
        attach(&mut doc, &[0]);
        let (rune, layer) = ids(&doc);
        assert!(doc.mirror_serifs(rune, layer, &[(0, 0)]));
        // Now the foot hangs below the stem and the bracket runs along y = 0.
        assert_eq!(
            points(&drawn(&doc))[..3],
            [(50.0, -60.0), (74.0, -60.0), (130.0, 0.0)]
        );
        assert!(doc.undo());
        assert_eq!(points(&drawn(&doc))[0], (50.0, 80.0));
    }

    #[test]
    fn a_serif_leans_with_its_stem_and_keeps_its_height() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 1]);
        for node in &mut path_mut(&mut doc).nodes {
            node.pos.x += node.pos.y * 0.2;
        }
        let outline = drawn(&doc);
        let found = points(&outline);
        // On the stem, 80 units above the base line.
        assert_eq!(found[0], (66.0, 80.0));
        assert_eq!(found[5], (166.0, 80.0));
        assert_eq!(found[1].1, 24.0);
        assert_eq!(found[4].1, 24.0);
        assert!(outline.nodes[0].smooth && outline.nodes[5].smooth);
        let (low, _) = outline.bbox().unwrap();
        assert_eq!(low.y, 0.0, "nothing falls below the base line");
    }

    #[test]
    fn a_serif_follows_moving_rotating_and_scaling() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 1]);
        let before = drawn(&doc);
        let turn = |p: P| P::new(-p.y, p.x).add(P::new(300.0, 40.0));
        let layer = &mut doc.font.runes[0].layers[0];
        let keys = [(0, 0), (0, 1), (0, 2), (0, 3)];
        // A quarter turn, twice the size, and a move.
        let matrix = Affine {
            a: 0.0,
            b: 2.0,
            c: -2.0,
            d: 0.0,
            tx: 300.0,
            ty: 40.0,
        };
        layer.transform_selection(&keys, matrix);
        let after = drawn(&doc);
        assert_eq!(after.nodes.len(), before.nodes.len());
        for (a, b) in after.nodes.iter().zip(&before.nodes) {
            let wanted = turn(b.pos.mul(2.0));
            assert!(a.pos.dist(wanted) < 1e-6, "{:?} {wanted:?}", a.pos);
        }
    }

    #[test]
    fn flipping_the_outline_flips_its_serifs() {
        let mut doc = stem_font();
        attach(&mut doc, &[0]);
        let before = points(&drawn(&doc));
        let layer = &mut doc.font.runes[0].layers[0];
        let matrix = Affine {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 200.0,
            ty: 0.0,
        };
        layer.transform_selection(&[(0, 0), (0, 1), (0, 2), (0, 3)], matrix);
        let mut after = points(&drawn(&doc));
        let mut wanted: Vec<_> = before.iter().map(|(x, y)| (200.0 - x, *y)).collect();
        let order = |a: &(f64, f64), b: &(f64, f64)| a.partial_cmp(b).unwrap();
        after.sort_by(order);
        wanted.sort_by(order);
        assert_eq!(after, wanted);
    }

    #[test]
    fn short_segments_shrink_the_serif_and_nothing_crosses() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 3]);
        for node in &mut path_mut(&mut doc).nodes {
            node.pos.y = node.pos.y.min(100.0);
        }
        // Two brackets of 80 share a stem of 100.
        let found = points(&drawn(&doc));
        assert_eq!(found[0], (50.0, 50.0));
        assert_eq!(found[1], (12.5, 15.0));
        assert_eq!(found.last(), Some(&(50.0, 50.0)));
        assert_eq!(found.len(), 8, "the number of nodes stays");
    }

    #[test]
    fn curves_keep_their_shape_next_to_a_serif() {
        let mut doc = stem_font();
        // The left side of the stem bulges, so it meets the foot at a slant.
        let outline = path_mut(&mut doc);
        outline.nodes[3].hout = P::new(-40.0, -200.0);
        outline.nodes[0].hin = P::new(-40.0, 200.0);
        let curve = outline.clone();
        attach(&mut doc, &[0]);
        let outline = drawn(&doc);
        let last = outline.nodes.len() - 1;
        // What is left of the curve lies on the curve that was there.
        for step in 0..=10 {
            let p = outline.point_at(last, 0, step as f64 / 10.0);
            let nearest = (0..=2000)
                .map(|i| curve.point_at(3, 0, i as f64 / 2000.0).dist(p))
                .fold(f64::MAX, f64::min);
            assert!(nearest < 0.5, "{p:?} lies {nearest} off the curve");
        }
        assert!(outline.nodes[0].pos.dist(P::new(50.0, 0.0)) > 60.0);
    }

    #[test]
    fn serifs_need_a_corner_between_two_segments() {
        let mut doc = stem_font();
        path_mut(&mut doc).closed = false;
        assert_eq!(attach(&mut doc, &[0, 3]), 0, "the ends of an open contour");
        assert_eq!(attach(&mut doc, &[0, 1, 99]), 1);
        assert_eq!(doc.font.runes[0].layers[0].serifs().count(), 1);
        // A serif cannot hang on itself, and not be an unknown rune.
        let (rune, layer) = ids(&doc);
        assert_eq!(doc.attach_serif(rune, layer, &[(0, 1)], "missing"), 0);
        let own = &doc.font.runes[1];
        let (rune, layer) = (own.id, own.layers[0].id);
        assert_eq!(doc.attach_serif(rune, layer, &[(0, 1)], NAME), 0);
    }

    #[test]
    fn a_serif_without_a_rune_leaves_the_corner_alone() {
        let mut doc = stem_font();
        let plain = points(&drawn(&doc));
        attach(&mut doc, &[0]);
        doc.font.runes.retain(|rune| rune.name != NAME);
        assert_eq!(points(&drawn(&doc)), plain);
        let report = crate::check::check_font(&doc.font);
        assert!(report
            .iter()
            .any(|found| found.check == crate::check::Check::MissingBase));
    }

    #[test]
    fn masters_get_the_serif_together_and_undo_takes_one_step() {
        let mut doc = stem_font();
        let bold = doc.font.duplicate_master(0).unwrap();
        for node in &mut path_of_master(&mut doc, bold).nodes {
            node.pos.x *= 1.5;
        }
        let light = doc.font.duplicate_master(0).unwrap();
        path_of_master(&mut doc, light).nodes.pop();
        let before = doc.font.clone();

        attach(&mut doc, &[0, 1]);
        let count = |doc: &Document, master: usize| {
            let layer = doc.font.runes[0].master_layer(master).unwrap();
            layer.serifs().count()
        };
        assert_eq!((count(&doc, 0), count(&doc, bold)), (2, 2));
        assert_eq!(count(&doc, light), 0, "its outline is a different one");
        let rune = &doc.font.runes[0];
        let (a, b) = (
            rune.master_layer(0).unwrap(),
            rune.master_layer(bold).unwrap(),
        );
        assert!(crate::designspace::check_compatible(a, b).is_ok());
        assert_eq!(
            doc.font.path_with_serifs(path(a), 0).nodes.len(),
            doc.font.path_with_serifs(path(b), bold).nodes.len()
        );

        // The size belongs to one master, and typing it is one step.
        let (rune, layer) = ids(&doc);
        assert!(doc.scale_serifs(rune, layer, &[(0, 0)], 0.8));
        assert!(doc.scale_serifs(rune, layer, &[(0, 0)], 0.5));
        assert!(!doc.scale_serifs(rune, layer, &[(0, 0)], 0.0));
        let scale = |doc: &Document, master: usize| {
            let layer = doc.font.runes[0].master_layer(master).unwrap();
            let scale = layer.serifs().next().unwrap().1.scale;
            scale
        };
        assert_eq!((scale(&doc, 0), scale(&doc, bold)), (0.5, 1.0));
        assert_eq!(points(&drawn(&doc))[0], (50.0, 40.0));
        assert!(doc.mirror_serifs(rune, layer, &[(0, 0)]));
        assert_eq!((scale(&doc, 0), scale(&doc, bold)), (0.5, 1.0));
        assert!(doc.detach_serifs(rune, layer, &[(0, 0), (0, 1)]));
        assert_eq!((count(&doc, 0), count(&doc, bold)), (0, 0));

        for _ in 0..4 {
            assert!(doc.undo());
        }
        assert_eq!(doc.font.runes, before.runes, "four edits, four steps");
    }

    fn path_of_master(doc: &mut Document, master: usize) -> &mut RPath {
        let layer = doc.font.runes[0].master_layer_mut(master).unwrap();
        match &mut layer.shapes[0] {
            Shape::Path { path } => path,
            Shape::Component { .. } => panic!("no path"),
        }
    }

    #[test]
    fn masters_with_different_serifs_do_not_interpolate() {
        let mut doc = stem_font();
        let bold = doc.font.duplicate_master(0).unwrap();
        path_of_master(&mut doc, bold).nodes[0].serif = Some(Serif::new(NAME));
        let rune = &doc.font.runes[0];
        let found = crate::designspace::check_compatible(
            rune.master_layer(0).unwrap(),
            rune.master_layer(bold).unwrap(),
        );
        assert!(found.is_err(), "{found:?}");
    }

    #[test]
    fn components_and_previews_show_the_serifs_of_their_base() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 1]);
        let id = doc.font.take_id();
        doc.font.add_rune(Rune::new(id, "Iacute", None));
        let rune = doc.font.runes.iter_mut().find(|rune| rune.id == id);
        rune.unwrap().layers[0].shapes.push(Shape::Component {
            component: Component {
                transform: Affine::translate(1000.0, 0.0),
                ..Component::new("I")
            },
        });
        let layer = &doc.font.rune_by_name("Iacute").unwrap().layers[0];
        let paths = doc.font.placed_paths(layer, 0);
        assert_eq!(paths.len(), 1);
        let (low, high) = paths[0].path.bbox().unwrap();
        assert_eq!((low.x, high.x), (990.0, 1210.0));
    }

    #[test]
    fn decomposing_turns_serifs_into_nodes() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 1]);
        let wanted = drawn(&doc);
        let (rune, layer) = ids(&doc);
        doc.decompose_components(rune, layer);
        let layer = &doc.font.runes[0].layers[0];
        assert_eq!(layer.serifs().count(), 0);
        assert_eq!(path(layer), &wanted);
    }

    #[test]
    fn a_filter_works_on_the_outline_with_its_serifs() {
        let mut doc = stem_font();
        attach(&mut doc, &[0, 1]);
        let (rune, layer) = ids(&doc);
        let filter = crate::edits::Filter::Stroke(20.0, crate::filters::Cap::Butt);
        assert!(doc.apply_filter(rune, layer, &[], filter).is_some());
        let layer = &doc.font.runes[0].layers[0];
        assert_eq!(layer.serifs().count(), 0);
        let (low, high) = path(layer).bbox().unwrap();
        assert!(high.x - low.x > 200.0, "the feet are part of it");
    }

    #[test]
    fn renaming_the_serif_keeps_it_on_its_nodes() {
        let mut doc = stem_font();
        attach(&mut doc, &[0]);
        let id = doc.font.rune_by_name(NAME).unwrap().id;
        doc.rename_rune(id, "_corner.slab");
        let layer = &doc.font.runes[0].layers[0];
        assert_eq!(layer.serifs().next().unwrap().1.base, "_corner.slab");
        assert_eq!(drawn(&doc).nodes.len(), 6);
        assert!(doc.font.is_serif("_corner.slab"));
    }

    #[test]
    fn files_keep_serifs_and_old_files_have_none() {
        let mut doc = stem_font();
        let plain = serde_json::to_string(&doc.font.runes[0]).unwrap();
        assert!(!plain.contains("serif"), "nothing new in fonts without");
        attach(&mut doc, &[0, 1]);
        let (rune, layer) = ids(&doc);
        doc.scale_serifs(rune, layer, &[(0, 1)], 0.75);
        let text = serde_json::to_string(&doc.font.runes[0]).unwrap();
        let read: Rune = serde_json::from_str(&text).unwrap();
        assert_eq!(read, doc.font.runes[0]);
    }
}
