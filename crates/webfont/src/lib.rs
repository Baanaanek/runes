//! Wraps finished fonts for the web: WOFF (zlib) and WOFF2 (Brotli).

use std::io::{Error, ErrorKind, Write};

/// Tags that WOFF2 stores as a number.
const KNOWN_TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

struct Table<'a> {
    tag: [u8; 4],
    checksum: u32,
    data: &'a [u8],
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn tables(font: &[u8]) -> Option<Vec<Table<'_>>> {
    let count = usize::from(u16::from_be_bytes(font.get(4..6)?.try_into().ok()?));
    (0..count)
        .map(|index| {
            let at = 12 + index * 16;
            let offset = number(font, at + 8)? as usize;
            let length = number(font, at + 12)? as usize;
            Some(Table {
                tag: font.get(at..at + 4)?.try_into().ok()?,
                checksum: number(font, at + 4)?,
                data: font.get(offset..offset + length)?,
            })
        })
        .collect()
}

fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "invalid font file")
}

/// Appends numbers in the byte order of fonts.
trait Bytes {
    fn u16(&mut self, value: u16) -> &mut Self;
    fn u32(&mut self, value: u32) -> &mut Self;
    fn raw(&mut self, bytes: &[u8]) -> &mut Self;
}

impl Bytes for Vec<u8> {
    fn u16(&mut self, value: u16) -> &mut Self {
        self.raw(&value.to_be_bytes())
    }
    fn u32(&mut self, value: u32) -> &mut Self {
        self.raw(&value.to_be_bytes())
    }
    fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.extend_from_slice(bytes);
        self
    }
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

pub fn woff(font: &[u8]) -> Result<Vec<u8>, Error> {
    let tables = tables(font).ok_or_else(invalid)?;
    let mut directory = Vec::new();
    let mut data = Vec::new();
    let start = 44 + tables.len() * 20;
    for table in &tables {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(table.data)?;
        let compressed = encoder.finish()?;
        // A table that does not get smaller is stored as it is.
        let stored = if compressed.len() < table.data.len() {
            &compressed
        } else {
            table.data
        };
        directory.raw(&table.tag).u32((start + data.len()) as u32);
        directory
            .u32(stored.len() as u32)
            .u32(table.data.len() as u32)
            .u32(table.checksum);
        data.raw(stored);
        pad(&mut data);
    }
    let mut out = Vec::new();
    out.raw(b"wOFF")
        .raw(&font[..4])
        .u32((start + data.len()) as u32);
    out.u16(tables.len() as u16).u16(0).u32(font.len() as u32);
    // Version of the file, then neither metadata nor private data.
    out.u16(1).u16(0).raw(&[0; 20]);
    out.raw(&directory).raw(&data);
    Ok(out)
}

pub fn woff2(font: &[u8]) -> Result<Vec<u8>, Error> {
    let tables = tables(font).ok_or_else(invalid)?;
    let mut directory = Vec::new();
    let mut stream = Vec::new();
    for table in &tables {
        // Version 3 marks outlines that are stored without rearranging them.
        let version: u8 = if matches!(&table.tag, b"glyf" | b"loca") {
            3
        } else {
            0
        };
        match KNOWN_TAGS.iter().position(|known| **known == table.tag) {
            Some(index) => directory.raw(&[version << 6 | index as u8]),
            None => directory.raw(&[version << 6 | 63]).raw(&table.tag),
        };
        base128(table.data.len() as u32, &mut directory);
        let start = stream.len();
        stream.raw(table.data);
        if &table.tag == b"head" && table.data.len() > 17 {
            // Bit 11: the file went through a lossless conversion.
            stream[start + 16] |= 0x08;
        }
    }
    let mut compressed = Vec::new();
    let parameters = brotli::enc::BrotliEncoderParams {
        quality: 11,
        mode: brotli::enc::backward_references::BrotliEncoderMode::BROTLI_MODE_FONT,
        size_hint: stream.len(),
        ..Default::default()
    };
    brotli::BrotliCompress(&mut stream.as_slice(), &mut compressed, &parameters)?;

    let length = (48 + directory.len() + compressed.len()).next_multiple_of(4);
    let mut out = Vec::new();
    out.raw(b"wOF2").raw(&font[..4]).u32(length as u32);
    out.u16(tables.len() as u16).u16(0).u32(font.len() as u32);
    out.u32(compressed.len() as u32).u16(1).u16(0).raw(&[0; 20]);
    out.raw(&directory).raw(&compressed);
    pad(&mut out);
    Ok(out)
}

/// Numbers with seven bits per byte, the most significant ones first.
fn base128(value: u32, out: &mut Vec<u8>) {
    let groups = (1..5)
        .rev()
        .find(|group| value >> (7 * group) != 0)
        .unwrap_or(0);
    for group in (0..=groups).rev() {
        let bits = (value >> (7 * group)) as u8 & 0x7F;
        out.push(bits | if group > 0 { 0x80 } else { 0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn lengths_use_as_few_bytes_as_possible() {
        let encode = |value| {
            let mut out = Vec::new();
            base128(value, &mut out);
            out
        };
        assert_eq!(encode(63), [63]);
        assert_eq!(encode(128), [0x81, 0x00]);
        assert_eq!(encode(16_383), [0xFF, 0x7F]);
        assert_eq!(encode(u32::MAX), [0x8F, 0xFF, 0xFF, 0xFF, 0x7F]);
    }

    /// Three tables; the smallest one does not get shorter by compressing it.
    fn sample() -> Vec<u8> {
        let mut font = vec![0, 1, 0, 0, 0, 3, 0, 32, 0, 1, 0, 16];
        let tables: [(&[u8; 4], Vec<u8>); 3] = [
            (b"Xtra", vec![7; 4]),
            (b"glyf", vec![1; 4000]),
            (b"head", vec![0; 54]),
        ];
        let mut offset = 12 + 3 * 16;
        for (tag, data) in &tables {
            font.raw(*tag)
                .u32(0)
                .u32(offset as u32)
                .u32(data.len() as u32);
            offset += data.len().next_multiple_of(4);
        }
        for (_, data) in tables {
            font.raw(&data);
            pad(&mut font);
        }
        font
    }

    #[test]
    fn broken_fonts_are_refused() {
        let font = sample();
        assert!(woff(&font[..100]).is_err());
        assert!(woff2(b"OTTO").is_err());
    }

    #[test]
    fn compressed_tables_can_be_restored() {
        let font = sample();
        let tables = tables(&font).unwrap();
        let packed = woff(&font).unwrap();
        assert!(packed.len() < font.len());
        assert_eq!(number(&packed, 8), Some(packed.len() as u32));
        for (index, table) in tables.iter().enumerate() {
            let at = 44 + index * 20;
            let offset = number(&packed, at + 4).unwrap() as usize;
            let length = number(&packed, at + 8).unwrap() as usize;
            let stored = &packed[offset..offset + length];
            let mut restored = Vec::new();
            if length == table.data.len() {
                restored.extend(stored);
            } else {
                flate2::read::ZlibDecoder::new(stored)
                    .read_to_end(&mut restored)
                    .unwrap();
            }
            assert_eq!(restored, table.data);
        }

        let packed = woff2(&font).unwrap();
        assert_eq!(&packed[..4], b"wOF2");
        assert_eq!(number(&packed, 8), Some(packed.len() as u32));
        let length = number(&packed, 20).unwrap() as usize;
        let total: usize = tables.iter().map(|table| table.data.len()).sum();
        let mut restored = Vec::new();
        // The directory has one byte and a short length per table.
        let start = (48..packed.len())
            .find(|start| {
                restored.clear();
                packed.get(*start..*start + length).is_some_and(|mut data| {
                    brotli::BrotliDecompress(&mut data, &mut restored).is_ok()
                        && restored.len() == total
                })
            })
            .expect("compressed stream");
        assert!(start >= 48 + tables.len() * 2);
    }
}
