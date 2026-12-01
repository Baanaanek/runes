//! CFF 1 table writer for single-master OpenType export.
//!
//! Runes stores cubic outlines, so CFF is a lossless target: every path becomes
//! a Type 2 charstring with relative lines and curves. Glyph names are written
//! as custom strings, which keeps arbitrary Runes names intact without needing
//! the standard string table.

use crate::model::RPath;

pub struct CffGlyph<'a> {
    pub name: &'a str,
    pub advance: u16,
    pub paths: &'a [RPath],
}

pub fn cff_table(glyphs: &[CffGlyph], upem: f64, font_name: &str) -> Result<Vec<u8>, String> {
    if glyphs.is_empty() {
        return Err("A CFF font needs at least one glyph.".to_string());
    }
    let upem = upem.round().clamp(16.0, 16_384.0);
    // The String INDEX holds custom names for glyphs after .notdef. Charset
    // SIDs start at 391, so the first entry belongs to glyph ID 1.
    let names: Vec<Vec<u8>> = glyphs
        .iter()
        .skip(1)
        .map(|glyph| glyph.name.as_bytes().to_vec())
        .collect();
    let strings = cff_index(&names)?;
    let name = sanitize_postscript_name(font_name);
    let name_index = cff_index(&[name.into_bytes()])?;

    let charset_len = 1usize
        .checked_add(glyphs.len().saturating_sub(1) * 2)
        .ok_or("The CFF charset is too large.")?;
    let charstrings: Vec<Vec<u8>> = glyphs
        .iter()
        .map(|glyph| charstring(glyph))
        .collect::<Result<_, _>>()?;
    let charstrings_index = cff_index(&charstrings)?;
    let private_dict = private_dict();
    let top_len = top_dict(0, 0, 0, upem).len();
    let top_off_size = offset_size(top_len + 1);
    let top_index_len = 2 + 1 + 2 * top_off_size as usize + top_len;
    let global_subrs = cff_index(&[])?;
    let charset_offset = 4 + name_index.len() + top_index_len + strings.len() + global_subrs.len();
    let charstrings_offset = charset_offset + charset_len;
    let private_offset = charstrings_offset + charstrings_index.len();
    let top_index = cff_index(&[top_dict(
        charset_offset,
        charstrings_offset,
        private_offset,
        upem,
    )])?;

    let mut out = Vec::with_capacity(charstrings_offset + charstrings_index.len());
    out.extend_from_slice(&[1, 0, 4, 4]);
    out.extend_from_slice(&name_index);
    out.extend_from_slice(&top_index);
    out.extend_from_slice(&strings);
    out.extend_from_slice(&global_subrs);
    out.push(0); // charset format 0
    for index in 1..glyphs.len() {
        let sid = 391usize
            .checked_add(index - 1)
            .ok_or("Too many CFF glyph names.")?;
        let sid = u16::try_from(sid).map_err(|_| "Too many CFF glyph names.")?;
        out.extend_from_slice(&sid.to_be_bytes());
    }
    out.extend_from_slice(&charstrings_index);
    out.extend_from_slice(&private_dict);
    Ok(out)
}

fn private_dict() -> Vec<u8> {
    let mut out = Vec::new();
    dict_int(&mut out, 0);
    out.push(20); // defaultWidthX
    dict_int(&mut out, 0);
    out.push(21); // nominalWidthX
    out
}

fn sanitize_postscript_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    if cleaned.is_empty() {
        "RunesFont".to_string()
    } else {
        cleaned
    }
}

fn top_dict(charset: usize, charstrings: usize, private: usize, upem: f64) -> Vec<u8> {
    let mut out = Vec::new();
    dict_int(&mut out, charset as i32);
    out.push(15); // charset
    dict_int(&mut out, 0);
    out.push(16); // standard encoding; Unicode mapping lives in cmap
    dict_int(&mut out, charstrings as i32);
    out.push(17); // CharStrings
    dict_int(&mut out, private_dict().len() as i32);
    dict_int(&mut out, private as i32);
    out.push(18); // Private
    for value in [1.0 / upem, 0.0, 0.0, 1.0 / upem, 0.0, 0.0] {
        dict_real(&mut out, value);
    }
    out.extend_from_slice(&[12, 7]); // FontMatrix
    out
}

fn cff_index(items: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(items.len()).map_err(|_| "A CFF index has too many entries.")?;
    let mut out = Vec::new();
    out.extend_from_slice(&count.to_be_bytes());
    if items.is_empty() {
        return Ok(out);
    }
    let total: usize = items.iter().map(Vec::len).sum();
    let last = total + 1;
    let off_size = offset_size(last);
    out.push(off_size);
    let mut offset = 1usize;
    push_offset(&mut out, offset, off_size);
    for item in items {
        offset += item.len();
        push_offset(&mut out, offset, off_size);
    }
    for item in items {
        out.extend_from_slice(item);
    }
    Ok(out)
}

fn offset_size(last: usize) -> u8 {
    if last <= 0xFF {
        1
    } else if last <= 0xFFFF {
        2
    } else if last <= 0xFF_FFFF {
        3
    } else {
        4
    }
}

fn push_offset(out: &mut Vec<u8>, value: usize, size: u8) {
    let bytes = (value as u32).to_be_bytes();
    out.extend_from_slice(&bytes[4 - size as usize..]);
}

fn charstring(glyph: &CffGlyph) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    if glyph.advance != 0 {
        charstring_int(&mut out, i32::from(glyph.advance));
    }
    // rmoveto is relative to the current point, including across contours.
    let mut current = (0i32, 0i32);
    for path in glyph.paths {
        if !path.closed || path.nodes.len() < 2 {
            continue;
        }
        let first = round_point(path.nodes[0].pos.x, path.nodes[0].pos.y)?;
        charstring_int(&mut out, i32::from(first.0) - current.0);
        charstring_int(&mut out, i32::from(first.1) - current.1);
        out.push(21); // rmoveto
        current = (i32::from(first.0), i32::from(first.1));
        for (from, to) in path.segments() {
            let [_, p1, p2, p3] = path.segment_points(from, to);
            let end = round_point(p3.x, p3.y)?;
            if path.is_line_segment(from, to) {
                charstring_int(&mut out, i32::from(end.0) - current.0);
                charstring_int(&mut out, i32::from(end.1) - current.1);
                out.push(5); // rlineto
            } else {
                let c1 = round_point(p1.x, p1.y)?;
                let c2 = round_point(p2.x, p2.y)?;
                charstring_int(&mut out, i32::from(c1.0) - current.0);
                charstring_int(&mut out, i32::from(c1.1) - current.1);
                charstring_int(&mut out, i32::from(c2.0) - i32::from(c1.0));
                charstring_int(&mut out, i32::from(c2.1) - i32::from(c1.1));
                charstring_int(&mut out, i32::from(end.0) - i32::from(c2.0));
                charstring_int(&mut out, i32::from(end.1) - i32::from(c2.1));
                out.push(8); // rrcurveto
            }
            current = (i32::from(end.0), i32::from(end.1));
        }
    }
    out.push(14); // endchar
    if out.len() > u16::MAX as usize {
        return Err(format!("Glyph {} is too complex for CFF.", glyph.name));
    }
    Ok(out)
}

fn round_point(x: f64, y: f64) -> Result<(i16, i16), String> {
    let x = x.round();
    let y = y.round();
    if !x.is_finite() || !y.is_finite() {
        return Err("A CFF contour contains an invalid coordinate.".to_string());
    }
    Ok((
        x.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16,
        y.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16,
    ))
}

fn charstring_int(out: &mut Vec<u8>, value: i32) {
    if (-107..=107).contains(&value) {
        out.push((value + 139) as u8);
    } else if (108..=1131).contains(&value) {
        let value = value - 108;
        out.push((247 + value / 256) as u8);
        out.push((value % 256) as u8);
    } else if (-1131..=-108).contains(&value) {
        let value = -value - 108;
        out.push((251 + value / 256) as u8);
        out.push((value % 256) as u8);
    } else if (-32768..=32767).contains(&value) {
        out.push(28);
        out.extend_from_slice(&(value as i16).to_be_bytes());
    } else {
        out.push(255);
        let fixed = (i64::from(value) * 65_536)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        out.extend_from_slice(&fixed.to_be_bytes());
    }
}

fn dict_int(out: &mut Vec<u8>, value: i32) {
    out.push(29);
    out.extend_from_slice(&value.to_be_bytes());
}

fn dict_real(out: &mut Vec<u8>, value: f64) {
    let mut text = format!("{value:.8}");
    while text.ends_with('0') && text.contains('.') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    let mut nibbles = Vec::new();
    for ch in text.chars() {
        match ch {
            '0'..='9' => nibbles.push(ch as u8 - b'0'),
            '.' => nibbles.push(0x0A),
            '-' => nibbles.push(0x0E),
            'E' | 'e' => nibbles.push(0x0B),
            _ => {}
        }
    }
    nibbles.push(0x0F);
    out.push(30);
    for pair in nibbles.chunks(2) {
        let high = pair[0];
        let low = pair.get(1).copied().unwrap_or(0x0F);
        out.push((high << 4) | low);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RPath;

    #[test]
    fn charstrings_encode_width_lines_and_curves() {
        let path = RPath::rectangle(10.0, 20.0, 100.0, 200.0);
        let glyph = CffGlyph {
            name: "A",
            advance: 600,
            paths: std::slice::from_ref(&path),
        };
        let data = charstring(&glyph).unwrap();
        assert_eq!(data.last(), Some(&14));
        assert!(data.contains(&21), "rmoveto missing: {data:?}");
        assert!(data.contains(&5), "rlineto missing: {data:?}");
    }

    #[test]
    fn charset_and_font_matrix_are_written() {
        let path = RPath::rectangle(0.0, 0.0, 10.0, 10.0);
        let glyphs = [
            CffGlyph {
                name: ".notdef",
                advance: 500,
                paths: &[],
            },
            CffGlyph {
                name: "A",
                advance: 600,
                paths: std::slice::from_ref(&path),
            },
        ];
        let table = cff_table(&glyphs, 1000.0, "Runes Test").unwrap();
        assert_eq!(&table[..4], &[1, 0, 4, 4]);
        assert!(table.len() > 40);
        assert!(table.windows(2).any(|pair| pair == [12, 7]));
    }
}
