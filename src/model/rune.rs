//! Anchors, guides, layers and runes.

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub name: String,
    pub pos: P,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideAxis {
    Horizontal,
    Vertical,
    Angled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub pos: P,
    pub angle: f64,
    pub axis: GuideAxis,
    pub name: String,
    pub global: bool,
    pub locked: bool,
}

impl Guide {
    pub fn horizontal(y: f64) -> Self {
        Self {
            pos: P::new(0.0, y),
            angle: 0.0,
            axis: GuideAxis::Horizontal,
            name: String::new(),
            global: false,
            locked: false,
        }
    }

    pub fn vertical(x: f64) -> Self {
        Self {
            pos: P::new(x, 0.0),
            angle: 90.0,
            axis: GuideAxis::Vertical,
            name: String::new(),
            global: false,
            locked: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerKind {
    Master,
    Backup,
    Intermediate,
    Alternate,
    Color,
    Background,
}

impl LayerKind {
    pub fn label(self) -> &'static str {
        match self {
            LayerKind::Master => crate::i18n::t("Master"),
            LayerKind::Backup => crate::i18n::t("Backup"),
            LayerKind::Intermediate => crate::i18n::t("Intermediate"),
            LayerKind::Alternate => crate::i18n::t("Alternate"),
            LayerKind::Color => crate::i18n::t("Color"),
            LayerKind::Background => crate::i18n::t("Background"),
        }
    }

    pub fn is_special(self) -> bool {
        matches!(
            self,
            LayerKind::Intermediate | LayerKind::Alternate | LayerKind::Color
        )
    }

    pub fn all() -> [LayerKind; 6] {
        [
            LayerKind::Master,
            LayerKind::Backup,
            LayerKind::Intermediate,
            LayerKind::Alternate,
            LayerKind::Color,
            LayerKind::Background,
        ]
    }
}

/// A reference image placed behind a layer's outlines. Positions and sizes use
/// font units; the source file stays outside the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundImage {
    /// Absolute path to the image file. Missing files are reported by the
    /// inspector instead of being dropped from the document.
    pub path: String,
    /// Font-unit position of the image's top-left corner.
    pub x: f64,
    pub y: f64,
    /// Font units per image pixel.
    pub scale: f64,
    #[serde(default = "default_background_opacity")]
    pub opacity: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
}

fn default_background_opacity() -> f32 {
    0.4
}

fn default_true() -> bool {
    true
}

/// The direction a manual TrueType hint aligns. A horizontal hint snaps an
/// edge at a y coordinate; a vertical hint snaps an edge at an x coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintAxis {
    Horizontal,
    Vertical,
}

impl HintAxis {
    pub fn label(self) -> &'static str {
        match self {
            HintAxis::Horizontal => crate::i18n::t("Horizontal"),
            HintAxis::Vertical => crate::i18n::t("Vertical"),
        }
    }
}

/// A manual hint stored with a layer. Export snaps the closest outline edge at
/// `position` and the opposite edge `width` font units away to the pixel grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hint {
    pub axis: HintAxis,
    pub position: f64,
    pub width: f64,
}

impl Hint {
    pub fn new(axis: HintAxis, position: f64, width: f64) -> Self {
        Self {
            axis,
            position,
            width: width.max(0.0),
        }
    }
}

impl BackgroundImage {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            opacity: default_background_opacity(),
            visible: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    /// Index into `Font::masters`.
    pub master: usize,
    /// The layer this one is based on (used for intermediate / alternate shapes).
    pub associated_master: Option<usize>,
    /// Additional brace/bracket label, e.g. `{700}` or `[bracket.alt]`.
    pub condition: String,
    pub width: f64,
    pub lsb: f64,
    pub color: Option<String>,
    pub shapes: Vec<Shape>,
    pub anchors: Vec<Anchor>,
    pub guides: Vec<Guide>,
    pub visible: bool,
    pub locked: bool,
    /// When set, this layer is not drawn: its outlines clip every visible
    /// layer below it in the rune's layer list.
    #[serde(default)]
    pub mask: bool,
    /// Optional tracing reference drawn behind this layer's outlines.
    #[serde(default)]
    pub background: Option<BackgroundImage>,
    /// Manual TrueType hints. Older documents simply have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<Hint>,
    /// A note about this drawing only, beside the rune's own note. Older
    /// documents have none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Layer {
    pub fn new_master(id: u64, name: &str, master: usize, width: f64) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind: LayerKind::Master,
            master,
            associated_master: None,
            condition: String::new(),
            width,
            lsb: 0.0,
            color: None,
            shapes: Vec::new(),
            anchors: Vec::new(),
            guides: Vec::new(),
            visible: true,
            locked: false,
            mask: false,
            background: None,
            hints: Vec::new(),
            note: String::new(),
        }
    }

    pub fn bbox(&self) -> Option<(P, P)> {
        let mut result: Option<(P, P)> = None;
        for shape in &self.shapes {
            if let Some((min, max)) = shape.bbox() {
                result = Some(match result {
                    None => (min, max),
                    Some((amin, amax)) => (
                        P::new(amin.x.min(min.x), amin.y.min(min.y)),
                        P::new(amax.x.max(max.x), amax.y.max(max.y)),
                    ),
                });
            }
        }
        result
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.anchors.is_empty()
    }

    pub fn path_count(&self) -> usize {
        self.shapes
            .iter()
            .filter(|s| matches!(s, Shape::Path { .. }))
            .count()
    }

    pub fn point_count(&self) -> usize {
        self.shapes
            .iter()
            .map(|s| match s {
                Shape::Path { path } => path.nodes.len(),
                Shape::Component { .. } => 0,
            })
            .sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Letter,
    Number,
    Separator,
    Punctuation,
    Symbol,
    Mark,
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Letter,
        Category::Number,
        Category::Separator,
        Category::Punctuation,
        Category::Symbol,
        Category::Mark,
        Category::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Letter => crate::i18n::t("Letter"),
            Category::Number => crate::i18n::t("Number"),
            Category::Separator => crate::i18n::t("Separator"),
            Category::Punctuation => crate::i18n::t("Punctuation"),
            Category::Symbol => crate::i18n::t("Symbol"),
            Category::Mark => crate::i18n::t("Mark"),
            Category::Other => crate::i18n::t("Other"),
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            Category::Letter => crate::i18n::t("Letters"),
            Category::Number => crate::i18n::t("Numbers"),
            Category::Separator => crate::i18n::t("Separators"),
            Category::Punctuation => crate::i18n::t("Punctuation"),
            Category::Symbol => crate::i18n::t("Symbols"),
            Category::Mark => crate::i18n::t("Marks"),
            Category::Other => crate::i18n::t("Other"),
        }
    }

    /// Stable ASCII identifier for widget keys and persistence.
    pub fn key(self) -> &'static str {
        match self {
            Category::Letter => "letter",
            Category::Number => "number",
            Category::Separator => "separator",
            Category::Punctuation => "punctuation",
            Category::Symbol => "symbol",
            Category::Mark => "mark",
            Category::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuneColor {
    None,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Gray,
}

impl RuneColor {
    pub const ALL: [RuneColor; 9] = [
        RuneColor::None,
        RuneColor::Red,
        RuneColor::Orange,
        RuneColor::Yellow,
        RuneColor::Green,
        RuneColor::Blue,
        RuneColor::Purple,
        RuneColor::Pink,
        RuneColor::Gray,
    ];

    /// Solid sRGB colors used by the COLR/CPAL export. `None` is not painted.
    pub fn rgb(self) -> Option<[u8; 3]> {
        match self {
            RuneColor::None => None,
            RuneColor::Red => Some([0xE0, 0x4B, 0x4B]),
            RuneColor::Orange => Some([0xE8, 0x8B, 0x2E]),
            RuneColor::Yellow => Some([0xE6, 0xC2, 0x2E]),
            RuneColor::Green => Some([0x1A, 0xB8, 0x4E]),
            RuneColor::Blue => Some([0x2D, 0x7F, 0xD1]),
            RuneColor::Purple => Some([0x7C, 0x5C, 0xC6]),
            RuneColor::Pink => Some([0xD9, 0x5C, 0x9B]),
            RuneColor::Gray => Some([0x82, 0x82, 0x80]),
        }
    }

    pub fn palette_index(self) -> Option<u8> {
        match self {
            RuneColor::None => None,
            RuneColor::Red => Some(0),
            RuneColor::Orange => Some(1),
            RuneColor::Yellow => Some(2),
            RuneColor::Green => Some(3),
            RuneColor::Blue => Some(4),
            RuneColor::Purple => Some(5),
            RuneColor::Pink => Some(6),
            RuneColor::Gray => Some(7),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rune {
    pub id: u64,
    pub name: String,
    pub unicode: Option<u32>,
    pub category: Category,
    pub script: String,
    pub sub_category: String,
    pub export: bool,
    pub color: RuneColor,
    pub tags: Vec<String>,
    pub note: String,
    pub production_name: String,
    pub left_group: String,
    pub right_group: String,
    /// Optional metric keys (`=A` or `=A+20`). Empty means the stored value is
    /// independent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub width_key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lsb_key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rsb_key: String,
    /// Further code points that map to this rune besides `unicode`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_unicodes: Vec<u32>,
    /// Other names the rune is known by, such as the name another program or
    /// an older version of the font gave it. The search finds them; the font
    /// itself only ever uses `name`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_names: Vec<String>,
    pub locked: bool,
    pub layers: Shared<Layer>,
}

impl Rune {
    pub fn new(id: u64, name: impl Into<String>, unicode: Option<u32>) -> Self {
        Self {
            id,
            name: name.into(),
            unicode,
            category: Category::Other,
            script: String::new(),
            sub_category: String::new(),
            export: true,
            color: RuneColor::None,
            tags: Vec::new(),
            note: String::new(),
            production_name: String::new(),
            left_group: String::new(),
            right_group: String::new(),
            width_key: String::new(),
            lsb_key: String::new(),
            rsb_key: String::new(),
            extra_unicodes: Vec::new(),
            alt_names: Vec::new(),
            locked: false,
            layers: Shared::new(),
        }
    }

    /// Changes the category and drops a reference subcategory that belonged to
    /// the previous category. Manual category edits must not leave a rune in a
    /// subcategory its new category cannot contain.
    pub fn set_category(&mut self, category: Category) {
        if self.category != category {
            self.category = category;
            self.sub_category.clear();
        }
    }

    /// Every code point mapped to this rune, primary value first.
    pub fn codepoints(&self) -> impl Iterator<Item = u32> + '_ {
        self.unicode
            .into_iter()
            .chain(self.extra_unicodes.iter().copied())
    }

    pub fn display_char(&self) -> Option<char> {
        self.unicode.and_then(char::from_u32)
    }

    pub fn unicode_string(&self) -> String {
        match self.unicode {
            Some(cp) => format!("U+{:04X}", cp),
            None => crate::i18n::t("Unencoded").to_string(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.layers.iter().all(|l| l.is_empty())
    }

    pub fn master_layer(&self, master: usize) -> Option<&Layer> {
        self.layers
            .iter()
            .find(|l| l.kind == LayerKind::Master && l.master == master)
    }

    pub fn master_layer_mut(&mut self, master: usize) -> Option<&mut Layer> {
        self.layers
            .iter_mut()
            .find(|l| l.kind == LayerKind::Master && l.master == master)
    }

    pub fn base_width(&self, master: usize) -> f64 {
        self.master_layer(master).map(|l| l.width).unwrap_or(0.0)
    }

    /// See `Font::takes_default_kerning`.
    pub fn takes_default_kerning(&self) -> bool {
        !matches!(self.category, Category::Mark | Category::Separator) && self.base_width(0) > 0.0
    }
}
