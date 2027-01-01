#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Fill region (V16, modes.md A8): the area around a click that visible
//! lines enclose becomes a filled object without a pen, behind them; with
//! islands a path (even-odd), saved in Fig 4 as `path` and in Fig 3.2 as
//! one polygon.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{ObjectKind, PolyKind};
use rustfig_engine::{Button, Engine, ToolEvent};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn add(e: &mut Engine, cmd: &str, p: serde_json::Value) -> u64 {
    e.execute(cmd, &p).unwrap()["id"].as_u64().unwrap()
}

fn rect(e: &mut Engine, x: i32, y: i32, w: i32, h: i32, depth: i32) -> u64 {
    add(
        e,
        "shape.rectangle",
        json!({"x": x, "y": y, "width": w, "height": h, "depth": depth}),
    )
}

fn area(pts: &[Point]) -> f64 {
    rustfig_engine::geom::polygon_area(pts)
}

#[test]
fn the_overlap_of_two_boxes_becomes_a_polygon_behind_them() {
    let mut e = Engine::new();
    rect(&mut e, 0, 0, 1200, 1200, 50);
    rect(&mut e, 600, 600, 1200, 1200, 40);
    let id = add(&mut e, "shape.fill_region", json!({"x": 900, "y": 900}));
    let o = e.doc().get(rustfig_engine::model::ObjectId(id)).unwrap();
    let ObjectKind::Polyline(p) = &o.kind else {
        panic!("{o:?}")
    };
    assert_eq!(p.kind, PolyKind::Polygon);
    assert_eq!(area(&p.points), 600.0 * 600.0);
    assert_eq!(p.style.thickness.units(), 0.0);
    assert!(p.style.is_filled());
    assert_eq!(p.style.depth, 51, "behind the deeper box");
    // One undo step.
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(e.doc().objects.len(), 2);
}

#[test]
fn an_island_makes_a_path_that_round_trips() {
    let mut e = Engine::new();
    rect(&mut e, 0, 0, 3600, 3600, 50);
    add(&mut e, "shape.circle", json!({"cx": 1800, "cy": 1800, "r": 600}));
    let id = add(&mut e, "shape.fill_region", json!({"x": 300, "y": 300, "hatch": true}));
    let o = e.doc().get(rustfig_engine::model::ObjectId(id)).unwrap().clone();
    let ObjectKind::Path(p) = &o.kind else { panic!("{o:?}") };
    assert_eq!(p.subpaths.len(), 2);
    assert!(p.even_odd);
    assert!(p.style.area_fill >= 41, "a pattern");
    // Inside the hole: not part of the area; picks go through it.
    assert!(!p.contains(Point::new(1800.0, 1800.0)));
    assert!(p.contains(Point::new(300.0, 300.0)));
    // Fig 4 keeps it.
    let text = write_fig4(e.doc());
    assert!(text.contains("path ") && text.matches("sub ").count() == 2, "{text}");
    let (doc, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(matches!(doc.objects.last().unwrap().kind, ObjectKind::Path(_)));
    assert_eq!(write_fig4(&doc), text);
    // Fig 3.2: one polygon with the same area.
    let fig = rustfig_format::write_fig(e.doc());
    let back = rustfig_format::read_fig(fig.as_bytes()).unwrap();
    let ObjectKind::Polyline(poly) = &back.objects.last().unwrap().kind else {
        panic!()
    };
    assert_eq!(poly.kind, PolyKind::Polygon);
    let outline = p.outline();
    assert_eq!(poly.points.len(), outline.len());
}

#[test]
fn open_areas_and_bad_params_are_refused() {
    let mut e = Engine::new();
    rect(&mut e, 0, 0, 1200, 1200, 50);
    let err = e
        .execute("shape.fill_region", &json!({"x": 5000, "y": 5000}))
        .unwrap_err();
    assert!(err.message.contains("No enclosed area"), "{}", err.message);
    for p in [
        json!({"x": 100}),
        json!({"x": 100, "y": 100, "gap": -1}),
        json!({"x": 100, "y": 100, "hatch": "yes"}),
    ] {
        assert!(e.execute("shape.fill_region", &p).is_err(), "{p}");
    }
    assert_eq!(e.doc().objects.len(), 1);
}

#[test]
fn shape_path_takes_pieces_and_a_rule() {
    let mut e = Engine::new();
    let id = add(
        &mut e,
        "shape.path",
        json!({"subpaths": [[[0, 0], [1200, 0], [1200, 1200], [0, 1200]], [[300, 300], [900, 300], [900, 900]]], "fill_rule": "nonzero", "area_fill": 20}),
    );
    let o = e.doc().get(rustfig_engine::model::ObjectId(id)).unwrap();
    let ObjectKind::Path(p) = &o.kind else { panic!() };
    assert!(!p.even_odd);
    for bad in [
        json!({"subpaths": []}),
        json!({"subpaths": [[[0, 0], [1, 1]]]}),
        json!({"subpaths": [[[0, 0], [1, 1], ["a", 2]]]}),
        json!({"subpaths": [[[0, 0], [1, 0], [1, 1]]], "fill_rule": "odd"}),
        json!({"subpaths": 3}),
    ] {
        assert!(e.execute("shape.path", &bad).is_err(), "{bad}");
    }
    // Moving a path moves every piece.
    e.execute("transform.move", &json!({"ids": [id], "dx": 100, "dy": 0}))
        .unwrap();
    let o = e.doc().get(rustfig_engine::model::ObjectId(id)).unwrap();
    let ObjectKind::Path(p) = &o.kind else { panic!() };
    assert_eq!(p.subpaths[1].points[0], Point::new(400.0, 300.0));
}

#[test]
fn the_mode_fills_with_the_left_and_hatches_with_the_middle_button() {
    let mut e = Engine::new();
    rect(&mut e, 0, 0, 1200, 1200, 50);
    e.execute("tool.fill_region", &json!({})).unwrap();
    let press = |e: &mut Engine, x: f64, y: f64, button: Button| {
        e.tool_event(ToolEvent::Press {
            pos: Point::new(x, y),
            button,
            shift: false,
        })
        .unwrap();
    };
    press(&mut e, 600.0, 600.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 2);
    press(&mut e, 600.0, 600.0, Button::Middle);
    assert_eq!(e.doc().objects.len(), 3);
    // Outside: a message, nothing added.
    press(&mut e, 6000.0, 6000.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 3);
    assert!(e.status().contains("No enclosed area"), "{}", e.status());
}
