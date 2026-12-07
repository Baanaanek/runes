use std::path::PathBuf;

use super::*;
use crate::i18n::t;
use crate::model::{Node, NodeOrientation};

/// A Glyphs 3 source with two masters on a weight axis that has an "Axis
/// Location" mapping, brace, bracket and backup layers, every kind of path and
/// a rotated, mirrored component.
const GLYPHS_3: &str = r##"{
.appVersion = "3260";
.formatVersion = 3;
axes = (
{
name = Weight;
tag = wght;
}
);
classes = (
{
code = "A
O";
name = Upper;
}
);
date = "2024-03-05 10:20:30 +0000";
familyName = "Test \"Sans\" \U00C4";
featurePrefixes = (
{
code = "languagesystem DFLT dflt;\012languagesystem latn dflt;";
name = Languagesystems;
}
);
features = (
{
code = "sub A by Aacute;";
tag = salt;
},
{
automatic = 1;
code = "sub f i by f_i;";
tag = liga;
},
{
code = "sub b by b.alt;";
disabled = 1;
tag = ss01;
}
);
fontMaster = (
{
axesValues = (
100
);
customParameters = (
{
name = "Axis Location";
value = (
{
Axis = Weight;
Location = 300;
}
);
},
{
name = typoAscender;
value = 900;
}
);
id = m01;
metricValues = (
{
over = 16;
pos = 810;
},
{
over = 16;
pos = 690;
},
{
over = 10;
pos = 480;
},
{
over = -16;
},
{
over = -16;
pos = -210;
},
{
pos = 5;
}
);
name = Light;
},
{
axesValues = (
200
);
customParameters = (
{
name = "Axis Location";
value = (
{
Axis = Weight;
Location = 700;
}
);
}
);
id = m02;
metricValues = (
{
pos = 820;
},
{
pos = 700;
},
{
pos = 500;
},
{
},
{
pos = -220;
},
{
}
);
name = Bold;
}
);
glyphs = (
{
glyphname = A;
kernLeft = A;
kernRight = A;
layers = (
{
anchors = (
{
name = top;
pos = (250,700);
},
{
name = bottom;
}
);
layerId = m01;
shapes = (
{
closed = 1;
nodes = (
(450,0,l),
(250,700,l),
(50,0,l)
);
}
);
width = 500;
},
{
layerId = m02;
shapes = (
{
closed = 1;
nodes = (
(480,0,l),
(250,720,l),
(20,0,l)
);
}
);
width = 540;
},
{
associatedMasterId = m01;
attr = {
coordinates = (
150
);
};
layerId = "5F0D-BRACE";
name = "{150}";
shapes = (
{
closed = 1;
nodes = (
(465,0,l),
(250,710,l),
(35,0,l)
);
}
);
width = 550;
},
{
associatedMasterId = m01;
attr = {
axisRules = (
{
min = 175;
}
);
};
layerId = "5F0D-ALT-1";
name = "Alternate";
shapes = (
{
closed = 1;
nodes = (
(450,0,l),
(450,700,l),
(50,700,l),
(50,0,l)
);
}
);
width = 500;
},
{
associatedMasterId = m02;
attr = {
axisRules = (
{
min = 175;
}
);
};
layerId = "5F0D-ALT-2";
name = "Alternate";
shapes = (
{
closed = 1;
nodes = (
(480,0,l),
(480,720,l),
(20,720,l),
(20,0,l)
);
}
);
width = 540;
},
{
associatedMasterId = m02;
layerId = "5F0D-OLD";
name = "Mar 5 24 at 10:00";
width = 610;
},
{
associatedMasterId = gone;
layerId = "5F0D-ORPHAN";
width = 1;
}
);
unicode = (
65,
913
);
},
{
altNames = (
Oh,
O
);
glyphname = O;
kernLeft = O;
layers = (
{
layerId = m01;
shapes = (
{
closed = 1;
nodes = (
(450,460.457,o),
(360.457,550,o),
(250,550,cs),
(139.543,550,o),
(50,460.457,o),
(50,350,cs),
(50,239.543,o),
(139.543,150,o),
(250,150,cs),
(360.457,150,o),
(450,239.543,o),
(450,350,cs)
);
},
{
closed = 1;
nodes = (
(200,400,l),
(300,400,l),
(300,300,l),
(200,300,l)
);
}
);
width = 500;
}
);
unicode = 79;
},
{
glyphname = Aacute;
layers = (
{
layerId = m01;
shapes = (
{
ref = A;
},
{
angle = 90;
pos = (150,500);
ref = acutecomb;
scale = (2,1);
},
{
ref = acutecomb;
transform = (1,0,0.25,1,10,20);
}
);
width = 500;
}
);
unicode = 193;
},
{
category = Mark;
glyphname = acutecomb;
layers = (
{
layerId = m01;
width = 0;
}
);
subCategory = Nonspacing;
},
{
glyphname = q.quadratic;
layers = (
{
layerId = m01;
shapes = (
{
closed = 1;
nodes = (
(100,0,o),
(100,100,q),
(0,100,o),
(0,0,q)
);
}
);
width = 100;
}
);
},
{
glyphname = arc;
layers = (
{
layerId = m01;
shapes = (
{
closed = 0;
nodes = (
(0,0,l),
(100,50,o),
(200,50,o),
(300,0,c)
);
}
);
width = 300;
}
);
},
{
color = 4;
export = 0;
glyphname = a.alt;
metricLeft = "=A+10";
metricRight = "=|A";
production = uni0061.alt;
note = "First line\012second \"line\"";
},
{
glyphname = A;
unicode = 66;
}
);
instances = (
{
axesValues = (
150
);
name = Regular;
},
{
axesValues = (
200
);
exports = 0;
isBold = 1;
linkStyle = Regular;
name = Bold;
},
{
name = "Test VF";
type = variable;
}
);
kerningLTR = {
m01 = {
"@MMK_L_A" = {
"@MMK_R_O" = -30;
O = -40;
};
T = {
"@MMK_R_O" = -50;
};
};
m02 = {
"@MMK_L_A" = {
"@MMK_R_O" = -60;
};
};
};
metrics = (
{
type = ascender;
},
{
type = "cap height";
},
{
type = "x-height";
},
{
type = baseline;
},
{
type = descender;
},
{
type = "italic angle";
},
{
filter = "subCategory == \"Smallcaps\"";
type = "x-height";
}
);
properties = (
{
key = designers;
values = (
{
language = DEU;
value = "Jemand";
},
{
language = dflt;
value = "Somebody";
}
);
},
{
key = copyrights;
values = (
{
language = dflt;
value = "\U00A9 2024 Somebody";
}
);
},
{
key = manufacturerURL;
value = "https://example.com";
},
{
key = vendorID;
value = TEST;
}
);
unitsPerEm = 1000;
versionMajor = 2;
versionMinor = 5;
}
"##;

/// The same kind of source in the format of Glyphs 2, without "Axis Location"
/// and with the default weight and width axes.
const GLYPHS_2: &str = r##"{
.appVersion = "1342";
classes = (
{
code = "A V";
name = Diagonals;
}
);
copyright = "Copyright \\ Somebody";
customParameters = (
{
name = license;
value = "OFL";
},
{
name = vendorID;
value = ABCD;
},
{
name = fsType;
value = (
3
);
},
{
name = typoLineGap;
value = 200;
}
);
designer = "Gr\U00FC\U00DFe";
designerURL = "https://example.org";
familyName = "Old Style";
features = (
{
code = "sub A by Adieresis;";
name = salt;
}
);
fontMaster = (
{
ascender = 760;
capHeight = 700;
customParameters = (
{
name = typoLineGap;
value = 100;
}
);
descender = -240;
id = "MASTER-1";
weightValue = 400;
xHeight = 520;
},
{
ascender = 780;
capHeight = 710;
descender = -250;
id = "MASTER-2";
italicAngle = 12;
weight = Bold;
weightValue = 700;
xHeight = 530;
}
);
glyphs = (
{
glyphname = A;
layers = (
{
anchors = (
{
name = top;
position = "{250, 700}";
}
);
layerId = "MASTER-1";
paths = (
{
closed = 1;
nodes = (
"450 0 LINE",
"250 700 LINE",
"50 0 LINE"
);
}
);
width = 500;
},
{
layerId = "MASTER-2";
paths = (
{
closed = 1;
nodes = (
"480 0 LINE",
"250 720 LINE",
"20 0 LINE"
);
}
);
width = 540;
},
{
associatedMasterId = "MASTER-2";
layerId = "B1A2-BRACE";
name = "{550}";
paths = (
{
closed = 1;
nodes = (
"465 0 LINE",
"250 710 LINE",
"35 0 LINE"
);
}
);
width = 520;
},
{
associatedMasterId = "MASTER-1";
layerId = "B1A2-ALT";
name = "Square [600]";
width = 500;
},
{
associatedMasterId = "MASTER-1";
layerId = "B1A2-LOW";
name = "Narrow ]500]";
width = 500;
}
);
rightKerningGroup = A;
unicode = 0041;
},
{
glyphname = O;
layers = (
{
layerId = "MASTER-1";
paths = (
{
closed = 1;
nodes = (
"450 460.457 OFFCURVE",
"360.457 550 OFFCURVE",
"250 550 CURVE SMOOTH",
"139.543 550 OFFCURVE",
"50 460.457 OFFCURVE",
"50 350 CURVE SMOOTH",
"50 239.543 OFFCURVE",
"139.543 150 OFFCURVE",
"250 150 CURVE SMOOTH",
"360.457 150 OFFCURVE",
"450 239.543 OFFCURVE",
"450 350 CURVE SMOOTH"
);
},
{
closed = 0;
nodes = (
"0 0 LINE",
"100 100 LINE"
);
},
{
closed = 1;
nodes = (
"100 0 OFFCURVE",
"100 100 OFFCURVE",
"0 100 QCURVE",
"0 0 LINE"
);
}
);
width = 500;
}
);
unicode = "004F,00D8";
},
{
glyphname = Adieresis;
category = Letter;
subCategory = Uppercase;
layers = (
{
components = (
{
name = A;
},
{
name = dieresiscomb;
transform = "{1, 0, 0.2, 1, 10, 20}";
}
);
layerId = "MASTER-1";
width = 500;
}
);
unicode = 00C4;
},
{
glyphname = V;
leftKerningGroup = V;
leftMetricsKey = A;
widthMetricsKey = "=A";
unicode = 0056;
},
{
category = Mark;
glyphname = dieresiscomb;
subCategory = Nonspacing;
unicode = 0308;
},
{
category = Icon;
glyphname = heart;
unicode = 2665;
}
);
instances = (
{
interpolationWeight = 550;
isItalic = 1;
name = Medium;
}
);
kerning = {
"MASTER-1" = {
"@MMK_L_A" = {
"@MMK_R_V" = -70;
V = -80;
};
};
"MASTER-2" = {
"@MMK_L_A" = {
"@MMK_R_V" = -90;
};
};
};
unitsPerEm = 2048;
versionMajor = 1;
versionMinor = 2;
}
"##;

fn import_text(text: &str) -> Font {
    from_plist(&plist::parse(text).unwrap(), "Fallback").unwrap()
}

fn import_text_reporting(text: &str) -> (Font, Vec<String>) {
    from_plist_reporting(&plist::parse(text).unwrap(), "Fallback").unwrap()
}

/// Inserts a `kerningVertical` table into a Glyphs 3 test source.
fn with_vertical(text: &str, vertical: &str) -> String {
    text.replace(
        "unitsPerEm = 1000;",
        &format!("kerningVertical = {{\r\n{vertical}\r\n}};\r\nunitsPerEm = 1000;"),
    )
}

fn rune<'a>(font: &'a Font, name: &str) -> &'a Rune {
    font.rune_by_name(name)
        .unwrap_or_else(|| panic!("{name} is missing"))
}

fn paths(layer: &Layer) -> Vec<&RPath> {
    layer
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path { path } => Some(path),
            Shape::Component { .. } => None,
        })
        .collect()
}

fn components(layer: &Layer) -> Vec<&Component> {
    layer
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Component { component } => Some(component),
            Shape::Path { .. } => None,
        })
        .collect()
}

fn positions(path: &RPath) -> Vec<(f64, f64)> {
    path.nodes
        .iter()
        .map(|node| (node.pos.x, node.pos.y))
        .collect()
}

fn close(a: P, b: P) -> bool {
    a.dist(b) < 1e-3
}

fn special<'a>(rune: &'a Rune, kind: LayerKind) -> Vec<&'a Layer> {
    rune.layers
        .iter()
        .filter(|layer| layer.kind == kind)
        .collect()
}

/// The circle of O: four smooth nodes, counter-clockwise like every outer
/// contour, starting on the node that Glyphs stores last.
fn assert_circle(path: &RPath) {
    assert!(path.closed);
    assert_eq!(
        positions(path),
        [
            (450.0, 350.0),
            (250.0, 550.0),
            (50.0, 350.0),
            (250.0, 150.0)
        ]
    );
    assert!(path.nodes.iter().all(|node| node.smooth));
    // The handles of the closing curve end up on the first node.
    assert!(close(path.nodes[0].hin, P::new(0.0, -110.457)));
    assert!(close(path.nodes[0].hout, P::new(0.0, 110.457)));
    assert!(close(path.nodes[3].hout, P::new(110.457, 0.0)));
    let circle = std::f64::consts::PI * 200.0 * 200.0;
    let area = path.signed_area();
    assert!(area > 0.0, "outer contours run counter-clockwise");
    assert!((area - circle).abs() < circle * 0.001, "{area} ≠ {circle}");
}

#[test]
fn glyphs_3_font_info_and_masters() {
    let font = import_text(GLYPHS_3);
    assert_eq!(font.family_name, "Test \"Sans\" Ä");
    assert_eq!(font.units_per_em, 1000.0);
    assert_eq!((font.version_major, font.version_minor), (2, 5));
    assert_eq!(font.designer, "Somebody");
    assert_eq!(font.copyright, "© 2024 Somebody");
    assert_eq!(font.creation_date, "2024-03-05");
    let parameter = |name: &str| {
        font.custom_parameters
            .iter()
            .find(|parameter| parameter.name == name)
            .map(|parameter| parameter.value.as_str())
    };
    assert_eq!(parameter("vendorURL"), Some("https://example.com"));
    assert_eq!(parameter("vendorID"), Some("TEST"));
    assert_eq!(parameter("typoAscender"), Some("900"));

    assert!(font.axes.weight && !font.axes.width && font.axes.custom.is_empty());
    let names: Vec<&str> = font
        .masters
        .iter()
        .map(|master| master.name.as_str())
        .collect();
    assert_eq!(names, ["Light", "Bold"]);
    assert_eq!(
        font.master_order,
        font.masters
            .iter()
            .map(|master| master.id)
            .collect::<Vec<_>>()
    );
    // "Axis Location" turns the design coordinates 100 and 200 into weights.
    let light = &font.masters[0];
    assert_eq!((light.weight, light.width), (300.0, 100.0));
    assert_eq!(
        (
            light.ascender,
            light.cap_height,
            light.x_height,
            light.descender,
            light.italic_angle
        ),
        (810.0, 690.0, 480.0, -210.0, 5.0)
    );
    let bold = &font.masters[1];
    assert_eq!(bold.weight, 700.0);
    assert_eq!(
        (
            bold.ascender,
            bold.cap_height,
            bold.x_height,
            bold.descender,
            bold.italic_angle
        ),
        (820.0, 700.0, 500.0, -220.0, 0.0)
    );

    // Variable instances are not styles; the others keep their settings.
    assert_eq!(font.instances.len(), 2);
    let regular = &font.instances[0];
    assert_eq!(
        (regular.name.as_str(), regular.weight, regular.active),
        ("Regular", 500.0, true)
    );
    let instance = &font.instances[1];
    assert_eq!((instance.name.as_str(), instance.weight), ("Bold", 700.0));
    assert!(!instance.active && instance.is_bold && !instance.is_italic);
    assert_eq!(instance.link_style, "Regular");
}

#[test]
fn glyphs_3_glyphs_and_layers() {
    let font = import_text(GLYPHS_3);
    let names: Vec<&str> = font.runes.iter().map(|rune| rune.name.as_str()).collect();
    // The second glyph named A is a damaged duplicate and is left out.
    assert_eq!(
        names,
        [
            "A",
            "O",
            "Aacute",
            "acutecomb",
            "q.quadratic",
            "arc",
            "a.alt"
        ]
    );

    let a = rune(&font, "A");
    assert_eq!(
        (a.unicode, a.extra_unicodes.as_slice()),
        (Some(65), &[913][..])
    );
    // Other names come along; the glyph's own name is not one of them.
    assert_eq!(rune(&font, "O").alt_names, ["Oh"]);
    assert_eq!(a.category, Category::Letter);
    assert!(a.export);
    let master = a.master_layer(0).unwrap();
    assert_eq!((master.name.as_str(), master.width), ("Light", 500.0));
    assert_eq!(
        master.anchors,
        [
            Anchor {
                name: "top".to_string(),
                pos: P::new(250.0, 700.0)
            },
            Anchor {
                name: "bottom".to_string(),
                pos: P::ZERO
            },
        ]
    );
    assert_eq!(
        positions(paths(master)[0]),
        [(50.0, 0.0), (450.0, 0.0), (250.0, 700.0)]
    );
    assert_eq!(a.master_layer(1).unwrap().width, 540.0);

    let brace = special(a, LayerKind::Intermediate);
    assert_eq!(brace.len(), 1);
    assert_eq!(
        (brace[0].condition.as_str(), brace[0].name.as_str()),
        ("{500}", "{500}")
    );
    assert_eq!(
        (brace[0].master, brace[0].associated_master, brace[0].width),
        (0, Some(0), 550.0)
    );
    let alternates = special(a, LayerKind::Alternate);
    assert_eq!(alternates.len(), 2);
    for (master, layer) in alternates.iter().enumerate() {
        assert_eq!(layer.condition, "[wght>=600]");
        assert_eq!(
            (layer.master, layer.associated_master),
            (master, Some(master))
        );
        assert_eq!(paths(layer)[0].nodes.len(), 4);
    }
    assert_eq!(alternates[0].name, "Light [wght>=600]");
    let backup = special(a, LayerKind::Backup);
    assert_eq!(backup.len(), 1, "the layer of an unknown master is dropped");
    assert_eq!(
        (backup[0].name.as_str(), backup[0].master, backup[0].width),
        ("Mar 5 24 at 10:00", 1, 610.0)
    );

    // The layers work in the design space of Runes.
    let space = font.design_space().unwrap();
    let at = |weight: f64| font.layer_at(&space, a, &[weight]).unwrap();
    assert_eq!(at(500.0).width, 550.0);
    assert_eq!(paths(&at(400.0))[0].nodes.len(), 3);
    assert_eq!(paths(&at(650.0))[0].nodes.len(), 4);

    let o = rune(&font, "O");
    assert_eq!(o.right_group, "O");
    let contours = paths(o.master_layer(0).unwrap());
    assert_circle(contours[0]);
    assert!(
        (contours[1].signed_area() + 10_000.0).abs() < 1e-9,
        "the counter runs clockwise"
    );
    // Runes adds the master layers that the source does not have.
    assert!(o.master_layer(1).unwrap().shapes.is_empty());

    let quadratic = paths(rune(&font, "q.quadratic").master_layer(0).unwrap())[0];
    assert_eq!(positions(quadratic), [(0.0, 0.0), (100.0, 100.0)]);
    assert!(close(quadratic.nodes[0].hout, P::new(200.0 / 3.0, 0.0)));
    assert!(close(quadratic.nodes[1].hin, P::new(0.0, -200.0 / 3.0)));
    assert!(close(quadratic.nodes[0].hin, P::new(0.0, 200.0 / 3.0)));
    assert!((quadratic.signed_area() - 20_000.0 / 3.0).abs() < 1e-6);

    let arc = paths(rune(&font, "arc").master_layer(0).unwrap())[0];
    assert!(!arc.closed);
    assert_eq!(positions(arc), [(0.0, 0.0), (300.0, 0.0)]);
    assert_eq!(
        (arc.nodes[0].hout, arc.nodes[1].hin),
        (P::new(100.0, 50.0), P::new(-100.0, 50.0))
    );

    let parts = components(rune(&font, "Aacute").master_layer(0).unwrap());
    assert_eq!(parts.len(), 3);
    assert_eq!(
        (parts[0].base.as_str(), parts[0].transform),
        ("A", Affine::IDENTITY)
    );
    // Scaled first, then rotated and moved.
    assert_eq!(parts[1].base, "acutecomb");
    assert_eq!(
        parts[1].transform,
        Affine {
            a: 0.0,
            b: 2.0,
            c: -1.0,
            d: 0.0,
            tx: 150.0,
            ty: 500.0
        }
    );
    assert_eq!(
        parts[2].transform,
        Affine {
            a: 1.0,
            b: 0.0,
            c: 0.25,
            d: 1.0,
            tx: 10.0,
            ty: 20.0
        }
    );

    let mark = rune(&font, "acutecomb");
    assert_eq!(
        (mark.category, mark.sub_category.as_str()),
        (Category::Mark, "Nonspacing")
    );
    let alt = rune(&font, "a.alt");
    assert!(!alt.export);
    assert_eq!(alt.color, RuneColor::Green);
    assert_eq!(alt.production_name, "uni0061.alt");
    assert_eq!(alt.note, "First line\nsecond \"line\"");
    assert_eq!((alt.lsb_key.as_str(), alt.rsb_key.as_str()), ("=A+10", ""));
    // A glyph without layers gets empty ones with the default width.
    assert_eq!(alt.layers.len(), 2);
}

#[test]
fn glyphs_3_kerning_and_features() {
    let font = import_text(GLYPHS_3);
    let a = rune(&font, "A");
    // kernRight is the side that faces the next glyph: A on the left.
    assert_eq!((a.left_group.as_str(), a.right_group.as_str()), ("A", "A"));
    // Only the first master's kerning is kept.
    assert_eq!(font.kerning.len(), 3);
    assert_eq!(
        font.kerning_entry("A", "O", true, true).unwrap().value,
        -30.0
    );
    assert_eq!(
        font.kerning_value("A", "O"),
        -40.0,
        "the exception wins over the groups"
    );
    assert_eq!(font.kerning_value("T", "O"), -50.0);
    assert_eq!(font.kerning_value("O", "A"), 0.0);

    let tags: Vec<&str> = font
        .features
        .iter()
        .map(|feature| feature.tag.as_str())
        .collect();
    assert_eq!(
        tags,
        ["salt", "ss01"],
        "Runes makes the automatic features itself"
    );
    assert_eq!(
        font.features[0].code,
        "languagesystem DFLT dflt;\nlanguagesystem latn dflt;\n\n@Upper = [A O];\n\nfeature salt {\n    sub A by Aacute;\n} salt;"
    );
    assert_eq!(font.features[1].code, "# sub b by b.alt;");
}

#[test]
fn glyphs_2_source() {
    let font = import_text(GLYPHS_2);
    assert_eq!(font.family_name, "Old Style");
    assert_eq!(font.units_per_em, 2048.0);
    assert_eq!((font.version_major, font.version_minor), (1, 2));
    assert_eq!(font.copyright, "Copyright \\ Somebody");
    assert_eq!(font.designer, "Grüße");
    assert_eq!(font.designer_url, "https://example.org");
    assert_eq!(font.license, "OFL");
    assert_eq!(font.creation_date, "");
    let parameters: Vec<(&str, &str)> = font
        .custom_parameters
        .iter()
        .map(|parameter| (parameter.name.as_str(), parameter.value.as_str()))
        .collect();
    // The font's own parameter wins over the one of the first master.
    assert_eq!(
        parameters,
        [
            ("vendorID", "ABCD"),
            ("typoLineGap", "200"),
            ("fsType", "8")
        ]
    );

    assert!(font.axes.weight && font.axes.width);
    let masters: Vec<(&str, f64, f64)> = font
        .masters
        .iter()
        .map(|master| (master.name.as_str(), master.weight, master.width))
        .collect();
    assert_eq!(masters, [("Regular", 400.0, 100.0), ("Bold", 700.0, 100.0)]);
    let bold = &font.masters[1];
    assert_eq!(
        (
            bold.ascender,
            bold.cap_height,
            bold.x_height,
            bold.descender
        ),
        (780.0, 710.0, 530.0, -250.0)
    );
    assert_eq!(bold.italic_angle, 12.0);
    assert_eq!(font.instances.len(), 1);
    assert_eq!(
        (font.instances[0].weight, font.instances[0].is_italic),
        (550.0, true)
    );

    let a = rune(&font, "A");
    assert_eq!(a.unicode, Some(0x41));
    assert_eq!(
        a.master_layer(0).unwrap().anchors[0].pos,
        P::new(250.0, 700.0)
    );
    let brace = special(a, LayerKind::Intermediate);
    assert_eq!(
        (brace[0].condition.as_str(), brace[0].master, brace[0].width),
        ("{550}", 1, 520.0)
    );
    let conditions: Vec<&str> = special(a, LayerKind::Alternate)
        .iter()
        .map(|layer| layer.condition.as_str())
        .collect();
    assert_eq!(conditions, ["[wght>=600]", "[wght<500]"]);

    let o = rune(&font, "O");
    assert_eq!(
        (o.unicode, o.extra_unicodes.as_slice()),
        (Some(0x4F), &[0xD8][..])
    );
    let contours = paths(o.master_layer(0).unwrap());
    assert_circle(contours[0]);
    assert!(!contours[1].closed);
    assert_eq!(positions(contours[1]), [(0.0, 0.0), (100.0, 100.0)]);
    // Two control points in a row have an implied on-curve point between them.
    let quadratic = contours[2];
    assert_eq!(
        positions(quadratic),
        [(0.0, 0.0), (100.0, 50.0), (0.0, 100.0)]
    );
    let expected = [
        Node {
            pos: P::new(0.0, 0.0),
            hin: P::ZERO,
            hout: P::new(200.0 / 3.0, 0.0),
            smooth: false,
            ..Node::corner(0.0, 0.0)
        },
        Node {
            pos: P::new(100.0, 50.0),
            hin: P::new(0.0, -100.0 / 3.0),
            hout: P::new(0.0, 100.0 / 3.0),
            smooth: true,
            ..Node::corner(0.0, 0.0)
        },
        Node {
            pos: P::new(0.0, 100.0),
            hin: P::new(200.0 / 3.0, 0.0),
            hout: P::ZERO,
            smooth: false,
            ..Node::corner(0.0, 0.0)
        },
    ];
    for (node, expected) in quadratic.nodes.iter().zip(&expected) {
        assert!(
            close(node.hin, expected.hin) && close(node.hout, expected.hout),
            "{node:?}"
        );
        assert_eq!(node.smooth, expected.smooth);
    }

    let parts = components(rune(&font, "Adieresis").master_layer(0).unwrap());
    assert_eq!(parts[1].base, "dieresiscomb");
    assert_eq!(
        parts[1].transform,
        Affine {
            a: 1.0,
            b: 0.0,
            c: 0.2,
            d: 1.0,
            tx: 10.0,
            ty: 20.0
        }
    );
    let adieresis = rune(&font, "Adieresis");
    assert_eq!(
        (adieresis.category, adieresis.sub_category.as_str()),
        (Category::Letter, "Uppercase")
    );
    // Runes has no category for icons and keeps what Unicode says.
    let mut heart = Rune::new(0, "heart", Some(0x2665));
    crate::glyphsets::assign_unicode_info(&mut heart);
    assert_eq!(rune(&font, "heart").category, heart.category);

    let v = rune(&font, "V");
    assert_eq!((v.left_group.as_str(), v.right_group.as_str()), ("", "V"));
    assert_eq!((v.lsb_key.as_str(), v.width_key.as_str()), ("=A", "=A"));
    assert_eq!(a.left_group, "A");
    assert_eq!(font.kerning.len(), 2);
    assert_eq!(font.kerning_value("A", "V"), -80.0);
    assert_eq!(
        font.kerning_entry("A", "V", true, true).unwrap().value,
        -70.0
    );

    assert_eq!(font.features.len(), 1);
    assert_eq!(
        font.features[0].code,
        "@Diagonals = [A V];\n\nfeature salt {\n    sub A by Adieresis;\n} salt;"
    );
}

#[test]
fn imported_sources_export() {
    for source in [GLYPHS_2, GLYPHS_3] {
        let font = import_text(source);
        crate::opentype::feature_report(&font).unwrap();
        for master in 0..font.masters.len() {
            crate::opentype::build_otf(&font, master).unwrap();
        }
    }
}

#[test]
fn names_of_special_layers() {
    assert_eq!(brace("{600}"), Some(vec![600.0]));
    assert_eq!(brace("Bold {600, 75.5}"), Some(vec![600.0, 75.5]));
    assert_eq!(brace("{bold}"), None);
    assert_eq!(brace("Mar 5"), None);
    assert_eq!(bracket("[600]"), Some(vec![(Some(600.0), None)]));
    assert_eq!(bracket("Alt ]600]"), Some(vec![(None, Some(600.0))]));
    assert_eq!(bracket("[wght>600]"), None);
    assert_eq!(bracket("Copy"), None);
    assert_eq!(metric_key("A"), Some("=A".to_string()));
    assert_eq!(metric_key("=H-20"), Some("=H-20".to_string()));
    assert_eq!(metric_key("=|H"), None);
    assert_eq!(metric_key("=40"), None);
    assert_eq!(metric_key(""), None);
}

#[test]
fn axis_locations_map_between_and_beyond_the_masters() {
    let axis = Axis {
        name: "Weight".to_string(),
        tag: "wght".to_string(),
        mapping: vec![(20.0, 300.0), (100.0, 400.0), (200.0, 800.0)],
    };
    assert_eq!(axis.value(60.0), 350.0);
    assert_eq!(axis.value(150.0), 600.0);
    assert_eq!(axis.value(0.0), 275.0);
    assert_eq!(axis.value(250.0), 1000.0);
    let plain = Axis {
        mapping: Vec::new(),
        ..axis
    };
    assert_eq!(plain.value(1.0 / 3.0), 0.333);
}

#[test]
fn custom_axes_and_their_origin() {
    let font = import_text(
        r#"{
.formatVersion = 3;
axes = ({name = Weight; tag = wght;}, {name = "Optical Size"; tag = opsz;}, {name = Contrast;});
customParameters = ({name = "Variable Font Origin"; value = m2;});
fontMaster = (
{id = m1; name = Text; axesValues = (400, 12, 10);},
{id = m2; name = Display; axesValues = (400, 72, 90);}
);
glyphs = (
{glyphname = x; layers = (
{layerId = m1; width = 500;},
{associatedMasterId = m1; layerId = b; attr = {coordinates = (400, 30, 50);}; width = 510;},
{associatedMasterId = m2; layerId = c; attr = {axisRules = ({min = 300;}, {max = 40;});}; width = 520;}
);}
);
}"#,
    );
    assert!(font.axes.weight && !font.axes.width);
    let axes: Vec<(&str, &str, f64, f64, f64)> = font
        .axes
        .custom
        .iter()
        .map(|axis| {
            (
                axis.tag.as_str(),
                axis.name.as_str(),
                axis.min,
                axis.default,
                axis.max,
            )
        })
        .collect();
    assert_eq!(
        axes,
        [
            ("opsz", "Optical Size", 12.0, 72.0, 72.0),
            ("CONT", "Contrast", 10.0, 90.0, 90.0)
        ]
    );
    assert_eq!(font.masters[0].custom_axis_values, [12.0, 10.0]);
    let x = rune(&font, "x");
    // The weight does not vary, so Runes's design space has two axes.
    assert_eq!(special(x, LayerKind::Intermediate)[0].condition, "{30, 50}");
    // The rule on the weight cannot apply and is left out.
    assert_eq!(special(x, LayerKind::Alternate)[0].condition, "[opsz<40]");
}

#[test]
fn single_masters_keep_special_layers_as_backups() {
    let font = import_text(
        r#"{
fontMaster = ({id = M;});
glyphs = ({glyphname = a; layers = (
{layerId = M; width = 500;},
{associatedMasterId = M; layerId = X; name = "{700}"; width = 600;},
{associatedMasterId = M; layerId = Y; name = "[700]"; width = 600;}
);});
}"#,
    );
    let kinds: Vec<LayerKind> = rune(&font, "a")
        .layers
        .iter()
        .map(|layer| layer.kind)
        .collect();
    assert_eq!(
        kinds,
        [LayerKind::Master, LayerKind::Backup, LayerKind::Backup]
    );
    assert_eq!(font.masters[0].name, "Regular");
    assert_eq!(
        font.masters[0].weight, 100.0,
        "Glyphs 2 starts its weight axis at 100"
    );
}

#[test]
fn broken_sources_are_refused() {
    let error = |text: &str| from_plist(&plist::parse(text).unwrap(), "x").unwrap_err();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    assert_eq!(error("(1, 2)"), "The file is not a Glyphs source.");
    assert_eq!(
        error("{.formatVersion = 4; fontMaster = ({id = m;});}"),
        "Glyphs format 4 is not supported."
    );
    assert_eq!(
        error("{glyphs = ({glyphname = a;});}"),
        "The Glyphs source has no master."
    );
    assert_eq!(
        error("{fontMaster = ({id = m;}); glyphs = ({unicode = 0041;});}"),
        "The Glyphs source contains no glyphs."
    );
    crate::i18n::set_lang(crate::i18n::Lang::De);
}

/// A folder that disappears with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("runes-glyphs-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, text: &str) -> PathBuf {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn files_and_packages_are_read() {
    let folder = Folder::new();
    let file = folder.write("Sample.glyphs", GLYPHS_3);
    let font = import(&file).unwrap();
    assert_eq!(font.runes.len(), 7);

    let broken = folder.write("Broken.glyphs", "{\nfamilyName = \"open;\n}");
    crate::i18n::set_lang(crate::i18n::Lang::En);
    let error = import(&broken).unwrap_err();
    crate::i18n::set_lang(crate::i18n::Lang::De);
    assert!(
        error.contains("Broken.glyphs") && error.contains("Line 2, column 14"),
        "{error}"
    );

    folder.write(
        "Package.glyphspackage/fontinfo.plist",
        "{\n.formatVersion = 3;\nfamilyName = Packed;\nfontMaster = ({id = m01; name = Regular;});\nunitsPerEm = 1000;\n}",
    );
    folder.write("Package.glyphspackage/order.plist", "(\nb,\na\n)");
    folder.write(
        "Package.glyphspackage/glyphs/a.glyph",
        "{\nglyphname = a;\nlayers = ({layerId = m01; width = 510;});\nunicode = 97;\n}",
    );
    folder.write(
        "Package.glyphspackage/glyphs/b.glyph",
        "{\nglyphname = b;\nlayers = ({layerId = m01; width = 520;});\nunicode = 98;\n}",
    );
    folder.write("Package.glyphspackage/UIState.plist", "{}");
    let font = import(&folder.0.join("Package.glyphspackage")).unwrap();
    assert_eq!(font.family_name, "Packed");
    let order: Vec<(&str, Option<u32>, f64)> = font
        .runes
        .iter()
        .map(|rune| (rune.name.as_str(), rune.unicode, rune.base_width(0)))
        .collect();
    assert_eq!(order, [("b", Some(98), 520.0), ("a", Some(97), 510.0)]);
}

/// The same font from glyphsLib's test data, written by Glyphs 2 and by
/// Glyphs 3, must come out the same, and as a clean font.
#[test]
fn real_glyphs_2_and_3_sources_give_the_same_font() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/glyphs");
    let two = import(&data.join("GlyphsUnitTestSans.glyphs")).unwrap();
    let three = import(&data.join("GlyphsUnitTestSans3.glyphs")).unwrap();
    let metrics = |font: &Font| -> Vec<_> {
        font.masters
            .iter()
            .map(|m| {
                (
                    m.name.clone(),
                    m.weight,
                    m.ascender,
                    m.cap_height,
                    m.x_height,
                    m.descender,
                )
            })
            .collect()
    };
    assert_eq!(metrics(&two), metrics(&three));
    assert_eq!(
        metrics(&three)[0],
        ("Light".to_string(), 17.0, 800.0, 700.0, 470.0, -200.0)
    );

    let area = |font: &Font, layer: &Layer, master: usize| -> f64 {
        font.placed_paths(layer, master)
            .iter()
            .map(|placed| placed.path.signed_area())
            .sum()
    };
    let components = |layer: &Layer| {
        layer
            .shapes
            .iter()
            .filter(|shape| matches!(shape, Shape::Component { .. }))
            .count()
    };
    let mut layers = 0;
    // Glyphs 3's copy of the font has no "I".
    for rune in three.runes.iter() {
        let other = two.rune_by_name(&rune.name).unwrap();
        assert_eq!(rune.unicode, other.unicode, "{}", rune.name);
        for master in 0..three.masters.len() {
            let (a, b) = (
                rune.master_layer(master).unwrap(),
                other.master_layer(master).unwrap(),
            );
            assert!(
                (area(&three, a, master) - area(&two, b, master)).abs() < 0.5,
                "{}",
                rune.name
            );
            assert_eq!(
                (a.width, a.anchors.len(), components(a)),
                (b.width, b.anchors.len(), components(b))
            );
            layers += 1;
        }
    }
    assert_eq!(layers, 33);
    for left in &two.runes {
        for right in &two.runes {
            assert_eq!(
                three.kerning_value(&left.name, &right.name),
                two.kerning_value(&left.name, &right.name)
            );
        }
    }
    // The source's kerning names runes this small font lacks; nothing else
    // is wrong with it.
    for font in [&two, &three] {
        let findings = crate::check::check_font(font);
        assert!(
            findings.iter().all(|f| matches!(
                f.check,
                crate::check::Check::UnusedKerning | crate::check::Check::NoSpace
            )),
            "{:?}",
            findings.iter().map(|f| f.check).collect::<Vec<_>>()
        );
        for master in 0..font.masters.len() {
            crate::opentype::build_otf(font, master).unwrap();
        }
    }
}

/// A Glyphs 3 source whose type strings carry every flag of the format, and an
/// outline that changes subpaths with move nodes.
const GLYPHS_3_NODES: &str = r##"{
.formatVersion = 3;
familyName = Nodes;
fontMaster = (
{
id = m01;
name = Regular;
}
);
glyphs = (
{
glyphname = flags;
layers = (
{
layerId = m01;
width = 600;
shapes = (
{
closed = 0;
nodes = (
(10,0,lR),
(110,0,lX),
(120,50,oC),
(110,100,cs),
(10,100,l)
);
}
);
}
);
},
{
glyphname = split;
layers = (
{
layerId = m01;
width = 600;
shapes = (
{
closed = 0;
nodes = (
(0,0,m),
(50,0,l),
(50,50,l),
(0,0,m),
(20,20,lX)
);
}
);
}
);
},
{
glyphname = mixed;
layers = (
{
layerId = m01;
width = 600;
shapes = (
{
closed = 0;
nodes = (
(0,0,l),
(40,0,l)
);
},
{
closed = 0;
nodes = (
(100,0,lRX),
(140,0,l),
(160,0,m)
);
}
);
}
);
}
,
{
glyphname = closedflags;
layers = (
{
layerId = m01;
width = 600;
shapes = (
{
closed = 1;
nodes = (
(0,0,lR),
(100,0,lX),
(50,80,l)
);
}
);
}
);
}
);
unitsPerEm = 1000;
}
"##;

#[test]
fn glyphs_3_node_flags_and_move_nodes_survive_import_and_export() {
    let font = import_text(GLYPHS_3_NODES);

    let flags = rune(&font, "flags").master_layer(0).unwrap();
    let path = paths(flags)[0];
    assert_eq!(
        path.nodes.len(),
        4,
        "a type string with flags loses no node"
    );
    assert_eq!(
        positions(path),
        [(10.0, 0.0), (110.0, 0.0), (110.0, 100.0), (10.0, 100.0)]
    );
    assert_eq!(path.nodes[0].orientation, NodeOrientation::Right);
    assert!(!path.nodes[0].locked, "R is only an orientation");
    assert!(path.nodes[1].locked, "X locks the node");
    assert_eq!(path.nodes[1].orientation, NodeOrientation::Left);
    assert!(path.nodes[2].smooth, "s still marks the node smooth");
    assert!(!path.nodes[2].locked);
    assert!(
        !path.nodes[2].hin.is_zero(),
        "the oC control point is not dropped and still shapes the curve"
    );
    assert_eq!(path.nodes[3].orientation, NodeOrientation::Left);

    let split = rune(&font, "split").master_layer(0).unwrap();
    let parts = paths(split);
    assert_eq!(parts.len(), 2, "a move node starts its own contour");
    assert!(parts.iter().all(|path| !path.closed));
    assert_eq!(positions(parts[0]), [(0.0, 0.0), (50.0, 0.0), (50.0, 50.0)]);
    assert_eq!(positions(parts[1]), [(0.0, 0.0), (20.0, 20.0)]);
    assert!(parts[1].nodes[1].locked);

    // Two contours, the first without flags: a trailing move adds no empty
    // contour, and X combined with R on one node is read together.
    let mixed = rune(&font, "mixed").master_layer(0).unwrap();
    let parts = paths(mixed);
    assert_eq!(parts.len(), 2);
    assert!(
        parts[0]
            .nodes
            .iter()
            .all(|node| !node.locked && node.orientation == NodeOrientation::Left),
        "a contour without flags keeps none"
    );
    assert!(parts[1].nodes[0].locked);
    assert_eq!(parts[1].nodes[0].orientation, NodeOrientation::Right);

    // A closed contour keeps its flags in the order the export writes it.
    let closed = rune(&font, "closedflags").master_layer(0).unwrap();
    let path = paths(closed)[0];
    assert!(path.closed);
    assert_eq!(positions(path), [(50.0, 80.0), (0.0, 0.0), (100.0, 0.0)]);
    assert_eq!(path.nodes[0].orientation, NodeOrientation::Left);
    assert_eq!(path.nodes[1].orientation, NodeOrientation::Right);
    assert!(path.nodes[2].locked);

    // The project format keeps the flags; a file without them stays readable.
    let json = serde_json::to_string(&font).unwrap();
    let back: Font = serde_json::from_str(&json).unwrap();
    let flags = rune(&back, "flags").master_layer(0).unwrap();
    assert_eq!(paths(flags)[0].nodes[0].orientation, NodeOrientation::Right);
    assert!(paths(flags)[0].nodes[1].locked);
    let split = rune(&back, "split").master_layer(0).unwrap();
    assert_eq!(
        paths(split).len(),
        2,
        "the split survives saving and loading"
    );

    // UFO has no node flags, but an open contour starts with a move point, so
    // the split itself survives an export.
    let folder = Folder::new();
    let ufo = crate::ufo::export(&font, &folder.0.join("UFO")).unwrap();
    let mut glyphs: Vec<String> = std::fs::read_dir(ufo.join("glyphs"))
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    glyphs.sort();
    let find = |name: &str| {
        glyphs
            .iter()
            .find(|glyph| glyph.contains(&format!("<glyph name=\"{name}\"")))
            .unwrap_or_else(|| panic!("{name} is missing from the export"))
    };
    assert_eq!(
        find("flags").matches("type=\"").count(),
        4,
        "every on-curve point reaches the export"
    );
    assert_eq!(find("split").matches("type=\"move\"").count(), 2);

    // The private data brings the flags back, so Runes → UFO → Runes keeps
    // them as well.
    let imported = crate::ufo::import(&ufo).unwrap();
    let flags = rune(&imported, "flags").master_layer(0).unwrap();
    assert_eq!(paths(flags)[0].nodes[0].orientation, NodeOrientation::Right);
    assert!(paths(flags)[0].nodes[1].locked);
    let split = rune(&imported, "split").master_layer(0).unwrap();
    assert_eq!(paths(split).len(), 2);
    // Flags are matched to their contour by path index and node count, so the
    // unflagged contour before them keeps none.
    let mixed = rune(&imported, "mixed").master_layer(0).unwrap();
    let parts = paths(mixed);
    assert_eq!(parts.len(), 2);
    assert!(
        parts[0]
            .nodes
            .iter()
            .all(|node| !node.locked && node.orientation == NodeOrientation::Left),
        "flags must not move to an earlier contour"
    );
    assert!(parts[1].nodes[0].locked);
    assert_eq!(parts[1].nodes[0].orientation, NodeOrientation::Right);

    let closed = rune(&imported, "closedflags").master_layer(0).unwrap();
    let path = paths(closed)[0];
    assert!(path.closed, "a closed contour stays closed");
    assert_eq!(path.nodes[1].orientation, NodeOrientation::Right);
    assert!(path.nodes[2].locked);
}

/// A node without flags writes nothing new, and a file from before the flags
/// existed still loads.
#[test]
fn node_flags_are_absent_from_plain_files_and_tolerated_when_missing() {
    let node = Node::corner(1.0, 2.0);
    let text = serde_json::to_string(&node).unwrap();
    assert!(
        !text.contains("locked") && !text.contains("orientation"),
        "default flags stay out of the file: {text}"
    );
    let old = r#"{"pos":{"x":1.0,"y":2.0},"hin":{"x":0.0,"y":0.0},"hout":{"x":0.0,"y":0.0},"smooth":true}"#;
    let back: Node = serde_json::from_str(old).unwrap();
    assert!(!back.locked && back.orientation == NodeOrientation::Left && back.smooth);
    let mut marked = node;
    marked.locked = true;
    marked.orientation = NodeOrientation::Center;
    let text = serde_json::to_string(&marked).unwrap();
    let back: Node = serde_json::from_str(&text).unwrap();
    assert!(
        back.locked && back.orientation == NodeOrientation::Center,
        "{text}"
    );
}

/// Glyphs writes the type first, but the reader must not lose a node when a
/// flag comes before it.
#[test]
fn node_type_and_flags_are_read_in_any_order() {
    let point = node_3(&plist::parse("(200,0,RlX)").unwrap()).unwrap();
    assert!(matches!(point.kind, GlyphsKind::Line));
    assert!(point.locked);
    assert_eq!(point.orientation, NodeOrientation::Right);
}

/// One master with LTR and RTL kerning. The RTL table keeps the logical pair
/// order but swaps the group prefixes, and Arabic and Hebrew glyphs keep the
/// group of their left side in `kernLeft`.
const GLYPHS_3_RTL: &str = r##"{
.appVersion = "3324";
.formatVersion = 3;
familyName = "RTL";
fontMaster = (
{
id = m01;
name = Regular;
}
);
glyphs = (
{
glyphname = A;
kernLeft = A;
kernRight = A;
unicode = 65;
},
{
glyphname = O;
kernLeft = O;
kernRight = O;
unicode = 79;
},
{
glyphname = "hah-ar.init.swsh";
kernRight = "swashRight";
},
{
glyphname = "reh-ar";
unicode = 1585;
},
{
glyphname = "alef-hb";
kernLeft = "leftAlef";
kernRight = "rightAlef";
unicode = 1488;
},
{
glyphname = "bet-hb";
kernLeft = "leftBet";
kernRight = "rightBet";
unicode = 1489;
},
{
glyphname = "he-hb";
unicode = 1492;
},
{
glyphname = "one-ar";
kernLeft = "leftOne";
kernRight = "rightOne";
unicode = 1633;
},
{
glyphname = "tashkeel";
kernLeft = "leftMark";
kernRight = "rightMark";
script = arabic;
},
{
glyphname = "foo-bar";
kernLeft = "leftFoo";
kernRight = "rightFoo";
}
);
kerningLTR = {
m01 = {
"@MMK_L_A" = {
"@MMK_R_O" = -30;
O = -40;
};
};
};
kerningRTL = {
m01 = {
"@MMK_R_A" = {
"@MMK_L_O" = -35;
};
"@MMK_R_leftAlef" = {
"@MMK_L_rightBet" = -20;
he-hb = 4;
};
"@MMK_R_leftBet" = {
"@MMK_L_rightAlef" = 20;
};
reh-ar = {
"@MMK_L_swashRight" = -50;
};
"he-hb" = {
he-hb = -21;
};
};
};
unitsPerEm = 1000;
versionMajor = 1;
versionMinor = 0;
}"##;

#[test]
fn glyphs_3_right_to_left_kerning_is_read() {
    let font = import_text(GLYPHS_3_RTL);
    // LTR kerning is untouched, and an RTL pair with the same names does not
    // replace it.
    assert_eq!(font.kerning.len(), 7);
    assert_eq!(
        font.kerning_entry("A", "O", true, true).unwrap().value,
        -30.0
    );
    assert_eq!(
        font.kerning_value("A", "O"),
        -40.0,
        "the exception wins over the groups"
    );
    // RTL pairs keep their logical order; only the group prefixes are swapped.
    assert_eq!(font.kerning_value("alef-hb", "bet-hb"), -20.0);
    assert_eq!(font.kerning_value("bet-hb", "alef-hb"), 20.0);
    assert_eq!(font.kerning_value("reh-ar", "hah-ar.init.swsh"), -50.0);
    assert_eq!(font.kerning_value("alef-hb", "he-hb"), 4.0);
    assert_eq!(font.kerning_value("he-hb", "he-hb"), -21.0);
    assert_eq!(font.kerning_value("he-hb", "alef-hb"), 0.0);
    // The pair's left group is stored in kernLeft for RTL glyphs.
    let alef = rune(&font, "alef-hb");
    assert_eq!(
        (alef.left_group.as_str(), alef.right_group.as_str()),
        ("leftAlef", "rightAlef")
    );
    let bet = rune(&font, "bet-hb");
    assert_eq!(
        (bet.left_group.as_str(), bet.right_group.as_str()),
        ("leftBet", "rightBet")
    );
    // Arabic-Indic digits are numbers and keep the LTR mapping, even when
    // their name carries the script tag (glyphsLib's rule).
    let one = rune(&font, "one-ar");
    assert_eq!(
        (one.left_group.as_str(), one.right_group.as_str()),
        ("rightOne", "leftOne")
    );
    // A glyph that only names its script needs no suffix and no Unicode value.
    let mark = rune(&font, "tashkeel");
    assert_eq!(
        (mark.left_group.as_str(), mark.right_group.as_str()),
        ("leftMark", "rightMark")
    );
    // A hyphen with any other tag is no RTL hint.
    let foo = rune(&font, "foo-bar");
    assert_eq!(
        (foo.left_group.as_str(), foo.right_group.as_str()),
        ("rightFoo", "leftFoo")
    );
    // Left-to-right glyphs keep their groups as before.
    let a = rune(&font, "A");
    assert_eq!((a.left_group.as_str(), a.right_group.as_str()), ("A", "A"));
}

#[test]
fn vertical_kerning_is_reported_and_left_out() {
    let text = with_vertical(GLYPHS_3_RTL, "m01 = {\r\nA = {\r\nO = -7;\r\n};\r\n};");
    let (font, warnings) = import_text_reporting(&text);
    assert_eq!(warnings.len(), 1, "one notice about the vertical table");
    assert_eq!(
        warnings[0],
        t("Vertical kerning is not supported and was not imported.")
    );
    // The horizontal tables are untouched and no vertical value leaks into
    // the one horizontal kerning table.
    assert_eq!(font.kerning.len(), 7);
    assert_eq!(font.kerning_value("A", "O"), -40.0);
    assert_eq!(font.kerning_value("alef-hb", "bet-hb"), -20.0);
}

#[test]
fn an_empty_vertical_table_is_not_reported() {
    // A table without pairs loses nothing, so there is nothing to report.
    let text = with_vertical(GLYPHS_3_RTL, "m01 = {\r\n};");
    let (font, warnings) = import_text_reporting(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(font.kerning.len(), 7);

    // A source without the table at all is quiet as well.
    let (_, warnings) = import_text_reporting(GLYPHS_3_RTL);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn vertical_kerning_of_any_master_is_reported() {
    // The pairs of a master that the import does not take over are lost too.
    let text = with_vertical(GLYPHS_3_RTL, "m99 = {\r\nA = {\r\nO = -7;\r\n};\r\n};");
    let (_, warnings) = import_text_reporting(&text);
    assert_eq!(warnings.len(), 1);
}

/// Glyphs 2 keeps its horizontal kerning in `kerning`, and vertical kerning in
/// the same `kerningVertical` table.
const GLYPHS_2_VERTICAL: &str = r##"{
.appVersion = "1361";
familyName = "Vertical 2";
fontMaster = (
{
id = "MASTER-1";
name = Regular;
}
);
glyphs = (
{
glyphname = A;
unicode = 65;
},
{
glyphname = V;
unicode = 86;
}
);
kerning = {
"MASTER-1" = {
A = {
V = -50;
};
};
};
kerningVertical = {
"MASTER-1" = {
A = {
V = -9;
};
};
};
unitsPerEm = 1000;
versionMajor = 1;
versionMinor = 0;
}
"##;

#[test]
fn glyphs_2_vertical_kerning_is_reported_and_horizontal_kerning_kept() {
    let (font, warnings) = import_text_reporting(GLYPHS_2_VERTICAL);
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0],
        t("Vertical kerning is not supported and was not imported.")
    );
    // The horizontal value of the same pair is read; the vertical one is not.
    assert_eq!(font.kerning_value("A", "V"), -50.0);
    assert_eq!(font.kerning.len(), 1);
}

/// A Glyphs 3 source whose only kerning table is `kerningRTL`.
const GLYPHS_3_RTL_ONLY: &str = r##"{
.appVersion = "3324";
.formatVersion = 3;
familyName = "RTL Only";
fontMaster = (
{
id = m01;
name = Regular;
}
);
glyphs = (
{
glyphname = A;
kernLeft = A;
kernRight = A;
unicode = 65;
},
{
glyphname = O;
kernLeft = O;
kernRight = O;
unicode = 79;
},
{
glyphname = "hah-ar.init.swsh";
kernRight = "swashRight";
},
{
glyphname = "reh-ar";
unicode = 1585;
},
{
glyphname = "alef-hb";
kernLeft = "leftAlef";
kernRight = "rightAlef";
unicode = 1488;
},
{
glyphname = "bet-hb";
kernLeft = "leftBet";
kernRight = "rightBet";
unicode = 1489;
},
{
glyphname = "he-hb";
unicode = 1492;
}
);
kerningRTL = {
m01 = {
"@MMK_R_A" = {
"@MMK_L_O" = -35;
};
"@MMK_R_leftAlef" = {
"@MMK_L_rightBet" = -20;
};
"reh-ar" = {
"@MMK_L_swashRight" = -50;
};
"he-hb" = {
"he-hb" = -21;
};
};
};
unitsPerEm = 1000;
versionMajor = 1;
versionMinor = 0;
}
"##;

#[test]
fn right_to_left_kerning_alone_is_read() {
    let font = import_text(GLYPHS_3_RTL_ONLY);
    // Four pairs, counted from the source: one group/group, one group/group in
    // Hebrew, one exception/group and one exception/exception.
    assert_eq!(font.kerning.len(), 4);
    assert_eq!(font.kerning_value("A", "O"), -35.0);
    assert_eq!(font.kerning_value("alef-hb", "bet-hb"), -20.0);
    assert_eq!(font.kerning_value("reh-ar", "hah-ar.init.swsh"), -50.0);
    assert_eq!(font.kerning_value("he-hb", "he-hb"), -21.0);
    // The pairs stay in logical order: no value applies the other way round.
    assert_eq!(font.kerning_value("bet-hb", "alef-hb"), 0.0);
    assert_eq!(font.kerning_value("O", "A"), 0.0);
    // Group and exception kind survive the read.
    assert!(font.kerning_entry("A", "O", true, true).is_some());
    assert!(font
        .kerning_entry("reh-ar", "swashRight", false, true)
        .is_some());
}

/// Adds a `kerningLTR` table in front of the RTL one.
fn with_ltr(text: &str, ltr: &str) -> String {
    text.replace(
        "kerningRTL = {",
        &format!("kerningLTR = {{\r\n{ltr}\r\n}};\r\nkerningRTL = {{"),
    )
}

#[test]
fn left_to_right_kerning_wins_over_right_to_left_for_the_same_pair() {
    // Both tables name the same group pair and the same exception. The LTR
    // value is read first, so it stays and the RTL value does not replace it.
    let text = with_ltr(
        GLYPHS_3_RTL_ONLY,
        "m01 = {\r\n\"@MMK_L_A\" = {\r\n\"@MMK_R_O\" = -30;\r\n};\r\nA = {\r\nO = -40;\r\n};\r\n};",
    );
    let font = import_text(&text);
    // Four RTL pairs and two LTR pairs, but the RTL group pair repeats the LTR
    // group pair, so it is not stored a second time.
    assert_eq!(font.kerning.len(), 5, "{:?}", font.kerning);
    assert_eq!(
        font.kerning_entry("A", "O", true, true).unwrap().value,
        -30.0
    );
    assert_eq!(
        font.kerning_entry("A", "O", false, false).unwrap().value,
        -40.0
    );
    assert_eq!(font.kerning_value("A", "O"), -40.0, "the exception wins");
    // The RTL pairs without an LTR twin are still there.
    assert_eq!(font.kerning_value("alef-hb", "bet-hb"), -20.0);
    assert_eq!(font.kerning_value("he-hb", "he-hb"), -21.0);
}

#[test]
fn an_exception_and_a_group_pair_of_the_same_names_stay_separate() {
    // LTR has the exception A/O, RTL the group pair A/O. They are different
    // statements, so both are kept and the exception wins for the glyph pair.
    let text = with_ltr(
        GLYPHS_3_RTL_ONLY,
        "m01 = {\r\nA = {\r\nO = -40;\r\n};\r\n};",
    );
    let font = import_text(&text);
    assert_eq!(font.kerning.len(), 5);
    assert_eq!(
        font.kerning_entry("A", "O", false, false).unwrap().value,
        -40.0
    );
    assert_eq!(
        font.kerning_entry("A", "O", true, true).unwrap().value,
        -35.0
    );
    assert_eq!(font.kerning_value("A", "O"), -40.0);
}

#[test]
fn only_the_first_masters_right_to_left_kerning_is_taken() {
    // Like left-to-right kerning, only the first master has a place in Runes'
    // one table; the others are not read.
    // m01 stays the first master; a second one is appended and the table moved.
    let text = GLYPHS_3_RTL_ONLY.replace(
        "name = Regular;",
        "name = Regular;\n},\n{\nid = m02;\nname = Bold;",
    );
    let text = text.replace("kerningRTL = {\nm01 =", "kerningRTL = {\nm02 =");
    assert!(text.contains("id = m02;") && text.contains("kerningRTL = {\nm02 ="));
    let font = import_text(&text);
    assert_eq!(font.masters.len(), 2, "both masters are read");
    assert!(font.kerning.is_empty(), "{:?}", font.kerning);
}

#[test]
fn a_vertical_pair_with_value_zero_is_reported() {
    // Zero is a real pair ("no kerning here"), not an empty table.
    let text = with_vertical(GLYPHS_3_RTL, "m01 = {\r\nA = {\r\nO = 0;\r\n};\r\n};");
    let (font, warnings) = import_text_reporting(&text);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(font.kerning.len(), 7, "the horizontal table is untouched");
}

#[test]
fn vertical_kerning_in_several_masters_is_reported_once() {
    let text = with_vertical(
        GLYPHS_3_RTL,
        "m01 = {\r\nA = {\r\nO = -7;\r\n};\r\n};\r\nm02 = {\r\nA = {\r\nO = -8;\r\n};\r\n};\r\nm03 = {\r\n};\r\n",
    );
    let (_, warnings) = import_text_reporting(&text);
    assert_eq!(
        warnings.len(),
        1,
        "one notice for the whole import: {warnings:?}"
    );
}

#[test]
fn right_to_left_kerning_survives_json_and_the_ufo_round_trip() {
    let font = import_text(GLYPHS_3_RTL);
    let json = serde_json::to_string(&font).unwrap();
    let copy: Font = serde_json::from_str(&json).unwrap();
    assert_eq!(copy.kerning, font.kerning);
    assert_eq!(copy.kerning_value("reh-ar", "hah-ar.init.swsh"), -50.0);
    assert_eq!(copy.kerning_value("A", "O"), -40.0);

    let folder = std::env::temp_dir().join(format!("runes-rtl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let exported = crate::ufo::export(&font, &folder.join("RTL.ufo")).unwrap();
    // The RTL pair's left side is public.kern1, exactly like glyphsLib maps
    // it (@MMK_R_ on the left key), so no sides are swapped in the UFO.
    let plist = std::fs::read_to_string(exported.join("kerning.plist")).unwrap();
    assert!(
        plist.contains("public.kern1.leftAlef") && plist.contains("public.kern2.rightBet"),
        "{plist}"
    );
    assert!(
        !plist.contains("public.kern1.rightBet") && !plist.contains("public.kern2.leftAlef"),
        "the sides are not swapped: {plist}"
    );
    let back = crate::ufo::import(&exported).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(back.kerning_value("reh-ar", "hah-ar.init.swsh"), -50.0);
    assert_eq!(back.kerning_value("alef-hb", "bet-hb"), -20.0);
    assert_eq!(back.kerning_value("A", "O"), -40.0);
    assert_eq!(back.rune_by_name("alef-hb").unwrap().left_group, "leftAlef");
}
/// One component with rotation, slant, scale and offset, the case where the
/// order of the Glyphs 3 transform fields matters.
const GLYPHS_3_TRANSFORM: &str = r##"{
.formatVersion = 3;
familyName = "Transform";
fontMaster = (
{
id = m01;
name = Regular;
}
);
glyphs = (
{
glyphname = A;
unicode = 65;
},
{
glyphname = Aacute;
layers = (
{
layerId = m01;
shapes = (
{
ref = A;
angle = 30;
pos = (10,20);
scale = (2,3);
slant = (15,0);
},
{
ref = A;
angle = 30;
pos = (5,-7);
scale = (-2,3);
slant = (15,20);
}
);
width = 500;
}
);
}
);
unitsPerEm = 1000;
versionMajor = 1;
versionMinor = 0;
}"##;

#[test]
fn glyphs_3_component_transform_slants_after_rotation() {
    let font = import_text(GLYPHS_3_TRANSFORM);
    let parts = components(rune(&font, "Aacute").master_layer(0).unwrap());
    let tan_x = 15f64.to_radians().tan();
    let tan_y = 20f64.to_radians().tan();
    let (sin, cos) = 30f64.to_radians().sin_cos();
    // Scaled, then rotated, then slanted, then moved: translate · skew ·
    // rotate · scale, as in glyphsLib's composeGlyphs3Transform. The second
    // component adds a vertical slant and a negative scale.
    let expected = [
        Affine {
            a: 2.0 * cos + 2.0 * sin * tan_x,
            b: 2.0 * sin,
            c: -3.0 * sin + 3.0 * cos * tan_x,
            d: 3.0 * cos,
            tx: 10.0,
            ty: 20.0,
        },
        Affine {
            a: -2.0 * cos - 2.0 * sin * tan_x,
            b: -2.0 * cos * tan_y - 2.0 * sin,
            c: -3.0 * sin + 3.0 * cos * tan_x,
            d: -3.0 * sin * tan_y + 3.0 * cos,
            tx: 5.0,
            ty: -7.0,
        },
    ];
    assert_eq!(parts.len(), expected.len());
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for (component, expected) in parts.iter().zip(expected.iter()) {
        let transform = component.transform;
        assert!(
            close(transform.a, expected.a)
                && close(transform.b, expected.b)
                && close(transform.c, expected.c)
                && close(transform.d, expected.d)
                && close(transform.tx, expected.tx)
                && close(transform.ty, expected.ty),
            "{transform:?} != {expected:?}"
        );
    }
    // The old order (rotation before slant) lands somewhere else; that is what
    // this test is here to keep from coming back.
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
        b: 0.0,
        c: tan_x,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    let old = Affine::translate(10.0, 20.0)
        .mul(rotation)
        .mul(slant)
        .mul(Affine::scale(2.0, 3.0));
    let corner = P::new(100.0, 0.0);
    let (wrong, right) = (old.apply(corner), parts[0].transform.apply(corner));
    assert!(
        (wrong.x - right.x).abs() > 1.0 || (wrong.y - right.y).abs() > 1.0,
        "the two orders must differ, got {wrong:?} and {right:?}"
    );

    // The matrix survives the way through the UFO.
    let folder = std::env::temp_dir().join(format!("runes-transform-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let exported = crate::ufo::export(&font, &folder.join("Transform.ufo")).unwrap();
    let back = crate::ufo::import(&exported).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let round_tripped = components(rune(&back, "Aacute").master_layer(0).unwrap());
    assert_eq!(round_tripped.len(), expected.len());
    for (component, expected) in round_tripped.iter().zip(expected.iter()) {
        let transform = component.transform;
        assert!(
            (transform.a - expected.a).abs() < 1e-6
                && (transform.b - expected.b).abs() < 1e-6
                && (transform.c - expected.c).abs() < 1e-6
                && (transform.d - expected.d).abs() < 1e-6
                && (transform.tx - expected.tx).abs() < 1e-6
                && (transform.ty - expected.ty).abs() < 1e-6,
            "{transform:?} != {expected:?}"
        );
    }
}
