//! Readable names for the rune grid. Glyph names such as `adieresis` or
//! `quotedblleft` stay the real names everywhere else; only the labels of
//! the Font View may show "a Trema" or "a trema" instead. The names are
//! built from parts: whole names for symbols and special letters, a base
//! letter followed by its marks, and suffixes such as `.ss01` kept as they
//! are. Names that do not fit these patterns are shown unchanged.

use super::Lang;

/// Display name of `name` in `lang`, or `None` when it reads best as is.
pub fn localized_rune_name(name: &str, lang: Lang) -> Option<String> {
    if lang == Lang::En || name.is_empty() || name.starts_with('.') {
        return None;
    }
    let (base, suffix) = match name.find('.') {
        Some(dot) => (&name[..dot], &name[dot..]),
        None => (name, ""),
    };
    let label = base_label(base, lang)?;
    if label == base {
        return None;
    }
    Some(if suffix.is_empty() {
        label
    } else {
        format!("{label} {suffix}")
    })
}

fn base_label(base: &str, lang: Lang) -> Option<String> {
    // Ligatures such as f_i read best as they are.
    if base.contains('_') {
        return None;
    }
    if let Some(label) = whole_name(base, lang) {
        return Some(label.to_string());
    }
    if let Some(stem) = base.strip_suffix("-cy") {
        if !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphabetic()) {
            let word = match lang {
                Lang::Nl => "cyrillisch",
                _ => "kyrillisch",
            };
            return Some(format!("{stem} {word}"));
        }
        return None;
    }
    if let Some(stem) = base.strip_suffix("comb") {
        if let Some(marks) = marks(stem, lang) {
            let word = match lang {
                Lang::Nl => "combinerend",
                _ => "kombinierend",
            };
            return Some(format!("{marks} {word}"));
        }
    }
    letter_with_marks(base, lang)
}

/// A base letter followed by one or more marks, such as `Aringacute`.
fn letter_with_marks(base: &str, lang: Lang) -> Option<String> {
    // Special bases first, longest first, then a single Latin letter.
    let mut special: Vec<(&str, &str)> = SPECIAL_BASES
        .iter()
        .filter_map(|&(name, de, nl)| base.starts_with(name).then_some((name, pick(lang, de, nl))))
        .collect();
    special.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    for (name, label) in special {
        let rest = &base[name.len()..];
        if rest.is_empty() {
            return Some(label.to_string());
        }
        if let Some(marks) = marks(rest, lang) {
            return Some(format!("{label} {marks}"));
        }
    }
    let mut chars = base.chars();
    let first = chars.next().filter(char::is_ascii_alphabetic)?;
    let marks = marks(chars.as_str(), lang)?;
    Some(format!("{first} {marks}"))
}

/// The marks of `text` joined by spaces, if `text` consists of marks only.
fn marks(text: &str, lang: Lang) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    let mut rest = text;
    let mut labels = Vec::new();
    while !rest.is_empty() {
        let (mark, de, nl) = MARKS
            .iter()
            .filter(|(mark, _, _)| rest.starts_with(mark))
            .max_by_key(|(mark, _, _)| mark.len())?;
        labels.push(pick(lang, de, nl));
        rest = &rest[mark.len()..];
    }
    Some(labels.join(" "))
}

fn whole_name(base: &str, lang: Lang) -> Option<&'static str> {
    WHOLE
        .iter()
        .find(|(name, _, _)| *name == base)
        .map(|&(_, de, nl)| pick(lang, de, nl))
}

fn pick(lang: Lang, de: &'static str, nl: &'static str) -> &'static str {
    match lang {
        Lang::Nl => nl,
        _ => de,
    }
}

/// Mark names as they appear inside glyph names: (part, German, Dutch).
const MARKS: &[(&str, &str, &str)] = &[
    ("acute", "Akut", "accent aigu"),
    ("grave", "Gravis", "accent grave"),
    ("circumflex", "Zirkumflex", "accent circonflexe"),
    ("dieresis", "Trema", "trema"),
    ("tilde", "Tilde", "tilde"),
    ("ring", "Ring", "ring"),
    ("caron", "Hatschek", "hatsjek"),
    ("breve", "Brevis", "breve"),
    ("macron", "Makron", "macron"),
    ("cedilla", "Cedille", "cedille"),
    ("ogonek", "Ogonek", "ogonek"),
    ("dotaccent", "Punkt", "punt"),
    ("hungarumlaut", "Doppelakut", "dubbel accent aigu"),
    ("slash", "Schrägstrich", "schuine streep"),
    ("stroke", "Querstrich", "streep"),
    ("bar", "Querstrich", "streep"),
    ("croat", "Querstrich", "streep"),
    ("commaaccent", "Komma unten", "komma onder"),
    ("dotbelow", "Punkt unten", "punt onder"),
    ("hookabove", "Haken oben", "haakje boven"),
    ("hook", "Haken", "haakje"),
    ("horn", "Horn", "hoorn"),
    ("tonos", "Tonos", "tonos"),
    ("macronbelow", "Makron unten", "macron onder"),
    ("linebelow", "Linie unten", "lijn onder"),
    ("ringbelow", "Ring unten", "ring onder"),
    (
        "circumflexbelow",
        "Zirkumflex unten",
        "accent circonflexe onder",
    ),
    ("tildebelow", "Tilde unten", "tilde onder"),
    ("brevebelow", "Brevis unten", "breve onder"),
    ("dieresisbelow", "Trema unten", "trema onder"),
    ("doublegrave", "Doppelgravis", "dubbel accent grave"),
    ("invertedbreve", "umgekehrte Brevis", "omgekeerde breve"),
    ("dot", "Punkt", "punt"),
];

/// Bases longer than one letter that can carry marks: (name, German, Dutch).
const SPECIAL_BASES: &[(&str, &str, &str)] = &[
    ("ae", "ae-Ligatur", "ae-ligatuur"),
    ("AE", "AE-Ligatur", "AE-ligatuur"),
    ("oopen", "offenes o", "open o"),
    ("Oopen", "offenes O", "open O"),
    ("schwa", "Schwa", "sjwa"),
    ("Schwa", "Schwa", "Sjwa"),
    ("idotless", "i ohne Punkt", "i zonder punt"),
    ("jdotless", "j ohne Punkt", "j zonder punt"),
    ("Alpha", "Alpha", "Alfa"),
    ("alpha", "alpha", "alfa"),
    ("Beta", "Beta", "Bèta"),
    ("beta", "beta", "bèta"),
    ("Gamma", "Gamma", "Gamma"),
    ("gamma", "gamma", "gamma"),
    ("Delta", "Delta", "Delta"),
    ("delta", "delta", "delta"),
    ("Epsilon", "Epsilon", "Epsilon"),
    ("epsilon", "epsilon", "epsilon"),
    ("Zeta", "Zeta", "Zèta"),
    ("zeta", "zeta", "zèta"),
    ("Eta", "Eta", "Èta"),
    ("eta", "eta", "èta"),
    ("Theta", "Theta", "Thèta"),
    ("theta", "theta", "thèta"),
    ("Iota", "Jota", "Jota"),
    ("iota", "jota", "jota"),
    ("Kappa", "Kappa", "Kappa"),
    ("kappa", "kappa", "kappa"),
    ("Lambda", "Lambda", "Lambda"),
    ("lambda", "lambda", "lambda"),
    ("Mu", "My", "Mu"),
    ("mu", "my", "mu"),
    ("Nu", "Ny", "Nu"),
    ("nu", "ny", "nu"),
    ("Xi", "Xi", "Xi"),
    ("xi", "xi", "xi"),
    ("Omicron", "Omikron", "Omikron"),
    ("omicron", "omikron", "omikron"),
    ("Pi", "Pi", "Pi"),
    ("pi", "pi", "pi"),
    ("Rho", "Rho", "Rho"),
    ("rho", "rho", "rho"),
    ("Sigma", "Sigma", "Sigma"),
    ("sigma", "sigma", "sigma"),
    ("Tau", "Tau", "Tau"),
    ("tau", "tau", "tau"),
    ("Upsilon", "Ypsilon", "Ypsilon"),
    ("upsilon", "ypsilon", "ypsilon"),
    ("Phi", "Phi", "Phi"),
    ("phi", "phi", "phi"),
    ("Chi", "Chi", "Chi"),
    ("chi", "chi", "chi"),
    ("Psi", "Psi", "Psi"),
    ("psi", "psi", "psi"),
    ("Omega", "Omega", "Omega"),
    ("omega", "omega", "omega"),
];

/// Names that are translated as a whole: (name, German, Dutch).
const WHOLE: &[(&str, &str, &str)] = &[
    // Figures
    ("zero", "Null", "nul"),
    ("one", "Eins", "een"),
    ("two", "Zwei", "twee"),
    ("three", "Drei", "drie"),
    ("four", "Vier", "vier"),
    ("five", "Fünf", "vijf"),
    ("six", "Sechs", "zes"),
    ("seven", "Sieben", "zeven"),
    ("eight", "Acht", "acht"),
    ("nine", "Neun", "negen"),
    ("zerosuperior", "Null hochgestellt", "superscript nul"),
    ("onesuperior", "Eins hochgestellt", "superscript een"),
    ("twosuperior", "Zwei hochgestellt", "superscript twee"),
    ("threesuperior", "Drei hochgestellt", "superscript drie"),
    ("zeroinferior", "Null tiefgestellt", "subscript nul"),
    ("oneinferior", "Eins tiefgestellt", "subscript een"),
    ("twoinferior", "Zwei tiefgestellt", "subscript twee"),
    ("threeinferior", "Drei tiefgestellt", "subscript drie"),
    ("onehalf", "Einhalb", "een half"),
    ("onequarter", "Einviertel", "een kwart"),
    ("threequarters", "Dreiviertel", "drie kwart"),
    ("percent", "Prozent", "procent"),
    ("perthousand", "Promille", "promille"),
    // Special letters
    ("germandbls", "Eszett", "ringel-s"),
    ("Germandbls", "Versal-Eszett", "hoofdletter-ringel-s"),
    ("ae", "ae-Ligatur", "ae-ligatuur"),
    ("AE", "AE-Ligatur", "AE-ligatuur"),
    ("oe", "oe-Ligatur", "oe-ligatuur"),
    ("OE", "OE-Ligatur", "OE-ligatuur"),
    ("ij", "ij-Ligatur", "ij-ligatuur"),
    ("IJ", "IJ-Ligatur", "IJ-ligatuur"),
    ("oopen", "offenes o", "open o"),
    ("Oopen", "offenes O", "open O"),
    ("eth", "Eth", "eth"),
    ("Eth", "Eth", "Eth"),
    ("thorn", "Thorn", "thorn"),
    ("Thorn", "Thorn", "Thorn"),
    ("eng", "Eng", "eng"),
    ("Eng", "Eng", "Eng"),
    ("schwa", "Schwa", "sjwa"),
    ("Schwa", "Schwa", "Sjwa"),
    ("idotless", "i ohne Punkt", "i zonder punt"),
    ("dotlessi", "i ohne Punkt", "i zonder punt"),
    ("jdotless", "j ohne Punkt", "j zonder punt"),
    ("dotlessj", "j ohne Punkt", "j zonder punt"),
    ("kgreenlandic", "Kra", "kra"),
    ("longs", "langes s", "lange s"),
    ("sigmafinal", "Schluss-sigma", "slot-sigma"),
    // Spaces and punctuation
    ("space", "Leerzeichen", "spatie"),
    ("nbspace", "geschütztes Leerzeichen", "harde spatie"),
    ("exclam", "Ausrufezeichen", "uitroepteken"),
    (
        "exclamdown",
        "umgekehrtes Ausrufezeichen",
        "omgekeerd uitroepteken",
    ),
    ("question", "Fragezeichen", "vraagteken"),
    (
        "questiondown",
        "umgekehrtes Fragezeichen",
        "omgekeerd vraagteken",
    ),
    (
        "quotedbl",
        "gerades Anführungszeichen",
        "recht aanhalingsteken",
    ),
    ("quotesingle", "gerader Apostroph", "rechte apostrof"),
    ("quoteleft", "Anführung links", "aanhalingsteken links"),
    ("quoteright", "Anführung rechts", "aanhalingsteken rechts"),
    ("quotesinglbase", "Anführung unten", "aanhalingsteken onder"),
    (
        "quotedblleft",
        "Doppelanführung links",
        "dubbel aanhalingsteken links",
    ),
    (
        "quotedblright",
        "Doppelanführung rechts",
        "dubbel aanhalingsteken rechts",
    ),
    (
        "quotedblbase",
        "Doppelanführung unten",
        "dubbel aanhalingsteken onder",
    ),
    ("guillemetleft", "Guillemet links", "guillemet links"),
    ("guillemetright", "Guillemet rechts", "guillemet rechts"),
    ("guillemotleft", "Guillemet links", "guillemet links"),
    ("guillemotright", "Guillemet rechts", "guillemet rechts"),
    (
        "guilsinglleft",
        "einfaches Guillemet links",
        "enkel guillemet links",
    ),
    (
        "guilsinglright",
        "einfaches Guillemet rechts",
        "enkel guillemet rechts",
    ),
    ("comma", "Komma", "komma"),
    ("period", "Punkt", "punt"),
    ("colon", "Doppelpunkt", "dubbele punt"),
    ("semicolon", "Semikolon", "puntkomma"),
    ("ellipsis", "Auslassungspunkte", "beletselteken"),
    ("periodcentered", "Mittelpunkt", "middenpunt"),
    ("bullet", "Aufzählungspunkt", "opsommingsteken"),
    ("hyphen", "Bindestrich", "koppelteken"),
    ("softhyphen", "weicher Trennstrich", "zacht afbreekstreepje"),
    ("endash", "Halbgeviertstrich", "en-streepje"),
    ("emdash", "Geviertstrich", "em-streepje"),
    ("underscore", "Unterstrich", "underscore"),
    ("slash", "Schrägstrich", "schuine streep"),
    ("backslash", "umgekehrter Schrägstrich", "backslash"),
    ("bar", "senkrechter Strich", "verticale streep"),
    ("brokenbar", "unterbrochener Strich", "onderbroken streep"),
    ("parenleft", "Klammer auf", "haakje openen"),
    ("parenright", "Klammer zu", "haakje sluiten"),
    (
        "bracketleft",
        "eckige Klammer auf",
        "vierkant haakje openen",
    ),
    (
        "bracketright",
        "eckige Klammer zu",
        "vierkant haakje sluiten",
    ),
    ("braceleft", "geschweifte Klammer auf", "accolade openen"),
    ("braceright", "geschweifte Klammer zu", "accolade sluiten"),
    ("ampersand", "Und-Zeichen", "ampersand"),
    ("asterisk", "Sternchen", "sterretje"),
    ("at", "At-Zeichen", "apenstaartje"),
    ("numbersign", "Raute", "hekje"),
    ("section", "Paragraf", "paragraafteken"),
    ("paragraph", "Absatzzeichen", "alineateken"),
    ("dagger", "Kreuz", "obelisk"),
    ("daggerdbl", "Doppelkreuz", "dubbele obelisk"),
    ("ordfeminine", "Ordinalzeichen a", "ordinaalteken a"),
    ("ordmasculine", "Ordinalzeichen o", "ordinaalteken o"),
    ("copyright", "Copyright", "copyright"),
    ("registered", "eingetragene Marke", "gedeponeerd merk"),
    ("trademark", "Markenzeichen", "handelsmerk"),
    // Currency and math
    ("dollar", "Dollar", "dollar"),
    ("cent", "Cent", "cent"),
    ("sterling", "Pfund", "pond"),
    ("yen", "Yen", "yen"),
    ("euro", "Euro", "euro"),
    ("Euro", "Euro", "euro"),
    ("currency", "Währungszeichen", "valutateken"),
    ("plus", "Plus", "plus"),
    ("minus", "Minus", "minteken"),
    ("plusminus", "Plusminus", "plus-minteken"),
    ("multiply", "Mal", "maalteken"),
    ("divide", "Geteilt", "deelteken"),
    ("equal", "Gleich", "is-gelijkteken"),
    ("notequal", "Ungleich", "ongelijkteken"),
    ("less", "Kleiner als", "kleiner dan"),
    ("greater", "Größer als", "groter dan"),
    ("lessequal", "Kleiner gleich", "kleiner dan of gelijk aan"),
    ("greaterequal", "Größer gleich", "groter dan of gelijk aan"),
    ("approxequal", "Ungefähr gleich", "ongeveer gelijk aan"),
    ("infinity", "Unendlich", "oneindig"),
    ("fraction", "Bruchstrich", "breukstreep"),
    ("logicalnot", "Negation", "negatieteken"),
    ("degree", "Grad", "graden"),
    ("micro", "Mikro", "micro"),
    ("asciicircum", "Zirkumflex (ASCII)", "caret"),
    ("asciitilde", "Tilde (ASCII)", "tilde (ASCII)"),
    // Spacing marks
    ("acute", "Akut", "accent aigu"),
    ("grave", "Gravis", "accent grave"),
    ("circumflex", "Zirkumflex", "accent circonflexe"),
    ("dieresis", "Trema", "trema"),
    ("tilde", "Tilde", "tilde"),
    ("ring", "Ring", "ring"),
    ("caron", "Hatschek", "hatsjek"),
    ("breve", "Brevis", "breve"),
    ("macron", "Makron", "macron"),
    ("cedilla", "Cedille", "cedille"),
    ("ogonek", "Ogonek", "ogonek"),
    ("dotaccent", "Punkt", "punt"),
    ("hungarumlaut", "Doppelakut", "dubbel accent aigu"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn de(name: &str) -> String {
        localized_rune_name(name, Lang::De).unwrap_or_else(|| name.to_string())
    }

    fn nl(name: &str) -> String {
        localized_rune_name(name, Lang::Nl).unwrap_or_else(|| name.to_string())
    }

    #[test]
    fn german_names_are_built_from_letters_and_marks() {
        assert_eq!(de("adieresis"), "a Trema");
        assert_eq!(de("Adieresis"), "A Trema");
        assert_eq!(de("Oslash"), "O Schrägstrich");
        assert_eq!(de("oopen"), "offenes o");
        assert_eq!(de("comma"), "Komma");
        assert_eq!(de("zero"), "Null");
        assert_eq!(de("germandbls"), "Eszett");
        assert_eq!(de("eacute"), "e Akut");
        assert_eq!(de("Ccaron"), "C Hatschek");
        assert_eq!(de("Aringacute"), "A Ring Akut");
        assert_eq!(de("udieresisgrave"), "u Trema Gravis");
        assert_eq!(de("ohornhookabove"), "o Horn Haken oben");
        assert_eq!(de("Lslash"), "L Schrägstrich");
        assert_eq!(de("dcroat"), "d Querstrich");
        assert_eq!(de("scommaaccent"), "s Komma unten");
        assert_eq!(de("odblgrave"), "odblgrave");
        assert_eq!(de("aeacute"), "ae-Ligatur Akut");
        assert_eq!(de("acutecomb"), "Akut kombinierend");
        assert_eq!(de("quotedblbase"), "Doppelanführung unten");
        // Names that a letter-plus-marks reading would get wrong.
        assert_eq!(de("thorn"), "Thorn");
        assert_eq!(de("eng"), "Eng");
        assert_eq!(de("space"), "Leerzeichen");
    }

    #[test]
    fn dutch_names_use_dutch_words() {
        assert_eq!(nl("adieresis"), "a trema");
        assert_eq!(nl("comma"), "komma");
        assert_eq!(nl("zero"), "nul");
        assert_eq!(nl("germandbls"), "ringel-s");
        assert_eq!(nl("eacute"), "e accent aigu");
        assert_eq!(nl("ccedilla"), "c cedille");
        assert_eq!(nl("Oslash"), "O schuine streep");
        assert_eq!(nl("IJ"), "IJ-ligatuur");
        assert_eq!(nl("a-cy"), "a cyrillisch");
    }

    #[test]
    fn suffixes_ligatures_and_scripts() {
        assert_eq!(de("adieresis.ss01"), "a Trema .ss01");
        assert_eq!(de("zero.osf"), "Null .osf");
        assert_eq!(de("a.sc"), "a.sc");
        assert_eq!(de("a"), "a");
        assert_eq!(de("f_i"), "f_i");
        assert_eq!(de("f_f_i.liga"), "f_f_i.liga");
        assert_eq!(de("a-cy"), "a kyrillisch");
        assert_eq!(de("zhe-cy.loclBGR"), "zhe kyrillisch .loclBGR");
        assert_eq!(de("Alpha"), "Alpha");
        assert_eq!(de("mu"), "my");
        assert_eq!(de("alphatonos"), "alpha Tonos");
        assert_eq!(de("iotadieresistonos"), "jota Trema Tonos");
        assert_eq!(nl("Alpha"), "Alfa");
    }

    #[test]
    fn unknown_names_stay_as_they_are() {
        for name in [
            ".notdef",
            "uni0E3F",
            "myGlyph",
            "leftArrowCurvingRight",
            "A.alt",
            "alef-hb",
            "",
        ] {
            assert_eq!(localized_rune_name(name, Lang::De), None, "{name}");
            assert_eq!(localized_rune_name(name, Lang::Nl), None, "{name}");
        }
        assert_eq!(localized_rune_name("adieresis", Lang::En), None);
    }
}
