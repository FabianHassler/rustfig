#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Array mode (V16): click an object, then left places a grid (the
//! pointer sets the step), middle copies round the center clicked next,
//! right copies along the path clicked next; Glue Group glues the result.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Object, ObjectKind};
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button,
        shift: false,
    })
    .unwrap();
}

fn moved(e: &mut Engine, x: f64, y: f64) {
    e.tool_event(ToolEvent::Move { pos: Point::new(x, y) }).unwrap();
}

fn center(o: &Object) -> Point {
    let b = o.geometry_bbox();
    Point::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)
}

fn circle(e: &mut Engine, cx: f64, cy: f64) {
    e.execute("shape.circle", &json!({"cx": cx, "cy": cy, "r": 100}))
        .unwrap();
}

#[test]
fn left_places_a_grid_glued_into_one_compound() {
    let mut e = Engine::new();
    e.execute("tool.array", &json!({})).unwrap();
    assert_eq!(e.tool(), ToolKind::Array);
    let h = e.mouse_hints();
    assert_eq!(
        (h.left, h.middle, h.right),
        ("row or grid", "around a center", "along a path")
    );
    circle(&mut e, 1200.0, 1200.0);
    e.execute("indicator.set", &json!({"num_x_copies": 3, "num_y_copies": 2}))
        .unwrap();
    press(&mut e, 1300.0, 1200.0, Button::Left);
    assert_eq!(e.mouse_hints().left, "place");
    moved(&mut e, 2500.0, 1800.0);
    // The preview shows the five copies.
    assert_eq!(e.overlay().preview.len(), 5);
    press(&mut e, 2500.0, 1800.0, Button::Left);
    let objs = &e.doc().objects;
    assert_eq!(objs.len(), 1);
    let ObjectKind::Compound(c) = &objs[0].kind else {
        panic!("one compound")
    };
    assert_eq!(c.objects.len(), 6);
    let mut centers: Vec<(i64, i64)> = c
        .objects
        .iter()
        .map(|o| {
            let p = center(o);
            (p.x.round() as i64, p.y.round() as i64)
        })
        .collect();
    centers.sort_unstable();
    assert_eq!(
        centers,
        [
            (1200, 1200),
            (1200, 1800),
            (2400, 1200),
            (2400, 1800),
            (3600, 1200),
            (3600, 1800)
        ]
    );
    // One undo step.
    assert!(e.undo());
    assert_eq!(e.doc().objects.len(), 1);
    assert!(matches!(e.doc().objects[0].kind, ObjectKind::Ellipse(_)));
}

#[test]
fn middle_copies_round_the_center() {
    let mut e = Engine::new();
    e.execute("tool.array", &json!({})).unwrap();
    circle(&mut e, 2400.0, 1200.0);
    e.execute("indicator.set", &json!({"num_copies": 3, "array_group": false}))
        .unwrap();
    press(&mut e, 2500.0, 1200.0, Button::Middle);
    assert_eq!(e.mouse_hints().middle, "center");
    // Another button does nothing while the middle one goes on.
    press(&mut e, 1200.0, 1200.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 1);
    press(&mut e, 1200.0, 1200.0, Button::Middle);
    let objs = &e.doc().objects;
    assert_eq!(objs.len(), 4);
    // Evenly round, counter-clockwise on the page: up, left, down.
    let c: Vec<Point> = objs.iter().skip(1).map(|o| center(o)).collect();
    assert!(c[0].dist(Point::new(1200.0, 0.0)) < 1.0, "{c:?}");
    assert!(c[1].dist(Point::new(0.0, 1200.0)) < 1.0, "{c:?}");
    assert!(c[2].dist(Point::new(1200.0, 2400.0)) < 1.0, "{c:?}");
}

#[test]
fn polar_rotate_turns_the_copies_or_keeps_them() {
    let mut e = Engine::new();
    e.execute("shape.polyline", &json!({"points": [[2400, 1200], [3000, 1200]]}))
        .unwrap();
    let id = e.doc().objects[0].id.0;
    let first = |e: &Engine, i: usize| match &e.doc().objects[i].kind {
        ObjectKind::Polyline(p) => p.points.clone(),
        _ => panic!("line"),
    };
    let r = e
        .execute(
            "edit.array_polar",
            &json!({"ids": [id], "cx": 1200, "cy": 1200, "copies": 1, "angle": 90, "group": false}),
        )
        .unwrap();
    assert_eq!(r["count"], 1);
    // Turned: the copy points up.
    let p = first(&e, 1);
    assert!(
        (p[0].x - p[1].x).abs() < 1.0 && (p[0].y - p[1].y).abs() > 500.0,
        "{p:?}"
    );
    e.execute(
        "edit.array_polar",
        &json!({"ids": [id], "cx": 1200, "cy": 1200, "copies": 1, "angle": 90, "rotate": false, "group": false}),
    )
    .unwrap();
    // Kept: still horizontal, its middle moved round.
    let p = first(&e, 2);
    assert!((p[0].y - p[1].y).abs() < 1.0, "{p:?}");
    let mid = Point::new((p[0].x + p[1].x) / 2.0, (p[0].y + p[1].y) / 2.0);
    assert!(mid.dist(Point::new(1200.0, -300.0)) < 1.0, "{mid:?}");
}

#[test]
fn right_copies_along_the_path() {
    let mut e = Engine::new();
    e.execute("tool.array", &json!({})).unwrap();
    circle(&mut e, 600.0, 600.0);
    e.execute("shape.polyline", &json!({"points": [[0, 2400], [4800, 2400]]}))
        .unwrap();
    e.execute("indicator.set", &json!({"num_copies": 5, "array_group": false}))
        .unwrap();
    press(&mut e, 700.0, 600.0, Button::Right);
    // Not on a path: a message, still waiting.
    press(&mut e, 3000.0, 4000.0, Button::Right);
    assert_eq!(e.doc().objects.len(), 2);
    moved(&mut e, 2400.0, 2400.0);
    assert_eq!(e.overlay().preview.len(), 5);
    press(&mut e, 2400.0, 2400.0, Button::Right);
    let objs = &e.doc().objects;
    assert_eq!(objs.len(), 7);
    let xs: Vec<i64> = objs.iter().skip(2).map(|o| center(o).x.round() as i64).collect();
    assert_eq!(xs, [0, 1200, 2400, 3600, 4800]);
    assert!(objs.iter().skip(2).all(|o| (center(o).y - 2400.0).abs() < 1.0));
}

#[test]
fn bad_requests_fail_and_change_nothing() {
    let mut e = Engine::new();
    circle(&mut e, 600.0, 600.0);
    let id = e.doc().objects[0].id.0;
    for p in [
        json!({"ids": [id], "cx": 0, "cy": 0, "angle": 0}),
        json!({"ids": [id], "cx": 0, "cy": 0, "copies": 0}),
        json!({"ids": [id], "cx": 0, "cy": 0, "copies": 100}),
        json!({"ids": [id], "cx": "a", "cy": 0}),
        json!({"ids": [], "cx": 0, "cy": 0}),
    ] {
        assert!(e.execute("edit.array_polar", &p).is_err(), "{p}");
    }
    for p in [
        json!({"ids": [id], "path": id}),
        json!({"ids": [id], "path": 9999}),
        json!({"ids": [id], "path": -1}),
    ] {
        assert!(e.execute("edit.array_path", &p).is_err(), "{p}");
    }
    assert_eq!(e.doc().objects.len(), 1);
}
