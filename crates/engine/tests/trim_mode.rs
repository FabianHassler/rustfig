#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Trim mode (V16): left trims the clicked piece (or, at all intersections,
//! splits there: xfig's Chop), middle extends the clicked end, right
//! fillets a corner or two lines; the other objects are the boundaries;
//! Shift+click locates.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{ObjectKind, PolyKind};
use rustfig_engine::{Button, Engine, SnapMode, ToolEvent, ToolKind};
use serde_json::{json, Value};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.indicator.snap = SnapMode::Any;
    e.set_tool(ToolKind::Trim);
    e
}

fn line(e: &mut Engine, v: &[(f64, f64)]) {
    let pts: Vec<Value> = v.iter().map(|(x, y)| json!([x, y])).collect();
    e.execute("shape.polyline", &json!({"points": pts})).unwrap();
}

fn press(e: &mut Engine, x: f64, y: f64, button: Button, shift: bool) {
    let pos = Point::new(x, y);
    e.tool_event(ToolEvent::Press { pos, button, shift }).unwrap();
    e.tool_event(ToolEvent::Release { pos, button }).unwrap();
}

fn count(e: &Engine) -> usize {
    e.doc().objects.len()
}

#[test]
fn the_mode_has_its_command_key_and_hints() {
    let e = engine();
    assert_eq!(ToolKind::Trim.id(), "tool.trim");
    assert_eq!(ToolKind::Trim.shortcut(), "X");
    let h = e.mouse_hints();
    assert_eq!([h.left, h.middle, h.right], ["trim piece", "extend end", "fillet"]);
    assert!(ToolKind::Trim.locates());
}

#[test]
fn left_trims_the_piece_of_a_line_between_two_crossings() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (3000.0, 0.0)]);
    line(&mut e, &[(1000.0, -500.0), (1000.0, 500.0)]);
    line(&mut e, &[(2000.0, -500.0), (2000.0, 500.0)]);
    press(&mut e, 1500.0, 0.0, Button::Left, false);
    // Two pieces of the horizontal line and the two crossing lines.
    assert_eq!(count(&e), 4);
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count(&e), 3, "one undo step");
}

#[test]
fn left_trims_an_arc_and_a_spline() {
    let mut e = engine();
    e.execute("shape.arc", &json!({"points": [[0, 0], [1000, -1000], [2000, 0]]}))
        .unwrap();
    line(&mut e, &[(500.0, -2000.0), (500.0, 500.0)]);
    line(&mut e, &[(1500.0, -2000.0), (1500.0, 500.0)]);
    press(&mut e, 1000.0, -1000.0, Button::Left, false);
    assert!(count(&e) >= 4, "arc pieces remain: {}", count(&e));

    let mut e = engine();
    e.execute(
        "shape.spline",
        &json!({"points": [[0, 0], [1000, 600], [2000, 0], [3000, 600]], "closed": false, "kind": "x"}),
    )
    .unwrap();
    line(&mut e, &[(700.0, -800.0), (700.0, 1500.0)]);
    line(&mut e, &[(2300.0, -800.0), (2300.0, 1500.0)]);
    let before = count(&e);
    press(&mut e, 1500.0, 300.0, Button::Left, false);
    assert!(count(&e) > before, "the spline became pieces: {}", count(&e));
}

#[test]
fn middle_extends_the_clicked_end_to_the_boundary() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    line(&mut e, &[(2000.0, -500.0), (2000.0, 500.0)]);
    press(&mut e, 900.0, 0.0, Button::Middle, false);
    assert_eq!(points(&e, 0), vec![(0.0, 0.0), (2000.0, 0.0)]);
}

fn points(e: &Engine, i: usize) -> Vec<(f64, f64)> {
    match &e.doc().objects[i].kind {
        ObjectKind::Polyline(l) => l.points.iter().map(|p| (p.x, p.y)).collect(),
        k => panic!("not a polyline: {k:?}"),
    }
}

#[test]
fn right_near_a_corner_rounds_it_with_the_bar_radius() {
    let mut e = engine();
    e.indicator.fillet_radius = 0.5; // inches: 600 Fig units
    line(&mut e, &[(0.0, 0.0), (2400.0, 0.0), (2400.0, 2400.0)]);
    press(&mut e, 2400.0, 0.0, Button::Right, false);
    let pts = points(&e, 0);
    assert_eq!(pts.first(), Some(&(0.0, 0.0)));
    assert_eq!(pts.last(), Some(&(2400.0, 2400.0)));
    assert!(
        pts.contains(&(1800.0, 0.0)) && pts.contains(&(2400.0, 600.0)),
        "{pts:?}"
    );
    // Every arc point is 600 from the center (1800, 600).
    for &(x, y) in &pts[1..pts.len() - 1] {
        let r = (x - 1800.0).hypot(y - 600.0);
        assert!((r - 600.0).abs() < 1.0, "{x},{y}: {r}");
    }
    assert!(!pts.contains(&(2400.0, 0.0)), "the corner is gone");
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(points(&e, 0).len(), 3, "one undo step");
}

#[test]
fn a_box_corner_rounded_makes_a_polygon() {
    let mut e = engine();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    )
    .unwrap();
    press(&mut e, 0.0, 0.0, Button::Right, false);
    let ObjectKind::Polyline(l) = &e.doc().objects[0].kind else {
        panic!("a polyline")
    };
    assert_eq!(l.kind, PolyKind::Polygon);
    assert!(l.points.len() > 4);
}

#[test]
fn right_on_two_lines_joins_them_with_an_arc() {
    let mut e = engine();
    e.indicator.fillet_radius = 0.5;
    line(&mut e, &[(0.0, 0.0), (1800.0, 0.0)]);
    line(&mut e, &[(3000.0, 600.0), (3000.0, 3000.0)]);
    press(&mut e, 600.0, 0.0, Button::Right, false);
    assert_eq!(e.mouse_hints().right, "second line");
    assert_eq!(e.overlay().picked.len(), 1);
    press(&mut e, 3000.0, 2000.0, Button::Right, false);
    assert_eq!(count(&e), 3, "two lines and the arc");
    // The horizontal line is extended to 2400, the vertical trimmed to 600.
    assert_eq!(points(&e, 0), vec![(0.0, 0.0), (2400.0, 0.0)]);
    assert_eq!(points(&e, 1), vec![(3000.0, 600.0), (3000.0, 3000.0)]);
    let ObjectKind::Arc(a) = &e.doc().objects[2].kind else {
        panic!("an arc")
    };
    // Fig stores whole units: the arc's middle point rounds, its center moves by one at most.
    assert!(
        (a.center.x - 2400.0).abs() <= 1.5 && (a.center.y - 600.0).abs() <= 1.5,
        "{:?}",
        a.center
    );
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count(&e), 2, "one undo step");
    assert_eq!(points(&e, 0), vec![(0.0, 0.0), (1800.0, 0.0)]);
}

#[test]
fn radius_zero_makes_two_lines_meet() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    line(&mut e, &[(2000.0, -1000.0), (2000.0, -200.0)]);
    let r = e
        .execute(
            "object.fillet",
            &json!({"id": e.doc().objects[0].id.0, "x": 500, "y": 0,
                    "id2": e.doc().objects[1].id.0, "x2": 2000, "y2": -800, "radius": 0}),
        )
        .unwrap();
    assert_eq!(r["ids"].as_array().map(Vec::len), Some(2), "no arc");
    assert_eq!(points(&e, 0), vec![(0.0, 0.0), (2000.0, 0.0)]);
    assert_eq!(points(&e, 1), vec![(2000.0, -1000.0), (2000.0, 0.0)]);
}

#[test]
fn a_fillet_that_cannot_be_made_changes_nothing() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (1000.0, 0.0)]);
    line(&mut e, &[(0.0, 500.0), (1000.0, 500.0)]);
    line(&mut e, &[(0.0, 2000.0), (300.0, 2000.0), (300.0, 2300.0)]);
    let ids: Vec<u64> = e.doc().objects.iter().map(|o| o.id.0).collect();
    let before = serde_json::to_string(e.doc()).unwrap();
    // Parallel lines never meet.
    let err = e
        .execute(
            "object.fillet",
            &json!({"id": ids[0], "x": 500, "y": 0, "id2": ids[1], "x2": 500, "y2": 500}),
        )
        .unwrap_err();
    assert!(err.message.contains("parallel"), "{}", err.message);
    // A radius larger than the corner's sides.
    let err = e
        .execute(
            "object.fillet",
            &json!({"id": ids[2], "x": 300, "y": 2000, "radius": 5}),
        )
        .unwrap_err();
    assert!(err.message.contains("too large"), "{}", err.message);
    // Out of range and not finite.
    for r in [json!(-1), json!(1000), json!("x")] {
        assert!(e
            .execute(
                "object.fillet",
                &json!({"id": ids[2], "x": 300, "y": 2000, "radius": r})
            )
            .is_err());
    }
    assert_eq!(serde_json::to_string(e.doc()).unwrap(), before);
}

#[test]
fn shift_click_only_locates() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    let before = serde_json::to_string(e.doc()).unwrap();
    for b in [Button::Left, Button::Middle, Button::Right] {
        press(&mut e, 1000.0, 0.0, b, true);
    }
    assert_eq!(serde_json::to_string(e.doc()).unwrap(), before);
    assert_eq!(e.mouse_hints_with(true).left, "locate object");
}

#[test]
fn a_click_on_nothing_changes_nothing() {
    let mut e = engine();
    line(&mut e, &[(0.0, 0.0), (2000.0, 0.0)]);
    for b in [Button::Left, Button::Middle, Button::Right] {
        press(&mut e, 1000.0, 5000.0, b, false);
    }
    assert_eq!(count(&e), 1);
}
