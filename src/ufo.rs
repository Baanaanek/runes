//! Minimal UFO 3 import and export.
//!
//! One UFO package represents one master. Export flattens visible master layers
//! (including resolved masks) into the default glyph layer; import reads the
//! default layer, metrics, Unicode values, groups and kerning. This is the
//! interoperable subset Runes can round-trip without pretending to implement a
//! full designspace document.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::model::{
    Affine, Component, Font, KerningPair, Layer, Node, RPath, Rune, Shape, P,
};

#[derive(Clone, Debug, PartialEq)]
enum Plist {
    Dict(Vec<(String, Plist)>),
    Array(Vec<Plist>),
    String(String),
    Integer(f64),
    Bool(bool),
}

impl Plist {
    fn get(&self, key: &str) -> Option<&Plist> {
        match self {
            Plist::Dict(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn string(&self) -> Option<&str> {
        match self {
            Plist::String(value) => Some(value),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Plist::Integer(value) => Some(*value),
            _ => None,
        }
    }
}

fn skip_ws(text: &str, pos: &mut usize) {
    let bytes = text.as_bytes();
    while *pos < bytes.len() {
        if bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
            continue;
        }
        if text[*pos..].starts_with("<!--") {
            if let Some(end) = text[*pos + 4..].find("-->") {
                *pos += 4 + end + 3;
                continue;
            }
        }
        break;
    }
}

fn tag_at(text: &str, pos: usize) -> Option<&str> {
    let rest = text.get(pos..)?;
    let end = rest.find('>')?;
    Some(&rest[..=end])
}

fn parse_plist(text: &str) -> Result<Plist, String> {
    let mut pos = text
        .find("<plist")
        .map(|index| index + 6)
        .unwrap_or(0);
    if let Some(end) = text[pos..].find('>') {
        pos += end + 1;
    }
    parse_value(text, &mut pos)
}

fn parse_value(text: &str, pos: &mut usize) -> Result<Plist, String> {
    skip_ws(text, pos);
    let tag = tag_at(text, *pos).ok_or("Malformed property list.")?;
    let start = *pos;
    *pos += tag.len();
    if tag.starts_with("<dict") {
        let mut entries = Vec::new();
        loop {
            skip_ws(text, pos);
            if text[*pos..].starts_with("</dict>") {
                *pos += 7;
                break;
            }
            if !text[*pos..].starts_with("<key") {
                return Err("Expected a plist key.".to_string());
            }
            skip_tag(text, pos, "<key", "</key>")?;
            let key = read_text(text, pos, "</key>")?;
            *pos += 6;
            let value = parse_value(text, pos)?;
            entries.push((unescape(&key), value));
        }
        Ok(Plist::Dict(entries))
    } else if tag.starts_with("<array") {
        let mut values = Vec::new();
        loop {
            skip_ws(text, pos);
            if text[*pos..].starts_with("</array>") {
                *pos += 8;
                break;
            }
            values.push(parse_value(text, pos)?);
        }
        Ok(Plist::Array(values))
    } else if tag.starts_with("<string") {
        let value = read_text(text, pos, "</string>")?;
        *pos += 9;
        Ok(Plist::String(unescape(&value)))
    } else if tag.starts_with("<integer") || tag.starts_with("<real") {
        let closing = if tag.starts_with("<integer") {
            "</integer>"
        } else {
            "</real>"
        };
        let value = read_text(text, pos, closing)?;
        *pos += closing.len();
        value
            .trim()
            .parse::<f64>()
            .map(Plist::Integer)
            .map_err(|_| "Invalid number in property list.".to_string())
    } else if tag.starts_with("<true") {
        if text[*pos..].starts_with("</true>") {
            *pos += 7;
        }
        Ok(Plist::Bool(true))
    } else if tag.starts_with("<false") {
        if text[*pos..].starts_with("</false>") {
            *pos += 8;
        }
        Ok(Plist::Bool(false))
    } else if tag.starts_with("<data") {
        let value = read_text(text, pos, "</data>")?;
        *pos += 7;
        Ok(Plist::String(value))
    } else {
        Err(format!(
            "Unsupported property-list element at byte {start}."
        ))
    }
}

fn skip_tag(text: &str, pos: &mut usize, open: &str, close: &str) -> Result<(), String> {
    if !text[*pos..].starts_with(open) {
        return Err("Malformed property list.".to_string());
    }
    let end = text[*pos..]
        .find('>')
        .ok_or("Unterminated property-list tag.")?;
    *pos += end + 1;
    if close.is_empty() {
        return Ok(());
    }
    Ok(())
}

fn read_text(text: &str, pos: &mut usize, close: &str) -> Result<String, String> {
    let end = text[*pos..]
        .find(close)
        .ok_or_else(|| format!("Missing {close}."))?;
    let value = text[*pos..*pos + end].to_string();
    *pos += end;
    Ok(value)
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        };
        if let Some(ch) = replacement {
            out.push(ch);
        } else if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                if let Some(ch) = char::from_u32(cp) {
                    out.push(ch);
                }
            }
        } else if let Some(dec) = entity.strip_prefix('#') {
            if let Ok(cp) = dec.parse::<u32>() {
                if let Some(ch) = char::from_u32(cp) {
                    out.push(ch);
                }
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn fmt(value: f64) -> String {
    if (value - value.round()).abs() < 0.0005 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.3}")
    }
}

fn dict(entries: &[(String, String)], indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let mut out = format!("{pad}<dict>\n");
    for (key, value) in entries {
        out.push_str(&format!("{pad}  <key>{}</key>\n", escape(key)));
        out.push_str(&format!("{pad}  <string>{}</string>\n", escape(value)));
    }
    out.push_str(&format!("{pad}</dict>\n"));
    out
}

fn write_file(path: &Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body).map_err(|error| format!("Could not write {}: {error}", path.display()))
}

fn xml_header() -> &'static str {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n"
}

fn sanitize_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out.push_str("glyph");
    }
    out
}

fn font_info(font: &Font, master: usize) -> String {
    let m = font.master_at(master);
    let mut out = format!("{}<plist version=\"1.0\">\n  <dict>\n", xml_header());
    push_string_entry(&mut out, "familyName", &font.family_name);
    push_string_entry(&mut out, "styleName", font.export_settings.style());
    push_int_entry(&mut out, "unitsPerEm", font.units_per_em.round() as i64);
    push_number_entry(&mut out, "ascender", m.ascender);
    push_number_entry(&mut out, "descender", m.descender);
    push_number_entry(&mut out, "xHeight", m.x_height);
    push_number_entry(&mut out, "capHeight", m.cap_height);
    push_number_entry(&mut out, "italicAngle", m.italic_angle);
    push_int_entry(&mut out, "versionMajor", i64::from(font.version_major));
    push_int_entry(&mut out, "versionMinor", i64::from(font.version_minor));
    if !font.copyright.trim().is_empty() {
        push_string_entry(&mut out, "copyright", font.copyright.trim());
    }
    if !font.designer.trim().is_empty() {
        push_string_entry(&mut out, "designer", font.designer.trim());
    }
    if !font.designer_url.trim().is_empty() {
        push_string_entry(&mut out, "designerURL", font.designer_url.trim());
    }
    if !font.license.trim().is_empty() {
        push_string_entry(&mut out, "openTypeNameLicense", font.license.trim());
    }
    out.push_str("  </dict>\n</plist>\n");
    out
}

fn push_string_entry(out: &mut String, key: &str, value: &str) {
    out.push_str(&format!(
        "    <key>{}</key>\n    <string>{}</string>\n",
        escape(key),
        escape(value)
    ));
}

fn push_number_entry(out: &mut String, key: &str, value: f64) {
    out.push_str(&format!(
        "    <key>{}</key>\n    <real>{}</real>\n",
        escape(key),
        fmt(value)
    ));
}

fn push_int_entry(out: &mut String, key: &str, value: i64) {
    out.push_str(&format!(
        "    <key>{}</key>\n    <integer>{}</integer>\n",
        escape(key),
        value
    ));
}

fn glyph_xml(name: &str, unicode: Option<u32>, width: f64, shapes: &[Shape]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<glyph name=\"{}\" format=\"2\">\n  <advance width=\"{}\"/>\n",
        escape(name),
        fmt(width)
    );
    if let Some(cp) = unicode {
        out.push_str(&format!("  <unicode hex=\"{cp:04X}\"/>\n"));
    }
    if !shapes.is_empty() {
        out.push_str("  <outline>\n");
        for shape in shapes {
            match shape {
                Shape::Path { path } => out.push_str(&contour_xml(path)),
                Shape::Component { component } => {
                    let t = component.transform;
                    out.push_str(&format!(
                        "    <component base=\"{}\" xScale=\"{}\" xyScale=\"{}\" yxScale=\"{}\" yScale=\"{}\" xOffset=\"{}\" yOffset=\"{}\"/>\n",
                        escape(&component.base),
                        fmt(t.a),
                        fmt(t.c),
                        fmt(t.b),
                        fmt(t.d),
                        fmt(t.tx),
                        fmt(t.ty)
                    ));
                }
            }
        }
        out.push_str("  </outline>\n");
    }
    out.push_str("</glyph>\n");
    out
}

fn contour_xml(path: &RPath) -> String {
    let mut out = String::from("    <contour>\n");
    if path.nodes.is_empty() {
        return String::new();
    }
    let first = &path.nodes[0];
    let kind = if path.closed { "line" } else { "move" };
    out.push_str(&point_xml(first.pos, kind, first.smooth));
    let segments = path.segments();
    for (index, (from, to)) in segments.iter().enumerate() {
        let [_, p1, p2, p3] = path.segment_points(*from, *to);
        let last = index + 1 == segments.len();
        if !path.is_line_segment(*from, *to) {
            out.push_str(&point_xml(p1, "offcurve", false));
            out.push_str(&point_xml(p2, "offcurve", false));
        }
        if path.closed && last {
            continue;
        }
        out.push_str(&point_xml(p3, "line", path.nodes[*to].smooth));
    }
    out.push_str("    </contour>\n");
    out
}

fn point_xml(point: P, kind: &str, smooth: bool) -> String {
    format!(
        "      <point x=\"{}\" y=\"{}\" type=\"{}\"{}/>\n",
        fmt(point.x),
        fmt(point.y),
        kind,
        if smooth { " smooth=\"yes\"" } else { "" }
    )
}

/// Export one master as a UFO 3 package. The target folder must be empty or
/// absent so an export can never overwrite unrelated files.
pub fn export_ufo(font: &Font, master: usize, dir: &Path) -> Result<(), String> {
    if font.masters.is_empty() {
        return Err("The font has no master.".to_string());
    }
    let master = master.min(font.masters.len() - 1);
    if dir.exists() {
        let mut entries = std::fs::read_dir(dir)
            .map_err(|error| format!("Could not inspect {}: {error}", dir.display()))?;
        if entries.next().is_some() {
            return Err("Choose an empty folder for the UFO export.".to_string());
        }
    }
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    let glyph_dir = dir.join("glyphs");
    std::fs::create_dir_all(&glyph_dir)
        .map_err(|error| format!("Could not create {}: {error}", glyph_dir.display()))?;

    let metainfo = format!(
        "{}<plist version=\"1.0\">\n<dict>\n  <key>creator</key>\n  <string>com.runes.fonteditor</string>\n  <key>formatVersion</key>\n  <integer>3</integer>\n</dict>\n</plist>\n",
        xml_header()
    );
    write_file(&dir.join("metainfo.plist"), &metainfo)?;
    write_file(&dir.join("fontinfo.plist"), &font_info(font, master))?;
    let layers = format!(
        "{}<plist version=\"1.0\">\n<array>\n  <array>\n    <string>public.default</string>\n    <string>glyphs</string>\n  </array>\n</array>\n</plist>\n",
        xml_header()
    );
    write_file(&dir.join("layercontents.plist"), &layers)?;

    let mut contents = Vec::new();
    let mut order = Vec::new();
    let mut used = BTreeSet::new();
    let mut kerning = Vec::new();
    let mut left_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut right_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rune in &font.runes {
        let Some(layer) = rune.master_layer(master) else {
            continue;
        };
        let mut file = sanitize_name(&rune.name);
        while !used.insert(file.clone()) {
            file.push('_');
        }
        let has_mask = rune
            .layers
            .iter()
            .any(|candidate| candidate.master == master && candidate.visible && candidate.mask);
        let shapes: Vec<Shape> = if has_mask {
            crate::opentype::resolved_rune_paths(font, rune, master)
                .into_iter()
                .map(|path| Shape::Path { path })
                .collect()
        } else {
            layer.shapes.clone()
        };
        let glif = glyph_xml(&rune.name, rune.unicode, layer.width, &shapes);
        write_file(&glyph_dir.join(format!("{file}.glif")), &glif)?;
        contents.push((rune.name.clone(), format!("{file}.glif")));
        order.push(rune.name.clone());
        if !rune.left_group.trim().is_empty() {
            left_groups
                .entry(format!("public.kern1.{}", rune.left_group.trim()))
                .or_default()
                .push(rune.name.clone());
        }
        if !rune.right_group.trim().is_empty() {
            right_groups
                .entry(format!("public.kern2.{}", rune.right_group.trim()))
                .or_default()
                .push(rune.name.clone());
        }
    }
    for pair in &font.kerning {
        let left = if pair.left_is_group {
            format!("public.kern1.{}", pair.left)
        } else {
            pair.left.clone()
        };
        let right = if pair.right_is_group {
            format!("public.kern2.{}", pair.right)
        } else {
            pair.right.clone()
        };
        kerning.push((left, right, pair.value));
    }
    write_file(
        &dir.join("glyphs").join("contents.plist"),
        &format!(
            "{}<plist version=\"1.0\">\n{} </plist>\n",
            xml_header(),
            dict(&contents, 1)
        ),
    )?;
    let mut lib = format!("{}<plist version=\"1.0\">\n<dict>\n  <key>public.glyphOrder</key>\n  <array>\n", xml_header());
    for name in &order {
        lib.push_str(&format!("    <string>{}</string>\n", escape(name)));
    }
    lib.push_str("  </array>\n</dict>\n</plist>\n");
    write_file(&dir.join("lib.plist"), &lib)?;

    let mut groups = format!("{}<plist version=\"1.0\">\n<dict>\n", xml_header());
    for (group, members) in left_groups.iter().chain(right_groups.iter()) {
        groups.push_str(&format!("  <key>{}</key>\n  <array>\n", escape(group)));
        for member in members {
            groups.push_str(&format!("    <string>{}</string>\n", escape(member)));
        }
        groups.push_str("  </array>\n");
    }
    groups.push_str("</dict>\n</plist>\n");
    write_file(&dir.join("groups.plist"), &groups)?;

    let mut kerning_xml = format!("{}<plist version=\"1.0\">\n<dict>\n", xml_header());
    let mut by_left: BTreeMap<&str, Vec<(&str, f64)>> = BTreeMap::new();
    for (left, right, value) in &kerning {
        by_left.entry(left.as_str()).or_default().push((right.as_str(), *value));
    }
    for (left, pairs) in by_left {
        kerning_xml.push_str(&format!("  <key>{}</key>\n  <dict>\n", escape(left)));
        for (right, value) in pairs {
            kerning_xml.push_str(&format!(
                "    <key>{}</key>\n    <integer>{}</integer>\n",
                escape(right),
                fmt(value)
            ));
        }
        kerning_xml.push_str("  </dict>\n");
    }
    kerning_xml.push_str("</dict>\n</plist>\n");
    write_file(&dir.join("kerning.plist"), &kerning_xml)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointKind {
    Move,
    Line,
    Curve,
    Off,
    QCurve,
}

#[derive(Clone, Copy, Debug)]
struct GlifPoint {
    pos: P,
    kind: PointKind,
    smooth: bool,
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')?;
    Some(unescape(&tag[start..start + end]))
}

fn parse_glif(text: &str, fallback_name: &str) -> Result<(String, Option<u32>, f64, Vec<Shape>), String> {
    let name = text
        .find("<glyph")
        .and_then(|index| tag_at(text, index))
        .and_then(|tag| attr(tag, "name"))
        .unwrap_or_else(|| fallback_name.to_string());
    let mut unicode = None;
    if let Some(index) = text.find("<unicode") {
        if let Some(tag) = tag_at(text, index) {
            if let Some(hex) = attr(tag, "hex") {
                unicode = u32::from_str_radix(hex.trim(), 16).ok();
            }
        }
    }
    let width = text
        .find("<advance")
        .and_then(|index| tag_at(text, index))
        .and_then(|tag| attr(tag, "width"))
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);

    let mut shapes = Vec::new();
    if let Some(start) = text.find("<outline>") {
        let end = text[start..]
            .find("</outline>")
            .map(|offset| start + offset)
            .unwrap_or(text.len());
        let outline = &text[start + 9..end];
        let mut cursor = 0usize;
        while let Some(offset) = outline[cursor..].find("<contour") {
            let at = cursor + offset;
            let Some(tag) = tag_at(outline, at) else {
                break;
            };
            let Some(close) = outline[at..].find("</contour>") else {
                break;
            };
            let body = &outline[at + tag.len()..at + close];
            if let Some(path) = parse_contour(body) {
                shapes.push(Shape::Path { path });
            }
            cursor = at + close + 10;
        }
        cursor = 0;
        while let Some(offset) = outline[cursor..].find("<component") {
            let at = cursor + offset;
            let Some(tag) = tag_at(outline, at) else {
                break;
            };
            if let Some(base) = attr(tag, "base") {
                let number = |name| {
                    attr(tag, name)
                        .and_then(|value| value.parse::<f64>().ok())
                        .unwrap_or(0.0)
                };
                let transform = Affine {
                    a: attr(tag, "xScale")
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(1.0),
                    b: number("yxScale"),
                    c: number("xyScale"),
                    d: attr(tag, "yScale")
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(1.0),
                    tx: number("xOffset"),
                    ty: number("yOffset"),
                };
                shapes.push(Shape::Component {
                    component: Component {
                        base,
                        transform,
                        ..Component::default()
                    },
                });
            }
            cursor = at + tag.len();
        }
    }
    Ok((name, unicode, width, shapes))
}

fn parse_contour(body: &str) -> Option<RPath> {
    let mut points = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = body[cursor..].find("<point") {
        let at = cursor + offset;
        let tag = tag_at(body, at)?;
        let x = attr(tag, "x")?.parse::<f64>().ok()?;
        let y = attr(tag, "y")?.parse::<f64>().ok()?;
        let kind = match attr(tag, "type").as_deref() {
            Some("move") => PointKind::Move,
            Some("line") => PointKind::Line,
            Some("curve") => PointKind::Curve,
            Some("qcurve") => PointKind::QCurve,
            _ => PointKind::Off,
        };
        points.push(GlifPoint {
            pos: P::new(x, y),
            kind,
            smooth: attr(tag, "smooth").as_deref() == Some("yes"),
        });
        cursor = at + tag.len();
    }
    if points.len() < 2 {
        return None;
    }
    let open = points[0].kind == PointKind::Move;
    let first_on = points
        .iter()
        .position(|point| point.kind != PointKind::Off)?;
    points.rotate_left(first_on);
    let mut nodes = Vec::new();
    let mut pending: Vec<P> = Vec::new();
    let mut closed = !open;
    for (index, point) in points.iter().enumerate() {
        if point.kind == PointKind::Off {
            pending.push(point.pos);
            continue;
        }
        let mut node = Node::corner(point.pos.x, point.pos.y);
        node.smooth = point.smooth;
        if let Some(previous) = nodes.len().checked_sub(1) {
            apply_controls(&mut nodes, previous, &mut node, &pending);
        }
        pending.clear();
        if index == 0 {
            closed = point.kind != PointKind::Move;
        }
        nodes.push(node);
    }
    // Off-curves after the last on-curve belong to the closing segment.
    if closed && nodes.len() > 1 && !pending.is_empty() {
        let mut first = nodes[0].clone();
        let previous = nodes.len() - 1;
        apply_controls(&mut nodes, previous, &mut first, &pending);
        nodes[0] = first;
    }
    if nodes.len() < 2 {
        return None;
    }
    Some(RPath::new(nodes, closed))
}

fn apply_controls(nodes: &mut [Node], previous: usize, current: &mut Node, pending: &[P]) {
    if pending.is_empty() {
        return;
    }
    let first = pending[0];
    let last = *pending.last().unwrap_or(&first);
    if pending.len() >= 2 {
        nodes[previous].hout = first.sub(nodes[previous].pos);
        current.hin = last.sub(current.pos);
    } else {
        // One off-curve is a quadratic control; convert it to a cubic handle.
        nodes[previous].hout = first.sub(nodes[previous].pos).mul(2.0 / 3.0);
        current.hin = first.sub(current.pos).mul(2.0 / 3.0);
    }
}

fn read_plist(path: &Path) -> Result<Plist, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    parse_plist(&text)
}

fn value_number(dict: &Plist, key: &str) -> Option<f64> {
    dict.get(key).and_then(Plist::number)
}

fn value_string(dict: &Plist, key: &str) -> Option<String> {
    dict.get(key).and_then(Plist::string).map(str::to_string)
}

/// Import a UFO 3 (or UFO 2) package into a new single-master font.
pub fn import_ufo(dir: &Path) -> Result<Font, String> {
    if !dir.is_dir() {
        return Err("The UFO path is not a folder.".to_string());
    }
    let metainfo_path = dir.join("metainfo.plist");
    if metainfo_path.exists() {
        let meta = read_plist(&metainfo_path)?;
        if let Some(version) = value_number(&meta, "formatVersion") {
            if version < 2.0 || version > 3.0 {
                return Err(format!("Unsupported UFO format version {version}."));
            }
        }
    }
    let font_info = read_plist(&dir.join("fontinfo.plist")).unwrap_or(Plist::Dict(Vec::new()));
    let family = value_string(&font_info, "familyName")
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            dir.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "Imported UFO".to_string())
        });
    let mut font = Font::new(&family);
    font.units_per_em = value_number(&font_info, "unitsPerEm").unwrap_or(1000.0).max(16.0);
    font.version_major = value_number(&font_info, "versionMajor")
        .unwrap_or(1.0)
        .max(0.0) as u32;
    font.version_minor = value_number(&font_info, "versionMinor")
        .unwrap_or(0.0)
        .max(0.0) as u32;
    font.copyright = value_string(&font_info, "copyright").unwrap_or_default();
    font.designer = value_string(&font_info, "designer").unwrap_or_default();
    font.designer_url = value_string(&font_info, "designerURL").unwrap_or_default();
    font.license = value_string(&font_info, "openTypeNameLicense").unwrap_or_default();
    let style = value_string(&font_info, "styleName").unwrap_or_else(|| "Regular".to_string());
    font.export_settings.style_name = style.clone();
    font.export_settings.family_name = family;
    {
        let master = &mut font.masters[0];
        master.name = style.clone();
        master.ascender = value_number(&font_info, "ascender").unwrap_or(750.0);
        master.descender = value_number(&font_info, "descender").unwrap_or(-250.0);
        master.x_height = value_number(&font_info, "xHeight").unwrap_or(master.ascender * 0.52);
        master.cap_height = value_number(&font_info, "capHeight").unwrap_or(master.ascender * 0.7);
        master.italic_angle = value_number(&font_info, "italicAngle").unwrap_or(0.0);
    }

    let layer_dir = default_layer_dir(dir)?;
    let contents_path = layer_dir.join("contents.plist");
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if contents_path.exists() {
        if let Ok(Plist::Dict(entries)) = read_plist(&contents_path) {
            for (name, file) in entries {
                if let Some(file) = file.string() {
                    files.push((name, layer_dir.join(file)));
                }
            }
        }
    }
    if files.is_empty() {
        if let Ok(entries) = std::fs::read_dir(&layer_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("glif") {
                    let name = path
                        .file_stem()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| "glyph".to_string());
                    files.push((name, path));
                }
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
    }
    if files.is_empty() {
        return Err("The UFO contains no glyphs.".to_string());
    }
    let mut order = glyph_order(dir);
    if order.is_empty() {
        order = files.iter().map(|(name, _)| name.clone()).collect();
    }
    files.sort_by_key(|(name, _)| {
        order
            .iter()
            .position(|candidate| candidate == name)
            .unwrap_or(usize::MAX)
    });

    let mut used_names = BTreeSet::new();
    for (fallback, path) in files {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let (name, unicode, width, shapes) = parse_glif(&text, &fallback)?;
        let mut name = name;
        while !used_names.insert(name.clone()) {
            name.push('_');
        }
        let mut rune = Rune::new(font.take_id(), name, unicode);
        let mut layer = Layer::new_master(font.take_id(), &style, 0, width.max(0.0));
        layer.shapes = shapes;
        rune.layers.push(layer);
        font.runes.push(rune);
    }
    if font.runes.is_empty() {
        return Err("The UFO contains no readable glyphs.".to_string());
    }
    font.master_order = font.masters.iter().map(|master| master.id).collect();

    if let Ok(groups) = read_plist(&dir.join("groups.plist")) {
        apply_groups(&mut font, &groups);
    }
    if let Ok(kerning) = read_plist(&dir.join("kerning.plist")) {
        apply_kerning(&mut font, &kerning);
    }
    Ok(font)
}

fn default_layer_dir(dir: &Path) -> Result<PathBuf, String> {
    let layers_path = dir.join("layercontents.plist");
    if layers_path.exists() {
        if let Ok(Plist::Array(layers)) = read_plist(&layers_path) {
            if let Some(Plist::Array(entry)) = layers.first() {
                if let Some(Plist::String(name)) = entry.get(1) {
                    let path = dir.join(name);
                    if path.is_dir() {
                        return Ok(path);
                    }
                }
            }
        }
    }
    let fallback = dir.join("glyphs");
    if fallback.is_dir() {
        Ok(fallback)
    } else {
        Err("The UFO has no glyph layer.".to_string())
    }
}

fn glyph_order(dir: &Path) -> Vec<String> {
    let Ok(lib) = read_plist(&dir.join("lib.plist")) else {
        return Vec::new();
    };
    match lib.get("public.glyphOrder") {
        Some(Plist::Array(values)) => values
            .iter()
            .filter_map(Plist::string)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn group_prefix<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)
}

fn apply_groups(font: &mut Font, groups: &Plist) {
    let Plist::Dict(groups) = groups else {
        return;
    };
    for (group, members) in groups {
        let Plist::Array(members) = members else {
            continue;
        };
        let left = group_prefix(group, "public.kern1.");
        let right = group_prefix(group, "public.kern2.");
        for member in members {
            let Plist::String(member) = member else {
                continue;
            };
            if let Some(rune) = font.runes.iter_mut().find(|rune| &rune.name == member) {
                if let Some(name) = left {
                    rune.left_group = name.to_string();
                }
                if let Some(name) = right {
                    rune.right_group = name.to_string();
                }
            }
        }
    }
}

fn apply_kerning(font: &mut Font, kerning: &Plist) {
    let Plist::Dict(entries) = kerning else {
        return;
    };
    for (left_key, rights) in entries {
        let Plist::Dict(rights) = rights else {
            continue;
        };
        for (right_key, value) in rights {
            let Some(value) = value.number() else {
                continue;
            };
            let (left, left_is_group) = match group_prefix(left_key, "public.kern1.") {
                Some(name) => (name.to_string(), true),
                None => (left_key.clone(), false),
            };
            let (right, right_is_group) = match group_prefix(right_key, "public.kern2.") {
                Some(name) => (name.to_string(), true),
                None => (right_key.clone(), false),
            };
            font.kerning.push(KerningPair {
                left,
                right,
                value,
                left_is_group,
                right_is_group,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("runes-ufo-{stamp}-{name}"))
    }

    #[test]
    fn ufo_round_trip_preserves_outlines_metrics_and_kerning() {
        let mut font = build_demo_font();
        font.runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .unwrap()
            .left_group = "Round".to_string();
        font.runes
            .iter_mut()
            .find(|rune| rune.name == "o")
            .unwrap()
            .right_group = "Round".to_string();
        font.kerning.push(KerningPair::glyph("A", "V", -40.0));
        let dir = temp_dir("roundtrip.ufo");
        export_ufo(&font, 0, &dir).unwrap();
        let imported = import_ufo(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(imported.family_name, font.family_name);
        let a = imported.rune_by_name("A").unwrap();
        assert_eq!(a.unicode, Some(0x41));
        assert_eq!(a.left_group, "Round");
        assert_eq!(a.master_layer(0).unwrap().width, 600.0);
        assert!(!a.master_layer(0).unwrap().shapes.is_empty());
        let colon = imported.rune_by_name("colon").unwrap();
        let shapes = &colon.master_layer(0).unwrap().shapes;
        assert!(shapes
            .iter()
            .any(|shape| matches!(shape, Shape::Component { .. })));
        assert!(shapes.iter().any(|shape| matches!(
            shape,
            Shape::Component { component } if (component.transform.ty - 260.0).abs() < 0.001
        )));
        assert!(imported
            .kerning
            .iter()
            .any(|pair| pair.left == "A" && pair.right == "V" && pair.value == -40.0));
    }

    #[test]
    fn masks_are_flattened_in_ufo_export() {
        let mut font = build_demo_font();
        let id = font.take_id();
        let rune = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .unwrap();
        let mut mask = Layer::new_master(id, "Mask", 0, 600.0);
        mask.mask = true;
        mask.shapes.push(Shape::Path {
            path: RPath::rectangle(100.0, 100.0, 200.0, 200.0),
        });
        rune.layers.push(mask);
        let dir = temp_dir("mask.ufo");
        export_ufo(&font, 0, &dir).unwrap();
        let imported = import_ufo(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let a = imported.rune_by_name("A").unwrap();
        let bbox = a.master_layer(0).unwrap().bbox().unwrap();
        assert!(bbox.0.x >= 99.9 && bbox.0.y >= 99.9, "{bbox:?}");
        assert!(bbox.1.x <= 300.1 && bbox.1.y <= 300.1, "{bbox:?}");
    }

    #[test]
    fn empty_target_folder_is_required() {
        let font = build_demo_font();
        let dir = temp_dir("nonempty.ufo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keep.txt"), "keep").unwrap();
        let error = export_ufo(&font, 0, &dir).unwrap_err();
        assert!(error.contains("empty folder"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_ufo_without_contents_plist_scans_glif_files() {
        let font = build_demo_font();
        let dir = temp_dir("old.ufo");
        export_ufo(&font, 0, &dir).unwrap();
        std::fs::remove_file(dir.join("glyphs").join("contents.plist")).unwrap();
        let imported = import_ufo(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!imported.runes.is_empty());
    }
}
