//! The font info dialog and its general, export, feature, parameter
//! and note tabs.

use super::masters::{interpolation_tab, masters_tab, variable_tab};
use super::*;

/// The font info dialog: applies or discards its edited copy.
pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context, mut state: FontInfoState) {
    let mut open = true;
    let mut apply = false;
    let mut close = false;
    let units = app.doc.as_ref().map_or(1000.0, |doc| doc.font.units_per_em);
    egui::Window::new(t("Font Info"))
        .id(Id::new("font-info"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(620.0)
        .default_height(620.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let modal = font_info_body(ui, &mut state, app.workspace_lite(), units);
            apply = modal.apply;
            close = modal.close;
        });
    if !open || close {
        return;
    }
    if apply {
        let previous_master_id = app
            .doc
            .as_ref()
            .and_then(|doc| doc.font.masters.get(doc.active_master))
            .map(|master| master.id);
        let variable_changed = app
            .doc
            .as_ref()
            .map(|doc| {
                doc.font.axes != state.draft.axes || doc.font.instances != state.draft.instances
            })
            .unwrap_or(false);
        let mut draft = state.draft;
        if variable_changed {
            draft.normalize_variable_space();
        }
        if let Some(doc) = app.doc.as_mut() {
            if state.scale_drawings {
                let units = std::mem::replace(&mut draft.units_per_em, doc.font.units_per_em);
                draft.scale_to_units(units);
            }
            if doc.font != draft {
                doc.snapshot_as(crate::document::StepName::new("Font Info"));
                doc.font = draft;
                doc.font.repair_layers();
                doc.active_master = previous_master_id
                    .and_then(|id| doc.font.master_index_by_id(id))
                    .unwrap_or(0);
                doc.dirty = true;
                app.notify(t("Font info updated"));
            }
        }
        app.repair_editor_tabs();
        return;
    }
    app.modal = Modal::FontInfo(state);
}

/// The handbook step that explains a tab of Font Info.
pub(super) fn font_info_topic(tab: usize, lite: bool) -> &'static str {
    if lite {
        return "The Font Info tabs Lite shows";
    }
    match tab {
        1 => "Add and manage masters",
        2 => "Interpolate between two masters",
        3 => "Set up a variable design space",
        5 => "Features: GSUB and GPOS code",
        6 | 7 => "Custom parameters and notes",
        _ => "What Font Info changes and when",
    }
}

struct FontInfoResult {
    apply: bool,
    close: bool,
}

fn font_info_body(
    ui: &mut Ui,
    state: &mut FontInfoState,
    lite: bool,
    units: f64,
) -> FontInfoResult {
    let mut apply = false;
    let mut close = false;
    let tabs = [
        ("font", t("Font")),
        ("masters", t("Masters")),
        ("interpolation", t("Interpolation")),
        ("variable", t("Variable")),
        ("exports", t("Exports")),
        ("features", t("Features")),
        ("parameters", t("Parameters")),
        ("notes", t("Notes")),
    ];
    if lite && matches!(state.tab, 1 | 2 | 3 | 5 | 6) {
        state.tab = 0;
    }
    ui.horizontal(|ui| {
        for (index, (key, label)) in tabs.iter().enumerate() {
            if lite && matches!(index, 1 | 2 | 3 | 5 | 6) {
                continue;
            }
            let response = widgets::chip(ui, label, state.tab == index);
            crate::ui::hits::record(ui, format!("fontinfo.tab.{key}"), response.rect);
            if response.clicked() {
                state.tab = index;
            }
        }
    });
    ui.add_space(theme::space::LG);

    match state.tab {
        0 => general_tab(ui, state, units),
        1 => masters_tab(ui, &mut state.draft, &mut state.master),
        2 => interpolation_tab(ui, state),
        3 => variable_tab(ui, &mut state.draft),
        4 => exports_tab(ui, &mut state.draft),
        5 => features_tab(ui, &mut state.draft),
        6 => parameters_tab(ui, &mut state.draft),
        _ => notes_tab(ui, &mut state.draft),
    }

    ui.add_space(theme::space::XL);
    widgets::hairline(ui);
    ui.add_space(theme::space::SM);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(if lite {
                tr!("{} runes · {}", state.draft.runes.len(), t("Runes Lite"))
            } else {
                tr!(
                    "{} runes · {} masters",
                    state.draft.runes.len(),
                    state.draft.masters.len()
                )
            })
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::faint()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, t("Done"), widgets::ButtonKind::Primary).clicked() {
                apply = true;
            }
            if widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary).clicked() {
                close = true;
            }
            // The tab row is full in German; the footer has room.
            help_button(ui, help_guide(lite), font_info_topic(state.tab, lite));
        });
    });
    FontInfoResult { apply, close }
}

fn general_tab(ui: &mut Ui, state: &mut FontInfoState, units: f64) {
    let font = &mut state.draft;
    let mut family = font.family_name.clone();
    let mut upem = font.units_per_em;
    let mut major = font.version_major as f64;
    let mut minor = font.version_minor as f64;
    let mut designer = font.designer.clone();
    let mut designer_url = font.designer_url.clone();
    let mut license = font.license.clone();
    let mut copyright = font.copyright.clone();
    let mut grid = font.grid.spacing;
    let mut subdivision = f64::from(font.grid.subdivision);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Family name"));
            widgets::text_input(ui, &mut family, t("Family"), 240.0);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Designer"));
            widgets::text_input(ui, &mut designer, t("Your name"), 240.0);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Designer URL"));
            widgets::text_input(ui, &mut designer_url, "https://", 240.0);
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Units per em"));
                let response = widgets::number_input(ui, &mut upem, "", 74.0);
                crate::ui::hits::record(ui, "fontinfo.units", response.rect);
            });
            if font.units_per_em != units {
                let response =
                    widgets::checkbox(ui, &mut state.scale_drawings, t("Scale the drawings along"));
                crate::ui::hits::record(ui, "fontinfo.scale", response.rect);
            }
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Version"));
                widgets::number_input(ui, &mut major, "", 52.0);
                widgets::number_input(ui, &mut minor, "", 52.0);
                // The minor number counts thousandths in every font format.
                caption(ui, &crate::opentype::version_text(font), ink::faint());
            });
            ui.add_space(theme::space::XS);
            ui.horizontal(|ui| {
                widgets::field_label(ui, t("Grid spacing"));
                let response = widgets::number_input(ui, &mut grid, "", 52.0);
                crate::ui::hits::record(ui, "fontinfo.grid", response.rect);
                widgets::number_input(ui, &mut subdivision, t("parts"), 52.0);
            });
            caption(
                ui,
                t("The canvas grid. The pixel tool draws pixels of this size."),
                ink::faint(),
            );
        });
    });
    ui.add_space(theme::space::LG);
    widgets::field_label(ui, t("Copyright"));
    widgets::text_input(ui, &mut copyright, "© 2026", 480.0);
    ui.add_space(theme::space::SM);
    widgets::field_label(ui, t("License"));
    widgets::text_input(ui, &mut license, t("MIT"), 480.0);

    if family != font.family_name
        || (upem - font.units_per_em).abs() > 0.01
        || major as u32 != font.version_major
        || minor as u32 != font.version_minor
        || designer != font.designer
        || designer_url != font.designer_url
        || license != font.license
        || copyright != font.copyright
        || (grid - font.grid.spacing).abs() > 0.001
        || subdivision.round() as u32 != font.grid.subdivision
    {
        font.grid.spacing = grid.max(1.0);
        font.grid.subdivision = subdivision.round().clamp(1.0, 100.0) as u32;
        font.family_name = family;
        font.units_per_em = upem.max(16.0);
        font.version_major = major.max(0.0) as u32;
        font.version_minor = minor.max(0.0) as u32;
        font.designer = designer;
        font.designer_url = designer_url;
        font.license = license;
        font.copyright = copyright;
    }
}

fn exports_tab(ui: &mut Ui, font: &mut Font) {
    let mut settings = font.export_settings.clone();
    widgets::heading(ui, t("SVG export"));
    ui.add_space(theme::space::XS);
    ui.label(
        egui::RichText::new(t(
            "These names and the coordinate precision are used by SVG export.",
        ))
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::muted()),
    );
    ui.add_space(theme::space::LG);

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Export family"));
            let response =
                widgets::text_input(ui, &mut settings.family_name, &font.family_name, 240.0);
            crate::ui::hits::record(ui, "fontinfo.export.family", response.rect);
            ui.add_space(theme::space::SM);
            widgets::field_label(ui, t("Style name"));
            let response = widgets::text_input(ui, &mut settings.style_name, t("Regular"), 240.0);
            crate::ui::hits::record(ui, "fontinfo.export.style", response.rect);
        });
        ui.add_space(theme::space::XXL);
        ui.vertical(|ui| {
            widgets::field_label(ui, t("Coordinate precision"));
            let mut precision = settings.decimals as f64;
            let response = widgets::number_input(ui, &mut precision, t("digits"), 74.0);
            crate::ui::hits::record(ui, "fontinfo.export.decimals", response.rect);
            if response.changed() {
                settings.decimals = precision.round().clamp(0.0, 4.0) as u32;
            }
            ui.add_space(theme::space::MD);
            let response = widgets::checkbox(
                ui,
                &mut settings.include_metadata,
                t("Include designer, copyright and license in SVG metadata"),
            );
            crate::ui::hits::record(ui, "fontinfo.export.metadata", response.rect);
        });
    });

    ui.add_space(theme::space::XL);
    widgets::section_label_icon(ui, Icon::Eye, t("Preview"));
    let family = settings.family(font).to_string();
    let style = settings.style().to_string();
    let precision = settings.precision();
    ui.label(
        egui::RichText::new(format!(
            "{family} · {style} · {precision} {}",
            if precision == 1 {
                t("decimal")
            } else {
                t("decimals")
            }
        ))
        .font(theme::font(theme::type_scale::SMALL))
        .color(ink::text()),
    );
    ui.label(
        egui::RichText::new(if settings.include_metadata {
            t("Metadata is included in exported SVG files.")
        } else {
            t("Metadata is omitted from exported SVG files.")
        })
        .font(theme::font(theme::type_scale::CAPTION))
        .color(ink::faint()),
    );

    if settings != font.export_settings {
        font.export_settings = settings;
    }
}

fn features_tab(ui: &mut Ui, font: &mut Font) {
    ui.label(
        egui::RichText::new(t("OpenType feature code is stored with the project."))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::SM);
    let mut remove = None;
    ScrollArea::vertical()
        .max_height(300.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if font.features.is_empty() {
                ui.label(
                    egui::RichText::new(t(
                        "No features yet. Add one to start writing feature code.",
                    ))
                    .font(theme::font(theme::type_scale::CAPTION))
                    .color(ink::faint()),
                );
                ui.add_space(theme::space::SM);
            }
            for (index, feature) in font.features.iter_mut().enumerate() {
                egui::Frame::new()
                    .fill(surface::panel())
                    .stroke(Stroke::new(1.0_f32, surface::border_soft()))
                    .corner_radius(Radius::SM)
                    .inner_margin(Margin::same(theme::space::LG as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::field_label(ui, t("Tag"));
                            let tag = widgets::text_input_with_id(
                                ui,
                                &mut feature.tag,
                                "liga",
                                64.0,
                                Id::new(("fontinfo-feature-tag", index)),
                            );
                            crate::ui::hits::record(
                                ui,
                                format!("fontinfo.feature.{index}.tag"),
                                tag.rect,
                            );
                            if !feature.is_valid_tag() {
                                ui.label(
                                    egui::RichText::new(t("Use 1–4 letters or digits."))
                                        .font(theme::font(theme::type_scale::MICRO))
                                        .color(ink::node_corner()),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::icon_button(ui, Icon::Close, 24.0, t("Remove feature"))
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                        });
                        ui.add_space(theme::space::SM);
                        let code = ui.add(
                            egui::TextEdit::multiline(&mut feature.code)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .font(theme::font_mono(theme::type_scale::CAPTION))
                                .hint_text(t("sub f i by fi;"))
                                .margin(Vec2::new(8.0, 6.0)),
                        );
                        crate::ui::hits::record(
                            ui,
                            format!("fontinfo.feature.{index}.code"),
                            code.rect,
                        );
                    });
                ui.add_space(theme::space::SM);
            }
        });
    if let Some(index) = remove {
        font.features.remove(index);
    }
    ui.add_space(theme::space::SM);
    let add = widgets::button(ui, t("Add feature"), widgets::ButtonKind::Secondary);
    crate::ui::hits::record(ui, "fontinfo.feature.add", add.rect);
    if add.clicked() {
        font.features.push(FontFeature {
            tag: "liga".to_string(),
            code: String::new(),
        });
    }
    ui.add_space(theme::space::SM);
    match crate::opentype::feature_report(font) {
        Ok(report) => {
            if report.features > 0 {
                caption(
                    ui,
                    &tr!(
                        "The code is valid: {} single substitutions, {} ligatures ({}).",
                        report.single_substitutions,
                        report.ligatures,
                        report.tags.join(", ")
                    ),
                    ink::accent_deep(),
                );
            }
            if !report.automatic.is_empty() {
                caption(
                    ui,
                    &tr!("Added automatically: {}", report.automatic.join(", ")),
                    ink::muted(),
                );
                automatic_features(ui, font);
            } else if report.features == 0 {
                caption(
                    ui,
                    t("Runes named like f_i or a.ss01, kerning and anchors become features by themselves."),
                    ink::muted(),
                );
            }
        }
        Err(error) => caption(ui, &error, ink::node_corner()),
    }
}

/// The generated code, which can be taken over to edit it.
fn automatic_features(ui: &mut Ui, font: &mut Font) {
    egui::CollapsingHeader::new(t("Show the generated code"))
        .id_salt("fontinfo-automatic-features")
        .show(ui, |ui| {
            let generated = crate::opentype::automatic_code(font);
            if generated.is_empty() {
                caption(
                    ui,
                    t("Kerning and anchors are written directly, without code."),
                    ink::faint(),
                );
            }
            for (tag, code) in generated {
                if font
                    .features
                    .iter()
                    .any(|feature| feature.tag.trim() == tag)
                {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&tag)
                            .font(theme::font_mono(theme::type_scale::CAPTION))
                            .color(ink::text()),
                    );
                    let edit = widgets::button(ui, t("Edit"), widgets::ButtonKind::Ghost);
                    crate::ui::hits::record(ui, format!("fontinfo.automatic.{tag}"), edit.rect);
                    if edit.clicked() {
                        font.features.push(FontFeature {
                            tag: tag.clone(),
                            code: code.clone(),
                        });
                    }
                });
                ui.label(
                    egui::RichText::new(code)
                        .font(theme::font_mono(theme::type_scale::MICRO))
                        .color(ink::muted()),
                );
            }
        });
}

fn parameters_tab(ui: &mut Ui, font: &mut Font) {
    ui.label(
        egui::RichText::new(t(
            "Parameters override calculated values in exported fonts: vendorID, fsType, panose, weightClass, widthClass, typoAscender, typoDescender, typoLineGap, hheaAscender, hheaDescender, hheaLineGap, winAscent, winDescent, underlinePosition, underlineThickness, strikeoutPosition, strikeoutSize, postscriptFontName, trademark, manufacturer, vendorURL, licenseURL, description, sampleText.",
        ))
            .font(theme::font(theme::type_scale::CAPTION))
            .color(ink::muted()),
    );
    ui.add_space(theme::space::SM);
    let mut remove = None;
    ScrollArea::vertical()
        .max_height(300.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if font.custom_parameters.is_empty() {
                ui.label(
                    egui::RichText::new(t("No custom parameters yet."))
                        .font(theme::font(theme::type_scale::CAPTION))
                        .color(ink::faint()),
                );
                ui.add_space(theme::space::SM);
            }
            for (index, parameter) in font.custom_parameters.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    widgets::field_label(ui, t("Name"));
                    let name = widgets::text_input_with_id(
                        ui,
                        &mut parameter.name,
                        t("Parameter"),
                        150.0,
                        Id::new(("fontinfo-parameter-name", index)),
                    );
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.parameter.{index}.name"),
                        name.rect,
                    );
                    widgets::field_label(ui, t("Value"));
                    let value = widgets::text_input_with_id(
                        ui,
                        &mut parameter.value,
                        t("Value"),
                        180.0,
                        Id::new(("fontinfo-parameter-value", index)),
                    );
                    crate::ui::hits::record(
                        ui,
                        format!("fontinfo.parameter.{index}.value"),
                        value.rect,
                    );
                    if widgets::icon_button(ui, Icon::Close, 24.0, t("Remove parameter")).clicked()
                    {
                        remove = Some(index);
                    }
                });
                ui.add_space(theme::space::XS);
            }
        });
    if let Some(index) = remove {
        font.custom_parameters.remove(index);
    }
    ui.add_space(theme::space::SM);
    let add = widgets::button(ui, t("Add parameter"), widgets::ButtonKind::Secondary);
    crate::ui::hits::record(ui, "fontinfo.parameter.add", add.rect);
    if add.clicked() {
        font.custom_parameters.push(CustomParameter {
            name: String::new(),
            value: String::new(),
        });
    }
}

fn notes_tab(ui: &mut Ui, font: &mut Font) {
    let response = ui.add(
        egui::TextEdit::multiline(&mut font.note)
            .desired_rows(12)
            .desired_width(f32::INFINITY)
            .font(theme::font(theme::type_scale::LABEL))
            .hint_text(t("Notes are stored in the document and never exported.")),
    );
    crate::ui::hits::record(ui, "fontinfo.notes", response.rect);
}
