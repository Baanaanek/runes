//! Property lists in the old ASCII format of OpenStep, which Glyphs uses for
//! its sources: `{ key = value; }`, `( item, item )`, quoted or bare text and
//! `<hex data>`. Glyphs 3 writes points as `(1,2,l)`, which are plain lists.

use crate::i18n::t;
use crate::tr;

/// Lists in real sources are a few levels deep; this only stops damaged files
/// from exhausting the stack.
const MAX_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum Plist {
    Dict(Vec<(String, Plist)>),
    Array(Vec<Plist>),
    /// Quoted and bare text alike. Numbers stay text, because `0041` is a hex
    /// code in Glyphs 2 and must not lose its leading zeros.
    String(String),
    Data(Vec<u8>),
}

impl Plist {
    pub fn get(&self, key: &str) -> Option<&Plist> {
        self.entries()
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, Plist)] {
        match self {
            Plist::Dict(entries) => entries,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Plist] {
        match self {
            Plist::Array(items) => items,
            _ => &[],
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Plist::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        let text = self.text()?.trim();
        // `inf` and `nan` would parse, but they are names, not numbers.
        let numeric =
            text.starts_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.'));
        text.parse()
            .ok()
            .filter(|value: &f64| numeric && value.is_finite())
    }

    pub fn text_at(&self, key: &str) -> Option<&str> {
        self.get(key)?.text()
    }

    pub fn number_at(&self, key: &str) -> Option<f64> {
        self.get(key)?.number()
    }
}

/// Where reading stopped, counted from one. Columns count characters.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&tr!(
            "Line {}, column {}: {}",
            self.line,
            self.column,
            self.message
        ))
    }
}

pub fn parse(text: &str) -> Result<Plist, ParseError> {
    let mut parser = Parser {
        text,
        bytes: text.as_bytes(),
        at: 0,
    };
    // A byte order mark is not part of the content.
    if text.starts_with('\u{feff}') {
        parser.at = 3;
    }
    let value = parser.value(0)?;
    parser.skip_space()?;
    if parser.at < parser.bytes.len() {
        return Err(parser.error_at(parser.at, t("Unexpected text after the end.").to_string()));
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
}

/// Characters that end bare text.
fn is_delimiter(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"{}()<>;,=\"'".contains(&byte)
}

impl Parser<'_> {
    fn error_at(&self, at: usize, message: String) -> ParseError {
        let before = &self.text[..at.min(self.text.len())];
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |index| index + 1);
        ParseError {
            line,
            column: before[start..].chars().count() + 1,
            message,
        }
    }

    fn end_error(&self) -> ParseError {
        self.error_at(self.bytes.len(), t("The file ends too early.").to_string())
    }

    fn unexpected(&self) -> ParseError {
        let found = self.text[self.at..].chars().next().unwrap_or(' ');
        self.error_at(self.at, tr!("Unexpected \"{}\".", found))
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn comment_starts(&self) -> bool {
        self.peek() == Some(b'/') && matches!(self.bytes.get(self.at + 1), Some(b'/' | b'*'))
    }

    fn skip_space(&mut self) -> Result<(), ParseError> {
        loop {
            match self.peek() {
                Some(byte) if byte.is_ascii_whitespace() => self.at += 1,
                Some(b'/') if self.bytes.get(self.at + 1) == Some(&b'/') => {
                    while self.peek().is_some_and(|byte| byte != b'\n') {
                        self.at += 1;
                    }
                }
                Some(b'/') if self.bytes.get(self.at + 1) == Some(&b'*') => {
                    let start = self.at;
                    match self.text[self.at + 2..].find("*/") {
                        Some(end) => self.at += end + 4,
                        None => {
                            return Err(
                                self.error_at(start, t("The comment is not closed.").to_string())
                            )
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    /// Skips space and then expects one of the given characters.
    fn expect(&mut self, wanted: u8) -> Result<(), ParseError> {
        self.skip_space()?;
        match self.peek() {
            Some(byte) if byte == wanted => {
                self.at += 1;
                Ok(())
            }
            Some(_) => Err(self.error_at(self.at, tr!("\"{}\" expected.", wanted as char))),
            None => Err(self.end_error()),
        }
    }

    fn value(&mut self, depth: usize) -> Result<Plist, ParseError> {
        self.skip_space()?;
        if depth > MAX_DEPTH {
            return Err(self.error_at(self.at, t("The lists are nested too deeply.").to_string()));
        }
        match self.peek() {
            None => Err(self.end_error()),
            Some(b'{') => self.dict(depth),
            Some(b'(') => self.array(depth),
            Some(b'<') => self.data(),
            Some(quote @ (b'"' | b'\'')) => self.quoted(quote).map(Plist::String),
            Some(_) => self.bare().map(Plist::String),
        }
    }

    fn dict(&mut self, depth: usize) -> Result<Plist, ParseError> {
        self.at += 1;
        let mut entries = Vec::new();
        loop {
            self.skip_space()?;
            let key = match self.peek() {
                None => return Err(self.end_error()),
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Plist::Dict(entries));
                }
                Some(quote @ (b'"' | b'\'')) => self.quoted(quote)?,
                Some(_) => self.bare()?,
            };
            self.expect(b'=')?;
            entries.push((key, self.value(depth + 1)?));
            self.skip_space()?;
            // The last semicolon is required by the format, but its absence
            // leaves nothing in doubt.
            if self.peek() != Some(b'}') {
                self.expect(b';')?;
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Plist, ParseError> {
        self.at += 1;
        let mut items = Vec::new();
        loop {
            self.skip_space()?;
            match self.peek() {
                None => return Err(self.end_error()),
                Some(b')') => {
                    self.at += 1;
                    return Ok(Plist::Array(items));
                }
                _ => items.push(self.value(depth + 1)?),
            }
            self.skip_space()?;
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b')') => {}
                Some(_) => return Err(self.error_at(self.at, tr!("\"{}\" expected.", ","))),
                None => return Err(self.end_error()),
            }
        }
    }

    fn data(&mut self) -> Result<Plist, ParseError> {
        let start = self.at;
        self.at += 1;
        let mut digits = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.end_error()),
                Some(b'>') => break,
                Some(byte) if byte.is_ascii_whitespace() => {}
                Some(byte) if byte.is_ascii_hexdigit() => digits.push(byte),
                Some(_) => return Err(self.unexpected()),
            }
            self.at += 1;
        }
        if digits.len() % 2 != 0 {
            return Err(self.error_at(
                start,
                t("The data has an odd number of digits.").to_string(),
            ));
        }
        self.at += 1;
        let value = |digit: u8| (digit as char).to_digit(16).unwrap_or(0) as u8;
        Ok(Plist::Data(
            digits
                .chunks(2)
                .map(|pair| (value(pair[0]) << 4) | value(pair[1]))
                .collect(),
        ))
    }

    fn bare(&mut self) -> Result<String, ParseError> {
        let start = self.at;
        while self.peek().is_some_and(|byte| !is_delimiter(byte)) && !self.comment_starts() {
            self.at += 1;
        }
        if self.at == start {
            return Err(self.unexpected());
        }
        Ok(self.text[start..self.at].to_string())
    }

    fn quoted(&mut self, quote: u8) -> Result<String, ParseError> {
        let start = self.at;
        self.at += 1;
        let mut out = String::new();
        // A UTF-16 high surrogate that waits for its partner.
        let mut high: Option<u32> = None;
        loop {
            let Some(ch) = self.text[self.at..].chars().next() else {
                return Err(self.error_at(start, t("The quoted text is not closed.").to_string()));
            };
            self.at += ch.len_utf8();
            if ch as u32 == u32::from(quote) {
                break;
            }
            if ch != '\\' {
                if high.take().is_some() {
                    out.push('\u{fffd}');
                }
                out.push(ch);
                continue;
            }
            let Some(escaped) = self.text[self.at..].chars().next() else {
                return Err(self.error_at(start, t("The quoted text is not closed.").to_string()));
            };
            self.at += escaped.len_utf8();
            let code = match escaped {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'a' => '\u{7}',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'v' => '\u{b}',
                '0'..='7' => {
                    let mut value = escaped as u32 - '0' as u32;
                    for _ in 0..2 {
                        match self.peek() {
                            Some(digit @ b'0'..=b'7') => {
                                value = value * 8 + u32::from(digit - b'0');
                                self.at += 1;
                            }
                            _ => break,
                        }
                    }
                    char::from_u32(value).unwrap_or('\u{fffd}')
                }
                'U' | 'u' => {
                    let digits = self.bytes[self.at..]
                        .iter()
                        .take(4)
                        .take_while(|byte| byte.is_ascii_hexdigit())
                        .count();
                    let value = u32::from_str_radix(&self.text[self.at..self.at + digits], 16)
                        .unwrap_or(0xfffd);
                    self.at += digits;
                    match value {
                        0xd800..=0xdbff => {
                            if high.replace(value).is_some() {
                                out.push('\u{fffd}');
                            }
                            continue;
                        }
                        0xdc00..=0xdfff => match high.take() {
                            Some(high) => {
                                char::from_u32(0x10000 + ((high - 0xd800) << 10) + (value - 0xdc00))
                                    .unwrap_or('\u{fffd}')
                            }
                            None => '\u{fffd}',
                        },
                        _ => char::from_u32(value).unwrap_or('\u{fffd}'),
                    }
                }
                // `\"`, `\\` and everything unknown stand for themselves.
                other => other,
            };
            if high.take().is_some() {
                out.push('\u{fffd}');
            }
            out.push(code);
        }
        if high.is_some() {
            out.push('\u{fffd}');
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Plist {
        Plist::String(value.to_string())
    }

    fn error(source: &str) -> (usize, usize) {
        let error = parse(source).unwrap_err();
        (error.line, error.column)
    }

    #[test]
    fn dicts_keep_their_order_and_accept_quoted_keys() {
        let value = parse("{ b = 1; \"a key\" = two; 'c' = \"3\"; }").unwrap();
        assert_eq!(
            value,
            Plist::Dict(vec![
                ("b".to_string(), text("1")),
                ("a key".to_string(), text("two")),
                ("c".to_string(), text("3")),
            ])
        );
        assert_eq!(value.number_at("b"), Some(1.0));
        assert_eq!(value.text_at("a key"), Some("two"));
        assert_eq!(parse("{}").unwrap(), Plist::Dict(Vec::new()));
        // The last semicolon may be missing.
        assert_eq!(parse("{a=1}").unwrap().number_at("a"), Some(1.0));
    }

    #[test]
    fn arrays_and_glyphs_3_tuples_are_lists() {
        let value = parse("(1,2,l)").unwrap();
        assert_eq!(value, Plist::Array(vec![text("1"), text("2"), text("l")]));
        let nested = parse("( (354.5,-12,o), (0,0,cs,{name = hr;}), () , )").unwrap();
        assert_eq!(nested.items().len(), 3);
        assert_eq!(nested.items()[0].items()[1].number(), Some(-12.0));
        assert_eq!(nested.items()[1].items()[3].text_at("name"), Some("hr"));
        assert_eq!(nested.items()[2], Plist::Array(Vec::new()));
    }

    #[test]
    fn bare_text_covers_names_and_numbers() {
        let value = parse(
            "(.notdef, a.sc, uni00C4, 0041, -10, 12.5, -.5, +3, 1e3, inf, nan, @MMK_L_A, a/b)",
        )
        .unwrap();
        let items: Vec<&str> = value.items().iter().filter_map(Plist::text).collect();
        assert_eq!(
            items,
            [
                ".notdef", "a.sc", "uni00C4", "0041", "-10", "12.5", "-.5", "+3", "1e3", "inf",
                "nan", "@MMK_L_A", "a/b"
            ]
        );
        let numbers: Vec<Option<f64>> = value.items().iter().map(Plist::number).collect();
        assert_eq!(numbers[3], Some(41.0));
        assert_eq!(
            numbers[4..9],
            [Some(-10.0), Some(12.5), Some(-0.5), Some(3.0), Some(1000.0)]
        );
        assert_eq!(numbers[0], None);
        assert_eq!((numbers[9], numbers[10]), (None, None));
    }

    #[test]
    fn quoted_text_resolves_escapes() {
        let value = parse(r#""say \"hi\"\\ \n\t|\012|\101|\U00C4|\UD83D\UDE00|é|\q""#).unwrap();
        assert_eq!(value.text(), Some("say \"hi\"\\ \n\t|\n|A|Ä|😀|é|q"));
        assert_eq!(parse(r"'it\'s'").unwrap().text(), Some("it's"));
        // A lone surrogate cannot be shown and becomes the replacement.
        assert_eq!(parse(r#""\UD83Dx""#).unwrap().text(), Some("\u{fffd}x"));
        assert_eq!(parse("\"Grüße\nneu\"").unwrap().text(), Some("Grüße\nneu"));
    }

    #[test]
    fn hex_data_becomes_bytes() {
        assert_eq!(
            parse("<0fbd 7a1C>").unwrap(),
            Plist::Data(vec![0x0f, 0xbd, 0x7a, 0x1c])
        );
        assert_eq!(parse("<>").unwrap(), Plist::Data(Vec::new()));
        assert_eq!(error("<abc>"), (1, 1));
        assert_eq!(error("(\n <ax>)"), (2, 4));
    }

    #[test]
    fn comments_are_skipped() {
        let value =
            parse("// head\n{ /* a = 2; */ a = 1; // tail\n b = (1 /*x*/, 2); }\n/* end */")
                .unwrap();
        assert_eq!(value.number_at("a"), Some(1.0));
        assert_eq!(value.get("b").unwrap().items().len(), 2);
        assert_eq!(parse("\u{feff}{a=1;}").unwrap().number_at("a"), Some(1.0));
    }

    #[test]
    fn errors_name_line_and_column() {
        // Missing `=`: the column of the value that came instead.
        assert_eq!(error("{\n  a 1;\n}"), (2, 5));
        // Missing `;` between two entries.
        assert_eq!(error("{a = 1\n b = 2;}"), (2, 2));
        // Missing comma in a list.
        assert_eq!(error("(1 2)"), (1, 4));
        // Unclosed text points to its start, the end of the file to the end.
        assert_eq!(error("{a = \"open;}"), (1, 6));
        assert_eq!(error("{a = (1,\n2"), (2, 2));
        assert_eq!(error("/* open"), (1, 1));
        assert_eq!(error("{a = 1;} x"), (1, 10));
        assert_eq!(error("{a = ;}"), (1, 6));
        assert_eq!(error(""), (1, 1));
        // Columns count characters, not bytes.
        assert_eq!(error("(\"ä\" \"ö\")"), (1, 6));
        // Damaged files must not exhaust the stack.
        assert_eq!(error(&"(".repeat(MAX_DEPTH + 10)), (1, MAX_DEPTH + 2));
    }

    #[test]
    fn errors_are_translated() {
        crate::i18n::set_lang(crate::i18n::Lang::En);
        assert_eq!(
            parse("(1 2)").unwrap_err().to_string(),
            "Line 1, column 4: \",\" expected."
        );
        crate::i18n::set_lang(crate::i18n::Lang::De);
        assert_eq!(
            parse("(1 2)").unwrap_err().to_string(),
            "Zeile 1, Spalte 4: „,“ erwartet."
        );
        assert_eq!(
            parse("{").unwrap_err().to_string(),
            "Zeile 1, Spalte 2: Die Datei endet zu früh."
        );
    }
}
