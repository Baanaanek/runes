//! Builds accented letters and similar runes from the runes they consist of.

use unicode_normalization::char::{canonical_combining_class, decompose_canonical};

use crate::document::{Document, StepName};
use crate::model::{Affine, Anchor, Component, Font, Layer, Rune, Shape, P};

/// Accents that older fonts draw as runes of their own.
const SPACING_ACCENTS: [(char, char); 14] = [
    ('\u{0300}', '\u{0060}'),
    ('\u{0301}', '\u{00B4}'),
    ('\u{0302}', '\u{02C6}'),
    ('\u{0303}', '\u{02DC}'),
    ('\u{0304}', '\u{00AF}'),
    ('\u{0306}', '\u{02D8}'),
    ('\u{0307}', '\u{02D9}'),
    ('\u{0308}', '\u{00A8}'),
    ('\u{030A}', '\u{02DA}'),
    ('\u{030B}', '\u{02DD}'),
    ('\u{030C}', '\u{02C7}'),
    ('\u{0327}', '\u{00B8}'),
    ('\u{0328}', '\u{02DB}'),
    ('\u{0302}', '\u{005E}'),
];

/// Runes that are others next to each other.
const SEQUENCES: [(char, &str); 11] = [
    ('\u{2026}', "..."),
    ('\u{2025}', ".."),
    ('\u{201C}', "\u{2018}\u{2018}"),
    ('\u{201D}', "\u{2019}\u{2019}"),
    ('\u{201E}', "\u{201A}\u{201A}"),
    ('\u{00AB}', "\u{2039}\u{2039}"),
    ('\u{00BB}', "\u{203A}\u{203A}"),
    ('\u{2033}', "\u{2032}\u{2032}"),
    ('\u{01C7}', "LJ"),
    ('\u{01C9}', "lj"),
    ('\u{01CC}', "nj"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Recipe {
    /// A base with marks that attach to it, in reading order.
    Marks(String, Vec<(String, u8)>),
    Sequence(Vec<String>),
}

/// What a rune can be built from, as far as the font contains it. `Err` names
/// the character that is missing; `None` means that the rune is no composite.
pub fn recipe(font: &Font, rune: &Rune) -> Option<Result<Recipe, String>> {
    // "Adieresis.ss01" is built like "Adieresis", from "A.ss01" if it exists.
    let (stem, suffix) = match rune.name.split_once('.') {
        Some((stem, suffix)) if !stem.is_empty() => (stem, format!(".{suffix}")),
        _ => (rune.name.as_str(), String::new()),
    };
    let code = rune.unicode.or_else(|| {
        font.rune_by_name(stem)
            .filter(|_| !suffix.is_empty())?
            .unicode
    })?;
    let character = char::from_u32(code)?;
    let find = |wanted: char| -> Result<String, String> {
        let plain = font
            .rune_by_unicode(u32::from(wanted))
            .filter(|found| found.id != rune.id)
            .ok_or_else(|| match canonical_combining_class(wanted) {
                0 => format!("{wanted} (U+{:04X})", u32::from(wanted)),
                // A mark without a letter is hardly visible.
                _ => format!("U+{:04X}", u32::from(wanted)),
            })?;
        let special = font.rune_by_name(&format!("{}{suffix}", plain.name));
        Ok(special
            .filter(|_| !suffix.is_empty())
            .unwrap_or(plain)
            .name
            .clone())
    };
    if let Some((_, parts)) = SEQUENCES.iter().find(|(whole, _)| *whole == character) {
        return Some(
            parts
                .chars()
                .map(find)
                .collect::<Result<_, _>>()
                .map(Recipe::Sequence),
        );
    }
    let mut parts = Vec::new();
    decompose_canonical(character, |part| parts.push(part));
    let (&base, marks) = parts.split_first()?;
    if marks.is_empty()
        || marks
            .iter()
            .any(|mark| canonical_combining_class(*mark) == 0)
    {
        return None;
    }
    let above = marks
        .iter()
        .any(|mark| canonical_combining_class(*mark) == 230);
    let dotless = match base {
        'i' if above => find('\u{0131}').ok(),
        'j' if above => find('\u{0237}').ok(),
        _ => None,
    };
    let base_name = match dotless.map_or_else(|| find(base), Ok) {
        Ok(name) => name,
        Err(missing) => return Some(Err(missing)),
    };
    let mut named = Vec::new();
    for mark in marks {
        let found = find(*mark).or_else(|missing| {
            SPACING_ACCENTS
                .iter()
                .filter(|(combining, _)| combining == mark)
                .find_map(|(_, spacing)| find(*spacing).ok())
                .ok_or(missing)
        });
        let name = match found {
            Ok(name) => name,
            Err(missing) => return Some(Err(missing)),
        };
        // Capitals have flatter accents of their own in many fonts.
        let capital = format!("{name}.case");
        let name = if base.is_uppercase() && font.rune_by_name(&capital).is_some() {
            capital
        } else {
            name
        };
        named.push((name, canonical_combining_class(*mark)));
    }
    Some(Ok(Recipe::Marks(base_name, named)))
}

/// A component at `offset`. Automatic ones keep following the anchors and
/// widths of their runes, see [`Font::align_components`].
fn component(base: &str, offset: P, automatic: bool) -> Shape {
    Shape::Component {
        component: Component {
            transform: Affine::translate(offset.x.round(), offset.y.round()),
            automatic,
            ..Component::new(base)
        },
    }
}

/// Fills `layer` with the components of a recipe for its master.
fn fill(font: &Font, recipe: &Recipe, layer: &mut Layer) -> Option<()> {
    let master = layer.master;
    let part = |name: &str| font.rune_by_name(name)?.master_layer(master);
    let (mut shapes, mut anchors) = (Vec::new(), Vec::new());
    let width;
    match recipe {
        Recipe::Sequence(names) => {
            let mut pen = 0.0;
            let mut previous: Option<&str> = None;
            for name in names {
                pen += previous.map_or(0.0, |previous| font.kerning_value(previous, name));
                shapes.push(component(name, P::new(pen, 0.0), false));
                pen += part(name)?.width;
                previous = Some(name);
            }
            width = pen;
        }
        Recipe::Marks(base, marks) => {
            let base_layer = part(base)?;
            let body = font.layer_bounds(base_layer, master);
            width = base_layer.width;
            anchors = base_layer.anchors.clone();
            shapes.push(component(base, P::ZERO, true));
            // Marks without anchors stack above and below the letter.
            let (mut top, mut bottom) = body.map_or((0.0, 0.0), |(min, max)| (max.y, min.y));
            for (name, class) in marks {
                let mark = part(name)?;
                let attached = mark.anchors.iter().find_map(|anchor| {
                    let target = anchor.name.strip_prefix('_')?;
                    let at = anchors.iter().find(|own: &&Anchor| own.name == target)?;
                    Some(at.pos.sub(anchor.pos))
                });
                let offset = match (attached, body, font.layer_bounds(mark, master)) {
                    (Some(offset), ..) => offset,
                    (None, Some((min, max)), Some((low, high))) => {
                        let x = (min.x + max.x - low.x - high.x) * 0.5;
                        // Marks are drawn for lowercase letters.
                        let x_height = font.master_at(master).x_height;
                        let y = match class {
                            230 => {
                                let y = (top - x_height).max(0.0);
                                top = high.y + y - (low.y - x_height).max(0.0);
                                y
                            }
                            220 => {
                                let y = bottom.min(0.0);
                                bottom = low.y + y;
                                y
                            }
                            _ => 0.0,
                        };
                        P::new(x, y)
                    }
                    _ => P::ZERO,
                };
                shapes.push(component(name, offset, attached.is_some()));
                // The next mark sits on this one.
                for anchor in mark
                    .anchors
                    .iter()
                    .filter(|anchor| !anchor.name.starts_with('_'))
                {
                    let pos = anchor.pos.add(P::new(offset.x.round(), offset.y.round()));
                    match anchors.iter_mut().find(|own| own.name == anchor.name) {
                        Some(own) => own.pos = pos,
                        None => anchors.push(Anchor {
                            name: anchor.name.clone(),
                            pos,
                        }),
                    }
                }
            }
        }
    }
    layer.shapes = shapes;
    layer.anchors = anchors;
    layer.width = width;
    Some(())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompositeReport {
    pub built: usize,
    /// Characters that would have been needed, without repetition.
    pub missing: Vec<String>,
}

impl Document {
    /// Builds runes from components in one undo step. Unless `replace` is set,
    /// runes that already contain a drawing stay as they are.
    pub fn build_composites(&mut self, ids: &[u64], replace: bool) -> CompositeReport {
        let mut report = CompositeReport::default();
        let mut edited = self.font.clone();
        for id in ids {
            let Some(rune) = self.rune(*id).filter(|rune| !rune.locked) else {
                continue;
            };
            let recipe = match recipe(&self.font, rune) {
                Some(Ok(recipe)) => recipe,
                Some(Err(missing)) => {
                    if !report.missing.contains(&missing) {
                        report.missing.push(missing);
                    }
                    continue;
                }
                None => continue,
            };
            let mut copy = rune.clone();
            let mut changed = false;
            for layer in &mut copy.layers {
                let master = layer.kind == crate::model::LayerKind::Master && !layer.locked;
                if !master || !(replace || layer.shapes.is_empty()) {
                    continue;
                }
                let mut built = layer.clone();
                if fill(&self.font, &recipe, &mut built).is_some() && built != *layer {
                    *layer = built;
                    changed = true;
                }
            }
            if changed {
                report.built += 1;
                if let Some(target) = edited.runes.iter_mut().find(|rune| rune.id == *id) {
                    *target = copy;
                }
            }
        }
        if report.built > 0 {
            self.snapshot_as(StepName::new("Build from Components"));
            self.font = edited;
            self.refresh_dirty();
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RPath;

    /// Letters 100 wide and 500 (capitals 700) high, and accents above x-height.
    fn font(anchors: bool) -> Font {
        let mut font = Font::new("Accents");
        font.masters[0].x_height = 500.0;
        let mut add =
            |name: &str, code: u32, width: f64, area: Option<[f64; 4]>, at: &[(&str, f64, f64)]| {
                let id = font.take_id();
                font.add_rune(Rune::new(id, name, Some(code)));
                let layer = &mut font.runes.last_mut().unwrap().layers[0];
                layer.width = width;
                if let Some([x, y, w, h]) = area {
                    layer.shapes.push(Shape::Path {
                        path: RPath::rectangle(x, y, w, h),
                    });
                }
                for (name, x, y) in at.iter().filter(|_| anchors) {
                    layer.anchors.push(Anchor {
                        name: name.to_string(),
                        pos: P::new(*x, *y),
                    });
                }
            };
        add(
            "a",
            0x61,
            120.0,
            Some([10.0, 0.0, 100.0, 500.0]),
            &[("top", 65.0, 500.0), ("bottom", 60.0, 0.0)],
        );
        add(
            "A",
            0x41,
            120.0,
            Some([10.0, 0.0, 100.0, 700.0]),
            &[("top", 60.0, 700.0)],
        );
        add(
            "i",
            0x69,
            60.0,
            Some([10.0, 0.0, 40.0, 700.0]),
            &[("top", 30.0, 700.0)],
        );
        add(
            "dotlessi",
            0x131,
            60.0,
            Some([10.0, 0.0, 40.0, 500.0]),
            &[("top", 30.0, 500.0)],
        );
        add(
            "circumflexcomb",
            0x302,
            0.0,
            Some([-50.0, 550.0, 40.0, 80.0]),
            &[("_top", -30.0, 500.0), ("top", -30.0, 650.0)],
        );
        add(
            "acutecomb",
            0x301,
            0.0,
            Some([-40.0, 550.0, 20.0, 80.0]),
            &[("_top", -30.0, 500.0), ("top", -30.0, 650.0)],
        );
        add(
            "dotbelowcomb",
            0x323,
            0.0,
            Some([-40.0, -90.0, 20.0, 20.0]),
            &[("_bottom", -30.0, 0.0)],
        );
        add("period", 0x2E, 40.0, Some([10.0, 0.0, 20.0, 20.0]), &[]);
        for (name, code) in [
            ("aacute", 0xE1),
            ("Aacute", 0xC1),
            ("iacute", 0xED),
            ("acircumflexacute", 0x1EA5),
            ("acircumflexdotbelow", 0x1EAD),
            ("ellipsis", 0x2026),
            ("agrave", 0xE0),
            ("b", 0x62),
        ] {
            add(name, code, 333.0, None, &[]);
        }
        font
    }

    fn built(doc: &Document, name: &str) -> Vec<(String, f64, f64)> {
        doc.font.rune_by_name(name).unwrap().layers[0]
            .shapes
            .iter()
            .map(|shape| match shape {
                Shape::Component { component } => {
                    let at = component.transform;
                    (component.base.clone(), at.tx, at.ty)
                }
                _ => panic!("no component"),
            })
            .collect()
    }

    fn compose(anchors: bool) -> (Document, CompositeReport) {
        let mut doc = Document::new(font(anchors));
        let ids: Vec<u64> = doc.font.runes.iter().map(|rune| rune.id).collect();
        let report = doc.build_composites(&ids, false);
        (doc, report)
    }

    fn part(name: &str, x: f64, y: f64) -> (String, f64, f64) {
        (name.to_string(), x, y)
    }

    #[test]
    fn marks_attach_to_anchors_and_to_each_other() {
        let (mut doc, report) = compose(true);
        assert_eq!(report.built, 6);
        assert_eq!(report.missing, ["U+0300"]);
        assert_eq!(
            built(&doc, "aacute"),
            [part("a", 0.0, 0.0), part("acutecomb", 95.0, 0.0)]
        );
        assert_eq!(
            built(&doc, "Aacute"),
            [part("A", 0.0, 0.0), part("acutecomb", 90.0, 200.0)]
        );
        assert_eq!(built(&doc, "iacute")[0].0, "dotlessi");
        assert_eq!(
            built(&doc, "acircumflexacute"),
            [
                part("a", 0.0, 0.0),
                part("circumflexcomb", 95.0, 0.0),
                part("acutecomb", 95.0, 150.0)
            ]
        );
        let layer = &doc.font.rune_by_name("acircumflexacute").unwrap().layers[0];
        assert_eq!(layer.width, 120.0);
        let top = layer
            .anchors
            .iter()
            .find(|anchor| anchor.name == "top")
            .unwrap();
        assert_eq!(top.pos, P::new(65.0, 800.0), "the next mark goes on top");
        assert_eq!(
            built(&doc, "ellipsis"),
            [
                part("period", 0.0, 0.0),
                part("period", 40.0, 0.0),
                part("period", 80.0, 0.0)
            ]
        );
        assert!(doc.undo() && !doc.can_undo(), "everything is one step");
    }

    #[test]
    fn built_accents_follow_later_changes_of_their_letter() {
        let (mut doc, _) = compose(true);
        let automatic = |doc: &Document, name: &str| -> Vec<bool> {
            doc.font.rune_by_name(name).unwrap().layers[0]
                .shapes
                .iter()
                .map(|shape| matches!(shape, Shape::Component { component } if component.automatic))
                .collect()
        };
        assert_eq!(automatic(&doc, "Aacute"), [true, true]);
        assert_eq!(
            automatic(&doc, "ellipsis"),
            [false, false, false],
            "sequences keep their kerning"
        );

        // Raising the top anchor of A and widening it moves Aacute along.
        let a = doc.font.rune_by_name("A").unwrap();
        let (rune, layer) = (a.id, a.layers[0].id);
        assert!(doc.edit_layer(rune, layer, |layer| {
            layer.anchors[0].pos = P::new(70.0, 740.0);
            layer.width = 150.0;
        }));
        assert_eq!(
            built(&doc, "Aacute"),
            [part("A", 0.0, 0.0), part("acutecomb", 100.0, 240.0)]
        );
        assert_eq!(
            doc.font.rune_by_name("Aacute").unwrap().layers[0].width,
            150.0
        );
        assert!(doc.undo());
        assert_eq!(
            built(&doc, "Aacute"),
            [part("A", 0.0, 0.0), part("acutecomb", 90.0, 200.0)]
        );
    }

    #[test]
    fn marks_without_anchors_are_centered_and_stacked() {
        let (doc, _) = compose(false);
        assert_eq!(built(&doc, "aacute")[1], part("acutecomb", 90.0, 0.0));
        assert_eq!(built(&doc, "Aacute")[1], part("acutecomb", 90.0, 200.0));
        let parts = built(&doc, "acircumflexacute");
        assert_eq!(parts[2].2, 80.0, "the second accent clears the first one");
        assert_eq!(
            built(&doc, "acircumflexdotbelow").last().unwrap().0,
            "circumflexcomb"
        );
    }

    #[test]
    fn drawings_are_only_replaced_on_request() {
        let mut doc = Document::new(font(true));
        let id = doc.font.rune_by_name("aacute").unwrap().id;
        let drawing = Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 9.0, 9.0),
        };
        doc.rune_mut(id).unwrap().layers[0]
            .shapes
            .push(drawing.clone());
        assert_eq!(doc.build_composites(&[id], false).built, 0);
        assert_eq!(doc.rune(id).unwrap().layers[0].shapes, [drawing]);
        assert_eq!(doc.build_composites(&[id], true).built, 1);
        assert_eq!(
            doc.build_composites(&[id], true).built,
            0,
            "nothing left to do"
        );
        let b = doc.font.rune_by_name("b").unwrap().id;
        assert_eq!(doc.build_composites(&[b], true), CompositeReport::default());
    }

    #[test]
    fn variants_and_capital_accents_come_first() {
        let mut font = font(true);
        for (name, code) in [
            ("a.ss01", None),
            ("aacute.ss01", None),
            ("acutecomb.case", None),
        ] {
            let id = font.take_id();
            font.add_rune(Rune::new(id, name, code));
        }
        let recipe_of = |name: &str| {
            recipe(&font, font.rune_by_name(name).unwrap())
                .unwrap()
                .unwrap()
        };
        let marks =
            |base: &str, mark: &str| Recipe::Marks(base.to_string(), vec![(mark.to_string(), 230)]);
        assert_eq!(recipe_of("aacute.ss01"), marks("a.ss01", "acutecomb"));
        assert_eq!(recipe_of("Aacute"), marks("A", "acutecomb.case"));
    }
}
