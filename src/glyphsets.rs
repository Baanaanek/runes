//! Built-in rune sets (the "Rune Info" database of Runes).
//!
//! Names follow the Adobe Glyph List conventions so exported fonts get
//! predictable glyph names.

use crate::model::{Category, Font, Layer, Rune};

mod emoji;
mod tables;

#[derive(Clone)]
pub struct Entry {
    pub cp: u32,
    name: String,
    category: Category,
    /// Glyphs subcategory (Modifier, Spacing, Superscript, ...); empty when
    /// the reference does not assign one.
    sub_category: &'static str,
    /// Writing system of this glyph. Empty for shared glyphs (digits,
    /// punctuation, symbols and most combining marks), as in Glyphs.
    script: &'static str,
}

#[derive(Clone)]
pub struct RuneSet {
    pub id: &'static str,
    pub name: &'static str,
    /// Group used by the start window; entries may assign a different script.
    pub script: &'static str,
    pub description: &'static str,
    pub entries: Vec<Entry>,
}

/// Category and writing system derived from a Unicode code point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphInfo {
    pub category: Category,
    pub sub_category: &'static str,
    pub script: &'static str,
}

impl RuneSet {
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// A short sample string used for the set tile in the New Document window.
    pub fn sample_chars(&self) -> Vec<char> {
        let mut out: Vec<char> = Vec::new();
        let chars: Vec<char> = self
            .entries
            .iter()
            .filter_map(|entry| char::from_u32(entry.cp))
            .filter(|ch| !ch.is_control() && !ch.is_whitespace())
            .collect();
        // Marks are shown on a dotted circle so the tile is not blank.
        if self
            .entries
            .iter()
            .all(|entry| entry.category == Category::Mark)
        {
            let mut out = vec!['\u{25CC}'];
            if let Some(ch) = chars.first() {
                out.push(*ch);
            }
            return out;
        }
        // Prefer a representative triad: uppercase, lowercase, digit or symbol.
        let push = |out: &mut Vec<char>, ch: char| {
            if !out.contains(&ch) && out.len() < 3 {
                out.push(ch);
            }
        };
        if let Some(ch) = chars.iter().find(|ch| ch.is_uppercase()) {
            push(&mut out, *ch);
        }
        if let Some(ch) = chars.iter().find(|ch| ch.is_lowercase()) {
            push(&mut out, *ch);
        }
        if let Some(ch) = chars.iter().find(|ch| ch.is_numeric()) {
            push(&mut out, *ch);
        }
        for ch in &chars {
            if out.len() >= 3 {
                break;
            }
            push(&mut out, *ch);
        }
        out
    }
}

fn e(cp: u32, name: &str, category: Category) -> Entry {
    Entry {
        cp,
        name: name.to_string(),
        category,
        sub_category: "",
        script: "",
    }
}

fn es(cp: u32, name: &str, category: Category, script: &'static str) -> Entry {
    Entry {
        cp,
        name: name.to_string(),
        category,
        sub_category: "",
        script,
    }
}

fn latin_basic() -> Vec<Entry> {
    let mut v = Vec::new();
    v.push(e(0x20, "space", Category::Separator));
    let punct = [
        (0x21, "exclam"),
        (0x22, "quotedbl"),
        (0x23, "numbersign"),
        (0x24, "dollar"),
        (0x25, "percent"),
        (0x26, "ampersand"),
        (0x27, "quotesingle"),
        (0x28, "parenleft"),
        (0x29, "parenright"),
        (0x2A, "asterisk"),
        (0x2B, "plus"),
        (0x2C, "comma"),
        (0x2D, "hyphen"),
        (0x2E, "period"),
        (0x2F, "slash"),
        (0x3A, "colon"),
        (0x3B, "semicolon"),
        (0x3C, "less"),
        (0x3D, "equal"),
        (0x3E, "greater"),
        (0x3F, "question"),
        (0x40, "at"),
        (0x5B, "bracketleft"),
        (0x5C, "backslash"),
        (0x5D, "bracketright"),
        (0x5E, "asciicircum"),
        (0x5F, "underscore"),
        (0x60, "grave"),
        (0x7B, "braceleft"),
        (0x7C, "bar"),
        (0x7D, "braceright"),
        (0x7E, "asciitilde"),
    ];
    for (cp, name) in punct {
        let (category, sub_category) = match cp {
            0x24 => (Category::Symbol, "Currency"),
            0x2B | 0x3C..=0x3E | 0x7C | 0x7E => (Category::Symbol, "Math"),
            0x5E => (Category::Symbol, ""),
            0x60 => (Category::Mark, "Spacing"),
            _ => (Category::Punctuation, ""),
        };
        v.push(Entry {
            sub_category,
            ..e(cp, name, category)
        });
    }
    for cp in 0x30..=0x39u32 {
        let name: &str = [
            "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        ][(cp - 0x30) as usize];
        v.push(e(cp, name, Category::Number));
    }
    for cp in 0x41..=0x5Au32 {
        let name: &str = [
            "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
            "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        ][(cp - 0x41) as usize];
        v.push(es(cp, name, Category::Letter, "Latin"));
    }
    for cp in 0x61..=0x7Au32 {
        let name: &str = [
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q",
            "r", "s", "t", "u", "v", "w", "x", "y", "z",
        ][(cp - 0x61) as usize];
        v.push(es(cp, name, Category::Letter, "Latin"));
    }
    v.sort_by_key(|x| x.cp);
    v
}

fn latin1() -> Vec<Entry> {
    const NAMES: [&str; 96] = [
        "nbspace",
        "exclamdown",
        "cent",
        "sterling",
        "currency",
        "yen",
        "brokenbar",
        "section",
        "dieresis",
        "copyright",
        "ordfeminine",
        "guillemetleft",
        "logicalnot",
        "sfthyphen",
        "registered",
        "macron",
        "degree",
        "plusminus",
        "twosuperior",
        "threesuperior",
        "acute",
        "mu",
        "paragraph",
        "periodcentered",
        "cedilla",
        "onesuperior",
        "ordmasculine",
        "guillemetright",
        "onequarter",
        "onehalf",
        "threequarters",
        "questiondown",
        "Agrave",
        "Aacute",
        "Acircumflex",
        "Atilde",
        "Adieresis",
        "Aring",
        "AE",
        "Ccedilla",
        "Egrave",
        "Eacute",
        "Ecircumflex",
        "Edieresis",
        "Igrave",
        "Iacute",
        "Icircumflex",
        "Idieresis",
        "Eth",
        "Ntilde",
        "Ograve",
        "Oacute",
        "Ocircumflex",
        "Otilde",
        "Odieresis",
        "multiply",
        "Oslash",
        "Ugrave",
        "Uacute",
        "Ucircumflex",
        "Udieresis",
        "Yacute",
        "Thorn",
        "germandbls",
        "agrave",
        "aacute",
        "acircumflex",
        "atilde",
        "adieresis",
        "aring",
        "ae",
        "ccedilla",
        "egrave",
        "eacute",
        "ecircumflex",
        "edieresis",
        "igrave",
        "iacute",
        "icircumflex",
        "idieresis",
        "eth",
        "ntilde",
        "ograve",
        "oacute",
        "ocircumflex",
        "otilde",
        "odieresis",
        "divide",
        "oslash",
        "ugrave",
        "uacute",
        "ucircumflex",
        "udieresis",
        "yacute",
        "thorn",
        "ydieresis",
    ];
    let mut v = Vec::new();
    for (i, name) in NAMES.iter().enumerate() {
        let cp = 0xA0 + i as u32;
        let (category, sub_category) = match cp {
            0xB2 | 0xB3 | 0xB9 | 0xBC..=0xBE => (Category::Number, ""),
            0xA2..=0xA5 => (Category::Symbol, "Currency"),
            0xAC | 0xB1 | 0xD7 | 0xF7 => (Category::Symbol, "Math"),
            0xA6 | 0xA9 | 0xAE | 0xB0 => (Category::Symbol, ""),
            // Spacing accents are marks that take their own width, as in Glyphs.
            0xA8 | 0xAF | 0xB4 | 0xB8 => (Category::Mark, "Spacing"),
            0xA0 | 0xAD => (Category::Separator, ""),
            0xA1 | 0xA7 | 0xAB | 0xB6 | 0xB7 | 0xBB | 0xBF => (Category::Punctuation, ""),
            _ => (Category::Letter, ""),
        };
        // ª, º and the letters are Latin; µ is shared with Greek.
        let script = if category == Category::Letter && cp != 0xB5 {
            "Latin"
        } else {
            ""
        };
        v.push(Entry {
            sub_category,
            ..es(cp, name, category, script)
        });
    }
    v
}

fn greek() -> Vec<Entry> {
    let upper = [
        "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta", "Iota", "Kappa",
        "Lambda", "Mu", "Nu", "Xi", "Omicron", "Pi", "Rho", "Sigma", "Tau", "Upsilon", "Phi",
        "Chi", "Psi", "Omega",
    ];
    let lower = [
        "alpha",
        "beta",
        "gamma",
        "delta",
        "epsilon",
        "zeta",
        "eta",
        "theta",
        "iota",
        "kappa",
        "lambda",
        "mu",
        "nu",
        "xi",
        "omicron",
        "pi",
        "rho",
        "sigmafinal",
        "sigma",
        "tau",
        "upsilon",
        "phi",
        "chi",
        "psi",
        "omega",
    ];
    let mut v = Vec::new();
    // U+03A2 is unassigned: the capitals skip it, while the lowercase run has
    // final sigma in that place and so one letter more.
    let capitals = (0x391..=0x3A9u32).filter(|cp| *cp != 0x3A2);
    for (cp, name) in capitals.zip(upper) {
        v.push(es(cp, name, Category::Letter, "Greek"));
    }
    for (cp, name) in (0x3B1..=0x3C9u32).zip(lower) {
        v.push(es(cp, name, Category::Letter, "Greek"));
    }
    // Accented letters of monotonic Greek, named as in Glyphs.
    let accented: [(u32, &str); 20] = [
        (0x386, "Alphatonos"),
        (0x388, "Epsilontonos"),
        (0x389, "Etatonos"),
        (0x38A, "Iotatonos"),
        (0x38C, "Omicrontonos"),
        (0x38E, "Upsilontonos"),
        (0x38F, "Omegatonos"),
        (0x390, "iotadieresistonos"),
        (0x3AA, "Iotadieresis"),
        (0x3AB, "Upsilondieresis"),
        (0x3AC, "alphatonos"),
        (0x3AD, "epsilontonos"),
        (0x3AE, "etatonos"),
        (0x3AF, "iotatonos"),
        (0x3B0, "upsilondieresistonos"),
        (0x3CA, "iotadieresis"),
        (0x3CB, "upsilondieresis"),
        (0x3CC, "omicrontonos"),
        (0x3CD, "upsilontonos"),
        (0x3CE, "omegatonos"),
    ];
    for (cp, name) in accented {
        v.push(es(cp, name, Category::Letter, "Greek"));
    }
    for (cp, name) in [(0x384, "tonos"), (0x385, "tonosdieresis")] {
        v.push(Entry {
            sub_category: "Spacing",
            ..es(cp, name, Category::Mark, "Greek")
        });
    }
    v.push(es(0x37E, "question-greek", Category::Punctuation, "Greek"));
    v.push(es(0x387, "anoteleia", Category::Punctuation, "Greek"));
    v.sort_by_key(|x| x.cp);
    v
}

fn cyrillic() -> Vec<Entry> {
    // Glyphs names: the "-cy" suffix keeps them apart from the Latin and
    // Greek letters that look the same (A, O, E ...).
    const NAMES: [&str; 32] = [
        "A-cy",
        "Be-cy",
        "Ve-cy",
        "Ge-cy",
        "De-cy",
        "Ie-cy",
        "Zhe-cy",
        "Ze-cy",
        "Ii-cy",
        "Iishort-cy",
        "Ka-cy",
        "El-cy",
        "Em-cy",
        "En-cy",
        "O-cy",
        "Pe-cy",
        "Er-cy",
        "Es-cy",
        "Te-cy",
        "U-cy",
        "Ef-cy",
        "Ha-cy",
        "Tse-cy",
        "Che-cy",
        "Sha-cy",
        "Shcha-cy",
        "Hardsign-cy",
        "Yeru-cy",
        "Softsign-cy",
        "Ereversed-cy",
        "Iu-cy",
        "Ia-cy",
    ];
    // Ё and the letters of Ukrainian, Belarusian, Serbian and Macedonian.
    const EXTRA: [&str; 16] = [
        "Iegrave-cy",
        "Io-cy",
        "Dje-cy",
        "Gje-cy",
        "E-cy",
        "Dze-cy",
        "I-cy",
        "Yi-cy",
        "Je-cy",
        "Lje-cy",
        "Nje-cy",
        "Tshe-cy",
        "Kje-cy",
        "Iigrave-cy",
        "Ushort-cy",
        "Dzhe-cy",
    ];
    let mut v = Vec::new();
    let runs: [(u32, u32, &[&str]); 2] = [(0x400, 0x450, &EXTRA), (0x410, 0x430, &NAMES)];
    for (upper, lower, names) in runs {
        for (i, name) in names.iter().enumerate() {
            v.push(es(upper + i as u32, name, Category::Letter, "Cyrillic"));
            v.push(es(
                lower + i as u32,
                &name.to_lowercase(),
                Category::Letter,
                "Cyrillic",
            ));
        }
    }
    v.push(es(0x490, "Gheupturn-cy", Category::Letter, "Cyrillic"));
    v.push(es(0x491, "gheupturn-cy", Category::Letter, "Cyrillic"));
    v.sort_by_key(|x| x.cp);
    v
}

fn extras() -> Vec<Entry> {
    let table: &[(u32, &str, Category)] = &[
        (0x00A9, "copyright", Category::Symbol),
        (0x20AC, "Euro", Category::Symbol),
        (0x20BD, "ruble", Category::Symbol),
        (0x20B9, "rupee", Category::Symbol),
        (0x2116, "numero", Category::Symbol),
        (0x2122, "trademark", Category::Symbol),
        (0x2190, "arrowleft", Category::Symbol),
        (0x2191, "arrowup", Category::Symbol),
        (0x2192, "arrowright", Category::Symbol),
        (0x2193, "arrowdown", Category::Symbol),
        (0x2194, "arrowboth", Category::Symbol),
        (0x2195, "arrowupdown", Category::Symbol),
        (0x221E, "infinity", Category::Symbol),
        (0x2260, "notequal", Category::Symbol),
        (0x2264, "lessequal", Category::Symbol),
        (0x2265, "greaterequal", Category::Symbol),
        (0x2211, "summation", Category::Symbol),
        (0x220F, "product", Category::Symbol),
        (0x221A, "radical", Category::Symbol),
        (0x222B, "integral", Category::Symbol),
        (0x2202, "partialdiff", Category::Symbol),
        (0x2206, "Delta", Category::Symbol),
        (0x2205, "emptyset", Category::Symbol),
        (0x2207, "nabla", Category::Symbol),
        (0x221D, "proportional", Category::Symbol),
        (0x2220, "angle", Category::Symbol),
        (0x2248, "approxequal", Category::Symbol),
        (0x2212, "minus", Category::Symbol),
        (0x00B7, "periodcentered", Category::Punctuation),
        (0x2013, "endash", Category::Punctuation),
        (0x2014, "emdash", Category::Punctuation),
        (0x2018, "quoteleft", Category::Punctuation),
        (0x2019, "quoteright", Category::Punctuation),
        (0x201C, "quotedblleft", Category::Punctuation),
        (0x201D, "quotedblright", Category::Punctuation),
        (0x2026, "ellipsis", Category::Punctuation),
        (0x2022, "bullet", Category::Punctuation),
        (0x2039, "guilsinglleft", Category::Punctuation),
        (0x203A, "guilsinglright", Category::Punctuation),
        (0x201A, "quotesinglbase", Category::Punctuation),
        (0x201E, "quotedblbase", Category::Punctuation),
        (0x2030, "perthousand", Category::Punctuation),
        (0x00A7, "section", Category::Punctuation),
        (0x2460, "uni2460", Category::Symbol),
        (0x2461, "uni2461", Category::Symbol),
        (0x2462, "uni2462", Category::Symbol),
        (0x25A0, "blackSquare", Category::Symbol),
        (0x25A1, "whiteSquare", Category::Symbol),
        (0x25CF, "blackCircle", Category::Symbol),
        (0x25CB, "whiteCircle", Category::Symbol),
        (0x2713, "checkmark", Category::Symbol),
    ];
    table
        .iter()
        .map(|(cp, name, cat)| Entry {
            sub_category: symbol_sub_category(*cp),
            ..e(*cp, name, *cat)
        })
        .collect()
}

/// Currency signs of the shared table carry the `Currency` subcategory of the
/// Latin-1 signs, like `$` and `¢ £ ¤ ¥`, so the sidebar filter and the
/// derived `subCategory` of a UFO export stay consistent.
fn symbol_sub_category(cp: u32) -> &'static str {
    match cp {
        0x20AC | 0x20BD | 0x20B9 => "Currency",
        _ => "",
    }
}

fn generated(start: u32, end: u32, category: Category, script: &'static str) -> Vec<Entry> {
    (start..=end)
        .map(|cp| es(cp, &format!("uni{:04X}", cp), category, script))
        .collect()
}

/// Emoji share no script, like in Glyphs; the subcategory keeps them
/// together in the sidebar and selects the emoji face for ghost letters.
fn emoji_entries(items: &[(u32, &str)]) -> Vec<Entry> {
    items
        .iter()
        .map(|(cp, name)| Entry {
            cp: *cp,
            name: name.to_string(),
            category: Category::Symbol,
            sub_category: EMOJI,
            script: "",
        })
        .collect()
}

/// Subcategory of every emoji rune.
pub const EMOJI: &str = "Emoji";

/// The emoji groups of Unicode, each as its own rune set.
const EMOJI_GROUPS: [(&str, &str, &str, &[(u32, &str)]); 10] = [
    (
        "emoji-smileys",
        "Smileys & Emotion",
        "Faces, hearts and emotions",
        emoji::SMILEYS,
    ),
    (
        "emoji-people",
        "People & Body",
        "Hands, gestures and people",
        emoji::PEOPLE,
    ),
    (
        "emoji-components",
        "Emoji Components",
        "Skin tones and hair styles",
        emoji::COMPONENTS,
    ),
    (
        "emoji-animals",
        "Animals & Nature",
        "Animals, plants and weather",
        emoji::ANIMALS,
    ),
    (
        "emoji-food",
        "Food & Drink",
        "Fruit, dishes and drinks",
        emoji::FOOD,
    ),
    (
        "emoji-travel",
        "Travel & Places",
        "Buildings, vehicles, sky and time",
        emoji::TRAVEL,
    ),
    (
        "emoji-activities",
        "Activities",
        "Sports, games and celebrations",
        emoji::ACTIVITIES,
    ),
    (
        "emoji-objects",
        "Objects",
        "Clothing, tools, music and office",
        emoji::OBJECTS,
    ),
    (
        "emoji-symbols",
        "Emoji Symbols",
        "Signs, arrows and geometric emoji",
        emoji::SYMBOLS,
    ),
    (
        "emoji-flags",
        "Flags",
        "Flags and regional indicator letters",
        emoji::FLAGS,
    ),
];

fn emoji_all() -> Vec<Entry> {
    EMOJI_GROUPS
        .iter()
        .flat_map(|(_, _, _, items)| emoji_entries(items))
        .collect()
}

pub fn all_sets() -> Vec<RuneSet> {
    vec![
        RuneSet {
            id: "basic-latin",
            name: "Basic Latin",
            script: "Latin",
            description: "ASCII letters, digits and punctuation",
            entries: latin_basic(),
        },
        RuneSet {
            id: "latin-1",
            name: "Latin-1 Supplement",
            script: "Latin",
            description: "Western European accents",
            entries: latin1(),
        },
        RuneSet {
            id: "latin-ext",
            name: "Latin Extended-A",
            script: "Latin",
            description: "Central European accents",
            entries: generated(0x100, 0x17F, Category::Letter, "Latin"),
        },
        RuneSet {
            id: "latin-ext-b",
            name: "Latin Extended-B",
            script: "Latin",
            description: "African, phonetic and historic letters",
            entries: tables::latin_ext_b(),
        },
        RuneSet {
            id: "latin-ext-c",
            name: "Latin Extended-C",
            script: "Latin",
            description: "Additional Latin letters",
            entries: tables::latin_ext_c(),
        },
        RuneSet {
            id: "latin-ext-d",
            name: "Latin Extended-D",
            script: "Latin",
            description: "Egyptological, epigraphic and historic letters",
            entries: tables::latin_ext_d(),
        },
        RuneSet {
            id: "latin-ext-e",
            name: "Latin Extended-E",
            script: "Latin",
            description: "Phonetic and dialect letters",
            entries: tables::latin_ext_e(),
        },
        RuneSet {
            id: "ipa",
            name: "IPA Extensions",
            script: "Latin",
            description: "International Phonetic Alphabet",
            entries: tables::ipa(),
        },
        RuneSet {
            id: "spacing-mod",
            name: "Spacing Modifier Letters",
            script: "Common",
            description: "Phonetic modifiers and spacing accents",
            entries: tables::spacing_mod(),
        },
        RuneSet {
            id: "combining",
            name: "Combining Diacritical Marks",
            script: "Common",
            description: "Accents that attach to a base letter",
            entries: tables::combining(),
        },
        RuneSet {
            id: "latin-ext-add",
            name: "Latin Extended Additional",
            script: "Latin",
            description: "Vietnamese and extended Latin",
            entries: tables::latin_ext_add(),
        },
        RuneSet {
            id: "vietnamese",
            name: "Vietnamese",
            script: "Latin",
            description: "Vietnamese tone-marked letters",
            entries: tables::vietnamese(),
        },
        RuneSet {
            id: "greek",
            name: "Greek",
            script: "Greek",
            description: "Greek and Coptic letters",
            entries: greek(),
        },
        RuneSet {
            id: "greek-ext",
            name: "Greek Extended",
            script: "Greek",
            description: "Polytonic Greek",
            entries: tables::greek_ext(),
        },
        RuneSet {
            id: "cyrillic",
            name: "Cyrillic",
            script: "Cyrillic",
            description: "Russian and Slavic letters",
            entries: cyrillic(),
        },
        RuneSet {
            id: "cyrillic-supp",
            name: "Cyrillic Supplement",
            script: "Cyrillic",
            description: "Additional Cyrillic letters",
            entries: tables::cyrillic_supp(),
        },
        RuneSet {
            id: "punctuation",
            name: "Punctuation",
            script: "Common",
            description: "Quotes, dashes and separators",
            entries: extras()
                .into_iter()
                .filter(|x| x.category == Category::Punctuation)
                .collect(),
        },
        RuneSet {
            id: "symbols",
            name: "Symbols",
            script: "Common",
            description: "Currency, arrows and shapes",
            entries: extras()
                .into_iter()
                .filter(|x| x.category == Category::Symbol)
                .collect(),
        },
        RuneSet {
            id: "arrows",
            name: "Arrows",
            script: "Common",
            description: "Directional arrows",
            entries: generated(0x2190, 0x21FF, Category::Symbol, ""),
        },
        RuneSet {
            id: "math",
            name: "Mathematical Operators",
            script: "Common",
            description: "Math symbols",
            entries: generated(0x2200, 0x22FF, Category::Symbol, ""),
        },
        RuneSet {
            id: "geometric",
            name: "Geometric Shapes",
            script: "Common",
            description: "Squares, circles and polygons",
            entries: generated(0x25A0, 0x25FF, Category::Symbol, ""),
        },
    ]
    .into_iter()
    .chain(std::iter::once(RuneSet {
        id: "emoji",
        name: "All Emoji",
        script: "Emoji",
        description: "Every emoji that is a single character",
        entries: emoji_all(),
    }))
    .chain(
        EMOJI_GROUPS
            .iter()
            .map(|&(id, name, description, items)| RuneSet {
                id,
                name,
                script: "Emoji",
                description,
                entries: emoji_entries(items),
            }),
    )
    .collect()
}

/// Whether a code point is an emoji of the built-in sets. Shared symbols that
/// are also emoji, such as the copyright sign, count only when no other set
/// claims them first.
pub fn is_emoji(cp: u32) -> bool {
    glyph_info(cp).is_some_and(|info| info.sub_category == EMOJI)
}

pub fn set_by_id(id: &str) -> Option<RuneSet> {
    all_sets().into_iter().find(|s| s.id == id)
}

/// Looks up the category and script of a code point in the built-in glyph
/// database. Combining blocks that are not part of a bundled set are still
/// recognised as marks, but stay script-neutral like in Glyphs.
pub fn glyph_info(cp: u32) -> Option<GlyphInfo> {
    static DATABASE: std::sync::OnceLock<std::collections::HashMap<u32, GlyphInfo>> =
        std::sync::OnceLock::new();
    let database = DATABASE.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for set in all_sets() {
            for entry in set.entries {
                map.entry(entry.cp).or_insert(GlyphInfo {
                    category: entry.category,
                    sub_category: entry.sub_category,
                    script: entry.script,
                });
            }
        }
        map
    });
    if let Some(info) = database.get(&cp) {
        return Some(*info);
    }
    match cp {
        0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F => Some(GlyphInfo {
            category: Category::Mark,
            sub_category: "Nonspacing",
            script: "",
        }),
        _ => None,
    }
}

/// The friendly name of a code point: from the glyph database where it is
/// known, otherwise the `uniXXXX` form every font tool understands.
pub fn name_for(cp: u32) -> String {
    static NAMES: std::sync::OnceLock<std::collections::HashMap<u32, String>> =
        std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for entry in all_sets().into_iter().flat_map(|set| set.entries) {
            map.entry(entry.cp).or_insert(entry.name);
        }
        map
    });
    names.get(&cp).cloned().unwrap_or_else(|| {
        if cp > 0xFFFF {
            format!("u{cp:05X}")
        } else {
            format!("uni{cp:04X}")
        }
    })
}

/// Fills category and script from the glyph database when the rune carries a
/// known Unicode value. Shared glyphs intentionally end up without a script.
pub fn assign_unicode_info(rune: &mut Rune) {
    let Some(cp) = rune.unicode else { return };
    if let Some(info) = glyph_info(cp) {
        rune.category = info.category;
        rune.sub_category = info.sub_category.to_string();
        rune.script = info.script.to_string();
    }
}

/// Adds all runes of the selected sets to a font, one master layer per master.
pub fn apply_sets(font: &mut Font, set_ids: &[String]) {
    let sets = all_sets();
    let mut existing: std::collections::HashSet<u32> = font
        .runes
        .iter()
        .flat_map(|r| r.codepoints().collect::<Vec<_>>())
        .collect();
    let default_width = font.default_width();
    for set in sets {
        if !set_ids.iter().any(|id| id == set.id) {
            continue;
        }
        for entry in set.entries {
            if existing.contains(&entry.cp) {
                continue;
            }
            let name = font.unique_name(&entry.name);
            let mut rune = Rune::new(font.take_id(), name, Some(entry.cp));
            rune.category = entry.category;
            rune.sub_category = entry.sub_category.to_string();
            rune.script = entry.script.to_string();
            let width = if entry.cp == 0x20 {
                (default_width * 0.5).round()
            } else {
                default_width
            };
            for (index, master) in font.masters.clone().iter().enumerate() {
                let id = font.take_id();
                let mut layer = Layer::new_master(id, &master.name, index, width);
                layer.id = id;
                rune.layers.push(layer);
            }
            font.runes.push(rune);
            existing.insert(entry.cp);
        }
    }
    font.runes.sort_by(|a, b| match (a.unicode, b.unicode) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.cmp(&b.name),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_are_consistent() {
        for set in all_sets() {
            assert!(!set.entries.is_empty(), "{} is empty", set.id);
            let mut seen = std::collections::HashSet::new();
            for entry in &set.entries {
                assert!(
                    seen.insert(entry.cp),
                    "duplicate U+{:04X} in {}",
                    entry.cp,
                    set.id
                );
            }
        }
    }

    #[test]
    fn emoji_sets_hold_every_single_character_emoji() {
        let all = set("emoji");
        assert_eq!(all.script, "Emoji");
        assert_eq!(
            all.count(),
            1435,
            "Emoji 18.0 single code points and regional indicators"
        );
        assert!(all
            .entries
            .iter()
            .all(|entry| entry.category == Category::Symbol
                && entry.sub_category == EMOJI
                && entry.script.is_empty()));
        // Sequences never end up as one rune.
        assert!(all
            .entries
            .iter()
            .all(|entry| entry.cp != 0xFE0F && entry.cp != 0x200D && entry.cp != 0x20E3));
        assert_eq!(entry("emoji", 0x1F600).name, "grinningFace");
        assert_eq!(entry("emoji", 0x1F44D).name, "thumbsUp");
        assert_eq!(entry("emoji-smileys", 0x2764).name, "redHeart");
        assert_eq!(entry("emoji-people", 0x1F44B).name, "wavingHand");
        assert_eq!(entry("emoji-components", 0x1F3FB).name, "lightSkinTone");
        assert_eq!(entry("emoji-flags", 0x1F3C1).name, "chequeredFlag");
        assert_eq!(entry("emoji-flags", 0x1F1E9).name, "regionalIndicatorD");
        assert_eq!(entry("emoji-symbols", 0x2122).name, "trademark");

        // The groups split the complete set without overlap.
        let groups: Vec<RuneSet> = all_sets()
            .into_iter()
            .filter(|set| set.script == "Emoji" && set.id != "emoji")
            .collect();
        assert_eq!(groups.len(), 10);
        assert_eq!(
            groups.iter().map(RuneSet::count).sum::<usize>(),
            all.count()
        );

        // Emoji runes stay emoji; shared symbols keep their own sets' data.
        assert!(is_emoji(0x1F680));
        assert!(
            !is_emoji(0x00A9),
            "the copyright sign belongs to Latin-1 first"
        );
        assert!(!is_emoji(0x41));
    }

    #[test]
    fn emoji_names_do_not_clash_with_other_sets() {
        let mut names: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
        for set in all_sets().into_iter().filter(|set| set.script != "Emoji") {
            for entry in set.entries {
                names.entry(entry.name).or_insert(entry.cp);
            }
        }
        let clashes: Vec<String> = set("emoji")
            .entries
            .into_iter()
            .filter(|entry| names.get(&entry.name).is_some_and(|cp| *cp != entry.cp))
            .map(|entry| format!("{} U+{:04X}", entry.name, entry.cp))
            .collect();
        assert!(
            clashes.is_empty(),
            "names used for two characters: {clashes:?}"
        );
    }

    #[test]
    fn basic_latin_has_ascii() {
        let font_sets = all_sets();
        let basic = font_sets.iter().find(|s| s.id == "basic-latin").unwrap();
        assert_eq!(basic.count(), 95);
        assert!(basic.entries.iter().any(|x| x.cp == 0x41));
    }

    #[test]
    fn applying_sets_adds_layers() {
        let mut font = Font::new("Test");
        apply_sets(&mut font, &["basic-latin".to_string()]);
        assert_eq!(font.runes.len(), 95);
        assert!(font.runes.iter().all(|r| r.layers.len() == 1));
        // Applying again does not duplicate.
        apply_sets(&mut font, &["basic-latin".to_string()]);
        assert_eq!(font.runes.len(), 95);
    }

    fn set(id: &str) -> RuneSet {
        all_sets()
            .into_iter()
            .find(|set| set.id == id)
            .unwrap_or_else(|| panic!("missing set {id}"))
    }

    fn entry(id: &str, cp: u32) -> Entry {
        set(id)
            .entries
            .into_iter()
            .find(|entry| entry.cp == cp)
            .unwrap_or_else(|| panic!("missing U+{cp:04X} in {id}"))
    }

    #[test]
    fn cyrillic_covers_the_slavic_alphabets_with_names_apart_from_latin() {
        assert_eq!(entry("cyrillic", 0x410).name, "A-cy");
        assert_eq!(entry("cyrillic", 0x44F).name, "ia-cy");
        assert_eq!(entry("cyrillic", 0x401).name, "Io-cy");
        assert_eq!(entry("cyrillic", 0x451).name, "io-cy");
        assert_eq!(entry("cyrillic", 0x457).name, "yi-cy");
        assert_eq!(entry("cyrillic", 0x491).name, "gheupturn-cy");
        let mut font = Font::new("Both");
        apply_sets(
            &mut font,
            &["basic-latin".to_string(), "cyrillic".to_string()],
        );
        assert!(
            font.runes.iter().all(|rune| !rune.name.contains('.')),
            "no rune needed a numbered name"
        );
    }

    #[test]
    fn latin_signs_are_sorted_into_symbols_and_spacing_marks() {
        let kind = |id: &str, cp: u32| {
            let entry = entry(id, cp);
            (entry.category, entry.sub_category)
        };
        assert_eq!(kind("basic-latin", 0x24), (Category::Symbol, "Currency"));
        assert_eq!(kind("basic-latin", 0x2B), (Category::Symbol, "Math"));
        assert_eq!(kind("basic-latin", 0x60), (Category::Mark, "Spacing"));
        assert_eq!(kind("basic-latin", 0x21), (Category::Punctuation, ""));
        for cp in 0xA2..=0xA5 {
            assert_eq!(
                kind("latin-1", cp),
                (Category::Symbol, "Currency"),
                "U+{cp:04X}"
            );
        }
        assert_eq!(kind("latin-1", 0xAC), (Category::Symbol, "Math"));
        for cp in [0xA8, 0xAF, 0xB4, 0xB8] {
            assert_eq!(
                kind("latin-1", cp),
                (Category::Mark, "Spacing"),
                "U+{cp:04X}"
            );
        }
        assert_eq!(kind("latin-1", 0xB5), (Category::Letter, ""));
        assert_eq!(kind("latin-1", 0xB6), (Category::Punctuation, ""));
        assert_eq!(entry("latin-1", 0xE9).script, "Latin");
        // Currency signs outside Latin-1 are filtered and exported like the
        // Latin-1 ones instead of landing in the empty subcategory.
        for cp in [0x20AC, 0x20BD, 0x20B9] {
            assert_eq!(
                kind("symbols", cp),
                (Category::Symbol, "Currency"),
                "U+{cp:04X}"
            );
        }
        assert_eq!(
            kind("symbols", 0x2190),
            (Category::Symbol, ""),
            "arrows stay unclassified"
        );
    }

    #[test]
    fn greek_letters_sit_on_their_own_code_points() {
        let greek = set("greek");
        assert!(
            greek.entries.iter().all(|entry| entry.cp != 0x3A2),
            "U+03A2 is unassigned"
        );
        assert_eq!(entry("greek", 0x3A1).name, "Rho");
        assert_eq!(entry("greek", 0x3A3).name, "Sigma");
        assert_eq!(entry("greek", 0x3A9).name, "Omega");
        assert_eq!(entry("greek", 0x3C2).name, "sigmafinal");
        assert_eq!(entry("greek", 0x3C3).name, "sigma");
        assert_eq!(entry("greek", 0x3C9).name, "omega");
        assert_eq!(entry("greek", 0x3AC).name, "alphatonos");
        assert_eq!(entry("greek", 0x384).category, Category::Mark);
        let names: std::collections::HashSet<&str> = greek
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names.len(), greek.count());
    }

    #[test]
    fn new_script_sets_match_the_glyphs_database() {
        let counts = [
            ("latin-ext-b", 208),
            ("ipa", 96),
            ("combining", 112),
            ("latin-ext-add", 256),
            ("greek-ext", 233),
            ("cyrillic-supp", 48),
            ("latin-ext-c", 32),
            ("latin-ext-d", 198),
            ("latin-ext-e", 60),
            ("spacing-mod", 80),
            ("vietnamese", 90),
        ];
        for (id, count) in counts {
            assert_eq!(set(id).count(), count, "set {id}");
        }

        let bstroke = entry("latin-ext-b", 0x0180);
        assert_eq!(bstroke.name, "bstroke");
        assert_eq!(bstroke.category, Category::Letter);
        assert_eq!(bstroke.script, "Latin");

        let alpha = entry("ipa", 0x0251);
        assert_eq!(alpha.name, "alpha-latin", "IPA alpha stays distinct");
        assert_eq!(alpha.script, "Latin");

        let vietnamese = entry("latin-ext-add", 0x1EAD);
        assert_eq!(vietnamese.name, "acircumflexdotbelow");
        assert_eq!(vietnamese.category, Category::Letter);
        assert_eq!(entry("latin-ext-add", 0x1E9E).name, "Germandbls");

        let supplement = entry("cyrillic-supp", 0x0501);
        assert_eq!(supplement.name, "komide-cy");
        assert_eq!(supplement.script, "Cyrillic");

        let greek_ext = set("greek-ext");
        assert_eq!(
            greek_ext
                .entries
                .iter()
                .filter(|entry| entry.category == Category::Letter)
                .count(),
            218
        );
        assert_eq!(
            greek_ext
                .entries
                .iter()
                .filter(|entry| entry.category == Category::Mark)
                .count(),
            15
        );
        assert_eq!(
            entry("greek-ext", 0x1FF7).name,
            "omegaperispomeniypogegrammeni"
        );
        assert_eq!(entry("greek-ext", 0x1FBD).category, Category::Mark);
    }

    #[test]
    fn remaining_sets_match_the_glyphs_database() {
        let latin_c = set("latin-ext-c");
        assert_eq!(entry("latin-ext-c", 0x2C60).name, "Ldoublebar");
        assert_eq!(entry("latin-ext-c", 0x2C60).category, Category::Letter);
        assert_eq!(entry("latin-ext-c", 0x2C60).script, "Latin");
        let vmod = entry("latin-ext-c", 0x2C7D);
        assert_eq!(vmod.name, "Vmod");
        assert_eq!(vmod.category, Category::Mark);
        assert_eq!(vmod.sub_category, "Modifier");
        assert_eq!(vmod.script, "Latin");
        assert!(latin_c.entries.iter().all(|entry| entry.script == "Latin"));

        let latin_d = set("latin-ext-d");
        let tone = entry("latin-ext-d", 0xA720);
        assert_eq!(tone.name, "stressAndHighTonemod");
        assert_eq!(tone.category, Category::Symbol);
        assert_eq!(tone.script, "");
        assert_eq!(tone.sub_category, "Modifier");
        assert_eq!(entry("latin-ext-d", 0xA722).name, "Alefegyptological");
        assert_eq!(entry("latin-ext-d", 0xA762).script, "Gothic");
        assert_eq!(entry("latin-ext-d", 0xA789).category, Category::Symbol);
        assert_eq!(
            latin_d
                .entries
                .iter()
                .filter(|entry| entry.script.is_empty())
                .count(),
            20
        );
        assert_eq!(
            latin_d
                .entries
                .iter()
                .filter(|entry| entry.script == "Latin")
                .count(),
            176
        );

        let latin_e = set("latin-ext-e");
        assert_eq!(entry("latin-ext-e", 0xAB30).name, "alphabarred");
        assert_eq!(entry("latin-ext-e", 0xAB32).script, "Black Letter");
        let breve = entry("latin-ext-e", 0xAB5B);
        assert_eq!(breve.category, Category::Symbol);
        assert_eq!(breve.script, "Latin");
        assert_eq!(breve.sub_category, "Modifier");
        assert_eq!(
            latin_e
                .entries
                .iter()
                .filter(|entry| entry.script == "Black Letter")
                .count(),
            4
        );

        let spacing = set("spacing-mod");
        assert_eq!(spacing.script, "Common");
        assert_eq!(
            spacing
                .entries
                .iter()
                .filter(|entry| entry.category == Category::Letter)
                .count(),
            12
        );
        assert_eq!(
            spacing
                .entries
                .iter()
                .filter(|entry| entry.category == Category::Mark)
                .count(),
            29
        );
        assert_eq!(
            spacing
                .entries
                .iter()
                .filter(|entry| entry.category == Category::Symbol)
                .count(),
            39
        );
        assert_eq!(
            spacing
                .entries
                .iter()
                .filter(|entry| entry.script.is_empty())
                .count(),
            67
        );
        assert_eq!(
            spacing
                .entries
                .iter()
                .filter(|entry| entry.script == "Latin")
                .count(),
            13
        );
        let hmod = entry("spacing-mod", 0x02B0);
        assert_eq!(hmod.name, "hmod");
        assert_eq!(hmod.category, Category::Letter);
        assert_eq!(hmod.sub_category, "Modifier");
        assert_eq!(hmod.script, "Latin");
        let circumflex = entry("spacing-mod", 0x02C6);
        assert_eq!(circumflex.category, Category::Mark);
        assert_eq!(circumflex.sub_category, "Spacing");
        assert_eq!(circumflex.script, "", "spacing accents are shared");
        let gamma = entry("spacing-mod", 0x02E0);
        assert_eq!(gamma.category, Category::Symbol);
        assert_eq!(gamma.sub_category, "Superscript");

        let vietnamese = set("vietnamese");
        assert_eq!(vietnamese.script, "Latin");
        assert!(vietnamese
            .entries
            .iter()
            .all(|entry| entry.category == Category::Letter && entry.script == "Latin"));
        assert_eq!(entry("vietnamese", 0x1EA0).name, "Adotbelow");
        assert_eq!(entry("vietnamese", 0x1EF9).name, "ytilde");
        assert!(vietnamese.entries.iter().all(|entry| set("latin-ext-add")
            .entries
            .iter()
            .any(|source| source.cp == entry.cp && source.name == entry.name)));
        assert_eq!(
            set("latin-ext-add").count(),
            256,
            "the source set keeps its size"
        );
    }

    #[test]
    fn combining_marks_are_marks_and_keep_their_scripts() {
        let combining = set("combining");
        assert!(combining
            .entries
            .iter()
            .all(|entry| entry.category == Category::Mark));
        assert_eq!(
            combining
                .entries
                .iter()
                .filter(|entry| entry.script.is_empty())
                .count(),
            95
        );
        assert_eq!(
            combining
                .entries
                .iter()
                .filter(|entry| entry.script == "Latin")
                .count(),
            13
        );
        assert_eq!(
            combining
                .entries
                .iter()
                .filter(|entry| entry.script == "Greek")
                .count(),
            4
        );
        assert_eq!(entry("combining", 0x0301).name, "acutecomb");
        assert_eq!(entry("combining", 0x0301).script, "");
        assert_eq!(entry("combining", 0x0342).script, "Greek");
        assert_eq!(entry("combining", 0x0363).script, "Latin");

        let sample: String = combining.sample_chars().into_iter().collect();
        assert!(
            sample.starts_with('\u{25CC}'),
            "marks sit on a dotted circle"
        );
    }

    #[test]
    fn unicode_info_assigns_category_and_script_like_glyphs() {
        let check = |cp, category, sub_category, script| {
            let info = glyph_info(cp).unwrap_or_else(|| panic!("missing U+{cp:04X}"));
            assert_eq!(info.category, category, "category of U+{cp:04X}");
            assert_eq!(info.sub_category, sub_category, "subcategory of U+{cp:04X}");
            assert_eq!(info.script, script, "script of U+{cp:04X}");
        };
        check(0x41, Category::Letter, "", "Latin");
        // Hand-written basic sets carry no subcategory; the generated tables
        // do. Both resolve through the same lookup.
        check(0x30, Category::Number, "", "");
        check(0x2E, Category::Punctuation, "", "");
        check(0x20AC, Category::Symbol, "Currency", "");
        check(0x1EAD, Category::Letter, "", "Latin");
        check(0x1FF7, Category::Letter, "", "Greek");
        check(0x0501, Category::Letter, "", "Cyrillic");
        check(0x0301, Category::Mark, "Nonspacing", "");
        check(0x0342, Category::Mark, "Nonspacing", "Greek");
        check(0x1DC0, Category::Mark, "Nonspacing", "");
        check(0x2C60, Category::Letter, "", "Latin");
        check(0x2C7D, Category::Mark, "Modifier", "Latin");
        check(0xA720, Category::Symbol, "Modifier", "");
        check(0xA762, Category::Letter, "", "Gothic");
        check(0xAB32, Category::Letter, "", "Black Letter");
        check(0xAB5B, Category::Symbol, "Modifier", "Latin");
        check(0x02B0, Category::Letter, "Modifier", "Latin");
        check(0x02C6, Category::Mark, "Spacing", "");
        check(0x02E0, Category::Symbol, "Superscript", "Latin");
        check(0x1EA0, Category::Letter, "", "Latin");
        assert!(glyph_info(0xE000).is_none());
    }

    #[test]
    fn applying_new_sets_keeps_categories_and_scripts() {
        let mut font = Font::new("Test");
        apply_sets(
            &mut font,
            &[
                "combining".to_string(),
                "latin-ext-add".to_string(),
                "basic-latin".to_string(),
            ],
        );
        assert_eq!(font.runes.len(), 112 + 256 + 95);
        let acute = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0x0301))
            .unwrap();
        assert_eq!(acute.category, Category::Mark);
        assert_eq!(acute.sub_category, "Nonspacing");
        assert!(acute.script.is_empty());
        let vietnamese = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0x1EAD))
            .unwrap();
        assert_eq!(vietnamese.category, Category::Letter);
        assert_eq!(vietnamese.script, "Latin");
        let digit = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0x30))
            .unwrap();
        assert!(digit.script.is_empty(), "digits are shared between scripts");
        assert_eq!(
            font.count_category(Category::Mark),
            113,
            "the combining marks and the spacing grave"
        );
    }

    #[test]
    fn applying_remaining_sets_keeps_reference_metadata() {
        let mut font = Font::new("Test");
        apply_sets(
            &mut font,
            &[
                "latin-ext-d".to_string(),
                "spacing-mod".to_string(),
                "vietnamese".to_string(),
            ],
        );
        assert_eq!(font.runes.len(), 198 + 80 + 90);
        let gothic = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0xA762))
            .unwrap();
        assert_eq!(gothic.script, "Gothic");
        let circumflex = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0x02C6))
            .unwrap();
        assert_eq!(circumflex.category, Category::Mark);
        assert_eq!(circumflex.sub_category, "Spacing");
        assert!(circumflex.script.is_empty());
        let vietnamese = font
            .runes
            .iter()
            .find(|rune| rune.unicode == Some(0x1EA0))
            .unwrap();
        assert_eq!(vietnamese.name, "Adotbelow");
        assert_eq!(vietnamese.category, Category::Letter);
        assert_eq!(vietnamese.script, "Latin");

        let mut combined = Font::new("Test");
        apply_sets(
            &mut combined,
            &["latin-ext-add".to_string(), "vietnamese".to_string()],
        );
        assert_eq!(
            combined.runes.len(),
            256,
            "the curated subset adds no duplicate runes"
        );
    }
}
