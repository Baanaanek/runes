use super::*;

#[test]
fn rectangle_bbox() {
    let path = RPath::rectangle(10.0, -20.0, 100.0, 50.0);
    let (min, max) = path.bbox().unwrap();
    assert_eq!(min, P::new(10.0, -20.0));
    assert_eq!(max, P::new(110.0, 30.0));
}

#[test]
fn ellipse_is_round() {
    let path = RPath::ellipse(0.0, 0.0, 100.0, 100.0);
    assert_eq!(path.nodes.len(), 4);
    let right = path.nodes[1].pos;
    assert!(right.x > 99.0);
    let area = path.signed_area().abs();
    assert!(
        (area - std::f64::consts::PI * 10_000.0).abs() < 10.0,
        "{area}"
    );
}

#[test]
fn reverse_direction_preserves_closed_geometry_and_start_node() {
    let mut path = RPath::ellipse(0.0, 0.0, 120.0, 80.0);
    let before = path.clone();
    let area = path.signed_area();
    let start = path.nodes[0].pos;
    let last = path.nodes[path.nodes.len() - 1].pos;
    path.reverse_direction();
    assert_eq!(path.nodes[0].pos, start, "closed start node stays put");
    assert_eq!(path.nodes[1].pos, last, "the contour now runs backwards");
    assert!((area + path.signed_area()).abs() < 1e-6);
    assert!(path.closed);
    assert!(shape_is_preserved(&before, &path));
    assert_eq!(
        (0..before.nodes.len())
            .map(|index| before.direction_reversed_index(index).unwrap())
            .collect::<Vec<_>>(),
        vec![0, 3, 2, 1]
    );
}

#[test]
fn reverse_direction_swaps_open_endpoints_without_moving_curves() {
    let mut path = RPath::new(
        vec![
            Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(30.0, 0.0)),
            Node::curve(P::new(100.0, 0.0), P::new(-20.0, 30.0), P::new(20.0, 30.0)),
            Node::curve(P::new(200.0, 0.0), P::new(-30.0, 0.0), P::ZERO),
        ],
        false,
    );
    let before = path.clone();
    let start = path.nodes[0].pos;
    let end = path.nodes[2].pos;
    path.reverse_direction();
    assert!(!path.closed);
    assert_eq!(path.nodes[0].pos, end);
    assert_eq!(path.nodes[2].pos, start);
    assert_eq!(
        (0..3)
            .map(|index| before.direction_reversed_index(index).unwrap())
            .collect::<Vec<_>>(),
        vec![2, 1, 0]
    );
    assert!(shape_is_preserved(&before, &path));
}

#[test]
fn reverse_direction_needs_a_real_contour() {
    let mut single = RPath::new(vec![Node::corner(0.0, 0.0)], false);
    assert!(!single.can_reverse_direction());
    let before = single.clone();
    single.reverse_direction();
    assert_eq!(single, before);

    let mut two_closed = RPath::new(vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)], true);
    assert!(!two_closed.can_reverse_direction());
    let before = two_closed.clone();
    two_closed.reverse_direction();
    assert_eq!(two_closed, before);

    let mut two_open = RPath::new(
        vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)],
        false,
    );
    assert!(two_open.can_reverse_direction());
    two_open.reverse_direction();
    assert_eq!(two_open.nodes[0].pos, P::new(100.0, 0.0));

    let closed = RPath::rectangle(0.0, 0.0, 10.0, 10.0);
    assert!(closed.can_reverse_direction());
}

#[test]
fn reverse_flips_area_sign() {
    let mut path = RPath::rectangle(0.0, 0.0, 10.0, 10.0);
    let before = path.signed_area();
    path.reverse();
    assert!((before + path.signed_area()).abs() < 1e-6);
    let (min, max) = path.bbox().unwrap();
    assert_eq!(min, P::new(0.0, 0.0));
    assert_eq!(max, P::new(10.0, 10.0));
}

#[test]
fn affine_composition() {
    let m = Affine::translate(10.0, 0.0).mul(Affine::scale(2.0, 2.0));
    assert_eq!(m.apply(P::new(1.0, 1.0)), P::new(12.0, 2.0));
}

#[test]
fn add_extremes_splits_at_vertical_bounds() {
    let mut path = RPath::new(
        vec![
            Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(0.0, 100.0)),
            Node::curve(P::new(100.0, 0.0), P::new(0.0, 100.0), P::ZERO),
        ],
        false,
    );
    let before = path.clone();
    let top = path.point_at(0, 1, 0.5);
    assert_eq!(path.add_extremes(0.0), 1);
    assert_eq!(path.nodes.len(), 3);
    let inserted = &path.nodes[1];
    assert!((inserted.pos.x - top.x).abs() < 1e-9);
    assert!((inserted.pos.y - top.y).abs() < 1e-9);
    assert!(inserted.smooth);
    assert!(inserted.hin.y.abs() < 1e-9 && inserted.hout.y.abs() < 1e-9);
    assert!(inserted.hin.x < 0.0 && inserted.hout.x > 0.0);
    assert!(shape_is_preserved(&before, &path));
}

#[test]
fn add_extremes_inserts_all_bounds_in_one_segment() {
    let mut path = RPath::new(
        vec![
            Node::curve(P::new(0.0, 0.0), P::ZERO, P::new(200.0, 0.0)),
            Node::curve(P::new(100.0, 100.0), P::new(-100.0, 100.0), P::ZERO),
        ],
        false,
    );
    let before = path.clone();
    let inserted = path.add_extremes(0.0);
    assert_eq!(inserted, 3);
    assert_eq!(path.nodes.len(), 5);
    for node in &path.nodes[1..4] {
        assert!(node.smooth);
    }
    assert!(shape_is_preserved(&before, &path));
}

/// Checks that every sampled point of `after` lies on the densely sampled
/// `before` curve. Splitting may only redistribute control points, never
/// move the outline.
fn shape_is_preserved(before: &RPath, after: &RPath) -> bool {
    let mut samples = Vec::new();
    for (from, to) in before.segments() {
        for i in 0..=4000 {
            samples.push(before.point_at(from, to, i as f64 / 4000.0));
        }
    }
    for (from, to) in after.segments() {
        for i in 0..=64 {
            let point = after.point_at(from, to, i as f64 / 64.0);
            let nearest = samples
                .iter()
                .map(|sample| sample.dist(point))
                .fold(f64::INFINITY, f64::min);
            if nearest > 0.25 {
                return false;
            }
        }
    }
    true
}

#[test]
fn make_first_rotates_closed_contours_only() {
    let mut path = RPath::new(
        vec![
            Node::corner(0.0, 0.0),
            Node::corner(100.0, 0.0),
            Node::corner(100.0, 100.0),
            Node::corner(0.0, 100.0),
        ],
        true,
    );
    assert!(path.make_first(2));
    assert_eq!(path.nodes[0].pos, P::new(100.0, 100.0));
    assert_eq!(path.nodes[1].pos, P::new(0.0, 100.0));
    assert_eq!(path.nodes[3].pos, P::new(100.0, 0.0));
    assert!(!path.make_first(0));
    assert!(!path.make_first(99));

    let mut open = RPath::new(
        vec![Node::corner(0.0, 0.0), Node::corner(10.0, 10.0)],
        false,
    );
    assert!(!open.make_first(1));
    assert_eq!(open.nodes[0].pos, P::new(0.0, 0.0));
}

#[test]
fn force_extremes_splits_short_curves() {
    let mut path = RPath::new(
        vec![
            Node::curve(P::new(100.0, 100.0), P::ZERO, P::new(0.0, 0.3)),
            Node::curve(P::new(100.6, 100.0), P::new(0.0, 0.3), P::ZERO),
        ],
        false,
    );
    let mut forced = path.clone();
    assert_eq!(path.add_extremes(2.0), 0);
    assert_eq!(path.nodes.len(), 2);
    assert_eq!(forced.add_extremes(0.0), 1);
    assert_eq!(forced.nodes.len(), 3);
    assert!(shape_is_preserved(&path, &forced));
}

#[test]
fn fit_curve_smooths_closed_contours_without_moving_nodes() {
    let mut path = RPath::new(
        vec![
            Node::corner(0.0, 0.0),
            Node::corner(100.0, 0.0),
            Node::corner(100.0, 100.0),
            Node::corner(0.0, 100.0),
        ],
        true,
    );
    let positions: Vec<P> = path.nodes.iter().map(|node| node.pos).collect();
    let changed = path.fit_curve_segments(&[0, 1, 2, 3]);
    assert_eq!(changed, 4, "every selected segment is fitted");
    assert!(path.closed, "fit curve never opens or closes a path");
    assert_eq!(
        path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
        positions,
        "on-curve positions stay exactly where they were"
    );
    for node in &path.nodes {
        assert!(node.smooth);
        assert!(!node.hin.is_zero() && !node.hout.is_zero());
    }
    for (from, to) in path.segments() {
        for step in 0..=8 {
            let point = path.point_at(from, to, step as f64 / 8.0);
            let distance = distance_to_polyline(point, &positions, true);
            assert!(
                distance < 20.0,
                "fitted curve stays near the square: {distance}"
            );
        }
    }
}

#[test]
fn fit_curve_on_an_open_path_keeps_the_endpoints() {
    let mut path = RPath::new(
        vec![
            Node::corner(0.0, 0.0),
            Node::corner(40.0, 60.0),
            Node::corner(100.0, 50.0),
            Node::corner(140.0, 0.0),
        ],
        false,
    );
    let positions: Vec<P> = path.nodes.iter().map(|node| node.pos).collect();
    let changed = path.fit_curve_segments(&[0, 1, 2, 3]);
    assert_eq!(changed, 3);
    assert!(!path.closed);
    assert_eq!(path.point_at(0, 1, 0.0), positions[0]);
    assert_eq!(path.point_at(2, 3, 1.0), positions[3]);
    assert_eq!(
        path.nodes.iter().map(|node| node.pos).collect::<Vec<_>>(),
        positions
    );
    assert!(path.nodes[0].hin.is_zero() && path.nodes[3].hout.is_zero());
    assert!(!path.nodes[0].hout.is_zero() && !path.nodes[3].hin.is_zero());
    assert!(!path.nodes[0].smooth && !path.nodes[3].smooth);
    assert!(path.nodes[1].smooth && path.nodes[2].smooth);
}

#[test]
fn fit_curve_only_changes_selected_segments_including_the_closed_seam() {
    let mut path = RPath::new(
        vec![
            Node::corner(0.0, 0.0),
            Node::corner(100.0, 0.0),
            Node::corner(120.0, 80.0),
            Node::corner(50.0, 120.0),
            Node::corner(-20.0, 70.0),
        ],
        true,
    );
    let changed = path.fit_curve_segments(&[4, 0]);
    assert_eq!(changed, 1, "the selected seam segment is fitted");
    assert!(!path.nodes[4].hout.is_zero());
    assert!(!path.nodes[0].hin.is_zero());
    assert!(
        path.nodes[0].hout.is_zero(),
        "unselected segments keep their handles"
    );
    assert!(path.nodes[1].hin.is_zero());
    assert!(path.nodes[4].hin.is_zero());
}

#[test]
fn fit_curve_is_a_noop_for_short_straight_or_thin_selections() {
    let mut short = RPath::new(
        vec![Node::corner(0.0, 0.0), Node::corner(100.0, 0.0)],
        false,
    );
    let before = short.clone();
    assert_eq!(short.fit_curve_segments(&[0, 1]), 0);
    assert_eq!(short, before, "fewer than three nodes never changes");

    let mut line = RPath::new(
        vec![
            Node::corner(0.0, 0.0),
            Node::corner(50.0, 0.0),
            Node::corner(100.0, 0.0),
        ],
        false,
    );
    let before = line.clone();
    assert_eq!(line.fit_curve_segments(&[0, 1, 2]), 0);
    assert_eq!(line, before, "collinear points stay a straight line");

    let mut square = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
    let before = square.clone();
    assert_eq!(square.fit_curve_segments(&[0]), 0);
    assert_eq!(square, before, "one node does not select a segment");
}

fn distance_to_polyline(point: P, points: &[P], closed: bool) -> f64 {
    let count = points.len();
    let segments = if closed {
        count
    } else {
        count.saturating_sub(1)
    };
    (0..segments)
        .map(|index| distance_to_segment(point, points[index], points[(index + 1) % count]))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn add_extremes_ignores_straight_outlines() {
    let mut path = RPath::rectangle(0.0, 0.0, 100.0, 100.0);
    assert_eq!(path.add_extremes(0.0), 0);
    assert_eq!(path.nodes.len(), 4);
}

#[test]
fn kerning_resolves_exceptions_before_groups() {
    let mut font = Font::new("Kerning Test");
    let t = font.take_id();
    font.add_rune(Rune::new(t, "T", Some(84)));
    let o = font.take_id();
    font.add_rune(Rune::new(o, "o", Some(111)));
    font.set_kerning_entry(KerningPair::glyph("T", "o", -60.0));
    font.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0));

    font.runes
        .iter_mut()
        .find(|r| r.name == "T")
        .unwrap()
        .left_group = "Round".into();
    font.runes
        .iter_mut()
        .find(|r| r.name == "o")
        .unwrap()
        .right_group = "Round".into();

    assert_eq!(
        font.kerning_value("T", "o"),
        -60.0,
        "a glyph pair is an exception and wins"
    );
    assert!(!font.kerning_entry_for("T", "o").unwrap().is_group());

    // Zero is an exception of its own while a group pair applies.
    assert!(font.set_kerning_entry(KerningPair::glyph("T", "o", 0.0)));
    assert_eq!(font.kerning_value("T", "o"), 0.0);
    assert!(!font.kerning_entry_for("T", "o").unwrap().is_group());

    // Removing the exception brings the group pair back.
    let index = font
        .kerning
        .iter()
        .position(|pair| !pair.is_group())
        .unwrap();
    assert!(font.remove_kerning_at(index).is_some());
    assert_eq!(font.kerning_value("T", "o"), -40.0);
    assert!(font.kerning_entry_for("T", "o").unwrap().is_group());

    // A glyph/group pair is more specific than the group/group pair.
    font.set_kerning_entry(KerningPair {
        left: "T".into(),
        right: "Round".into(),
        value: -25.0,
        left_is_group: false,
        right_is_group: true,
    });
    assert_eq!(font.kerning_value("T", "o"), -25.0);
    let index = font
        .kerning
        .iter()
        .position(|pair| pair.left == "T" && pair.right == "Round")
        .unwrap();
    font.remove_kerning_at(index);

    // A group/glyph pair is likewise more specific.
    font.set_kerning_entry(KerningPair {
        left: "Round".into(),
        right: "o".into(),
        value: -15.0,
        left_is_group: true,
        right_is_group: false,
    });
    assert_eq!(font.kerning_value("T", "o"), -15.0);

    let mut other = Rune::new(font.take_id(), "A", Some(65));
    other.left_group = "Round".into();
    font.add_rune(other);
    assert_eq!(font.kerning_value("A", "o"), -15.0);
    assert_eq!(font.kerning_value("A", "A"), 0.0);
}

#[test]
fn default_kerning_fills_pairs_without_a_rule_but_not_marks_or_spaces() {
    let mut font = Font::new("Default");
    for (name, category) in [
        ("T", Category::Letter),
        ("o", Category::Letter),
        ("A", Category::Letter),
        ("space", Category::Separator),
        ("acutecomb", Category::Mark),
        ("blank", Category::Letter),
    ] {
        let mut rune = Rune::new(font.take_id(), name, None);
        rune.category = category;
        font.add_rune(rune);
    }
    font.runes
        .iter_mut()
        .find(|r| r.name == "blank")
        .unwrap()
        .layers[0]
        .width = 0.0;
    font.runes
        .iter_mut()
        .find(|r| r.name == "o")
        .unwrap()
        .right_group = "Round".into();
    font.set_kerning("T", "o", -60.0);
    font.set_kerning_entry(KerningPair::group_pair("Round", "Round", -40.0));
    font.runes
        .iter_mut()
        .find(|r| r.name == "A")
        .unwrap()
        .left_group = "Round".into();

    // Without a default nothing changes.
    assert_eq!(font.kerning_value("o", "T"), 0.0);
    font.default_kerning = -10.0;
    assert_eq!(font.kerning_value("o", "T"), -10.0, "no rule: the default");
    assert_eq!(font.kerning_value("T", "o"), -60.0, "the pair wins");
    assert_eq!(font.kerning_value("A", "o"), -40.0, "the group wins");
    for other in ["space", "acutecomb", "blank", "missing"] {
        assert_eq!(font.kerning_value("T", other), 0.0, "{other}");
        assert_eq!(font.kerning_value(other, "T"), 0.0, "{other}");
    }

    // A zero pair is kept and switches the default off for that pair.
    font.set_kerning("o", "T", 0.0);
    assert!(font.kerning_entry("o", "T", false, false).is_some());
    assert_eq!(font.kerning_value("o", "T"), 0.0);

    // Stored only when set; older files load with 0.
    let json = serde_json::to_value(&font).unwrap();
    assert_eq!(json.get("default_kerning"), Some(&serde_json::json!(-10.0)));
    let mut map = json.as_object().unwrap().clone();
    map.remove("default_kerning");
    let old: Font = serde_json::from_value(serde_json::Value::Object(map)).unwrap();
    assert_eq!(old.default_kerning, 0.0);
    assert!(serde_json::to_value(&old)
        .unwrap()
        .get("default_kerning")
        .is_none());
}

#[test]
fn kerning_group_flags_are_optional_in_the_file() {
    let old: KerningPair = serde_json::from_str(r#"{"left":"A","right":"V","value":-80}"#).unwrap();
    assert!(!old.left_is_group && !old.right_is_group);
    assert!(!old.is_group());

    let group = KerningPair::group_pair("Round", "Round", -40.0);
    let json = serde_json::to_value(&group).unwrap();
    assert_eq!(
        json.get("leftIsGroup"),
        Some(&serde_json::Value::Bool(true))
    );
    let loaded: KerningPair = serde_json::from_value(json).unwrap();
    assert_eq!(loaded, group);

    let glyph = KerningPair::glyph("A", "V", -80.0);
    let json = serde_json::to_value(&glyph).unwrap();
    assert!(json.get("leftIsGroup").is_none());
    assert!(json.get("rightIsGroup").is_none());
}

#[test]
fn vertical_metric_accessors_cover_all_master_fields_and_roundtrip() {
    let mut master = Master::regular(1);
    for (index, metric) in VerticalMetric::ALL.into_iter().enumerate() {
        let value = 300.0 + index as f64 * 25.0;
        metric.set(&mut master, value);
        assert_eq!(metric.value(&master), value);
    }
    // Keys are stored and labels shown: each must name one metric.
    let keys: std::collections::HashSet<_> = VerticalMetric::ALL.iter().map(|m| m.key()).collect();
    let labels: std::collections::HashSet<_> =
        VerticalMetric::ALL.iter().map(|m| m.label()).collect();
    assert!(!keys.contains("") && !labels.contains(""));
    assert_eq!(
        (keys.len(), labels.len()),
        (VerticalMetric::ALL.len(), VerticalMetric::ALL.len())
    );
    let loaded: Master = serde_json::from_value(serde_json::to_value(&master).unwrap()).unwrap();
    assert_eq!(loaded, master);
}

#[test]
fn font_info_fields_roundtrip_and_version_one_files_migrate() {
    let mut font = Font::new("Test");
    font.export_settings.family_name = "Export Sans".to_string();
    font.export_settings.style_name = "Book".to_string();
    font.export_settings.include_metadata = false;
    font.export_settings.decimals = 3;
    font.features.push(FontFeature {
        tag: "liga".to_string(),
        code: "sub f i by fi;".to_string(),
    });
    font.custom_parameters.push(CustomParameter {
        name: "vendorID".to_string(),
        value: "RNES".to_string(),
    });

    let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
    assert!(json.contains("\"format_version\": 4"));
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.export_settings, font.export_settings);
    assert_eq!(loaded.features, font.features);
    assert_eq!(loaded.custom_parameters, font.custom_parameters);

    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    old["format_version"] = serde_json::json!(1);
    let old_font = old["font"].as_object_mut().unwrap();
    old_font.remove("export_settings");
    old_font.remove("features");
    let migrated = DocumentFile::from_json(&old.to_string()).unwrap();
    assert_eq!(migrated.export_settings, ExportSettings::default());
    assert!(migrated.features.is_empty());
    assert_eq!(migrated.custom_parameters.len(), 1);

    let mut version_two: serde_json::Value = serde_json::from_str(&json).unwrap();
    version_two["format_version"] = serde_json::json!(2);
    for master in version_two["font"]["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("custom_axis_values");
    }
    let migrated = DocumentFile::from_json(&version_two.to_string()).unwrap();
    assert!(migrated
        .masters
        .iter()
        .all(|master| master.custom_axis_values.is_empty()));

    assert!(FontFeature {
        tag: "liga".to_string(),
        code: String::new()
    }
    .is_valid_tag());
    assert!(!FontFeature {
        tag: "toolong".to_string(),
        code: String::new()
    }
    .is_valid_tag());
}

#[test]
fn master_management_adds_duplicates_removes_reorders_and_roundtrips() {
    let mut font = crate::demo::build_demo_font();
    let regular_width = font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .width;
    let regular_shapes = font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .shapes
        .len();

    let blank = font.add_master();
    assert_eq!(font.masters.len(), 2);
    assert_eq!(font.master_order.len(), 2);
    assert_eq!(font.masters[blank].name, "Master");
    for rune in &font.runes {
        let layers: Vec<&Layer> = rune
            .layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Master && layer.master == blank)
            .collect();
        assert_eq!(layers.len(), 1, "one master layer for {}", rune.name);
        assert!(layers[0].shapes.is_empty(), "a new master starts empty");
    }

    let duplicate = font.duplicate_master(0).expect("duplicate regular");
    assert_eq!(font.masters.len(), 3);
    assert_eq!(font.masters[duplicate].name, "Regular copy");
    let copied = font
        .rune_by_name("A")
        .unwrap()
        .master_layer(duplicate)
        .unwrap();
    assert_eq!(copied.shapes.len(), regular_shapes);
    assert_eq!(copied.width, regular_width);

    if let Some(layer) = font
        .runes
        .iter_mut()
        .find(|rune| rune.name == "A")
        .and_then(|rune| rune.master_layer_mut(duplicate))
    {
        layer.width = 777.0;
    }
    assert_eq!(
        font.rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        regular_width,
        "duplicated layers are independent"
    );

    let duplicate_id = font.masters[duplicate].id;
    assert!(font.move_master(duplicate, 0));
    assert_eq!(font.masters[0].id, duplicate_id);
    assert_eq!(font.master_order[0], duplicate_id);
    assert_eq!(
        font.rune_by_name("A")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width,
        777.0,
        "layer references follow the reordered master"
    );

    let removed_id = font.masters[1].id;
    assert!(font.remove_master(1));
    assert_eq!(font.masters.len(), 2);
    assert!(font.master_index_by_id(removed_id).is_none());
    assert_eq!(font.master_order.len(), 2);
    for rune in &font.runes {
        assert!(rune.layers.iter().all(|layer| layer.master < 2));
        assert!(rune.master_layer(0).is_some());
        assert!(rune.master_layer(1).is_some());
    }

    let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.masters.len(), 2);
    assert_eq!(loaded.master_order.len(), 2);
    assert_eq!(loaded.masters[0].id, duplicate_id);
    assert_eq!(loaded.masters[0].name, "Regular copy");
    assert!(loaded
        .runes
        .iter()
        .all(|rune| { rune.master_layer(0).is_some() && rune.master_layer(1).is_some() }));

    let mut single = Font::new("Single");
    assert!(!single.remove_master(0), "the last master stays");
}

#[test]
fn interpolation_blends_geometry_metrics_anchors_and_roundtrips() {
    let mut font = crate::demo::build_demo_font();
    let regular_width = font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .width;
    let regular_ascender = font.masters[0].ascender;
    let regular_x = match &font
        .rune_by_name("A")
        .unwrap()
        .master_layer(0)
        .unwrap()
        .shapes[0]
    {
        Shape::Path { path } => path.nodes[0].pos.x,
        Shape::Component { .. } => panic!("demo A starts with a path"),
    };

    let duplicate = font.duplicate_master(0).expect("duplicate regular");
    font.masters[duplicate].name = "Bold".to_string();
    font.masters[duplicate].weight = 700.0;
    font.masters[duplicate].ascender = 800.0;
    font.sync_master_layer_names(duplicate);
    {
        let source = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(0))
            .unwrap();
        source.anchors.push(Anchor {
            name: "top".to_string(),
            pos: P::new(120.0, 600.0),
        });
        let target = font
            .runes
            .iter_mut()
            .find(|rune| rune.name == "A")
            .and_then(|rune| rune.master_layer_mut(duplicate))
            .unwrap();
        target.width = regular_width + 60.0;
        if let Some(Shape::Path { path }) = target.shapes.first_mut() {
            for node in &mut path.nodes {
                node.pos.x += 100.0;
            }
        }
        target.anchors.push(Anchor {
            name: "top".to_string(),
            pos: P::new(220.0, 700.0),
        });
    }

    let intermediate = font
        .interpolate_master(0, duplicate, 0.5, "Semi Bold")
        .expect("interpolate masters");
    assert_eq!(font.masters.len(), 3);
    assert_eq!(font.masters[intermediate].name, "Semi Bold");
    assert_eq!(font.masters[intermediate].weight, 550.0);
    assert_eq!(
        font.masters[intermediate].ascender,
        (regular_ascender + 800.0) * 0.5
    );
    let layer = font
        .rune_by_name("A")
        .unwrap()
        .master_layer(intermediate)
        .unwrap();
    assert_eq!(layer.master, intermediate);
    assert_eq!(layer.name, "Semi Bold");
    assert_eq!(layer.width, regular_width + 30.0);
    match &layer.shapes[0] {
        Shape::Path { path } => assert_eq!(path.nodes[0].pos.x, regular_x + 50.0),
        Shape::Component { .. } => panic!("interpolated A should keep its path"),
    }
    assert_eq!(layer.anchors[0].pos, P::new(170.0, 650.0));

    let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.masters.len(), 3);
    assert_eq!(loaded.masters[intermediate].name, "Semi Bold");
    let loaded_layer = loaded
        .rune_by_name("A")
        .unwrap()
        .master_layer(intermediate)
        .unwrap();
    assert_eq!(loaded_layer.width, regular_width + 30.0);
    assert_eq!(loaded_layer.anchors[0].pos, P::new(170.0, 650.0));
}

#[test]
fn interpolation_rejects_incompatible_layers_without_changing_the_font() {
    let mut font = crate::demo::build_demo_font();
    let duplicate = font.duplicate_master(0).expect("duplicate regular");
    if let Some(Shape::Path { path }) = font
        .runes
        .iter_mut()
        .find(|rune| rune.name == "A")
        .and_then(|rune| rune.master_layer_mut(duplicate))
        .and_then(|layer| layer.shapes.first_mut())
    {
        path.nodes.push(Node::corner(640.0, 0.0));
    }
    let masters_before = font.masters.len();
    let next_id_before = font.next_id;
    let layers_before = font.rune_by_name("A").unwrap().layers.len();

    let error = font
        .interpolate_master(0, duplicate, 0.5, "Broken")
        .expect_err("incompatible node counts must fail");
    assert!(error.contains('A'), "error names the rune: {error}");
    assert_eq!(font.masters.len(), masters_before);
    assert_eq!(font.next_id, next_id_before);
    assert_eq!(font.rune_by_name("A").unwrap().layers.len(), layers_before);
    assert!(font.interpolate_master(0, 0, 0.5, "Nope").is_err());
}

#[test]
fn variable_space_normalizes_axes_instances_and_roundtrips() {
    let mut font = crate::demo::build_demo_font();
    let axis = font.add_custom_axis();
    font.axes.custom[axis].tag = " opsz ".to_string();
    font.axes.custom[axis].name = "Optical size".to_string();
    font.axes.custom[axis].min = 200.0;
    font.axes.custom[axis].default = -5.0;
    font.axes.custom[axis].max = 100.0;

    let text = font.add_instance();
    font.instances[text].name = "Text".to_string();
    font.instances[text].weight = 400.0;
    font.instances[text].width = 100.0;
    font.instances[text].axes[axis] = 500.0;
    font.instances[text].id = 0;
    let display = font.duplicate_instance(text).expect("duplicate instance");
    font.instances[display].name = "Display".to_string();
    font.instances[display].weight = 700.0;
    font.instances[display].axes[axis] = 500.0;

    font.normalize_variable_space();
    assert_eq!(font.axes.custom[axis].tag, "opsz");
    assert_eq!(font.axes.custom[axis].name, "Optical size");
    assert_eq!(font.axes.custom[axis].min, 100.0);
    assert_eq!(font.axes.custom[axis].max, 200.0);
    assert_eq!(font.axes.custom[axis].default, 100.0);
    assert!(font.instances[text].id > 0);
    assert_eq!(font.instances[text].axes, vec![200.0]);
    assert_eq!(font.instances[display].axes, vec![200.0]);
    assert_eq!(font.instances[display].name, "Display");

    let file = DocumentFile::wrap(font.clone());
    assert_eq!(file.format_version, FORMAT_VERSION);
    let json = file.to_json().unwrap();
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.axes, font.axes);
    assert_eq!(loaded.instances, font.instances);

    assert!(font.remove_custom_axis(axis));
    assert!(font
        .instances
        .iter()
        .all(|instance| instance.axes.is_empty()));

    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    old["format_version"] = serde_json::json!(1);
    let old_font = old["font"].as_object_mut().unwrap();
    old_font.remove("axes");
    old_font.remove("instances");
    let migrated = DocumentFile::from_json(&old.to_string()).unwrap();
    assert_eq!(migrated.axes, Axes::default());
    assert!(migrated.instances.is_empty());
}

#[test]
fn current_format_roundtrips_master_axis_positions_and_legacy_defaults() {
    let mut font = crate::demo::build_demo_font();
    let axis = font.add_custom_axis();
    font.axes.custom[axis].tag = "opsz".to_string();
    font.axes.custom[axis].name = "Optical size".to_string();
    font.axes.custom[axis].min = 0.0;
    font.axes.custom[axis].default = 0.0;
    font.axes.custom[axis].max = 144.0;
    font.masters[0].custom_axis_values[axis] = 12.0;
    let bold = font.duplicate_master(0).expect("second master");
    font.masters[bold].name = "Bold".to_string();
    font.masters[bold].weight = 700.0;
    font.masters[bold].custom_axis_values[axis] = 72.0;
    let instance = font.add_instance();
    font.instances[instance].name = "Display".to_string();
    font.instances[instance].weight = 700.0;
    font.instances[instance].axes[axis] = 72.0;
    font.normalize_variable_space();

    let file = DocumentFile::wrap(font.clone());
    assert_eq!(file.format_version, FORMAT_VERSION);
    let json = file.to_json().unwrap();
    assert!(json.contains("\"custom_axis_values\""));
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.axes, font.axes);
    assert_eq!(loaded.instances, font.instances);
    assert_eq!(loaded.masters[0].custom_axis_values, vec![12.0]);
    assert_eq!(loaded.masters[bold].custom_axis_values, vec![72.0]);

    let mut version_two: serde_json::Value = serde_json::from_str(&json).unwrap();
    version_two["format_version"] = serde_json::json!(2);
    for master in version_two["font"]["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("custom_axis_values");
    }
    let mut migrated = DocumentFile::from_json(&version_two.to_string()).unwrap();
    assert!(migrated
        .masters
        .iter()
        .all(|master| master.custom_axis_values.is_empty()));
    migrated.normalize_variable_space();
    assert!(migrated
        .masters
        .iter()
        .all(|master| master.custom_axis_values == vec![0.0]));

    let mut version_one: serde_json::Value = serde_json::from_str(&json).unwrap();
    version_one["format_version"] = serde_json::json!(1);
    let version_one_font = version_one["font"].as_object_mut().unwrap();
    version_one_font.remove("axes");
    version_one_font.remove("instances");
    for master in version_one_font["masters"].as_array_mut().unwrap() {
        master.as_object_mut().unwrap().remove("custom_axis_values");
    }
    let migrated = DocumentFile::from_json(&version_one.to_string()).unwrap();
    assert_eq!(migrated.axes, Axes::default());
    assert!(migrated.instances.is_empty());
    assert!(migrated
        .masters
        .iter()
        .all(|master| master.custom_axis_values.is_empty()));
}

#[test]
fn current_format_roundtrips_active_master_and_optional_container_fields() {
    let mut font = crate::demo::build_demo_font();
    let bold = font.duplicate_master(0).expect("second master");
    font.masters[bold].name = "Bold".to_string();
    let file = DocumentFile::wrap_document(font.clone(), bold);
    assert_eq!(file.active_master, bold);
    let json = file.to_json().unwrap();
    let loaded = DocumentFile::parse(&json).unwrap();
    assert_eq!(loaded.active_master, bold);
    assert_eq!(loaded.font, font);

    // Version 3 files predate active_master and still open on master 0.
    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    old["format_version"] = serde_json::json!(3);
    old.as_object_mut().unwrap().remove("active_master");
    assert_eq!(
        DocumentFile::parse(&old.to_string()).unwrap().active_master,
        0
    );
}

#[test]
fn parse_errors_are_typed_and_future_versions_win_over_the_body() {
    let json = DocumentFile::wrap(Font::new("Test")).to_json().unwrap();
    let base: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert!(matches!(
        DocumentFile::parse("{\"format\":"),
        Err(DocumentParseError::Damaged(_))
    ));

    let mut wrong = base.clone();
    wrong["format"] = serde_json::json!("other-document");
    assert!(matches!(
        DocumentFile::parse(&wrong.to_string()),
        Err(DocumentParseError::WrongFormat)
    ));

    let mut missing = base.clone();
    missing.as_object_mut().unwrap().remove("format");
    assert!(matches!(
        DocumentFile::parse(&missing.to_string()),
        Err(DocumentParseError::MissingFormat)
    ));

    let mut no_version = base.clone();
    no_version.as_object_mut().unwrap().remove("format_version");
    assert!(matches!(
        DocumentFile::parse(&no_version.to_string()),
        Err(DocumentParseError::MissingVersion)
    ));

    // The header is checked before the font body, so a future file with an
    // incompatible body still reports the useful version error.
    let future = serde_json::json!({
        "format": "runes-document",
        "format_version": 99
    });
    assert!(matches!(
        DocumentFile::parse(&future.to_string()),
        Err(DocumentParseError::FutureVersion(99))
    ));

    let mut unsupported = base.clone();
    unsupported["format_version"] = serde_json::json!(0);
    assert!(matches!(
        DocumentFile::parse(&unsupported.to_string()),
        Err(DocumentParseError::UnsupportedVersion(0))
    ));

    let mut no_masters = base.clone();
    no_masters["font"]["masters"] = serde_json::json!([]);
    assert!(matches!(
        DocumentFile::parse(&no_masters.to_string()),
        Err(DocumentParseError::NoMasters)
    ));

    let mut bad_units = base;
    bad_units["font"]["units_per_em"] = serde_json::json!(0);
    assert!(matches!(
        DocumentFile::parse(&bad_units.to_string()),
        Err(DocumentParseError::Damaged(_))
    ));
}

#[test]
fn lite_export_keeps_only_the_visible_lite_view() {
    let mut font = crate::demo::build_demo_font();
    let second = font.duplicate_master(0).expect("second master");
    font.masters[second].name = "Bold".to_string();
    font.features.push(FontFeature {
        tag: "liga".to_string(),
        code: "sub f i by fi;".to_string(),
    });
    font.custom_parameters.push(CustomParameter {
        name: "Kept in the project".to_string(),
        value: "yes".to_string(),
    });
    font.add_instance();
    font.kerning.push(KerningPair::group_pair("A", "V", -40.0));
    let glyph_pair = KerningPair::glyph("A", "V", -70.0);
    font.kerning.push(glyph_pair.clone());
    let rune_id = font.rune_by_name("A").unwrap().id;
    let mut backup = Layer::new_master(font.take_id(), "Backup", 0, 500.0);
    backup.kind = LayerKind::Backup;
    backup.hints.push(Hint::new(HintAxis::Vertical, 50.0, 60.0));
    font.runes
        .iter_mut()
        .find(|rune| rune.id == rune_id)
        .unwrap()
        .layers
        .push(backup);
    let original = font.clone();

    let lite = font.lite_export();
    assert_eq!(lite.masters.len(), 1);
    assert_eq!(lite.master_order, vec![lite.masters[0].id]);
    assert!(lite.instances.is_empty());
    assert!(lite.features.is_empty());
    assert!(lite.custom_parameters.is_empty());
    assert!(lite.axes.custom.is_empty());
    assert!(lite.kerning.iter().all(|pair| !pair.is_group()));
    assert!(lite.kerning.contains(&glyph_pair));
    let rune = lite.rune_by_name("A").unwrap();
    assert!(
        rune.layers.iter().all(|layer| {
            layer.kind == LayerKind::Master && layer.master == 0 && layer.hints.is_empty()
        }),
        "Lite export only carries the visible master layer"
    );
    assert_eq!(font.features.len(), 1, "the document itself is unchanged");
    assert_eq!(font.custom_parameters.len(), 1);
    assert_eq!(font.masters.len(), 2);
    assert_eq!(
        font.rune_by_name("A")
            .unwrap()
            .layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Backup)
            .count(),
        1
    );
    assert_eq!(font, original);
}

#[test]
fn json_roundtrip() {
    let mut font = Font::new("Runes Test");
    let id = font.take_id();
    font.add_rune(Rune::new(id, "A", Some(65)));
    let json = DocumentFile::wrap(font.clone()).to_json().unwrap();
    let loaded = DocumentFile::from_json(&json).unwrap();
    assert_eq!(loaded.family_name, "Runes Test");
    assert_eq!(loaded.runes.len(), 1);
    assert_eq!(loaded.runes[0].layers.len(), 1);
}

#[test]
fn unique_names() {
    let mut font = Font::new("Test");
    let id = font.take_id();
    font.add_rune(Rune::new(id, "A", Some(65)));
    assert_eq!(font.unique_name("A"), "A.001");
    assert_eq!(font.unique_name("B"), "B");
}

#[test]
fn layers_without_a_mask_field_default_to_unmasked() {
    let layer = Layer::new_master(7, "Regular", 0, 500.0);
    let mut value = serde_json::to_value(&layer).unwrap();
    assert_eq!(value.get("mask"), Some(&serde_json::Value::Bool(false)));
    value.as_object_mut().unwrap().remove("mask");
    let old: Layer = serde_json::from_value(value).unwrap();
    assert!(!old.mask);
}

#[test]
fn layers_without_a_background_load_as_plain_layers() {
    let layer = Layer::new_master(8, "Regular", 0, 500.0);
    let mut value = serde_json::to_value(&layer).unwrap();
    assert!(value.get("background").is_some());
    value.as_object_mut().unwrap().remove("background");
    let old: Layer = serde_json::from_value(value).unwrap();
    assert_eq!(old.background, None);
}

#[test]
fn layer_hints_roundtrip_and_old_layers_have_none() {
    let mut layer = Layer::new_master(11, "Regular", 0, 500.0);
    assert!(serde_json::to_value(&layer).unwrap().get("hints").is_none());
    layer
        .hints
        .push(Hint::new(HintAxis::Horizontal, 618.0, 82.0));
    let mut value = serde_json::to_value(&layer).unwrap();
    let loaded: Layer = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(loaded.hints, layer.hints);
    value.as_object_mut().unwrap().remove("hints");
    let old: Layer = serde_json::from_value(value).unwrap();
    assert!(old.hints.is_empty());
}

#[test]
fn background_images_roundtrip_and_default_their_optional_fields() {
    let mut image = BackgroundImage::new("C:/scans/reference.png");
    image.x = 24.0;
    image.y = 760.0;
    image.scale = 0.75;
    image.opacity = 0.55;
    let layer = Layer {
        background: Some(image.clone()),
        ..Layer::new_master(9, "Regular", 0, 500.0)
    };
    let json = serde_json::to_value(&layer).unwrap();
    let loaded: Layer = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.background, Some(image));

    // Fields added later keep loading old image records.
    let mut minimal = serde_json::json!({
        "path": "C:/scans/reference.png",
        "x": 0.0,
        "y": 0.0,
        "scale": 1.0
    });
    let image: BackgroundImage = serde_json::from_value(minimal.take()).unwrap();
    assert_eq!(image.opacity, 0.4);
    assert!(image.visible);
}

#[test]
fn metric_keys_parse_targets_offsets_and_reject_bad_syntax() {
    assert_eq!(
        MetricKey::parse("=H").unwrap(),
        MetricKey {
            target: "H".into(),
            offset: 0.0
        }
    );
    assert_eq!(
        MetricKey::parse(" =H+20 ").unwrap(),
        MetricKey {
            target: "H".into(),
            offset: 20.0
        }
    );
    assert_eq!(
        MetricKey::parse("=H-12.5").unwrap(),
        MetricKey {
            target: "H".into(),
            offset: -12.5
        }
    );
    assert_eq!(MetricKey::parse("H"), Err(MetricKeyError::Syntax));
    assert_eq!(MetricKey::parse("="), Err(MetricKeyError::Syntax));
    assert_eq!(MetricKey::parse(" = "), Err(MetricKeyError::Syntax));
}

fn metric_font() -> Font {
    let mut font = crate::demo::build_demo_font();
    let h = font.rune_by_name("H").unwrap();
    let (id, layer) = (h.id, h.master_layer(0).unwrap().id);
    let width = h.master_layer(0).unwrap().width;
    font.set_layer_lsb(id, layer, 40.0);
    font.set_layer_metric(id, layer, MetricField::Width, width);
    font
}

fn metric(font: &Font, name: &str, field: MetricField) -> f64 {
    let rune = font.rune_by_name(name).unwrap();
    let layer = rune.master_layer(0).unwrap();
    font.metric_value(layer, 0, field)
}

#[test]
fn metric_keys_apply_offsets_and_follow_chains() {
    let mut font = metric_font();
    font.runes
        .iter_mut()
        .find(|rune| rune.name == "A")
        .unwrap()
        .width_key = "=I+20".into();
    let report = font.apply_metric_keys();
    assert_eq!(report.changed, 1);
    assert_eq!(report.unresolved, 0);
    assert_eq!(metric(&font, "A", MetricField::Width), 202.0);

    // H now follows I; A follows H and keeps its offset.
    font.runes
        .iter_mut()
        .find(|rune| rune.name == "H")
        .unwrap()
        .width_key = "=I".into();
    let report = font.apply_metric_keys();
    assert_eq!(
        report.changed, 1,
        "only H changes; A already resolves to 202"
    );
    assert_eq!(metric(&font, "H", MetricField::Width), 182.0);
    assert_eq!(metric(&font, "A", MetricField::Width), 202.0);
}

#[test]
fn metric_keys_apply_lsb_and_report_unknown_or_cyclic_keys() {
    let mut font = metric_font();
    {
        let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
        a.lsb_key = "=H".into();
    }
    assert_eq!(font.apply_metric_keys().changed, 1);
    assert_eq!(metric(&font, "A", MetricField::Lsb), 40.0);

    // A cycle and an unknown target are reported and leave values alone.
    let mut before = font.clone();
    {
        let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
        a.width_key = "=H".into();
        a.lsb_key = "nonsense".into();
        let h = font.runes.iter_mut().find(|rune| rune.name == "H").unwrap();
        h.width_key = "=A".into();
    }
    let width = metric(&font, "A", MetricField::Width);
    let report = font.apply_metric_keys();
    assert_eq!(report.changed, 0);
    assert_eq!(
        report.unresolved, 3,
        "cycle on A, cycle on H, bad syntax on A"
    );
    assert_eq!(metric(&font, "A", MetricField::Width), width);
    assert_eq!(metric(&font, "H", MetricField::Width), 580.0);
    assert_eq!(metric(&font, "A", MetricField::Lsb), 40.0);
    assert_eq!(
        font.runes
            .iter()
            .find(|rune| rune.name == "A")
            .unwrap()
            .lsb_key,
        "nonsense"
    );
    assert_eq!(before.apply_metric_keys().changed, 0);
}

#[test]
fn metric_keys_roundtrip_and_old_files_load_with_empty_keys() {
    let mut font = metric_font();
    {
        let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
        a.width_key = "=H+20".into();
        a.lsb_key = "=H".into();
    }
    let json = serde_json::to_value(&font).unwrap();
    let loaded: Font = serde_json::from_value(json.clone()).unwrap();
    let a = loaded.rune_by_name("A").unwrap();
    assert_eq!(a.width_key, "=H+20");
    assert_eq!(a.lsb_key, "=H");
    let record = json["runes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rune| rune["name"] == "A")
        .expect("A in JSON");
    assert_eq!(record["width_key"], "=H+20");
    assert_eq!(record["lsb_key"], "=H");

    // Older files have no key fields at all.
    let mut old = serde_json::to_value(&metric_font().runes[0]).unwrap();
    let object = old.as_object_mut().unwrap();
    object.remove("width_key");
    object.remove("lsb_key");
    let rune: Rune = serde_json::from_value(old).unwrap();
    assert!(rune.width_key.is_empty());
    assert!(rune.lsb_key.is_empty());
}

#[test]
fn changing_the_category_drops_a_stale_subcategory() {
    let mut rune = Rune::new(1, "spacecomb", Some(0x02C6));
    rune.category = Category::Mark;
    rune.sub_category = "Spacing".to_string();
    rune.set_category(Category::Mark);
    assert_eq!(
        rune.sub_category, "Spacing",
        "same category keeps the value"
    );
    rune.set_category(Category::Letter);
    assert_eq!(rune.category, Category::Letter);
    assert!(rune.sub_category.is_empty());
}

fn component_layer(anchors: Vec<Anchor>) -> Layer {
    let mut layer = Layer::new_master(1, "Regular", 0, 500.0);
    layer.shapes = vec![Shape::Path {
        path: RPath::rectangle(0.0, 0.0, 100.0, 100.0),
    }];
    layer.anchors = anchors;
    layer
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn plain_components_keep_the_exact_transform() {
    let base = component_layer(Vec::new());
    let parent = component_layer(Vec::new());
    let component = Component {
        base: "part".to_string(),
        transform: Affine {
            a: 2.0,
            b: 0.0,
            c: 1.0,
            d: 1.0,
            tx: 7.0,
            ty: 9.0,
        },
        ..Component::default()
    };
    assert_eq!(
        component.resolved_transform(&base, &parent),
        component.transform
    );
}

#[test]
fn cap_and_corner_components_keep_shape_and_anchor_position() {
    let anchor = P::new(10.0, 20.0);
    let base = component_layer(vec![Anchor {
        name: "corner".to_string(),
        pos: anchor,
    }]);
    let parent = component_layer(Vec::new());
    let transform = Affine {
        a: 2.0,
        b: 0.0,
        c: 1.0,
        d: 1.0,
        tx: 5.0,
        ty: 7.0,
    };
    for semantic in [ComponentSemantic::Cap, ComponentSemantic::Corner] {
        let component = Component {
            base: "part".to_string(),
            transform,
            semantic,
            anchor: "corner".to_string(),
            ..Component::default()
        };
        let resolved = component.resolved_transform(&base, &parent);
        let original_anchor = transform.apply(anchor);
        let resolved_anchor = resolved.apply(anchor);
        assert_close(resolved_anchor.x, original_anchor.x);
        assert_close(resolved_anchor.y, original_anchor.y);
        let x_scale = resolved.a.hypot(resolved.b);
        let y_scale = resolved.c.hypot(resolved.d);
        assert_close(x_scale, y_scale);
        assert_close(resolved.a * resolved.c + resolved.b * resolved.d, 0.0);
    }
}

#[test]
fn smart_components_align_equal_anchor_names() {
    let base = component_layer(vec![Anchor {
        name: "top".to_string(),
        pos: P::new(10.0, 20.0),
    }]);
    let parent = component_layer(vec![Anchor {
        name: "top".to_string(),
        pos: P::new(300.0, 700.0),
    }]);
    let component = Component {
        base: "part".to_string(),
        semantic: ComponentSemantic::Smart,
        anchor: "top".to_string(),
        ..Component::default()
    };
    let resolved = component.resolved_transform(&base, &parent);
    let placed = resolved.apply(P::new(10.0, 20.0));
    assert_close(placed.x, 300.0);
    assert_close(placed.y, 700.0);
}

#[test]
fn component_semantics_survive_json_and_old_files_become_plain() {
    let component = Component {
        base: "corner".to_string(),
        transform: Affine::translate(12.0, 34.0),
        semantic: ComponentSemantic::Corner,
        anchor: "corner".to_string(),
        parent_anchor: "bottom".to_string(),
        automatic: false,
    };
    let json = serde_json::to_value(&component).unwrap();
    let loaded: Component = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(loaded, component);

    let mut old = json;
    let object = old.as_object_mut().unwrap();
    object.remove("semantic");
    object.remove("anchor");
    object.remove("parentAnchor");
    let loaded: Component = serde_json::from_value(old).unwrap();
    assert_eq!(loaded.semantic, ComponentSemantic::Plain);
    assert!(loaded.anchor.is_empty());
    assert!(loaded.parent_anchor.is_empty());
}

#[test]
fn missing_anchor_and_degenerate_scale_stay_finite() {
    let base = component_layer(Vec::new());
    let parent = component_layer(Vec::new());
    let component = Component {
        base: "part".to_string(),
        semantic: ComponentSemantic::Cap,
        anchor: "missing".to_string(),
        transform: Affine {
            a: 0.0,
            b: 0.0,
            c: 0.0,
            d: 0.0,
            tx: 3.0,
            ty: 4.0,
        },
        ..Component::default()
    };
    let resolved = component.resolved_transform(&base, &parent);
    for value in [
        resolved.a,
        resolved.b,
        resolved.c,
        resolved.d,
        resolved.tx,
        resolved.ty,
    ] {
        assert!(value.is_finite());
    }
    let placed = resolved.apply(P::new(50.0, 50.0));
    assert_close(placed.x, 3.0);
    assert_close(placed.y, 4.0);
}

/// A font with a letter and accents for the automatic alignment tests:
/// A (width 600, top at 300/700), acutecomb (_top at 100/500, top at
/// 100/800) and gravecomb (_top at 50/500).
fn accent_font() -> Font {
    let mut font = Font::new("Accents");
    let add = |font: &mut Font, name: &str, width: f64, anchors: &[(&str, f64, f64)]| {
        let id = font.take_id();
        let mut rune = Rune::new(id, name, None);
        let mut layer = Layer::new_master(font.take_id(), "Regular", 0, width);
        layer.shapes.push(Shape::Path {
            path: RPath::rectangle(0.0, 0.0, width.max(100.0), 100.0),
        });
        layer.anchors = anchors
            .iter()
            .map(|(name, x, y)| Anchor {
                name: name.to_string(),
                pos: P::new(*x, *y),
            })
            .collect();
        rune.layers.push(layer);
        font.runes.push(rune);
    };
    add(&mut font, "A", 600.0, &[("top", 300.0, 700.0)]);
    add(
        &mut font,
        "acutecomb",
        0.0,
        &[("_top", 100.0, 500.0), ("top", 100.0, 800.0)],
    );
    add(&mut font, "gravecomb", 0.0, &[("_top", 50.0, 500.0)]);
    font
}

fn composite(font: &mut Font, name: &str, parts: &[&str]) {
    let id = font.take_id();
    let mut rune = Rune::new(id, name, None);
    let mut layer = Layer::new_master(font.take_id(), "Regular", 0, 0.0);
    for part in parts {
        layer.shapes.push(Shape::Component {
            component: Component {
                automatic: true,
                ..Component::new(*part)
            },
        });
    }
    rune.layers.push(layer);
    font.runes.push(rune);
}

fn offsets(font: &Font, name: &str) -> Vec<(f64, f64)> {
    let layer = font.rune_by_name(name).unwrap().master_layer(0).unwrap();
    layer
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Component { component } => {
                Some((component.transform.tx, component.transform.ty))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn automatic_components_sit_on_the_anchors_and_follow_them() {
    let mut font = accent_font();
    composite(&mut font, "Aacute", &["A", "acutecomb"]);
    assert!(font.align_components());
    // _top (100, 500) of the acute lands on top (300, 700) of the A.
    assert_eq!(offsets(&font, "Aacute"), [(0.0, 0.0), (200.0, 200.0)]);
    let width = |font: &Font| {
        font.rune_by_name("Aacute")
            .unwrap()
            .master_layer(0)
            .unwrap()
            .width
    };
    assert_eq!(width(&font), 600.0);
    assert!(!font.align_components(), "aligned layers stay put");

    // Moving the anchor of the A or widening it moves the composite along.
    let a = font.runes.iter_mut().find(|rune| rune.name == "A").unwrap();
    let layer = a.master_layer_mut(0).unwrap();
    layer.anchors[0].pos = P::new(320.0, 720.0);
    layer.width = 640.0;
    assert!(font.align_components());
    assert_eq!(offsets(&font, "Aacute"), [(0.0, 0.0), (220.0, 220.0)]);
    assert_eq!(width(&font), 640.0);
}

#[test]
fn stacked_accents_sit_on_each_other_and_composites_nest() {
    let mut font = accent_font();
    // The grave sits on the top anchor the acute brings along.
    composite(&mut font, "Aacutegrave", &["A", "acutecomb", "gravecomb"]);
    // A composite built on a composite takes its propagated anchors.
    composite(&mut font, "Aacute", &["A", "acutecomb"]);
    composite(&mut font, "Aacute_grave", &["Aacute", "gravecomb"]);
    font.align_components();
    assert_eq!(
        offsets(&font, "Aacutegrave"),
        [(0.0, 0.0), (200.0, 200.0), (250.0, 500.0)]
    );
    assert_eq!(offsets(&font, "Aacute_grave"), [(0.0, 0.0), (250.0, 500.0)]);
    let anchors = font.offered_anchors(
        font.rune_by_name("Aacute")
            .unwrap()
            .master_layer(0)
            .unwrap(),
        0,
    );
    assert_eq!(
        anchors
            .iter()
            .find(|anchor| anchor.name == "top")
            .unwrap()
            .pos,
        P::new(300.0, 1000.0)
    );
}

#[test]
fn components_without_anchors_follow_the_advance_and_manual_ones_stay() {
    let mut font = accent_font();
    composite(&mut font, "A_A", &["A", "A"]);
    composite(&mut font, "Amanual", &["A", "acutecomb"]);
    if let Some(Shape::Component { component }) = font
        .runes
        .iter_mut()
        .find(|rune| rune.name == "Amanual")
        .unwrap()
        .layers[0]
        .shapes
        .get_mut(1)
    {
        component.automatic = false;
        component.transform = Affine::translate(5.0, 6.0);
    }
    font.align_components();
    assert_eq!(offsets(&font, "A_A"), [(0.0, 0.0), (600.0, 0.0)]);
    assert_eq!(font.rune_by_name("A_A").unwrap().layers[0].width, 1200.0);
    assert_eq!(offsets(&font, "Amanual"), [(0.0, 0.0), (5.0, 6.0)]);
    // Saved files only mention the flag where it is set.
    let json = serde_json::to_string(&Component::new("A")).unwrap();
    assert!(!json.contains("automatic"), "{json}");
}

/// Roadmap 19: a layer keeps its own note through JSON, an empty note is not
/// written, and documents from before the field load with none.
#[test]
fn layer_notes_survive_json_and_old_files_have_none() {
    let layer = Layer {
        note: "Bowl too dark in the bold".to_string(),
        ..Layer::new_master(9, "Bold", 1, 520.0)
    };
    let json = serde_json::to_value(&layer).unwrap();
    assert_eq!(json["note"], "Bowl too dark in the bold");
    let loaded: Layer = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(loaded.note, layer.note);

    let mut old = json;
    old.as_object_mut().unwrap().remove("note");
    let loaded: Layer = serde_json::from_value(old).unwrap();
    assert!(loaded.note.is_empty());
    let plain = serde_json::to_value(Layer::new_master(1, "Regular", 0, 500.0)).unwrap();
    assert!(
        plain.get("note").is_none(),
        "empty notes stay out of the file"
    );
}

/// Alternative names travel with the rune; documents from before the field
/// load without any.
#[test]
fn alternative_names_survive_json_and_old_files_have_none() {
    let mut rune = Rune::new(4, "adieresis", Some(0xE4));
    rune.alt_names = vec!["a.umlaut".to_string(), "uni00E4".to_string()];
    let json = serde_json::to_value(&rune).unwrap();
    let loaded: Rune = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(loaded.alt_names, rune.alt_names);
    let mut old = json;
    old.as_object_mut().unwrap().remove("altNames");
    old.as_object_mut().unwrap().remove("alt_names");
    let loaded: Rune = serde_json::from_value(old).unwrap();
    assert!(loaded.alt_names.is_empty());
}

/// Roadmap 8: without zones set by hand every vertical metric gets one, the
/// overshoot follows the units per em, and old documents have none set.
#[test]
fn automatic_alignment_zones_follow_the_metrics() {
    let master = Master::regular(1);
    let zones: Vec<(f64, f64)> = master
        .zones(1000.0)
        .iter()
        .map(|zone| (zone.position, zone.size))
        .collect();
    assert_eq!(
        zones,
        [
            (-250.0, -16.0),
            (0.0, -16.0),
            (500.0, 16.0),
            (700.0, 16.0),
            (750.0, 16.0)
        ]
    );
    assert_eq!(Master::default_overshoot(2048.0), 33.0);
    let mut json = serde_json::to_value(&master).unwrap();
    assert!(json.get("alignmentZones").is_none());
    json.as_object_mut().unwrap().remove("alignmentZones");
    let loaded: Master = serde_json::from_value(json).unwrap();
    assert!(loaded.alignment_zones.is_empty());
    let mut set = master.clone();
    set.alignment_zones = vec![AlignmentZone {
        position: 480.0,
        size: 12.0,
    }];
    let loaded: Master = serde_json::from_value(serde_json::to_value(&set).unwrap()).unwrap();
    assert_eq!(loaded.zones(1000.0), set.alignment_zones);
}
