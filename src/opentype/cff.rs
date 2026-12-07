//! CFF 1 table writer for single-master OpenType export.
//!
//! Runes stores cubic outlines, so CFF is a lossless target: every path becomes
//! a Type 2 charstring with relative lines and curves. Glyph names are written
//! as custom strings, which keeps them intact without the standard names.

use crate::model::{AlignmentZone, HintAxis, RPath};
use crate::tr;

use super::glyphs::{Glyph, GlyphSet};
use super::tables::Extents;
use super::write::{small, to_i16, to_u16, Bytes};

/// First number available for custom strings.
const CUSTOM_STRINGS: usize = 391;

pub fn cff(
    set: &GlyphSet,
    extents: &Extents,
    upem: f64,
    name: &str,
    zones: &[AlignmentZone],
) -> Result<Vec<u8>, String> {
    let strings: Vec<Vec<u8>> = set
        .glyphs
        .iter()
        .skip(1)
        .map(|glyph| glyph.export_name.as_bytes().to_vec())
        .collect();
    if CUSTOM_STRINGS + strings.len() > 65_000 {
        return Err(tr!("The font has more than {} glyphs.", 64_609));
    }
    let name_index = index(&[name.as_bytes().to_vec()])?;
    let strings_index = index(&strings)?;
    let global_subroutines = index(&[])?;
    let charstrings: Vec<Vec<u8>> = set
        .glyphs
        .iter()
        .map(charstring)
        .collect::<Result<_, _>>()?;
    let charstrings_index = index(&charstrings)?;
    let mut charset = Vec::new();
    if strings.is_empty() {
        charset.u8(0);
    } else {
        // The names are numbered in glyph order: a single range.
        charset
            .u8(2)
            .u16(CUSTOM_STRINGS as u16)
            .u16(small(strings.len() - 1)?);
    }
    let private = private_dict(zones);

    let top = |offset: usize| {
        let charstrings = offset + charset.len();
        top_dict(
            offset,
            charstrings,
            charstrings + charstrings_index.len(),
            private.len(),
            upem,
            extents,
        )
    };
    // Offsets always take five bytes, so the length does not depend on them.
    let top_length = index(&[top(0)])?.len();
    let start = 4 + name_index.len() + top_length + strings_index.len() + global_subroutines.len();

    let mut out = Vec::new();
    out.raw(&[1, 0, 4, 4]);
    out.raw(&name_index).raw(&index(&[top(start)])?);
    out.raw(&strings_index).raw(&global_subroutines);
    out.raw(&charset).raw(&charstrings_index).raw(&private);
    Ok(out)
}

/// The Private DICT: the alignment zones as `BlueValues` (the baseline zone
/// and those above) and `OtherBlues` (those below the baseline), then the
/// widths.
fn private_dict(zones: &[AlignmentZone]) -> Vec<u8> {
    let mut out = Vec::new();
    let (blues, others) = blue_values(zones);
    for (values, operator) in [(&blues, 6u8), (&others, 7u8)] {
        if values.is_empty() {
            continue;
        }
        // Each number is stored as the difference to the one before.
        let mut previous = 0;
        for value in values {
            dict_int(&mut out, value - previous);
            previous = *value;
        }
        out.push(operator);
    }
    // Zones taller than the default scale allows switch overshoot
    // suppression off at all sizes; a smaller scale keeps it working.
    let tallest = blues
        .chunks(2)
        .chain(others.chunks(2))
        .map(|pair| pair[1] - pair[0])
        .max()
        .unwrap_or(0);
    if f64::from(tallest) * 0.039625 >= 1.0 {
        dict_real(&mut out, 0.99 / f64::from(tallest + 1));
        out.raw(&[12, 9]); // BlueScale
    }
    dict_int(&mut out, 0);
    out.push(20); // defaultWidthX
    dict_int(&mut out, 0);
    out.push(21); // nominalWidthX
    out
}

/// Edges of the zones in font units, `BlueValues` first and `OtherBlues`
/// second, each as bottom, top, bottom, top … from low to high. Zones that
/// touch or overlap a lower one are left out, and each list keeps to the
/// limits of the format (seven and five zones).
pub fn blue_values(zones: &[AlignmentZone]) -> (Vec<i32>, Vec<i32>) {
    let mut sorted: Vec<(i32, i32, bool)> = zones
        .iter()
        .map(|zone| {
            let (bottom, top) = zone.edges();
            let other = zone.position < 0.0 && zone.size <= 0.0;
            (bottom.round() as i32, top.round() as i32, other)
        })
        .collect();
    sorted.sort();
    let (mut blues, mut others) = (Vec::new(), Vec::new());
    // BlueFuzz is 1: zones need three units between them.
    let mut last_top = i32::MIN;
    for (bottom, top, other) in sorted {
        if last_top != i32::MIN && bottom <= last_top + 2 {
            continue;
        }
        let list: &mut Vec<i32> = if other { &mut others } else { &mut blues };
        if list.len() >= if other { 10 } else { 14 } {
            continue;
        }
        list.extend([bottom, top]);
        last_top = top;
    }
    (blues, others)
}

fn top_dict(
    charset: usize,
    charstrings: usize,
    private: usize,
    private_length: usize,
    upem: f64,
    extents: &Extents,
) -> Vec<u8> {
    let mut out = Vec::new();
    if upem != 1000.0 {
        for value in [1.0 / upem, 0.0, 0.0, 1.0 / upem, 0.0, 0.0] {
            dict_real(&mut out, value);
        }
        out.raw(&[12, 7]); // FontMatrix
    }
    let (x_min, y_min, x_max, y_max) = extents.all;
    for value in [x_min, y_min, x_max, y_max] {
        dict_int(&mut out, i32::from(value));
    }
    out.push(5); // FontBBox
    dict_int(&mut out, charset as i32);
    out.push(15);
    dict_int(&mut out, charstrings as i32);
    out.push(17);
    dict_int(&mut out, private_length as i32);
    dict_int(&mut out, private as i32);
    out.push(18);
    out
}

fn index(items: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.u16(small(items.len())?);
    if items.is_empty() {
        return Ok(out);
    }
    let last = items.iter().map(Vec::len).sum::<usize>() + 1;
    let size = (1..=4).find(|size| last < 1 << (8 * size)).unwrap_or(4);
    out.u8(size as u8);
    let mut offset = 1;
    let push = |offset: usize, out: &mut Vec<u8>| {
        out.raw(&(offset as u32).to_be_bytes()[4 - size..]);
    };
    push(offset, &mut out);
    for item in items {
        offset += item.len();
        push(offset, &mut out);
    }
    for item in items {
        out.raw(item);
    }
    Ok(out)
}

fn charstring(glyph: &Glyph) -> Result<Vec<u8>, String> {
    let source = glyph.default_source();
    let mut out = Vec::new();
    // The width stands in front of the first operator, whatever that is.
    let mut width = Some(i32::from(to_u16(source.advance))).filter(|width| *width != 0);
    for (axis, operator) in [(HintAxis::Horizontal, 1), (HintAxis::Vertical, 3)] {
        let stems = stems(glyph, axis);
        for chunk in stems.chunks(20) {
            if let Some(width) = width.take() {
                charstring_int(&mut out, width);
            }
            for value in chunk.iter().flat_map(|(delta, width)| [*delta, *width]) {
                charstring_int(&mut out, value);
            }
            out.push(operator);
        }
    }
    let mut current = (0i32, 0i32);
    let mut step = |out: &mut Vec<u8>, x: f64, y: f64| {
        let next = (i32::from(to_i16(x)), i32::from(to_i16(y)));
        charstring_int(out, next.0 - current.0);
        charstring_int(out, next.1 - current.1);
        current = next;
    };
    for path in source.paths.iter().filter(|path| RPath::is_fillable(path)) {
        if let Some(width) = width.take() {
            charstring_int(&mut out, width);
        }
        let first = path.nodes[0].pos;
        step(&mut out, first.x, first.y);
        out.push(21); // rmoveto
        for (from, to) in path.segments() {
            let [_, p1, p2, p3] = path.segment_points(from, to);
            if !path.is_line_segment(from, to) {
                step(&mut out, p1.x, p1.y);
                step(&mut out, p2.x, p2.y);
                step(&mut out, p3.x, p3.y);
                out.push(8); // rrcurveto
            } else if to != 0 {
                // A closing line is implied.
                step(&mut out, p3.x, p3.y);
                out.push(5); // rlineto
            }
        }
    }
    if let Some(width) = width.take() {
        charstring_int(&mut out, width);
    }
    out.push(14); // endchar
    if out.len() > usize::from(u16::MAX) {
        return Err(tr!(
            "{}: the outline is too complex for an OTF font",
            glyph.name
        ));
    }
    Ok(out)
}

/// Stem hints as distance from the previous stem and thickness. Stems that
/// overlap another one cannot be active together and are left out.
fn stems(glyph: &Glyph, axis: HintAxis) -> Vec<(i32, i32)> {
    let mut stems: Vec<(i32, i32)> = glyph
        .default_source()
        .hints
        .iter()
        .filter(|hint| hint.axis == axis && hint.width.abs() >= 1.0)
        .map(|hint| {
            let (a, b) = (hint.position, hint.position + hint.width);
            (i32::from(to_i16(a.min(b))), i32::from(to_i16(a.max(b))))
        })
        .collect();
    stems.sort();
    let mut result = Vec::new();
    let mut end = 0;
    for (low, high) in stems {
        if result.is_empty() || low > end {
            result.push((low - end, high - low));
            end = high;
        }
    }
    result.truncate(48);
    result
}

fn charstring_int(out: &mut Vec<u8>, value: i32) {
    match value {
        -107..=107 => out.push((value + 139) as u8),
        108..=1131 => {
            let value = value - 108;
            out.raw(&[(247 + value / 256) as u8, (value % 256) as u8]);
        }
        -1131..=-108 => {
            let value = -value - 108;
            out.raw(&[(251 + value / 256) as u8, (value % 256) as u8]);
        }
        // Distances beyond 16 bits do not fit the format; `to_i16` limits the
        // points, so this only happens between two extremes.
        _ => {
            out.u8(28).i16(value.clamp(-32_768, 32_767) as i16);
        }
    }
}

fn dict_int(out: &mut Vec<u8>, value: i32) {
    out.u8(29).u32(value as u32);
}

fn dict_real(out: &mut Vec<u8>, value: f64) {
    let text = format!("{value:.12}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let mut nibbles: Vec<u8> = text
        .bytes()
        .filter_map(|byte| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'.' => Some(0x0A),
            b'-' => Some(0x0E),
            _ => None,
        })
        .collect();
    nibbles.push(0x0F);
    if nibbles.len() % 2 == 1 {
        nibbles.push(0x0F);
    }
    out.push(30);
    out.extend(nibbles.chunks(2).map(|pair| pair[0] << 4 | pair[1]));
}

#[cfg(test)]
mod tests {
    use super::super::glyphs::Source;
    use super::*;
    use crate::model::{Category, Hint};

    fn glyph(hints: Vec<Hint>) -> Glyph {
        Glyph {
            name: "A".to_string(),
            export_name: "A".to_string(),
            unicodes: vec![0x41],
            category: Category::Letter,
            script: String::new(),
            left_group: String::new(),
            right_group: String::new(),
            sources: vec![Source {
                advance: 600.0,
                paths: vec![RPath::rectangle(10.0, 20.0, 100.0, 200.0)],
                hints,
                ..Source::default()
            }],
            quadratics: Vec::new(),
            color: None,
            uncolored_at: None,
        }
    }

    #[test]
    fn closing_lines_are_implied() {
        let data = charstring(&glyph(Vec::new())).unwrap();
        assert_eq!(
            data.iter().filter(|byte| **byte == 5).count(),
            3,
            "{data:?}"
        );
        assert_eq!(data.last(), Some(&14));
    }

    #[test]
    fn stems_are_relative_and_never_overlap() {
        let hints = vec![
            Hint::new(HintAxis::Horizontal, 200.0, 50.0),
            Hint::new(HintAxis::Horizontal, 0.0, 50.0),
            Hint::new(HintAxis::Horizontal, 20.0, 50.0),
            Hint::new(HintAxis::Vertical, 70.0, 40.0),
        ];
        let glyph = glyph(hints);
        assert_eq!(stems(&glyph, HintAxis::Horizontal), [(0, 50), (150, 50)]);
        assert_eq!(stems(&glyph, HintAxis::Vertical), [(70, 40)]);
        let data = charstring(&glyph).unwrap();
        // 600 as width, then the stems.
        assert_eq!(&data[..3], &[248, 236, 139]);
    }

    #[test]
    fn small_numbers_keep_their_precision() {
        let mut out = Vec::new();
        dict_real(&mut out, 1.0 / 2048.0);
        assert_eq!(out, [30, 0x0A, 0x00, 0x04, 0x88, 0x28, 0x12, 0x5F]);
    }
}
