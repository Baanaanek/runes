//! Guard for the v2 design system: the redesigned views must read spacing and
//! typography from `theme` instead of literal numbers.
//!
//! This is a lint over the whole source, not a check of one code path: no
//! rendered frame can tell a token from the same number typed in by hand.
//! What the menus, icons and states look like is tested on real frames in
//! `src/interaction_tests.rs`.

use std::fs;
use std::path::PathBuf;

fn source(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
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
    for path in views {
        let source = source(path);
        for prefix in numeric_prefixes {
            assert!(
                numeric_argument(&source, prefix).is_none(),
                "{path} hardcodes a layout value in {prefix}: {:?}",
                numeric_argument(&source, prefix)
            );
        }
    }
}

