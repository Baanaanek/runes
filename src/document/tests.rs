use super::*;
use crate::demo::build_demo_font;
use crate::model::{Affine, Component, Hint, HintAxis, Node};

#[test]
fn hints_and_color_layers_are_undoable_and_validated() {
    let mut doc = Document::new(build_demo_font());
    let rune = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(rune).unwrap();
    assert!(!doc.add_hint(rune, layer, Hint::new(HintAxis::Vertical, f64::NAN, 50.0)));
    assert!(!doc.add_hint(
        rune,
        layer,
        Hint {
            axis: HintAxis::Vertical,
            position: 50.0,
            width: -1.0
        }
    ));
    assert!(doc.add_hint(rune, layer, Hint::new(HintAxis::Vertical, 50.0, 82.0)));
    assert_eq!(doc.layer(rune, layer).unwrap().hints.len(), 1);
    assert!(doc.update_hint(rune, layer, 0, Hint::new(HintAxis::Vertical, 60.0, 82.0)));
    assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 60.0);
    assert!(doc.undo());
    assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 50.0);
    assert!(doc.redo());
    assert_eq!(doc.layer(rune, layer).unwrap().hints[0].position, 60.0);
    assert!(doc.remove_hint(rune, layer, 0));
    assert!(doc.layer(rune, layer).unwrap().hints.is_empty());

    let color = doc.add_color_layer(rune).expect("color layer");
    assert_eq!(doc.layer(rune, color).unwrap().kind, LayerKind::Color);
    assert!(!doc.set_layer_color(rune, color, "green"));
    assert!(doc.set_layer_color(rune, color, "#E04B4B"));
    assert_eq!(
        doc.layer(rune, color).unwrap().color.as_deref(),
        Some("#E04B4B")
    );
    assert!(doc.undo());
    assert_eq!(
        doc.layer(rune, color).unwrap().color.as_deref(),
        Some("#1ab84e")
    );
}

#[test]
fn replacing_a_plugin_font_is_safe_and_undoable() {
    let mut doc = Document::new(build_demo_font());
    let old = doc.font.clone();
    let mut empty = old.clone();
    empty.masters.clear();
    assert!(!doc.replace_font(empty));
    let mut changed = old.clone();
    changed.family_name = "Plugin Sans".to_string();
    assert!(doc.replace_font(changed.clone()));
    assert_eq!(doc.font.family_name, "Plugin Sans");
    assert!(doc.undo());
    assert_eq!(doc.font, old);
    assert!(!doc.replace_font(doc.font.clone()));
}

#[test]
fn undo_redo_restores_font() {
    let mut doc = Document::new(build_demo_font());
    let count = doc.font.runes.len();
    doc.add_rune("test", Some(0xE000));
    assert_eq!(doc.font.runes.len(), count + 1);
    assert!(doc.undo());
    assert_eq!(doc.font.runes.len(), count);
    assert!(doc.redo());
    assert_eq!(doc.font.runes.len(), count + 1);
}

#[test]
fn adding_a_rune_assigns_unicode_metadata() {
    let mut doc = Document::new(build_demo_font());
    let vietnamese = doc.add_rune("vietnamese", Some(0x1EAD));
    let rune = doc.rune(vietnamese).unwrap();
    assert_eq!(rune.category, crate::model::Category::Letter);
    assert_eq!(rune.script, "Latin");

    let mark = doc.add_rune("acutecomb", Some(0x0301));
    let rune = doc.rune(mark).unwrap();
    assert_eq!(rune.category, crate::model::Category::Mark);
    assert!(rune.script.is_empty(), "shared marks have no script");

    let custom = doc.add_rune("custom", None);
    let rune = doc.rune(custom).unwrap();
    assert_eq!(rune.category, crate::model::Category::Other);
    assert_eq!(rune.script, "Custom");
}

#[test]
fn duplicate_rune_is_unencoded() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.font.runes[0].id;
    let new_id = doc.duplicate_rune(id).unwrap();
    let copy = doc.rune(new_id).unwrap();
    assert!(copy.unicode.is_none());
    assert!(copy.name.contains(".001"));
}

#[test]
fn copy_paste_renames() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("H");
    let copied = vec![doc.rune(id).unwrap().clone()];
    let pasted = doc.paste_runes(&copied);
    assert_eq!(pasted.len(), 1);
    assert_ne!(doc.rune(pasted[0]).unwrap().name, "H");
}

#[test]
fn rect_and_ellipse_are_added() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.font.runes[0].id;
    let layer = doc.active_layer_id(id).unwrap();
    doc.add_rectangle(id, layer, 0.0, 0.0, 100.0, 100.0);
    doc.add_ellipse(id, layer, 200.0, 200.0, 50.0, 50.0);
    assert_eq!(doc.layer(id, layer).unwrap().shapes.len(), 2);
}

#[test]
fn create_component_moves_paths_into_a_base_rune() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("n");
    let layer_id = doc.active_layer_id(id).unwrap();
    let before = match &doc.layer(id, layer_id).unwrap().shapes[0] {
        Shape::Path { path } => path.nodes.clone(),
        _ => panic!("expected a path"),
    };
    let rune_count = doc.font.runes.len();

    let (base, moved) = doc
        .create_component_from_selection(id, layer_id, &[(0, 0)])
        .unwrap();
    assert_eq!(moved, 1);
    assert_eq!(base, "n.part");
    assert_eq!(doc.font.runes.len(), rune_count + 1);
    let parent_layer = doc.layer(id, layer_id).unwrap();
    assert_eq!(parent_layer.shapes.len(), 1);
    let Shape::Component { component } = &parent_layer.shapes[0] else {
        panic!("selected path should become a component");
    };
    assert_eq!(component.base, base);
    assert!(component.transform.is_identity());

    let base_rune = doc.font.rune_by_name(&base).unwrap();
    assert!(!base_rune.export);
    let base_layer = base_rune.master_layer(0).unwrap();
    let Shape::Path { path } = &base_layer.shapes[0] else {
        panic!("base rune should contain the path");
    };
    assert_eq!(path.nodes, before);
    assert!(doc.dirty);

    assert!(doc.undo());
    assert!(doc.font.rune_by_name(&base).is_none());
    assert!(matches!(
        doc.layer(id, layer_id).unwrap().shapes[0],
        Shape::Path { .. }
    ));
    assert!(doc.redo());
    assert!(matches!(
        doc.layer(id, layer_id).unwrap().shapes[0],
        Shape::Component { .. }
    ));
}

#[test]
fn create_component_groups_multiple_paths_at_the_first_slot() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("H");
    let layer_id = doc.active_layer_id(id).unwrap();
    assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 3);

    let (base, moved) = doc
        .create_component_from_selection(id, layer_id, &[(0, 0), (2, 0)])
        .unwrap();
    assert_eq!(moved, 2);
    let layer = doc.layer(id, layer_id).unwrap();
    assert_eq!(layer.shapes.len(), 2);
    assert!(matches!(layer.shapes[0], Shape::Component { .. }));
    assert!(matches!(layer.shapes[1], Shape::Path { .. }));
    let base_rune = doc.font.rune_by_name(&base).unwrap();
    assert_eq!(base_rune.master_layer(0).unwrap().shapes.len(), 2);
}

#[test]
fn create_component_without_paths_is_a_clean_noop() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("colon");
    let layer_id = doc.active_layer_id(id).unwrap();
    assert!(doc
        .create_component_from_selection(id, layer_id, &[])
        .is_none());
    let rune_count = doc.font.runes.len();
    let undo_before = doc.undo.len();
    assert!(doc
        .create_component_from_selection(id, layer_id, &[(0, 0)])
        .is_none());
    assert_eq!(doc.font.runes.len(), rune_count);
    assert_eq!(doc.undo.len(), undo_before);
    assert!(!doc.dirty);
}

#[test]
fn component_semantics_are_undoable_and_roundtrip_through_a_file() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("colon");
    let layer_id = doc.active_layer_id(id).unwrap();
    assert!(doc.set_component_semantics(
        id,
        layer_id,
        0,
        crate::model::ComponentSemantic::Corner,
        "corner",
        "top",
    ));
    let component = |doc: &Document| {
        let Shape::Component { component } = &doc.layer(id, layer_id).unwrap().shapes[0] else {
            panic!("colon starts with a component");
        };
        component.clone()
    };
    assert_eq!(
        component(&doc).semantic,
        crate::model::ComponentSemantic::Corner
    );
    assert_eq!(component(&doc).anchor, "corner");
    assert_eq!(component(&doc).parent_anchor, "top");
    assert!(!doc.set_component_semantics(
        id,
        layer_id,
        0,
        crate::model::ComponentSemantic::Corner,
        "corner",
        "top",
    ));

    assert!(doc.undo());
    assert_eq!(
        component(&doc).semantic,
        crate::model::ComponentSemantic::Plain
    );
    assert!(doc.redo());

    let dir = std::env::temp_dir().join("runes-component-semantics");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Semantics.runes");
    doc.save_as(&path).unwrap();
    let reopened = Document::open(&path).unwrap();
    let rune = reopened.font.rune_by_name("colon").unwrap();
    let layer = rune.master_layer(reopened.active_master).unwrap();
    let Shape::Component { component } = &layer.shapes[0] else {
        panic!("component missing after reload");
    };
    assert_eq!(component.semantic, crate::model::ComponentSemantic::Corner);
    assert_eq!(component.anchor, "corner");
    assert_eq!(component.parent_anchor, "top");

    // A project written before the semantic fields existed must load as
    // plain components instead of failing.
    fn strip_semantics(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("semantic");
                map.remove("anchor");
                map.remove("parentAnchor");
                for value in map.values_mut() {
                    strip_semantics(value);
                }
            }
            serde_json::Value::Array(values) => {
                for value in values {
                    strip_semantics(value);
                }
            }
            _ => {}
        }
    }
    let text = std::fs::read_to_string(&path).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    strip_semantics(&mut value);
    let legacy_path = dir.join("Legacy.runes");
    std::fs::write(&legacy_path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
    let legacy = Document::open(&legacy_path).unwrap();
    let rune = legacy.font.rune_by_name("colon").unwrap();
    let layer = rune.master_layer(legacy.active_master).unwrap();
    let Shape::Component { component } = &layer.shapes[0] else {
        panic!("legacy component missing");
    };
    assert_eq!(component.semantic, crate::model::ComponentSemantic::Plain);
    assert!(component.anchor.is_empty());
    assert!(component.parent_anchor.is_empty());

    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(legacy_path);
}

#[test]
fn decompose_resolves_cap_components_without_distortion() {
    let mut font = Font::new("Cap Test");
    let mut base = Rune::new(font.take_id(), "cap", None);
    let mut base_layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
    base_layer.shapes = vec![Shape::Path {
        path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
    }];
    base_layer.anchors.push(Anchor {
        name: "cap".to_string(),
        pos: P::new(50.0, 50.0),
    });
    base.layers.push(base_layer);
    font.runes.push(base);

    let mut rune = Rune::new(font.take_id(), "capped", None);
    let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
    layer.shapes = vec![Shape::Component {
        component: Component {
            base: "cap".to_string(),
            transform: Affine::scale(2.0, 1.0),
            semantic: crate::model::ComponentSemantic::Cap,
            anchor: "cap".to_string(),
            ..Component::default()
        },
    }];
    rune.layers.push(layer);
    let rune_id = rune.id;
    let layer_id = rune.layers[0].id;
    font.runes.push(rune);

    let mut doc = Document::new(font);
    assert_eq!(doc.decompose_components(rune_id, layer_id), 1);
    let Shape::Path { path } = &doc.layer(rune_id, layer_id).unwrap().shapes[0] else {
        panic!("cap component should decompose into a path");
    };
    let (min, max) = path.bbox().unwrap();
    let width = max.x - min.x;
    let height = max.y - min.y;
    assert!(
        (width - height).abs() < 0.01,
        "cap decomposed with distortion: {width} x {height}"
    );
}

#[test]
fn decompose_expands_components_in_place() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.rune_by_name_id("colon");
    let layer_id = doc.active_layer_id(id).unwrap();
    assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 2);

    assert_eq!(doc.decompose_components(id, layer_id), 2);
    let layer = doc.layer(id, layer_id).unwrap();
    assert_eq!(layer.shapes.len(), 2);
    let mut positions = Vec::new();
    for shape in &layer.shapes {
        let Shape::Path { path } = shape else {
            panic!("component should become a path");
        };
        positions.push(path.nodes[0].pos);
    }
    assert_eq!(positions[0], P::new(60.0, 0.0));
    assert_eq!(positions[1], P::new(60.0, 260.0));
    assert!(doc.dirty);

    assert!(doc.undo());
    assert!(matches!(
        doc.layer(id, layer_id).unwrap().shapes[0],
        Shape::Component { .. }
    ));
    assert!(doc.redo());
    assert!(matches!(
        doc.layer(id, layer_id).unwrap().shapes[0],
        Shape::Path { .. }
    ));
}

#[test]
fn decompose_nested_components_composes_transforms() {
    let mut font = build_demo_font();
    let mut rune = Rune::new(font.take_id(), "nested", None);
    let layer_id = font.take_id();
    let mut layer = Layer::new_master(layer_id, &font.masters[0].name, 0, 500.0);
    layer.shapes = vec![Shape::Component {
        component: Component {
            base: "period".to_string(),
            transform: Affine::translate(0.0, 260.0),
            ..Component::default()
        },
    }];
    rune.layers.push(layer);
    font.runes.push(rune);

    let mut outer = Layer::new_master(font.take_id(), "Regular", 0, 500.0);
    outer.shapes = vec![Shape::Component {
        component: Component {
            base: "nested".to_string(),
            transform: Affine::translate(100.0, 0.0),
            ..Component::default()
        },
    }];
    let paths = font.component_paths(&outer, 0, 0).unwrap();
    assert_eq!(paths.len(), 1);
    let (min, max) = paths[0].bbox().unwrap();
    assert_eq!(min, P::new(160.0, 260.0));
    assert_eq!(max, P::new(242.0, 342.0));
}

#[test]
fn decompose_missing_base_is_a_clean_noop() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.add_rune("orphan", None);
    let layer_id = doc.active_layer_id(id).unwrap();
    {
        let layer = doc.layer_mut(id, layer_id).unwrap();
        layer.shapes = vec![
            Shape::Component {
                component: Component {
                    base: "does-not-exist".to_string(),
                    transform: Affine::IDENTITY,
                    ..Component::default()
                },
            },
            Shape::Path {
                path: RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(10.0, 0.0)], false),
            },
        ];
    }
    doc.save_as(&std::env::temp_dir().join("runes-orphan.runes"))
        .unwrap();
    let undo_before = doc.undo.len();
    assert_eq!(doc.decompose_components(id, layer_id), 0);
    assert_eq!(doc.undo.len(), undo_before);
    assert!(!doc.dirty);
    assert_eq!(doc.layer(id, layer_id).unwrap().shapes.len(), 2);
}

#[test]
fn save_and_reload() {
    let dir = std::env::temp_dir().join("runes-test-save");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Roundtrip.runes");
    let mut doc = Document::new(build_demo_font());
    doc.save_as(&path).unwrap();
    let reopened = Document::open(&path).unwrap();
    assert_eq!(reopened.font.runes.len(), doc.font.runes.len());
    assert_eq!(reopened.font.family_name, "Runes Test");
    let _ = std::fs::remove_file(path);
}

#[test]
fn complete_document_state_roundtrips_through_a_real_file() {
    let dir = std::env::temp_dir().join("runes-complete-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Complete.runes");
    let mut font = build_demo_font();
    font.family_name = "Roundtrip Sans".to_string();
    font.units_per_em = 2048.0;
    font.version_major = 2;
    font.version_minor = 3;
    font.copyright = "Copyright".to_string();
    font.designer = "Designer".to_string();
    font.designer_url = "https://example.test".to_string();
    font.license = "OFL".to_string();
    font.note = "Roundtrip note".to_string();
    font.creation_date = "2026-01-02".to_string();
    font.grid.spacing = 64.0;
    font.grid.subdivision = 8;
    font.custom_parameters.push(crate::model::CustomParameter {
        name: "vendorID".to_string(),
        value: "RNES".to_string(),
    });
    font.export_settings.family_name = "Export Sans".to_string();
    font.export_settings.style_name = "Book".to_string();
    font.export_settings.include_metadata = false;
    font.export_settings.decimals = 3;
    font.features.push(crate::model::FontFeature {
        tag: "liga".to_string(),
        code: "sub f i by fi;".to_string(),
    });
    let axis = font.add_custom_axis();
    font.axes.custom[axis].tag = "opsz".to_string();
    font.axes.custom[axis].name = "Optical size".to_string();
    font.axes.custom[axis].min = 8.0;
    font.axes.custom[axis].default = 12.0;
    font.axes.custom[axis].max = 144.0;
    font.masters[0].custom_axis_values[axis] = 12.0;
    let bold = font.duplicate_master(0).expect("second master");
    font.masters[bold].name = "Bold".to_string();
    font.masters[bold].weight = 700.0;
    font.masters[bold].ascender = 900.0;
    font.masters[bold].custom_axis_values[axis] = 72.0;
    let instance = font.add_instance();
    font.instances[instance].name = "Display".to_string();
    font.instances[instance].weight = 700.0;
    font.instances[instance].axes[axis] = 72.0;
    font.normalize_variable_space();

    let a_id = font.rune_by_name("A").expect("A").id;
    let color_id = font.take_id();
    let a = font.runes.iter_mut().find(|rune| rune.id == a_id).unwrap();
    a.unicode = Some(65);
    a.category = crate::model::Category::Letter;
    a.script = "Latin".to_string();
    a.sub_category = "Uppercase".to_string();
    a.export = false;
    a.color = crate::model::RuneColor::Blue;
    a.tags = vec!["display".to_string(), "caps".to_string()];
    a.note = "A note".to_string();
    a.production_name = "A.prod".to_string();
    a.left_group = "Left".to_string();
    a.right_group = "Right".to_string();
    a.width_key = "=H+20".to_string();
    a.lsb_key = "=H".to_string();
    a.locked = true;
    let layer = a.master_layer_mut(0).expect("A master layer");
    layer.name = "Display master".to_string();
    layer.width = 777.0;
    layer.lsb = 33.0;
    layer.visible = false;
    layer.locked = true;
    layer.mask = true;
    layer
        .hints
        .push(Hint::new(HintAxis::Horizontal, 700.0, 80.0));
    layer.guides.push(crate::model::Guide::vertical(10.0));
    layer.anchors.push(Anchor {
        name: "top".to_string(),
        pos: P::new(250.0, 700.0),
    });
    let mut background = crate::model::BackgroundImage::new("reference.png");
    background.x = 12.0;
    background.y = 34.0;
    background.scale = 2.0;
    background.opacity = 0.5;
    background.visible = false;
    layer.background = Some(background);

    let mut color_layer = Layer::new_master(color_id, "Fill", 0, 500.0);
    color_layer.kind = LayerKind::Color;
    color_layer.color = Some("#e04b4b".to_string());
    a.layers.push(color_layer);

    font.kerning.clear();
    font.kerning.push(KerningPair::glyph("A", "V", -80.0));
    font.kerning
        .push(KerningPair::group_pair("Left", "Right", -40.0));

    font.sync_sidebearings();
    let mut doc = Document::new(font.clone());
    doc.active_master = bold;
    doc.save_as(&path).expect("complete document saves");
    assert!(!doc.dirty);
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    assert!(doc.title().starts_with("Complete.runes"));
    assert!(!doc.title().contains('•'));

    let reopened = Document::open(&path).expect("complete document reopens");
    assert_eq!(reopened.font, font);
    assert_eq!(reopened.active_master, bold);
    assert_eq!(reopened.path.as_deref(), Some(path.as_path()));
    assert!(!reopened.dirty);
    let a = reopened.font.rune_by_name("A").unwrap();
    assert_eq!(a.tags, vec!["display", "caps"]);
    assert_eq!(a.width_key, "=H+20");
    assert_eq!(a.master_layer(0).unwrap().hints.len(), 1);
    assert_eq!(a.master_layer(0).unwrap().guides.len(), 1);
    assert_eq!(a.master_layer(0).unwrap().anchors[0].name, "top");
    assert!(a.master_layer(0).unwrap().background.is_some());
    assert!(a.layers.iter().any(|layer| layer.kind == LayerKind::Color));
    assert_eq!(reopened.font.kerning.len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn project_title_marks_unsaved_changes_and_uses_the_file_name() {
    let mut doc = Document::new(build_demo_font());
    assert_eq!(doc.title(), "Runes Test — Runes");
    doc.dirty = true;
    assert_eq!(doc.title(), "Runes Test • — Runes");
    doc.path = Some(PathBuf::from("C:/work/My Font.runes"));
    assert_eq!(doc.title(), "My Font.runes • — Runes");
}

#[test]
fn file_errors_cover_missing_damaged_wrong_and_future_files() {
    let dir = std::env::temp_dir().join("runes-file-errors");
    std::fs::create_dir_all(&dir).unwrap();
    let missing = dir.join("missing.runes");
    assert!(matches!(
        Document::open(&missing)
            .err()
            .expect("missing file error")
            .kind,
        FileErrorKind::Read
    ));

    let damaged = dir.join("damaged.runes");
    std::fs::write(&damaged, "{\"format\":\"runes-document").unwrap();
    assert!(matches!(
        Document::open(&damaged)
            .err()
            .expect("damaged file error")
            .kind,
        FileErrorKind::Damaged(_)
    ));

    let wrong = dir.join("wrong.runes");
    std::fs::write(&wrong, "{\"format\":\"other\",\"format_version\":4}").unwrap();
    assert!(matches!(
        Document::open(&wrong)
            .err()
            .expect("wrong format error")
            .kind,
        FileErrorKind::WrongFormat
    ));

    let future = dir.join("future.runes");
    std::fs::write(
        &future,
        "{\"format\":\"runes-document\",\"format_version\":99}",
    )
    .unwrap();
    let future_error = Document::open(&future).err().expect("future version error");
    assert!(matches!(
        future_error.kind,
        FileErrorKind::FutureVersion(99)
    ));
    assert!(future_error.message().contains("99"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_save_keeps_the_previous_path_and_dirty_state() {
    let dir = std::env::temp_dir().join("runes-save-failure");
    std::fs::create_dir_all(&dir).unwrap();
    let destination = dir.join("not-a-file");
    std::fs::create_dir_all(&destination).unwrap();
    let mut doc = Document::new(build_demo_font());
    doc.dirty = true;
    let error = doc.save_as(&destination).err().expect("write error");
    assert!(matches!(error.kind, FileErrorKind::Write));
    assert!(doc.path.is_none());
    assert!(doc.dirty);
    assert!(!destination.with_extension("runes.tmp").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_reported_without_panicking() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join("runes-unreadable");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("private.runes");
    let mut doc = Document::new(build_demo_font());
    doc.save_as(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let error = Document::open(&path).err().expect("unreadable file error");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(error.kind, FileErrorKind::Read));
    let _ = std::fs::remove_dir_all(dir);
}

impl Document {
    fn rune_by_name_id(&self, name: &str) -> u64 {
        self.font.rune_by_name(name).unwrap().id
    }
}
fn strip_mask_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("mask");
            for child in map.values_mut() {
                strip_mask_fields(child);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                strip_mask_fields(child);
            }
        }
        _ => {}
    }
}

#[test]
fn documents_without_mask_fields_load_and_save_again() {
    let dir = std::env::temp_dir().join("runes-mask-legacy");
    std::fs::create_dir_all(&dir).unwrap();
    let current = dir.join("current.runes");
    let mut doc = Document::new(build_demo_font());
    doc.save_as(&current).unwrap();

    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&current).unwrap()).unwrap();
    strip_mask_fields(&mut value);
    let old_path = dir.join("old.runes");
    std::fs::write(&old_path, serde_json::to_string_pretty(&value).unwrap()).unwrap();

    let mut opened = Document::open(&old_path).expect("old document loads");
    assert!(
        opened
            .font
            .runes
            .iter()
            .flat_map(|r| r.layers.iter())
            .all(|l| !l.mask),
        "missing mask fields default to false"
    );
    let resaved = dir.join("resaved.runes");
    opened.save_as(&resaved).expect("old document saves");
    let again = Document::open(&resaved).expect("resaved document loads");
    assert_eq!(again.font.runes.len(), opened.font.runes.len());
}

#[test]
fn boolean_paths_replace_shapes_and_restore_selection_on_undo() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
    doc.add_rectangle(rune_id, layer_id, 50.0, 50.0, 100.0, 100.0);
    let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
    let first = count - 2;
    let second = count - 1;
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(first, 0), (second, 2)],
    };
    let result = doc
        .boolean_paths(
            rune_id,
            layer_id,
            &[first, second],
            BooleanOp::Union,
            before.clone(),
        )
        .expect("valid boolean input");
    assert_eq!(result.len(), 1);
    assert_eq!(
        doc.layer(rune_id, layer_id).unwrap().shapes.len(),
        count - 1
    );
    assert!(doc.dirty);

    let after = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: result.iter().map(|index| (*index, 0)).collect(),
    };
    let restored = doc
        .undo_with_selection(Some(after.clone()))
        .expect("undo works")
        .expect("recorded selection");
    assert_eq!(restored, before);
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);

    let redone = doc.redo_with_selection(Some(before)).expect("redo works");
    assert_eq!(redone, Some(after));

    assert_eq!(
        doc.layer(rune_id, layer_id).unwrap().shapes.len(),
        count - 1
    );
}

#[test]
fn an_empty_boolean_result_can_be_undone_with_its_selection() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.rune_by_name("period").unwrap().id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
    doc.add_rectangle(rune_id, layer_id, -50.0, -50.0, 1000.0, 1200.0);
    let outer = doc.layer(rune_id, layer_id).unwrap().shapes.len() - 1;
    let selected = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(0, 0), (outer, 0)],
    };
    let result = doc
        .boolean_paths(
            rune_id,
            layer_id,
            &[0, outer],
            BooleanOp::Subtract,
            selected.clone(),
        )
        .expect("valid boolean input");
    assert!(result.is_empty());
    assert!(doc.layer(rune_id, layer_id).unwrap().shapes.is_empty());
    let restored = doc
        .undo_with_selection(Some(SelectionSnapshot {
            rune_id,
            layer_id,
            paths: vec![],
        }))
        .expect("undo works")
        .expect("selection restored");
    assert_eq!(restored, selected);
    assert_eq!(
        doc.layer(rune_id, layer_id).unwrap().shapes.len(),
        count + 1
    );
}

#[test]
fn fit_curve_commits_once_and_undo_restores_the_selection() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.rune_by_name_id("A");
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    let font_before = doc.font.clone();
    let selection = vec![(0, 0), (0, 1)];
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: selection.clone(),
    };

    let changed = doc.fit_curve(rune_id, layer_id, &selection, before.clone());
    assert_eq!(changed, 1);
    assert!(doc.dirty);
    match &doc.layer(rune_id, layer_id).unwrap().shapes[0] {
        Shape::Path { path } => {
            assert!(!path.nodes[0].hout.is_zero());
            assert!(!path.nodes[1].hin.is_zero());
            assert_eq!(
                path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
                match &font_before
                    .runes
                    .iter()
                    .find(|r| r.id == rune_id)
                    .unwrap()
                    .master_layer(0)
                    .unwrap()
                    .shapes[0]
                {
                    Shape::Path { path } =>
                        path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
                    _ => panic!("expected a path"),
                },
                "positions are preserved"
            );
        }
        _ => panic!("expected a path"),
    }

    let restored = doc
        .undo_with_selection(Some(SelectionSnapshot {
            rune_id,
            layer_id,
            paths: selection.clone(),
        }))
        .expect("undo works")
        .expect("recorded selection");
    assert_eq!(restored, before);
    assert_eq!(doc.font, font_before);
}

#[test]
fn fit_curve_noop_keeps_the_history_clean() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    if let Some(layer) = doc.layer_mut(rune_id, layer_id) {
        layer.shapes.push(Shape::Path {
            path: RPath::new(
                vec![
                    Node::corner(0.0, 0.0),
                    Node::corner(50.0, 0.0),
                    Node::corner(100.0, 0.0),
                ],
                false,
            ),
        });
    }
    doc.dirty = false;
    let font_before = doc.font.clone();
    let undo_before = doc.undo.len();
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(0, 0), (0, 1), (0, 2)],
    };
    let selection = before.paths.clone();
    assert_eq!(doc.fit_curve(rune_id, layer_id, &selection, before), 0);
    assert_eq!(doc.font, font_before);
    assert!(!doc.dirty);
    assert_eq!(doc.undo.len(), undo_before);
}

#[test]
fn reverse_direction_reverses_selected_contours_once_and_undo_restores_selection() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.rune_by_name_id("A");
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    let font_before = doc.font.clone();
    let (outer_nodes, counter_nodes) = match &doc.layer(rune_id, layer_id).unwrap().shapes[..] {
        [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
            (outer.nodes.len(), counter.nodes.len())
        }
        _ => panic!("demo A has an outline and a counter"),
    };
    let mut selection: Vec<(usize, usize)> = (0..outer_nodes).map(|node| (0, node)).collect();
    selection.extend((0..counter_nodes).map(|node| (1, node)));
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: selection.clone(),
    };
    let areas_before: Vec<f64> = match &doc.layer(rune_id, layer_id).unwrap().shapes[..] {
        [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
            vec![outer.signed_area(), counter.signed_area()]
        }
        _ => panic!("demo A has an outline and a counter"),
    };
    let start = match &doc.layer(rune_id, layer_id).unwrap().shapes[0] {
        Shape::Path { path } => path.nodes[0].pos,
        _ => panic!("outer path"),
    };
    let undo_before = doc.undo.len();

    let (count, new_selection) = doc
        .reverse_path_directions(rune_id, layer_id, &selection, before.clone())
        .expect("both contours reverse");
    assert_eq!(count, 2);
    assert_eq!(doc.undo.len(), undo_before + 1, "one history entry");
    assert!(doc.dirty);
    let font_after = doc.font.clone();
    let layer = doc.layer(rune_id, layer_id).unwrap();
    match &layer.shapes[..] {
        [Shape::Path { path: outer }, Shape::Path { path: counter }, ..] => {
            assert!(outer.closed && counter.closed);
            assert_eq!(outer.nodes.len(), outer_nodes);
            assert_eq!(counter.nodes.len(), counter_nodes);
            assert_eq!(outer.nodes[0].pos, start, "the start node stays put");
            assert!(outer.signed_area() * areas_before[0] < 0.0);
            assert!(counter.signed_area() * areas_before[1] < 0.0);
            assert!(
                outer.signed_area() * counter.signed_area() < 0.0,
                "outline and counter keep their relative orientation"
            );
        }
        _ => panic!("both contours remain paths"),
    }
    let mut expected = vec![(0, 0)];
    expected.extend((1..outer_nodes).rev().map(|node| (0, node)));
    expected.push((1, 0));
    expected.extend((1..counter_nodes).rev().map(|node| (1, node)));
    assert_eq!(new_selection, expected, "the same nodes stay selected");

    let restored = doc
        .undo_with_selection(Some(SelectionSnapshot {
            rune_id,
            layer_id,
            paths: new_selection.clone(),
        }))
        .expect("undo works")
        .expect("recorded selection");
    assert_eq!(restored, before);
    assert_eq!(doc.font, font_before);

    let redone = doc
        .redo_with_selection(Some(before.clone()))
        .expect("redo works")
        .expect("recorded selection");
    assert_eq!(redone.paths, new_selection);
    assert_eq!(doc.font, font_after);
}

#[test]
fn reverse_direction_noop_keeps_history_and_dirty_clean() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    if let Some(layer) = doc.layer_mut(rune_id, layer_id) {
        layer.shapes.push(Shape::Path {
            path: RPath::new(vec![Node::corner(0.0, 0.0)], false),
        });
    }
    doc.dirty = false;
    let font_before = doc.font.clone();
    let undo_before = doc.undo.len();
    let index = doc.layer(rune_id, layer_id).unwrap().shapes.len() - 1;
    let selection = vec![(index, 0)];
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: selection.clone(),
    };
    assert!(doc
        .reverse_path_directions(rune_id, layer_id, &selection, before.clone())
        .is_none());
    assert_eq!(doc.font, font_before);
    assert!(!doc.dirty);
    assert_eq!(doc.undo.len(), undo_before);

    let empty = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: Vec::new(),
    };
    assert!(doc
        .reverse_path_directions(rune_id, layer_id, &[], empty)
        .is_none());
    assert_eq!(doc.font, font_before);
    assert_eq!(doc.undo.len(), undo_before);
}

#[test]
fn remove_overlap_merges_only_interacting_paths_and_undo_restores_selection() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
    doc.add_rectangle(rune_id, layer_id, 50.0, 50.0, 100.0, 100.0);
    doc.add_rectangle(rune_id, layer_id, 500.0, 0.0, 40.0, 40.0);
    let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
    let isolated = count - 1;
    let isolated_shape = doc.layer(rune_id, layer_id).unwrap().shapes[isolated].clone();
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(0, 0), (1, 0), (isolated, 0)],
    };

    let result = doc
        .remove_overlap(rune_id, layer_id, &[0, 1, isolated], before.clone())
        .expect("overlapping paths are cleaned");
    let layer = doc.layer(rune_id, layer_id).unwrap();
    assert_eq!(layer.shapes.len(), count - 1, "two paths become one");
    assert_eq!(result.len(), 1);
    match &layer.shapes[result[0]] {
        Shape::Path { path } => {
            let (min, max) = path.bbox().unwrap();
            assert_eq!((min.x, min.y), (0.0, 0.0));
            assert_eq!((max.x, max.y), (150.0, 150.0));
        }
        _ => panic!("the result is a path"),
    }
    assert_eq!(
        layer.shapes.last(),
        Some(&isolated_shape),
        "a path without overlaps keeps its nodes exactly"
    );
    assert!(doc.dirty);

    let after = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: result.iter().map(|index| (*index, 0)).collect(),
    };
    let restored = doc
        .undo_with_selection(Some(after))
        .expect("undo works")
        .expect("recorded selection");
    assert_eq!(restored, before);
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);
}

#[test]
fn remove_overlap_preserves_counters_and_can_be_undone() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
    doc.add_rectangle(rune_id, layer_id, 25.0, 25.0, 50.0, 50.0);
    if let Some(Shape::Path { path }) = doc.layer_mut(rune_id, layer_id).unwrap().shapes.get_mut(1)
    {
        path.reverse();
    }
    let count = doc.layer(rune_id, layer_id).unwrap().shapes.len();
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(0, 0), (1, 0)],
    };

    let result = doc
        .remove_overlap(rune_id, layer_id, &[], before.clone())
        .expect("the whole layer is cleaned without a selection");
    assert_eq!(result.len(), 2, "outer plus counter");
    let layer = doc.layer(rune_id, layer_id).unwrap();
    let net: f64 = result
        .iter()
        .filter_map(|index| match layer.shapes.get(*index) {
            Some(Shape::Path { path }) => Some(path.signed_area()),
            _ => None,
        })
        .sum::<f64>()
        .abs();
    assert!((net - 7500.0).abs() < 1.0, "counter stays empty: {net}");

    let restored = doc
        .undo_with_selection(None)
        .expect("undo works")
        .expect("recorded selection");
    assert_eq!(restored, before);
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().shapes.len(), count);
}

#[test]
fn remove_overlap_without_overlaps_leaves_the_document_clean() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    doc.add_rectangle(rune_id, layer_id, 0.0, 0.0, 100.0, 100.0);
    doc.add_rectangle(rune_id, layer_id, 300.0, 0.0, 100.0, 100.0);
    let font_before = doc.font.clone();
    doc.dirty = false;
    let before = SelectionSnapshot {
        rune_id,
        layer_id,
        paths: vec![(0, 0)],
    };
    assert!(doc.remove_overlap(rune_id, layer_id, &[], before).is_none());
    assert_eq!(doc.font, font_before, "nothing changed");
    assert!(!doc.dirty, "nothing to merge means no history step");
}

#[test]
fn kerning_edits_are_undo_steps_and_persist() {
    let mut doc = Document::new(build_demo_font());
    let left_id = doc.font.rune_by_name("T").unwrap().id;
    let right_id = doc.font.rune_by_name("o").unwrap().id;
    let before = doc.font.kerning.clone();

    assert!(doc.set_kerning_entry(KerningPair::glyph("T", "o", -75.0)));
    assert_eq!(doc.font.kerning_value("T", "o"), -75.0);
    assert!(doc.dirty);
    assert!(!doc.set_kerning_entry(KerningPair::glyph("T", "o", -75.0)));
    assert!(doc.undo());
    assert_eq!(doc.font.kerning, before);

    assert!(doc.set_rune_groups(left_id, "Round", ""));
    assert!(doc.set_rune_groups(right_id, "", "Round"));
    assert_eq!(
        doc.font
            .runes
            .iter()
            .find(|r| r.id == left_id)
            .unwrap()
            .left_group,
        "Round"
    );
    assert!(doc.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0)));
    assert_eq!(
        doc.font.kerning_value("T", "o"),
        -60.0,
        "the demo exception still wins over the group"
    );
    assert!(doc.set_kerning_entry(KerningPair::glyph("T", "o", 0.0)));
    assert_eq!(
        doc.font.kerning_value("T", "o"),
        0.0,
        "zero is a real exception while a group pair applies"
    );
    let exception = doc
        .font
        .kerning
        .iter()
        .position(|pair| pair.left == "T" && pair.right == "o")
        .unwrap();
    assert!(doc.remove_kerning_entry(exception));
    assert_eq!(doc.font.kerning_value("T", "o"), -40.0);

    let group_index = doc
        .font
        .kerning
        .iter()
        .position(|pair| pair.is_group())
        .unwrap();
    assert!(doc.remove_kerning_entry(group_index));
    assert!(doc.font.kerning.iter().all(|pair| !pair.is_group()));
    assert!(doc.undo());
    assert_eq!(doc.font.kerning_value("T", "o"), -40.0);

    let json = serde_json::to_string(&doc.font).unwrap();
    let font: Font = serde_json::from_str(&json).unwrap();
    assert!(font.kerning.iter().any(|pair| pair.is_group()));
    assert_eq!(font.kerning_value("T", "o"), -40.0);
}

#[test]
fn guides_add_move_lock_remove_and_persist() {
    let mut doc = Document::new(build_demo_font());
    let rune_id = doc.font.runes[0].id;
    let layer_id = doc.active_layer_id(rune_id).unwrap();
    doc.dirty = false;

    let index = doc
        .add_guide(rune_id, layer_id, Guide::horizontal(500.0))
        .expect("guide added");
    assert_eq!(index, 0);
    assert!(doc.dirty);
    assert_eq!(doc.undo.len(), 1, "adding a guide is one undo step");

    assert!(doc.move_guide(rune_id, layer_id, index, P::new(0.0, 620.0)));
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 620.0);
    assert_eq!(doc.undo.len(), 1, "dragging stays inside one step");

    doc.layer_mut(rune_id, layer_id).unwrap().guides[0].locked = true;
    assert!(!doc.move_guide(rune_id, layer_id, index, P::new(0.0, 700.0)));
    assert!(!doc.set_guide_position(rune_id, layer_id, index, 700.0));
    doc.layer_mut(rune_id, layer_id).unwrap().guides[0].locked = false;

    assert!(doc.set_guide_position(rune_id, layer_id, index, 540.0));
    assert_eq!(doc.undo.len(), 2);
    assert!(!doc.set_guide_position(rune_id, layer_id, index, 540.0));
    assert_eq!(doc.undo.len(), 2, "an unchanged value adds no history");

    assert!(doc.undo());
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 620.0);
    assert!(doc.redo());
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides[0].pos.y, 540.0);

    assert!(doc.remove_guide(rune_id, layer_id, index));
    assert!(doc.layer(rune_id, layer_id).unwrap().guides.is_empty());
    assert!(doc.undo());
    assert_eq!(doc.layer(rune_id, layer_id).unwrap().guides.len(), 1);

    // Guides are part of the layer JSON and survive a save/load roundtrip.
    let json = serde_json::to_string(&doc.font).expect("serialize font");
    let font: Font = serde_json::from_str(&json).expect("deserialize font");
    let rune = font.runes.iter().find(|r| r.id == rune_id).unwrap();
    let layer = rune.master_layer(0).unwrap();
    assert_eq!(layer.guides.len(), 1);
    assert_eq!(layer.guides[0].axis, GuideAxis::Horizontal);
    assert_eq!(layer.guides[0].pos.y, 540.0);
}

fn sidebearing(doc: &Document, name: &str) -> f64 {
    let layer = doc
        .font
        .rune_by_name(name)
        .unwrap()
        .master_layer(0)
        .unwrap();
    doc.font.sidebearings(layer, 0).0
}

#[test]
fn changing_a_sidebearing_moves_the_outline_and_undoes_as_one_step() {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    let (lsb, rsb) = doc.font.sidebearings(doc.layer(h, layer).unwrap(), 0);
    let width = doc.layer(h, layer).unwrap().width;
    // Typing "75" reaches the document digit by digit.
    assert!(doc.set_metric(h, layer, MetricField::Lsb, 7.0));
    assert!(doc.set_metric(h, layer, MetricField::Lsb, 75.0));
    doc.end_coalescing();
    assert_eq!(doc.undo.len(), 1);
    let after = doc.layer(h, layer).unwrap().clone();
    assert_eq!(doc.font.sidebearings(&after, 0), (75.0, rsb));
    assert!((after.width - (width + 75.0 - lsb)).abs() < 1e-9);

    assert!(doc.set_metric(h, layer, MetricField::Rsb, rsb + 5.0));
    doc.end_coalescing();
    assert_eq!(doc.undo.len(), 2);
    assert!(doc.undo() && doc.undo());
    assert_eq!(doc.layer(h, layer).unwrap().width, width);
    assert!(!doc.dirty);

    // A value that ends where it started is not a step.
    assert!(doc.set_metric(h, layer, MetricField::Width, width + 10.0));
    assert!(doc.set_metric(h, layer, MetricField::Width, width));
    doc.end_coalescing();
    assert!(!doc.can_undo() && !doc.dirty);
}

#[test]
fn imported_documents_stay_unsaved_through_undo() {
    let mut doc = Document::new(build_demo_font());
    doc.mark_dirty();
    doc.add_rune("extra", None);
    assert!(doc.undo());
    assert!(doc.dirty, "there is no file that holds this state");
}

#[test]
fn commands_without_effect_leave_no_undo_step() {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    assert!(!doc.tidy_paths(h, layer));
    assert!(!doc.close_open_paths(h, layer));
    doc.correct_path_direction(h, layer);
    let steps = doc.undo.len();
    assert!(!doc.correct_path_direction(h, layer), "already correct");
    assert!(!doc.delete_nodes(h, layer, &[]));
    assert_eq!(doc.delete_runes(&[987_654]), 0);
    assert!(doc.duplicate_runes(&[987_654]).is_empty());
    assert_eq!(doc.undo.len(), steps);
}

#[test]
fn correct_direction_winds_counters_against_their_contour() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.add_rune("ring", None);
    let layer = doc.active_layer_id(id).unwrap();
    doc.add_ellipse(id, layer, 250.0, 250.0, 200.0, 200.0);
    doc.add_ellipse(id, layer, 250.0, 250.0, 100.0, 100.0);
    doc.correct_path_direction(id, layer);
    let areas: Vec<f64> = doc
        .layer(id, layer)
        .unwrap()
        .shapes
        .iter()
        .map(|shape| match shape {
            Shape::Path { path } => path.signed_area(),
            _ => unreachable!(),
        })
        .collect();
    assert!(areas[0] > 0.0 && areas[1] < 0.0, "{areas:?}");
}

#[test]
fn tidying_keeps_the_handles_around_a_merged_point() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.add_rune("tidy", None);
    let layer = doc.active_layer_id(id).unwrap();
    let mut path = RPath::ellipse(100.0, 100.0, 50.0, 50.0);
    let mut first = path.nodes[1].clone();
    let mut second = first.clone();
    first.hout = P::ZERO;
    second.hin = P::ZERO;
    path.nodes[1] = first;
    path.nodes.insert(2, second);
    doc.add_path(id, layer, path).unwrap();
    assert!(doc.tidy_paths(id, layer));
    let Shape::Path { path } = &doc.layer(id, layer).unwrap().shapes[0] else {
        unreachable!()
    };
    let round = RPath::ellipse(100.0, 100.0, 50.0, 50.0);
    assert_eq!(path.nodes.len(), 4);
    assert!((path.signed_area() - round.signed_area()).abs() < 1e-6);
}

#[test]
fn deleting_nodes_removes_contours_without_an_inside() {
    let mut doc = Document::new(build_demo_font());
    let id = doc.add_rune("square", None);
    let layer = doc.active_layer_id(id).unwrap();
    doc.add_rectangle(id, layer, 0.0, 0.0, 100.0, 100.0);
    assert!(doc.delete_nodes(id, layer, &[(0, 0)]));
    assert_eq!(doc.layer(id, layer).unwrap().shapes.len(), 1);
    assert!(doc.delete_nodes(id, layer, &[(0, 0)]));
    assert!(doc.layer(id, layer).unwrap().shapes.is_empty());
}

#[test]
fn duplicating_several_runes_is_one_step_and_keeps_code_points_unique() {
    let mut doc = Document::new(build_demo_font());
    let ids = [doc.rune_by_name_id("A"), doc.rune_by_name_id("H")];
    let count = doc.font.runes.len();
    let created = doc.duplicate_runes(&ids);
    assert_eq!(created.len(), 2);
    assert!(created
        .iter()
        .all(|id| doc.rune(*id).unwrap().unicode.is_none()));
    assert_eq!(doc.undo.len(), 1);
    let copied: Vec<Rune> = ids
        .iter()
        .map(|id| doc.rune(*id).unwrap().clone())
        .collect();
    let pasted = doc.paste_runes(&copied);
    assert!(pasted
        .iter()
        .all(|id| doc.rune(*id).unwrap().unicode.is_none()));
    assert!(doc.undo() && doc.undo());
    assert_eq!(doc.font.runes.len(), count);
}

#[test]
fn renaming_updates_every_reference() {
    let mut doc = Document::new(build_demo_font());
    let period = doc.rune_by_name_id("period");
    let a = doc.rune_by_name_id("A");
    doc.set_kerning_entry(KerningPair::glyph("period", "A", -20.0));
    doc.set_metric_keys(a, "=period+20", "", "");
    doc.font.features.push(crate::model::FontFeature {
        tag: "test".into(),
        code: "sub period by periodcentered; # period\nsub [period @period] by A;".into(),
    });
    assert_eq!(doc.rename_rune(period, "dot").as_deref(), Some("dot"));
    assert_eq!(doc.font.kerning_value("dot", "A"), -20.0);
    assert_eq!(doc.rune(a).unwrap().width_key, "=dot+20");
    assert_eq!(
        doc.font.features.last().unwrap().code,
        "sub dot by periodcentered; # period\nsub [dot @period] by A;"
    );
    let colon = doc.font.rune_by_name("colon").unwrap();
    assert!(!doc
        .font
        .placed_paths(colon.master_layer(0).unwrap(), 0)
        .is_empty());
    assert!(doc.undo());
    assert_eq!(doc.rune(a).unwrap().width_key, "=period+20");
}

#[test]
fn locked_runes_refuse_drawing_changes() {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    doc.edit_rune(h, |rune| rune.locked = true);
    let before = doc.font.clone();
    doc.add_rectangle(h, layer, 0.0, 0.0, 10.0, 10.0);
    assert!(!doc.set_width(h, layer, 10.0));
    doc.set_metrics(h, layer, 10.0, 10.0);
    assert!(!doc.delete_nodes(h, layer, &[(0, 0)]));
    assert_eq!(doc.font, before);
}

#[test]
fn damaged_documents_are_repaired_on_open() {
    let mut font = build_demo_font();
    let duplicate = font.runes[0].clone();
    font.runes.push(duplicate);
    font.next_id = 1;
    font.repair();
    let mut ids: Vec<u64> = font.runes.iter().map(|rune| rune.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), font.runes.len());
    assert_ne!(font.runes[0].name, font.runes.last().unwrap().name);
    assert!(font.runes.iter().all(|rune| rune.id < font.next_id));
}

#[test]
fn metric_keys_apply_immediately_as_one_undo_step() {
    let mut doc = Document::new(build_demo_font());
    let a_id = doc.rune_by_name_id("A");
    let h_id = doc.rune_by_name_id("H");
    let h_layer = doc.active_layer_id(h_id).unwrap();
    doc.font.set_layer_lsb(h_id, h_layer, 40.0);
    let original = sidebearing(&doc, "A");
    assert!(doc.set_metric_keys(a_id, "=I", "=H", ""));
    assert_eq!(sidebearing(&doc, "A"), 40.0);
    let a = doc.rune(a_id).unwrap();
    assert_eq!(a.master_layer(0).unwrap().width, 182.0);
    assert_eq!(a.width_key, "=I");
    assert_eq!(a.lsb_key, "=H");
    assert!(doc.dirty);

    assert!(doc.undo());
    let a = doc.rune(a_id).unwrap();
    assert_eq!(a.master_layer(0).unwrap().width, 600.0);
    assert_eq!(sidebearing(&doc, "A"), original);
    assert!(a.width_key.is_empty() && a.lsb_key.is_empty());

    assert!(doc.redo());
    let a = doc.rune(a_id).unwrap();
    assert_eq!(a.master_layer(0).unwrap().width, 182.0);
    assert_eq!(sidebearing(&doc, "A"), 40.0);

    assert!(
        !doc.set_metric_keys(a_id, "=I", "=H", ""),
        "unchanged keys are a no-op"
    );
}

#[test]
fn vertical_metric_edits_are_dirty_and_one_undo_step() {
    use crate::model::VerticalMetric;
    let mut doc = Document::new(build_demo_font());
    let before = doc.font.masters[0].ascender;
    doc.snapshot();
    assert!(doc.set_vertical_metric(0, VerticalMetric::Ascender, before + 42.0));
    assert_eq!(doc.font.masters[0].ascender, before + 42.0);
    assert!(doc.dirty);
    assert!(!doc.set_vertical_metric(0, VerticalMetric::Ascender, before + 42.0));

    assert!(doc.undo());
    assert_eq!(doc.font.masters[0].ascender, before);
    assert!(doc.redo());
    assert_eq!(doc.font.masters[0].ascender, before + 42.0);
}

#[test]
fn editing_a_source_metric_keeps_keyed_runes_aligned() {
    let mut doc = Document::new(build_demo_font());
    let a_id = doc.rune_by_name_id("A");
    let h_id = doc.rune_by_name_id("H");
    let h_layer = doc.active_layer_id(h_id).unwrap();
    assert!(doc.set_metric_keys(a_id, "=H", "=H", ""));
    assert_eq!(
        doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
        580.0
    );

    doc.set_metrics(h_id, h_layer, 700.0, 60.0);
    let a = doc.rune(a_id).unwrap().master_layer(0).unwrap();
    assert_eq!(a.width, 700.0, "width follows the edited source");
    assert_eq!(
        sidebearing(&doc, "A"),
        60.0,
        "lsb follows the edited source"
    );

    doc.set_width(h_id, h_layer, 640.0);
    assert_eq!(
        doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
        640.0
    );
}

#[test]
fn reapplying_metric_keys_uses_one_undo_step_and_notifies_changes() {
    let mut doc = Document::new(build_demo_font());
    let a_id = doc.rune_by_name_id("A");
    let h_id = doc.rune_by_name_id("H");
    assert!(doc.set_metric_keys(a_id, "=H", "", ""));
    let a = doc.rune(a_id).unwrap();
    assert_eq!(a.master_layer(0).unwrap().width, 580.0);

    // Editing the source directly, as another action would, leaves A stale.
    if let Some(h) = doc.rune_mut(h_id) {
        h.master_layer_mut(0).unwrap().width = 500.0;
    }
    let report = doc.apply_metric_keys();
    assert_eq!(report.changed, 1);
    assert_eq!(
        doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
        500.0
    );

    assert_eq!(doc.apply_metric_keys().changed, 0, "already aligned");
    assert!(doc.undo());
    assert_eq!(
        doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
        580.0,
        "the no-op apply added no history of its own"
    );
    assert!(doc.undo());
    assert_eq!(
        doc.rune(a_id).unwrap().master_layer(0).unwrap().width,
        600.0
    );
}

fn step_keys(doc: &Document) -> Vec<&'static str> {
    doc.history().0.iter().map(|step| step.key()).collect()
}

#[test]
fn history_steps_are_named_after_what_was_done() {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    assert_eq!(doc.history(), (Vec::new(), 0));

    doc.rename_rune(doc.rune_by_name_id("A"), "A.alt");
    // A field that is typed into stays one step.
    assert!(doc.set_metric(h, layer, MetricField::Width, 610.0));
    assert!(doc.set_metric(h, layer, MetricField::Width, 620.0));
    doc.end_coalescing();
    doc.apply_filter(
        h,
        layer,
        &Vec::new(),
        crate::edits::Filter::OffsetCurve(crate::filters::OffsetCurveSettings {
            horizontal: 5.0,
            vertical: 5.0,
            ..Default::default()
        }),
    );
    doc.edit_layer(h, layer, |layer| layer.name = "Plain".to_string());
    // The action that is running wins over the operation it uses.
    doc.name_steps(Some(StepName::new("Paste")));
    doc.add_anchor(h, layer, P::new(10.0, 20.0));
    doc.name_steps(None);
    let o = doc.rune_by_name_id("o");
    doc.named(StepName::new("Cut"), |doc| doc.delete_runes(&[o]));
    // A name ends with its action.
    doc.add_guide(h, layer, Guide::horizontal(300.0));
    assert_eq!(
        step_keys(&doc),
        [
            "Rename Rune",
            "Metrics",
            "Filter: {}",
            "Edit",
            "Paste",
            "Cut",
            "Add Guide"
        ]
    );
    assert_eq!(doc.history().1, 7);

    let filter = doc.history().0[2];
    assert_eq!(filter.label(), "Filter: Kurvenversatz");
    crate::i18n::set_lang(crate::i18n::Lang::En);
    assert_eq!(filter.label(), "Filter: Offset Curve");
    assert_eq!(doc.history().0[0].label(), "Rename Rune");
    crate::i18n::set_lang(crate::i18n::Lang::De);
    assert_eq!(doc.history().0[0].label(), "Rune umbenennen");

    // Undone steps keep their names and their place.
    assert!(doc.undo() && doc.undo());
    assert_eq!(doc.history().1, 5);
    assert_eq!(step_keys(&doc)[5..], ["Cut", "Add Guide"]);
    assert!(doc.redo());
    assert_eq!(doc.history().1, 6);
    assert_eq!(step_keys(&doc).len(), 7);
    // A new edit replaces what was undone.
    doc.set_layer_visible(h, layer, false);
    assert_eq!(step_keys(&doc)[5..], ["Cut", "Layer Visibility"]);
    assert_eq!(doc.history().1, 7);
}

/// Every Rust source of the crate, so that moving code between files never
/// takes step names out of the scan.
fn rust_sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn every_step_name_has_a_german_text() {
    let mut sources = Vec::new();
    rust_sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut sources,
    );
    let mut names = vec!["Filter: {}"];
    for source in &sources {
        for opening in ["StepName::new(\"", "StepName::filter(\""] {
            for rest in source.split(opening).skip(1) {
                names.push(&rest[..rest.find('"').unwrap()]);
            }
        }
    }
    assert!(names.len() > 60, "the scan finds the names");
    for name in names {
        assert!(
            crate::i18n::has_german(name),
            "no German text for step {name:?}"
        );
        assert!(
            crate::i18n::has_dutch(name),
            "no Dutch text for step {name:?}"
        );
    }
}

/// Four steps on H, with the font saved after the second.
fn document_with_history(path: &Path) -> (Document, u64, u64) {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    doc.add_anchor(h, layer, P::new(100.0, 700.0));
    assert!(doc.set_metric(h, layer, MetricField::Width, 640.0));
    doc.save_as(path).unwrap();
    let before = SelectionSnapshot {
        rune_id: h,
        layer_id: layer,
        paths: vec![(0, 0), (0, 1)],
    };
    doc.reverse_path_directions(h, layer, &before.paths.clone(), before)
        .unwrap();
    doc.add_guide(h, layer, Guide::vertical(50.0));
    (doc, h, layer)
}

#[test]
fn a_jump_in_the_history_equals_single_undos_and_redos() {
    let dir = std::env::temp_dir().join("runes-history-jump");
    let _ = std::fs::create_dir_all(&dir);
    let (mut jumped, h, layer) = document_with_history(&dir.join("Jumped.runes"));
    let (mut stepped, ..) = document_with_history(&dir.join("Stepped.runes"));
    let saved = jumped.saved_font.clone().unwrap();
    assert!(jumped.dirty);
    let same = |a: &Document, b: &Document| {
        assert_eq!(a.font, b.font);
        assert_eq!(a.dirty, b.dirty);
        assert_eq!(a.history(), b.history());
    };

    let current = Some(SelectionSnapshot {
        rune_id: h,
        layer_id: layer,
        paths: vec![(1, 0)],
    });
    let mut restored = Vec::new();
    while let Some(selection) = jumped.step_towards(1, current.clone()) {
        restored.push(selection);
    }
    let mut undone = Vec::new();
    for _ in 0..3 {
        undone.push(stepped.undo_with_selection(current.clone()).unwrap());
    }
    same(&jumped, &stepped);
    assert_eq!(restored, undone);
    assert_eq!(
        restored[1]
            .as_ref()
            .map(|selection| selection.paths.clone()),
        Some(vec![(0, 0), (0, 1)]),
        "the selection before reversing comes back"
    );
    assert_eq!(jumped.history().1, 1);
    assert!(jumped.dirty);

    // The saved state is clean again, from either side.
    while jumped.step_towards(2, None).is_some() {}
    assert!(stepped.redo());
    same(&jumped, &stepped);
    assert_eq!(jumped.font, saved);
    assert!(!jumped.dirty);
    while jumped.step_towards(4, None).is_some() {}
    assert!(stepped.redo() && stepped.redo());
    same(&jumped, &stepped);
    assert!(jumped.dirty && !jumped.can_redo());
    while jumped.step_towards(99, None).is_some() {}
    assert_eq!(
        jumped.history().1,
        4,
        "a jump past the end stops at the newest step"
    );
    while jumped.step_towards(0, None).is_some() {}
    assert!(!jumped.can_undo());
    assert_eq!(jumped.font, Document::new(build_demo_font()).font);

    // An edit after a jump drops the steps that were undone.
    while jumped.step_towards(1, None).is_some() {}
    jumped.add_guide(h, layer, Guide::horizontal(10.0));
    assert_eq!(step_keys(&jumped), ["Add Anchor", "Add Guide"]);
    assert!(!jumped.can_redo());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_jump_ignores_a_running_edit_that_changed_nothing() {
    let mut doc = Document::new(build_demo_font());
    let h = doc.rune_by_name_id("H");
    let layer = doc.active_layer_id(h).unwrap();
    doc.add_anchor(h, layer, P::new(100.0, 700.0));
    doc.add_guide(h, layer, Guide::vertical(50.0));
    let font = doc.font.clone();
    // A nudge that was taken back by hand leaves an empty step behind.
    doc.snapshot_coalesced("nudge");
    assert_eq!(doc.history().1, 3);
    while doc.step_towards(2, None).is_some() {}
    assert_eq!(doc.font, font, "the guide is still there");
    assert_eq!(step_keys(&doc), ["Add Anchor", "Add Guide"]);
}
