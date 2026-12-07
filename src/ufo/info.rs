//! `fontinfo.plist`: names, metrics and everything that Runes keeps as custom
//! parameters.

use crate::model::{AlignmentZone, CustomParameter, Font, Master};
use crate::opentype::Style;

use super::plist::Plist;

/// Custom parameters with a number and their name in a UFO.
const NUMBERS: [(&str, &str); 14] = [
    ("typoAscender", "openTypeOS2TypoAscender"),
    ("typoDescender", "openTypeOS2TypoDescender"),
    ("typoLineGap", "openTypeOS2TypoLineGap"),
    ("hheaAscender", "openTypeHheaAscender"),
    ("hheaDescender", "openTypeHheaDescender"),
    ("hheaLineGap", "openTypeHheaLineGap"),
    ("winAscent", "openTypeOS2WinAscent"),
    ("winDescent", "openTypeOS2WinDescent"),
    ("underlinePosition", "postscriptUnderlinePosition"),
    ("underlineThickness", "postscriptUnderlineThickness"),
    ("strikeoutPosition", "openTypeOS2StrikeoutPosition"),
    ("strikeoutSize", "openTypeOS2StrikeoutSize"),
    ("weightClass", "openTypeOS2WeightClass"),
    ("widthClass", "openTypeOS2WidthClass"),
];

const TEXTS: [(&str, &str); 8] = [
    ("vendorID", "openTypeOS2VendorID"),
    ("trademark", "trademark"),
    ("manufacturer", "openTypeNameManufacturer"),
    ("vendorURL", "openTypeNameManufacturerURL"),
    ("licenseURL", "openTypeNameLicenseURL"),
    ("description", "openTypeNameDescription"),
    ("sampleText", "openTypeNameSampleText"),
    ("postscriptFontName", "postscriptFontName"),
];

/// Widths of the nine classes in percent.
const WIDTHS: [f64; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];

fn parameter<'a>(font: &'a Font, name: &str) -> Option<&'a str> {
    font.custom_parameters
        .iter()
        .filter(|parameter| parameter.name.trim().eq_ignore_ascii_case(name))
        .map(|parameter| parameter.value.trim())
        .find(|value| !value.is_empty())
}

pub fn write(font: &Font, master: &Master, style: &Style) -> Plist {
    let mut entries: Vec<(String, Plist)> = Vec::new();
    let mut text = |key: &str, value: &str| {
        if !value.trim().is_empty() {
            entries.push((key.to_string(), Plist::from(value.trim())));
        }
    };
    text("familyName", &style.family);
    text("styleName", &style.name);
    let (family, link) = style.four_style_names();
    text("styleMapFamilyName", &family);
    text("styleMapStyleName", &link.to_lowercase());
    text("copyright", &font.copyright);
    text("openTypeNameDesigner", &font.designer);
    text("openTypeNameDesignerURL", &font.designer_url);
    text("openTypeNameLicense", &font.license);
    text("note", &font.note);
    for (name, key) in TEXTS {
        text(key, parameter(font, name).unwrap_or_default());
    }
    let date = font.creation_date.trim();
    if date.len() >= 10 && date.is_ascii() {
        text(
            "openTypeHeadCreated",
            &format!("{} 00:00:00", date[..10].replace('-', "/")),
        );
    }

    let mut number = |key: &str, value: f64| entries.push((key.to_string(), Plist::from(value)));
    number("unitsPerEm", font.units_per_em);
    number("ascender", master.ascender);
    number("descender", master.descender);
    number("xHeight", master.x_height);
    number("capHeight", master.cap_height);
    number("italicAngle", master.italic_angle);
    number("versionMajor", f64::from(font.version_major));
    number("versionMinor", f64::from(font.version_minor));
    for (name, key) in NUMBERS {
        let value = parameter(font, name).and_then(|value| value.parse().ok());
        match (value, name) {
            (Some(value), _) => number(key, value),
            (None, "weightClass") => number(key, master.weight.round().clamp(1.0, 1000.0)),
            (None, "widthClass") => number(key, width_class(master.width)),
            _ => {}
        }
    }
    // Permissions are stored as a list of set bits.
    if let Some(bits) = parameter(font, "fsType").and_then(|value| value.parse::<u16>().ok()) {
        let bits = (0..16)
            .filter(|bit| bits & (1 << bit) != 0)
            .map(|bit| Plist::from(f64::from(bit)));
        entries.push(("openTypeOS2Type".to_string(), Plist::Array(bits.collect())));
    }
    if let Some(panose) = parameter(font, "panose") {
        let digits: Vec<Plist> = panose
            .split(|ch: char| !ch.is_ascii_digit())
            .filter_map(|digit| digit.parse().ok())
            .map(Plist::Number)
            .collect();
        if digits.len() == 10 {
            entries.push(("openTypeOS2Panose".to_string(), Plist::Array(digits)));
        }
    }
    // Zones set by hand; automatic ones follow from the metrics anyway.
    if !master.alignment_zones.is_empty() {
        let (blues, others) = crate::opentype::blue_values(&master.alignment_zones);
        for (key, values) in [
            ("postscriptBlueValues", blues),
            ("postscriptOtherBlues", others),
        ] {
            let values = values
                .into_iter()
                .map(|value| Plist::from(f64::from(value)))
                .collect();
            entries.push((key.to_string(), Plist::Array(values)));
        }
    }
    Plist::Dict(entries)
}

/// Alignment zones from the edge lists of a UFO. A zone that ends at or
/// below the baseline hangs down from its upper edge; the others reach up.
fn zones(info: &Plist) -> Vec<AlignmentZone> {
    let mut zones = Vec::new();
    for (key, below) in [
        ("postscriptBlueValues", false),
        ("postscriptOtherBlues", true),
    ] {
        let edges: Vec<f64> = info
            .get(key)
            .map_or(&[][..], Plist::items)
            .iter()
            .filter_map(Plist::number)
            .collect();
        for pair in edges.chunks_exact(2) {
            let (bottom, top) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
            zones.push(if below || top <= 0.0 {
                AlignmentZone {
                    position: top,
                    size: bottom - top,
                }
            } else {
                AlignmentZone {
                    position: bottom,
                    size: top - bottom,
                }
            });
        }
    }
    zones
}

fn width_class(width: f64) -> f64 {
    let distance = |class: &usize| (WIDTHS[*class] - width).abs();
    (0..WIDTHS.len())
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .map_or(5.0, |class| class as f64 + 1.0)
}

/// Fills an empty font with one master. Returns the name of the style.
pub fn read(info: &Plist, fallback: &str, font: &mut Font) -> String {
    let text = |key: &str| {
        info.text_at(key)
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    };
    // Older Runes versions used names that do not exist in the format.
    let either = |key: &str, old: &str| match text(key) {
        value if value.is_empty() => text(old),
        value => value,
    };
    let number = |key: &str| info.number_at(key).filter(|value| value.is_finite());
    let family = match text("familyName") {
        name if name.is_empty() => fallback.to_string(),
        name => name,
    };
    let style = match text("styleName") {
        name if name.is_empty() => "Regular".to_string(),
        name => name,
    };
    font.family_name = family;
    font.export_settings.style_name = style.clone();
    font.units_per_em = number("unitsPerEm").unwrap_or(1000.0).clamp(16.0, 16_384.0);
    font.version_major = number("versionMajor").unwrap_or(1.0).max(0.0) as u32;
    font.version_minor = number("versionMinor").unwrap_or(0.0).max(0.0) as u32;
    font.copyright = text("copyright");
    font.designer = either("openTypeNameDesigner", "designer");
    font.designer_url = either("openTypeNameDesignerURL", "designerURL");
    font.license = text("openTypeNameLicense");
    font.note = text("note");
    font.creation_date = text("openTypeHeadCreated")
        .get(..10)
        .map(|date| date.replace('/', "-"))
        .unwrap_or_default();

    let upem = font.units_per_em;
    let master = &mut font.masters[0];
    master.name = style.clone();
    master.ascender = number("ascender").unwrap_or(upem * 0.75);
    master.descender = number("descender").unwrap_or(upem * -0.25);
    master.x_height = number("xHeight").unwrap_or(upem * 0.5);
    master.cap_height = number("capHeight").unwrap_or(upem * 0.7);
    master.italic_angle = number("italicAngle").unwrap_or(0.0);
    master.alignment_zones = zones(info);
    master.weight = number("openTypeOS2WeightClass").unwrap_or(400.0);
    let class = number("openTypeOS2WidthClass")
        .unwrap_or(5.0)
        .clamp(1.0, 9.0);
    master.width = WIDTHS[class as usize - 1];

    let mut add = |name: &str, value: String| {
        if !value.is_empty() {
            font.custom_parameters.push(CustomParameter {
                name: name.to_string(),
                value,
            });
        }
    };
    for (name, key) in TEXTS {
        add(name, text(key));
    }
    for (name, key) in NUMBERS {
        // Both classes follow from the position of the master.
        if !name.ends_with("Class") {
            add(
                name,
                number(key).map(super::xml::number).unwrap_or_default(),
            );
        }
    }
    if let Some(Plist::Array(bits)) = info.get("openTypeOS2Type") {
        let value = bits
            .iter()
            .filter_map(Plist::number)
            .filter(|bit| (0.0..16.0).contains(bit))
            .fold(0u16, |value, bit| value | 1 << bit as u16);
        if value != 0 {
            add("fsType", value.to_string());
        }
    }
    if let Some(Plist::Array(digits)) = info.get("openTypeOS2Panose") {
        let digits: Vec<String> = digits
            .iter()
            .filter_map(Plist::number)
            .map(super::xml::number)
            .collect();
        if digits.iter().any(|digit| digit != "0") {
            add("panose", digits.join(" "));
        }
    }
    style
}
