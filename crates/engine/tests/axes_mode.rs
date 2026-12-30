#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Axes mode (V16): left x/y axes from an origin, middle axes crossing in a
//! box's middle, right 3D axes with an oblique x; arrowheads at the tips and
//! LaTeX labels beyond them, glued into one compound.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Object, ObjectKind};
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    let pos = Point::new(x, y);
    e.tool_event(ToolEvent::Press {
        pos,
        button,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Release { pos, button }).unwrap();
}

fn engine() -> Engine {
    let mut e = Engine::new();
    e.execute("tool.axes", &json!({})).unwrap();
    e
}

/// An axis line: start, tip, has an arrow.
type Line = (Point, Point, bool);

/// The axis lines and the label texts.
fn parts(o: &Object) -> (Vec<Line>, Vec<(String, Point)>) {
    let ObjectKind::Compound(c) = &o.kind else {
        panic!("not a compound")
    };
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    for m in &c.objects {
        match &m.kind {
            ObjectKind::Polyline(p) => lines.push((p.points[0], p.points[1], p.forward_arrow.is_some())),
            ObjectKind::Text(t) => texts.push((t.text.clone(), t.origin)),
            _ => panic!("unexpected member"),
        }
    }
    (lines, texts)
}

#[test]
fn xy_axes_by_two_clicks() {
    let mut e = engine();
    assert_eq!(e.tool(), ToolKind::Axes);
    let h = e.mouse_hints();
    assert_eq!((h.left, h.middle, h.right), ("x/y axes", "crossing axes", "3D axes"));
    press(&mut e, 1200.0, 4800.0, Button::Left);
    assert_eq!(e.mouse_hints().left, "axes' tips");
    e.tool_event(ToolEvent::Move {
        pos: Point::new(4800.0, 1200.0),
    })
    .unwrap();
    assert_eq!(e.overlay().preview.len(), 1);
    press(&mut e, 4800.0, 1200.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 1);
    let (lines, texts) = parts(&e.doc().objects[0]);
    assert_eq!(
        lines,
        vec![
            (Point::new(1200.0, 4800.0), Point::new(4800.0, 4800.0), true),
            (Point::new(1200.0, 4800.0), Point::new(1200.0, 1200.0), true)
        ]
    );
    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0].0, "$x$");
    assert!(texts[0].1.x > 4800.0);
    assert_eq!(texts[1].0, "$y$");
    assert!(texts[1].1.y < 1200.0);
    let ObjectKind::Compound(c) = &e.doc().objects[0].kind else {
        panic!()
    };
    let ObjectKind::Text(t) = &c.objects[1].kind else {
        panic!()
    };
    assert!(
        t.flags & rustfig_engine::model::text_flags::SPECIAL != 0,
        "a LaTeX text"
    );
    assert!(!e.tool_busy());
    assert!(e.undo());
    assert!(e.doc().objects.is_empty());
}

#[test]
fn xy_axes_by_a_drag_and_without_arrows() {
    let mut e = engine();
    e.execute("indicator.set", &json!({"axes_arrows": false})).unwrap();
    let (a, b) = (Point::new(0.0, 2400.0), Point::new(2400.0, 0.0));
    e.tool_event(ToolEvent::Press {
        pos: a,
        button: Button::Left,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Move { pos: b }).unwrap();
    e.tool_event(ToolEvent::Release {
        pos: b,
        button: Button::Left,
    })
    .unwrap();
    let (lines, _) = parts(&e.doc().objects[0]);
    assert!(lines.iter().all(|l| !l.2));
}

#[test]
fn crossing_axes_and_3d() {
    let mut e = engine();
    press(&mut e, 0.0, 0.0, Button::Middle);
    // Another button does nothing.
    press(&mut e, 2400.0, 1200.0, Button::Left);
    press(&mut e, 2400.0, 1200.0, Button::Middle);
    let (lines, _) = parts(&e.doc().objects[0]);
    assert_eq!(
        lines,
        vec![
            (Point::new(0.0, 600.0), Point::new(2400.0, 600.0), true),
            (Point::new(1200.0, 1200.0), Point::new(1200.0, 0.0), true)
        ]
    );
    // 3D: origin, x (down to the left at 225 degrees), y, z.
    press(&mut e, 3600.0, 3600.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "x tip");
    press(&mut e, 2400.0, 4800.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "y tip");
    press(&mut e, 6000.0, 3600.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "z tip");
    press(&mut e, 3600.0, 1200.0, Button::Right);
    let (lines, texts) = parts(&e.doc().objects[1]);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].1, Point::new(2400.0, 4800.0));
    assert_eq!(lines[1].1, Point::new(6000.0, 3600.0));
    assert_eq!(lines[2].1, Point::new(3600.0, 1200.0));
    assert_eq!(
        texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["$x$", "$y$", "$z$"]
    );
}

#[test]
fn the_command_checks_its_input() {
    let mut e = Engine::new();
    e.execute("shape.axes", &json!({"axes": [[0, 0, 1200, 0]], "labels": ["$t$"]}))
        .unwrap();
    for bad in [
        json!({"axes": []}),
        json!({"axes": [[0, 0, 0, 0]]}),
        json!({"axes": [[0, 0, 1, 1], [0, 0, 1, 1], [0, 0, 1, 1], [0, 0, 1, 1]]}),
        json!({"axes": [[0, 0, 1]]}),
        json!({"axes": [[0, 0, 100, 0]], "labels": [3]}),
        json!({"axes": "x"}),
    ] {
        assert!(e.execute("shape.axes", &bad).is_err(), "{bad}");
    }
}

/// The tick marks and numbers in the axes' last member.
fn ticks(o: &Object) -> (usize, Vec<String>) {
    let ObjectKind::Compound(c) = &o.kind else {
        panic!("not a compound")
    };
    let Some(ObjectKind::Compound(t)) = c.objects.last().map(|m| &m.kind) else {
        return (0, Vec::new());
    };
    let marks = t
        .objects
        .iter()
        .filter(|m| matches!(m.kind, ObjectKind::Polyline(_)))
        .count();
    let numbers = t
        .objects
        .iter()
        .filter_map(|m| match &m.kind {
            ObjectKind::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    (marks, numbers)
}

#[test]
fn ticks_at_the_bar_spacing_numbered() {
    let mut e = engine();
    // Off to start with.
    press(&mut e, 1200.0, 4800.0, Button::Left);
    press(&mut e, 4800.0, 1200.0, Button::Left);
    assert_eq!(ticks(e.doc().objects.last().unwrap()).0, 0);
    // Every half inch: 1 to 5 on each 3-inch axis (6 sits under the arrowhead).
    e.execute("indicator.set", &json!({"axes_ticks": 0.5})).unwrap();
    press(&mut e, 1200.0, 4800.0, Button::Left);
    press(&mut e, 4800.0, 1200.0, Button::Left);
    let (marks, numbers) = ticks(e.doc().objects.last().unwrap());
    assert_eq!(marks, 10);
    assert_eq!(numbers.iter().filter(|n| *n == "$1$").count(), 2);
    assert!(numbers.contains(&"$5$".to_string()) && !numbers.contains(&"$6$".to_string()));
    // Crossing axes count both ways from the crossing; numbers off.
    e.execute("indicator.set", &json!({"axes_numbers": false})).unwrap();
    press(&mut e, 1200.0, 1200.0, Button::Middle);
    press(&mut e, 4800.0, 4800.0, Button::Middle);
    let (marks, numbers) = ticks(e.doc().objects.last().unwrap());
    // -3 (the open end) to 2 on each axis, without 0 and 3 (the arrowhead).
    assert_eq!(marks, 10);
    assert!(numbers.is_empty());
    // Out of range, refused.
    assert!(e
        .execute("shape.axes", &json!({"axes": [[0, 0, 1200, 0]], "ticks": 11}))
        .is_err());
}

#[test]
fn axes_become_an_empty_plot_with_the_same_frame() {
    let mut e = engine();
    e.execute("indicator.set", &json!({"axes_ticks": 0.5})).unwrap();
    // x from -1 to 2 ticks, y from 0 to 3 (half-inch ticks), crossing at (2400, 4800).
    let id = e
        .execute(
            "shape.axes",
            &json!({"axes": [[1800, 4800, 3600, 4800], [2400, 4800, 2400, 3000]], "labels": ["$t$", "$v$"]}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    e.execute("plot.from_axes", &json!({ "id": id })).unwrap();
    assert_eq!(e.doc().objects.len(), 1);
    let got = e.execute("plot.get", &json!({ "id": id })).unwrap();
    let spec = &got["spec"];
    assert_eq!(
        (&spec["xmin"], &spec["xmax"], &spec["ymin"], &spec["ymax"]),
        (&json!(-1.0), &json!(2.0), &json!(0.0), &json!(3.0))
    );
    assert_eq!(spec["axes"], "origin");
    assert_eq!((&spec["xlabel"], &spec["ylabel"]), (&json!("$t$"), &json!("$v$")));
    assert_eq!(got["frame"], json!([1800.0, 3000.0, 3600.0, 4800.0]));
    // One undo step back to the axes.
    assert!(e.undo());
    assert!(e.doc().objects[0].extras.as_ref().unwrap().annotation.is_some());
    // 3D axes and other objects refuse.
    let a3 = e
        .execute(
            "shape.axes",
            &json!({"axes": [[0, 0, -600, 600], [0, 0, 1200, 0], [0, 0, 0, -1200]], "kind": "3d"}),
        )
        .unwrap()["id"]
        .clone();
    assert!(e.execute("plot.from_axes", &json!({ "id": a3 })).is_err());
    let line = e
        .execute("shape.polyline", &json!({"points": [[0, 0], [100, 100]]}))
        .unwrap()["id"]
        .clone();
    assert!(e.execute("plot.from_axes", &json!({ "id": line })).is_err());
}
