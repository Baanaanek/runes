//! Looks for things in a font that go wrong later: while exporting, while
//! interpolating, or on the screen of a reader.

use std::collections::{HashMap, HashSet};

use crate::document::{Document, StepName};
use crate::i18n::t;
use crate::model::{Font, Layer, LayerKind, MetricField, MetricKeyError, RPath, Rune, Shape};
use crate::render::layer_contours;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Check {
    // Problems that break an export or change what it shows.
    DesignSpace,
    Incompatible,
    Features,
    DuplicateName,
    DuplicateUnicode,
    MissingBase,
    ComponentLoop,
    MetricKey,
    OpenContour,
    Direction,
    DuplicateContour,
    // Things that are worth a look.
    EmptyContour,
    CloseNodes,
    MissingExtremes,
    UnusedKerning,
    NoSpace,
    NotDrawn,
}

impl Check {
    pub fn is_error(self) -> bool {
        self < Check::EmptyContour
    }

    /// Whether [`repair`] can solve it without asking anything.
    pub fn is_repairable(self) -> bool {
        matches!(
            self,
            Check::Direction
                | Check::DuplicateContour
                | Check::EmptyContour
                | Check::CloseNodes
                | Check::MissingExtremes
                | Check::UnusedKerning
        )
    }

    pub fn title(self) -> &'static str {
        match self {
            Check::DesignSpace => t("The masters span no design space"),
            Check::Incompatible => t("Masters do not fit together"),
            Check::Features => t("The feature code has an error"),
            Check::DuplicateName => t("Name is used twice"),
            Check::DuplicateUnicode => t("Unicode value is used twice"),
            Check::MissingBase => t("Component without its base rune"),
            Check::ComponentLoop => t("Component contains itself"),
            Check::MetricKey => t("Metric key cannot be resolved"),
            Check::OpenContour => t("Contour is open"),
            Check::Direction => t("Contour runs the wrong way"),
            Check::DuplicateContour => t("Contour is drawn twice"),
            Check::EmptyContour => t("Contour has no area"),
            Check::CloseNodes => t("Nodes lie on top of each other"),
            Check::MissingExtremes => t("Nodes at the extremes are missing"),
            Check::UnusedKerning => t("Kerning for runes that do not exist"),
            Check::NoSpace => t("The font has no space"),
            Check::NotDrawn => t("Nothing is drawn yet"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub check: Check,
    /// Rune, layer and contour that should be shown.
    pub rune: Option<u64>,
    pub layer: Option<u64>,
    pub shape: Option<usize>,
    pub detail: String,
}

impl Finding {
    fn font(check: Check, detail: impl Into<String>) -> Self {
        Self {
            check,
            rune: None,
            layer: None,
            shape: None,
            detail: detail.into(),
        }
    }

    fn rune(check: Check, rune: &Rune, detail: impl Into<String>) -> Self {
        Self {
            rune: Some(rune.id),
            ..Self::font(check, detail)
        }
    }
}

/// Everything that is worth reporting, the serious findings first.
pub fn check_font(font: &Font) -> Vec<Finding> {
    let mut found = Vec::new();
    check_names(font, &mut found);
    if font.masters.len() > 1 {
        match font.design_space() {
            Ok(_) => found.extend(
                font.compatibility_issues()
                    .into_iter()
                    .map(|(rune, detail)| Finding {
                        rune: Some(rune),
                        ..Finding::font(Check::Incompatible, detail)
                    }),
            ),
            Err(reason) => found.push(Finding::font(Check::DesignSpace, reason)),
        }
    }
    if let Err(reason) = crate::opentype::feature_report(font) {
        found.push(Finding::font(Check::Features, reason));
    }
    for pair in unused_kerning(font) {
        let pair = &font.kerning[pair];
        found.push(Finding::font(
            Check::UnusedKerning,
            format!("{} {}", pair.left, pair.right),
        ));
    }
    if !font.runes.is_empty() && font.rune_by_unicode(0x20).is_none() {
        found.push(Finding::font(Check::NoSpace, ""));
    }
    for rune in &font.runes {
        check_rune(font, rune, &mut found);
    }
    found.sort_by_key(|finding| finding.check);
    found
}

fn check_names(font: &Font, found: &mut Vec<Finding>) {
    let mut names: HashSet<&str> = HashSet::new();
    let mut codes: HashMap<u32, &str> = HashMap::new();
    for rune in &font.runes {
        if !names.insert(&rune.name) {
            found.push(Finding::rune(Check::DuplicateName, rune, ""));
        }
        for code in rune.codepoints() {
            if let Some(owner) = codes.insert(code, &rune.name) {
                found.push(Finding::rune(
                    Check::DuplicateUnicode,
                    rune,
                    format!("U+{code:04X} · {owner}"),
                ));
            }
        }
    }
}

fn check_rune(font: &Font, rune: &Rune, found: &mut Vec<Finding>) {
    for field in MetricField::ALL {
        if field.key(rune).trim().is_empty() {
            continue;
        }
        let broken = (0..font.masters.len())
            .find_map(|master| font.metric_key_state(rune.id, master, field).err());
        if let Some(error) = broken {
            let reason = match error {
                MetricKeyError::UnknownTarget => t("Unknown target"),
                MetricKeyError::Syntax => t("=A or =A+20"),
                MetricKeyError::Cycle => t("Cyclic key"),
            };
            found.push(Finding::rune(
                Check::MetricKey,
                rune,
                format!("{} · {reason}", field.key(rune)),
            ));
        }
    }
    // Backups and references are not part of the font.
    let layers = rune
        .layers
        .iter()
        .filter(|layer| !matches!(layer.kind, LayerKind::Backup | LayerKind::Background));
    let mut empty = true;
    for layer in layers {
        empty &= layer.shapes.is_empty();
        check_layer(font, rune, layer, found);
    }
    if empty && rune.export && rune.codepoints().any(is_visible) {
        found.push(Finding::rune(Check::NotDrawn, rune, ""));
    }
}

/// Whether a reader expects to see something for a character.
fn is_visible(code: u32) -> bool {
    let invisible = matches!(
        code,
        0x00AD | 0x034F | 0x061C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
            | 0x2028..=0x202E | 0x2060..=0x206F | 0x2800 | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0
            | 0xE0000..=0xE0FFF
    );
    !invisible && char::from_u32(code).is_some_and(|ch| !ch.is_whitespace() && !ch.is_control())
}

/// Nodes closer than this cannot be told apart.
fn same_place(font: &Font) -> f64 {
    font.units_per_em * 0.0005
}

fn shortest_segment(font: &Font) -> f64 {
    font.units_per_em * 0.002
}

fn check_layer(font: &Font, rune: &Rune, layer: &Layer, found: &mut Vec<Finding>) {
    let mut report = |check: Check, shape: usize, detail: String| {
        found.push(Finding {
            check,
            rune: Some(rune.id),
            layer: Some(layer.id),
            shape: Some(shape),
            detail: if detail.is_empty() {
                layer.name.clone()
            } else {
                format!("{} · {detail}", layer.name)
            },
        });
    };
    for (index, shape) in layer.shapes.iter().enumerate() {
        let path = match shape {
            Shape::Path { path } => path,
            Shape::Component { component } => {
                if font.rune_by_name(&component.base).is_none() {
                    report(Check::MissingBase, index, component.base.clone());
                } else if font.depends_on(&component.base, &rune.name) {
                    report(Check::ComponentLoop, index, component.base.clone());
                }
                continue;
            }
        };
        for (_, serif) in path.serifs() {
            if font.rune_by_name(&serif.base).is_none() {
                report(Check::MissingBase, index, serif.base.clone());
            } else if font.serif_drawing(&serif.base, layer.master).is_none() {
                let reason = t("no open contour");
                report(
                    Check::MissingBase,
                    index,
                    format!("{} · {reason}", serif.base),
                );
            }
        }
        if has_no_area(path) {
            report(Check::EmptyContour, index, String::new());
            continue;
        }
        // Serifs are drawn as open contours on purpose.
        if !path.closed && !font.is_serif(&rune.name) {
            report(Check::OpenContour, index, String::new());
        }
        if path.clone().merge_coincident_nodes(same_place(font)) {
            report(Check::CloseNodes, index, String::new());
        }
        let missing = path.clone().add_extremes(shortest_segment(font));
        if missing > 0 {
            report(Check::MissingExtremes, index, missing.to_string());
        }
        if is_repeated(layer, index) {
            report(Check::DuplicateContour, index, String::new());
        }
    }
    for shape in turned_contours(font, layer) {
        report(Check::Direction, shape, String::new());
    }
}

fn has_no_area(path: &RPath) -> bool {
    let flat = path.bbox().is_none_or(|(min, max)| {
        let size = max.sub(min);
        if path.closed {
            size.x < 1e-6 || size.y < 1e-6
        } else {
            size.x < 1e-6 && size.y < 1e-6
        }
    });
    path.nodes.len() < 2 || flat
}

fn is_repeated(layer: &Layer, index: usize) -> bool {
    layer.shapes[..index].contains(&layer.shapes[index])
}

/// Closed contours whose direction does not match their nesting.
pub fn turned_contours(font: &Font, layer: &Layer) -> Vec<usize> {
    layer_contours(font, layer, layer.master)
        .iter()
        .filter(|contour| !contour.from_component && contour.closed)
        .filter(|contour| match layer.shapes.get(contour.shape) {
            Some(Shape::Path { path }) if !has_no_area(path) => {
                (path.signed_area() > 0.0) != (contour.depth % 2 == 0)
            }
            _ => false,
        })
        .map(|contour| contour.shape)
        .collect()
}

/// Indices of kerning pairs that name a rune or group nobody has.
fn unused_kerning(font: &Font) -> Vec<usize> {
    let names: HashSet<&str> = font.runes.iter().map(|rune| rune.name.as_str()).collect();
    let left: HashSet<&str> = font
        .runes
        .iter()
        .map(|rune| rune.left_group.as_str())
        .collect();
    let right: HashSet<&str> = font
        .runes
        .iter()
        .map(|rune| rune.right_group.as_str())
        .collect();
    let known = |name: &str, is_group: bool, groups: &HashSet<&str>| {
        if is_group {
            groups.contains(name)
        } else {
            names.contains(name)
        }
    };
    font.kerning
        .iter()
        .enumerate()
        .filter(|(_, pair)| {
            !known(&pair.left, pair.left_is_group, &left)
                || !known(&pair.right, pair.right_is_group, &right)
        })
        .map(|(index, _)| index)
        .collect()
}

impl Document {
    /// Solves every finding of one kind in a single undo step. Locked runes
    /// and layers stay as they are. Returns how many findings disappeared.
    pub fn repair_findings(&mut self, check: Check) -> usize {
        if !check.is_repairable() {
            return 0;
        }
        let count = |font: &Font| {
            let found = check_font(font);
            found
                .iter()
                .filter(|finding| finding.check == check)
                .count()
        };
        let before = count(&self.font);
        if check == Check::UnusedKerning {
            let unused: HashSet<usize> = unused_kerning(&self.font).into_iter().collect();
            if unused.is_empty() {
                return 0;
            }
            self.snapshot_as(StepName::new("Fix Findings"));
            let mut index = 0;
            self.font.kerning.retain(|_| {
                index += 1;
                !unused.contains(&(index - 1))
            });
            self.refresh_dirty();
            return before;
        }
        let mut layers: Vec<(u64, u64)> = Vec::new();
        for finding in check_font(&self.font) {
            if let (true, Some(rune), Some(layer)) =
                (finding.check == check, finding.rune, finding.layer)
            {
                if !self.is_locked(rune, layer) && !layers.contains(&(rune, layer)) {
                    layers.push((rune, layer));
                }
            }
        }
        if layers.is_empty() {
            return 0;
        }
        self.snapshot_as(StepName::new("Fix Findings"));
        for (rune, layer) in layers {
            let font = self.font.clone();
            if let Some(layer) = self.layer_mut(rune, layer) {
                repair_layer(&font, layer, check);
            }
        }
        self.refresh_dirty();
        before - count(&self.font)
    }
}

fn repair_layer(font: &Font, layer: &mut Layer, check: Check) {
    match check {
        Check::Direction => {
            for index in turned_contours(font, layer) {
                if let Some(Shape::Path { path }) = layer.shapes.get_mut(index) {
                    path.reverse_direction();
                }
            }
        }
        Check::DuplicateContour => {
            for index in (0..layer.shapes.len()).rev() {
                if matches!(layer.shapes[index], Shape::Path { .. }) && is_repeated(layer, index) {
                    layer.shapes.remove(index);
                }
            }
        }
        Check::EmptyContour => layer
            .shapes
            .retain(|shape| !matches!(shape, Shape::Path { path } if has_no_area(path))),
        _ => {
            for shape in &mut layer.shapes {
                let Shape::Path { path } = shape else {
                    continue;
                };
                if check == Check::CloseNodes {
                    path.merge_coincident_nodes(same_place(font));
                } else {
                    path.add_extremes(shortest_segment(font));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;
    use crate::model::{Component, KerningPair, Node};

    fn kinds(font: &Font) -> Vec<Check> {
        let mut kinds: Vec<Check> = check_font(font)
            .iter()
            .map(|finding| finding.check)
            .collect();
        kinds.dedup();
        kinds
    }

    fn clean() -> Document {
        Document::new(build_demo_font())
    }

    #[test]
    fn the_sample_font_has_nothing_to_report() {
        assert_eq!(check_font(&build_demo_font()), []);
    }

    #[test]
    fn every_kind_of_problem_is_found() {
        let mut font = clean().font;
        let layer = |font: &mut Font, name: &str, shape: Shape| {
            let rune = font
                .runes
                .iter_mut()
                .find(|rune| rune.name == name)
                .unwrap();
            rune.layers[0].shapes.push(shape);
        };
        let path = |nodes: Vec<Node>, closed: bool| Shape::Path {
            path: RPath::new(nodes, closed),
        };
        let at = |x: f64, y: f64| Node::corner(x, y);
        let component = |base: &str| Shape::Component {
            component: Component::new(base),
        };
        layer(&mut font, "A", component("nowhere"));
        layer(&mut font, "H", component("H"));
        layer(
            &mut font,
            "period",
            path(vec![at(0.0, 0.0), at(0.0, 50.0)], false),
        );
        layer(&mut font, "period", path(vec![at(5.0, 5.0)], true));
        let ring = font.rune_by_name("o").unwrap().layers[0].shapes[0].clone();
        layer(&mut font, "o", ring);
        let square = vec![
            at(0.0, 0.0),
            at(0.1, 0.0),
            at(0.0, 90.0),
            at(90.0, 90.0),
            at(90.0, 0.0),
        ];
        layer(&mut font, "colon", path(square, true));
        font.kerning.push(KerningPair::glyph("A", "Ghost", 5.0));
        let a = font.runes.iter().position(|rune| rune.name == "A").unwrap();
        font.runes[a].width_key = "=Nobody".to_string();
        font.runes[a].extra_unicodes.push(0x48);
        let id = font.take_id();
        font.add_rune(Rune::new(id, "Q", Some(0x51)));
        let id = font.take_id();
        font.add_rune(Rune::new(id, "zerowidthspace", Some(0x200B)));

        let found = kinds(&font);
        for check in [
            Check::DuplicateUnicode,
            Check::MissingBase,
            Check::ComponentLoop,
            Check::MetricKey,
            Check::OpenContour,
            Check::DuplicateContour,
            Check::EmptyContour,
            Check::CloseNodes,
            Check::UnusedKerning,
            Check::NotDrawn,
        ] {
            assert!(found.contains(&check), "{check:?} is missing in {found:?}");
        }
        let empty: Vec<_> = check_font(&font)
            .into_iter()
            .filter(|finding| finding.check == Check::NotDrawn)
            .collect();
        assert_eq!(empty.len(), 1, "a zero-width space has nothing to draw");
        assert_eq!(found, {
            let mut sorted = found.clone();
            sorted.sort();
            sorted
        });

        let mut doc = Document::new(font);
        for check in found.into_iter().filter(|check| check.is_repairable()) {
            assert!(doc.repair_findings(check) > 0, "{check:?}");
            assert!(!kinds(&doc.font).contains(&check), "{check:?} is solved");
        }
        let solved = doc.font.clone();
        assert!(doc.undo());
        assert_ne!(doc.font, solved, "a repair can be undone");
    }

    #[test]
    fn locked_runes_are_reported_but_not_changed() {
        let mut doc = clean();
        let o = doc.font.rune_by_name("o").unwrap().id;
        let rune = doc.rune_mut(o).unwrap();
        if let Shape::Path { path } = &mut rune.layers[0].shapes[0] {
            path.reverse_direction();
        }
        rune.locked = true;
        assert_eq!(kinds(&doc.font), [Check::Direction]);
        assert_eq!(doc.repair_findings(Check::Direction), 0);
        assert!(!doc.can_undo() || doc.font.rune_by_name("o").unwrap().locked);
    }
}
