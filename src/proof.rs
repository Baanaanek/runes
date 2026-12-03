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

/// Replaces runs of runes by a ligature rune of the font, the longest first:
/// with `f_f_i` and `f_i`, "ffi" becomes `f_f_i`. Every ligature feature
/// counts, so discretionary ligatures can be tried out too.
fn substitute_ligatures(font: &Font, items: Vec<Item>) -> Vec<Item> {
    let by_name: HashMap<&str, usize> = font
        .runes
        .iter()
        .enumerate()
        .map(|(index, rune)| (rune.name.as_str(), index))
        .collect();
    let mut ligatures: HashMap<Vec<usize>, usize> = HashMap::new();
    for (index, rune) in font.runes.iter().enumerate() {
        if rune.category == crate::model::Category::Mark {
            continue;
        }
        let Some((_, parts)) = crate::opentype::ligature_rule(&rune.name, |part| by_name.contains_key(part)) else {
            continue;
        };
        let parts: Vec<usize> = parts.iter().filter_map(|part| by_name.get(part).copied()).collect();
        // A plain ligature wins over a variant with a suffix.
        let plain = !rune.name.contains('.');
        if plain || !ligatures.contains_key(&parts) {
            ligatures.insert(parts, index);
        }
    }
    let longest = ligatures.keys().map(Vec::len).max().unwrap_or(0);
    if longest < 2 {
        return items;
    }
    let mut out = Vec::with_capacity(items.len());
    let mut at = 0;
    'items: while at < items.len() {
        for length in (2..=longest.min(items.len() - at)).rev() {
            let run: Option<Vec<usize>> = items[at..at + length]
                .iter()
                .map(|item| match item {
                    Item::Rune(index) => Some(*index),
                    Item::Break => None,
                })
                .collect();
            if let Some(ligature) = run.and_then(|run| ligatures.get(&run)) {
                out.push(Item::Rune(*ligature));
                at += length;
                continue 'items;
            }
        }
        out.push(match items[at] {
            Item::Rune(index) => Item::Rune(index),
            Item::Break => Item::Break,
        });
        at += 1;
    }
    out
}

fn is_space(rune: &Rune) -> bool {
    rune.codepoints().filter_map(char::from_u32).any(char::is_whitespace)
}

/// Breaks text into lines that are at most `width` units long. A single rune
/// that is wider still gets its line.
pub fn set_text(
    font: &Font,
    master: usize,
    text: &str,
    kerning: bool,
    ligatures: bool,
    width: f64,
) -> Proof {
    let (items, missing) = read(font, text);
    let items = if ligatures { substitute_ligatures(font, items) } else { items };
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
        let proof = set_text(&font, 0, "/b.alt a//b/b.alt\n\nx/none b", true, false, 1e9);
        assert_eq!(names(&font, &proof), ["b.alt a slash b b.alt", "", "b"]);
        assert_eq!(proof.missing, ["/none", "x"]);
        assert_eq!(set_text(&font, 0, "a/", true, false, 1e9).lines[0].runes.len(), 2);
        assert_eq!(set_text(&font, 0, "", true, false, 1e9).lines, [Line::default()]);
    }

    #[test]
    fn kerning_moves_everything_after_it() {
        let font = font();
        let line = &set_text(&font, 0, "aba", true, false, 1e9).lines[0];
        assert_eq!(line.runes.iter().map(|placed| placed.x).collect::<Vec<_>>(), [0.0, 80.0, 180.0]);
        assert_eq!(line.width, 280.0);
        assert_eq!(set_text(&font, 0, "aba", false, false, 1e9).lines[0].width, 300.0);
    }

    #[test]
    fn default_kerning_fills_the_pairs_without_a_rule() {
        let mut font = font();
        font.default_kerning = -5.0;
        let space = font.runes.iter_mut().find(|rune| rune.name == "space").unwrap();
        space.category = crate::model::Category::Separator;
        let line = &set_text(&font, 0, "aba", true, false, 1e9).lines[0];
        assert_eq!(line.width, 275.0, "a b keeps its pair, b a takes the default");
        let line = &set_text(&font, 0, "a a", true, false, 1e9).lines[0];
        assert_eq!(line.width, 300.0, "the space keeps 0");
        assert_eq!(set_text(&font, 0, "aba", false, false, 1e9).lines[0].width, 300.0);
    }

    #[test]
    fn long_lines_break_at_spaces_first() {
        let font = font();
        let proof = set_text(&font, 0, "aa aa bb", true, false, 520.0);
        assert_eq!(names(&font, &proof), ["a a space a a space", "b b"]);
        assert_eq!(proof.lines[1].runes[0].x, 0.0);
        let proof = set_text(&font, 0, "a aab", true, false, 310.0);
        assert_eq!(names(&font, &proof), ["a space", "a a b"], "the word moves as a whole");
        assert_eq!(proof.lines[1].width, 280.0);
        let proof = set_text(&font, 0, "aaa", true, false, 50.0);
        assert_eq!(proof.lines.len(), 3, "every rune gets a line of its own");
    }

    #[test]
    fn ligatures_replace_the_longest_run_first() {
        let mut font = font();
        for name in ["a_b", "a_a_b", "b_a.dlig"] {
            let id = font.take_id();
            font.add_rune(Rune::new(id, name, None));
        }
        let proof = set_text(&font, 0, "aab ab ba b\na\nb", false, true, 1e9);
        assert_eq!(names(&font, &proof), ["a_a_b space a_b space b_a.dlig space b", "a", "b"]);
        let plain = set_text(&font, 0, "aab", false, false, 1e9);
        assert_eq!(names(&font, &plain), ["a a b"], "switched off, the parts stay");
    }
}
