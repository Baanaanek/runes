//! The tables every font has: `head`, `hhea`, `maxp`, `hmtx`, `cmap`, `name`,
//! `OS/2`, `post`, and the outline tables of TrueType fonts.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{Font, HintAxis, Master};
use crate::tr;

use super::glyphs::{Glyph, GlyphSet};
use super::quadratic;
use super::write::{pad, small, to_i16, to_u16, Bytes};

pub type Bounds = (i16, i16, i16, i16);

// ---------------------------------------------------------------------------
// Naming
// ---------------------------------------------------------------------------

/// How one exported file is called and classified.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub family: String,
    pub name: String,
    pub bold: bool,
    pub italic: bool,
    /// Style of the same family this one is the bold or italic version of.
    pub linked_to: String,
}

impl Style {
    pub fn new(family: &str, name: &str) -> Self {
        let name = match name.trim() {
            "" => "Regular",
            name => name,
        };
        let words: Vec<String> = name
            .split(|ch: char| !ch.is_alphanumeric())
            .map(str::to_lowercase)
            .collect();
        Self {
            family: family.trim().to_string(),
            name: name.to_string(),
            bold: words.iter().any(|word| word == "bold"),
            italic: words.iter().any(|word| {
                word.ends_with("italic") || word.ends_with("oblique") || word == "kursiv"
            }),
            linked_to: String::new(),
        }
    }

    /// The name without its italic part: `Light Italic` → `Light`.
    fn upright_name(&self) -> String {
        let words: Vec<&str> = self
            .name
            .split_whitespace()
            .filter(|word| !["italic", "oblique", "kursiv"].contains(&word.to_lowercase().as_str()))
            .collect();
        words.join(" ")
    }

    /// Family and style for menus that only know four styles per family.
    pub fn four_style_names(&self) -> (String, &'static str) {
        let upright = self.upright_name();
        let linked = self.linked_to.trim();
        let plain = |name: &str| name.is_empty() || name.eq_ignore_ascii_case("regular");
        let (base, bold) = if !linked.is_empty() {
            let base = if plain(linked) { "" } else { linked };
            (base.to_string(), self.bold)
        } else if upright.eq_ignore_ascii_case("bold") {
            (String::new(), true)
        } else if plain(&upright) {
            (String::new(), false)
        } else {
            (upright, false)
        };
        let family = format!("{} {}", self.family, base).trim().to_string();
        let style = match (bold, self.italic) {
            (false, false) => "Regular",
            (false, true) => "Italic",
            (true, false) => "Bold",
            (true, true) => "Bold Italic",
        };
        (family, style)
    }

    pub fn postscript_name(&self) -> String {
        postscript_name(&self.family, &self.name)
    }
}

/// `Family-Style` with the characters PostScript allows.
pub fn postscript_name(family: &str, style: &str) -> String {
    let clean =
        |text: &str| -> String { text.chars().filter(char::is_ascii_alphanumeric).collect() };
    let family = match clean(family) {
        empty if empty.is_empty() => "Runes".to_string(),
        family => family,
    };
    let style = match clean(style) {
        empty if empty.is_empty() => "Regular".to_string(),
        style => style,
    };
    format!("{family}-{style}").chars().take(63).collect()
}

/// Collects the strings of the `name` table.
pub struct Names {
    entries: BTreeMap<u16, String>,
    next: u16,
}

impl Default for Names {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            next: 256,
        }
    }
}

impl Names {
    pub fn set(&mut self, id: u16, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.entries.insert(id, text.to_string());
        }
    }

    /// Stores a string for another table and returns its number.
    pub fn add(&mut self, text: &str) -> Result<u16, String> {
        let text = text.trim();
        if let Some((id, _)) = self
            .entries
            .iter()
            .find(|(id, known)| **id >= 256 && *known == text)
        {
            return Ok(*id);
        }
        let id = self.next;
        if id > 32_767 {
            return small(usize::MAX);
        }
        self.next += 1;
        self.entries.insert(id, text.to_string());
        Ok(id)
    }

    pub fn get(&self, id: u16) -> Option<String> {
        self.entries.get(&id).cloned()
    }

    pub fn build(&self) -> Result<Vec<u8>, String> {
        let mut records = Vec::new();
        let mut strings: Vec<u8> = Vec::new();
        let mut known: HashMap<&str, usize> = HashMap::new();
        for (id, text) in &self.entries {
            let length = text.encode_utf16().count() * 2;
            let offset = *known.entry(text).or_insert_with(|| {
                let offset = strings.len();
                strings.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
                offset
            });
            records.u16(3).u16(1).u16(0x0409).u16(*id);
            records.u16(small(length)?).u16(small(offset)?);
        }
        let mut out = Vec::new();
        out.u16(0)
            .u16(small(self.entries.len())?)
            .u16(small(6 + records.len())?);
        out.raw(&records).raw(&strings);
        Ok(out)
    }
}

/// `2.003` for major 2 and minor 3. All tables use the same notation.
pub fn version_text(font: &Font) -> String {
    format!("{}.{:03}", font.version_major, font.version_minor)
}

pub fn names(font: &Font, style: &Style) -> Result<Names, String> {
    let parameters = Parameters(font);
    let mut names = Names::default();
    let version = version_text(font);
    let postscript = parameters
        .text("postscriptFontName")
        .map(str::to_string)
        .unwrap_or_else(|| style.postscript_name());
    let vendor = parameters.vendor()?;
    if font.export_settings.include_metadata {
        names.set(0, &font.copyright);
        names.set(9, &font.designer);
        names.set(12, &font.designer_url);
        names.set(13, &font.license);
        for (id, parameter) in [
            (7, "trademark"),
            (8, "manufacturer"),
            (10, "description"),
            (11, "vendorURL"),
            (14, "licenseURL"),
            (19, "sampleText"),
        ] {
            names.set(id, parameters.text(parameter).unwrap_or(""));
        }
    }
    let (family, link) = style.four_style_names();
    names.set(1, &family);
    names.set(2, link);
    names.set(
        3,
        &format!(
            "{version};{};{postscript}",
            String::from_utf8_lossy(&vendor)
        ),
    );
    names.set(4, &format!("{} {}", style.family, style.name));
    names.set(5, &format!("Version {version}"));
    names.set(6, &postscript);
    if family != style.family || link != style.name {
        names.set(16, &style.family);
        names.set(17, &style.name);
    }
    Ok(names)
}

// ---------------------------------------------------------------------------
// Custom parameters
// ---------------------------------------------------------------------------

/// Parameters of the document that overrule calculated values.
pub struct Parameters<'a>(pub &'a Font);

impl<'a> Parameters<'a> {
    pub fn text(&self, name: &str) -> Option<&'a str> {
        self.0
            .custom_parameters
            .iter()
            .filter(|parameter| parameter.name.trim().eq_ignore_ascii_case(name))
            .map(|parameter| parameter.value.trim())
            .find(|value| !value.is_empty())
    }

    pub fn number(&self, name: &str) -> Result<Option<f64>, String> {
        self.text(name)
            .map(|text| {
                text.replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| tr!("Parameter {}: \"{}\" is not a number.", name, text))
            })
            .transpose()
    }

    fn vendor(&self) -> Result<[u8; 4], String> {
        let text = self.text("vendorID").unwrap_or("RNES");
        if text.len() > 4 || !text.bytes().all(|byte| (0x20..0x7F).contains(&byte)) {
            return Err(tr!(
                "Parameter {}: \"{}\" must have at most four ASCII characters.",
                "vendorID",
                text
            ));
        }
        let mut vendor = [b' '; 4];
        vendor[..text.len()].copy_from_slice(text.as_bytes());
        Ok(vendor)
    }

    fn panose(&self) -> Result<Option<[u8; 10]>, String> {
        let Some(text) = self.text("panose") else {
            return Ok(None);
        };
        let digits: Vec<u8> = text
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse().ok())
            .collect();
        match <[u8; 10]>::try_from(digits) {
            Ok(panose) => Ok(Some(panose)),
            Err(_) => Err(tr!(
                "Parameter {}: \"{}\" must consist of ten numbers.",
                "panose",
                text
            )),
        }
    }
}

/// Vertical metrics after applying the parameters.
#[derive(Clone, Copy, Debug)]
pub struct Vertical {
    typo: (f64, f64, f64),
    hhea: (f64, f64, f64),
    win: (f64, f64),
    pub underline_position: f64,
    pub underline_thickness: f64,
}

impl Vertical {
    pub fn new(font: &Font, master: &Master, bounds: Bounds) -> Result<Self, String> {
        let parameters = Parameters(font);
        let number = |name: &str, default: f64| -> Result<f64, String> {
            Ok(parameters.number(name)?.unwrap_or(default).round())
        };
        let upem = font.units_per_em;
        let ascender = number("typoAscender", master.ascender)?;
        let descender = number("typoDescender", master.descender)?;
        // Together the three values give a line height of 120 %.
        let gap = number(
            "typoLineGap",
            (upem * 1.2 - (ascender - descender)).max(0.0),
        )?;
        Ok(Self {
            typo: (ascender, descender, gap),
            hhea: (
                number("hheaAscender", ascender)?,
                number("hheaDescender", descender)?,
                number("hheaLineGap", gap)?,
            ),
            win: (
                number("winAscent", ascender.max(f64::from(bounds.3)))?,
                number("winDescent", (-descender).max(-f64::from(bounds.1)))?.abs(),
            ),
            underline_position: number("underlinePosition", -upem * 0.1)?,
            underline_thickness: number("underlineThickness", upem * 0.05)?,
        })
    }
}

// ---------------------------------------------------------------------------
// Metrics
// ---------------------------------------------------------------------------

/// Bounds of all glyphs and the values that follow from them.
pub struct Extents {
    pub glyphs: Vec<Option<Bounds>>,
    pub all: Bounds,
    advance_max: u16,
    min_lsb: i16,
    min_rsb: i16,
    max_extent: i16,
}

impl Extents {
    pub fn new(set: &GlyphSet) -> Self {
        let bounds_of = |glyph: &Glyph, source: usize| -> Option<Bounds> {
            match glyph.quadratics.get(source) {
                Some(contours) => quadratic::bounds(contours),
                None => {
                    let (low, high) = glyph.sources[source]
                        .paths
                        .iter()
                        .filter_map(|path| path.bbox())
                        .reduce(|a, b| {
                            (
                                crate::model::P::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)),
                                crate::model::P::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)),
                            )
                        })?;
                    Some((
                        to_i16(low.x.floor()),
                        to_i16(low.y.floor()),
                        to_i16(high.x.ceil()),
                        to_i16(high.y.ceil()),
                    ))
                }
            }
        };
        let join = |a: Bounds, b: Bounds| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
        let glyphs: Vec<Option<Bounds>> =
            set.glyphs.iter().map(|glyph| bounds_of(glyph, 0)).collect();
        // The box of a variable font covers all its masters.
        let all = set
            .glyphs
            .iter()
            .flat_map(|glyph| (0..glyph.sources.len()).filter_map(move |i| bounds_of(glyph, i)))
            .reduce(join)
            .unwrap_or_default();
        let mut result = Self {
            all,
            advance_max: 0,
            min_lsb: i16::MAX,
            min_rsb: i16::MAX,
            max_extent: i16::MIN,
            glyphs: Vec::new(),
        };
        for (glyph, bounds) in set.glyphs.iter().zip(&glyphs) {
            let advance = glyph.default_source().advance;
            result.advance_max = result.advance_max.max(to_u16(advance));
            if let Some((x_min, _, x_max, _)) = bounds {
                result.min_lsb = result.min_lsb.min(*x_min);
                result.min_rsb = result.min_rsb.min(to_i16(advance - f64::from(*x_max)));
                result.max_extent = result.max_extent.max(*x_max);
            }
        }
        if glyphs.iter().all(Option::is_none) {
            (result.min_lsb, result.min_rsb, result.max_extent) = (0, 0, 0);
        }
        result.glyphs = glyphs;
        result
    }
}

pub fn head(font: &Font, style: &Style, extents: &Extents, long_loca: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(54);
    out.u32(0x0001_0000);
    out.fixed(f64::from(font.version_major) + f64::from(font.version_minor) / 1000.0);
    out.u32(0)
        .u32(0x5F0F_3CF5)
        .u16(0x000B)
        .u16(to_u16(font.units_per_em));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs() as i64)
        .unwrap_or(0);
    let created = creation_seconds(&font.creation_date)
        .unwrap_or(now)
        .min(now);
    for seconds in [created, now] {
        // Fonts count from 1904.
        out.raw(&(seconds + 2_082_844_800).to_be_bytes());
    }
    let (x_min, y_min, x_max, y_max) = extents.all;
    out.i16(x_min).i16(y_min).i16(x_max).i16(y_max);
    let (_, link) = style.four_style_names();
    out.u16(u16::from(link.contains("Bold")) | u16::from(link.contains("Italic")) << 1);
    out.u16(6).i16(2).i16(i16::from(long_loca)).i16(0);
    out
}

/// Seconds since 1970 of a date that starts with `YYYY-MM-DD`.
fn creation_seconds(text: &str) -> Option<i64> {
    let mut parts = text
        .trim()
        .get(..10)?
        .split('-')
        .map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1904..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from the civil calendar with years starting in March.
    let year = if month <= 2 { year - 1 } else { year };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = year * 365 + year / 4 - year / 100 + year / 400 + day_of_year - 719_468;
    Some(days * 86_400)
}

pub fn hhea(
    font: &Font,
    master: &Master,
    vertical: &Vertical,
    extents: &Extents,
    metrics: usize,
) -> Result<Vec<u8>, String> {
    let (ascender, descender, gap) = vertical.hhea;
    let mut out = Vec::with_capacity(36);
    out.u32(0x0001_0000)
        .unit(ascender)
        .unit(descender)
        .unit(gap);
    out.u16(extents.advance_max).i16(extents.min_lsb);
    out.i16(extents.min_rsb).i16(extents.max_extent);
    // The text cursor leans with the letters.
    let slope = (-master.italic_angle).to_radians().tan();
    if slope == 0.0 {
        out.i16(1).i16(0);
    } else {
        out.unit(font.units_per_em).unit(font.units_per_em * slope);
    }
    out.raw(&[0; 12]).u16(small(metrics)?);
    Ok(out)
}

/// Returns the table and the number of entries with their own advance. Equal
/// advances at the end are stored once.
pub fn hmtx(set: &GlyphSet, extents: &Extents) -> (Vec<u8>, usize) {
    let advances: Vec<u16> = set
        .glyphs
        .iter()
        .map(|glyph| to_u16(glyph.default_source().advance))
        .collect();
    let last = advances.last().copied().unwrap_or(0);
    let repeated = advances
        .iter()
        .rev()
        .take_while(|advance| **advance == last)
        .count();
    let metrics = advances.len() - repeated.saturating_sub(1);
    let mut out = Vec::new();
    for (index, (advance, bounds)) in advances.iter().zip(&extents.glyphs).enumerate() {
        if index < metrics {
            out.u16(*advance);
        }
        out.i16(bounds.map_or(0, |bounds| bounds.0));
    }
    (out, metrics)
}

pub fn maxp_cff(set: &GlyphSet) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.u32(0x0000_5000).u16(small(set.glyphs.len())?);
    Ok(out)
}

// ---------------------------------------------------------------------------
// TrueType outlines
// ---------------------------------------------------------------------------

pub struct TrueType {
    pub glyf: Vec<u8>,
    pub loca: Vec<u8>,
    pub long_loca: bool,
    pub maxp: Vec<u8>,
}

pub fn truetype(set: &GlyphSet, extents: &Extents) -> Result<TrueType, String> {
    let mut glyf = Vec::new();
    let mut offsets = Vec::with_capacity(set.glyphs.len() + 1);
    let mut points = 0;
    let mut contours = 0;
    let mut instructions = 0;
    for (glyph, bounds) in set.glyphs.iter().zip(&extents.glyphs) {
        offsets.push(glyf.len());
        let Some(bounds) = bounds else {
            continue;
        };
        let outline = &glyph.quadratics[0];
        let code = hint_instructions(glyph)?;
        points = points.max(outline.iter().map(Vec::len).sum());
        contours = contours.max(outline.len());
        instructions = instructions.max(code.len());
        glyf.extend(simple_glyph(glyph, *bounds, &code)?);
        pad(&mut glyf, 4);
    }
    offsets.push(glyf.len());
    let long_loca = glyf.len() > 2 * 0xFFFF;
    let mut loca = Vec::new();
    for offset in offsets {
        if long_loca {
            loca.u32(u32::try_from(offset).or_else(|_| small(usize::MAX).map(u32::from))?);
        } else {
            loca.u16((offset / 2) as u16);
        }
    }
    let mut maxp = Vec::with_capacity(32);
    maxp.u32(0x0001_0000).u16(small(set.glyphs.len())?);
    maxp.u16(small(points)?).u16(small(contours)?).u16(0).u16(0);
    // Two zones; no twilight points, storage or functions; a few stack slots.
    maxp.u16(2)
        .raw(&[0; 8])
        .u16(8)
        .u16(small(instructions)?)
        .u16(0)
        .u16(0);
    Ok(TrueType {
        glyf,
        loca,
        long_loca,
        maxp,
    })
}

const ON_CURVE: u8 = 0x01;
const REPEAT: u8 = 0x08;
const OVERLAP: u8 = 0x40;

fn simple_glyph(glyph: &Glyph, bounds: Bounds, instructions: &[u8]) -> Result<Vec<u8>, String> {
    let outline = &glyph.quadratics[0];
    let mut out = Vec::new();
    out.i16(i16::try_from(outline.len()).or_else(|_| small(usize::MAX).map(|v| v as i16))?);
    out.i16(bounds.0).i16(bounds.1).i16(bounds.2).i16(bounds.3);
    let mut end = 0;
    for contour in outline {
        end += contour.len();
        out.u16(small(end - 1)?);
    }
    out.u16(small(instructions.len())?).raw(instructions);

    let mut flags = Vec::with_capacity(end);
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let mut previous = (0i32, 0i32);
    for point in outline.iter().flatten() {
        let mut flag = if point.on_curve { ON_CURVE } else { 0 };
        flag |= coordinate(i32::from(point.x) - previous.0, 0x02, 0x10, &mut xs, glyph)?;
        flag |= coordinate(i32::from(point.y) - previous.1, 0x04, 0x20, &mut ys, glyph)?;
        previous = (i32::from(point.x), i32::from(point.y));
        flags.push(flag);
    }
    // Contours may overlap, which renderers have to know for smooth edges.
    if outline.len() > 1 || glyph.sources.len() > 1 {
        if let Some(first) = flags.first_mut() {
            *first |= OVERLAP;
        }
    }
    let mut index = 0;
    while index < flags.len() {
        let flag = flags[index];
        let run = flags[index..]
            .iter()
            .take(256)
            .take_while(|next| **next == flag)
            .count();
        if run > 2 {
            out.u8(flag | REPEAT).u8((run - 1) as u8);
        } else {
            out.raw(&flags[index..index + run]);
        }
        index += run;
    }
    out.raw(&xs).raw(&ys);
    Ok(out)
}

/// Writes one coordinate in the shortest form and returns its flags.
fn coordinate(
    delta: i32,
    short: u8,
    same: u8,
    out: &mut Vec<u8>,
    glyph: &Glyph,
) -> Result<u8, String> {
    if delta == 0 {
        Ok(same)
    } else if delta.abs() <= 255 {
        out.push(delta.unsigned_abs() as u8);
        Ok(short | if delta > 0 { same } else { 0 })
    } else {
        out.i16(i16::try_from(delta).map_err(|_| {
            tr!(
                "{}: the outline is too large for a TrueType font",
                glyph.name
            )
        })?);
        Ok(0)
    }
}

/// Instructions for the manual hints. Each stem rounds its first edge to the
/// pixel grid and keeps its thickness; the rest of the outline follows.
fn hint_instructions(glyph: &Glyph) -> Result<Vec<u8>, String> {
    const SVTCA_Y: u8 = 0x00;
    const SVTCA_X: u8 = 0x01;
    const MDAP_ROUND: u8 = 0x2F;
    const MDRP_STEM: u8 = 0xDC;
    const ALIGNRP: u8 = 0x3C;
    const IUP_Y: u8 = 0x30;
    const IUP_X: u8 = 0x31;

    let points: Vec<_> = glyph.quadratics[0].iter().flatten().collect();
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (axis, vector, interpolate) in [
        (HintAxis::Horizontal, SVTCA_Y, IUP_Y),
        (HintAxis::Vertical, SVTCA_X, IUP_X),
    ] {
        let coordinate = |index: usize| match axis {
            HintAxis::Horizontal => points[index].y,
            HintAxis::Vertical => points[index].x,
        };
        // All points on the edge that lies closest to a position.
        let edge = |position: f64| -> Vec<usize> {
            let distance = |index: &usize| (f64::from(coordinate(*index)) - position).abs();
            let Some(nearest) =
                (0..points.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)))
            else {
                return Vec::new();
            };
            (0..points.len())
                .filter(|index| coordinate(*index) == coordinate(nearest))
                .collect()
        };
        let mut touched: BTreeSet<i16> = BTreeSet::new();
        let mut code = Vec::new();
        let instruct = |code: &mut Vec<u8>, edge: &[usize], instruction: u8| {
            for (order, index) in edge.iter().enumerate() {
                let index = small(*index)?;
                match u8::try_from(index) {
                    Ok(index) => code.raw(&[0xB0, index]),
                    Err(_) => code.u8(0xB8).u16(index),
                };
                code.u8(if order == 0 { instruction } else { ALIGNRP });
            }
            Ok::<(), String>(())
        };
        for hint in glyph
            .default_source()
            .hints
            .iter()
            .filter(|hint| hint.axis == axis)
        {
            let first = edge(hint.position);
            if first.is_empty() || !touched.insert(coordinate(first[0])) {
                continue;
            }
            instruct(&mut code, &first, MDAP_ROUND)?;
            if hint.width.abs() < 0.5 {
                continue;
            }
            let second = edge(hint.position + hint.width);
            if touched.insert(coordinate(second[0])) {
                instruct(&mut code, &second, MDRP_STEM)?;
            }
        }
        if !code.is_empty() {
            out.u8(vector).raw(&code).u8(interpolate);
        }
    }
    Ok(out)
}

/// Smooth rendering at all sizes; the program switches drop-out control on.
pub fn gasp_and_prep() -> (Vec<u8>, Vec<u8>) {
    let mut gasp = Vec::new();
    gasp.u16(1).u16(1).u16(0xFFFF).u16(0x000F);
    (gasp, vec![0xB8, 0x01, 0xFF, 0x85, 0xB0, 0x04, 0x8D])
}

// ---------------------------------------------------------------------------
// Characters
// ---------------------------------------------------------------------------

pub fn cmap(map: &BTreeMap<u32, u16>) -> Result<Vec<u8>, String> {
    let bmp = segments(map.range(..0xFFFF));
    let format4 = cmap_format4(&bmp)?;
    let full = map.keys().any(|code| *code > 0xFFFF);
    let format12 = if full {
        cmap_format12(&segments(map.iter()))
    } else {
        Vec::new()
    };
    let mut records: Vec<(u16, u16, bool)> = vec![(0, 3, false), (3, 1, false)];
    if full {
        records.extend([(0, 4, true), (3, 10, true)]);
        records.sort();
    }
    let start = 4 + records.len() * 8;
    let mut out = Vec::new();
    out.u16(0).u16(records.len() as u16);
    for (platform, encoding, full) in records {
        out.u16(platform).u16(encoding);
        out.u32((start + if full { format4.len() } else { 0 }) as u32);
    }
    out.raw(&format4).raw(&format12);
    Ok(out)
}

/// Runs of consecutive code points with consecutive glyphs.
fn segments<'a>(map: impl Iterator<Item = (&'a u32, &'a u16)>) -> Vec<(u32, u32, u16)> {
    let mut segments: Vec<(u32, u32, u16)> = Vec::new();
    for (&code, &glyph) in map {
        match segments.last_mut() {
            Some((start, end, first))
                if code == *end + 1 && u32::from(glyph) == u32::from(*first) + code - *start =>
            {
                *end = code;
            }
            _ => segments.push((code, code, glyph)),
        }
    }
    segments
}

fn cmap_format4(segments: &[(u32, u32, u16)]) -> Result<Vec<u8>, String> {
    let mut segments = segments.to_vec();
    segments.push((0xFFFF, 0xFFFF, 0));
    let count = segments.len();
    let (range, selector, shift) = search_header(count, 2);
    let mut out = Vec::new();
    out.u16(4)
        .u16(small(16 + count * 8)?)
        .u16(0)
        .u16(small(count * 2)?);
    out.u16(range).u16(selector).u16(shift);
    for (_, end, _) in &segments {
        out.u16(*end as u16);
    }
    out.u16(0);
    for (start, _, _) in &segments {
        out.u16(*start as u16);
    }
    for (start, _, glyph) in &segments {
        // The closing segment must lead to glyph 0.
        out.u16(if *start == 0xFFFF {
            1
        } else {
            glyph.wrapping_sub(*start as u16)
        });
    }
    out.raw(&vec![0; count * 2]);
    Ok(out)
}

fn cmap_format12(segments: &[(u32, u32, u16)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.u16(12)
        .u16(0)
        .u32((16 + segments.len() * 12) as u32)
        .u32(0);
    out.u32(segments.len() as u32);
    for (start, end, glyph) in segments {
        out.u32(*start).u32(*end).u32(u32::from(*glyph));
    }
    out
}

/// `searchRange`, `entrySelector` and `rangeShift` of a sorted list.
pub fn search_header(count: usize, size: usize) -> (u16, u16, u16) {
    let selector = count.max(1).ilog2();
    let range = (1usize << selector) * size;
    (
        range as u16,
        selector as u16,
        (count * size).saturating_sub(range) as u16,
    )
}

// ---------------------------------------------------------------------------
// post and OS/2
// ---------------------------------------------------------------------------

/// `with_names` stores the glyph names; CFF fonts have them in their own table.
pub fn post(
    set: &GlyphSet,
    master: &Master,
    vertical: &Vertical,
    with_names: bool,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.u32(if with_names { 0x0002_0000 } else { 0x0003_0000 });
    out.fixed(master.italic_angle);
    // Here the position is the top of the line, in the parameter its centre.
    out.unit(vertical.underline_position + vertical.underline_thickness / 2.0);
    out.unit(vertical.underline_thickness);
    out.u32(u32::from(is_monospaced(set))).raw(&[0; 16]);
    if with_names {
        out.u16(small(set.glyphs.len())?);
        let mut strings = Vec::new();
        for (index, glyph) in set.glyphs.iter().enumerate() {
            if index == 0 {
                out.u16(0);
                continue;
            }
            // 258 names are predefined; our own follow in glyph order.
            out.u16(small(257 + index)?);
            strings
                .u8(glyph.export_name.len() as u8)
                .raw(glyph.export_name.as_bytes());
        }
        out.raw(&strings);
    }
    Ok(out)
}

/// All encoded glyphs with a width share one advance.
fn is_monospaced(set: &GlyphSet) -> bool {
    let mut advances = set
        .glyphs
        .iter()
        .filter(|glyph| !glyph.unicodes.is_empty())
        .flat_map(|glyph| &glyph.sources)
        .map(|source| source.advance)
        .filter(|advance| *advance > 0.0);
    let Some(first) = advances.next() else {
        return false;
    };
    let mut count = 1;
    advances.all(|advance| {
        count += 1;
        advance == first
    }) && count > 1
}

pub fn os2(
    font: &Font,
    master: &Master,
    style: &Style,
    vertical: &Vertical,
    set: &GlyphSet,
    map: &BTreeMap<u32, u16>,
    context: usize,
) -> Result<Vec<u8>, String> {
    let parameters = Parameters(font);
    let upem = font.units_per_em;
    let slope = (-master.italic_angle).to_radians().tan();
    let (_, link) = style.four_style_names();
    let weight = parameters.number("weightClass")?.unwrap_or(master.weight);
    let width = match parameters.number("widthClass")? {
        Some(class) => class.round().clamp(1.0, 9.0) as u16,
        None => width_class(master.width),
    };

    let mut out = Vec::with_capacity(96);
    out.u16(4);
    let advances: Vec<f64> = set
        .glyphs
        .iter()
        .map(|glyph| glyph.default_source().advance)
        .filter(|advance| *advance > 0.0)
        .collect();
    out.unit(advances.iter().sum::<f64>() / advances.len().max(1) as f64);
    out.u16(to_u16(weight.clamp(1.0, 1000.0))).u16(width);
    out.u16(to_u16(parameters.number("fsType")?.unwrap_or(0.0)));
    // Subscript and superscript: size, then offset along the slant.
    for (size, offset) in [(0.65, -0.075), (0.65, 0.35)] {
        out.unit(upem * size).unit(upem * 0.6);
        out.unit(upem * offset * slope)
            .unit(upem * f64::abs(offset));
    }
    let x_height = if master.x_height > 0.0 {
        master.x_height
    } else {
        upem * 0.5
    };
    let strike = parameters
        .number("strikeoutSize")?
        .unwrap_or(vertical.underline_thickness);
    out.unit(strike);
    out.unit(
        parameters
            .number("strikeoutPosition")?
            .unwrap_or(x_height * 0.5 + strike / 2.0),
    );
    out.i16(0);
    let panose = parameters.panose()?.unwrap_or([
        0,
        0,
        0,
        if is_monospaced(set) { 9 } else { 0 },
        0,
        0,
        0,
        0,
        0,
        0,
    ]);
    out.raw(&panose);
    for word in unicode_ranges(map) {
        out.u32(word);
    }
    out.raw(&parameters.vendor()?);
    let mut selection = 0u16;
    if link.contains("Italic") {
        selection |= 1;
    }
    if link.contains("Bold") {
        selection |= 1 << 5;
    }
    if link == "Regular" {
        selection |= 1 << 6;
    }
    // Line spacing follows the typographic metrics on every system.
    selection |= 1 << 7;
    out.u16(selection);
    let code = |code: Option<&u32>| code.map_or(0, |code| (*code).min(0xFFFF) as u16);
    out.u16(code(map.keys().next()))
        .u16(code(map.keys().next_back()));
    let (ascender, descender, gap) = vertical.typo;
    out.unit(ascender).unit(descender).unit(gap);
    out.u16(to_u16(vertical.win.0)).u16(to_u16(vertical.win.1));
    for word in code_pages(map) {
        out.u32(word);
    }
    out.unit(master.x_height).unit(master.cap_height);
    out.u16(0)
        .u16(if map.contains_key(&0x20) { 0x20 } else { 0 });
    out.u16(small(context)?);
    Ok(out)
}

fn width_class(width: f64) -> u16 {
    const WIDTHS: [f64; 9] = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
    (0..WIDTHS.len())
        .min_by(|a, b| {
            (WIDTHS[*a] - width)
                .abs()
                .total_cmp(&(WIDTHS[*b] - width).abs())
        })
        .map_or(5, |index| index as u16 + 1)
}

/// Bits of `ulUnicodeRange` and the blocks that set them.
const UNICODE_RANGES: &[(u8, u32, u32)] = &[
    (0, 0x0000, 0x007F),
    (1, 0x0080, 0x00FF),
    (2, 0x0100, 0x017F),
    (3, 0x0180, 0x024F),
    (4, 0x0250, 0x02AF),
    (4, 0x1D00, 0x1DBF),
    (5, 0x02B0, 0x02FF),
    (5, 0xA700, 0xA71F),
    (6, 0x0300, 0x036F),
    (6, 0x1DC0, 0x1DFF),
    (7, 0x0370, 0x03FF),
    (8, 0x2C80, 0x2CFF),
    (9, 0x0400, 0x052F),
    (9, 0x2DE0, 0x2DFF),
    (9, 0xA640, 0xA69F),
    (10, 0x0530, 0x058F),
    (11, 0x0590, 0x05FF),
    (12, 0xA500, 0xA63F),
    (13, 0x0600, 0x06FF),
    (13, 0x0750, 0x077F),
    (14, 0x07C0, 0x07FF),
    (15, 0x0900, 0x097F),
    (16, 0x0980, 0x09FF),
    (17, 0x0A00, 0x0A7F),
    (18, 0x0A80, 0x0AFF),
    (19, 0x0B00, 0x0B7F),
    (20, 0x0B80, 0x0BFF),
    (21, 0x0C00, 0x0C7F),
    (22, 0x0C80, 0x0CFF),
    (23, 0x0D00, 0x0D7F),
    (24, 0x0E00, 0x0E7F),
    (25, 0x0E80, 0x0EFF),
    (26, 0x10A0, 0x10FF),
    (26, 0x2D00, 0x2D2F),
    (27, 0x1B00, 0x1B7F),
    (28, 0x1100, 0x11FF),
    (29, 0x1E00, 0x1EFF),
    (29, 0x2C60, 0x2C7F),
    (29, 0xA720, 0xA7FF),
    (30, 0x1F00, 0x1FFF),
    (31, 0x2000, 0x206F),
    (31, 0x2E00, 0x2E7F),
    (32, 0x2070, 0x209F),
    (33, 0x20A0, 0x20CF),
    (34, 0x20D0, 0x20FF),
    (35, 0x2100, 0x214F),
    (36, 0x2150, 0x218F),
    (37, 0x2190, 0x21FF),
    (37, 0x27F0, 0x27FF),
    (37, 0x2900, 0x297F),
    (37, 0x2B00, 0x2BFF),
    (38, 0x2200, 0x22FF),
    (38, 0x27C0, 0x27EF),
    (38, 0x2980, 0x2AFF),
    (39, 0x2300, 0x23FF),
    (40, 0x2400, 0x243F),
    (41, 0x2440, 0x245F),
    (42, 0x2460, 0x24FF),
    (43, 0x2500, 0x257F),
    (44, 0x2580, 0x259F),
    (45, 0x25A0, 0x25FF),
    (46, 0x2600, 0x26FF),
    (47, 0x2700, 0x27BF),
    (48, 0x3000, 0x303F),
    (49, 0x3040, 0x309F),
    (50, 0x30A0, 0x30FF),
    (50, 0x31F0, 0x31FF),
    (51, 0x3100, 0x312F),
    (51, 0x31A0, 0x31BF),
    (52, 0x3130, 0x318F),
    (53, 0xA840, 0xA87F),
    (54, 0x3200, 0x32FF),
    (55, 0x3300, 0x33FF),
    (56, 0xAC00, 0xD7AF),
    (57, 0x10000, 0x10FFFF),
    (58, 0x10900, 0x1091F),
    (59, 0x2E80, 0x2FDF),
    (59, 0x2FF0, 0x2FFF),
    (59, 0x3190, 0x319F),
    (59, 0x3400, 0x4DBF),
    (59, 0x4E00, 0x9FFF),
    (59, 0x20000, 0x2A6DF),
    (60, 0xE000, 0xF8FF),
    (61, 0x31C0, 0x31EF),
    (61, 0xF900, 0xFAFF),
    (61, 0x2F800, 0x2FA1F),
    (62, 0xFB00, 0xFB4F),
    (63, 0xFB50, 0xFDFF),
    (64, 0xFE20, 0xFE2F),
    (65, 0xFE10, 0xFE1F),
    (65, 0xFE30, 0xFE4F),
    (66, 0xFE50, 0xFE6F),
    (67, 0xFE70, 0xFEFF),
    (68, 0xFF00, 0xFFEF),
    (69, 0xFFF0, 0xFFFF),
    (70, 0x0F00, 0x0FFF),
    (71, 0x0700, 0x074F),
    (72, 0x0780, 0x07BF),
    (73, 0x0D80, 0x0DFF),
    (74, 0x1000, 0x109F),
    (75, 0x1200, 0x139F),
    (75, 0x2D80, 0x2DDF),
    (76, 0x13A0, 0x13FF),
    (77, 0x1400, 0x167F),
    (78, 0x1680, 0x169F),
    (79, 0x16A0, 0x16FF),
    (80, 0x1780, 0x17FF),
    (80, 0x19E0, 0x19FF),
    (81, 0x1800, 0x18AF),
    (82, 0x2800, 0x28FF),
    (83, 0xA000, 0xA4CF),
    (84, 0x1700, 0x177F),
    (85, 0x10300, 0x1032F),
    (86, 0x10330, 0x1034F),
    (87, 0x10400, 0x1044F),
    (88, 0x1D000, 0x1D24F),
    (89, 0x1D400, 0x1D7FF),
    (90, 0xF0000, 0xFFFFD),
    (90, 0x100000, 0x10FFFD),
    (91, 0xFE00, 0xFE0F),
    (91, 0xE0100, 0xE01EF),
    (92, 0xE0000, 0xE007F),
    (93, 0x1900, 0x194F),
    (94, 0x1950, 0x197F),
    (95, 0x1980, 0x19DF),
    (96, 0x1A00, 0x1A1F),
    (97, 0x2C00, 0x2C5F),
    (98, 0x2D30, 0x2D7F),
    (99, 0x4DC0, 0x4DFF),
    (100, 0xA800, 0xA82F),
    (101, 0x10000, 0x1013F),
    (102, 0x10140, 0x1018F),
    (103, 0x10380, 0x1039F),
    (104, 0x103A0, 0x103DF),
    (105, 0x10450, 0x1047F),
    (106, 0x10480, 0x104AF),
    (107, 0x10800, 0x1083F),
    (108, 0x10A00, 0x10A5F),
    (109, 0x1D300, 0x1D35F),
    (110, 0x12000, 0x1247F),
    (111, 0x1D360, 0x1D37F),
    (112, 0x1B80, 0x1BBF),
    (113, 0x1C00, 0x1C4F),
    (114, 0x1C50, 0x1C7F),
    (115, 0xA880, 0xA8DF),
    (116, 0xA900, 0xA92F),
    (117, 0xA930, 0xA95F),
    (118, 0xAA00, 0xAA5F),
    (119, 0x10190, 0x101CF),
    (120, 0x101D0, 0x101FF),
    (121, 0x102A0, 0x102DF),
    (121, 0x10280, 0x1029F),
    (121, 0x10920, 0x1093F),
    (122, 0x1F030, 0x1F09F),
    (122, 0x1F000, 0x1F02F),
];

fn unicode_ranges(map: &BTreeMap<u32, u16>) -> [u32; 4] {
    let mut words = [0u32; 4];
    for (bit, start, end) in UNICODE_RANGES {
        if map.range(*start..=*end).next().is_some() {
            words[usize::from(bit / 32)] |= 1 << (bit % 32);
        }
    }
    words
}

/// Code pages are announced by one letter that only they contain, as the common
/// font tools do it.
fn code_pages(map: &BTreeMap<u32, u16>) -> [u32; 2] {
    let has = |ch: char| map.contains_key(&(ch as u32));
    let ascii = (0x20..0x7F).all(|code| map.contains_key(&code));
    let lines = has('┤');
    let root = has('√');
    let rules: [(u32, bool); 34] = [
        (0, ascii && has('Þ')),
        (1, ascii && has('Ľ')),
        (2, has('Б') || has('б')),
        (3, has('Ά') || has('α')),
        (4, ascii && has('İ')),
        (5, has('א')),
        (6, has('ر')),
        (7, ascii && has('ŗ')),
        (8, ascii && has('₫')),
        (16, has('ๅ')),
        (17, has('エ')),
        (18, has('ㄅ')),
        (19, has('ㄱ')),
        (20, has('央')),
        (21, has('곴')),
        (29, ascii && has('‰') && has('∑')),
        (30, ascii && has('♥')),
        (48, has('Ά') && lines && has('½')),
        (49, has('Б') && lines && has('╜')),
        (50, ascii && lines && has('Å') && has('√')),
        (51, has('ر') && root),
        (52, ascii && lines && root && has('¢')),
        (53, has('א') && lines && root),
        (54, ascii && lines && has('þ')),
        (55, ascii && lines && has('Ã')),
        (56, ascii && lines && has('İ')),
        (57, has('Б') && lines && has('Ѕ')),
        (58, ascii && lines && has('Ľ')),
        (59, ascii && lines && has('ŗ')),
        (60, has('Ά') && lines && root),
        (61, has('ر') && lines),
        (62, ascii && lines && has('é') && root),
        (63, ascii && lines && root),
        // Symbol fonts: nothing but private characters.
        (
            31,
            !map.is_empty() && map.keys().all(|code| (0xE000..=0xF8FF).contains(code)),
        ),
    ];
    let mut words = [0u32; 2];
    for (bit, applies) in rules {
        if applies {
            words[(bit / 32) as usize] |= 1 << (bit % 32);
        }
    }
    // Windows does not offer fonts that claim no code page at all.
    if words == [0, 0] {
        words[0] = 1;
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_linked_for_four_style_menus() {
        let names = |name: &str| {
            let (family, style) = Style::new("Aster", name).four_style_names();
            format!("{family}|{style}")
        };
        assert_eq!(names(""), "Aster|Regular");
        assert_eq!(names("Bold"), "Aster|Bold");
        assert_eq!(names("Bold Italic"), "Aster|Bold Italic");
        assert_eq!(names("Light"), "Aster Light|Regular");
        assert_eq!(names("Light Italic"), "Aster Light|Italic");
        assert_eq!(names("Black"), "Aster Black|Regular");
        let mut heavy = Style::new("Aster", "Heavy");
        heavy.linked_to = "Book".to_string();
        heavy.bold = true;
        assert_eq!(heavy.four_style_names(), ("Aster Book".to_string(), "Bold"));
        assert_eq!(
            Style::new("Über Äster", "Semi Bold").postscript_name(),
            "berster-SemiBold"
        );
    }

    #[test]
    fn dates_are_counted_from_1970() {
        assert_eq!(creation_seconds("1970-01-01"), Some(0));
        assert_eq!(
            creation_seconds("2024-10-04 12:00:00"),
            Some(20_000 * 86_400)
        );
        assert_eq!(creation_seconds("2000-03-01"), Some(951_868_800));
        assert_eq!(creation_seconds("gestern"), None);
    }

    #[test]
    fn unicode_ranges_follow_the_character_map() {
        let greek: BTreeMap<u32, u16> = [(0x3B1, 1), (0x3B2, 2)].into();
        assert_eq!(unicode_ranges(&greek), [1 << 7, 0, 0, 0]);
        let emoji: BTreeMap<u32, u16> = [(0x1F600, 1)].into();
        assert_eq!(unicode_ranges(&emoji), [0, 1 << 25, 0, 0]);
        let mut latin: BTreeMap<u32, u16> = (0x20..0x7F).map(|code| (code, 1)).collect();
        assert_eq!(code_pages(&latin), [1, 0]);
        latin.insert('Ľ' as u32, 1);
        latin.insert('Б' as u32, 1);
        assert_eq!(code_pages(&latin), [0b110, 0]);
    }

    #[test]
    fn equal_names_share_their_text() {
        let mut names = Names::default();
        names.set(1, "Aster");
        names.set(16, "Aster");
        names.set(13, "  ");
        assert_eq!(names.add("Weight").unwrap(), 256);
        assert_eq!(names.add("Width").unwrap(), 257);
        assert_eq!(names.add("Weight").unwrap(), 256);
        let table = names.build().unwrap();
        assert_eq!(
            table.len(),
            6 + 4 * 12 + 2 * ("Aster".len() + "Weight".len() + "Width".len())
        );
    }
}
