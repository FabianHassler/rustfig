#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV35 (review 2026-12-23): the edit panel applies only what was changed.

use egui::vec2;
use egui_kittest::Harness;
use rustfig_engine::Engine;
use rustfig_geom::Point;
use rustfig_model::{Color, ObjectKind};
use rustfig_ui_egui::dialogs::{changed_params, ScriptedDialogs};
use rustfig_ui_egui::App;
use serde_json::json;
use std::sync::Arc;

fn harness(app: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 1000.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app);
    h.run_steps(3);
    h
}

fn app() -> App {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a
}

/// Change only the pen color in the panel of object `i`.
fn recolor(h: &mut Harness<'static, App>, i: usize) {
    {
        let app = h.state_mut();
        let id = app.engine.doc().objects[i].id;
        app.dialogs.open_edit(&app.engine, id);
    }
    h.run_steps(2);
    h.state_mut().dialogs.edit.as_mut().unwrap().pen = rustfig_model::Color::xfig(4);
    h.run_steps(3);
}

/// An ellipse keeps the start and end points of its file, a box under
/// white keeps its tint and an object its comment lines in their order
/// when only the pen color changes (they were all rewritten).
#[test]
fn apply_changes_only_what_was_changed() {
    let mut h = harness(app());
    let e = &mut h.state_mut().engine;
    e.execute("shape.ellipse", &json!({"cx": 1200, "cy": 1200, "rx": 600, "ry": 300}))
        .unwrap();
    e.execute(
        "shape.rectangle",
        &json!({"x": 3000, "y": 0, "width": 600, "height": 300}),
    )
    .unwrap();
    {
        let doc = e.doc_mut();
        let o = Arc::make_mut(&mut doc.objects[0]);
        o.comments = vec!["first".into(), "rustfig-name: oval".into(), String::new()];
        if let ObjectKind::Ellipse(el) = &mut o.kind {
            el.start = Point::new(1000.0, 1100.0);
            el.end = Point::new(1500.0, 1400.0);
        }
        let o = Arc::make_mut(&mut doc.objects[1]);
        if let ObjectKind::Polyline(p) = &mut o.kind {
            p.style.fill_color = Color::xfig(7);
            p.style.area_fill = 30;
        }
    }
    let comments = h.state().engine.doc().objects[0].comments.clone();
    recolor(&mut h, 0);
    h.state_mut().dialogs.edit = None;
    recolor(&mut h, 1);
    let doc = h.state().engine.doc();
    let ObjectKind::Ellipse(el) = &doc.objects[0].kind else {
        panic!()
    };
    assert_eq!(el.style.pen_color, Color::xfig(4), "the pen color was applied");
    assert_eq!(
        (el.start, el.end),
        (Point::new(1000.0, 1100.0), Point::new(1500.0, 1400.0))
    );
    assert_eq!(doc.objects[0].comments, comments);
    let ObjectKind::Polyline(p) = &doc.objects[1].kind else {
        panic!()
    };
    assert_eq!(p.style.pen_color, Color::xfig(4));
    assert_eq!(p.style.area_fill, 30);
}

/// A value read with others (the fill color and its fill) goes with them.
#[test]
fn values_read_together_go_together() {
    let start = json!({"ids": [1], "pen_color": 0, "fill_color": 1, "area_fill": 30, "depth": 50});
    let now = json!({"ids": [1], "pen_color": 0, "fill_color": 7, "area_fill": 30, "depth": 50});
    assert_eq!(
        changed_params(&now, Some(&start)),
        json!({"ids": [1], "fill_color": 7, "area_fill": 30})
    );
    assert_eq!(changed_params(&start, Some(&start)), json!({"ids": [1]}));
}
