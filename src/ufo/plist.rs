//! Property lists, the container for everything in a UFO except glyphs.

use crate::i18n::t;
use crate::tr;

use super::xml::{self, escape, Element};

#[derive(Clone, Debug, PartialEq)]
pub enum Plist {
    Dict(Vec<(String, Plist)>),
    Array(Vec<Plist>),
    Text(String),
    Number(f64),
    Bool(bool),
}

impl From<&str> for Plist {
    fn from(text: &str) -> Self {
        Plist::Text(text.to_string())
    }
}

impl From<f64> for Plist {
    fn from(number: f64) -> Self {
        Plist::Number(number)
    }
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
            Plist::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Plist::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn text_at(&self, key: &str) -> Option<String> {
        self.get(key)?.text().map(str::to_string)
    }

    pub fn number_at(&self, key: &str) -> Option<f64> {
        self.get(key)?.number()
    }

    /// Reads a complete file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root = xml::parse(text)?;
        let value = if root.name == "plist" {
            root.children
                .first()
                .ok_or_else(|| t("The property list is empty.").to_string())?
        } else {
            &root
        };
        Self::from_element(value)
    }

    pub fn from_element(element: &Element) -> Result<Self, String> {
        Ok(match element.name.as_str() {
            "dict" => {
                let mut entries = Vec::new();
                let mut children = element.children.iter();
                while let Some(key) = children.next() {
                    let value = children
                        .next()
                        .filter(|_| key.name == "key")
                        .ok_or_else(|| {
                            t("A property list contains a value without a key.").to_string()
                        })?;
                    entries.push((key.text.clone(), Self::from_element(value)?));
                }
                Plist::Dict(entries)
            }
            "array" => Plist::Array(
                element
                    .children
                    .iter()
                    .map(Self::from_element)
                    .collect::<Result<_, _>>()?,
            ),
            "string" | "date" | "data" => Plist::Text(element.text.clone()),
            "integer" | "real" => element
                .text
                .trim()
                .parse()
                .map(Plist::Number)
                .map_err(|_| tr!("\"{}\" is not a number.", element.text.trim()))?,
            "true" => Plist::Bool(true),
            "false" => Plist::Bool(false),
            name => {
                return Err(tr!(
                    "The property list contains the unknown element {}.",
                    name
                ))
            }
        })
    }

    /// A complete file.
    pub fn document(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n",
        );
        self.write(0, &mut out);
        out.push_str("</plist>\n");
        out
    }

    pub fn write(&self, depth: usize, out: &mut String) {
        let indent = "  ".repeat(depth);
        match self {
            Plist::Dict(entries) => {
                out.push_str(&format!("{indent}<dict>\n"));
                for (key, value) in entries {
                    out.push_str(&format!("{indent}  <key>{}</key>\n", escape(key)));
                    value.write(depth + 1, out);
                }
                out.push_str(&format!("{indent}</dict>\n"));
            }
            Plist::Array(items) => {
                out.push_str(&format!("{indent}<array>\n"));
                for item in items {
                    item.write(depth + 1, out);
                }
                out.push_str(&format!("{indent}</array>\n"));
            }
            Plist::Text(text) => {
                out.push_str(&format!("{indent}<string>{}</string>\n", escape(text)));
            }
            Plist::Number(number) => {
                // An integer element must not contain a fraction.
                let text = xml::number(*number);
                let tag = if text.contains('.') {
                    "real"
                } else {
                    "integer"
                };
                out.push_str(&format!("{indent}<{tag}>{text}</{tag}>\n"));
            }
            Plist::Bool(value) => out.push_str(&format!("{indent}<{value}/>\n")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_a_round_trip() {
        let value = Plist::Dict(vec![
            ("a & b".to_string(), Plist::from("<text>")),
            ("whole".to_string(), Plist::from(-40.0)),
            ("half".to_string(), Plist::from(-40.5)),
            (
                "list".to_string(),
                Plist::Array(vec![Plist::Bool(true), Plist::Bool(false)]),
            ),
            ("empty".to_string(), Plist::Dict(Vec::new())),
        ]);
        let text = value.document();
        assert!(text.contains("<integer>-40</integer>"), "{text}");
        assert!(text.contains("<real>-40.5</real>"), "{text}");
        assert_eq!(Plist::parse(&text).unwrap(), value);
    }

    #[test]
    fn broken_lists_are_refused() {
        for body in [
            "",
            "<dict><string>a</string></dict>",
            "<integer>x</integer>",
            "<what/>",
        ] {
            assert!(
                Plist::parse(&format!("<plist>{body}</plist>")).is_err(),
                "{body}"
            );
        }
    }
}
