//! Glyph files: outlines, components, anchors and guides of one rune.

use crate::i18n::t;
use crate::model::{
    Affine, Anchor, Category, Component, ComponentSemantic, Font, Guide, GuideAxis, Layer, Node,
    NodeOrientation, RPath, Rune, RuneColor, Serif, Shape, P,
};

use super::plist::Plist;
use super::xml::{self, escape, number, Element};

/// Data that only Runes understands.
const RUNE_KEY: &str = "com.runes.rune";
const COMPONENTS_KEY: &str = "com.runes.components";
const NODE_FLAGS_KEY: &str = "com.runes.nodeFlags";
const SERIFS_KEY: &str = "com.runes.serifs";

/// Whether the rune is empty because its layer is hidden, as in every other
/// export.
pub fn write(font: &Font, rune: &Rune, layer: &Layer, master: usize) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<glyph name=\"{}\" format=\"2\">\n  <advance width=\"{}\"/>\n",
        escape(&rune.name),
        number(layer.width)
    );
    for code in rune.codepoints() {
        out.push_str(&format!("  <unicode hex=\"{code:04X}\"/>\n"));
    }
    for guide in &layer.guides {
        out.push_str(&guideline(guide));
    }
    for anchor in &layer.anchors {
        out.push_str(&format!(
            "  <anchor x=\"{}\" y=\"{}\" name=\"{}\"/>\n",
            number(anchor.pos.x),
            number(anchor.pos.y),
            escape(&anchor.name)
        ));
    }
    let resolved;
    let masked = layer.visible && crate::opentype::is_masked(rune, master);
    let shapes: &[Shape] = if !layer.visible {
        &[]
    } else if masked {
        resolved = crate::opentype::resolved_rune_paths(font, rune, master)
            .into_iter()
            .map(|path| Shape::Path { path })
            .collect::<Vec<_>>();
        &resolved
    } else {
        &layer.shapes
    };
    // Node flags can only be mapped back onto contours that are written as
    // they are. A hidden layer has no outline and a masked one is decomposed,
    // so neither writes them.
    let node_flags_source: &[Shape] = if layer.visible && !masked {
        &layer.shapes
    } else {
        &[]
    };
    let mut semantics = Vec::new();
    if !shapes.is_empty() {
        out.push_str("  <outline>\n");
        let mut index = 0;
        for shape in shapes {
            match shape {
                // Other programs see the serifs as part of the contour.
                Shape::Path { path } => {
                    out.push_str(&contour(&font.path_with_serifs(path, master)));
                }
                Shape::Component { component } => {
                    // Other programs see the undistorted result; the original
                    // transformation goes into the private data.
                    let placed = component
                        .resolved_transform_in(font, layer, master)
                        .unwrap_or(component.transform);
                    out.push_str(&component_element(&component.base, placed));
                    if component.semantic != ComponentSemantic::Plain {
                        semantics.push(semantic(index, component));
                    }
                    index += 1;
                }
            }
        }
        out.push_str("  </outline>\n");
    }
    let mut lib = Vec::new();
    if let Some([r, g, b]) = rune.color.rgb() {
        let part = |value: u8| number((f64::from(value) / 255.0 * 1000.0).round() / 1000.0);
        let color = format!("{},{},{},1", part(r), part(g), part(b));
        lib.push(("public.markColor".to_string(), Plist::Text(color)));
    }
    if !semantics.is_empty() {
        lib.push((COMPONENTS_KEY.to_string(), Plist::Array(semantics)));
    }
    let serifs: Vec<Plist> = node_flags_source
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path { path } if !path.nodes.is_empty() => Some(path),
            _ => None,
        })
        .enumerate()
        .filter(|(_, path)| path.serifs().next().is_some())
        .map(|(index, path)| serif_source(index, path, &font.path_with_serifs(path, master)))
        .collect();
    if !serifs.is_empty() {
        lib.push((SERIFS_KEY.to_string(), Plist::Array(serifs)));
    }
    // UFO has no node flags. Keep them in the private data, one entry per path
    // that has any, named by its position among the paths and by its node
    // count, so flags cannot land on a different contour on the way back.
    let flags: Vec<Plist> = node_flags_source
        .iter()
        .filter_map(|shape| match shape {
            // A path without nodes writes no contour, so it must not count
            // either, or every later index would point one contour too far.
            Shape::Path { path } if !path.nodes.is_empty() => Some(path),
            _ => None,
        })
        .enumerate()
        .filter_map(|(path_index, path)| {
            let nodes: Vec<Plist> = path
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.locked || !node.orientation.is_left())
                .map(|(index, node)| {
                    Plist::Dict(vec![
                        ("index".to_string(), Plist::from(index as f64)),
                        ("locked".to_string(), Plist::Bool(node.locked)),
                        (
                            "orientation".to_string(),
                            Plist::from(node.orientation.key()),
                        ),
                    ])
                })
                .collect();
            (!nodes.is_empty()).then(|| {
                Plist::Dict(vec![
                    ("path".to_string(), Plist::from(path_index as f64)),
                    ("count".to_string(), Plist::from(path.nodes.len() as f64)),
                    ("nodes".to_string(), Plist::Array(nodes)),
                ])
            })
        })
        .collect();
    if !flags.is_empty() {
        lib.push((NODE_FLAGS_KEY.to_string(), Plist::Array(flags)));
    }
    let private = private_data(rune);
    if !private.is_empty() {
        lib.push((RUNE_KEY.to_string(), Plist::Dict(private)));
    }
    if !lib.is_empty() {
        out.push_str("  <lib>\n");
        Plist::Dict(lib).write(2, &mut out);
        out.push_str("  </lib>\n");
    }
    if !rune.note.trim().is_empty() {
        out.push_str(&format!("  <note>{}</note>\n", escape(rune.note.trim())));
    }
    out.push_str("</glyph>\n");
    out
}

/// A contour on one line, to compare and to store it.
fn contour_text(path: &RPath) -> String {
    contour(path)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The contour as it was before its serifs were worked in, and the serifs on
/// its nodes. `drawn` tells whether another program changed the outline since.
fn serif_source(index: usize, path: &RPath, drawn: &RPath) -> Plist {
    let serifs = path
        .serifs()
        .map(|(node, serif)| {
            Plist::Dict(vec![
                ("index".to_string(), Plist::from(node as f64)),
                ("base".to_string(), Plist::from(serif.base.as_str())),
                ("mirrored".to_string(), Plist::Bool(serif.mirrored)),
                ("scale".to_string(), Plist::from(serif.scale)),
            ])
        })
        .collect();
    Plist::Dict(vec![
        ("path".to_string(), Plist::from(index as f64)),
        ("drawn".to_string(), Plist::Text(contour_text(drawn))),
        ("source".to_string(), Plist::Text(contour_text(path))),
        ("serifs".to_string(), Plist::Array(serifs)),
    ])
}

/// Hangs the serifs back on the nodes of the contours they were worked into.
/// A contour that was changed elsewhere stays as it is drawn now.
fn restore_serifs(entries: &[Plist], layer: &mut Layer) {
    let mut paths: Vec<&mut RPath> = layer
        .shapes
        .iter_mut()
        .filter_map(|shape| match shape {
            Shape::Path { path } => Some(path),
            Shape::Component { .. } => None,
        })
        .collect();
    for entry in entries {
        let index = entry.number_at("path").filter(|index| *index >= 0.0);
        let Some(path) = index.and_then(|index| paths.get_mut(index as usize)) else {
            continue;
        };
        if entry.text_at("drawn") != Some(contour_text(path)) {
            continue;
        }
        let source = entry
            .text_at("source")
            .and_then(|text| xml::parse(&text).ok());
        let mut read = Layer::new_master(0, "", 0, 0.0);
        if let Some(element) = source {
            read_contour(&element, &mut read);
        }
        let Some(Shape::Path { path: mut source }) = read.shapes.pop() else {
            continue;
        };
        for data in entry.get("serifs").map_or(&[][..], Plist::items) {
            let index = data.number_at("index").filter(|index| *index >= 0.0);
            let node = index.and_then(|index| source.nodes.get_mut(index as usize));
            if let (Some(node), Some(base)) = (node, data.text_at("base")) {
                node.serif = Some(Serif {
                    mirrored: matches!(data.get("mirrored"), Some(Plist::Bool(true))),
                    scale: data
                        .number_at("scale")
                        .filter(|scale| scale.is_finite() && *scale > 0.0)
                        .unwrap_or(1.0),
                    ..Serif::new(base)
                });
            }
        }
        **path = source;
    }
}

fn private_data(rune: &Rune) -> Vec<(String, Plist)> {
    let mut data: Vec<(String, Plist)> = [
        ("category", rune.category.key()),
        ("script", rune.script.as_str()),
        ("subCategory", rune.sub_category.as_str()),
        ("widthKey", rune.width_key.as_str()),
        ("lsbKey", rune.lsb_key.as_str()),
        ("rsbKey", rune.rsb_key.as_str()),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(key, value)| (key.to_string(), Plist::from(value)))
    .collect();
    // What follows from the code point does not have to be stored.
    let mut derived = Rune::new(0, "", rune.unicode);
    crate::glyphsets::assign_unicode_info(&mut derived);
    data.retain(|(key, _)| match key.as_str() {
        "category" => rune.category != derived.category,
        "script" => rune.script != derived.script,
        "subCategory" => rune.sub_category != derived.sub_category,
        _ => true,
    });
    if !rune.tags.is_empty() {
        let tags = rune
            .tags
            .iter()
            .map(|tag| Plist::from(tag.as_str()))
            .collect();
        data.push(("tags".to_string(), Plist::Array(tags)));
    }
    if !rune.alt_names.is_empty() {
        let names = rune
            .alt_names
            .iter()
            .map(|name| Plist::from(name.as_str()))
            .collect();
        data.push(("altNames".to_string(), Plist::Array(names)));
    }
    data
}

fn semantic(index: usize, component: &Component) -> Plist {
    let Affine { a, b, c, d, tx, ty } = component.transform;
    let mut data = vec![
        ("index".to_string(), Plist::from(index as f64)),
        (
            "semantic".to_string(),
            Plist::from(component.semantic.key()),
        ),
        (
            "transform".to_string(),
            Plist::Array([a, b, c, d, tx, ty].into_iter().map(Plist::from).collect()),
        ),
    ];
    for (key, value) in [
        ("anchor", &component.anchor),
        ("parentAnchor", &component.parent_anchor),
    ] {
        if !value.is_empty() {
            data.push((key.to_string(), Plist::from(value.as_str())));
        }
    }
    Plist::Dict(data)
}

fn component_element(base: &str, transform: Affine) -> String {
    let mut out = format!("    <component base=\"{}\"", escape(base));
    for (name, value, default) in [
        ("xScale", transform.a, 1.0),
        ("xyScale", transform.b, 0.0),
        ("yxScale", transform.c, 0.0),
        ("yScale", transform.d, 1.0),
        ("xOffset", transform.tx, 0.0),
        ("yOffset", transform.ty, 0.0),
    ] {
        if (value - default).abs() > 1e-9 {
            out.push_str(&format!(" {name}=\"{}\"", number(value)));
        }
    }
    out.push_str("/>\n");
    out
}

fn guideline(guide: &Guide) -> String {
    let mut out = String::from("  <guideline");
    match guide.axis {
        GuideAxis::Horizontal => out.push_str(&format!(" y=\"{}\"", number(guide.pos.y))),
        GuideAxis::Vertical => out.push_str(&format!(" x=\"{}\"", number(guide.pos.x))),
        GuideAxis::Angled => out.push_str(&format!(
            " x=\"{}\" y=\"{}\" angle=\"{}\"",
            number(guide.pos.x),
            number(guide.pos.y),
            number(guide.angle.rem_euclid(360.0))
        )),
    }
    if !guide.name.is_empty() {
        out.push_str(&format!(" name=\"{}\"", escape(&guide.name)));
    }
    out.push_str("/>\n");
    out
}

/// Every point says which kind of segment ends in it, so the type of the first
/// one depends on the segment that closes the contour.
fn contour(path: &RPath) -> String {
    if path.nodes.is_empty() {
        return String::new();
    }
    let segments = path.segments();
    let incoming = |node: usize| {
        segments
            .iter()
            .find(|(_, to)| *to == node)
            .map(|(from, to)| {
                if path.is_line_segment(*from, *to) {
                    "line"
                } else {
                    "curve"
                }
            })
    };
    let mut out = String::from("    <contour>\n");
    let first = if path.closed {
        incoming(0).unwrap_or("line")
    } else {
        "move"
    };
    point(
        path.nodes[0].pos,
        Some(first),
        path.nodes[0].smooth,
        &mut out,
    );
    for (from, to) in &segments {
        let [_, p1, p2, p3] = path.segment_points(*from, *to);
        let curve = !path.is_line_segment(*from, *to);
        if curve {
            point(p1, None, false, &mut out);
            point(p2, None, false, &mut out);
        }
        if *to != 0 {
            let kind = if curve { "curve" } else { "line" };
            point(p3, Some(kind), path.nodes[*to].smooth, &mut out);
        }
    }
    out.push_str("    </contour>\n");
    out
}

fn point(position: P, kind: Option<&str>, smooth: bool, out: &mut String) {
    out.push_str(&format!(
        "      <point x=\"{}\" y=\"{}\"",
        number(position.x),
        number(position.y)
    ));
    if let Some(kind) = kind {
        out.push_str(&format!(" type=\"{kind}\""));
    }
    if smooth {
        out.push_str(" smooth=\"yes\"");
    }
    out.push_str("/>\n");
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

/// Fills a rune and its layer from a glyph file.
pub fn read(text: &str, rune: &mut Rune, layer: &mut Layer) -> Result<(), String> {
    let root = xml::parse(text)?;
    if root.name != "glyph" {
        return Err(t("The file does not contain a glyph.").to_string());
    }
    if let Some(name) = root
        .attribute("name")
        .filter(|name| !name.trim().is_empty())
    {
        rune.name = name.trim().to_string();
    }
    let mut codes = root
        .all("unicode")
        .filter_map(|element| u32::from_str_radix(element.attribute("hex")?.trim(), 16).ok())
        .filter(|code| char::from_u32(*code).is_some());
    rune.unicode = codes.next();
    for code in codes {
        if Some(code) != rune.unicode && !rune.extra_unicodes.contains(&code) {
            rune.extra_unicodes.push(code);
        }
    }
    crate::glyphsets::assign_unicode_info(rune);
    layer.width = root
        .child("advance")
        .and_then(|advance| advance.number("width"))
        .unwrap_or(0.0)
        .max(0.0);
    rune.note = root
        .child("note")
        .map(|note| note.text.trim().to_string())
        .unwrap_or_default();

    for element in root.all("anchor") {
        if let (Some(x), Some(y)) = (element.number("x"), element.number("y")) {
            add_anchor(layer, element.attribute("name"), P::new(x, y));
        }
    }
    layer.guides = root.all("guideline").filter_map(read_guide).collect();
    for element in root
        .child("outline")
        .map_or(&[][..], |outline| &outline.children)
    {
        match element.name.as_str() {
            "contour" => read_contour(element, layer),
            "component" => {
                let Some(base) = element.attribute("base") else {
                    continue;
                };
                let value = |name, default| element.number(name).unwrap_or(default);
                let mut component = Component::new(base);
                component.transform = Affine {
                    a: value("xScale", 1.0),
                    b: value("xyScale", 0.0),
                    c: value("yxScale", 0.0),
                    d: value("yScale", 1.0),
                    tx: value("xOffset", 0.0),
                    ty: value("yOffset", 0.0),
                };
                layer.shapes.push(Shape::Component { component });
            }
            _ => {}
        }
    }
    if let Some(lib) = root.child("lib").and_then(|lib| lib.children.first()) {
        read_lib(&Plist::from_element(lib)?, rune, layer);
    }
    Ok(())
}

/// Anchors need a unique name inside their layer.
fn add_anchor(layer: &mut Layer, name: Option<&str>, pos: P) {
    let name = match name.map(str::trim) {
        None | Some("") => "anchor",
        Some(name) => name,
    };
    let taken = |name: &str| layer.anchors.iter().any(|anchor| anchor.name == name);
    let name = if taken(name) {
        (2..)
            .map(|number| format!("{name}{number}"))
            .find(|candidate| !taken(candidate))
            .unwrap_or_default()
    } else {
        name.to_string()
    };
    layer.anchors.push(Anchor { name, pos });
}

fn read_guide(element: &Element) -> Option<Guide> {
    let (x, y) = (element.number("x"), element.number("y"));
    let angle = element.number("angle").unwrap_or(0.0);
    let axis = match (x, y) {
        (None, None) => return None,
        (None, Some(_)) => GuideAxis::Horizontal,
        (Some(_), None) => GuideAxis::Vertical,
        _ if angle.rem_euclid(180.0) == 0.0 => GuideAxis::Horizontal,
        _ if angle.rem_euclid(180.0) == 90.0 => GuideAxis::Vertical,
        _ => GuideAxis::Angled,
    };
    Some(Guide {
        pos: P::new(x.unwrap_or(0.0), y.unwrap_or(0.0)),
        angle,
        axis,
        name: element.attribute("name").unwrap_or_default().to_string(),
        global: false,
        locked: false,
    })
}

fn read_contour(element: &Element, layer: &mut Layer) {
    let mut closed = true;
    let points: Vec<StoredPoint> = element
        .all("point")
        .filter_map(|point| {
            let kind = match point.attribute("type") {
                Some("move") => {
                    closed = false;
                    PointKind::Line
                }
                Some("line") => PointKind::Line,
                Some("curve") => PointKind::Curve,
                Some("qcurve") => PointKind::Quadratic,
                _ => PointKind::Control,
            };
            let pos = P::new(point.number("x")?, point.number("y")?);
            Some(StoredPoint::new(
                pos,
                kind,
                point.attribute("smooth") == Some("yes"),
            ))
        })
        .collect();
    // A lone point with a name is how UFO 2 stores anchors.
    let name = element
        .all("point")
        .next()
        .and_then(|point| point.attribute("name"));
    if let ([point], false, Some(name)) = (points.as_slice(), closed, name) {
        if point.kind == PointKind::Line {
            add_anchor(layer, Some(name), point.pos);
            return;
        }
    }
    if let Some(path) = read_points(points, closed) {
        layer.shapes.push(Shape::Path { path });
    }
}

/// The role of a point in a contour as UFO and Glyphs store it: on-curve
/// points name the segment that ends in them, control points precede it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointKind {
    Line,
    Curve,
    Quadratic,
    Control,
}

/// One stored point before it becomes a node. Glyphs 3 keeps two flags beside
/// the segment type that UFO has no place for, so both readers carry them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoredPoint {
    pub pos: P,
    pub kind: PointKind,
    pub smooth: bool,
    pub locked: bool,
    pub orientation: NodeOrientation,
}

impl StoredPoint {
    pub fn new(pos: P, kind: PointKind, smooth: bool) -> Self {
        Self {
            pos,
            kind,
            smooth,
            locked: false,
            orientation: NodeOrientation::Left,
        }
    }
}

/// Turns stored points into a path. Quadratic segments become cubic ones with
/// the same shape. In a closed contour the points form a ring: control points
/// at the start belong to the segment that closes it.
pub fn read_points(mut points: Vec<StoredPoint>, closed: bool) -> Option<RPath> {
    type Kind = PointKind;
    if points.is_empty() {
        return None;
    }
    match points.iter().position(|point| point.kind != Kind::Control) {
        Some(first) => points.rotate_left(first),
        // Only control points: a TrueType contour whose points lie in between.
        None => {
            let middle = points[points.len() - 1].pos.lerp(points[0].pos, 0.5);
            points.insert(0, StoredPoint::new(middle, Kind::Quadratic, true));
        }
    }
    let corner = |point: &StoredPoint| {
        let mut node = Node::corner(point.pos.x, point.pos.y);
        node.smooth = point.smooth;
        node.locked = point.locked;
        node.orientation = point.orientation;
        node
    };
    let mut nodes = vec![corner(&points[0])];
    let mut controls: Vec<P> = Vec::new();
    // The closing segment ends in the first point again.
    let closing = closed.then(|| points[0]);
    let count = points.len();
    for (index, point) in points.into_iter().skip(1).chain(closing).enumerate() {
        if point.kind == Kind::Control {
            controls.push(point.pos);
            continue;
        }
        let last = nodes.len() - 1;
        let is_closing = closed && index + 1 == count;
        let mut end = corner(&point);
        match (point.kind, controls.len()) {
            (Kind::Curve, 2..) => {
                nodes[last].hout = controls[0].sub(nodes[last].pos);
                end.hin = controls[controls.len() - 1].sub(point.pos);
            }
            (Kind::Curve | Kind::Quadratic, 1..) => {
                for (control_index, control) in controls.iter().enumerate() {
                    let start = nodes.len() - 1;
                    let handle = |from: P| control.sub(from).mul(2.0 / 3.0);
                    nodes[start].hout = handle(nodes[start].pos);
                    match controls.get(control_index + 1) {
                        Some(next) => {
                            let middle =
                                StoredPoint::new(control.lerp(*next, 0.5), Kind::Quadratic, true);
                            let mut node = corner(&middle);
                            node.hin = handle(node.pos);
                            nodes.push(node);
                        }
                        None => end.hin = handle(point.pos),
                    }
                }
            }
            _ => {}
        }
        controls.clear();
        if is_closing {
            nodes[0].hin = end.hin;
        } else {
            nodes.push(end);
        }
    }
    (nodes.len() > 1).then(|| RPath::new(nodes, closed))
}

fn read_lib(lib: &Plist, rune: &mut Rune, layer: &mut Layer) {
    if let Some(color) = lib.text_at("public.markColor") {
        rune.color = nearest_color(&color);
    }
    let components: Vec<&mut Component> = layer
        .shapes
        .iter_mut()
        .filter_map(|shape| match shape {
            Shape::Component { component } => Some(component),
            Shape::Path { .. } => None,
        })
        .collect();
    for (index, component) in components.into_iter().enumerate() {
        let data = lib
            .get(COMPONENTS_KEY)
            .map_or(&[][..], Plist::items)
            .iter()
            .find(|data| data.number_at("index") == Some(index as f64));
        let Some(data) = data else {
            continue;
        };
        let key = data.text_at("semantic").unwrap_or_default();
        component.semantic = ComponentSemantic::ALL
            .into_iter()
            .find(|semantic| semantic.key() == key)
            .unwrap_or_default();
        component.anchor = data.text_at("anchor").unwrap_or_default();
        component.parent_anchor = data.text_at("parentAnchor").unwrap_or_default();
        let transform: Vec<f64> = data
            .get("transform")
            .map_or(&[][..], Plist::items)
            .iter()
            .filter_map(Plist::number)
            .collect();
        if let [a, b, c, d, tx, ty] = transform[..] {
            component.transform = Affine { a, b, c, d, tx, ty };
        }
    }
    // The flags below count the nodes of the contours without serifs.
    restore_serifs(lib.get(SERIFS_KEY).map_or(&[][..], Plist::items), layer);
    let entries = lib.get(NODE_FLAGS_KEY).map_or(&[][..], Plist::items);
    if !entries.is_empty() {
        let mut paths: Vec<&mut RPath> = layer
            .shapes
            .iter_mut()
            .filter_map(|shape| match shape {
                Shape::Path { path } => Some(path),
                Shape::Component { .. } => None,
            })
            .collect();
        for entry in entries {
            let Some(path_index) = entry.number_at("path").filter(|index| *index >= 0.0) else {
                continue;
            };
            let Some(path) = paths.get_mut(path_index as usize) else {
                continue;
            };
            // A contour that lost nodes on the way must not take foreign flags.
            if entry.number_at("count") != Some(path.nodes.len() as f64) {
                continue;
            }
            for data in entry.get("nodes").map_or(&[][..], Plist::items) {
                let Some(index) = data.number_at("index").filter(|index| *index >= 0.0) else {
                    continue;
                };
                let Some(node) = path.nodes.get_mut(index as usize) else {
                    continue;
                };
                node.locked = matches!(data.get("locked"), Some(Plist::Bool(true)));
                node.orientation = data
                    .text_at("orientation")
                    .and_then(|key| NodeOrientation::from_key(&key))
                    .unwrap_or(NodeOrientation::Left);
            }
        }
    }
    let Some(data) = lib.get(RUNE_KEY) else {
        return;
    };
    if let Some(key) = data.text_at("category") {
        if let Some(category) = Category::ALL
            .into_iter()
            .find(|category| category.key() == key)
        {
            rune.category = category;
        }
    }
    let read = |key: &str, target: &mut String| {
        if let Some(text) = data.text_at(key) {
            *target = text;
        }
    };
    read("script", &mut rune.script);
    read("subCategory", &mut rune.sub_category);
    read("widthKey", &mut rune.width_key);
    read("lsbKey", &mut rune.lsb_key);
    read("rsbKey", &mut rune.rsb_key);
    let tags = data.get("tags").map_or(&[][..], Plist::items);
    rune.tags = tags
        .iter()
        .filter_map(Plist::text)
        .map(str::to_string)
        .collect();
    let names = data.get("altNames").map_or(&[][..], Plist::items);
    rune.alt_names = names
        .iter()
        .filter_map(Plist::text)
        .map(str::to_string)
        .collect();
}

/// Labels of other programs take the most similar colour.
fn nearest_color(text: &str) -> RuneColor {
    let parts: Vec<f64> = text
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    let [r, g, b, ..] = parts[..] else {
        return RuneColor::None;
    };
    let distance = |color: &RuneColor| {
        color.rgb().map_or(f64::INFINITY, |rgb| {
            [r, g, b]
                .iter()
                .zip(rgb)
                .map(|(a, b)| (a - f64::from(b) / 255.0).powi(2))
                .sum()
        })
    };
    RuneColor::ALL
        .into_iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .unwrap_or(RuneColor::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> (Rune, Layer) {
        let mut rune = Rune::new(1, "fallback", None);
        let mut layer = Layer::new_master(2, "Regular", 0, 0.0);
        read(
            &format!("<glyph name='x' format='2'>{body}</glyph>"),
            &mut rune,
            &mut layer,
        )
        .unwrap();
        (rune, layer)
    }

    fn path(layer: &Layer) -> &RPath {
        match &layer.shapes[0] {
            Shape::Path { path } => path,
            Shape::Component { .. } => panic!("path expected"),
        }
    }

    #[test]
    fn closed_contours_name_the_type_of_every_segment() {
        let mut half = RPath::new(
            vec![
                Node::curve(P::new(0.0, 0.0), P::new(0.0, 55.0), P::ZERO),
                Node::corner(100.0, 0.0),
                Node::curve(P::new(50.0, 100.0), P::new(27.0, 0.0), P::new(-27.0, 0.0)),
            ],
            true,
        );
        half.nodes[1].hout = P::new(0.0, 55.0);
        let text = contour(&half);
        let kinds: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("<point"))
            .map(|line| {
                line.split("type=\"")
                    .nth(1)
                    .map_or("", |rest| rest.split('"').next().unwrap())
            })
            .collect();
        assert_eq!(kinds, ["curve", "line", "", "", "curve", "", ""]);
        let (_, layer) = parse(&format!("<outline>{text}</outline>"));
        assert_eq!(*path(&layer), half);
    }

    #[test]
    fn node_flags_skip_paths_that_write_no_contour() {
        let font = crate::testfont::build_test_font();
        let rune = font.runes[0].clone();
        let mut layer = rune.layers[0].clone();
        let square = |x: f64| RPath::rectangle(x, 0.0, 100.0, 100.0);
        let mut flagged = square(200.0);
        flagged.nodes[2].locked = true;
        flagged.nodes[3].orientation = NodeOrientation::Center;
        // An empty path in front writes no contour. Without skipping it the
        // flags would name the third contour and land on the plain square
        // there, which has the same number of nodes.
        layer.shapes = vec![
            Shape::Path {
                path: RPath::new(Vec::new(), true),
            },
            Shape::Path { path: square(0.0) },
            Shape::Path { path: flagged },
            Shape::Path {
                path: square(400.0),
            },
        ];
        layer.visible = true;
        let text = write(&font, &rune, &layer, layer.master);
        let mut back_rune = Rune::new(1, "fallback", None);
        let mut back = Layer::new_master(2, "Regular", 0, 0.0);
        read(&text, &mut back_rune, &mut back).unwrap();
        let paths: Vec<&RPath> = back
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Path { path } => Some(path),
                Shape::Component { .. } => None,
            })
            .collect();
        assert_eq!(paths.len(), 3, "{text}");
        for plain in [paths[0], paths[2]] {
            assert!(
                plain
                    .nodes
                    .iter()
                    .all(|node| !node.locked && node.orientation.is_left()),
                "{text}"
            );
        }
        assert_eq!(
            paths[1].nodes.iter().filter(|node| node.locked).count(),
            1,
            "{text}"
        );
        assert_eq!(
            paths[1]
                .nodes
                .iter()
                .filter(|node| node.orientation == NodeOrientation::Center)
                .count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn quadratic_contours_become_cubic_ones_with_the_same_shape() {
        // The point at 100,100 is implied between two control points.
        let (_, layer) = parse(
            "<outline><contour><point x='0' y='0' type='qcurve'/><point x='0' y='100'/>\
             <point x='200' y='100'/><point x='200' y='0' type='qcurve'/></contour></outline>",
        );
        let curve = path(&layer);
        assert_eq!(curve.nodes.len(), 3);
        assert_eq!(curve.nodes[1].pos, P::new(100.0, 100.0));
        let (low, high) = curve.bbox().unwrap();
        assert!((high.y - 100.0).abs() < 1e-6 && low.x.abs() < 1e-6);
        let (_, layer) = parse(
            "<outline><contour><point x='0' y='0'/><point x='100' y='0'/><point x='100' y='100'/>\
             <point x='0' y='100'/></contour></outline>",
        );
        assert_eq!(
            path(&layer).nodes.len(),
            4,
            "four points between the corners"
        );
        assert!(path(&layer).closed);
    }

    #[test]
    fn anchors_guides_and_codes_are_read() {
        let (rune, layer) = parse(
            "<advance width='512.5'/><unicode hex='0041'/><unicode hex='0391'/>\
             <anchor x='1' y='2' name='top'/><anchor x='3' y='4' name='top'/><anchor x='5' y='6'/>\
             <guideline y='300' name='bar'/><guideline x='10' y='20' angle='45'/>\
             <outline><contour><point x='7' y='8' type='move' name='bottom'/></contour></outline>",
        );
        assert_eq!(
            (rune.unicode, rune.extra_unicodes.as_slice()),
            (Some(0x41), &[0x391][..])
        );
        assert_eq!(
            (rune.category, rune.script.as_str()),
            (Category::Letter, "Latin")
        );
        assert_eq!(layer.width, 512.5);
        let names: Vec<&str> = layer
            .anchors
            .iter()
            .map(|anchor| anchor.name.as_str())
            .collect();
        assert_eq!(names, ["top", "top2", "anchor", "bottom"]);
        assert_eq!(layer.guides[0].axis, GuideAxis::Horizontal);
        assert_eq!(layer.guides[1].axis, GuideAxis::Angled);
        assert!(layer.shapes.is_empty());
    }

    #[test]
    fn foreign_label_colors_take_the_nearest_one() {
        assert_eq!(nearest_color("1,0.1,0.1,1"), RuneColor::Red);
        assert_eq!(nearest_color("0.2, 0.5, 0.9, 1"), RuneColor::Blue);
        assert_eq!(nearest_color("red"), RuneColor::None);
    }
}
