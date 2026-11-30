//! The bundled example project must load and re-save through the same
//! Document API the application uses.

use std::path::{Path, PathBuf};

use runes::document::Document;
use runes::model::{LayerKind, Shape};

fn example_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/examples/specimen.runes")
}

#[test]
fn bundled_example_loads_and_roundtrips_without_semantic_changes() {
    let path = example_path();
    let original = std::fs::read(&path).expect("bundled specimen exists");

    let mut doc = Document::open(&path).expect("bundled specimen loads");
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    assert!(!doc.dirty, "loading does not mark the document dirty");
    assert_eq!(
        std::fs::read(&path).expect("read after open"),
        original,
        "opening must not rewrite the source file"
    );

    assert_eq!(doc.font.family_name, "Runes Specimen");
    assert_eq!(doc.font.version_major, 1);
    assert_eq!(doc.font.version_minor, 0);
    let a = doc.font.rune_by_name("A").expect("A exists");
    assert_eq!(a.layers.len(), 2, "master plus backup layer");
    assert_eq!(
        a.layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Backup)
            .count(),
        1
    );
    let master = a.master_layer(0).expect("master layer");
    assert_eq!(master.shapes.len(), 2, "outline and counter");
    assert_eq!(master.anchors.len(), 2, "named anchors");
    assert_eq!(master.anchors[0].name, "top");
    assert_eq!(master.anchors[1].name, "bottom");

    let contours = runes::render::layer_contours(&doc.font, master, 0);
    assert_eq!(contours.len(), 2);
    assert!(contours.iter().all(|contour| contour.closed));

    let colon = doc.font.rune_by_name("colon").expect("colon exists");
    let colon_master = colon.master_layer(0).expect("colon master");
    assert_eq!(colon_master.shapes.len(), 2);
    assert!(colon_master
        .shapes
        .iter()
        .all(|shape| matches!(shape, Shape::Component { .. })));

    let dir = std::env::temp_dir().join("runes-example-roundtrip");
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("specimen-copy.runes");
    doc.save_as(&copy).expect("save the example copy");
    assert!(!doc.dirty);
    let saved = std::fs::read(&copy).expect("saved copy");

    let reloaded = Document::open(&copy).expect("saved copy loads");
    assert_eq!(
        doc.font, reloaded.font,
        "all ids, layers, contours, anchors and metadata survive save and reload"
    );
    assert_eq!(
        std::fs::read(&copy).expect("read after reload"),
        saved,
        "reloading does not rewrite the saved copy"
    );
    assert_eq!(
        std::fs::read(&path).expect("read after roundtrip"),
        original,
        "the bundled example itself stays untouched"
    );
    let _ = std::fs::remove_file(&copy);
}
