//! The handbook window: search, results, chapters and steps.

use super::*;

/// Height of the handbook's close row below its list of steps.
const HANDBOOK_FOOTER: f32 = 96.0;

pub(super) fn handbook_window(ctx: &egui::Context, state: &mut HandbookState, modal: &mut Modal) {
    let mut open = true;
    let mut close = false;
    let room = dialog_room(ctx);
    // Ctrl+F belongs to the handbook while it is open.
    let focus_search =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
    egui::Window::new(t("Handbook"))
        .id(Id::new("handbook"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(880.0_f32.min(room.x))
        .default_height(720.0_f32.min(room.y))
        .min_width(560.0_f32.min(room.x))
        .max_width(room.x)
        .max_height(room.y)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let typed = handbook_search_row(ui, state, focus_search);
            ui.add_space(theme::space::MD);
            let query = Query::parse(&state.query);
            let hits = handbook::search(&query, &state.scope());
            let listing = !query.is_empty() && state.opened.is_none();
            ui.horizontal(|ui| {
                for candidate in [HandbookGuide::Runes, HandbookGuide::Lite] {
                    let chip = widgets::chip(ui, candidate.label(), state.guide == candidate);
                    crate::ui::hits::record(
                        ui,
                        format!("handbook.tab.{}", candidate.key()),
                        chip.rect,
                    );
                    if chip.clicked() {
                        state.guide = candidate;
                        state.opened = None;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let count = if listing {
                        if hits.len() == 1 {
                            t("1 result").to_string()
                        } else {
                            tr!("{} results", hits.len())
                        }
                    } else {
                        tr!("{} steps", state.guide.steps().len())
                    };
                    widgets::badge(ui, &count, ink::muted());
                });
            });
            ui.add_space(theme::space::LG);
            // The introduction makes room for the results while searching.
            if query.is_empty() {
                handbook_intro(ui, state.guide);
                ui.add_space(theme::space::LG);
            }
            // What is left above the close row, so the window fits the screen.
            let height = (ui.available_height() - HANDBOOK_FOOTER).clamp(80.0, 540.0);
            if listing {
                let mut area = ScrollArea::vertical()
                    .id_salt("handbook-results")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
                if typed {
                    area = area.vertical_scroll_offset(0.0);
                }
                let chosen = area
                    .show(ui, |ui| handbook_results(ui, state.both, &query, &hits))
                    .inner;
                if let Some(hit) = chosen {
                    state.open(&hit);
                }
            } else {
                let steps = state.guide.steps();
                let guide_key = state.guide.key();
                let opened = state.opened;
                // Kept until the step is in view: the layout can still settle
                // while the scroll travels there.
                let reveal = state.reveal;
                let mut revealing = false;
                ScrollArea::vertical()
                    .id_salt(("handbook-steps", guide_key))
                    .max_height(height)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        let mut section = "";
                        for (index, step) in steps.iter().enumerate() {
                            if step.section != section {
                                section = step.section;
                                handbook_chapter(ui, section, index == 0);
                            }
                            let target = opened == Some(index);
                            let rect = handbook_step(
                                ui,
                                guide_key,
                                index,
                                step,
                                steps.len(),
                                &query,
                                target,
                            );
                            if target && reveal {
                                let clip = ui.clip_rect();
                                if !clip.y_range().contains(rect.top()) {
                                    ui.scroll_to_rect_animation(
                                        rect,
                                        Some(Align::Min),
                                        egui::style::ScrollAnimation::none(),
                                    );
                                    revealing = true;
                                }
                            }
                        }
                    });
                state.reveal = revealing;
            }
            ui.add_space(theme::space::MD);
            widgets::hairline(ui);
            ui.add_space(theme::space::SM);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close_button = widgets::button(ui, t("Close"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "handbook.close", close_button.rect);
                if close_button.clicked() {
                    close = true;
                }
            });
        });
    if !open || close {
        return;
    }
    *modal = Modal::Handbook(state.clone());
}

/// The search field with its options. Returns whether the query changed.
fn handbook_search_row(ui: &mut Ui, state: &mut HandbookState, focus: bool) -> bool {
    let mut typed = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let both = widgets::checkbox(ui, &mut state.both, t("Search both handbooks"));
            crate::ui::hits::record(ui, "handbook.search.both", both.rect);
            if both.changed() || both.clicked() {
                state.opened = None;
            }
            if state.opened.is_some() && !state.query.trim().is_empty() {
                let back =
                    widgets::button(ui, t("Back to results"), widgets::ButtonKind::Secondary);
                crate::ui::hits::record(ui, "handbook.search.back", back.rect);
                if back.clicked() {
                    state.opened = None;
                }
            }
            let width = ui.available_width() - theme::space::XXS;
            let field =
                widgets::search_input(ui, &mut state.query, t("Search the handbook…"), width);
            crate::ui::hits::record(ui, "handbook.search", field.rect);
            if focus {
                field.request_focus();
            }
            if field.changed() {
                typed = true;
                state.opened = None;
            }
        });
    });
    typed
}

fn handbook_intro(ui: &mut Ui, guide: HandbookGuide) {
    egui::Frame::new()
        .fill(surface::panel())
        .corner_radius(Radius::MD)
        .inner_margin(Margin::same(theme::space::LG as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::splat(theme::space::XXXL), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Radius::SM, ink::accent_soft());
                icons::paint(ui.painter(), rect, Icon::Book, ink::accent_deep(), 1.7);
                ui.add_space(theme::space::SM);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = theme::space::XXS;
                    ui.label(
                        egui::RichText::new(guide.headline())
                            .font(theme::font_bold(theme::type_scale::LARGE))
                            .color(ink::text_strong()),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(guide.intro())
                                .font(theme::font(theme::type_scale::LABEL))
                                .color(ink::muted()),
                        )
                        .wrap(),
                    );
                });
            });
        });
}

/// `text` with every hit of `query` on the light green of hits.
fn highlighted(text: &str, query: &Query, font: egui::FontId, color: egui::Color32) -> LayoutJob {
    let plain = TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    let marked = TextFormat {
        font_id: font,
        color: ink::text(),
        background: ink::multi_select(),
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let mut at = 0;
    for range in query.ranges(text) {
        job.append(&text[at..range.start], 0.0, plain.clone());
        job.append(&text[range.clone()], 0.0, marked.clone());
        at = range.end;
    }
    job.append(&text[at..], 0.0, plain);
    job
}

/// The list of matching steps. Returns the one that was clicked.
fn handbook_results(
    ui: &mut Ui,
    both: bool,
    query: &Query,
    hits: &[SearchHit],
) -> Option<SearchHit> {
    if hits.is_empty() {
        ui.add_space(theme::space::XL);
        ui.vertical_centered(|ui| {
            let title = ui.label(
                egui::RichText::new(t("No step matches your search."))
                    .font(theme::font_bold(theme::type_scale::BODY))
                    .color(ink::text_strong()),
            );
            crate::ui::hits::record(ui, "handbook.results.empty", title.rect);
            ui.add_space(theme::space::XS);
            let hint = if both {
                t("Try fewer or shorter words, or check the spelling.")
            } else {
                t("Try fewer or shorter words, check the spelling, or search both handbooks.")
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(hint)
                        .font(theme::font(theme::type_scale::SMALL))
                        .color(ink::muted()),
                )
                .wrap(),
            );
        });
        return None;
    }
    let mut chosen = None;
    for hit in hits {
        let step = hit.step();
        let background = ui.painter().add(egui::Shape::Noop);
        let row = egui::Frame::new()
            .inner_margin(Margin::same(theme::space::SM as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::space::XXS;
                ui.horizontal(|ui| {
                    if both {
                        widgets::badge(ui, hit.guide.label(), ink::muted());
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(t(step.section).to_uppercase())
                                .font(theme::font_bold(theme::type_scale::CAPTION))
                                .color(ink::section()),
                        )
                        .selectable(false),
                    );
                });
                ui.add(
                    egui::Label::new(highlighted(
                        t(step.title),
                        query,
                        theme::font_bold(theme::type_scale::BODY),
                        ink::text_strong(),
                    ))
                    .wrap()
                    .selectable(false),
                );
                let excerpt = handbook::snippet(query, t(step.body));
                ui.add(
                    egui::Label::new(highlighted(
                        &excerpt,
                        query,
                        theme::font(theme::type_scale::SMALL),
                        ink::muted(),
                    ))
                    .wrap()
                    .selectable(false),
                );
            });
        let rect = row.response.rect;
        let response = ui
            .interact(
                rect,
                Id::new(("handbook-result", hit.guide.key(), hit.index)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let fill = if response.hovered() || response.has_focus() {
            surface::hover()
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .set(background, egui::Shape::rect_filled(rect, Radius::SM, fill));
        crate::ui::hits::record(
            ui,
            format!("handbook.result.{}.{}", hit.guide.key(), hit.index),
            rect,
        );
        if response.clicked() {
            chosen = Some(*hit);
        }
        ui.add_space(theme::space::XS);
    }
    chosen
}

fn handbook_chapter(ui: &mut Ui, section: &'static str, first: bool) {
    if !first {
        ui.add_space(theme::space::LG);
    }
    ui.label(
        egui::RichText::new(t(section).to_uppercase())
            .font(theme::font_bold(theme::type_scale::CAPTION))
            .color(ink::section()),
    );
    ui.add_space(theme::space::XS);
}

/// One numbered step, with the hits of a search marked. A step opened from
/// the results wears its number on the light green of hits. Returns the
/// step's area.
fn handbook_step(
    ui: &mut Ui,
    guide_key: &str,
    index: usize,
    step: &HandbookStep,
    total: usize,
    query: &Query,
    opened: bool,
) -> Rect {
    let row = ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(theme::space::XXL), Sense::hover());
        let disc = if opened {
            ink::multi_select()
        } else {
            surface::field()
        };
        ui.painter()
            .circle_filled(rect.center(), theme::space::LG, disc);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("{:02}", index + 1),
            theme::font_bold(theme::type_scale::MICRO),
            ink::accent_ink(),
        );
        ui.add_space(theme::space::SM);
        ui.vertical(|ui| {
            let title = ui.label(highlighted(
                t(step.title),
                query,
                theme::font_bold(theme::type_scale::BODY),
                ink::text_strong(),
            ));
            crate::ui::hits::record(ui, format!("handbook.step.{guide_key}.{index}"), title.rect);
            ui.add_space(theme::space::XXS);
            ui.add(
                egui::Label::new(highlighted(
                    t(step.body),
                    query,
                    theme::font(theme::type_scale::SMALL),
                    ink::muted(),
                ))
                .wrap(),
            );
            if let Some(shortcut) = step.shortcut {
                ui.add_space(theme::space::XS);
                ui.label(
                    egui::RichText::new(t(shortcut))
                        .font(theme::font_mono(theme::type_scale::MICRO))
                        .color(ink::faint()),
                );
            }
        });
    });
    ui.add_space(theme::space::MD);
    if index + 1 < total {
        widgets::hairline(ui);
        ui.add_space(theme::space::MD);
    }
    row.response.rect
}
