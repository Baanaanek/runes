//! Guards for the v2 design system: the redesigned views must read spacing and
//! typography from `theme`, and menus must use the vector icon set rather than
//! default text buttons.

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

#[test]
fn menus_use_vector_icons_and_theme_width() {
    let source = source("src/app.rs");
    let start = source.find("pub fn show_menu").expect("show_menu exists");
    let end = source[start..]
        .find("fn menu_begin")
        .map(|offset| start + offset)
        .expect("menu helper follows show_menu");
    let menu = &source[start..end];

    assert_eq!(
        menu.matches("ui.menu_button(t(").count(),
        9,
        "all nine top-level menus use the themed menu button"
    );
    assert_eq!(
        menu.matches("menu_begin(ui);").count(),
        11,
        "all menus, the Import submenu and the canvas context menu get the shared width and spacing"
    );
    assert!(menu.contains("menu_icon_item(ui, Icon::"));
    assert!(
        !menu.contains("ui.button(t("),
        "menu commands must use the themed icon row"
    );
    assert!(
        !menu.contains("egui::Button::new(t("),
        "menu commands must not fall back to default buttons"
    );
}

#[test]
fn interactive_states_use_the_shared_theme() {
    let widgets = source("src/ui/widgets.rs");
    for state in ["response.hovered()", "response.has_focus()", "is_pointer_button_down_on()"] {
        assert!(widgets.contains(state), "shared widgets handle {state}");
    }
    assert!(widgets.contains("surface::selected()"));
    assert!(widgets.contains("surface::hover()"));

    let app = source("src/app.rs");
    assert!(app.contains("response.has_focus()"), "menu rows have a focus state");
    assert!(app.contains("surface::selected()"), "focused menu rows are filled");
    assert!(app.contains("theme::shadow::popup()"));
}

#[test]
fn header_controls_are_wired_to_the_theme() {
    let fontview = source("src/ui/fontview.rs");
    assert!(fontview.contains("fv-master-switch"));
    assert!(fontview.contains("doc.active_master"));

    let editview = source("src/ui/editview.rs");
    assert!(editview.contains("theme::Theme::default().edit_toolbar"));
    assert!(editview.contains("Radius::FULL"));
}
