use std::path::PathBuf;

use super::*;
use crate::model::Node;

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

fn rune<'a>(font: &'a Font, name: &str) -> &'a Rune {
    font.rune_by_name(name).unwrap_or_else(|| panic!("{name} is missing"))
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
    path.nodes.iter().map(|node| (node.pos.x, node.pos.y)).collect()
}

fn close(a: P, b: P) -> bool {
    a.dist(b) < 1e-3
}

fn special<'a>(rune: &'a Rune, kind: LayerKind) -> Vec<&'a Layer> {
    rune.layers.iter().filter(|layer| layer.kind == kind).collect()
}

/// The circle of O: four smooth nodes, counter-clockwise like every outer
/// contour, starting on the node that Glyphs stores last.
fn assert_circle(path: &RPath) {
    assert!(path.closed);
    assert_eq!(positions(path), [(450.0, 350.0), (250.0, 550.0), (50.0, 350.0), (250.0, 150.0)]);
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
    let names: Vec<&str> = font.masters.iter().map(|master| master.name.as_str()).collect();
    assert_eq!(names, ["Light", "Bold"]);
    assert_eq!(font.master_order, font.masters.iter().map(|master| master.id).collect::<Vec<_>>());
    // "Axis Location" turns the design coordinates 100 and 200 into weights.
    let light = &font.masters[0];
    assert_eq!((light.weight, light.width), (300.0, 100.0));
    assert_eq!(
        (light.ascender, light.cap_height, light.x_height, light.descender, light.italic_angle),
        (810.0, 690.0, 480.0, -210.0, 5.0)
    );
    let bold = &font.masters[1];
    assert_eq!(bold.weight, 700.0);
    assert_eq!(
        (bold.ascender, bold.cap_height, bold.x_height, bold.descender, bold.italic_angle),
        (820.0, 700.0, 500.0, -220.0, 0.0)
    );

    // Variable instances are not styles; the others keep their settings.
    assert_eq!(font.instances.len(), 2);
    let regular = &font.instances[0];
    assert_eq!((regular.name.as_str(), regular.weight, regular.active), ("Regular", 500.0, true));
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
    assert_eq!(names, ["A", "O", "Aacute", "acutecomb", "q.quadratic", "arc", "a.alt"]);

    let a = rune(&font, "A");
    assert_eq!((a.unicode, a.extra_unicodes.as_slice()), (Some(65), &[913][..]));
    // Other names come along; the glyph's own name is not one of them.
    assert_eq!(rune(&font, "O").alt_names, ["Oh"]);
    assert_eq!(a.category, Category::Letter);
    assert!(a.export);
    let master = a.master_layer(0).unwrap();
    assert_eq!((master.name.as_str(), master.width), ("Light", 500.0));
    assert_eq!(
        master.anchors,
        [
            Anchor { name: "top".to_string(), pos: P::new(250.0, 700.0) },
            Anchor { name: "bottom".to_string(), pos: P::ZERO },
        ]
    );
    assert_eq!(positions(paths(master)[0]), [(50.0, 0.0), (450.0, 0.0), (250.0, 700.0)]);
    assert_eq!(a.master_layer(1).unwrap().width, 540.0);

    let brace = special(a, LayerKind::Intermediate);
    assert_eq!(brace.len(), 1);
    assert_eq!((brace[0].condition.as_str(), brace[0].name.as_str()), ("{500}", "{500}"));
    assert_eq!((brace[0].master, brace[0].associated_master, brace[0].width), (0, Some(0), 550.0));
    let alternates = special(a, LayerKind::Alternate);
    assert_eq!(alternates.len(), 2);
    for (master, layer) in alternates.iter().enumerate() {
        assert_eq!(layer.condition, "[wght>=600]");
        assert_eq!((layer.master, layer.associated_master), (master, Some(master)));
        assert_eq!(paths(layer)[0].nodes.len(), 4);
    }
    assert_eq!(alternates[0].name, "Light [wght>=600]");
    let backup = special(a, LayerKind::Backup);
    assert_eq!(backup.len(), 1, "the layer of an unknown master is dropped");
    assert_eq!((backup[0].name.as_str(), backup[0].master, backup[0].width), ("Mar 5 24 at 10:00", 1, 610.0));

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
    assert!((contours[1].signed_area() + 10_000.0).abs() < 1e-9, "the counter runs clockwise");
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
    assert_eq!((arc.nodes[0].hout, arc.nodes[1].hin), (P::new(100.0, 50.0), P::new(-100.0, 50.0)));

    let parts = components(rune(&font, "Aacute").master_layer(0).unwrap());
    assert_eq!(parts.len(), 3);
    assert_eq!((parts[0].base.as_str(), parts[0].transform), ("A", Affine::IDENTITY));
    // Scaled first, then rotated and moved.
    assert_eq!(parts[1].base, "acutecomb");
    assert_eq!(parts[1].transform, Affine { a: 0.0, b: 2.0, c: -1.0, d: 0.0, tx: 150.0, ty: 500.0 });
    assert_eq!(parts[2].transform, Affine { a: 1.0, b: 0.0, c: 0.25, d: 1.0, tx: 10.0, ty: 20.0 });

    let mark = rune(&font, "acutecomb");
    assert_eq!((mark.category, mark.sub_category.as_str()), (Category::Mark, "Nonspacing"));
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
    assert_eq!(font.kerning_entry("A", "O", true, true).unwrap().value, -30.0);
    assert_eq!(font.kerning_value("A", "O"), -40.0, "the exception wins over the groups");
    assert_eq!(font.kerning_value("T", "O"), -50.0);
    assert_eq!(font.kerning_value("O", "A"), 0.0);

    let tags: Vec<&str> = font.features.iter().map(|feature| feature.tag.as_str()).collect();
    assert_eq!(tags, ["salt", "ss01"], "Runes makes the automatic features itself");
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
    assert_eq!(parameters, [("vendorID", "ABCD"), ("typoLineGap", "200"), ("fsType", "8")]);

    assert!(font.axes.weight && font.axes.width);
    let masters: Vec<(&str, f64, f64)> =
        font.masters.iter().map(|master| (master.name.as_str(), master.weight, master.width)).collect();
    assert_eq!(masters, [("Regular", 400.0, 100.0), ("Bold", 700.0, 100.0)]);
    let bold = &font.masters[1];
    assert_eq!((bold.ascender, bold.cap_height, bold.x_height, bold.descender), (780.0, 710.0, 530.0, -250.0));
    assert_eq!(bold.italic_angle, 12.0);
    assert_eq!(font.instances.len(), 1);
    assert_eq!((font.instances[0].weight, font.instances[0].is_italic), (550.0, true));

    let a = rune(&font, "A");
    assert_eq!(a.unicode, Some(0x41));
    assert_eq!(a.master_layer(0).unwrap().anchors[0].pos, P::new(250.0, 700.0));
    let brace = special(a, LayerKind::Intermediate);
    assert_eq!((brace[0].condition.as_str(), brace[0].master, brace[0].width), ("{550}", 1, 520.0));
    let conditions: Vec<&str> =
        special(a, LayerKind::Alternate).iter().map(|layer| layer.condition.as_str()).collect();
    assert_eq!(conditions, ["[wght>=600]", "[wght<500]"]);

    let o = rune(&font, "O");
    assert_eq!((o.unicode, o.extra_unicodes.as_slice()), (Some(0x4F), &[0xD8][..]));
    let contours = paths(o.master_layer(0).unwrap());
    assert_circle(contours[0]);
    assert!(!contours[1].closed);
    assert_eq!(positions(contours[1]), [(0.0, 0.0), (100.0, 100.0)]);
    // Two control points in a row have an implied on-curve point between them.
    let quadratic = contours[2];
    assert_eq!(positions(quadratic), [(0.0, 0.0), (100.0, 50.0), (0.0, 100.0)]);
    let expected = [
        Node { pos: P::new(0.0, 0.0), hin: P::ZERO, hout: P::new(200.0 / 3.0, 0.0), smooth: false },
        Node { pos: P::new(100.0, 50.0), hin: P::new(0.0, -100.0 / 3.0), hout: P::new(0.0, 100.0 / 3.0), smooth: true },
        Node { pos: P::new(0.0, 100.0), hin: P::new(200.0 / 3.0, 0.0), hout: P::ZERO, smooth: false },
    ];
    for (node, expected) in quadratic.nodes.iter().zip(&expected) {
        assert!(close(node.hin, expected.hin) && close(node.hout, expected.hout), "{node:?}");
        assert_eq!(node.smooth, expected.smooth);
    }

    let parts = components(rune(&font, "Adieresis").master_layer(0).unwrap());
    assert_eq!(parts[1].base, "dieresiscomb");
    assert_eq!(parts[1].transform, Affine { a: 1.0, b: 0.0, c: 0.2, d: 1.0, tx: 10.0, ty: 20.0 });
    let adieresis = rune(&font, "Adieresis");
    assert_eq!((adieresis.category, adieresis.sub_category.as_str()), (Category::Letter, "Uppercase"));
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
    assert_eq!(font.kerning_entry("A", "V", true, true).unwrap().value, -70.0);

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
    let plain = Axis { mapping: Vec::new(), ..axis };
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
        .map(|axis| (axis.tag.as_str(), axis.name.as_str(), axis.min, axis.default, axis.max))
        .collect();
    assert_eq!(axes, [("opsz", "Optical Size", 12.0, 72.0, 72.0), ("CONT", "Contrast", 10.0, 90.0, 90.0)]);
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
    let kinds: Vec<LayerKind> = rune(&font, "a").layers.iter().map(|layer| layer.kind).collect();
    assert_eq!(kinds, [LayerKind::Master, LayerKind::Backup, LayerKind::Backup]);
    assert_eq!(font.masters[0].name, "Regular");
    assert_eq!(font.masters[0].weight, 100.0, "Glyphs 2 starts its weight axis at 100");
}

#[test]
fn broken_sources_are_refused() {
    let error = |text: &str| from_plist(&plist::parse(text).unwrap(), "x").unwrap_err();
    crate::i18n::set_lang(crate::i18n::Lang::En);
    assert_eq!(error("(1, 2)"), "The file is not a Glyphs source.");
    assert_eq!(error("{.formatVersion = 4; fontMaster = ({id = m;});}"), "Glyphs format 4 is not supported.");
    assert_eq!(error("{glyphs = ({glyphname = a;});}"), "The Glyphs source has no master.");
    assert_eq!(error("{fontMaster = ({id = m;}); glyphs = ({unicode = 0041;});}"), "The Glyphs source contains no glyphs.");
    crate::i18n::set_lang(crate::i18n::Lang::De);
}

/// A folder that disappears with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("runes-glyphs-{}-{number}", std::process::id()));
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
    assert!(error.contains("Broken.glyphs") && error.contains("Line 2, column 14"), "{error}");

    folder.write(
        "Package.glyphspackage/fontinfo.plist",
        "{\n.formatVersion = 3;\nfamilyName = Packed;\nfontMaster = ({id = m01; name = Regular;});\nunitsPerEm = 1000;\n}",
    );
    folder.write("Package.glyphspackage/order.plist", "(\nb,\na\n)");
    folder.write("Package.glyphspackage/glyphs/a.glyph", "{\nglyphname = a;\nlayers = ({layerId = m01; width = 510;});\nunicode = 97;\n}");
    folder.write("Package.glyphspackage/glyphs/b.glyph", "{\nglyphname = b;\nlayers = ({layerId = m01; width = 520;});\nunicode = 98;\n}");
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
            .map(|m| (m.name.clone(), m.weight, m.ascender, m.cap_height, m.x_height, m.descender))
            .collect()
    };
    assert_eq!(metrics(&two), metrics(&three));
    assert_eq!(metrics(&three)[0], ("Light".to_string(), 17.0, 800.0, 700.0, 470.0, -200.0));

    let area = |font: &Font, layer: &Layer, master: usize| -> f64 {
        font.placed_paths(layer, master).iter().map(|placed| placed.path.signed_area()).sum()
    };
    let components = |layer: &Layer| {
        layer.shapes.iter().filter(|shape| matches!(shape, Shape::Component { .. })).count()
    };
    let mut layers = 0;
    // Glyphs 3's copy of the font has no "I".
    for rune in three.runes.iter() {
        let other = two.rune_by_name(&rune.name).unwrap();
        assert_eq!(rune.unicode, other.unicode, "{}", rune.name);
        for master in 0..three.masters.len() {
            let (a, b) = (rune.master_layer(master).unwrap(), other.master_layer(master).unwrap());
            assert!((area(&three, a, master) - area(&two, b, master)).abs() < 0.5, "{}", rune.name);
            assert_eq!((a.width, a.anchors.len(), components(a)), (b.width, b.anchors.len(), components(b)));
            layers += 1;
        }
    }
    assert_eq!(layers, 33);
    for left in &two.runes {
        for right in &two.runes {
            assert_eq!(three.kerning_value(&left.name, &right.name), two.kerning_value(&left.name, &right.name));
        }
    }
    // The source's kerning names runes this small font lacks; nothing else
    // is wrong with it.
    for font in [&two, &three] {
        let findings = crate::check::check_font(font);
        assert!(
            findings.iter().all(|f| matches!(f.check, crate::check::Check::UnusedKerning | crate::check::Check::NoSpace)),
            "{:?}",
            findings.iter().map(|f| f.check).collect::<Vec<_>>()
        );
        for master in 0..font.masters.len() {
            crate::opentype::build_otf(font, master).unwrap();
        }
    }
}
