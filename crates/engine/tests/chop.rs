#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Chop (plan D3): cut an object at its intersections with the axe objects.
//! The left button collects the axe objects, the middle button chops a log
//! object with every axe, and the right button clears the axe list. Pieces
//! keep the attributes of the object they came from; one chop is one undo
//! step.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Arc, ObjectId, ObjectKind, PolyKind, Polyline};
use rustfig_engine::{Button, Engine, SnapMode, ToolEvent, ToolKind};
use serde_json::{json, Value};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.indicator.snap = SnapMode::Any;
    e
}

fn pts(v: &[(f64, f64)]) -> Value {
    json!(v.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>())
}

fn line(e: &mut Engine, v: &[(f64, f64)]) -> ObjectId {
    e.execute("shape.polyline", &json!({"points": pts(v)})).unwrap();
    e.doc().objects.last().unwrap().id
}

fn polygon(e: &mut Engine, v: &[(f64, f64)]) -> ObjectId {
    e.execute("shape.polygon", &json!({"points": pts(v)})).unwrap();
    e.doc().objects.last().unwrap().id
}

fn circle(e: &mut Engine, cx: f64, cy: f64, r: f64) -> ObjectId {
    e.execute("shape.circle", &json!({"cx": cx, "cy": cy, "r": r})).unwrap();
    e.doc().objects.last().unwrap().id
}

fn arc(e: &mut Engine, v: &[(f64, f64)]) -> ObjectId {
    e.execute("shape.arc", &json!({"points": pts(v)})).unwrap();
    e.doc().objects.last().unwrap().id
}

fn poly(e: &Engine, id: ObjectId) -> Polyline {
    match &e.doc().get(id).unwrap().kind {
        ObjectKind::Polyline(p) => p.clone(),
        k => panic!("not a polyline: {k:?}"),
    }
}

fn arcy(e: &Engine, id: ObjectId) -> Arc {
    match &e.doc().get(id).unwrap().kind {
        ObjectKind::Arc(a) => a.clone(),
        k => panic!("not an arc: {k:?}"),
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn snapshot(e: &Engine) -> Value {
    serde_json::to_value(e.doc()).unwrap()
}

/// The ids of the pieces a chop returned.
fn chop(e: &mut Engine, log: ObjectId, axes: &[ObjectId]) -> Result<Value, rustfig_engine::EngineError> {
    let axes: Vec<u64> = axes.iter().map(|a| a.0).collect();
    e.execute("object.chop", &json!({"id": log.0, "axes": axes}))
}

fn pieces(r: &Value) -> Vec<ObjectId> {
    r["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| ObjectId(v.as_u64().unwrap()))
        .collect()
}

#[test]
fn chops_a_line_with_a_line() {
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    let axe = line(&mut e, &[(1000.0, -500.0), (1000.0, 500.0)]);
    let before = snapshot(&e);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 2);
    assert_eq!(poly(&e, ids[0]).points, vec![p(0.0, 0.0), p(1000.0, 0.0)]);
    assert_eq!(poly(&e, ids[1]).points, vec![p(1000.0, 0.0), p(2000.0, 0.0)]);
    // The log object is gone, the axe stays; one undo step.
    assert!(e.doc().get(log).is_none());
    assert_eq!(e.doc().objects.len(), 3);
    assert_eq!(e.selection().len(), 2);
    assert!(e.undo());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn chops_a_line_with_an_arc_and_an_ellipse() {
    // A semicircular arc (upper half) crosses the line at its two ends.
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    let axe = arc(&mut e, &[(1500.0, 0.0), (1000.0, 500.0), (500.0, 0.0)]);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 3);
    assert_eq!(poly(&e, ids[0]).points, vec![p(0.0, 0.0), p(500.0, 0.0)]);
    assert_eq!(poly(&e, ids[1]).points, vec![p(500.0, 0.0), p(1500.0, 0.0)]);
    assert_eq!(poly(&e, ids[2]).points, vec![p(1500.0, 0.0), p(2000.0, 0.0)]);

    // A circle crossing the line twice does the same.
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    let axe = circle(&mut e, 1000.0, 0.0, 500.0);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 3);
    assert_eq!(poly(&e, ids[1]).points, vec![p(500.0, 0.0), p(1500.0, 0.0)]);
}

#[test]
fn chops_an_arc_with_a_line_and_a_circle_with_a_line() {
    // A semicircle chopped by a vertical line through x=750.
    let mut e = engine();
    let log = arc(&mut e, &[(1500.0, 0.0), (1000.0, 500.0), (500.0, 0.0)]);
    let axe = line(&mut e, &[(750.0, -1000.0), (750.0, 1000.0)]);
    let before = snapshot(&e);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        let a = arcy(&e, *id);
        assert!((a.center.dist(p(1000.0, 0.0))).abs() < 1e-6);
        assert!((a.center.dist(a.points[0]) - 500.0).abs() < 1.0);
        assert!(!a.pie);
    }
    assert!(e.doc().get(log).is_none());
    assert!(e.undo());
    assert_eq!(snapshot(&e), before);

    // A circle chopped by a diameter: two pie wedges.
    let mut e = engine();
    let log = circle(&mut e, 1000.0, 1000.0, 500.0);
    let axe = line(&mut e, &[(1000.0, 0.0), (1000.0, 2000.0)]);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        let a = arcy(&e, *id);
        assert!(a.pie, "circle pieces are pie wedges");
        assert!((a.center.dist(a.points[0]) - 500.0).abs() < 1.0);
    }
}

#[test]
fn a_polygon_needs_two_intersections() {
    let mut e = engine();
    let log = polygon(&mut e, &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]);
    let axe = line(&mut e, &[(500.0, 500.0), (1500.0, 500.0)]);
    let before = snapshot(&e);
    let err = chop(&mut e, log, &[axe]).unwrap_err();
    assert!(err.message.contains("two or more"), "{}", err.message);
    assert_eq!(snapshot(&e), before);

    // A line crossing the polygon twice splits it.
    let mut e = engine();
    let log = polygon(&mut e, &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]);
    let axe = line(&mut e, &[(-500.0, 500.0), (1500.0, 500.0)]);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        assert_eq!(poly(&e, *id).kind, PolyKind::Polygon);
    }
}

#[test]
fn chop_rejects_bad_log_and_axe_kinds() {
    let mut e = engine();
    let l = line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    // A text is neither a valid log nor a valid axe (splines, ellipses and
    // compounds are, since D15: see chop_extended.rs).
    e.execute("shape.text", &json!({"x": 0, "y": 3000, "text": "hi"}))
        .unwrap();
    let tx = e.doc().objects.last().unwrap().id;
    let before = snapshot(&e);
    assert!(chop(&mut e, tx, &[l]).is_err());
    assert!(chop(&mut e, l, &[tx]).is_err());
    // Unknown ids.
    assert!(chop(&mut e, ObjectId(99999), &[l]).is_err());
    assert!(chop(&mut e, l, &[ObjectId(99999)]).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn a_chop_that_does_not_intersect_changes_nothing() {
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    let axe = line(&mut e, &[(0.0, 500.0), (1000.0, 500.0)]);
    let before = snapshot(&e);
    let r = chop(&mut e, log, &[axe]).unwrap();
    assert_eq!(pieces(&r).len(), 0);
    assert_eq!(snapshot(&e), before);
}

#[test]
fn the_log_cannot_chop_itself() {
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    let before = snapshot(&e);
    let err = chop(&mut e, log, &[log]).unwrap_err();
    assert!(err.message.contains("itself"), "{}", err.message);
    assert_eq!(snapshot(&e), before);
}

#[test]
fn a_missing_axe_list_means_every_other_object() {
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    // Nothing else in the figure: no pieces.
    let r = e.execute("object.chop", &json!({"id": log.0})).unwrap();
    assert_eq!(r["pieces"], 0);
    line(&mut e, &[(500.0, -500.0), (500.0, 500.0)]);
    let r = e.execute("object.chop", &json!({"id": log.0})).unwrap();
    assert_eq!(r["pieces"], 2);
    assert!(e.execute("object.chop", &json!({"id": log.0, "axes": []})).is_err());
    assert!(e.execute("object.chop", &json!({"axes": [log.0]})).is_err());
}

// ---- the mode ------------------------------------------------------------

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Press {
        pos: p(x, y),
        button,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Release { pos: p(x, y), button }).unwrap();
}

fn hints(e: &Engine) -> [&'static str; 3] {
    let h = e.mouse_hints();
    [h.left, h.middle, h.right]
}

/// V16: xfig's Chop is Trim's left button with Trim Scope at all
/// intersections; every other object is an axe.
#[test]
fn chop_is_trim_splitting_at_all_intersections() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    line(&mut e, &[(1000.0, -500.0), (1000.0, 500.0)]);
    e.execute("tool.chop", &json!({})).unwrap();
    assert_eq!(e.tool(), ToolKind::Trim);
    assert!(e.indicator.trim_all);
    assert_eq!(hints(&e), ["split at intersections", "extend end", "fillet"]);
    // Markers on every line, arc and ellipse.
    assert_eq!(e.overlay().markers.len(), 4);
    let before = snapshot(&e);
    press(&mut e, 500.0, 0.0, Button::Left);
    assert_eq!(
        e.doc().objects.len(),
        3,
        "the horizontal line split in two, nothing removed"
    );
    assert!(e.status().contains("2 pieces"), "{}", e.status());
    assert!(e.undo());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn chop_of_an_object_that_meets_nothing_changes_nothing() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    e.execute("tool.chop", &json!({})).unwrap();
    let before = snapshot(&e);
    press(&mut e, 500.0, 0.0, Button::Left);
    assert_eq!(snapshot(&e), before);
    assert!(e.status().contains("meets no other"), "{}", e.status());
}

/// RV8: a cut through a vertex is one intersection, not one on each of the two segments
/// that meet there. A line touching a square at a corner is one intersection (refused,
/// nothing changes; it gave the square back as a turned copy); the diagonal through two
/// corners splits it into two triangles.
#[test]
fn a_cut_at_a_vertex_counts_once() {
    let square = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)];
    let mut e = engine();
    let log = polygon(&mut e, &square);
    let axe = line(&mut e, &[(1000.0, 1000.0), (2000.0, 2000.0)]);
    let before = snapshot(&e);
    let err = chop(&mut e, log, &[axe]).unwrap_err();
    assert!(err.message.contains("two or more"), "{}", err.message);
    assert_eq!(snapshot(&e), before);

    let mut e = engine();
    let log = polygon(&mut e, &square);
    let axe = line(&mut e, &[(-500.0, -500.0), (1500.0, 1500.0)]);
    let r = chop(&mut e, log, &[axe]).unwrap();
    let ids = pieces(&r);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        let mut pts = poly(&e, *id).points;
        pts.dedup();
        if pts.first() == pts.last() {
            pts.pop();
        }
        assert_eq!(pts.len(), 3, "a triangle: {pts:?}");
    }

    // An open polyline cut at its middle vertex: two pieces, no empty one between.
    let mut e = engine();
    let log = line(&mut e, &[(0.0, 0.0), (1000.0, 0.0), (2000.0, 0.0)]);
    let axe = line(&mut e, &[(1000.0, -500.0), (1000.0, 500.0)]);
    let ids = pieces(&chop(&mut e, log, &[axe]).unwrap());
    assert_eq!(ids.len(), 2);
    assert_eq!(poly(&e, ids[0]).points, vec![p(0.0, 0.0), p(1000.0, 0.0)]);
    assert_eq!(poly(&e, ids[1]).points, vec![p(1000.0, 0.0), p(2000.0, 0.0)]);
}

/// RV8: a tangent touches a circle once: Chop refuses (a tangent circle gave the point twice,
/// and the circle became one degenerate full-circle arc from the point to itself) and the
/// circle stays. Lines and circles, outside and inside.
#[test]
fn a_tangent_does_not_chop_a_circle() {
    let tangents: [fn(&mut Engine) -> ObjectId; 4] = [
        |e| line(e, &[(0.0, 500.0), (2000.0, 500.0)]),
        // Near-tangent: two points 0.4 apart, rounded to one.
        |e| line(e, &[(0.0, 500.00002), (2000.0, 500.00002)]),
        |e| circle(e, 2000.0, 1000.0, 500.0),
        |e| circle(e, 1200.0, 1000.0, 300.0),
    ];
    for t in tangents {
        let mut e = engine();
        let log = circle(&mut e, 1000.0, 1000.0, 500.0);
        let axe = t(&mut e);
        let before = snapshot(&e);
        let err = chop(&mut e, log, &[axe]).unwrap_err();
        assert!(err.message.contains("two or more"), "{}", err.message);
        assert_eq!(snapshot(&e), before);
    }
}
