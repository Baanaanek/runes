//! Sources of the Glyphs app, in the formats of Glyphs 2 and Glyphs 3.
//!
//! A source becomes a new document with every master, its master layers and
//! the brace and bracket layers. Axis values go through the "Axis Location"
//! parameters when all masters have one, so Runes sees the same coordinates as
//! an exported variable font.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::designspace::{parse_position, parse_range, DesignSpace};
use crate::i18n::t;
use crate::model::{
    Affine, Anchor, Category, Component, CustomAxis, CustomParameter, Font, FontFeature,
    KerningPair, Layer, LayerKind, Master, MetricKey, NodeOrientation, RPath, Rune, RuneColor,
    Shape, P,
};
use crate::tr;
use crate::ufo::{read_points, PointKind, StoredPoint};

pub mod plist;

use plist::Plist;

const LEFT_GROUP: &str = "@MMK_L_";
const RIGHT_GROUP: &str = "@MMK_R_";

/// Custom parameters with a number that Runes knows under the same name.
const NUMBERS: [&str; 12] = [
    "typoAscender",
    "typoDescender",
    "typoLineGap",
    "hheaAscender",
    "hheaDescender",
    "hheaLineGap",
    "winAscent",
    "winDescent",
    "underlinePosition",
    "underlineThickness",
    "strikeoutPosition",
    "strikeoutSize",
];

/// Texts of the font that become custom parameters, with the keys Glyphs 3
/// (properties) and Glyphs 2 (font keys or parameters) use for them.
const TEXTS: [(&str, &[&str]); 7] = [
    ("manufacturer", &["manufacturers", "manufacturer"]),
    ("vendorURL", &["manufacturerURL"]),
    ("licenseURL", &["licenseURL"]),
    ("trademark", &["trademarks", "trademark"]),
    ("description", &["descriptions", "description"]),
    ("sampleText", &["sampleTexts", "sampleText"]),
    ("vendorID", &["vendorID"]),
];

/// Opens a `.glyphs` file or a `.glyphspackage` folder.
pub fn import(path: &Path) -> Result<Font, String> {
    import_reporting(path).map(|(font, _)| font)
}

/// Like [`import`], and also returns what the source contains but Runes cannot
/// keep, such as vertical kerning.
pub fn import_reporting(path: &Path) -> Result<(Font, Vec<String>), String> {
    let fallback = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| t("Untitled").to_string());
    let root = if path.is_dir() {
        read_package(path)?
    } else {
        read_plist(path)?
    };
    from_plist_reporting(&root, &fallback)
}

fn could_not_read(path: &Path, error: impl std::fmt::Display) -> String {
    tr!("Could not read {}: {}", path.display(), error)
}

fn read_plist(path: &Path) -> Result<Plist, String> {
    let text = std::fs::read_to_string(path).map_err(|error| could_not_read(path, error))?;
    plist::parse(&text).map_err(|error| could_not_read(path, error))
}

/// A package splits the source into the font without glyphs, the order of the
/// glyphs and one file per glyph.
fn read_package(dir: &Path) -> Result<Plist, String> {
    let Plist::Dict(mut entries) = read_plist(&dir.join("fontinfo.plist"))? else {
        return Err(t("The file is not a Glyphs source.").to_string());
    };
    let order_file = dir.join("order.plist");
    let order = if order_file.is_file() {
        read_plist(&order_file)?
    } else {
        Plist::Array(Vec::new())
    };
    let order: HashMap<&str, usize> = order
        .items()
        .iter()
        .filter_map(Plist::text)
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect();
    let folder = dir.join("glyphs");
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&folder) {
        Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
        Err(_) => Vec::new(),
    };
    files.retain(|file| {
        file.extension()
            .is_some_and(|extension| extension == "glyph")
    });
    files.sort();
    let mut glyphs = files
        .iter()
        .map(|file| read_plist(file))
        .collect::<Result<Vec<_>, _>>()?;
    glyphs.sort_by_key(|glyph| {
        glyph
            .text_at("glyphname")
            .and_then(|name| order.get(name))
            .copied()
            .unwrap_or(usize::MAX)
    });
    entries.retain(|(key, _)| key != "glyphs");
    entries.push(("glyphs".to_string(), Plist::Array(glyphs)));
    Ok(Plist::Dict(entries))
}

/// Everything about one axis of the source.
struct Axis {
    name: String,
    /// The tag in Runes, which may differ from the one in the source.
    tag: String,
    /// Design coordinate and axis value of the masters, sorted. Empty when the
    /// coordinates are used as they are.
    mapping: Vec<(f64, f64)>,
}

impl Axis {
    fn value(&self, design: f64) -> f64 {
        let value = match self.mapping.as_slice() {
            [] => design,
            [(from, to)] => design - from + to,
            pairs => {
                let segment = pairs
                    .windows(2)
                    .find(|pair| design <= pair[1].0)
                    .unwrap_or(&pairs[pairs.len() - 2..]);
                let ((d0, u0), (d1, u1)) = (segment[0], segment[1]);
                u0 + (design - d0) * (u1 - u0) / (d1 - d0)
            }
        };
        // Keeps the conditions of layers short: `{600}`, not `{600.0000001}`.
        (value * 1000.0).round() / 1000.0 + 0.0
    }
}

/// What the glyphs need to know about the font.
struct Context {
    version3: bool,
    axes: Vec<Axis>,
    space: Option<DesignSpace>,
    master_ids: HashMap<String, usize>,
    master_names: Vec<String>,
}

/// Turns a parsed source into a font.
pub fn from_plist(root: &Plist, fallback: &str) -> Result<Font, String> {
    from_plist_reporting(root, fallback).map(|(font, _)| font)
}

/// Like [`from_plist`], and also returns what the import had to leave out.
pub fn from_plist_reporting(root: &Plist, fallback: &str) -> Result<(Font, Vec<String>), String> {
    let mut warnings = Vec::new();
    let font = read_font(root, fallback, &mut warnings)?;
    Ok((font, warnings))
}

fn read_font(root: &Plist, fallback: &str, warnings: &mut Vec<String>) -> Result<Font, String> {
    if !matches!(root, Plist::Dict(_)) {
        return Err(t("The file is not a Glyphs source.").to_string());
    }
    let version = root.number_at(".formatVersion").unwrap_or(2.0);
    if version > 3.0 {
        return Err(tr!("Glyphs format {} is not supported.", version));
    }
    let version3 = version >= 3.0;
    let masters = root.get("fontMaster").map_or(&[][..], Plist::items);
    if masters.is_empty() {
        return Err(t("The Glyphs source has no master.").to_string());
    }
    let family = root
        .text_at("familyName")
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let mut font = Font::new(family.unwrap_or(fallback));
    read_info(root, &mut font);
    font.masters.clear();
    font.master_order.clear();
    let axes = read_masters(root, masters, version3, &mut font);
    read_instances(root, version3, &axes, &mut font);
    font.normalize_variable_space();
    // Normalizing may have changed invalid tags of custom axes.
    let mut custom = font.axes.custom.iter();
    let axes = axes
        .into_iter()
        .map(|mut axis| {
            if !matches!(axis.tag.as_str(), "wght" | "wdth") {
                axis.tag = custom.next().map_or(axis.tag, |custom| custom.tag.clone());
            }
            axis
        })
        .collect();
    let context = Context {
        version3,
        axes,
        space: font.design_space().ok(),
        master_ids: masters
            .iter()
            .enumerate()
            .filter_map(|(index, master)| Some((master.text_at("id")?.to_string(), index)))
            .collect(),
        master_names: font
            .masters
            .iter()
            .map(|master| master.name.clone())
            .collect(),
    };

    let mut known = HashSet::new();
    for glyph in root.get("glyphs").map_or(&[][..], Plist::items) {
        let Some(name) = glyph
            .text_at("glyphname")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        if known.insert(name.to_string()) {
            let rune = read_glyph(glyph, name, &context, &mut font);
            font.runes.push(rune);
        }
    }
    if font.runes.is_empty() {
        return Err(t("The Glyphs source contains no glyphs.").to_string());
    }
    // Runes keeps one set of kerning for all masters. The first master's LTR
    // and RTL kerning is taken over; the other masters' values are lost.
    // Vertical kerning has no place in that one table and is not read.
    let kerning = root.get(if version3 { "kerningLTR" } else { "kerning" });
    let first = masters[0].text_at("id").unwrap_or_default();
    if let Some(pairs) = kerning.and_then(|kerning| kerning.get(first)) {
        read_kerning(pairs, &mut font, false);
    }
    // Glyphs 2 usually keeps right-to-left kerning in the same `kerning`
    // table, with the usual group prefixes. A separate `kerningRTL` table is
    // read the same way in both formats, like glyphsLib does.
    if let Some(pairs) = root
        .get("kerningRTL")
        .and_then(|kerning| kerning.get(first))
    {
        read_kerning(pairs, &mut font, true);
    }
    // Runes has a single horizontal kerning table. Vertical kerning has no
    // place in it, so say that it stays behind instead of dropping it quietly.
    if has_vertical_kerning(root) {
        warnings.push(t("Vertical kerning is not supported and was not imported.").to_string());
    }
    font.features = read_features(root, version3);
    font.repair();
    font.sync_sidebearings();
    Ok(font)
}

// ---------------------------------------------------------------------------
// Font and masters
// ---------------------------------------------------------------------------

/// The value of an enabled custom parameter.
fn parameter<'a>(holder: &'a Plist, name: &str) -> Option<&'a Plist> {
    holder
        .get("customParameters")?
        .items()
        .iter()
        .filter(|parameter| parameter.number_at("disabled") != Some(1.0))
        .find(|parameter| parameter.text_at("name") == Some(name))?
        .get("value")
}

/// A text of the font from the properties of Glyphs 3, the keys of the font or
/// its parameters. Localized properties prefer the default language.
fn info_text<'a>(root: &'a Plist, keys: &[&str]) -> Option<&'a str> {
    let property = |key: &str| {
        let entry = root
            .get("properties")?
            .items()
            .iter()
            .find(|entry| entry.text_at("key") == Some(key))?;
        if let Some(value) = entry.text_at("value") {
            return Some(value);
        }
        let values = entry.get("values")?.items();
        let language = |code: &str| {
            values
                .iter()
                .find(|value| value.text_at("language") == Some(code))
        };
        language("dflt")
            .or_else(|| language("ENG"))
            .or(values.first())?
            .text_at("value")
    };
    keys.iter()
        .copied()
        .find_map(|key| {
            property(key)
                .or_else(|| root.text_at(key))
                .or_else(|| parameter(root, key).and_then(Plist::text))
        })
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn read_info(root: &Plist, font: &mut Font) {
    let text = |keys: &[&str]| info_text(root, keys).unwrap_or_default().to_string();
    font.units_per_em = root
        .number_at("unitsPerEm")
        .unwrap_or(1000.0)
        .clamp(16.0, 16_384.0);
    font.version_major = root.number_at("versionMajor").unwrap_or(1.0).max(0.0) as u32;
    font.version_minor = root.number_at("versionMinor").unwrap_or(0.0).max(0.0) as u32;
    font.copyright = text(&["copyrights", "copyright"]);
    font.designer = text(&["designers", "designer"]);
    font.designer_url = text(&["designerURL"]);
    font.license = text(&["licenses", "license"]);
    font.note = text(&["note"]);
    // `2019-05-12 12:00:00 +0000`
    let date = root.text_at("date").unwrap_or_default().trim();
    let digits = |range: std::ops::Range<usize>| {
        date.get(range)
            .is_some_and(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    };
    if digits(0..4) && digits(5..7) && digits(8..10) && date.get(4..5) == Some("-") {
        font.creation_date = date[..10].to_string();
    }

    let mut add = |name: &str, value: String| {
        if !value.is_empty()
            && !font
                .custom_parameters
                .iter()
                .any(|known| known.name == name)
        {
            font.custom_parameters.push(CustomParameter {
                name: name.to_string(),
                value,
            });
        }
    };
    for (name, keys) in TEXTS {
        add(name, text(keys));
    }
    // Glyphs keeps vertical metrics with the masters, Runes with the font.
    let first = root
        .get("fontMaster")
        .and_then(|masters| masters.items().first());
    for holder in std::iter::once(root).chain(first) {
        for name in NUMBERS {
            let value = parameter(holder, name).and_then(Plist::number);
            add(
                name,
                value.map(|value| value.to_string()).unwrap_or_default(),
            );
        }
        if let Some(Plist::Array(bits)) = parameter(holder, "fsType") {
            let value = bits
                .iter()
                .filter_map(Plist::number)
                .filter(|bit| (0.0..16.0).contains(bit))
                .fold(0u16, |value, bit| value | (1 << bit as u16));
            if value != 0 {
                add("fsType", value.to_string());
            }
        }
        if let Some(Plist::Array(digits)) = parameter(holder, "panose") {
            let digits: Vec<String> = digits
                .iter()
                .filter_map(Plist::number)
                .map(|digit| digit.to_string())
                .collect();
            if digits.len() == 10 {
                add("panose", digits.join(" "));
            }
        }
    }
}

/// OpenType tags of the axes Glyphs knows by name.
fn tag_for(name: &str) -> String {
    match name {
        "Weight" => "wght".to_string(),
        "Width" => "wdth".to_string(),
        "Italic" => "ital".to_string(),
        "Slant" => "slnt".to_string(),
        "Optical Size" => "opsz".to_string(),
        _ => name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(4)
            .collect::<String>()
            .to_uppercase(),
    }
}

/// Glyphs 2 stores the axis coordinates of masters under fixed keys.
const MASTER_VALUES: [(&str, f64); 6] = [
    ("weightValue", 100.0),
    ("widthValue", 100.0),
    ("customValue", 0.0),
    ("customValue1", 0.0),
    ("customValue2", 0.0),
    ("customValue3", 0.0),
];
const INSTANCE_VALUES: [(&str, f64); 6] = [
    ("interpolationWeight", 100.0),
    ("interpolationWidth", 100.0),
    ("interpolationCustom", 0.0),
    ("interpolationCustom1", 0.0),
    ("interpolationCustom2", 0.0),
    ("interpolationCustom3", 0.0),
];

/// Design coordinates of a master or an instance, one per axis.
fn design_location(
    holder: &Plist,
    version3: bool,
    keys: &[(&str, f64); 6],
    count: usize,
) -> Vec<f64> {
    let values = holder.get("axesValues").map_or(&[][..], Plist::items);
    (0..count)
        .map(|index| {
            if version3 {
                values.get(index).and_then(Plist::number).unwrap_or(0.0)
            } else {
                keys.get(index).map_or(0.0, |(key, default)| {
                    holder.number_at(key).unwrap_or(*default)
                })
            }
        })
        .collect()
}

/// The axis value an "Axis Location" parameter gives for an axis.
fn axis_location(holder: &Plist, axis: &str) -> Option<f64> {
    parameter(holder, "Axis Location")?
        .items()
        .iter()
        .find(|location| location.text_at("Axis") == Some(axis))?
        .number_at("Location")
}

fn read_axes(root: &Plist, masters: &[Plist], version3: bool) -> Vec<(String, String)> {
    let named = |items: &[Plist], name: &str, tag: &str| -> Vec<(String, String)> {
        items
            .iter()
            .filter_map(|axis| {
                let name = axis.text_at(name)?.trim().to_string();
                let tag = axis
                    .text_at(tag)
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty());
                Some((tag.map_or_else(|| tag_for(&name), str::to_string), name))
            })
            .collect()
    };
    if version3 {
        return named(
            root.get("axes").map_or(&[][..], Plist::items),
            "name",
            "tag",
        );
    }
    if let Some(axes) = parameter(root, "Axes") {
        return named(axes.items(), "Name", "Tag");
    }
    let mut axes = vec![
        ("wght".to_string(), "Weight".to_string()),
        ("wdth".to_string(), "Width".to_string()),
    ];
    if masters.iter().any(|master| {
        master
            .number_at("customValue")
            .is_some_and(|value| value != 0.0)
    }) {
        axes.push(("XXXX".to_string(), "Custom".to_string()));
    }
    axes
}

/// The name of a master. Glyphs 2 builds it from its weight, width and custom
/// names unless a parameter overrides it.
fn master_name(master: &Plist) -> String {
    if let Some(name) = master
        .text_at("name")
        .or_else(|| parameter(master, "Master Name").and_then(Plist::text))
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    let mut parts: Vec<&str> = ["weight", "width", "custom"]
        .iter()
        .filter_map(|key| master.text_at(key).map(str::trim))
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() > 1 {
        parts.retain(|part| *part != "Regular");
    }
    match parts.join(" ") {
        name if name.is_empty() => "Regular".to_string(),
        name => name,
    }
}

/// A vertical metric of a master. Glyphs 3 lists the metrics once for the font
/// and stores the values of each master in the same order.
fn metric(
    root: &Plist,
    master: &Plist,
    version3: bool,
    kind: &str,
    key: &str,
    default: f64,
) -> f64 {
    if version3 {
        // A metric limited by a filter, such as an x-height for letters only,
        // stands in when the font has no general one of that kind.
        let metrics = root.get("metrics").map_or(&[][..], Plist::items);
        let of_kind = |filtered: bool| {
            metrics.iter().position(|metric| {
                metric.text_at("type") == Some(kind) && metric.get("filter").is_some() == filtered
            })
        };
        let index = of_kind(false).or_else(|| of_kind(true));
        let values = master.get("metricValues").map_or(&[][..], Plist::items);
        if let Some(value) = index.and_then(|index| values.get(index)) {
            return value.number_at("pos").unwrap_or(0.0);
        }
    }
    master.number_at(key).unwrap_or(default)
}

/// Adds the masters and returns the axes.
fn read_masters(root: &Plist, masters: &[Plist], version3: bool, font: &mut Font) -> Vec<Axis> {
    let mut axes: Vec<Axis> = read_axes(root, masters, version3)
        .into_iter()
        .map(|(tag, name)| Axis {
            name,
            tag,
            mapping: Vec::new(),
        })
        .collect();
    let locations: Vec<Vec<f64>> = masters
        .iter()
        .map(|master| design_location(master, version3, &MASTER_VALUES, axes.len()))
        .collect();
    for (index, axis) in axes.iter_mut().enumerate() {
        let pairs: Option<Vec<(f64, f64)>> = masters
            .iter()
            .zip(&locations)
            .map(|(master, location)| Some((location[index], axis_location(master, &axis.name)?)))
            .collect();
        if let Some(mut pairs) = pairs {
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            pairs.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9);
            axis.mapping = pairs;
        }
    }
    // The origin of a variable font is its default master.
    let origin = parameter(root, "Variable Font Origin")
        .and_then(Plist::text)
        .and_then(|origin| {
            masters.iter().position(|master| {
                master.text_at("id") == Some(origin) || master_name(master) == origin
            })
        })
        .unwrap_or(0);

    for (master, location) in masters.iter().zip(&locations) {
        let mut entry = Master::regular(font.take_id());
        entry.name = font.unique_master_name(&master_name(master));
        let value = |kind, key, default| metric(root, master, version3, kind, key, default);
        entry.ascender = value("ascender", "ascender", 800.0);
        entry.cap_height = value("cap height", "capHeight", 700.0);
        entry.x_height = value("x-height", "xHeight", 500.0);
        entry.descender = value("descender", "descender", -200.0);
        entry.italic_angle = value("italic angle", "italicAngle", 0.0);
        for (axis, design) in axes.iter().zip(location) {
            let value = axis.value(*design);
            match axis.tag.as_str() {
                "wght" => entry.weight = value,
                "wdth" => entry.width = value,
                _ => entry.custom_axis_values.push(value),
            }
        }
        font.master_order.push(entry.id);
        font.masters.push(entry);
    }
    if !axes.is_empty() {
        font.axes.weight = axes.iter().any(|axis| axis.tag == "wght");
        font.axes.width = axes.iter().any(|axis| axis.tag == "wdth");
    }
    let custom = axes
        .iter()
        .filter(|axis| !matches!(axis.tag.as_str(), "wght" | "wdth"));
    font.axes.custom = custom
        .enumerate()
        .map(|(index, axis)| {
            let values = font
                .masters
                .iter()
                .map(|master| master.custom_axis_values[index]);
            let (min, max) = values
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                    (low.min(value), high.max(value))
                });
            CustomAxis {
                tag: axis.tag.clone(),
                name: axis.name.clone(),
                min,
                default: font.masters[origin].custom_axis_values[index],
                max,
            }
        })
        .collect();
    axes
}

fn read_instances(root: &Plist, version3: bool, axes: &[Axis], font: &mut Font) {
    for source in root.get("instances").map_or(&[][..], Plist::items) {
        if source.text_at("type") == Some("variable") {
            continue;
        }
        let location = design_location(source, version3, &INSTANCE_VALUES, axes.len());
        let index = font.add_instance();
        let instance = &mut font.instances[index];
        if let Some(name) = source
            .text_at("name")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            instance.name = name.to_string();
        }
        instance.active = source.number_at("exports") != Some(0.0);
        instance.is_bold = source.number_at("isBold") == Some(1.0);
        instance.is_italic = source.number_at("isItalic") == Some(1.0);
        instance.link_style = source
            .text_at("linkStyle")
            .unwrap_or_default()
            .trim()
            .to_string();
        instance.axes.clear();
        for (axis, design) in axes.iter().zip(location) {
            let value = axis_location(source, &axis.name).unwrap_or_else(|| axis.value(design));
            match axis.tag.as_str() {
                "wght" => instance.weight = value,
                "wdth" => instance.width = value,
                _ => instance.axes.push(value),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Glyphs and layers
// ---------------------------------------------------------------------------

fn read_glyph(glyph: &Plist, name: &str, context: &Context, font: &mut Font) -> Rune {
    let text = |key: &str| {
        glyph
            .text_at(key)
            .map(str::trim)
            .filter(|text| !text.is_empty())
    };
    let mut codes = Vec::new();
    let mut add_code = |text: &str| {
        let code = if context.version3 {
            text.trim().parse().ok()
        } else {
            u32::from_str_radix(text.trim(), 16).ok()
        };
        if let Some(code) = code.filter(|code| char::from_u32(*code).is_some()) {
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
    };
    match glyph.get("unicode") {
        Some(Plist::Array(items)) => items.iter().filter_map(Plist::text).for_each(&mut add_code),
        Some(Plist::String(text)) => text.split(',').for_each(&mut add_code),
        _ => {}
    }
    let mut rune = Rune::new(font.take_id(), name, codes.first().copied());
    rune.extra_unicodes = codes.into_iter().skip(1).collect();
    crate::glyphsets::assign_unicode_info(&mut rune);
    // Categories that Runes does not have, such as Icon, keep the guess.
    let category = text("category").and_then(|category| {
        Category::ALL
            .into_iter()
            .find(|known| known.key().eq_ignore_ascii_case(category))
    });
    if let Some(category) = category {
        rune.set_category(category);
        if let Some(sub_category) = text("subCategory") {
            rune.sub_category = sub_category.to_string();
        }
    }
    if let Some(script) = text("script") {
        let mut chars = script.chars();
        rune.script = chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
    }
    rune.export = glyph.number_at("export") != Some(0.0);
    // Glyphs keeps other names of a glyph in `altNames`.
    if let Some(names) = glyph.get("altNames") {
        let names: Vec<String> = match names {
            Plist::Array(items) => items
                .iter()
                .filter_map(Plist::text)
                .map(str::to_string)
                .collect(),
            Plist::String(text) => text
                .split(',')
                .map(|name| name.trim().to_string())
                .collect(),
            _ => Vec::new(),
        };
        rune.alt_names = names
            .into_iter()
            .filter(|alt| !alt.is_empty() && alt != name)
            .collect();
    }
    rune.production_name = text("production").unwrap_or_default().to_string();
    rune.note = text("note").unwrap_or_default().to_string();
    rune.tags = glyph
        .get("tags")
        .map_or(&[][..], Plist::items)
        .iter()
        .filter_map(Plist::text)
        .map(str::to_string)
        .collect();
    // The twelve label colours of Glyphs, as close as Runes gets.
    rune.color = match glyph.number_at("color").map(|index| index as i64) {
        Some(0) => RuneColor::Red,
        Some(1 | 2) => RuneColor::Orange,
        Some(3) => RuneColor::Yellow,
        Some(4 | 5) => RuneColor::Green,
        Some(6 | 7) => RuneColor::Blue,
        Some(8) => RuneColor::Purple,
        Some(9) => RuneColor::Pink,
        Some(10 | 11) => RuneColor::Gray,
        _ => RuneColor::None,
    };
    // A group on the right side of a glyph is used where the glyph stands on
    // the left of a pair, and that is what Runes calls the left group. RTL
    // scripts keep that group on the other side in Glyphs.
    let (left, right) = if !context.version3 {
        ("rightKerningGroup", "leftKerningGroup")
    } else if groups_face_left_to_right(&rune) {
        ("kernRight", "kernLeft")
    } else {
        ("kernLeft", "kernRight")
    };
    rune.left_group = text(left).unwrap_or_default().to_string();
    rune.right_group = text(right).unwrap_or_default().to_string();
    let keys = if context.version3 {
        ["metricLeft", "metricRight", "metricWidth"]
    } else {
        ["leftMetricsKey", "rightMetricsKey", "widthMetricsKey"]
    };
    for (key, target) in
        keys.into_iter()
            .zip([&mut rune.lsb_key, &mut rune.rsb_key, &mut rune.width_key])
    {
        *target = metric_key(text(key).unwrap_or_default()).unwrap_or_default();
    }

    for source in glyph.get("layers").map_or(&[][..], Plist::items) {
        if let Some(layer) = read_layer(source, &rune, context, font) {
            rune.layers.push(layer);
        }
    }
    rune
}

/// Glyphs also accepts keys without `=` and keys that Runes cannot follow,
/// such as `=|H` for the opposite side or a plain number.
fn metric_key(text: &str) -> Option<String> {
    let key = if text.starts_with('=') {
        text.to_string()
    } else {
        format!("={text}")
    };
    let parsed = MetricKey::parse(&key).ok()?;
    let target = parsed.target.chars().next()?;
    (target != '|' && !target.is_ascii_digit()).then_some(key)
}

fn read_layer(source: &Plist, rune: &Rune, context: &Context, font: &mut Font) -> Option<Layer> {
    let master_of = |key: &str| {
        source
            .text_at(key)
            .and_then(|id| context.master_ids.get(id))
            .copied()
    };
    if let Some(master) = master_of("layerId") {
        if rune.master_layer(master).is_some() {
            return None;
        }
        let mut layer =
            Layer::new_master(font.take_id(), &context.master_names[master], master, 0.0);
        fill_layer(source, context.version3, &mut layer);
        return Some(layer);
    }
    // Layers without a master cannot be placed anywhere.
    let master = master_of("associatedMasterId")?;
    let name = source.text_at("name").unwrap_or_default().trim();
    let mut layer = Layer::new_master(font.take_id(), name, master, 0.0);
    fill_layer(source, context.version3, &mut layer);
    layer.kind = LayerKind::Backup;
    let attributes = source.get("attr");
    let coordinates = match attributes.and_then(|attributes| attributes.get("coordinates")) {
        Some(coordinates) => Some(
            coordinates
                .items()
                .iter()
                .filter_map(Plist::number)
                .collect(),
        ),
        None => brace(name),
    };
    let rules = match attributes.and_then(|attributes| attributes.get("axisRules")) {
        Some(rules) => Some(
            rules
                .items()
                .iter()
                .map(|rule| (rule.number_at("min"), rule.number_at("max")))
                .collect(),
        ),
        None => bracket(name),
    };
    if let Some(condition) =
        coordinates.and_then(|coordinates| context.position(&coordinates, master))
    {
        layer.kind = LayerKind::Intermediate;
        layer.name = condition.clone();
        layer.condition = condition;
        layer.associated_master = Some(master);
    } else if let Some(condition) = rules.and_then(|rules| context.range(&rules)) {
        layer.kind = LayerKind::Alternate;
        layer.name = format!("{} {condition}", context.master_names[master]);
        layer.condition = condition;
        layer.associated_master = Some(master);
    } else if layer.name.is_empty() {
        layer.name = "Backup".to_string();
    }
    Some(layer)
}

/// Coordinates of a brace layer in its name, as Glyphs 2 writes them: `{600}`
/// or `{600, 100}`.
fn brace(name: &str) -> Option<Vec<f64>> {
    let start = name.find('{')?;
    let end = start + name[start..].find('}')?;
    name[start + 1..end]
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect()
}

/// Range of a bracket layer in its name, as Glyphs 2 writes it: `[600]` from
/// 600 on and `]600]` below 600, both on the first axis.
fn bracket(name: &str) -> Option<Vec<(Option<f64>, Option<f64>)>> {
    let start = name.find(['[', ']'])?;
    let end = start + 1 + name[start + 1..].find(']')?;
    let value: f64 = name[start + 1..end].trim().parse().ok()?;
    Some(vec![if name[start..].starts_with('[') {
        (Some(value), None)
    } else {
        (None, Some(value))
    }])
}

impl Context {
    /// The condition of an intermediate layer in the axis order of Runes.
    /// Coordinates the source leaves out are those of the master.
    fn position(&self, coordinates: &[f64], master: usize) -> Option<String> {
        let space = self.space.as_ref()?;
        let values: Vec<String> = space
            .axes
            .iter()
            .enumerate()
            .map(|(slot, wanted)| {
                let index = self
                    .axes
                    .iter()
                    .position(|axis| axis.tag == wanted.tag_text());
                let value = index
                    .and_then(|index| Some(self.axes[index].value(*coordinates.get(index)?)))
                    .unwrap_or(space.masters[master][slot]);
                format!("{value}")
            })
            .collect();
        let condition = format!("{{{}}}", values.join(", "));
        parse_position(&condition, space).map(|_| condition)
    }

    /// The condition of an alternate layer. Axes on which the masters do not
    /// differ cannot hold a condition in Runes and are left out.
    fn range(&self, rules: &[(Option<f64>, Option<f64>)]) -> Option<String> {
        let space = self.space.as_ref()?;
        let parts: Vec<String> = rules
            .iter()
            .zip(&self.axes)
            .filter(|(_, axis)| space.axes.iter().any(|known| known.tag_text() == axis.tag))
            .filter_map(|((min, max), axis)| {
                let tag = &axis.tag;
                match (
                    min.map(|min| axis.value(min)),
                    max.map(|max| axis.value(max)),
                ) {
                    (Some(min), Some(max)) => Some(format!("{min}<={tag}<{max}")),
                    (Some(min), None) => Some(format!("{tag}>={min}")),
                    (None, Some(max)) => Some(format!("{tag}<{max}")),
                    (None, None) => None,
                }
            })
            .collect();
        let condition = format!("[{}]", parts.join(", "));
        (!parts.is_empty() && parse_range(&condition, space).is_some()).then_some(condition)
    }
}

fn fill_layer(source: &Plist, version3: bool, layer: &mut Layer) {
    // Glyphs leaves the width out when it is the default.
    layer.width = source.number_at("width").unwrap_or(600.0).max(0.0);
    for anchor in source.get("anchors").map_or(&[][..], Plist::items) {
        let Some(name) = anchor
            .text_at("name")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let pos = if version3 {
            anchor.get("pos").and_then(pair)
        } else {
            anchor
                .text_at("position")
                .and_then(braced_numbers)
                .and_then(|numbers| match numbers[..] {
                    [x, y] => Some(P::new(x, y)),
                    _ => None,
                })
        };
        if !layer.anchors.iter().any(|known| known.name == name) {
            layer.anchors.push(Anchor {
                name: name.to_string(),
                pos: pos.unwrap_or(P::ZERO),
            });
        }
    }
    let shapes: Vec<&Plist> = if version3 {
        source
            .get("shapes")
            .map_or(&[][..], Plist::items)
            .iter()
            .collect()
    } else {
        let paths = source.get("paths").map_or(&[][..], Plist::items);
        let components = source.get("components").map_or(&[][..], Plist::items);
        paths.iter().chain(components).collect()
    };
    for shape in shapes {
        if shape.get("nodes").is_some() {
            for path in read_path(shape, version3) {
                layer.shapes.push(Shape::Path { path });
            }
        } else if let Some(component) = read_component(shape) {
            layer.shapes.push(Shape::Component { component });
        }
    }
}

/// `(1, 2)` as a point.
fn pair(value: &Plist) -> Option<P> {
    match value.items() {
        [x, y, ..] => Some(P::new(x.number()?, y.number()?)),
        _ => None,
    }
}

/// `{1, 0, 0, 1, 10, 20}` as numbers.
fn braced_numbers(text: &str) -> Option<Vec<f64>> {
    let body = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    body.split(',')
        .map(|part| {
            part.trim()
                .parse()
                .ok()
                .filter(|value: &f64| value.is_finite())
        })
        .collect()
}

/// The segment a Glyphs node names, before it becomes a node. `Move` is not a
/// segment but the start of a further subpath.
#[derive(Clone, Copy, Debug, PartialEq)]
enum GlyphsKind {
    Move,
    Line,
    Curve,
    Quadratic,
    Control,
}

impl GlyphsKind {
    fn point_kind(self) -> PointKind {
        match self {
            GlyphsKind::Move | GlyphsKind::Line => PointKind::Line,
            GlyphsKind::Curve => PointKind::Curve,
            GlyphsKind::Quadratic => PointKind::Quadratic,
            GlyphsKind::Control => PointKind::Control,
        }
    }
}

/// A Glyphs node with every flag its type string carries.
#[derive(Clone, Copy, Debug)]
struct GlyphsPoint {
    pos: P,
    kind: GlyphsKind,
    smooth: bool,
    locked: bool,
    orientation: NodeOrientation,
}

impl GlyphsPoint {
    fn stored(&self) -> StoredPoint {
        StoredPoint {
            pos: self.pos,
            // A move node is the first point of an open contour.
            kind: self.kind.point_kind(),
            smooth: self.smooth,
            locked: self.locked,
            orientation: self.orientation,
        }
    }
}

/// Reads one Glyphs path. A path can hold move nodes that start further
/// subpaths; each becomes a contour of its own, because a Runes path is one
/// contour. What Glyphs calls a move is the first node of an open contour.
fn read_path(shape: &Plist, version3: bool) -> Vec<RPath> {
    // Glyphs always writes the flag; without it a path counts as closed.
    let closed = shape.number_at("closed").is_none_or(|value| value != 0.0);
    let Some(nodes) = shape.get("nodes") else {
        return Vec::new();
    };
    let points: Vec<GlyphsPoint> = nodes
        .items()
        .iter()
        .filter_map(|node| if version3 { node_3(node) } else { node_2(node) })
        .collect();
    let mut pieces: Vec<Vec<GlyphsPoint>> = vec![Vec::new()];
    for point in points {
        if point.kind == GlyphsKind::Move && pieces.last().is_some_and(|piece| !piece.is_empty()) {
            pieces.push(Vec::new());
        }
        if let Some(piece) = pieces.last_mut() {
            piece.push(point);
        }
    }
    let split = pieces.len() > 1;
    pieces
        .into_iter()
        .filter(|piece| !piece.is_empty())
        .filter_map(|piece| {
            let mut stored: Vec<StoredPoint> = piece.iter().map(GlyphsPoint::stored).collect();
            // A path with move nodes is a group of open subpaths.
            let piece_closed = closed && !split;
            // A closed contour starts with its last node; control points at the
            // front belong to the segment that leaves it.
            if piece_closed {
                stored.rotate_right(1);
            }
            read_points(stored, piece_closed)
        })
        .collect()
}

/// `"354 0 LINE SMOOTH"`, possibly followed by user data.
fn node_2(node: &Plist) -> Option<GlyphsPoint> {
    let mut words = node.text()?.split_whitespace();
    let x: f64 = words.next()?.parse().ok()?;
    let y: f64 = words.next()?.parse().ok()?;
    let kind = match words.next()? {
        "MOVE" => GlyphsKind::Move,
        "LINE" => GlyphsKind::Line,
        "CURVE" => GlyphsKind::Curve,
        "QCURVE" => GlyphsKind::Quadratic,
        "OFFCURVE" => GlyphsKind::Control,
        _ => return None,
    };
    let smooth = words.next() == Some("SMOOTH");
    (x.is_finite() && y.is_finite()).then_some(GlyphsPoint {
        pos: P::new(x, y),
        kind,
        smooth,
        locked: false,
        orientation: NodeOrientation::Left,
    })
}

/// `(354,0,l)`. The type string carries the flags: `s` smooth, `R` right and
/// `C` centre orientation, `X` locked. Glyphs 4's extra curve types (`u`, `h`,
/// `r`) have no segment of their own in Runes and are kept as curves instead of
/// being dropped. The characters are read one by one instead of assuming a
/// fixed position, so a flag before the type cannot lose the node.
fn node_3(node: &Plist) -> Option<GlyphsPoint> {
    let [x, y, field, ..] = node.items() else {
        return None;
    };
    let mut point = GlyphsPoint {
        pos: P::new(x.number()?, y.number()?),
        kind: GlyphsKind::Line,
        smooth: false,
        locked: false,
        orientation: NodeOrientation::Left,
    };
    let mut kind: Option<GlyphsKind> = None;
    for flag in field.text()?.chars() {
        match flag {
            'm' => kind = kind.or(Some(GlyphsKind::Move)),
            'l' => kind = kind.or(Some(GlyphsKind::Line)),
            'c' => kind = kind.or(Some(GlyphsKind::Curve)),
            'q' => kind = kind.or(Some(GlyphsKind::Quadratic)),
            'o' => kind = kind.or(Some(GlyphsKind::Control)),
            'u' | 'h' | 'r' => kind = kind.or(Some(GlyphsKind::Curve)),
            's' => point.smooth = true,
            'R' => point.orientation = NodeOrientation::Right,
            'C' => point.orientation = NodeOrientation::Center,
            'X' => point.locked = true,
            // A tangent connection changes nothing Runes stores.
            _ => {}
        }
    }
    point.kind = kind?;
    Some(point)
}

/// Glyphs 2 writes the matrix; Glyphs 3 writes position, angle, scale and
/// slant, and the matrix only for transformations those cannot express.
fn read_component(shape: &Plist) -> Option<Component> {
    let base = shape
        .text_at("ref")
        .or_else(|| shape.text_at("name"))
        .map(str::trim)
        .filter(|base| !base.is_empty())?;
    let mut component = Component::new(base);
    let matrix = match shape.get("transform") {
        Some(Plist::String(text)) => braced_numbers(text),
        Some(value) => value.items().iter().map(Plist::number).collect(),
        None => None,
    };
    component.transform = match matrix.as_deref() {
        Some(&[a, b, c, d, tx, ty]) => Affine { a, b, c, d, tx, ty },
        _ => {
            let both = |key: &str, default: f64| {
                match shape.get(key) {
                    Some(value @ Plist::Array(_)) => pair(value).map(|point| (point.x, point.y)),
                    Some(value) => value.number().map(|value| (value, value)),
                    None => None,
                }
                .unwrap_or((default, default))
            };
            let (x, y) = both("pos", 0.0);
            let (sx, sy) = both("scale", 1.0);
            let (slant_x, slant_y) = both("slant", 0.0);
            let angle = shape.number_at("angle").unwrap_or(0.0).to_radians();
            let (sin, cos) = angle.sin_cos();
            let rotation = Affine {
                a: cos,
                b: sin,
                c: -sin,
                d: cos,
                tx: 0.0,
                ty: 0.0,
            };
            let slant = Affine {
                a: 1.0,
                b: slant_y.to_radians().tan(),
                c: slant_x.to_radians().tan(),
                d: 1.0,
                tx: 0.0,
                ty: 0.0,
            };
            // Points are scaled first, then rotated, then slanted, then
            // moved; glyphsLib's `composeGlyphs3Transform` builds the same
            // translate · skew · rotate · scale order.
            let matrix = Affine::translate(x, y)
                .mul(slant)
                .mul(rotation)
                .mul(Affine::scale(sx, sy));
            // Rotations by right angles should not leave 6e-17 behind.
            let clean = |value: f64| (value * 1e9).round() / 1e9 + 0.0;
            Affine {
                a: clean(matrix.a),
                b: clean(matrix.b),
                c: clean(matrix.c),
                d: clean(matrix.d),
                tx: clean(matrix.tx),
                ty: clean(matrix.ty),
            }
        }
    };
    Some(component)
}

// ---------------------------------------------------------------------------
// Kerning and features
// ---------------------------------------------------------------------------

/// Right-to-left kerning keeps the logical pair order, but `@MMK_R_` marks
/// the group on the left of a pair and `@MMK_L_` the group on its right.
/// Glyphs writes the two tables side by side, see glyphsLib's
/// `builder/kerning.py`.
fn read_kerning(pairs: &Plist, font: &mut Font, rtl: bool) {
    let (left_prefix, right_prefix) = if rtl {
        (RIGHT_GROUP, LEFT_GROUP)
    } else {
        (LEFT_GROUP, RIGHT_GROUP)
    };
    // One table cannot hold an LTR and an RTL value for the same names. The
    // LTR table was read first, so an RTL pair never replaces existing LTR
    // kerning. The keys are collected once; scanning the whole table for every
    // pair would be quadratic on fonts with tens of thousands of pairs.
    let key = |pair: &KerningPair| {
        (
            pair.left.clone(),
            pair.right.clone(),
            pair.left_is_group,
            pair.right_is_group,
        )
    };
    let mut seen: HashSet<(String, String, bool, bool)> = font.kerning.iter().map(key).collect();
    for (first, seconds) in pairs.entries() {
        let left = first
            .strip_prefix(left_prefix)
            .filter(|name| !name.is_empty());
        for (second, value) in seconds.entries() {
            let Some(value) = value.number() else {
                continue;
            };
            let right = second
                .strip_prefix(right_prefix)
                .filter(|name| !name.is_empty());
            let pair = KerningPair {
                left: left.unwrap_or(first).to_string(),
                right: right.unwrap_or(second).to_string(),
                value,
                left_is_group: left.is_some(),
                right_is_group: right.is_some(),
            };
            if seen.insert(key(&pair)) {
                font.kerning.push(pair);
            }
        }
    }
}

/// Whether the source carries vertical kerning that Runes would lose: a
/// `kerningVertical` table with at least one value, in any master. The table is
/// nested master -> left name -> right name -> value.
fn has_vertical_kerning(root: &Plist) -> bool {
    let Some(vertical) = root.get("kerningVertical") else {
        return false;
    };
    vertical.entries().iter().any(|(_, master)| {
        master
            .entries()
            .iter()
            .any(|(_, pairs)| !pairs.entries().is_empty())
    })
}

/// Glyphs stores the group of the pair's left side in `kernRight`, which is
/// the usual case. For Arabic and Hebrew glyphs it stores it in `kernLeft`
/// instead, except for numbers; see glyphsLib's `builder/groups.py`.
fn groups_face_left_to_right(rune: &Rune) -> bool {
    if rune.category == Category::Number {
        return true;
    }
    // Arabic-Indic and extended Arabic-Indic digits are numbers, even when
    // their names carry the script tag. Numbers keep the LTR mapping.
    if matches!(rune.unicode, Some(0x0660..=0x0669 | 0x06F0..=0x06F9)) {
        return true;
    }
    if rune.script.eq_ignore_ascii_case("arabic") || rune.script.eq_ignore_ascii_case("hebrew") {
        return false;
    }
    // Forms such as `hah-ar.init` have no Unicode value; their writing system
    // is the tag before the first suffix.
    let base = rune.name.split('.').next().unwrap_or_default();
    if let Some(tag) = base.rsplit('-').next() {
        if tag.eq_ignore_ascii_case("ar") || tag.eq_ignore_ascii_case("hb") {
            return false;
        }
    }
    let Some(cp) = rune.unicode else {
        return true;
    };
    !matches!(
        cp,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB1D..=0xFB4F
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

/// Code that is switched off in Glyphs stays visible but has no effect.
fn code_of(entry: &Plist) -> String {
    let code = entry.text_at("code").unwrap_or_default().trim();
    if entry.number_at("disabled") == Some(1.0) {
        code.lines()
            .map(|line| format!("# {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        code.to_string()
    }
}

/// Features with their code. Classes and prefixes go in front of the first
/// feature, the way Glyphs writes them into a feature file. Features that
/// Glyphs generates are left out, because Runes generates its own.
fn read_features(root: &Plist, version3: bool) -> Vec<FontFeature> {
    let list = |key: &str| root.get(key).map_or(&[][..], Plist::items);
    let mut features: Vec<FontFeature> = list("features")
        .iter()
        .filter(|feature| feature.number_at("automatic") != Some(1.0))
        .filter_map(|feature| {
            let tag = feature
                .text_at(if version3 { "tag" } else { "name" })
                .or_else(|| feature.text_at("name"))?
                .trim();
            (!tag.is_empty()).then(|| FontFeature {
                tag: tag.to_string(),
                code: code_of(feature),
            })
        })
        .collect();
    let (systems, prefixes): (Vec<&Plist>, Vec<&Plist>) =
        list("featurePrefixes").iter().partition(|prefix| {
            prefix
                .text_at("code")
                .is_some_and(|code| code.contains("languagesystem"))
        });
    let classes = list("classes").iter().filter_map(|class| {
        let name = class.text_at("name")?.trim();
        let code = class.text_at("code").unwrap_or_default();
        let line = format!(
            "@{name} = [{}];",
            code.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        Some(if class.number_at("disabled") == Some(1.0) {
            format!("# {line}")
        } else {
            line
        })
    });
    let head: Vec<String> = systems
        .iter()
        .map(|prefix| code_of(prefix))
        .chain(classes)
        .chain(prefixes.iter().map(|prefix| code_of(prefix)))
        .filter(|code| !code.trim().is_empty())
        .collect();
    // Without any feature the definitions would have no effect.
    if let Some(first) = features.first_mut().filter(|_| !head.is_empty()) {
        let body: Vec<String> = first
            .code
            .lines()
            .map(|line| format!("    {line}"))
            .collect();
        first.code = format!(
            "{}\n\nfeature {tag} {{\n{}\n}} {tag};",
            head.join("\n\n"),
            body.join("\n"),
            tag = first.tag
        );
    }
    features
}

#[cfg(test)]
mod tests;
