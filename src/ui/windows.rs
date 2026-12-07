//! Windows that stay open next to the drawing: the text preview, the check
//! of the whole font and the history.

use std::collections::BTreeSet;

use eframe::egui::{self, Align2, Context, Pos2, Rect, ScrollArea, Sense, Ui, Vec2};

use crate::app::{Action, Modal, Mode, RunesApp, Tool};
use crate::check::{check_font, Check, Finding};
use crate::i18n::{t, tn};
use crate::icons::{self, Icon};
use crate::model::Font;
use crate::proof::{set_text, spacing_text, Proof};
use crate::render::{draw_rune, ViewTransform};
use crate::theme::{self, ink, surface, Radius};
use crate::tr;
use crate::ui::dialogs::window_frame;
use crate::ui::widgets::{self, ButtonKind};

pub struct ProofState {
    pub open: bool,
    pub text: String,
    /// Height of the em square on the screen.
    pub size: f64,
    pub kerning: bool,
    /// Set ligature runes for the characters they are made of.
    pub ligatures: bool,
    /// How the text is set: as running text, as a waterfall of sizes or once
    /// per style of the family.
    pub layout: ProofLayout,
    /// Place in the design space; empty while the active master is shown.
    pub location: Vec<f64>,
    /// The font at `location`, and what it was made from.
    instance: Option<(Font, Vec<f64>, String, Result<Font, String>)>,
    /// Every style of the family for the comparison, and what they were
    /// made from.
    styles: Option<(Font, String, Vec<(String, Result<Font, String>)>)>,
}

impl Default for ProofState {
    fn default() -> Self {
        Self {
            open: false,
            text: t("The quick brown fox jumps over the lazy dog.").to_string(),
            size: 72.0,
            kerning: true,
            ligatures: true,
            layout: ProofLayout::Text,
            location: Vec::new(),
            instance: None,
            styles: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofLayout {
    /// Running text that wraps at the edge of the window.
    Text,
    /// The first line once per size, from text size to display size.
    Waterfall,
    /// The first line once per master and instance, one under the other.
    Styles,
}

/// Sizes of the waterfall, as the height of the em square in pixels.
const WATERFALL: [f64; 9] = [10.0, 12.0, 14.0, 18.0, 24.0, 36.0, 48.0, 72.0, 96.0];

#[derive(Default)]
pub struct CheckState {
    pub open: bool,
    /// Kinds whose findings are listed one by one.
    pub expanded: BTreeSet<Check>,
    result: Option<(Font, Vec<Finding>)>,
}

#[derive(Default)]
pub struct HistoryState {
    pub open: bool,
    /// Current row when the list was last drawn; a new one is scrolled to.
    shown: Option<usize>,
}

pub fn show(app: &mut RunesApp, ctx: &Context) {
    // A dialog has the attention to itself; the windows come back after it.
    if app.doc.is_none() || app.mode == Mode::Start || !matches!(app.modal, Modal::None) {
        return;
    }
    if app.proof.open {
        let mut open = true;
        egui::Window::new(t("Text Preview"))
            .open(&mut open)
            .collapsible(false)
            .default_size(Vec2::new(720.0, 420.0))
            .default_pos(ctx.screen_rect().center() - Vec2::new(380.0, 180.0))
            .min_width(420.0)
            .frame(window_frame())
            .show(ctx, |ui| proof_window(app, ui));
        app.proof.open = open;
    }
    if app.check.open {
        let mut open = true;
        egui::Window::new(t("Check Font"))
            .open(&mut open)
            .collapsible(false)
            .default_size(Vec2::new(420.0, 460.0))
            .default_pos(Pos2::new(280.0, 120.0))
            .min_width(320.0)
            .frame(window_frame())
            .show(ctx, |ui| check_window(app, ui));
        app.check.open = open;
    }
    if app.history.open {
        let mut open = true;
        egui::Window::new(t("History"))
            .open(&mut open)
            .collapsible(false)
            .default_size(Vec2::new(260.0, 380.0))
            .default_pos(Pos2::new(ctx.screen_rect().right() - 600.0, 120.0))
            .min_width(220.0)
            .frame(window_frame())
            .show(ctx, |ui| history_window(app, ui));
        app.history.open = open;
    }
}

fn caption(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::font(theme::type_scale::CAPTION))
            .color(color),
    );
}

fn proof_window(app: &mut RunesApp, ui: &mut Ui) {
    let current = app.active_rune_name();
    let Some(doc) = app.doc.as_ref() else { return };
    let (font, master) = (&doc.font, doc.active_master);
    let state = &mut app.proof;

    let width = ui.available_width() - 2.0 * theme::space::SM;
    let id = egui::Id::new("proof-text");
    let response = widgets::text_area_with_id(
        ui,
        &mut state.text,
        t("Text, or runes by name: /A.alt"),
        width,
        2,
        id,
    );
    crate::ui::hits::record(ui, "proof.text", response.rect);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XS;
        let mut samples = vec![
            (
                t("Sentence"),
                t("The quick brown fox jumps over the lazy dog.").to_string(),
            ),
            (
                t("Alphabet"),
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ\nabcdefghijklmnopqrstuvwxyz".to_string(),
            ),
            (t("Figures"), "0123456789 10:45 3,14 2026".to_string()),
        ];
        if !current.is_empty() && app.mode == Mode::Edit {
            samples.push((t("Current rune"), spacing_text(&current)));
        }
        for (label, text) in samples {
            if widgets::chip(ui, label, state.text == text).clicked() {
                state.text = text;
            }
        }
    });
    ui.horizontal(|ui| {
        widgets::field_label(ui, t("Size"));
        let slider = egui::Slider::new(&mut state.size, 12.0..=400.0)
            .logarithmic(true)
            .fixed_decimals(0)
            .suffix(" px");
        let response = widgets::slider(ui, slider);
        crate::ui::hits::record(ui, "proof.size", response.rect);
        let response = widgets::checkbox(ui, &mut state.kerning, t("Kerning"));
        crate::ui::hits::record(ui, "proof.kerning", response.rect);
        let response = widgets::checkbox(ui, &mut state.ligatures, t("Ligatures"));
        crate::ui::hits::record(ui, "proof.ligatures", response.rect);
    });
    let space = (font.masters.len() > 1)
        .then(|| font.design_space().ok())
        .flatten();
    if space.is_none() && state.layout == ProofLayout::Styles {
        state.layout = ProofLayout::Text;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::XS;
        widgets::field_label(ui, t("Show"));
        let mut layouts = vec![
            (ProofLayout::Text, t("Text"), "text"),
            (ProofLayout::Waterfall, t("Waterfall"), "waterfall"),
        ];
        if space.is_some() {
            layouts.push((ProofLayout::Styles, t("All styles"), "styles"));
        }
        for (layout, label, hit) in layouts {
            let response = widgets::chip(ui, label, state.layout == layout);
            crate::ui::hits::record(ui, format!("proof.layout.{hit}"), response.rect);
            if response.clicked() {
                state.layout = layout;
            }
        }
    });
    if let Some(space) = &space {
        if state.location.len() != space.axes.len() {
            state.location = space
                .masters
                .get(master)
                .cloned()
                .unwrap_or_else(|| space.default_location());
        }
        for (value, axis) in state.location.iter_mut().zip(&space.axes) {
            ui.horizontal(|ui| {
                let name = match axis.tag_text() {
                    "wght" => t("Weight"),
                    "wdth" => t("Width"),
                    _ => &axis.name,
                };
                widgets::field_label(ui, name);
                *value = value.clamp(axis.min, axis.max);
                let slider = egui::Slider::new(value, axis.min..=axis.max).max_decimals(1);
                let response = widgets::slider(ui, slider);
                crate::ui::hits::record(
                    ui,
                    format!("proof.axis.{}", axis.tag_text()),
                    response.rect,
                );
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::XS;
            let masters = font.masters.iter().zip(&space.masters);
            let masters = masters.map(|(master, location)| (master.name.clone(), location.clone()));
            let instances = font.instances.iter().enumerate().map(|(index, instance)| {
                (instance.name.clone(), font.instance_location(space, index))
            });
            let mut shown: Vec<Vec<f64>> = Vec::new();
            for (name, location) in masters.chain(instances) {
                if shown.contains(&location) {
                    continue;
                }
                let response = widgets::chip(ui, &name, state.location == location);
                crate::ui::hits::record(ui, format!("proof.place.{name}"), response.rect);
                if response.clicked() {
                    state.location = location.clone();
                }
                shown.push(location);
            }
        });
    } else {
        state.location.clear();
    }

    // The interpolated font only contains what the text needs.
    let mut problem = None;
    let interpolated = match &space {
        Some(space) => {
            let current = state
                .instance
                .as_ref()
                .is_some_and(|(source, location, text, _)| {
                    *location == state.location && *text == state.text && source == font
                });
            if !current {
                let plain = set_text(font, master, &state.text, false, false, f64::INFINITY);
                let joined = set_text(font, master, &state.text, false, true, f64::INFINITY);
                let runes = plain
                    .lines
                    .iter()
                    .chain(&joined.lines)
                    .flat_map(|line| &line.runes);
                let names: Vec<&str> = runes
                    .map(|placed| font.runes[placed.rune].name.as_str())
                    .collect();
                let result = font.at_location(space, &state.location, Some(&names));
                state.instance = Some((
                    font.clone(),
                    state.location.clone(),
                    state.text.clone(),
                    result,
                ));
            }
            match state.instance.as_ref().map(|instance| &instance.3) {
                Some(Ok(font)) => Some(font),
                Some(Err(reason)) => {
                    problem = Some(reason.clone());
                    None
                }
                None => None,
            }
        }
        None => None,
    };
    let (shown, shown_master) = match interpolated {
        Some(font) => (font, 0),
        None => (font, master),
    };
    if let Some(problem) = problem {
        let note = tr!("{} · showing the active master", problem);
        caption(ui, &note, ink::accent_ink());
    }
    // Characters the font lacks are missing in every instance alike.
    let missing = set_text(font, master, &state.text, false, false, f64::INFINITY).missing;
    if !missing.is_empty() {
        caption(
            ui,
            &tr!("Not in this font: {}", missing.join(" ")),
            ink::faint(),
        );
    }
    ui.add_space(theme::space::SM);

    let upem = font.units_per_em.max(1.0);
    let scale = state.size / upem;
    let area = ui.available_size().max(Vec2::new(100.0, 80.0));
    let inset = theme::space::MD;
    let first_line = state
        .text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .to_string();
    match state.layout {
        ProofLayout::Text => {
            let room = f64::from(area.x - 2.0 * inset - theme::space::LG) / scale;
            let proof = set_text(
                shown,
                shown_master,
                &state.text,
                state.kerning,
                state.ligatures,
                room,
            );
            ScrollArea::vertical()
                .id_salt("proof-lines")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    paint_proof(ui, shown, shown_master, &proof, scale, inset)
                });
        }
        ProofLayout::Waterfall => {
            let proof = set_text(
                shown,
                shown_master,
                &first_line,
                state.kerning,
                state.ligatures,
                f64::INFINITY,
            );
            let rows: Vec<ProofRow> = WATERFALL
                .iter()
                .map(|size| ProofRow {
                    label: format!("{size:.0} px"),
                    font: shown,
                    master: shown_master,
                    proof: proof.clone(),
                    scale: size / upem,
                })
                .collect();
            ScrollArea::both()
                .id_salt("proof-waterfall")
                .auto_shrink([false, false])
                .show(ui, |ui| paint_rows(ui, &rows, inset));
        }
        ProofLayout::Styles => {
            let Some(space) = &space else { return };
            let current = state
                .styles
                .as_ref()
                .is_some_and(|(source, text, _)| source == font && *text == first_line);
            if !current {
                let plain = set_text(font, master, &first_line, false, false, f64::INFINITY);
                let joined = set_text(font, master, &first_line, false, true, f64::INFINITY);
                let runes = plain
                    .lines
                    .iter()
                    .chain(&joined.lines)
                    .flat_map(|line| &line.runes);
                let names: Vec<&str> = runes
                    .map(|placed| font.runes[placed.rune].name.as_str())
                    .collect();
                let masters = font.masters.iter().zip(&space.masters);
                let masters =
                    masters.map(|(master, location)| (master.name.clone(), location.clone()));
                let instances = font.instances.iter().enumerate().map(|(index, instance)| {
                    (instance.name.clone(), font.instance_location(space, index))
                });
                let mut places: Vec<(String, Vec<f64>)> = Vec::new();
                for (name, location) in masters.chain(instances) {
                    if !places.iter().any(|(_, known)| *known == location) {
                        places.push((name, location));
                    }
                }
                // Lightest to boldest, narrowest to widest.
                places.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                let styles = places
                    .into_iter()
                    .map(|(name, location)| {
                        (name, font.at_location(space, &location, Some(&names)))
                    })
                    .collect();
                state.styles = Some((font.clone(), first_line.clone(), styles));
            }
            let Some((_, _, styles)) = state.styles.as_ref() else {
                return;
            };
            let mut rows = Vec::new();
            for (name, result) in styles {
                match result {
                    Ok(style) => rows.push(ProofRow {
                        label: name.clone(),
                        font: style,
                        master: 0,
                        proof: set_text(
                            style,
                            0,
                            &first_line,
                            state.kerning,
                            state.ligatures,
                            f64::INFINITY,
                        ),
                        scale,
                    }),
                    Err(reason) => caption(ui, &tr!("{}: {}", name, reason), ink::accent_ink()),
                }
            }
            ScrollArea::both()
                .id_salt("proof-styles")
                .auto_shrink([false, false])
                .show(ui, |ui| paint_rows(ui, &rows, inset));
        }
    }
}

/// One line of a waterfall or of the style comparison.
struct ProofRow<'a> {
    label: String,
    font: &'a Font,
    master: usize,
    proof: Proof,
    scale: f64,
}

/// Sets each row's first line under a small caption, one row below the
/// other on one sheet of paper; long lines run on and scroll sideways.
fn paint_rows(ui: &mut Ui, rows: &[ProofRow], inset: f32) {
    let caption_font = theme::font(theme::type_scale::CAPTION);
    let caption_height = ui.fonts(|fonts| fonts.row_height(&caption_font));
    let heights: Vec<f32> = rows
        .iter()
        .map(|row| {
            let metrics = row.font.master_at(row.master);
            ((metrics.ascender - metrics.descender) * 1.1 * row.scale) as f32
        })
        .collect();
    let widths = rows.iter().map(|row| {
        let width = row.proof.lines.first().map_or(0.0, |line| line.width);
        (width * row.scale) as f32
    });
    let widest = widths.fold(0.0_f32, f32::max);
    let gap = theme::space::MD;
    let height = heights
        .iter()
        .map(|line| line + caption_height + gap)
        .sum::<f32>()
        + 2.0 * inset;
    let size = Vec2::new(
        (widest + 2.0 * inset).max(ui.available_width()),
        height.max(ui.available_height()),
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    crate::ui::hits::record(ui, "proof.paper", rect);
    ui.painter().rect_filled(rect, Radius::MD, surface::paper());
    let mut top = rect.top() + inset;
    for (row, line_height) in rows.iter().zip(&heights) {
        ui.painter().text(
            Pos2::new(rect.left() + inset, top),
            Align2::LEFT_TOP,
            &row.label,
            caption_font.clone(),
            ink::faint(),
        );
        top += caption_height;
        let space = Rect::from_min_size(
            Pos2::new(rect.left(), top),
            Vec2::new(rect.width(), *line_height),
        );
        if ui.is_rect_visible(space.expand(*line_height * 0.5)) {
            let metrics = row.font.master_at(row.master);
            let baseline = top + (metrics.ascender * 1.05 * row.scale) as f32;
            for placed in row
                .proof
                .lines
                .first()
                .map_or(&[][..], |line| &line.runes[..])
            {
                let origin = Pos2::new(
                    rect.left() + inset + (placed.x * row.scale) as f32,
                    baseline - (placed.y * row.scale) as f32,
                );
                let view = ViewTransform::new(origin, row.scale as f32);
                draw_rune(
                    ui.painter(),
                    row.font,
                    &row.font.runes[placed.rune],
                    row.master,
                    &view,
                    ink::text_strong(),
                );
            }
        }
        top += line_height + gap;
    }
}

fn paint_proof(ui: &mut Ui, font: &Font, master: usize, proof: &Proof, scale: f64, inset: f32) {
    let metrics = font.master_at(master);
    let line_height = ((metrics.ascender - metrics.descender) * 1.15 * scale) as f32;
    let height = line_height * proof.lines.len() as f32 + 2.0 * inset;
    let size = Vec2::new(ui.available_width(), height.max(ui.available_height()));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    crate::ui::hits::record(ui, "proof.paper", rect);
    ui.painter().rect_filled(rect, Radius::MD, surface::paper());
    for (number, line) in proof.lines.iter().enumerate() {
        let top = rect.top() + inset + line_height * number as f32;
        let space = Rect::from_min_size(
            Pos2::new(rect.left(), top),
            Vec2::new(rect.width(), line_height),
        );
        // Tall accents may reach into the line above.
        if !ui.is_rect_visible(space.expand(line_height * 0.5)) {
            continue;
        }
        let baseline = top + (metrics.ascender * 1.075 * scale) as f32;
        for placed in &line.runes {
            let origin = Pos2::new(
                rect.left() + inset + (placed.x * scale) as f32,
                baseline - (placed.y * scale) as f32,
            );
            let view = ViewTransform::new(origin, scale as f32);
            draw_rune(
                ui.painter(),
                font,
                &font.runes[placed.rune],
                master,
                &view,
                ink::text_strong(),
            );
        }
    }
}

fn check_window(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = app.doc.as_ref() else { return };
    let state = &mut app.check;
    // A drag changes the font with every frame; its result counts.
    let stale = state
        .result
        .as_ref()
        .is_none_or(|(font, _)| *font != doc.font);
    if stale && (app.editor.drag.is_none() || state.result.is_none()) {
        state.result = Some((doc.font.clone(), check_font(&doc.font)));
    }
    let findings = state
        .result
        .as_ref()
        .map(|(_, found)| found.clone())
        .unwrap_or_default();
    let mut groups: Vec<(Check, Vec<&Finding>)> = Vec::new();
    for finding in &findings {
        match groups.last_mut() {
            Some((check, list)) if *check == finding.check => list.push(finding),
            _ => groups.push((finding.check, vec![finding])),
        }
    }
    let errors = findings
        .iter()
        .filter(|finding| finding.check.is_error())
        .count();
    let summary = if findings.is_empty() {
        t("Nothing to report. The font is ready to export.").to_string()
    } else {
        let notes = findings.len() - errors;
        tr!(
            "{} {} · {} {}",
            errors,
            t(tn(errors, "problem", "problems")),
            notes,
            t(tn(notes, "note", "notes"))
        )
    };
    caption(ui, &summary, ink::text());
    ui.add_space(theme::space::SM);

    let mut repair = None;
    let mut show = None;
    ScrollArea::vertical()
        .id_salt("check-findings")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (check, list) in &groups {
                let expanded = state.expanded.contains(check);
                ui.horizontal(|ui| {
                    if group_header(ui, *check, list.len(), expanded) {
                        if expanded {
                            state.expanded.remove(check);
                        } else {
                            state.expanded.insert(*check);
                        }
                    }
                    if check.is_repairable() {
                        let response = widgets::button(ui, t("Fix"), ButtonKind::Ghost);
                        crate::ui::hits::record(ui, format!("check.fix.{check:?}"), response.rect);
                        if response.clicked() {
                            repair = Some(*check);
                        }
                    }
                });
                if !expanded {
                    continue;
                }
                const LIMIT: usize = 200;
                for (index, finding) in list.iter().take(LIMIT).enumerate() {
                    let name = finding
                        .rune
                        .and_then(|id| doc.rune(id))
                        .map_or("", |rune| rune.name.as_str());
                    if finding_row(ui, *check, index, name, &finding.detail) {
                        show = Some((*finding).clone());
                    }
                }
                if list.len() > LIMIT {
                    caption(ui, &tr!("and {} more", list.len() - LIMIT), ink::faint());
                }
            }
        });
    if let (Some(check), Some(doc)) = (repair, app.doc.as_mut()) {
        let solved = doc.repair_findings(check);
        app.notify(if solved > 0 {
            tr!("{} {} fixed", solved, t(tn(solved, "finding", "findings")))
        } else {
            t("Locked runes and layers stay as they are.").to_string()
        });
        app.repair_editor_tabs();
    }
    if let Some(finding) = show {
        app.show_finding(&finding);
    }
}

fn group_header(ui: &mut Ui, check: Check, count: usize, expanded: bool) -> bool {
    let room = if check.is_repairable() { 110.0 } else { 0.0 };
    let size = Vec2::new((ui.available_width() - room).max(120.0), 28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("check.{check:?}"), rect);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let at = |x: f32| {
        Rect::from_center_size(
            Pos2::new(rect.left() + x, rect.center().y),
            Vec2::splat(14.0),
        )
    };
    let chevron = if expanded {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icons::paint(ui.painter(), at(9.0), chevron, ink::icon_muted(), 1.5);
    let (icon, color) = if check.is_error() {
        (Icon::Warning, ink::danger())
    } else {
        (Icon::Info, ink::icon_muted())
    };
    icons::paint(ui.painter(), at(28.0), icon, color, 1.5);
    let count = ui.painter().text(
        rect.right_center() - Vec2::new(theme::space::SM, 0.0),
        Align2::RIGHT_CENTER,
        count,
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
    );
    let mut clip = rect;
    clip.max.x = count.left() - theme::space::XS;
    ui.painter()
        .with_clip_rect(clip.intersect(ui.clip_rect()))
        .text(
            Pos2::new(rect.left() + 42.0, rect.center().y),
            Align2::LEFT_CENTER,
            check.title(),
            theme::font_medium(theme::type_scale::SMALL),
            ink::text_strong(),
        );
    response.clicked()
}

fn finding_row(ui: &mut Ui, check: Check, index: usize, name: &str, detail: &str) -> bool {
    let clickable = !name.is_empty();
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let text = match (name.is_empty(), detail.is_empty()) {
        (false, false) => format!("{name} · {detail}"),
        (false, true) => name.to_string(),
        _ => detail.to_string(),
    };
    let galley = ui.painter().layout(
        text,
        theme::font(theme::type_scale::CAPTION),
        ink::muted(),
        ui.available_width() - 48.0,
    );
    let size = Vec2::new(ui.available_width(), galley.size().y + theme::space::SM);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    crate::ui::hits::record(ui, format!("check.{check:?}.{index}"), rect);
    if clickable && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let at = Pos2::new(rect.left() + 42.0, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(at, galley, ink::muted());
    response.clicked()
}

fn history_window(app: &mut RunesApp, ui: &mut Ui) {
    let Some(doc) = app.doc.as_ref() else { return };
    let (steps, done) = doc.history();
    // Past the undo limit the first row is no longer the opened file.
    let start = if doc.history_is_complete() {
        t("Opened")
    } else {
        t("Earlier steps")
    };
    let rows = std::iter::once(start.to_string()).chain(steps.iter().map(|step| step.label()));
    let reached = app.history.shown != Some(done);
    let shown = &mut app.history.shown;
    let mut jump = None;
    ScrollArea::vertical()
        .id_salt("history-steps")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, label) in rows.enumerate() {
                let response = history_row(ui, index, &label, index.cmp(&done));
                // A new window is laid out before it can scroll, so the row
                // counts as shown only once it is really in sight.
                if index == done && reached {
                    response.scroll_to_me(Some(egui::Align::Center));
                    if !ui.is_sizing_pass() && ui.clip_rect().contains_rect(response.rect) {
                        *shown = Some(done);
                    }
                }
                if response.clicked() && index != done {
                    jump = Some(index);
                }
            }
        });
    if let Some(index) = jump {
        app.actions.push(Action::JumpInHistory(index));
    }
}

/// One state of the history: done, current or undone.
fn history_row(
    ui: &mut Ui,
    index: usize,
    label: &str,
    state: std::cmp::Ordering,
) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    crate::ui::hits::record(ui, format!("history.{index}"), rect);
    let current = state.is_eq();
    if current {
        ui.painter()
            .rect_filled(rect, Radius::SM, surface::selected());
    } else if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, Radius::SM, surface::hover());
    }
    let (font, color) = match state {
        std::cmp::Ordering::Less => (theme::font(theme::type_scale::SMALL), ink::text()),
        std::cmp::Ordering::Equal => (
            theme::font_medium(theme::type_scale::SMALL),
            ink::text_strong(),
        ),
        std::cmp::Ordering::Greater => (theme::font(theme::type_scale::SMALL), ink::faint()),
    };
    if current {
        let dot = Rect::from_center_size(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Vec2::splat(12.0),
        );
        icons::paint(ui.painter(), dot, Icon::Dot, ink::accent(), 1.5);
    }
    let mut clip = rect;
    clip.max.x -= theme::space::SM;
    ui.painter()
        .with_clip_rect(clip.intersect(ui.clip_rect()))
        .text(
            Pos2::new(rect.left() + 26.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
    response
}

impl RunesApp {
    /// Opens the rune of a finding with the contour selected.
    pub fn show_finding(&mut self, finding: &Finding) {
        let Some(rune) = finding.rune else { return };
        let Some(doc) = self.doc.as_mut() else { return };
        let layer = finding.layer.and_then(|id| doc.layer(rune, id)).cloned();
        if let Some(layer) = layer.as_ref().filter(|_| !self.prefs.workspace.is_lite()) {
            doc.active_master = layer.master.min(doc.font.masters.len().saturating_sub(1));
        }
        self.open_in_editor(rune);
        let (Some(layer), Some(tab)) = (layer, self.editor.current_mut()) else {
            return;
        };
        tab.layer_id = layer.id;
        tab.anchor = None;
        tab.guide = None;
        tab.selection = layer.full_selection();
        tab.selection
            .retain(|(shape, _)| Some(*shape) == finding.shape);
        self.editor.set_tool(Tool::Select);
    }
}
