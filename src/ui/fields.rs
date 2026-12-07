//! Text fields that are bound to a property of the document.
//!
//! The typed text lives in [`RunesApp::text_edit`] while the field has the
//! focus and reaches the document once, when the field is left. That keeps one
//! undo step per edit and allows intermediate text that is not valid yet. The
//! app also commits a field that vanished together with its selection, so
//! clicking another rune never swallows the last edit.

use eframe::egui::{Id, Key, Response, Ui};

use crate::app::RunesApp;
use crate::document::{Document, StepName};
use crate::i18n::t;
use crate::tr;
use crate::ui::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextTarget {
    RuneName(u64),
    Unicode(u64),
    ProductionName(u64),
    Tags(u64),
    /// Alternative names, separated by commas.
    AltNames(u64),
    Note(u64),
    LeftGroup(u64),
    RightGroup(u64),
    WidthKey(u64),
    LsbKey(u64),
    RsbKey(u64),
    /// Rune, layer and anchor index.
    AnchorName(u64, u64, usize),
    LayerName(u64, u64),
    /// Where an intermediate or alternate layer applies.
    LayerCondition(u64, u64),
    /// The note of one layer.
    LayerNote(u64, u64),
}

#[derive(Clone, Debug)]
pub struct TextEditBuffer {
    pub target: TextTarget,
    pub text: String,
}

impl TextTarget {
    pub fn id(self) -> Id {
        Id::new(("bound-text", self))
    }

    /// The stored value, or `None` when the target no longer exists.
    pub fn read(self, doc: &Document) -> Option<String> {
        let rune = |id: u64| doc.rune(id);
        Some(match self {
            Self::RuneName(id) => rune(id)?.name.clone(),
            Self::Unicode(id) => rune(id)?
                .codepoints()
                .map(|code| format!("{code:04X}"))
                .collect::<Vec<_>>()
                .join(" "),
            Self::ProductionName(id) => rune(id)?.production_name.clone(),
            Self::Tags(id) => rune(id)?.tags.join(", "),
            Self::AltNames(id) => rune(id)?.alt_names.join(", "),
            Self::Note(id) => rune(id)?.note.clone(),
            Self::LeftGroup(id) => rune(id)?.left_group.clone(),
            Self::RightGroup(id) => rune(id)?.right_group.clone(),
            Self::WidthKey(id) => rune(id)?.width_key.clone(),
            Self::LsbKey(id) => rune(id)?.lsb_key.clone(),
            Self::RsbKey(id) => rune(id)?.rsb_key.clone(),
            Self::AnchorName(rune, layer, index) => {
                doc.layer(rune, layer)?.anchors.get(index)?.name.clone()
            }
            Self::LayerName(rune, layer) => doc.layer(rune, layer)?.name.clone(),
            Self::LayerCondition(rune, layer) => doc.layer(rune, layer)?.condition.clone(),
            Self::LayerNote(rune, layer) => doc.layer(rune, layer)?.note.clone(),
        })
    }

    /// Stores the text as one undo step. The error explains a rejected value.
    pub fn write(self, doc: &mut Document, text: &str) -> Result<(), String> {
        if self.read(doc).is_none_or(|stored| stored == text) {
            return Ok(());
        }
        match self {
            Self::RuneName(id) => {
                let wanted: String = text.split_whitespace().collect();
                if let Some(name) = doc.rename_rune(id, text) {
                    if name != wanted {
                        return Err(tr!("{} already exists, renamed to {}", wanted, name));
                    }
                }
            }
            Self::Unicode(id) => {
                let codes = parse_unicodes(text)
                    .ok_or_else(|| tr!("{} is not a Unicode value", text.trim()))?;
                doc.set_unicodes(id, &codes).map_err(|(code, owner)| {
                    tr!("U+{} already belongs to {}", format!("{code:04X}"), owner)
                })?;
            }
            Self::ProductionName(id) => {
                let name: String = text.split_whitespace().collect();
                doc.edit_rune_as(StepName::new("Production Name"), id, |rune| {
                    rune.production_name = name
                });
            }
            Self::Tags(id) => {
                let mut tags: Vec<String> = Vec::new();
                for tag in text.split(',').map(str::trim).filter(|tag| !tag.is_empty()) {
                    if !tags.iter().any(|known| known == tag) {
                        tags.push(tag.to_string());
                    }
                }
                doc.edit_rune_as(StepName::new("Tags"), id, |rune| rune.tags = tags);
            }
            Self::AltNames(id) => {
                let Some(own) = doc.rune(id).map(|rune| rune.name.clone()) else {
                    return Ok(());
                };
                let mut names: Vec<String> = Vec::new();
                let separators = |c: char| c == ',' || c.is_whitespace();
                for name in text.split(separators).filter(|name| !name.is_empty()) {
                    if name != own && !names.iter().any(|known| known == name) {
                        names.push(name.to_string());
                    }
                }
                doc.edit_rune_as(StepName::new("Other Names"), id, |rune| {
                    rune.alt_names = names
                });
            }
            Self::Note(id) => {
                doc.edit_rune_as(StepName::new("Note"), id, |rune| {
                    rune.note = text.trim_end().to_string()
                });
            }
            Self::LeftGroup(id) => {
                let group = text.trim().to_string();
                doc.edit_rune_as(StepName::new("Kerning Groups"), id, |rune| {
                    rune.left_group = group
                });
            }
            Self::RightGroup(id) => {
                let group = text.trim().to_string();
                doc.edit_rune_as(StepName::new("Kerning Groups"), id, |rune| {
                    rune.right_group = group
                });
            }
            Self::WidthKey(id) | Self::LsbKey(id) | Self::RsbKey(id) => {
                let Some(rune) = doc.rune(id) else {
                    return Ok(());
                };
                let mut keys = [
                    rune.width_key.clone(),
                    rune.lsb_key.clone(),
                    rune.rsb_key.clone(),
                ];
                let slot = match self {
                    Self::WidthKey(_) => 0,
                    Self::LsbKey(_) => 1,
                    _ => 2,
                };
                keys[slot] = text.to_string();
                doc.set_metric_keys(id, &keys[0], &keys[1], &keys[2]);
            }
            Self::AnchorName(rune, layer, index) => {
                doc.rename_anchor(rune, layer, index, text);
            }
            Self::LayerName(rune, layer) => {
                doc.rename_layer(rune, layer, text);
            }
            Self::LayerCondition(rune, layer) => {
                if !doc.set_layer_condition(rune, layer, text) {
                    return Err(tr!("{} is no place in the design space", text.trim()));
                }
            }
            Self::LayerNote(rune, layer) => {
                let note = text.trim_end().to_string();
                doc.edit_layer_as(StepName::new("Layer Note"), rune, layer, |layer| {
                    layer.note = note
                });
            }
        }
        Ok(())
    }
}

/// Code points separated by spaces or commas, as `0041`, `U+0041` or the
/// character itself when it cannot be read as hexadecimal.
pub fn parse_unicodes(text: &str) -> Option<Vec<u32>> {
    let mut codes = Vec::new();
    for token in text
        .split([' ', ',', ';', '\t'])
        .filter(|token| !token.is_empty())
    {
        let digits = token
            .strip_prefix("U+")
            .or_else(|| token.strip_prefix("u+"))
            .or_else(|| token.strip_prefix("0x"))
            .unwrap_or(token);
        let mut chars = token.chars();
        let code = match (u32::from_str_radix(digits, 16), chars.next(), chars.next()) {
            (Ok(code), _, _) => code,
            (Err(_), Some(single), None) => single as u32,
            _ => return None,
        };
        char::from_u32(code)?;
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    Some(codes)
}

/// Single-line field for one document property.
pub fn text(
    app: &mut RunesApp,
    ui: &mut Ui,
    target: TextTarget,
    hint: &str,
    width: f32,
) -> Response {
    field(app, ui, target, |ui, text, id| {
        widgets::text_input_with_id(ui, text, hint, width, id)
    })
}

/// Multi-line field for one document property.
pub fn multiline(
    app: &mut RunesApp,
    ui: &mut Ui,
    target: TextTarget,
    hint: &str,
    width: f32,
    rows: usize,
) -> Response {
    field(app, ui, target, |ui, text, id| {
        widgets::text_area_with_id(ui, text, hint, width, rows, id)
    })
}

fn field(
    app: &mut RunesApp,
    ui: &mut Ui,
    target: TextTarget,
    show: impl FnOnce(&mut Ui, &mut String, Id) -> Response,
) -> Response {
    let id = target.id();
    let stored = app
        .doc
        .as_ref()
        .and_then(|doc| target.read(doc))
        .unwrap_or_default();
    let mut text = match &app.text_edit {
        Some(buffer) if buffer.target == target => buffer.text.clone(),
        _ => stored,
    };
    let response = show(ui, &mut text, id);
    if response.changed() {
        // A second field can only be edited after the first one was left.
        if app
            .text_edit
            .as_ref()
            .is_some_and(|buffer| buffer.target != target)
        {
            app.commit_text_edit();
        }
        app.text_edit = Some(TextEditBuffer { target, text });
    }
    if response.lost_focus()
        && app
            .text_edit
            .as_ref()
            .is_some_and(|buffer| buffer.target == target)
    {
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            app.text_edit = None;
        } else {
            app.commit_text_edit();
        }
    }
    response
}

impl RunesApp {
    /// Writes the running text edit into the document.
    pub fn commit_text_edit(&mut self) {
        let Some(buffer) = self.text_edit.take() else {
            return;
        };
        let result = match self.doc.as_mut() {
            Some(doc) => buffer.target.write(doc, &buffer.text),
            None => Ok(()),
        };
        if let Err(message) = result {
            self.notify(message);
        }
    }

    /// Commits a field that lost the focus because it is no longer shown.
    pub fn commit_orphaned_text_edit(&mut self, ctx: &eframe::egui::Context) {
        let orphaned = self
            .text_edit
            .as_ref()
            .is_some_and(|buffer| !ctx.memory(|memory| memory.has_focus(buffer.target.id())));
        if orphaned && !ctx.input(|input| input.key_pressed(Key::Escape)) {
            self.commit_text_edit();
        }
    }
}

/// Label shown next to a value that a metric key controls.
pub fn key_hint() -> &'static str {
    t("Set by a metric key")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    #[test]
    fn unicode_text_accepts_the_usual_notations() {
        assert_eq!(parse_unicodes("0041"), Some(vec![0x41]));
        assert_eq!(parse_unicodes("U+0041, 00c5 0041"), Some(vec![0x41, 0xC5]));
        assert_eq!(parse_unicodes("ß"), Some(vec![0xDF]));
        assert_eq!(parse_unicodes(""), Some(vec![]));
        assert_eq!(parse_unicodes("hello"), None);
        assert_eq!(parse_unicodes("D800"), None);
        assert_eq!(parse_unicodes("FFFFFFFF"), None);
    }

    #[test]
    fn fields_write_one_step_and_reject_conflicts() {
        let mut doc = Document::new(build_demo_font());
        let a = doc.font.rune_by_name("A").unwrap().id;
        let h = doc.font.rune_by_name("H").unwrap().id;
        assert!(TextTarget::Unicode(a).write(&mut doc, "0048").is_err());
        assert!(!doc.can_undo(), "a rejected value leaves no undo step");
        assert!(TextTarget::Unicode(a).write(&mut doc, "0041 0391").is_ok());
        assert_eq!(doc.rune(a).unwrap().extra_unicodes, vec![0x391]);
        assert!(TextTarget::RuneName(a).write(&mut doc, "H").is_err());
        assert_ne!(doc.rune(a).unwrap().name, "H", "names stay unique");
        assert_eq!(doc.rune(h).unwrap().name, "H");
        assert!(TextTarget::Tags(a)
            .write(&mut doc, "latin, caps, latin")
            .is_ok());
        assert_eq!(doc.rune(a).unwrap().tags, ["latin", "caps"]);
        assert!(doc.undo() && doc.undo() && doc.undo());
        assert!(!doc.can_undo());
    }
}
