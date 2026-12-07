//! Shapes on a layer: paths and components.

use super::*;

/// How a component relates to the outlines around it. Plain components are
/// simply transformed; smart components follow a target anchor; cap and corner
/// components keep their shape rigid so a cap does not become thicker and a
/// corner does not shear when the component is transformed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ComponentSemantic {
    #[default]
    Plain,
    Smart,
    Cap,
    Corner,
}

impl ComponentSemantic {
    pub const ALL: [ComponentSemantic; 4] = [
        ComponentSemantic::Plain,
        ComponentSemantic::Smart,
        ComponentSemantic::Cap,
        ComponentSemantic::Corner,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ComponentSemantic::Plain => "plain",
            ComponentSemantic::Smart => "smart",
            ComponentSemantic::Cap => "cap",
            ComponentSemantic::Corner => "corner",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ComponentSemantic::Plain => crate::i18n::t("Plain"),
            ComponentSemantic::Smart => crate::i18n::t("Smart"),
            ComponentSemantic::Cap => crate::i18n::t("Cap"),
            ComponentSemantic::Corner => crate::i18n::t("Corner"),
        }
    }

    /// Cap, corner and smart components preserve their proportions under a
    /// non-uniform transform. Plain components keep the exact affine matrix.
    pub fn keeps_shape(self) -> bool {
        !matches!(self, ComponentSemantic::Plain)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub base: String,
    #[serde(default)]
    pub transform: Affine,
    /// Older files only contain base and transform and load as plain.
    #[serde(default)]
    pub semantic: ComponentSemantic,
    /// Optional anchor in the base rune. It marks the attachment point and
    /// acts as the pivot when the component is rotated or scaled.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub anchor: String,
    /// Optional anchor in the parent layer. Smart components fall back to the
    /// anchor with the same name; cap and corner components only use an
    /// explicitly named target.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent_anchor: String,
    /// Placed from the anchors of the components before it, like automatic
    /// alignment in Glyphs: a mark's `_top` sits on the `top` of the letter
    /// before it, and a component without a matching anchor follows the
    /// advance width of the ones before. Such a layer takes the width of
    /// its letters. See [`Font::align_components`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
}

impl Default for Component {
    fn default() -> Self {
        Self {
            base: String::new(),
            transform: Affine::IDENTITY,
            semantic: ComponentSemantic::Plain,
            anchor: String::new(),
            parent_anchor: String::new(),
            automatic: false,
        }
    }
}

impl Component {
    /// A plain reference at the position of the base rune.
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            transform: Affine::IDENTITY,
            semantic: ComponentSemantic::Plain,
            anchor: String::new(),
            parent_anchor: String::new(),
            automatic: false,
        }
    }

    /// The anchor that keeps a cap, corner or smart component attached. If the
    /// named anchor is missing, the visual centre of the base layer is used so
    /// the component still transforms around a stable point.
    pub fn attachment(&self, base: &Layer) -> P {
        if !self.anchor.is_empty() {
            if let Some(anchor) = base.anchors.iter().find(|a| a.name == self.anchor) {
                return anchor.pos;
            }
        }
        base.bbox()
            .map(|(min, max)| P::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5))
            .unwrap_or(P::ZERO)
    }

    /// Target anchor for a smart component, or an explicit target for a cap or
    /// corner. A smart component falls back to the base anchor name so equal
    /// anchor names on base and parent align automatically.
    pub fn target_anchor(&self, parent: &Layer) -> Option<P> {
        let name = if !self.parent_anchor.is_empty() {
            self.parent_anchor.as_str()
        } else if self.semantic == ComponentSemantic::Smart {
            self.anchor.as_str()
        } else {
            return None;
        };
        if name.is_empty() {
            return None;
        }
        parent
            .anchors
            .iter()
            .find(|anchor| anchor.name == name)
            .map(|anchor| anchor.pos)
    }

    /// Transform used for drawing, decomposition and export. Plain components
    /// keep `transform` exactly. The other semantics remove shear and
    /// non-uniform scaling around the attachment anchor; smart components then
    /// move that anchor onto the parent target. Cap and corner components keep
    /// the position the original transform would give the anchor, so a visible
    /// cap does not jump while its outline stays undistorted.
    pub fn resolved_transform(&self, base: &Layer, parent: &Layer) -> Affine {
        if !self.semantic.keeps_shape() {
            return self.transform;
        }
        let pivot = self.attachment(base);
        let target = self
            .target_anchor(parent)
            .unwrap_or_else(|| self.transform.apply(pivot));
        rigid_transform(self.transform, pivot, target)
    }

    /// Resolves a component against its base rune and the layer that contains
    /// it. Returns `None` when the base rune or master layer is missing.
    pub fn resolved_transform_in(
        &self,
        font: &Font,
        parent: &Layer,
        master: usize,
    ) -> Option<Affine> {
        let base = font.rune_by_name(&self.base)?;
        let base_layer = base.master_layer(master)?;
        Some(self.resolved_transform(base_layer, parent))
    }

    /// Where the attachment marker is drawn after resolution. Used by the
    /// canvas overlay and the component tests.
    pub fn placed_anchor(&self, font: &Font, parent: &Layer, master: usize) -> Option<P> {
        let base = font.rune_by_name(&self.base)?;
        let base_layer = base.master_layer(master)?;
        Some(
            self.resolved_transform(base_layer, parent)
                .apply(self.attachment(base_layer)),
        )
    }
}

/// Removes shear and non-uniform scale while retaining rotation, reflection
/// and translation. Degenerate transforms fall back to a translation-only
/// matrix instead of collapsing the component to a point.
fn rigid_transform(transform: Affine, pivot: P, target: P) -> Affine {
    let sx = (transform.a * transform.a + transform.b * transform.b).sqrt();
    let sy = (transform.c * transform.c + transform.d * transform.d).sqrt();
    let determinant = transform.a * transform.d - transform.b * transform.c;
    let scale = if sx > 1e-9 && sy > 1e-9 {
        (sx * sy).sqrt()
    } else {
        sx.max(sy)
    };
    if scale <= 1e-9 {
        return Affine {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: target.x - pivot.x,
            ty: target.y - pivot.y,
        };
    }
    let angle = if sx > 1e-9 {
        transform.b.atan2(transform.a)
    } else {
        (-transform.c).atan2(transform.d)
    };
    let (sin, cos) = angle.sin_cos();
    let mirror = if determinant < 0.0 { -1.0 } else { 1.0 };
    let a = cos * scale;
    let b = sin * scale;
    let c = -sin * scale * mirror;
    let d = cos * scale * mirror;
    Affine {
        a,
        b,
        c,
        d,
        tx: target.x - (a * pivot.x + c * pivot.y),
        ty: target.y - (b * pivot.x + d * pivot.y),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    Path { path: RPath },
    Component { component: Component },
}

impl Shape {
    pub fn bbox(&self) -> Option<(P, P)> {
        match self {
            Shape::Path { path } => path.bbox(),
            Shape::Component { .. } => None,
        }
    }
}
