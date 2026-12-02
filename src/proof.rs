//! Sets text in the font that is being drawn.

use std::collections::{BTreeSet, HashMap};

use crate::model::{Font, Rune};

/// One rune on a line, with its index in the font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rune: usize,
    pub x: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub runes: Vec<Placed>,
    pub width: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proof {
    pub lines: Vec<Line>,
    /// Characters and names the font has no rune for.
    pub missing: Vec<String>,
}

enum Item {
    Rune(usize),
    Break,
}

/// Reads text: characters, line breaks, and runes by name as `/A.alt`. A
/// space after a name only ends it, and `//` is a slash.
fn read(font: &Font, text: &str) -> (Vec<Item>, Vec<String>) {
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut characters: HashMap<u32, usize> = HashMap::new();
    for (index, rune) in font.runes.iter().enumerate() {
        names.entry(&rune.name).or_insert(index);
        for code in rune.codepoints() {
            characters.entry(code).or_insert(index);
        }
    }
    let mut items = Vec::new();
    let mut missing = BTreeSet::new();
    let mut rest = text.chars().peekable();
    while let Some(ch) = rest.next() {
        if ch == '\n' {
            items.push(Item::Break);
            continue;
        }
        if ch == '/' && rest.peek().is_some_and(|next| *next != '/' && !next.is_whitespace()) {
            let mut name = String::new();
            while let Some(next) = rest.next_if(|next| *next != '/' && !next.is_whitespace()) {
                name.push(next);
            }
            rest.next_if_eq(&' ');
            match names.get(name.as_str()) {
                Some(index) => items.push(Item::Rune(*index)),
                None => {
                    missing.insert(format!("/{name}"));
                }
            }
            continue;
        }
        if ch == '/' {
            rest.next_if_eq(&'/');
        }
        match characters.get(&u32::from(ch)) {
            Some(index) => items.push(Item::Rune(*index)),
            None if ch.is_control() => {}
            None => {
                missing.insert(ch.to_string());
            }
        }
    }
    (items, missing.into_iter().collect())
}

fn is_space(rune: &Rune) -> bool {
    rune.codepoints().filter_map(char::from_u32).any(char::is_whitespace)
}

/// Breaks text into lines that are at most `width` units long. A single rune
/// that is wider still gets its line.
pub fn set_text(font: &Font, master: usize, text: &str, kerning: bool, width: f64) -> Proof {
    let (items, missing) = read(font, text);
    let mut lines = Vec::new();
    let mut line = Line::default();
    for item in items {
        let Item::Rune(index) = item else {
            lines.push(std::mem::take(&mut line));
            continue;
        };
        let rune = &font.runes[index];
        let advance = rune.base_width(master);
        let kern = |line: &Line| match line.runes.last() {
            Some(previous) if kerning => {
                font.kerning_value(&font.runes[previous.rune].name, &rune.name)
            }
            _ => 0.0,
        };
        let space = is_space(rune);
        // Spaces may hang over the edge; they are not visible.
        if !space && !line.runes.is_empty() && line.width + kern(&line) + advance > width {
            let last_space = line.runes.iter().rposition(|placed| is_space(&font.runes[placed.rune]));
            let mut next = Line::default();
            if let Some(at) = last_space {
                let word = line.runes.split_off(at + 1);
                let start = word.first().map_or(line.width, |placed| placed.x);
                next.width = line.width - start;
                next.runes = word
                    .into_iter()
                    .map(|placed| Placed {
                        x: placed.x - start,
                        ..placed
                    })
                    .collect();
                line.width = start;
            }
            lines.push(std::mem::replace(&mut line, next));
        }
        let x = line.width + kern(&line);
        line.runes.push(Placed { rune: index, x });
        line.width = x + advance;
    }
    lines.push(line);
    Proof { lines, missing }
}

/// Puts a rune between others, to judge its spacing.
pub fn spacing_text(name: &str) -> String {
    format!("nn/{name} nn/{name} oo/{name} oo\nHH/{name} HH/{name} OO/{name} OO")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::KerningPair;

    /// Runes that are all 100 wide: a, b, b.alt, slash and space.
    fn font() -> Font {
        let mut font = Font::new("Proof");
        for (name, code) in [
            ("a", Some('a')),
            ("b", Some('b')),
            ("b.alt", None),
            ("slash", Some('/')),
            ("space", Some(' ')),
        ] {
            let id = font.take_id();
            font.add_rune(Rune::new(id, name, code.map(u32::from)));
        }
        for rune in &mut font.runes {
            for layer in &mut rune.layers {
                layer.width = 100.0;
            }
        }
        font.kerning.push(KerningPair::glyph("a", "b", -20.0));
        font
    }

    fn names(font: &Font, proof: &Proof) -> Vec<String> {
        let name = |placed: &Placed| font.runes[placed.rune].name.clone();
        let text = |line: &Line| line.runes.iter().map(name).collect::<Vec<_>>().join(" ");
        proof.lines.iter().map(text).collect()
    }

    #[test]
    fn names_slashes_and_missing_characters_are_read() {
        let font = font();
        let proof = set_text(&font, 0, "/b.alt a//b/b.alt\n\nx/none b", true, 1e9);
        assert_eq!(names(&font, &proof), ["b.alt a slash b b.alt", "", "b"]);
        assert_eq!(proof.missing, ["/none", "x"]);
        assert_eq!(set_text(&font, 0, "a/", true, 1e9).lines[0].runes.len(), 2);
        assert_eq!(set_text(&font, 0, "", true, 1e9).lines, [Line::default()]);
    }

    #[test]
    fn kerning_moves_everything_after_it() {
        let font = font();
        let line = &set_text(&font, 0, "aba", true, 1e9).lines[0];
        assert_eq!(line.runes.iter().map(|placed| placed.x).collect::<Vec<_>>(), [0.0, 80.0, 180.0]);
        assert_eq!(line.width, 280.0);
        assert_eq!(set_text(&font, 0, "aba", false, 1e9).lines[0].width, 300.0);
    }

    #[test]
    fn long_lines_break_at_spaces_first() {
        let font = font();
        let proof = set_text(&font, 0, "aa aa bb", true, 520.0);
        assert_eq!(names(&font, &proof), ["a a space a a space", "b b"]);
        assert_eq!(proof.lines[1].runes[0].x, 0.0);
        let proof = set_text(&font, 0, "a aab", true, 310.0);
        assert_eq!(names(&font, &proof), ["a space", "a a b"], "the word moves as a whole");
        assert_eq!(proof.lines[1].width, 280.0);
        let proof = set_text(&font, 0, "aaa", true, 50.0);
        assert_eq!(proof.lines.len(), 3, "every rune gets a line of its own");
    }
}
