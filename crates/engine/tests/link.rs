#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Links (V16, Connect): a line between two objects that follows them, in
//! the same undo step; saved in Fig 4 as `link` with `id=` on its objects.

use rustfig_engine::geom::Point;
use rustfig_engine::model::annotation::{Annotation, LinkEnd, LinkKind};
use rustfig_engine::model::{Object, ObjectKind};
use rustfig_engine::Engine;
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn add(e: &mut Engine, cmd: &str, p: serde_json::Value) -> u64 {
    e.execute(cmd, &p).unwrap()["id"].as_u64().unwrap()
}

/// Two boxes, 1200 wide, one at x 0, one at x 3600.
fn two_boxes() -> (Engine, u64, u64) {
    let mut e = Engine::new();
    let a = add(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    );
    let b = add(
        &mut e,
        "shape.rectangle",
        json!({"x": 3600, "y": 0, "width": 1200, "height": 1200}),
    );
    (e, a, b)
}

fn object(e: &Engine, id: u64) -> Object {
    (*e.doc().objects.iter().find(|o| o.id.0 == id).unwrap().clone()).clone()
}

fn points(o: &Object) -> Vec<Point> {
    match &o.kind {
        ObjectKind::Polyline(l) => l.points.clone(),
        k => panic!("not a line: {k:?}"),
    }
}

fn link_of(o: &Object) -> Option<Annotation> {
    o.extras.as_ref().and_then(|x| x.annotation.clone())
}

#[test]
fn a_straight_link_runs_between_the_outlines() {
    let (mut e, a, b) = two_boxes();
    let l = add(&mut e, "shape.link", json!({"from": a, "to": b}));
    assert_eq!(
        points(&object(&e, l)),
        vec![Point::new(1200.0, 600.0), Point::new(3600.0, 600.0)]
    );
    assert!(matches!(
        link_of(&object(&e, l)),
        Some(Annotation::Link {
            kind: LinkKind::Straight,
            ..
        })
    ));
}

#[test]
fn moving_an_end_reroutes_in_the_same_undo_step() {
    let (mut e, a, b) = two_boxes();
    let l = add(&mut e, "shape.link", json!({"from": a, "to": b}));
    e.execute("transform.move", &json!({"ids": [b], "dx": 0, "dy": 2400}))
        .unwrap();
    let pts = points(&object(&e, l));
    // From the center (600, 600) toward (4200, 3000): leaves box a on its
    // right side, enters box b on its left or top.
    assert_eq!(pts.len(), 2);
    assert_eq!(pts[0].x, 1200.0);
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(
        points(&object(&e, l)),
        vec![Point::new(1200.0, 600.0), Point::new(3600.0, 600.0)]
    );
}

#[test]
fn elbow_and_curved_links_and_fixed_ends() {
    let (mut e, a, b) = two_boxes();
    e.execute("transform.move", &json!({"ids": [b], "dx": 0, "dy": 1200}))
        .unwrap();
    let el = add(&mut e, "shape.link", json!({"from": a, "to": b, "kind": "elbow"}));
    let pts = points(&object(&e, el));
    assert_eq!(pts.len(), 4);
    for w in pts.windows(2) {
        assert!(w[0].x == w[1].x || w[0].y == w[1].y, "not orthogonal: {pts:?}");
    }
    let cu = add(&mut e, "shape.link", json!({"from": a, "to": b, "kind": "curved"}));
    assert!(points(&object(&e, cu)).len() > 4);
    let fx = add(
        &mut e,
        "shape.link",
        json!({"from": a, "to": b, "from_at": [0.5, 1.0], "to_at": [0.0, 0.0]}),
    );
    assert_eq!(
        points(&object(&e, fx)),
        vec![Point::new(600.0, 1200.0), Point::new(3600.0, 1200.0)]
    );
}

#[test]
fn a_free_end_moves_with_the_link() {
    let (mut e, a, _) = two_boxes();
    let l = add(&mut e, "shape.link", json!({"from": a, "to": [3600, 3600]}));
    e.execute("transform.move", &json!({"ids": [l], "dx": 1200, "dy": 0}))
        .unwrap();
    match link_of(&object(&e, l)) {
        Some(Annotation::Link {
            to: LinkEnd::Free(p), ..
        }) => assert_eq!(p, Point::new(4800.0, 3600.0)),
        o => panic!("{o:?}"),
    }
    // The object end stays on box a.
    assert!(points(&object(&e, l))[0].x <= 1200.0);
}

#[test]
fn deleting_an_end_leaves_a_plain_line() {
    let (mut e, a, b) = two_boxes();
    let l = add(&mut e, "shape.link", json!({"from": a, "to": b}));
    e.execute("edit.delete", &json!({"ids": [b]})).unwrap();
    let o = object(&e, l);
    assert!(link_of(&o).is_none());
    assert_eq!(points(&o).len(), 2);
}

#[test]
fn links_are_saved_with_ids_and_read_back() {
    let (mut e, a, b) = two_boxes();
    let _c = add(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 3600, "width": 1200, "height": 1200}),
    );
    add(
        &mut e,
        "shape.link",
        json!({"from": b, "to": a, "kind": "elbow", "forward_arrow": true}),
    );
    let text = write_fig4(e.doc());
    assert!(text.contains(" id=1"), "{text}");
    assert!(text.contains(" id=2"), "{text}");
    assert!(
        text.contains("link ") && text.contains("from=2") && text.contains("to=1") && text.contains("kind=elbow"),
        "{text}"
    );
    // The unlinked box has no id.
    assert_eq!(text.matches(" id=").count(), 2, "{text}");
    let (doc, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let link = doc.objects.last().unwrap();
    match link_of(link) {
        Some(Annotation::Link {
            from: LinkEnd::Object { id: f, .. },
            to: LinkEnd::Object { id: t, .. },
            kind,
        }) => {
            assert_eq!(kind, LinkKind::Elbow);
            assert_eq!(doc.get(f).unwrap().geometry_bbox().min.x, 3600.0);
            assert_eq!(doc.get(t).unwrap().geometry_bbox().min.x, 0.0);
        }
        o => panic!("{o:?}"),
    }
    assert_eq!(write_fig4(&doc), text);
}

#[test]
fn a_link_to_a_missing_object_reads_as_a_line() {
    let text = "#FIG 4.0\nbox 0 0 1200 1200 id=1\nlink 1200 600 3600 600 from=1 to=7\n";
    let (doc, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert_eq!(doc.objects.len(), 2);
    assert!(link_of(&doc.objects[1]).is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn bad_link_params_are_refused() {
    let (mut e, a, _) = two_boxes();
    for p in [
        json!({"from": a, "to": a}),
        json!({"from": a, "to": 999}),
        json!({"from": a, "to": [1, 2, 3]}),
        json!({"from": [0, 0], "to": [0, 0]}),
        json!({"from": a, "to": [5000, 5000], "to_at": [0.5, 0.5]}),
        json!({"from": a, "to": [5000, 5000], "from_at": [2, 0]}),
        json!({"from": a, "to": [5000, 5000], "kind": "wavy"}),
    ] {
        assert!(e.execute("shape.link", &p).is_err(), "{p}");
    }
}
