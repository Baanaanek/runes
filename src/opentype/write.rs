//! Big-endian writing helpers shared by all tables.

use crate::i18n::t;

/// Appends numbers the way OpenType stores them.
pub trait Bytes {
    fn u8(&mut self, value: u8) -> &mut Self;
    fn u16(&mut self, value: u16) -> &mut Self;
    fn i16(&mut self, value: i16) -> &mut Self;
    fn u32(&mut self, value: u32) -> &mut Self;
    fn raw(&mut self, bytes: &[u8]) -> &mut Self;

    /// Rounds and limits a coordinate to the range fonts can store.
    fn unit(&mut self, value: f64) -> &mut Self {
        self.i16(to_i16(value))
    }

    /// 16.16 fixed point.
    fn fixed(&mut self, value: f64) -> &mut Self {
        self.u32((value * 65_536.0).round() as i32 as u32)
    }

    /// 2.14 fixed point for normalized coordinates.
    fn f2dot14(&mut self, value: f64) -> &mut Self {
        self.i16((value * 16_384.0).round().clamp(-32_768.0, 32_767.0) as i16)
    }
}

impl Bytes for Vec<u8> {
    fn u8(&mut self, value: u8) -> &mut Self {
        self.push(value);
        self
    }
    fn u16(&mut self, value: u16) -> &mut Self {
        self.extend_from_slice(&value.to_be_bytes());
        self
    }
    fn i16(&mut self, value: i16) -> &mut Self {
        self.extend_from_slice(&value.to_be_bytes());
        self
    }
    fn u32(&mut self, value: u32) -> &mut Self {
        self.extend_from_slice(&value.to_be_bytes());
        self
    }
    fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.extend_from_slice(bytes);
        self
    }
}

pub fn to_i16(value: f64) -> i16 {
    value.round().clamp(-32_768.0, 32_767.0) as i16
}

pub fn to_u16(value: f64) -> u16 {
    value.round().clamp(0.0, 65_535.0) as u16
}

/// A 16-bit offset or count. Tables that outgrow it must be reported, never
/// written with a wrapped number.
pub fn small(value: usize) -> Result<u16, String> {
    u16::try_from(value).map_err(|_| {
        t("The font is too complex for this format: a table exceeds its size limit.").to_string()
    })
}

pub fn pad(bytes: &mut Vec<u8>, alignment: usize) {
    while bytes.len() % alignment != 0 {
        bytes.push(0);
    }
}

/// Collects parts behind a header and hands out their offsets. Equal parts are
/// stored once.
#[derive(Default)]
pub struct Pool {
    pub bytes: Vec<u8>,
    known: std::collections::HashMap<Vec<u8>, usize>,
}

impl Pool {
    pub fn add(&mut self, part: Vec<u8>) -> usize {
        if let Some(offset) = self.known.get(&part) {
            return *offset;
        }
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(&part);
        self.known.insert(part, offset);
        offset
    }
}
