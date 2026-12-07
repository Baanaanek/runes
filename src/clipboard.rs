//! What Copy puts on the clipboard.
//!
//! The content travels as text through the clipboard of the system, so it can
//! be pasted into another window of Runes and into any text field.

use serde::{Deserialize, Serialize};

use crate::drawing::Selection;
use crate::model::{Anchor, Layer, RPath, Rune, Shape};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clip {
    Runes(Vec<Rune>),
    Outline {
        shapes: Vec<Shape>,
        anchors: Vec<Anchor>,
    },
}

/// Keeps foreign JSON from being taken for outlines.
#[derive(Serialize, Deserialize)]
struct Envelope {
    #[serde(rename = "runes-clipboard")]
    version: u32,
    content: Clip,
}

const VERSION: u32 = 1;

impl Clip {
    pub fn to_text(&self) -> String {
        let envelope = Envelope {
            version: VERSION,
            content: self.clone(),
        };
        serde_json::to_string(&envelope).unwrap_or_default()
    }

    /// Reads the clipboard text. Anything that Runes did not write is `None`.
    pub fn from_text(text: &str) -> Option<Self> {
        let envelope: Envelope = serde_json::from_str(text.trim()).ok()?;
        (envelope.version == VERSION).then_some(envelope.content)
    }

    /// The selected part of a drawing, or all of it without a selection. Runs of
    /// nodes become open paths when the rest of their contour is not selected.
    pub fn from_layer(layer: &Layer, selection: &Selection, anchor: Option<usize>) -> Option<Self> {
        if selection.is_empty() && anchor.is_none() {
            let clip = Self::Outline {
                shapes: layer.shapes.clone(),
                anchors: layer.anchors.clone(),
            };
            return (!layer.is_empty()).then_some(clip);
        }
        let mut shapes = Vec::new();
        for (index, shape) in layer.shapes.iter().enumerate() {
            let selected = |node: usize| selection.contains(&(index, node));
            match shape {
                Shape::Component { .. } if selected(0) => shapes.push(shape.clone()),
                Shape::Component { .. } => {}
                Shape::Path { path } => {
                    let parts = selected_parts(path, selected);
                    shapes.extend(parts.into_iter().map(|path| Shape::Path { path }));
                }
            }
        }
        let anchors = anchor
            .and_then(|index| layer.anchors.get(index).cloned())
            .into_iter()
            .collect::<Vec<_>>();
        (!shapes.is_empty() || !anchors.is_empty()).then_some(Self::Outline { shapes, anchors })
    }
}

fn selected_parts(path: &RPath, selected: impl Fn(usize) -> bool) -> Vec<RPath> {
    let count = path.nodes.len();
    if (0..count).all(&selected) {
        return if count > 0 {
            vec![path.clone()]
        } else {
            Vec::new()
        };
    }
    // Start behind an unselected node, so no run of a closed path is torn apart.
    let start = if path.closed {
        (0..count).find(|index| !selected(*index)).unwrap_or(0)
    } else {
        0
    };
    let mut parts: Vec<Vec<_>> = vec![Vec::new()];
    for index in (0..count).map(|step| (start + step) % count) {
        if selected(index) {
            if let Some(part) = parts.last_mut() {
                part.push(path.nodes[index].clone());
            }
        } else {
            parts.push(Vec::new());
        }
    }
    parts
        .into_iter()
        .filter(|nodes| nodes.len() > 1)
        .map(|nodes| RPath::new(nodes, false))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Component, P};

    fn layer() -> Layer {
        let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
        layer.shapes.push(Shape::Path {
            path: RPath::rectangle(0.0, 0.0, 100.0, 50.0),
        });
        layer.shapes.push(Shape::Component {
            component: Component::new("A"),
        });
        layer.anchors.push(Anchor {
            name: "top".to_string(),
            pos: P::new(50.0, 50.0),
        });
        layer
    }

    #[test]
    fn the_clipboard_text_round_trips_and_ignores_other_text() {
        let clip = Clip::from_layer(&layer(), &[], None).unwrap();
        assert_eq!(Clip::from_text(&clip.to_text()), Some(clip));
        let runes = Clip::Runes(vec![Rune::new(4, "A", Some(65))]);
        assert_eq!(Clip::from_text(&runes.to_text()), Some(runes));
        for other in [
            "",
            "Hello",
            "{}",
            "{\"runes-clipboard\":2,\"content\":{\"runes\":[]}}",
        ] {
            assert_eq!(Clip::from_text(other), None);
        }
    }

    #[test]
    fn only_the_selected_part_is_copied() {
        let layer = layer();
        let outline =
            |selection: &Selection, anchor| match Clip::from_layer(&layer, selection, anchor) {
                Some(Clip::Outline { shapes, anchors }) => (shapes, anchors.len()),
                _ => (Vec::new(), 0),
            };
        let whole: Vec<_> = (0..4).map(|node| (0, node)).collect();
        assert_eq!(outline(&whole, None), (vec![layer.shapes[0].clone()], 0));
        assert_eq!(outline(&[(1, 0)], None), (vec![layer.shapes[1].clone()], 0));
        assert_eq!(outline(&[], Some(0)), (Vec::new(), 1));
        // Nodes 3 and 0 are neighbours across the start of the contour.
        let (shapes, _) = outline(&[(0, 0), (0, 3)], None);
        let [Shape::Path { path }] = &shapes[..] else {
            panic!("{shapes:?}")
        };
        assert!(!path.closed);
        assert_eq!(path.nodes[0].pos, P::new(0.0, 50.0));
        assert_eq!(path.nodes[1].pos, P::ZERO);
        assert!(
            Clip::from_layer(&layer, &[(0, 1)], None).is_none(),
            "a point is no outline"
        );
    }
}
