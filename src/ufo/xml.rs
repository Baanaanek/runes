//! A small XML reader for property lists, GLIF and designspace files.

use crate::i18n::t;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
    /// All text directly inside the element.
    pub text: String,
}

/// Nesting beyond this is not a font file but an attempt to exhaust the stack.
const MAX_DEPTH: usize = 128;

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.attribute(name)?
            .trim()
            .parse()
            .ok()
            .filter(|value: &f64| value.is_finite())
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Children with a name, wherever they stand between others.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |child| child.name == name)
    }
}

/// Reads a document and returns its root element.
pub fn parse(text: &str) -> Result<Element, String> {
    let mut parser = Parser {
        rest: text.trim_start_matches('\u{feff}'),
    };
    loop {
        let start = parser.rest.find('<').ok_or_else(malformed)?;
        parser.rest = &parser.rest[start..];
        if !parser.skip_markup()? {
            return parser.element(0);
        }
    }
}

fn malformed() -> String {
    t("The file is not valid XML.").to_string()
}

struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn until(&mut self, end: &str) -> Result<&'a str, String> {
        let at = self.rest.find(end).ok_or_else(malformed)?;
        let text = &self.rest[..at];
        self.rest = &self.rest[at + end.len()..];
        Ok(text)
    }

    /// Skips comments, declarations and processing instructions.
    fn skip_markup(&mut self) -> Result<bool, String> {
        if self.rest.starts_with("<!--") {
            self.until("-->")?;
        } else if self.rest.starts_with("<?") {
            self.until("?>")?;
        } else if self.rest.starts_with("<!") && !self.rest.starts_with("<![CDATA[") {
            let end = self.rest.find(['>', '[']).ok_or_else(malformed)?;
            if self.rest[end..].starts_with('[') {
                self.until("]")?;
            }
            self.until(">")?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    fn element(&mut self, depth: usize) -> Result<Element, String> {
        if depth > MAX_DEPTH {
            return Err(malformed());
        }
        self.rest = &self.rest[1..];
        let mut element = Element {
            name: self.word()?,
            ..Element::default()
        };
        loop {
            self.rest = self.rest.trim_start();
            if let Some(rest) = self.rest.strip_prefix("/>") {
                self.rest = rest;
                return Ok(element);
            }
            if let Some(rest) = self.rest.strip_prefix('>') {
                self.rest = rest;
                break;
            }
            let name = self.word()?;
            self.rest = self
                .rest
                .trim_start()
                .strip_prefix('=')
                .ok_or_else(malformed)?
                .trim_start();
            let quote = self
                .rest
                .chars()
                .next()
                .filter(|ch| matches!(ch, '"' | '\''));
            let quote = quote.ok_or_else(malformed)?;
            self.rest = &self.rest[1..];
            let value = unescape(self.until(&quote.to_string())?);
            element.attributes.push((name, value));
        }
        loop {
            let start = self.rest.find('<').ok_or_else(malformed)?;
            element.text.push_str(&unescape(&self.rest[..start]));
            self.rest = &self.rest[start..];
            if self.rest.starts_with("</") {
                let closing = self.until(">")?;
                return if closing[2..].trim() == element.name {
                    Ok(element)
                } else {
                    Err(malformed())
                };
            }
            if let Some(rest) = self.rest.strip_prefix("<![CDATA[") {
                self.rest = rest;
                let text = self.until("]]>")?;
                element.text.push_str(text);
            } else if !self.skip_markup()? {
                element.children.push(self.element(depth + 1)?);
            }
        }
    }

    fn word(&mut self) -> Result<String, String> {
        let end = self
            .rest
            .find(|ch: char| ch.is_whitespace() || matches!(ch, '=' | '>' | '/' | '<'))
            .ok_or_else(malformed)?;
        if end == 0 {
            return Err(malformed());
        }
        let word = self.rest[..end].to_string();
        self.rest = &self.rest[end..];
        Ok(word)
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let entity = rest.find(';').map(|end| &rest[1..end]);
        let ch = entity.and_then(|entity| match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let number = entity.strip_prefix('#')?;
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            }
        });
        match (ch, entity) {
            (Some(ch), Some(entity)) => {
                out.push(ch);
                rest = &rest[entity.len() + 2..];
            }
            // A lone ampersand is kept as it is.
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text that is safe in attributes and elements. Control characters have no
/// representation in XML and are dropped.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            ch if ch.is_control() && !matches!(ch, '\n' | '\t' | '\r') => {}
            ch => out.push(ch),
        }
    }
    out
}

/// Shortest text of a coordinate with up to six decimals.
pub fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    match text.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".to_string(),
        text => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_keep_attributes_text_and_order() {
        let root = parse(
            "\u{feff}<?xml version='1.0'?>\n<!DOCTYPE plist PUBLIC \"-//A\" \"http://x\">\n\
             <!-- <wrong> --><a x = '1' y=\"a &gt; b\"><b/>one<!-- c --><c>T&#x41;</c><![CDATA[<&>]]></a>",
        )
        .unwrap();
        assert_eq!(root.number("x"), Some(1.0));
        assert_eq!(root.attribute("y"), Some("a > b"));
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.child("c").unwrap().text, "TA");
        assert_eq!(root.text, "one<&>");
    }

    #[test]
    fn broken_documents_are_refused() {
        for text in [
            "",
            "text",
            "<a>",
            "<a></b>",
            "<a x=1/>",
            "<a x=\"1/>",
            "<a",
            "<>",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        assert!(parse(&"<a>".repeat(10_000)).is_err());
    }

    #[test]
    fn text_survives_a_round_trip() {
        let text = "a & b < \"c\" 'd' & &amp; ü";
        let root = parse(&format!("<a b=\"{0}\">{0}</a>", escape(text))).unwrap();
        assert_eq!(root.attribute("b"), Some(text));
        assert_eq!(root.text, text);
        assert_eq!(
            (number(-0.0), number(1.5), number(100.0)),
            ("0".into(), "1.5".into(), "100".into())
        );
    }
}
