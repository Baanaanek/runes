//! Guard for the v2 design system: the redesigned views must read spacing and
//! typography from `theme` instead of literal numbers.
//!
//! This is a lint over the whole source, not a check of one code path: no
//! rendered frame can tell a token from the same number typed in by hand.
//! What the menus, icons and states look like is tested on real frames in
//! `src/interaction_tests/`.

use std::fs;
use std::path::PathBuf;

/// A view's file and the files of its child modules (`src/app.rs` and
/// everything below `src/app/`), so splitting a view keeps it linted.
fn view_sources(path: &str) -> Vec<(PathBuf, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join(path)];
    let mut folders = vec![root.join(path.trim_end_matches(".rs"))];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap().path();
            if entry.is_dir() {
                folders.push(entry);
            } else if entry.extension().is_some_and(|extension| extension == "rs") {
                files.push(entry);
            }
        }
    }
    files
        .into_iter()
        .map(|file| {
            let source = fs::read_to_string(&file)
                .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            (file, source)
        })
        .collect()
}

fn numeric_argument(source: &str, prefix: &str) -> Option<String> {
    for line in source.lines() {
        let Some(start) = line.find(prefix) else {
            continue;
        };
        let rest = &line[start + prefix.len()..];
        if rest.starts_with(|c: char| c.is_ascii_digit()) {
            return Some(line.trim().to_string());
        }
    }
    None
}

#[test]
fn redesigned_views_use_central_spacing_and_type_tokens() {
    let views = [
        "src/ui/editview.rs",
        "src/ui/kerning.rs",
        "src/ui/ligatures.rs",
        "src/ui/dialogs.rs",
        "src/ui/fontview.rs",
        "src/ui/inspector.rs",
        "src/ui/start.rs",
        "src/ui/widgets.rs",
        "src/app.rs",
    ];
    let numeric_prefixes = [
        "add_space(",
        "Margin::same(",
        "Margin::symmetric(",
        "CornerRadius::same(",
        "FontId::proportional(",
        "FontId::monospace(",
        "button_padding = Vec2::new(",
        "item_spacing = egui::vec2(",
    ];
    for (file, source) in views.into_iter().flat_map(view_sources) {
        for prefix in numeric_prefixes {
            assert!(
                numeric_argument(&source, prefix).is_none(),
                "{} hardcodes a layout value in {prefix}: {:?}",
                file.display(),
                numeric_argument(&source, prefix)
            );
        }
    }
}

/// Roadmap 33: button and selection fills read their green from `theme`.
/// A colour written as numbers in a view is a second source of truth that
/// the palettes (light, dark, contrast tests) never see. Colours parsed from
/// the user's own input (`from_rgb(red, green, blue)`) are data, not design.
#[test]
fn views_take_their_colours_from_the_theme() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut views: Vec<String> = [
        "src/app.rs",
        "src/icons.rs",
        "src/render.rs",
        "src/ui/mod.rs",
    ]
    .map(String::from)
    .to_vec();
    // Every view below `src/ui/`, with its child modules.
    for entry in fs::read_dir(root.join("src/ui")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "rs") {
            views.push(format!(
                "src/ui/{}",
                path.file_name().unwrap().to_string_lossy()
            ));
        }
    }
    assert!(views.len() > 10);
    for (file, source) in views.iter().flat_map(|view| view_sources(view)) {
        for (number, line) in source.lines().enumerate() {
            for prefix in [
                "Color32::from_rgb(",
                "Color32::from_rgba_unmultiplied(",
                "Color32::from_rgba_premultiplied(",
            ] {
                let Some(start) = line.find(prefix) else {
                    continue;
                };
                let rest = &line[start + prefix.len()..];
                assert!(
                    !rest.trim_start().starts_with(|c: char| c.is_ascii_digit()),
                    "{}:{} spells out a colour instead of using a theme token: {}",
                    file.display(),
                    number + 1,
                    line.trim()
                );
            }
        }
    }
}
