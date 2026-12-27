#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV3: texts and files survive a round trip; Copy, rotation and panels keep
//! to the document they belong to.

use rustfig_engine::Engine;
use rustfig_model::ObjectKind;
use serde_json::json;

fn rect(e: &mut Engine) -> u64 {
    e.execute(
        "shape.rectangle",
        &json!({"x": 600, "y": 600, "width": 300, "height": 300}),
    )
    .unwrap()["id"]
        .as_u64()
        .unwrap()
}

fn text(e: &mut Engine) -> u64 {
    e.execute("shape.text", &json!({"x": 600, "y": 1800, "text": "abc"}))
        .unwrap()["id"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_text_stays_one_line() {
    let mut e = Engine::new();
    let id = text(&mut e);
    for bad in ["two\nlines", "cr\rhere"] {
        let r = e.execute("object.set_attributes", &json!({"ids": [id], "text": bad}));
        assert!(r.is_err(), "{bad:?} was taken");
    }
    let texts: Vec<String> = e
        .doc()
        .objects
        .iter()
        .filter_map(|o| match &o.kind {
            ObjectKind::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["abc"]);
}

#[test]
fn the_name_line_is_not_doubled_by_a_comment_edit() {
    let mut e = Engine::new();
    let id = rect(&mut e);
    e.execute("object.set_attributes", &json!({"ids": [id], "name": "door"}))
        .unwrap();
    // A comment that carries a name line (typed or pasted from a file):
    // the line is dropped, the name stays the object's own.
    e.execute(
        "object.set_attributes",
        &json!({"ids": [id], "comment": format!("{} other\nmy note", rustfig_engine::NAME_COMMENT)}),
    )
    .unwrap();
    let o = &e.doc().objects[0];
    assert_eq!(o.comments, vec!["my note".to_string()]);
    assert_eq!(o.name(), Some("door"));
    // Fig 3.2 keeps it as one comment line.
    let fig = e.execute("file.export_data", &json!({"format": "fig32"})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(fig.matches(rustfig_engine::NAME_COMMENT).count(), 1, "{fig}");
}

#[test]
fn copy_with_nothing_chosen_keeps_the_cut_buffer() {
    let mut e = Engine::new();
    let id = rect(&mut e);
    e.execute("edit.copy", &json!({"ids": [id]})).unwrap();
    assert_eq!(e.clipboard().len(), 1);
    let r = e.execute("edit.copy", &json!({"ids": []})).unwrap();
    assert_eq!(r["copied"], 0);
    assert_eq!(e.clipboard().len(), 1, "an empty Copy emptied the cut buffer");
    // Cut with nothing chosen: "nothing to delete", and the buffer stays.
    let _ = e.execute("edit.cut", &json!({"ids": []}));
    assert_eq!(e.clipboard().len(), 1, "an empty Cut emptied the cut buffer");
    assert_eq!(e.doc().objects.len(), 1);
}

#[test]
fn a_picture_turns_only_by_quarter_turns() {
    let dir = std::env::temp_dir().join(format!("rustfig-rv3-pic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.xpm");
    std::fs::write(
        &path,
        "/* XPM */\nstatic char *a[] = {\n\"4 2 2 1\",\n\"a c #000000\",\n\"b c #ffffff\",\n\"aaaa\",\n\"bbbb\"};\n",
    )
    .unwrap();
    let mut e = Engine::new();
    let id = e
        .execute(
            "shape.picture",
            &json!({"path": path.to_string_lossy(), "x": 0, "y": 0, "width": 1200, "height": 600}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    assert!(e
        .execute("transform.rotate", &json!({"ids": [id], "angle": 30}))
        .is_err());
    // In a compound too (xfig: "Invalid rotation angle for this compound object").
    let r = rect(&mut e);
    let c = e.execute("object.group", &json!({"ids": [id, r]})).unwrap()["id"]
        .as_u64()
        .unwrap();
    assert!(e
        .execute("transform.rotate", &json!({"ids": [c], "angle": 45}))
        .is_err());
    e.execute("transform.rotate", &json!({"ids": [c], "angle": 90}))
        .unwrap();
    // What is saved reads back whole, as Fig 4 and as Fig 3.2.
    let data = e.execute("file.save_data", &json!({"format": "fig"})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    rustfig_format::read_any(data.as_bytes()).unwrap();
    let data = e.execute("file.export_data", &json!({"format": "fig32"})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    rustfig_format::read_fig(data.as_bytes()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_and_open_start_another_document_generation() {
    let mut e = Engine::new();
    rect(&mut e);
    let g0 = e.document_generation();
    e.execute("doc.set_comment", &json!({"comment": "x"})).ok();
    rect(&mut e);
    assert_eq!(e.document_generation(), g0, "an edit is the same document");
    e.execute("file.new", &json!({})).unwrap();
    let g1 = e.document_generation();
    assert_ne!(g1, g0);
    let data = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";
    e.execute("file.open_data", &json!({"data": data, "name": "a.fig"}))
        .unwrap();
    assert_ne!(e.document_generation(), g1);
}

/// V6: Save as Fig 3.2 (the export "fig32") lists what it changes: widths
/// with tenths, depths past 999; a figure Fig 3.2 holds whole lists nothing.
#[test]
fn save_as_fig_3_2_lists_its_changes() {
    let mut e = Engine::new();
    e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 600}))
        .unwrap();
    let r = e.execute("file.export_data", &json!({"format": "fig32"})).unwrap();
    assert!(r["data"].as_str().unwrap().starts_with("#FIG 3.2"));
    assert!(
        r.get("warnings")
            .is_none_or(|w| w.as_array().is_some_and(Vec::is_empty)),
        "{r}"
    );
    e.execute(
        "shape.polyline",
        &json!({"points": [[0, 0], [600, 600]], "thickness": 1.5, "depth": 5000}),
    )
    .unwrap();
    let r = e.execute("file.export_data", &json!({"format": "fig32"})).unwrap();
    let w = r["warnings"].to_string();
    assert!(w.contains("line width rounded"), "{w}");
    assert!(w.contains("depths past 999"), "{w}");
    let (doc, _) = rustfig_format::read_fig_messages(
        r["data"].as_str().unwrap().as_bytes(),
        rustfig_format::TextEncoding::Auto,
    )
    .unwrap();
    assert_eq!(doc.objects.len(), 2);
}
