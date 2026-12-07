//! Features that follow from the document: names like `a.ss01` or `f_i`, the
//! kerning, and the anchors of letters and marks.

use std::collections::{BTreeMap, BTreeSet};

use crate::designspace::{AxisRange, DesignSpace};
use crate::i18n::t;
use crate::model::{Category, Font};

use super::features::{add_class_pair, Compiler};
use super::glyphs::{ligature_parts, Alternate, Glyph, GlyphSet};
use super::layout::{
    gdef, Anchor, ClassPairs, Conditional, Glyphs, Layout, Lookup, MarkTarget, Rules, Value,
    DEFAULT_LANGUAGE, DEFAULT_SCRIPT, IGNORE_MARKS,
};
use super::tables::Names;
use super::variation::{deltas, Store};
use super::write::to_i16;

/// A comment with this text keeps the generated rules next to manual ones.
pub const MARKER: &str = "# Automatic Code";

/// Generated features that come before the manual ones, because a shaper
/// must see their replacements first.
pub const EARLY_FEATURES: [&str; 6] = ["ccmp", "locl", "init", "medi", "fina", "isol"];

/// Whether the generated code of `tag` is used: when the document has no code
/// for the feature, or code that asks for the automatic code as well.
pub fn generates(font: &Font, tag: &str) -> bool {
    let manual = font
        .features
        .iter()
        .filter(|feature| feature.tag.trim() == tag && !feature.code.trim().is_empty());
    let mut manual = manual.peekable();
    manual.peek().is_none() || manual.any(|feature| feature.code.contains(MARKER))
}

pub struct LayoutTables {
    pub gsub: Option<Vec<u8>>,
    pub gpos: Option<Vec<u8>>,
    pub gdef: Option<Vec<u8>>,
    pub context: usize,
}

/// Everything the features of a font consist of, before it is written.
pub struct Compiled {
    pub substitutions: Layout,
    pub positions: Layout,
    pub set_names: BTreeMap<[u8; 4], String>,
    /// Tags that were added without any code in the document.
    pub automatic: Vec<String>,
}

pub fn compile(font: &Font, set: &GlyphSet, store: &mut Store) -> Result<Compiled, String> {
    let ids = set.ids();
    let mut compiler = Compiler::new(&ids);
    let generated = substitutions(&set.glyphs);
    let mut automatic = Vec::new();
    // The order of features decides which replacement a shaper sees first.
    let (early, late): (Vec<_>, Vec<_>) = generated
        .iter()
        .filter(|(tag, _)| generates(font, tag))
        .partition(|(tag, _)| EARLY_FEATURES.contains(&tag.as_str()));
    for (tag, code) in early {
        compiler.compile(tag, code)?;
        automatic.push(tag.clone());
    }
    for feature in &font.features {
        compiler.compile(&feature.tag, &feature.code)?;
    }
    for (tag, code) in late {
        compiler.compile(tag, code)?;
        automatic.push(tag.clone());
    }
    let mut positions = std::mem::take(&mut compiler.positions);
    let substitutions = std::mem::take(&mut compiler.substitutions);
    let set_names = std::mem::take(&mut compiler.set_names);

    let wanted = |tag: &str| generates(font, tag);
    let mut add = |tag: &[u8; 4], lookups: Vec<Lookup>| {
        if lookups.is_empty() {
            return;
        }
        let start = positions.lookups.len();
        let indices = start..start + lookups.len();
        positions.lookups.extend(lookups);
        positions
            .systems
            .entry((DEFAULT_SCRIPT, DEFAULT_LANGUAGE))
            .or_default()
            .entry(*tag)
            .or_default()
            .extend(indices);
        automatic.push(String::from_utf8_lossy(tag).to_string());
    };
    if wanted("curs") {
        add(b"curs", cursive(set, store)?);
    }
    if wanted("kern") {
        add(b"kern", kerning(font, &set.glyphs, &ids));
    }
    if wanted("mark") {
        add(b"mark", marks(set, store)?);
    }
    if wanted("mkmk") {
        add(b"mkmk", marks_on_marks(set, store)?);
    }
    automatic.sort();
    automatic.dedup();
    Ok(Compiled {
        substitutions,
        positions,
        set_names,
        automatic,
    })
}

pub fn tables(
    font: &Font,
    set: &GlyphSet,
    space: Option<&DesignSpace>,
    names: &mut Names,
) -> Result<LayoutTables, String> {
    let mut store = Store::new(space.map_or(0, |space| space.axes.len()));
    let mut compiled = compile(font, set, &mut store)?;
    for (tag, name) in &compiled.set_names {
        compiled.substitutions.names.insert(*tag, names.add(name)?);
    }
    if let Some(space) = space {
        add_alternates(&mut compiled.substitutions, set, space)?;
    }
    let mut mark_sets = Vec::new();
    let gsub = (!compiled.substitutions.is_empty())
        .then(|| compiled.substitutions.build(true, &mut mark_sets))
        .transpose()?;
    let gpos = (!compiled.positions.is_empty())
        .then(|| compiled.positions.build(false, &mut mark_sets))
        .transpose()?;
    let classes = glyph_classes(&set.glyphs);
    let needed =
        !mark_sets.is_empty() || !store.is_empty() || classes.values().any(|class| *class > 1);
    let gdef = needed
        .then(|| gdef(&classes, &mark_sets, &store))
        .transpose()?;
    Ok(LayoutTables {
        gsub,
        gpos,
        gdef,
        context: compiled
            .substitutions
            .context()
            .max(compiled.positions.context()),
    })
}

/// 1 base, 2 ligature, 3 mark.
fn glyph_classes(glyphs: &[Glyph]) -> BTreeMap<u16, u16> {
    glyphs
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, glyph)| glyph.color.is_none())
        .filter_map(|(index, glyph)| {
            let class = if glyph.is_mark() {
                3
            } else if glyph.is_ligature() {
                2
            } else if glyph.category == Category::Letter || has_base_anchor(glyph) {
                1
            } else {
                return None;
            };
            Some((index as u16, class))
        })
        .collect()
}

fn has_base_anchor(glyph: &Glyph) -> bool {
    glyph
        .default_source()
        .anchors
        .iter()
        .any(|anchor| !anchor.name.starts_with('_'))
}

// ---------------------------------------------------------------------------
// Substitutions from names
// ---------------------------------------------------------------------------

/// Suffixes that are feature tags themselves.
const PLAIN_TAGS: [&str; 26] = [
    "c2pc", "c2sc", "calt", "case", "dnom", "fina", "hist", "init", "isol", "lnum", "medi", "numr",
    "onum", "ordn", "ornm", "pcap", "pnum", "salt", "sinf", "smcp", "subs", "sups", "swsh", "titl",
    "tnum", "zero",
];

/// Generated feature code, sorted by tag. The same text is shown to the user.
pub fn substitutions(glyphs: &[Glyph]) -> Vec<(String, String)> {
    let names: BTreeMap<&str, &Glyph> = glyphs
        .iter()
        .filter(|glyph| glyph.color.is_none() && !glyph.name.contains(".rvrn"))
        .map(|glyph| (glyph.name.as_str(), glyph))
        .collect();
    let by_code: BTreeMap<u32, &str> = names
        .values()
        .flat_map(|glyph| {
            glyph
                .unicodes
                .iter()
                .map(|code| (*code, glyph.name.as_str()))
        })
        .collect();
    let mut rules: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut localized: BTreeMap<(&str, String), Vec<String>> = BTreeMap::new();
    let mut choices: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    // `a.sc` and `a.smcp` would contradict each other: the first one counts.
    let mut replaced: BTreeSet<(String, String)> = BTreeSet::new();

    for (name, glyph) in &names {
        if let Some((tag, parts)) = ligature(name, &names) {
            rules
                .entry(tag.to_string())
                .or_default()
                .push(format!("sub {} by {name};", parts.join(" ")));
        }
        let Some((base, suffix)) = name.rsplit_once('.').filter(|(base, _)| !base.is_empty())
        else {
            continue;
        };
        let Some(original) = names.get(base) else {
            continue;
        };
        let rule = format!("sub {base} by {name};");
        if let Some(language) = suffix.strip_prefix("locl").filter(|tag| tag.len() == 3) {
            let script = script_tag(if glyph.script.is_empty() {
                &original.script
            } else {
                &glyph.script
            });
            localized
                .entry((script, language.to_uppercase()))
                .or_default()
                .push(rule);
            continue;
        }
        let lower = original
            .unicodes
            .iter()
            .filter_map(|code| char::from_u32(*code))
            .find(|ch| ch.is_lowercase());
        let tag = match suffix {
            "sc" if lower.is_some() => "smcp",
            "sc" => "c2sc",
            "lf" => "lnum",
            "osf" => "onum",
            "tf" => "tnum",
            "alt" => "salt",
            suffix if PLAIN_TAGS.contains(&suffix) => suffix,
            suffix if is_numbered(suffix, "ss", 20) || is_numbered(suffix, "cv", 99) => suffix,
            _ => continue,
        };
        if tag == "salt" {
            choices.entry(base).or_default().push(name);
        } else if replaced.insert((tag.to_string(), base.to_string())) {
            rules.entry(tag.to_string()).or_default().push(rule);
        }
        // Small capitals also replace the capital, unless it has its own.
        if tag == "smcp" {
            let mut upper = lower.into_iter().flat_map(char::to_uppercase);
            if let (Some(upper), None) = (upper.next(), upper.next()) {
                if let Some(capital) = by_code.get(&(upper as u32)) {
                    let own = ["sc", "c2sc"]
                        .iter()
                        .any(|suffix| names.contains_key(format!("{capital}.{suffix}").as_str()));
                    if !own && replaced.insert(("c2sc".to_string(), capital.to_string())) {
                        rules
                            .entry("c2sc".to_string())
                            .or_default()
                            .push(format!("sub {capital} by {name};"));
                    }
                }
            }
        }
    }
    for (base, names) in choices {
        let rule = match names.as_slice() {
            [name] => format!("sub {base} by {name};"),
            names => format!("sub {base} from [{}];", names.join(" ")),
        };
        rules.entry("salt".to_string()).or_default().push(rule);
    }
    if let Some(code) = fractions(&names) {
        rules.insert("frac".to_string(), code);
    }
    let mut script = "";
    for ((next, language), mut code) in localized {
        let target = rules.entry("locl".to_string()).or_default();
        if script != next {
            target.push(format!("script {next};"));
            script = next;
        }
        target.push(format!("language {language};"));
        target.append(&mut code);
    }
    rules
        .into_iter()
        .map(|(tag, rules)| (tag, rules.join("\n")))
        .collect()
}

fn is_numbered(suffix: &str, prefix: &str, highest: u32) -> bool {
    suffix
        .strip_prefix(prefix)
        .filter(|number| number.len() == 2)
        .and_then(|number| number.parse::<u32>().ok())
        .is_some_and(|number| (1..=highest).contains(&number))
}

/// The features a ligature can belong to; the name suffix picks one, and a
/// name without a suffix is a standard ligature (`f_i`, `f_i.dlig`).
pub const LIGATURE_TAGS: [&str; 4] = ["liga", "dlig", "hlig", "rlig"];

/// The feature of a ligature and the glyphs it is made of.
fn ligature<'a>(
    name: &'a str,
    names: &BTreeMap<&str, &Glyph>,
) -> Option<(&'static str, Vec<&'a str>)> {
    ligature_rule(name, |part| names.contains_key(part))
}

/// The feature of a rune named like a ligature and the runes it stands for,
/// when `has` knows all of them.
pub fn ligature_rule<'a>(
    name: &'a str,
    has: impl Fn(&str) -> bool,
) -> Option<(&'static str, Vec<&'a str>)> {
    let tag = match name.split_once('.').map(|(_, suffix)| suffix) {
        None => "liga",
        Some(suffix) => *LIGATURE_TAGS.iter().find(|tag| **tag == suffix)?,
    };
    let stem = name.split('.').next().unwrap_or(name);
    let parts = match stem {
        "ff" => vec!["f", "f"],
        "fi" => vec!["f", "i"],
        "fl" => vec!["f", "l"],
        "ffi" => vec!["f", "f", "i"],
        "ffl" => vec!["f", "f", "l"],
        stem => ligature_parts(stem)?,
    };
    parts.iter().all(|part| has(part)).then_some((tag, parts))
}

/// `1/2` becomes a fraction when all figures exist as numerator and
/// denominator.
fn fractions(names: &BTreeMap<&str, &Glyph>) -> Option<Vec<String>> {
    const FIGURES: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    let class = |suffix: &str| -> Option<String> {
        let glyphs: Option<Vec<String>> = FIGURES
            .iter()
            .map(|figure| {
                let name = format!("{figure}{suffix}");
                names.contains_key(name.as_str()).then_some(name)
            })
            .collect();
        glyphs.map(|glyphs| format!("[{}]", glyphs.join(" ")))
    };
    let (figures, numerators, denominators) = (class("")?, class(".numr")?, class(".dnom")?);
    let slash = ["fraction", "slash"]
        .into_iter()
        .find(|name| names.contains_key(name))?;
    let mut rules = vec![format!(
        "lookup NUMERATORS {{ sub {figures} by {numerators}; }} NUMERATORS;"
    )];
    if slash == "fraction" && names.contains_key("slash") {
        rules.push("lookup BAR { sub slash by fraction; } BAR;".to_string());
    }
    rules.push(format!(
        "lookup DENOMINATORS {{ sub [{slash} {}]  {numerators}' by {denominators}; }} DENOMINATORS;",
        denominators.trim_matches(['[', ']'])
    ));
    Some(rules)
}

fn script_tag(script: &str) -> &'static str {
    match script.to_lowercase().as_str() {
        "cyrillic" => "cyrl",
        "greek" => "grek",
        "arabic" => "arab",
        "hebrew" => "hebr",
        "armenian" => "armn",
        "georgian" => "geor",
        _ => "latn",
    }
}

// ---------------------------------------------------------------------------
// Kerning
// ---------------------------------------------------------------------------

/// All kerning in one lookup. Pairs with single glyphs are exceptions to the
/// group pairs and are therefore listed in front of them. A default kerning
/// fills every class subtable and ends the lookup with one more subtable that
/// covers all remaining pairs, so a pair without a rule gets the default and
/// any pair or group value, zero included, wins over it.
fn kerning(font: &Font, glyphs: &[Glyph], ids: &BTreeMap<&str, u16>) -> Vec<Lookup> {
    let group = |name: &str, left: bool| -> Glyphs {
        glyphs
            .iter()
            .enumerate()
            .filter(|(_, glyph)| {
                let own = if left {
                    &glyph.left_group
                } else {
                    &glyph.right_group
                };
                !name.is_empty() && own == name
            })
            .map(|(index, _)| index as u16)
            .collect()
    };
    let side = |name: &str, is_group: bool, left: bool| -> Glyphs {
        if is_group {
            group(name, left)
        } else {
            ids.get(name).copied().into_iter().collect()
        }
    };
    let fill = Value::advance(to_i16(font.default_kerning));
    let filled = fill != Value::default();
    // The glyphs `Font::takes_default_kerning` leaves out.
    let excluded: Glyphs = glyphs
        .iter()
        .enumerate()
        .filter(|(_, glyph)| {
            matches!(glyph.category, Category::Mark | Category::Separator)
                || glyph.default_source().advance <= 0.0
        })
        .map(|(index, _)| index as u16)
        .collect();
    let mut single = BTreeMap::new();
    let mut classes = Vec::new();
    for (left_is_group, right_is_group) in
        [(true, true), (true, false), (false, true), (false, false)]
    {
        for pair in font.kerning.iter() {
            if (pair.left_is_group, pair.right_is_group) != (left_is_group, right_is_group) {
                continue;
            }
            let left = side(&pair.left, left_is_group, true);
            let right = side(&pair.right, right_is_group, false);
            if left.is_empty() || right.is_empty() {
                continue;
            }
            let value = Value::advance(to_i16(pair.value));
            if left_is_group && right_is_group {
                if value.advance == 0 && !filled {
                    continue;
                }
                // A class subtable hands the default to every glyph its
                // classes name, on either side, so glyphs without it are
                // listed one by one instead.
                let split = |glyphs: Glyphs| -> (Glyphs, Glyphs) {
                    if filled {
                        glyphs
                            .into_iter()
                            .partition(|glyph| excluded.contains(glyph))
                    } else {
                        (Glyphs::new(), glyphs)
                    }
                };
                let ((alone, left), (apart, right)) = (split(left), split(right));
                let one_by_one = alone
                    .iter()
                    .flat_map(|a| apart.iter().chain(&right).map(move |b| (*a, *b)))
                    .chain(
                        left.iter()
                            .flat_map(|a| apart.iter().map(move |b| (*a, *b))),
                    );
                for key in one_by_one {
                    single.insert(key, (value, Value::default()));
                }
                if !left.is_empty() && !right.is_empty() {
                    add_class_pair(&mut classes, left, right, value, Value::default());
                }
                continue;
            }
            for a in &left {
                for b in &right {
                    single.insert((*a, *b), (value, Value::default()));
                }
            }
        }
    }
    if filled {
        for table in &mut classes {
            table.fill = fill;
            table.unfilled = excluded.clone();
        }
        let takers: Glyphs = (0..glyphs.len() as u16)
            .filter(|glyph| !excluded.contains(glyph))
            .collect();
        if !takers.is_empty() {
            classes.push(ClassPairs {
                pairs: vec![(takers, excluded, Value::default(), Value::default())],
                fill,
                unfilled: Glyphs::new(),
            });
        }
    }
    if single.values().all(|(value, _)| value.advance == 0) && classes.is_empty() {
        return Vec::new();
    }
    let mut lookup = Lookup::new(Rules::Pair {
        glyphs: single,
        classes,
    });
    lookup.flag = IGNORE_MARKS;
    vec![lookup]
}

// ---------------------------------------------------------------------------
// Anchors
// ---------------------------------------------------------------------------

/// The position of an anchor, with its movement across the design space.
fn anchor(glyph: &Glyph, name: &str, store: &mut Store) -> Result<Option<Anchor>, String> {
    let position = |source: usize| {
        glyph.sources[source]
            .anchors
            .iter()
            .find(|anchor| anchor.name == name)
            .map(|anchor| anchor.pos)
    };
    let Some(default) = position(0) else {
        return Ok(None);
    };
    let mut result = Anchor {
        x: to_i16(default.x),
        y: to_i16(default.y),
        ..Anchor::default()
    };
    if glyph.sources.len() > 1 {
        let positions: Vec<_> = (0..glyph.sources.len())
            .map(|source| position(source).unwrap_or(default))
            .collect();
        let locations: Vec<Vec<f64>> = glyph
            .sources
            .iter()
            .map(|source| source.location.clone())
            .collect();
        let axes = [
            positions
                .iter()
                .map(|position| position.x)
                .collect::<Vec<f64>>(),
            positions.iter().map(|position| position.y).collect(),
        ];
        let varying = deltas(&locations, &axes)?;
        if !varying[0].is_empty() {
            result.vary_x = Some(store.add(&varying[0])?);
        }
        if !varying[1].is_empty() {
            result.vary_y = Some(store.add(&varying[1])?);
        }
    }
    Ok(Some(result))
}

/// Marks by the name of the anchor they attach to.
fn mark_classes(
    set: &GlyphSet,
    store: &mut Store,
) -> Result<BTreeMap<String, BTreeMap<u16, Anchor>>, String> {
    let mut classes: BTreeMap<String, BTreeMap<u16, Anchor>> = BTreeMap::new();
    for (index, glyph) in set
        .glyphs
        .iter()
        .enumerate()
        .filter(|(_, glyph)| glyph.is_mark())
    {
        for named in &glyph.default_source().anchors {
            let Some(target) = named.name.strip_prefix('_').filter(|name| !name.is_empty()) else {
                continue;
            };
            if let Some(position) = anchor(glyph, &named.name, store)? {
                classes
                    .entry(target.to_string())
                    .or_default()
                    .insert(index as u16, position);
            }
        }
    }
    Ok(classes)
}

fn marks(set: &GlyphSet, store: &mut Store) -> Result<Vec<Lookup>, String> {
    let mut lookups = Vec::new();
    for (name, marks) in mark_classes(set, store)? {
        let mut bases = BTreeMap::new();
        let mut ligatures = BTreeMap::new();
        for (index, glyph) in set.glyphs.iter().enumerate() {
            if glyph.is_mark() || glyph.color.is_some() {
                continue;
            }
            // `top_1`, `top_2` … belong to the components of a ligature.
            let components = glyph
                .default_source()
                .anchors
                .iter()
                .filter_map(|anchor| {
                    anchor
                        .name
                        .strip_prefix(name.as_str())?
                        .strip_prefix('_')?
                        .parse()
                        .ok()
                })
                .max()
                .unwrap_or(0usize)
                .min(99);
            if components > 0 {
                let count =
                    components.max(ligature_parts(&glyph.name).map_or(0, |parts| parts.len()));
                let anchors = (1..=count)
                    .map(|number| anchor(glyph, &format!("{name}_{number}"), store))
                    .collect::<Result<Vec<_>, _>>()?;
                ligatures.insert(index as u16, anchors);
            } else if let Some(position) = anchor(glyph, &name, store)? {
                if glyph.is_ligature() {
                    let count = ligature_parts(&glyph.name).map_or(1, |parts| parts.len());
                    ligatures.insert(index as u16, vec![Some(position); count]);
                } else {
                    bases.insert(index as u16, vec![Some(position)]);
                }
            }
        }
        for (target, bases) in [(MarkTarget::Base, bases), (MarkTarget::Ligature, ligatures)] {
            if !bases.is_empty() {
                lookups.push(Lookup::new(Rules::Marks {
                    target,
                    marks: marks.clone(),
                    bases,
                }));
            }
        }
    }
    Ok(lookups)
}

fn marks_on_marks(set: &GlyphSet, store: &mut Store) -> Result<Vec<Lookup>, String> {
    let mut lookups = Vec::new();
    for (name, marks) in mark_classes(set, store)? {
        let mut bases = BTreeMap::new();
        for (index, glyph) in set
            .glyphs
            .iter()
            .enumerate()
            .filter(|(_, glyph)| glyph.is_mark())
        {
            if let Some(position) = anchor(glyph, &name, store)? {
                bases.insert(index as u16, vec![Some(position)]);
            }
        }
        if bases.is_empty() {
            continue;
        }
        // Marks of other kinds in between must not interrupt the stack.
        let stack: Glyphs = marks.keys().chain(bases.keys()).copied().collect();
        let mut lookup = Lookup::new(Rules::Marks {
            target: MarkTarget::Mark,
            marks,
            bases,
        });
        lookup.marks = Some(stack);
        lookups.push(lookup);
    }
    Ok(lookups)
}

fn cursive(set: &GlyphSet, store: &mut Store) -> Result<Vec<Lookup>, String> {
    let mut map = BTreeMap::new();
    let mut right_to_left = false;
    for (index, glyph) in set.glyphs.iter().enumerate() {
        let entry = anchor(glyph, "entry", store)?;
        let exit = anchor(glyph, "exit", store)?;
        if entry.is_some() || exit.is_some() {
            right_to_left |= glyph.script.eq_ignore_ascii_case("arabic");
            map.insert(index as u16, (entry, exit));
        }
    }
    let connects = map.values().any(|(entry, _)| entry.is_some())
        && map.values().any(|(_, exit)| exit.is_some());
    if !connects {
        return Ok(Vec::new());
    }
    let mut lookup = Lookup::new(Rules::Cursive(map));
    lookup.flag = IGNORE_MARKS | u16::from(right_to_left);
    Ok(vec![lookup])
}

// ---------------------------------------------------------------------------
// Alternate layers
// ---------------------------------------------------------------------------

/// Replaces glyphs inside parts of the design space. Where ranges overlap, the
/// lookups of all of them apply; the earlier condition has precedence.
fn add_alternates(layout: &mut Layout, set: &GlyphSet, space: &DesignSpace) -> Result<(), String> {
    if set.alternates.is_empty() {
        return Ok(());
    }
    let ids = set.ids();
    let mut lookups = Vec::new();
    for alternate in &set.alternates {
        let pairs = alternate
            .pairs
            .iter()
            .filter_map(|(from, to)| Some((*ids.get(from.as_str())?, *ids.get(to.as_str())?)))
            .collect();
        layout.lookups.push(Lookup::new(Rules::Single(pairs)));
        lookups.push(layout.lookups.len() - 1);
    }
    // `rvrn` has to run before all other lookups.
    move_to_front(layout, lookups.len());
    let boxes: Vec<Vec<(f64, f64)>> = set
        .alternates
        .iter()
        .map(|alternate| region(alternate, space))
        .collect();
    let mut combinations: Vec<(Vec<usize>, Vec<(f64, f64)>)> =
        vec![(Vec::new(), vec![(-1.0, 1.0); space.axes.len()])];
    for (index, region) in boxes.iter().enumerate() {
        for known in 0..combinations.len() {
            let (members, area) = &combinations[known];
            let overlap: Vec<(f64, f64)> = area
                .iter()
                .zip(region)
                .map(|(a, b)| (a.0.max(b.0), a.1.min(b.1)))
                .collect();
            if overlap.iter().all(|(min, max)| min <= max) {
                let mut members = members.clone();
                members.push(index);
                combinations.push((members, overlap));
            }
        }
        if combinations.len() > 4096 {
            return Err(t("Too many alternate layers overlap in the design space.").to_string());
        }
    }
    // The first matching record wins, so the most specific ones come first.
    combinations.sort_by_key(|(members, _)| std::cmp::Reverse(members.len()));
    let records = combinations
        .into_iter()
        .filter(|(members, _)| !members.is_empty())
        .map(|(members, area)| {
            let ranges = area
                .into_iter()
                .enumerate()
                .filter(|(_, (min, max))| *min > -1.0 || *max < 1.0)
                .map(|(axis, (min, max))| (axis as u16, min, max))
                .collect();
            (ranges, members)
        })
        .collect();
    layout.conditional = Some(Conditional {
        tag: *b"rvrn",
        records,
    });
    Ok(())
}

/// Moves the last `count` lookups to the start and corrects all references.
fn move_to_front(layout: &mut Layout, count: usize) {
    let old = layout.lookups.len() - count;
    layout.lookups.rotate_right(count);
    let moved = |index: usize| {
        if index < old {
            index + count
        } else {
            index - old
        }
    };
    for lookup in &mut layout.lookups {
        if let Rules::Context(rules) = &mut lookup.rules {
            for (_, target) in rules.iter_mut().flat_map(|rule| &mut rule.actions) {
                *target = moved(*target);
            }
        }
    }
    for lookups in layout
        .systems
        .values_mut()
        .flat_map(|features| features.values_mut())
    {
        for index in lookups {
            *index = moved(*index);
        }
    }
}

/// Normalized limits on every axis; the upper limit is not part of the range.
fn region(alternate: &Alternate, space: &DesignSpace) -> Vec<(f64, f64)> {
    const STEP: f64 = 1.0 / 16_384.0;
    let mut region = vec![(-1.0, 1.0); space.axes.len()];
    for AxisRange { axis, min, max } in &alternate.ranges {
        let definition = &space.axes[*axis];
        let limits: &mut (f64, f64) = &mut region[*axis];
        if let Some(min) = min.filter(|min| *min > definition.min) {
            limits.0 = if min > definition.max {
                2.0
            } else {
                limits.0.max(definition.normalize(min))
            };
        }
        if let Some(max) = max.filter(|max| *max <= definition.max) {
            limits.1 = if max <= definition.min {
                -2.0
            } else {
                limits.1.min(definition.normalize(max) - STEP)
            };
        }
    }
    region
}
