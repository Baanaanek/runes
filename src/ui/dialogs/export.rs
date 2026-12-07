//! The font export dialog.

use super::*;

/// The export dialog: writes the font when confirmed.
pub(super) fn show(app: &mut RunesApp, ctx: &egui::Context, mut state: ExportFontState) {
    let mut open = true;
    let mut choice = None;
    egui::Window::new(t("Export OpenType"))
        .id(Id::new("export-font"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(500.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(window_frame())
        .order(egui::Order::Foreground)
        .show(ctx, |ui| match app.doc.as_ref() {
            Some(doc) => {
                choice = export_dialog(ui, doc, &mut state.request, app.workspace_lite());
            }
            None => {
                ui.label(t("No document"));
            }
        });
    if !open || choice == Some(false) {
        return;
    }
    if choice == Some(true) && app.export_font(state.request) {
        return;
    }
    app.modal = Modal::ExportFont(state);
}

/// Contents of the export window. Returns `true` to export and `false` to
/// cancel.
fn export_dialog(
    ui: &mut Ui,
    doc: &crate::document::Document,
    request: &mut Request,
    lite: bool,
) -> Option<bool> {
    let font = &doc.font;
    let masters = font.masters.len();
    let variable_available = !lite && font.has_variable_axes() && masters > 1;
    let family_available = !lite && masters + font.instances.len() > 1;
    if lite {
        request.scope = Scope::Master(doc.active_master);
        request.flavour = Flavour::Cff;
    }
    match request.scope {
        Scope::Variable if !variable_available => request.scope = Scope::Master(doc.active_master),
        Scope::Family if !family_available => request.scope = Scope::Master(doc.active_master),
        Scope::Master(index) => request.scope = Scope::Master(index.min(masters.saturating_sub(1))),
        Scope::Instance(index) if index >= font.instances.len() => {
            request.scope = Scope::Master(doc.active_master);
        }
        _ => {}
    }

    let (title, description) = match request.scope {
        Scope::Variable => (
            t("Variable TrueType"),
            t("The design space, its axes and named instances."),
        ),
        Scope::Family => (
            t("Font family"),
            t("One file for every style, saved to a folder."),
        ),
        _ => (
            t("Static font"),
            t("Outlines, metrics and names of one style."),
        ),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::space::LG;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, Radius::MD, ink::accent_soft());
        icons::paint(ui.painter(), rect, Icon::Export, ink::accent_deep(), 1.7);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(theme::font(theme::type_scale::LARGE))
                    .color(ink::text_strong()),
            );
            caption(ui, description, ink::muted());
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let topic = match request.scope {
                _ if lite => "Export a static font",
                Scope::Variable => "Export a variable font",
                _ => "Export a static TrueType or CFF font",
            };
            help_button(ui, help_guide(lite), topic);
        });
    });
    ui.add_space(theme::space::LG);

    if variable_available || family_available {
        ui.horizontal(|ui| {
            let single = matches!(request.scope, Scope::Master(_) | Scope::Instance(_));
            if variable_available
                && option(
                    ui,
                    t("Design space"),
                    request.scope == Scope::Variable,
                    "export.mode.variable",
                )
            {
                request.scope = Scope::Variable;
                request.flavour = Flavour::TrueType;
            }
            if option(ui, t("Single style"), single, "export.mode.static") && !single {
                request.scope = Scope::Master(doc.active_master);
            }
            if family_available
                && option(
                    ui,
                    t("Whole family"),
                    request.scope == Scope::Family,
                    "export.mode.family",
                )
            {
                request.scope = Scope::Family;
            }
        });
        ui.add_space(theme::space::LG);
    }

    widgets::section_label_icon(ui, Icon::FontFile, t("Outline format"));
    ui.horizontal(|ui| {
        if !lite
            && option(
                ui,
                t("TrueType"),
                request.flavour == Flavour::TrueType,
                "export.format.ttf",
            )
        {
            request.flavour = Flavour::TrueType;
        }
        if option(
            ui,
            t("OpenType CFF"),
            request.flavour == Flavour::Cff,
            "export.format.cff",
        ) {
            request.flavour = Flavour::Cff;
            // Variable fonts are always TrueType.
            if request.scope == Scope::Variable {
                request.scope = Scope::Master(doc.active_master);
            }
        }
        caption(
            ui,
            match request.flavour {
                Flavour::TrueType => t("Quadratic TrueType outlines."),
                Flavour::Cff => t("The original cubic curves."),
            },
            ink::faint(),
        );
    });
    ui.add_space(theme::space::MD);

    widgets::section_label_icon(ui, Icon::Export, t("File type"));
    ui.horizontal(|ui| {
        for container in Container::ALL {
            let (label, hit) = match container {
                Container::Desktop => (request.flavour.extension().to_uppercase(), "desktop"),
                Container::Woff2 => ("WOFF2".to_string(), "woff2"),
                Container::Woff => ("WOFF".to_string(), "woff"),
            };
            let active = request.container == container;
            if option(ui, &label, active, &format!("export.container.{hit}")) {
                request.container = container;
            }
        }
        caption(
            ui,
            match request.container {
                Container::Desktop => t("For installing and for other programs."),
                Container::Woff2 => t("Compressed for websites."),
                Container::Woff => t("For very old browsers."),
            },
            ink::faint(),
        );
    });
    ui.add_space(theme::space::MD);

    if matches!(request.scope, Scope::Master(_) | Scope::Instance(_)) && !lite {
        widgets::section_label_icon(ui, Icon::Master, t("Style"));
        let label = |scope: Scope| match scope {
            Scope::Instance(index) => {
                format!(
                    "{} · {:.0}",
                    font.instances[index].name, font.instances[index].weight
                )
            }
            Scope::Master(index) => {
                let master = font.master_at(index);
                format!("{} · {:.0}", master.name, master.weight)
            }
            _ => String::new(),
        };
        let combo = egui::ComboBox::from_id_salt("export-master")
            .selected_text(label(request.scope))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                caption(ui, t("Masters"), ink::faint());
                for index in 0..masters {
                    let scope = Scope::Master(index);
                    ui.selectable_value(&mut request.scope, scope, label(scope));
                }
                if !font.instances.is_empty() {
                    caption(ui, t("Instances"), ink::faint());
                }
                for index in 0..font.instances.len() {
                    let scope = Scope::Instance(index);
                    ui.selectable_value(&mut request.scope, scope, label(scope));
                }
            });
        crate::ui::hits::record(ui, "export.master", combo.response.rect);
        ui.add_space(theme::space::MD);
    }

    egui::Frame::new()
        .fill(surface::panel())
        .stroke(Stroke::new(1.0_f32, surface::border_soft()))
        .corner_radius(Radius::MD)
        .inner_margin(Margin::same(theme::space::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let files = request.file_count(font);
            let name = match request.scope {
                Scope::Family => tr!("{} files", files),
                _ => format!("{}.{}", request.stem(font), request.extension()),
            };
            ui.label(
                egui::RichText::new(name)
                    .font(theme::font_mono(theme::type_scale::CAPTION))
                    .color(ink::text()),
            );
            if request.scope == Scope::Variable {
                export_axes(ui, font);
            }
            caption(
                ui,
                &tr!(
                    "{} glyphs · {} units per em",
                    font.runes.iter().filter(|rune| rune.export).count() + 1,
                    font.units_per_em.round() as i64
                ),
                ink::faint(),
            );
        });
    ui.add_space(theme::space::MD);
    ui.label(
        egui::RichText::new(if request.scope == Scope::Variable {
            t("Intermediate and alternate layers, anchors and kerning are included. The masters have to be compatible.")
        } else {
            t("Masks are resolved. Features, kerning, anchors, hints and color layers are included.")
        })
        .font(theme::font(theme::type_scale::MICRO))
        .color(ink::faint()),
    );
    ui.add_space(theme::space::XL);
    widgets::hairline(ui);
    ui.add_space(theme::space::SM);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let label = match request.scope {
            Scope::Family => t("Export family…").to_string(),
            Scope::Variable => t("Export variable font…").to_string(),
            _ => tr!("Export {}…", request.extension().to_uppercase()),
        };
        let button = widgets::button(ui, &label, widgets::ButtonKind::Primary);
        crate::ui::hits::record(ui, "export.ttf", button.rect);
        let cancel = widgets::button(ui, t("Cancel"), widgets::ButtonKind::Secondary);
        if button.clicked() {
            Some(true)
        } else if cancel.clicked() {
            Some(false)
        } else {
            None
        }
    })
    .inner
}

/// The axes with the range they will have in the exported font.
fn export_axes(ui: &mut Ui, font: &Font) {
    match font.design_space() {
        Ok(space) => {
            for axis in &space.axes {
                caption(
                    ui,
                    &tr!(
                        "{} · {} to {}, default {}",
                        axis.tag_text(),
                        widgets::format_number(axis.min),
                        widgets::format_number(axis.max),
                        widgets::format_number(axis.default)
                    ),
                    ink::muted(),
                );
            }
        }
        Err(error) => caption(ui, &error, ink::node_corner()),
    }
}
