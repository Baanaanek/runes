//! Compiles feature code in the syntax of the OpenType Feature File.

use std::collections::{BTreeMap, HashMap};

use crate::i18n::t;
use crate::tr;

use super::layout::{
    tag, ClassPairs, Context, Glyphs, Layout, Lookup, Rules, Value, DEFAULT_LANGUAGE,
    DEFAULT_SCRIPT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Substitution,
    Position,
}

/// Where a lookup is stored.
type Target = (Side, usize);

/// The state shared by all feature code of a font.
pub struct Compiler<'a> {
    glyphs: &'a BTreeMap<&'a str, u16>,
    pub substitutions: Layout,
    pub positions: Layout,
    /// Names of stylistic sets, to be added to the `name` table.
    pub set_names: BTreeMap<[u8; 4], String>,
    classes: HashMap<String, Vec<u16>>,
    named: HashMap<String, Vec<Target>>,
    systems: Vec<([u8; 4], [u8; 4])>,
}

/// State of the feature or lookup block that is being read.
struct Block {
    /// `None` inside a lookup block outside of any feature.
    feature: Option<[u8; 4]>,
    systems: Vec<([u8; 4], [u8; 4])>,
    script: [u8; 4],
    flag: u16,
    marks: Option<Glyphs>,
    /// The lookup new rules are appended to.
    open: Option<Target>,
    /// All lookups of a named block.
    created: Vec<Target>,
    in_lookup: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Token {
    text: String,
    line: usize,
}

/// One position of a glyph pattern.
#[derive(Clone, Debug, Default)]
struct Slot {
    glyphs: Vec<u16>,
    marked: bool,
    lookups: Vec<String>,
    value: Option<Value>,
}

impl Slot {
    fn set(&self) -> Glyphs {
        self.glyphs.iter().copied().collect()
    }
}

impl<'a> Compiler<'a> {
    pub fn new(glyphs: &'a BTreeMap<&'a str, u16>) -> Self {
        Self {
            glyphs,
            substitutions: Layout::default(),
            positions: Layout::default(),
            set_names: BTreeMap::new(),
            classes: HashMap::new(),
            named: HashMap::new(),
            systems: Vec::new(),
        }
    }

    /// Compiles the code stored for a tag. Bare rules belong to that tag; code
    /// with its own `feature` blocks is used as it is.
    pub fn compile(&mut self, tag_text: &str, code: &str) -> Result<(), String> {
        let tokens = tokenize(code)?;
        let has_blocks = tokens
            .windows(3)
            .any(|w| w[0].text == "feature" && w[2].text == "{");
        let mut reader = Reader { tokens, at: 0 };
        let result = if has_blocks {
            self.file(&mut reader)
        } else {
            tag(tag_text).and_then(|tag| {
                let mut block = self.block(Some(tag));
                self.statements(&mut reader, &mut block, None)
            })
        };
        result.map_err(|message| {
            tr!(
                "Feature {}, line {}: {}",
                tag_text.trim(),
                reader.line(),
                message
            )
        })
    }

    fn side(&mut self, side: Side) -> &mut Layout {
        match side {
            Side::Substitution => &mut self.substitutions,
            Side::Position => &mut self.positions,
        }
    }

    fn block(&self, feature: Option<[u8; 4]>) -> Block {
        Block {
            feature,
            systems: if self.systems.is_empty() {
                vec![(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)]
            } else {
                self.systems.clone()
            },
            script: DEFAULT_SCRIPT,
            flag: 0,
            marks: None,
            open: None,
            created: Vec::new(),
            in_lookup: false,
        }
    }

    fn file(&mut self, reader: &mut Reader) -> Result<(), String> {
        while let Some(word) = reader.peek() {
            match word {
                "feature" => {
                    reader.next()?;
                    let name = reader.next()?;
                    let mut block = self.block(Some(tag(&name)?));
                    reader.expect("{")?;
                    self.statements(reader, &mut block, Some(&name))?;
                }
                "lookup" => {
                    let mut block = self.block(None);
                    self.statement(reader, &mut block)?;
                }
                "languagesystem" => self.language_system(reader)?,
                word if word.starts_with('@') => self.class_definition(reader)?,
                ";" => {
                    reader.next()?;
                }
                word => {
                    return Err(tr!(
                        "\"{}\" is not allowed outside of a feature block.",
                        word
                    ));
                }
            }
        }
        Ok(())
    }

    /// Reads until the end of the code or the closing `} name;`.
    fn statements(
        &mut self,
        reader: &mut Reader,
        block: &mut Block,
        closing: Option<&str>,
    ) -> Result<(), String> {
        loop {
            match (reader.peek(), closing) {
                (None, None) => return Ok(()),
                (None, Some(name)) => {
                    return Err(tr!("The block {} is missing its closing brace.", name));
                }
                (Some("}"), Some(name)) => {
                    reader.next()?;
                    // The name behind the brace is optional here.
                    if reader.peek() == Some(name) {
                        reader.next()?;
                    }
                    if reader.peek() == Some(";") {
                        reader.next()?;
                    }
                    return Ok(());
                }
                _ => self.statement(reader, block)?,
            }
        }
    }

    fn statement(&mut self, reader: &mut Reader, block: &mut Block) -> Result<(), String> {
        let word = reader.peek().unwrap_or_default().to_string();
        match word.as_str() {
            ";" => {
                reader.next()?;
            }
            "languagesystem" => self.language_system(reader)?,
            word if word.starts_with('@') => self.class_definition(reader)?,
            "lookup" => self.lookup(reader, block)?,
            "lookupflag" => self.lookup_flag(reader, block)?,
            "script" => {
                reader.next()?;
                let name = reader.next()?;
                reader.expect(";")?;
                block.script = tag(&name)?;
                self.switch_language(block, DEFAULT_LANGUAGE, true);
            }
            "language" => {
                reader.next()?;
                let name = reader.next()?;
                let language = if name == "dflt" {
                    DEFAULT_LANGUAGE
                } else {
                    tag(&name)?
                };
                let mut inherit = true;
                while reader.peek() != Some(";") {
                    match reader.next()?.as_str() {
                        "exclude_dflt" => inherit = false,
                        "include_dflt" => inherit = true,
                        word => return Err(tr!("\"{}\" is not expected here.", word)),
                    }
                }
                reader.expect(";")?;
                self.switch_language(block, language, inherit);
            }
            "subtable" => {
                reader.next()?;
                reader.expect(";")?;
                if let Some(Rules::Pair { classes, .. }) = self.open_rules(block) {
                    classes.push(ClassPairs::default());
                }
            }
            "featureNames" => self.feature_names(reader, block)?,
            "sub" | "substitute" => {
                reader.next()?;
                self.substitution(reader, block)?;
            }
            "pos" | "position" => {
                reader.next()?;
                self.positioning(reader, block, false)?;
            }
            "enum" | "enumerate" => {
                reader.next()?;
                if !matches!(reader.next()?.as_str(), "pos" | "position") {
                    return Err(t("\"enum\" must be followed by \"pos\".").to_string());
                }
                self.positioning(reader, block, true)?;
            }
            "ignore" => {
                reader.next()?;
                let side = match reader.next()?.as_str() {
                    "sub" | "substitute" => Side::Substitution,
                    "pos" | "position" => Side::Position,
                    word => return Err(tr!("\"{}\" is not expected here.", word)),
                };
                self.ignore(reader, block, side)?;
            }
            "" => return Err(t("The code ends in the middle of a statement.").to_string()),
            word => return Err(tr!("The statement \"{}\" is not supported.", word)),
        }
        Ok(())
    }

    fn language_system(&mut self, reader: &mut Reader) -> Result<(), String> {
        reader.next()?;
        let script = tag(&reader.next()?)?;
        let language = match reader.next()?.as_str() {
            "dflt" => DEFAULT_LANGUAGE,
            name => tag(name)?,
        };
        reader.expect(";")?;
        if !self.systems.contains(&(script, language)) {
            self.systems.push((script, language));
        }
        Ok(())
    }

    fn switch_language(&mut self, block: &mut Block, language: [u8; 4], inherit: bool) {
        block.open = None;
        block.systems = vec![(block.script, language)];
        let Some(feature) = block.feature else {
            return;
        };
        for side in [Side::Substitution, Side::Position] {
            let systems = &mut self.side(side).systems;
            let of = |key: ([u8; 4], [u8; 4])| -> Option<Vec<usize>> {
                systems
                    .get(&key)
                    .and_then(|features| features.get(&feature))
                    .cloned()
            };
            let default = of((block.script, DEFAULT_LANGUAGE))
                .or_else(|| of((DEFAULT_SCRIPT, DEFAULT_LANGUAGE)));
            if inherit {
                if let Some(lookups) = default {
                    systems
                        .entry((block.script, language))
                        .or_default()
                        .entry(feature)
                        .or_insert(lookups);
                }
            } else {
                systems
                    .entry((block.script, language))
                    .or_default()
                    .insert(feature, Vec::new());
            }
        }
    }

    fn class_definition(&mut self, reader: &mut Reader) -> Result<(), String> {
        let name = reader.next()?;
        reader.expect("=")?;
        let glyphs = self.glyph_class(reader)?;
        reader.expect(";")?;
        self.classes.insert(name, glyphs);
        Ok(())
    }

    fn lookup(&mut self, reader: &mut Reader, block: &mut Block) -> Result<(), String> {
        reader.next()?;
        let name = reader.next()?;
        if reader.peek() == Some("{") {
            reader.next()?;
            if block.in_lookup {
                return Err(t("A lookup cannot contain another lookup.").to_string());
            }
            if self.named.contains_key(&name) {
                return Err(tr!("The lookup {} is defined twice.", name));
            }
            block.open = None;
            let outer = std::mem::take(&mut block.created);
            let flags = (block.flag, block.marks.clone());
            block.in_lookup = true;
            self.statements(reader, block, Some(&name))?;
            block.in_lookup = false;
            block.open = None;
            (block.flag, block.marks) = flags;
            self.named
                .insert(name, std::mem::replace(&mut block.created, outer));
            return Ok(());
        }
        reader.expect(";")?;
        let targets = self
            .named
            .get(&name)
            .cloned()
            .ok_or_else(|| tr!("The lookup {} does not exist.", name))?;
        block.open = None;
        for target in targets {
            self.register(block, target);
        }
        Ok(())
    }

    fn lookup_flag(&mut self, reader: &mut Reader, block: &mut Block) -> Result<(), String> {
        reader.next()?;
        block.flag = 0;
        block.marks = None;
        block.open = None;
        while reader.peek() != Some(";") {
            match reader.next()?.as_str() {
                "RightToLeft" => block.flag |= 1,
                "IgnoreBaseGlyphs" => block.flag |= 2,
                "IgnoreLigatures" => block.flag |= 4,
                "IgnoreMarks" => block.flag |= 8,
                // Both restrict the lookup to a group of marks.
                "MarkAttachmentType" | "UseMarkFilteringSet" => {
                    block.marks = Some(self.glyph_class(reader)?.into_iter().collect());
                }
                word => match word.parse::<u16>() {
                    Ok(flag) if flag < 16 => block.flag = flag,
                    _ => return Err(tr!("\"{}\" is not a lookup flag.", word)),
                },
            }
        }
        reader.expect(";")
    }

    fn feature_names(&mut self, reader: &mut Reader, block: &Block) -> Result<(), String> {
        reader.next()?;
        reader.expect("{")?;
        while reader.peek() != Some("}") {
            if reader.next()? != "name" {
                return Err(t("Only \"name\" entries are allowed in featureNames.").to_string());
            }
            while reader.peek().is_some_and(|word| !word.starts_with('"')) {
                let word = reader.next()?;
                if word == ";" {
                    return Err(t("A feature name must be in quotation marks.").to_string());
                }
            }
            let text = reader.next()?;
            reader.expect(";")?;
            if let Some(feature) = block.feature {
                self.set_names
                    .entry(feature)
                    .or_insert_with(|| text.trim_matches('"').to_string());
            }
        }
        reader.expect("}")?;
        reader.expect(";")
    }

    // --- Rules -----------------------------------------------------------

    fn open_rules(&mut self, block: &Block) -> Option<&mut Rules> {
        let (side, index) = block.open?;
        self.side(side)
            .lookups
            .get_mut(index)
            .map(|lookup| &mut lookup.rules)
    }

    /// The rules of the current lookup when they are of the same kind as
    /// `empty`, otherwise those of a new lookup.
    fn rules(&mut self, block: &mut Block, side: Side, empty: Rules) -> Result<&mut Rules, String> {
        let same = block.open.is_some_and(|(open, index)| {
            open == side
                && std::mem::discriminant(&self.side(side).lookups[index].rules)
                    == std::mem::discriminant(&empty)
        });
        if !same {
            if block.in_lookup && !block.created.is_empty() && block.open.is_some() {
                return Err(t("A lookup can only contain rules of one kind.").to_string());
            }
            let target = self.push(side, block.flag, block.marks.clone(), empty);
            block.open = Some(target);
            block.created.push(target);
            self.register(block, target);
        }
        self.open_rules(block)
            .ok_or_else(|| t("A lookup can only contain rules of one kind.").to_string())
    }

    fn push(&mut self, side: Side, flag: u16, marks: Option<Glyphs>, rules: Rules) -> Target {
        let lookups = &mut self.side(side).lookups;
        lookups.push(Lookup { flag, marks, rules });
        (side, lookups.len() - 1)
    }

    /// Adds a lookup to the current feature.
    fn register(&mut self, block: &Block, (side, index): Target) {
        let Some(feature) = block.feature else {
            return;
        };
        for system in &block.systems {
            let lookups = self
                .side(side)
                .systems
                .entry(*system)
                .or_default()
                .entry(feature)
                .or_default();
            if !lookups.contains(&index) {
                lookups.push(index);
            }
        }
    }

    fn substitution(&mut self, reader: &mut Reader, block: &mut Block) -> Result<(), String> {
        let pattern = self.pattern(reader, &["by", "from", ";"])?;
        if pattern.is_empty() {
            return Err(t("A rule needs glyph names before and after \"by\".").to_string());
        }
        let word = reader.next()?;
        let mut target: Vec<Vec<u16>> = Vec::new();
        if word != ";" {
            while reader.peek() != Some(";") {
                if reader.peek() == Some("NULL") {
                    reader.next()?;
                    continue;
                }
                if reader.peek().is_none() {
                    return Err(t("A rule must end with a semicolon.").to_string());
                }
                target.push(self.glyphs_or_class(reader)?);
            }
            reader.expect(";")?;
        }
        let marked = pattern.iter().any(|slot| slot.marked);
        if word == ";" && !marked {
            return Err(t("A rule needs glyph names before and after \"by\".").to_string());
        }
        if !marked {
            let input: Vec<Vec<u16>> = pattern.into_iter().map(|slot| slot.glyphs).collect();
            let rules = simple_rules(&input, &target, word == "from")?;
            let current = self.rules(block, Side::Substitution, empty_like(&rules))?;
            return merge(current, rules).map_err(|glyph| self.twice(glyph));
        }
        let (before, input, after) = split_context(pattern)?;
        // The contextual lookup comes first, its helpers are only reached
        // through it.
        self.rules(block, Side::Substitution, Rules::Context(Vec::new()))?;
        let mut actions = self.actions(&input, Side::Substitution)?;
        if word != ";" {
            if !actions.is_empty() {
                return Err(t("Use either \"by\" or lookups, not both.").to_string());
            }
            let glyphs: Vec<Vec<u16>> = input.iter().map(|slot| slot.glyphs.clone()).collect();
            let rules = simple_rules(&glyphs, &target, word == "from")?;
            let (_, helper) = self.helper(block, Side::Substitution, rules);
            actions.push((0, helper));
        }
        self.push_context(block, Side::Substitution, before, input, after, actions)
    }

    fn positioning(
        &mut self,
        reader: &mut Reader,
        block: &mut Block,
        enumerate: bool,
    ) -> Result<(), String> {
        if matches!(
            reader.peek(),
            Some("cursive" | "base" | "mark" | "ligature")
        ) {
            return Err(t("Anchors are positioned automatically. Remove this rule.").to_string());
        }
        let pattern = self.pattern(reader, &[";"])?;
        reader.expect(";")?;
        if pattern.iter().any(|slot| slot.marked) {
            let (before, input, after) = split_context(pattern)?;
            self.rules(block, Side::Position, Rules::Context(Vec::new()))?;
            let mut actions = self.actions(&input, Side::Position)?;
            for (index, slot) in input.iter().enumerate() {
                if let Some(value) = slot.value {
                    let map = slot.glyphs.iter().map(|glyph| (*glyph, value)).collect();
                    let (_, helper) = self.helper(block, Side::Position, Rules::Position(map));
                    actions.push((index, helper));
                }
            }
            actions.sort();
            return self.push_context(block, Side::Position, before, input, after, actions);
        }
        match pattern.as_slice() {
            [slot] => {
                let value = slot
                    .value
                    .ok_or_else(|| t("The rule has no value.").to_string())?;
                let map = slot.glyphs.iter().map(|glyph| (*glyph, value)).collect();
                let current =
                    self.rules(block, Side::Position, Rules::Position(BTreeMap::new()))?;
                merge(current, Rules::Position(map)).map_err(|glyph| self.twice(glyph))
            }
            [left, right] => {
                // `A B -20` changes the first glyph, even though the number
                // stands at the end.
                let (first, second) = match (left.value, right.value) {
                    (None, Some(value)) => (value, Value::default()),
                    (Some(first), second) => (first, second.unwrap_or_default()),
                    (None, None) => return Err(t("The rule has no value.").to_string()),
                };
                let plain = left.glyphs.len() == 1 && right.glyphs.len() == 1;
                let (left, right) = (left.set(), right.set());
                let empty = Rules::Pair {
                    glyphs: BTreeMap::new(),
                    classes: Vec::new(),
                };
                if let Rules::Pair { glyphs, classes } = self.rules(block, Side::Position, empty)? {
                    if enumerate || plain {
                        for a in &left {
                            for b in &right {
                                // The first rule for a pair wins.
                                glyphs.entry((*a, *b)).or_insert((first, second));
                            }
                        }
                    } else {
                        add_class_pair(classes, left, right, first, second);
                    }
                }
                Ok(())
            }
            _ => Err(t("A rule positions one glyph or a pair.").to_string()),
        }
    }

    fn ignore(&mut self, reader: &mut Reader, block: &mut Block, side: Side) -> Result<(), String> {
        loop {
            let pattern = self.pattern(reader, &[",", ";"])?;
            let (before, input, after) = split_context(pattern)?;
            self.rules(block, side, Rules::Context(Vec::new()))?;
            self.push_context(block, side, before, input, after, Vec::new())?;
            if reader.next()? == ";" {
                return Ok(());
            }
        }
    }

    fn push_context(
        &mut self,
        block: &mut Block,
        side: Side,
        before: Vec<Slot>,
        input: Vec<Slot>,
        after: Vec<Slot>,
        actions: Vec<(usize, usize)>,
    ) -> Result<(), String> {
        let sets = |slots: &[Slot]| slots.iter().map(Slot::set).collect();
        let rule = Context {
            before: sets(&before),
            input: sets(&input),
            after: sets(&after),
            actions,
        };
        if let Rules::Context(rules) = self.rules(block, side, Rules::Context(Vec::new()))? {
            rules.push(rule);
        }
        Ok(())
    }

    /// Lookups that are named inside the pattern: `a' lookup X`.
    fn actions(&self, input: &[Slot], side: Side) -> Result<Vec<(usize, usize)>, String> {
        let mut actions = Vec::new();
        for (index, slot) in input.iter().enumerate() {
            for name in &slot.lookups {
                let targets = self
                    .named
                    .get(name)
                    .ok_or_else(|| tr!("The lookup {} does not exist.", name))?;
                for (target, lookup) in targets {
                    if *target != side {
                        return Err(tr!("The lookup {} is of the wrong kind.", name));
                    }
                    actions.push((index, *lookup));
                }
            }
        }
        Ok(actions)
    }

    /// Stores the rules a contextual rule refers to. Rules that do not
    /// contradict each other share a lookup.
    fn helper(&mut self, block: &Block, side: Side, rules: Rules) -> Target {
        let context = block.open.map_or(0, |(_, index)| index);
        let reachable: Vec<usize> = match self.side(side).lookups.get(context) {
            Some(Lookup {
                rules: Rules::Context(existing),
                ..
            }) => existing
                .iter()
                .flat_map(|rule| rule.actions.iter().map(|(_, lookup)| *lookup))
                .filter(|lookup| *lookup > context)
                .collect(),
            _ => Vec::new(),
        };
        let named: Vec<Target> = self.named.values().flatten().copied().collect();
        for index in reachable {
            if named.contains(&(side, index)) {
                continue;
            }
            let lookup = &mut self.side(side).lookups[index];
            let mut merged = lookup.rules.clone();
            if std::mem::discriminant(&merged) == std::mem::discriminant(&rules)
                && merge(&mut merged, rules.clone()).is_ok()
            {
                lookup.rules = merged;
                return (side, index);
            }
        }
        self.push(side, block.flag, block.marks.clone(), rules)
    }

    fn twice(&self, glyph: u16) -> String {
        let name = self
            .glyphs
            .iter()
            .find(|(_, id)| **id == glyph)
            .map_or("?", |(name, _)| name);
        tr!("{} is replaced twice in the same lookup.", name)
    }

    // --- Glyphs ----------------------------------------------------------

    /// Reads glyphs and classes with their marks, values and lookups.
    fn pattern(&self, reader: &mut Reader, end: &[&str]) -> Result<Vec<Slot>, String> {
        let mut slots: Vec<Slot> = Vec::new();
        loop {
            let Some(word) = reader.peek() else {
                return Err(t("A rule must end with a semicolon.").to_string());
            };
            if end.contains(&word) {
                return Ok(slots);
            }
            match word {
                "'" => {
                    reader.next()?;
                    let slot = slots
                        .last_mut()
                        .ok_or_else(|| tr!("\"{}\" is not expected here.", "'"))?;
                    slot.marked = true;
                }
                "lookup" => {
                    reader.next()?;
                    let name = reader.next()?;
                    let slot = slots
                        .last_mut()
                        .filter(|slot| slot.marked)
                        .ok_or_else(|| tr!("\"{}\" is not expected here.", "lookup"))?;
                    slot.lookups.push(name);
                }
                word if word == "<" || word.parse::<f64>().is_ok() => {
                    let value = read_value(reader)?;
                    let slot = slots
                        .last_mut()
                        .ok_or_else(|| t("A value must follow a glyph.").to_string())?;
                    slot.value = Some(value);
                }
                // `sub f i;` without a target and a following rule.
                "sub" | "pos" | "feature" | "}" | "{" => {
                    return Err(t("A rule must end with a semicolon.").to_string());
                }
                _ => slots.push(Slot {
                    glyphs: self.glyphs_or_class(reader)?,
                    ..Slot::default()
                }),
            }
        }
    }

    fn glyphs_or_class(&self, reader: &mut Reader) -> Result<Vec<u16>, String> {
        match reader.peek() {
            Some(word) if word == "[" || word.starts_with('@') => self.glyph_class(reader),
            Some("}" | "{" | "sub" | "by") => {
                Err(t("A rule must end with a semicolon.").to_string())
            }
            _ => {
                let name = reader.next()?;
                Ok(vec![self.glyph(&name)?])
            }
        }
    }

    fn glyph_class(&self, reader: &mut Reader) -> Result<Vec<u16>, String> {
        let word = reader.next()?;
        if word.starts_with('@') {
            return self
                .classes
                .get(&word)
                .cloned()
                .ok_or_else(|| tr!("The class {} does not exist.", word));
        }
        if word != "[" {
            return Ok(vec![self.glyph(&word)?]);
        }
        let mut glyphs: Vec<u16> = Vec::new();
        loop {
            let word = reader.next()?;
            if word == "]" {
                break;
            }
            if word.starts_with('@') {
                glyphs.extend(
                    self.classes
                        .get(&word)
                        .ok_or_else(|| tr!("The class {} does not exist.", word))?,
                );
            } else if reader.peek() == Some("-") {
                reader.next()?;
                let end = reader.next()?;
                glyphs.extend(self.range(&word, &end)?);
            } else if let Some(glyph) = self.find(&word) {
                glyphs.push(glyph);
            } else if let Some((start, end)) = word.split_once('-') {
                glyphs.extend(self.range(start, end)?);
            } else {
                glyphs.push(self.glyph(&word)?);
            }
        }
        Ok(glyphs)
    }

    /// `A-Z`, `a.sc - z.sc` or `one.ss01 - one.ss09`: names that differ in one
    /// letter or number.
    fn range(&self, start: &str, end: &str) -> Result<Vec<u16>, String> {
        let invalid = || tr!("{}-{} is not a valid range.", start, end);
        if start.len() != end.len() || !start.is_ascii() || !end.is_ascii() {
            return Err(invalid());
        }
        let from = start
            .bytes()
            .zip(end.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let to = start.len()
            - start
                .bytes()
                .rev()
                .zip(end.bytes().rev())
                .position(|(a, b)| a != b)
                .unwrap_or(0);
        if to <= from {
            return Ok(vec![self.glyph(start)?]);
        }
        let (head, tail) = (&start[..from], &start[to..]);
        let (a, b) = (&start[from..to], &end[from..to]);
        let names: Vec<String> =
            if let (Ok(a_number), Ok(b_number)) = (a.parse::<u32>(), b.parse::<u32>()) {
                (a_number..=b_number)
                    .map(|number| format!("{head}{number:0width$}{tail}", width = a.len()))
                    .collect()
            } else if a.len() == 1 && a.as_bytes()[0] <= b.as_bytes()[0] {
                (a.as_bytes()[0]..=b.as_bytes()[0])
                    .map(|letter| format!("{head}{}{tail}", letter as char))
                    .collect()
            } else {
                return Err(invalid());
            };
        if names.is_empty() {
            return Err(invalid());
        }
        names.iter().map(|name| self.glyph(name)).collect()
    }

    fn find(&self, name: &str) -> Option<u16> {
        self.glyphs.get(name.trim_start_matches('\\')).copied()
    }

    fn glyph(&self, name: &str) -> Result<u16, String> {
        self.find(name)
            .ok_or_else(|| tr!("There is no exported rune \"{}\".", name))
    }
}

/// Adds a pair of classes to the last subtable whose classes it fits.
pub fn add_class_pair(
    subtables: &mut Vec<ClassPairs>,
    left: Glyphs,
    right: Glyphs,
    first: Value,
    second: Value,
) {
    // Inside a subtable a glyph belongs to exactly one class per side.
    let fits = |table: &ClassPairs| {
        table.pairs.iter().all(|(a, b, ..)| {
            (*a == left || a.is_disjoint(&left)) && (*b == right || b.is_disjoint(&right))
        })
    };
    match subtables.last_mut() {
        Some(table) if fits(table) => table.pairs.push((left, right, first, second)),
        _ => subtables.push(ClassPairs {
            pairs: vec![(left, right, first, second)],
            ..ClassPairs::default()
        }),
    }
}

/// Rules of a substitution without context.
fn simple_rules(input: &[Vec<u16>], target: &[Vec<u16>], from: bool) -> Result<Rules, String> {
    if input.iter().any(Vec::is_empty) {
        return Err(t("The rule contains an empty class.").to_string());
    }
    if from {
        return match (input, target) {
            ([glyphs], [choices]) => Ok(Rules::Alternate(
                glyphs
                    .iter()
                    .map(|glyph| (*glyph, choices.clone()))
                    .collect(),
            )),
            _ => Err(t("\"from\" needs one glyph and one class.").to_string()),
        };
    }
    match (input, target) {
        ([glyphs], [replacement]) => {
            if replacement.len() != 1 && replacement.len() != glyphs.len() {
                return Err(tr!(
                    "The classes have different sizes ({} and {}).",
                    glyphs.len(),
                    replacement.len()
                ));
            }
            let pairs = glyphs.iter().enumerate().map(|(index, glyph)| {
                (
                    *glyph,
                    replacement.get(index).copied().unwrap_or(replacement[0]),
                )
            });
            Ok(Rules::Single(unique(pairs)?))
        }
        ([glyphs], sequence) => {
            let mut map = BTreeMap::new();
            for (index, glyph) in glyphs.iter().enumerate() {
                let sequence = sequence
                    .iter()
                    .map(|choices| {
                        if choices.len() == 1 {
                            Some(choices[0])
                        } else if choices.len() == glyphs.len() {
                            Some(choices[index])
                        } else {
                            None
                        }
                    })
                    .collect::<Option<Vec<u16>>>()
                    .ok_or_else(|| {
                        t("The classes of the rule have different sizes.").to_string()
                    })?;
                map.insert(*glyph, sequence);
            }
            Ok(Rules::Multiple(map))
        }
        (parts, [ligature]) if ligature.len() == 1 => {
            let mut sequences: Vec<Vec<u16>> = vec![Vec::new()];
            for part in parts {
                sequences = sequences
                    .iter()
                    .flat_map(|start| {
                        part.iter().map(move |glyph| {
                            let mut sequence = start.clone();
                            sequence.push(*glyph);
                            sequence
                        })
                    })
                    .collect();
                if sequences.len() > 65_535 {
                    return Err(t("The classes produce too many ligatures.").to_string());
                }
            }
            Ok(Rules::Ligature(
                sequences
                    .into_iter()
                    .map(|glyphs| (glyphs, ligature[0]))
                    .collect(),
            ))
        }
        _ => Err(t("Several glyphs can only be replaced by one glyph.").to_string()),
    }
}

fn unique(pairs: impl Iterator<Item = (u16, u16)>) -> Result<BTreeMap<u16, u16>, String> {
    let mut map = BTreeMap::new();
    for (from, to) in pairs {
        if map.insert(from, to).is_some_and(|known| known != to) {
            return Err(t("A class of the rule contains a glyph twice.").to_string());
        }
    }
    Ok(map)
}

fn empty_like(rules: &Rules) -> Rules {
    match rules {
        Rules::Single(_) => Rules::Single(BTreeMap::new()),
        Rules::Multiple(_) => Rules::Multiple(BTreeMap::new()),
        Rules::Alternate(_) => Rules::Alternate(BTreeMap::new()),
        Rules::Ligature(_) => Rules::Ligature(BTreeMap::new()),
        _ => Rules::Context(Vec::new()),
    }
}

/// Adds rules to others of the same kind. Returns the glyph that would get two
/// different results.
fn merge(target: &mut Rules, rules: Rules) -> Result<(), u16> {
    fn add<K: Ord + Clone, V: PartialEq>(
        target: &mut BTreeMap<K, V>,
        source: BTreeMap<K, V>,
        glyph: impl Fn(&K) -> u16,
    ) -> Result<(), u16> {
        for (key, value) in source {
            match target.get(&key) {
                Some(known) if *known != value => return Err(glyph(&key)),
                _ => {
                    target.insert(key, value);
                }
            }
        }
        Ok(())
    }
    match (target, rules) {
        (Rules::Single(a), Rules::Single(b)) => add(a, b, |glyph| *glyph),
        (Rules::Multiple(a), Rules::Multiple(b)) => add(a, b, |glyph| *glyph),
        (Rules::Alternate(a), Rules::Alternate(b)) => add(a, b, |glyph| *glyph),
        (Rules::Ligature(a), Rules::Ligature(b)) => add(a, b, |glyphs| glyphs[0]),
        (Rules::Position(a), Rules::Position(b)) => add(a, b, |glyph| *glyph),
        _ => Ok(()),
    }
}

/// Text before, the marked glyphs, and text after. Patterns without a mark, as
/// in `ignore sub a b;`, apply to the first glyph.
#[allow(clippy::type_complexity)]
fn split_context(mut pattern: Vec<Slot>) -> Result<(Vec<Slot>, Vec<Slot>, Vec<Slot>), String> {
    if pattern.is_empty() || pattern.iter().any(|slot| slot.glyphs.is_empty()) {
        return Err(t("The rule contains an empty class.").to_string());
    }
    if pattern.iter().all(|slot| !slot.marked) {
        pattern[0].marked = true;
    }
    let first = pattern.iter().position(|slot| slot.marked).unwrap_or(0);
    let last = pattern.iter().rposition(|slot| slot.marked).unwrap_or(0);
    if pattern[first..=last].iter().any(|slot| !slot.marked) {
        return Err(t("The marked glyphs of a rule must stand next to each other.").to_string());
    }
    let after = pattern.split_off(last + 1);
    let input = pattern.split_off(first);
    Ok((pattern, input, after))
}

/// `-20` or `<x y advance advance_y>`.
fn read_value(reader: &mut Reader) -> Result<Value, String> {
    let number = |word: &str| -> Result<i16, String> {
        word.parse::<f64>()
            .map(super::write::to_i16)
            .map_err(|_| tr!("\"{}\" is not a number.", word))
    };
    let word = reader.next()?;
    if word != "<" {
        return Ok(Value::advance(number(&word)?));
    }
    let mut numbers = Vec::new();
    loop {
        let word = reader.next()?;
        if word == ">" {
            break;
        }
        numbers.push(number(&word)?);
    }
    match numbers.as_slice() {
        [advance] => Ok(Value::advance(*advance)),
        [x, y, advance, advance_y] => Ok(Value {
            x: *x,
            y: *y,
            advance: *advance,
            advance_y: *advance_y,
        }),
        _ => Err(t("A value record has one or four numbers.").to_string()),
    }
}

// ---------------------------------------------------------------------------
// Tokens
// ---------------------------------------------------------------------------

struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(|token| token.text.as_str())
    }

    fn next(&mut self) -> Result<String, String> {
        let token = self
            .tokens
            .get(self.at)
            .ok_or_else(|| t("The code ends in the middle of a statement.").to_string())?;
        self.at += 1;
        Ok(token.text.clone())
    }

    fn expect(&mut self, wanted: &str) -> Result<(), String> {
        match self.peek() {
            Some(word) if word == wanted => {
                self.at += 1;
                Ok(())
            }
            _ if wanted == ";" => Err(t("A rule must end with a semicolon.").to_string()),
            Some(word) => Err(tr!("Expected \"{}\" instead of \"{}\".", wanted, word)),
            None => Err(t("The code ends in the middle of a statement.").to_string()),
        }
    }

    /// Line of the last token that was read.
    fn line(&self) -> usize {
        self.tokens
            .get(self.at.saturating_sub(1))
            .or(self.tokens.last())
            .map_or(1, |token| token.line)
    }
}

fn tokenize(code: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    for (index, line) in code.lines().enumerate() {
        let line_number = index + 1;
        let mut push = |text: String| {
            if !text.is_empty() {
                tokens.push(Token {
                    text,
                    line: line_number,
                });
            }
        };
        let mut word = String::new();
        let mut chars = line.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '#' => break,
                '"' => {
                    push(std::mem::take(&mut word));
                    let text: String = chars.by_ref().take_while(|ch| *ch != '"').collect();
                    push(format!("\"{text}\""));
                }
                '{' | '}' | ';' | '[' | ']' | '<' | '>' | '=' | ',' | '\'' => {
                    push(std::mem::take(&mut word));
                    push(ch.to_string());
                }
                ch if ch.is_whitespace() => push(std::mem::take(&mut word)),
                ch => word.push(ch),
            }
        }
        push(word);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 14] = [
        ".notdef", "a", "b", "c", "f", "i", "f_i", "f_f_i", "a.sc", "b.sc", "c.sc", "a.ss01",
        "one.ss01", "acute",
    ];

    fn compile(code: &str) -> Result<(Layout, Layout), String> {
        let glyphs: BTreeMap<&str, u16> = NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| (*name, index as u16))
            .collect();
        let mut compiler = Compiler::new(&glyphs);
        compiler.compile("test", code)?;
        Ok((compiler.substitutions, compiler.positions))
    }

    fn lookups(code: &str) -> Vec<Rules> {
        let (substitutions, positions) = compile(code).unwrap();
        substitutions
            .lookups
            .into_iter()
            .chain(positions.lookups)
            .map(|lookup| lookup.rules)
            .collect()
    }

    #[test]
    fn classes_and_ranges_expand_in_order() {
        let rules = lookups("@low = [a-c]; sub @low by [a.sc - c.sc];");
        assert_eq!(rules, [Rules::Single([(1, 8), (2, 9), (3, 10)].into())]);
    }

    #[test]
    fn rules_of_one_kind_share_a_lookup() {
        let rules = lookups("sub f f i by f_f_i; sub f i by f_i; sub a by a.sc; sub b by b.sc;");
        assert_eq!(rules.len(), 2);
        let (layout, _) = compile("sub a by b; sub b by c c; sub a from [a.sc a.ss01];").unwrap();
        assert_eq!(
            layout.systems[&(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)][b"test"],
            [0, 1, 2]
        );
    }

    #[test]
    fn contextual_rules_use_helpers_that_no_feature_lists() {
        let (layout, _) =
            compile("ignore sub b a'; sub a' c by a.sc; sub b' i by b.sc; sub a' i by a.ss01;")
                .unwrap();
        assert_eq!(layout.lookups.len(), 3);
        assert_eq!(
            layout.systems[&(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)][b"test"],
            [0]
        );
        let Rules::Context(rules) = &layout.lookups[0].rules else {
            panic!("contextual lookup expected");
        };
        assert_eq!(rules.len(), 4);
        assert!(rules[0].actions.is_empty(), "ignored");
        assert_eq!(rules[1].actions, [(0, 1)]);
        assert_eq!(
            rules[2].actions,
            [(0, 1)],
            "compatible replacements share a lookup"
        );
        assert_eq!(
            rules[3].actions,
            [(0, 2)],
            "a second result for the same glyph does not"
        );
    }

    #[test]
    fn named_lookups_can_be_reused() {
        let (layout, _) = compile(
            "lookup UP { sub a by a.sc; } UP;\n\
             feature smcp { lookup UP; } smcp;\n\
             feature ss01 { featureNames { name \"Kleine Buchstaben\"; }; lookup UP; } ss01;",
        )
        .unwrap();
        assert_eq!(layout.lookups.len(), 1);
        let features = &layout.systems[&(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)];
        assert_eq!(features[b"smcp"], features[b"ss01"]);
    }

    #[test]
    fn languages_inherit_unless_they_exclude_the_default() {
        let (layout, _) = compile(
            "sub a by b; script latn; language DEU; sub b by c; language NLD exclude_dflt; sub c by a;",
        )
        .unwrap();
        assert_eq!(
            layout.systems[&(DEFAULT_SCRIPT, DEFAULT_LANGUAGE)][b"test"],
            [0]
        );
        assert_eq!(layout.systems[&(*b"latn", *b"DEU ")][b"test"], [0, 1]);
        assert_eq!(layout.systems[&(*b"latn", *b"NLD ")][b"test"], [2]);
    }

    #[test]
    fn pairs_keep_glyph_exceptions_in_front_of_classes() {
        let rules =
            lookups("pos a b -10; pos [a b] [c i] -20; pos [a b] f 30; enum pos [f i] c 5;");
        let [Rules::Pair { glyphs, classes }] = rules.as_slice() else {
            panic!("one lookup expected: {rules:?}");
        };
        assert_eq!(glyphs.len(), 3);
        assert_eq!(classes.len(), 1);
        assert_eq!(classes[0].pairs.len(), 2);
        let rules = lookups("pos a <1 2 3 4>; pos b 5;");
        assert_eq!(rules.len(), 1);
    }

    #[test]
    fn mistakes_are_reported_with_their_line() {
        for code in [
            "sub a by missing;",
            "sub a by a.sc",
            "sub a by a.sc; sub a by b;",
            "sub [a b c] by [a.sc b.sc];",
            "sub a b by a.sc b.sc;",
            "sub @unknown by a;",
            "lookup NONE;",
            "feature liga { sub f i by f_i;",
            "sub a' b c' by a.sc;",
            "pos a b;",
            "wrong a b;",
            "lookup X { sub a by b; sub f i by f_i; } X;",
        ] {
            assert!(compile(code).is_err(), "{code}");
        }
        let error = compile("sub a by b;\n\nsub b by missing;").err().unwrap();
        assert!(error.contains('3') && error.contains("missing"), "{error}");
    }
}
