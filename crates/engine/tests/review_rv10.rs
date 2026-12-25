#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV10 (review 2026-12-23): File New undone gives the figure back with its
//! name, restacking always gets in front of (behind) the others and makes no
//! empty undo step, transformed copies keep the figure's stacking order.

use rustfig_engine::model::ObjectId;
use rustfig_engine::Engine;
use serde_json::json;

fn rect(e: &mut Engine, x: i32, depth: i32) -> ObjectId {
    e.execute("shape.rectangle", &json!({"x": x, "y": 0, "width": 600, "height": 600}))
        .unwrap();
    let id = e.doc().objects.last().unwrap().id;
    e.execute("arrange.set_depth", &json!({"ids": [id.0], "depth": depth}))
        .unwrap();
    id
}

fn depth(e: &Engine, id: ObjectId) -> i32 {
    e.doc().get(id).unwrap().depth()
}

/// xfig's `undo_load`: New's undo swaps the figure and its file name back.
#[test]
fn undoing_new_gives_the_figure_back_with_its_name() {
    let mut e = Engine::new();
    rect(&mut e, 0, 50);
    e.set_path(Some("/somewhere/drawing.fig".into()));
    let generation = e.document_generation();
    e.execute("file.new", &json!({})).unwrap();
    assert!(e.doc().objects.is_empty());
    assert_eq!(e.path(), None);
    assert!(!e.is_modified(), "a new, empty figure has nothing to save");
    let new_generation = e.document_generation();
    assert!(new_generation != generation);

    assert!(e.undo());
    assert_eq!(e.doc().objects.len(), 1);
    assert_eq!(e.path(), Some("/somewhere/drawing.fig"));
    assert!(e.document_generation() != new_generation, "another figure for the UI");

    assert!(e.redo());
    assert!(e.doc().objects.is_empty());
    assert_eq!(e.path(), None);
    assert!(e.undo());
    assert_eq!(e.path(), Some("/somewhere/drawing.fig"));

    // An ordinary edit's undo leaves the name alone.
    rect(&mut e, 2000, 40);
    e.set_path(Some("/elsewhere.fig".into()));
    assert!(e.undo());
    assert_eq!(e.path(), Some("/elsewhere.fig"));
}

#[test]
fn to_front_makes_room_at_depth_zero() {
    let mut e = Engine::new();
    let a = rect(&mut e, 0, 0);
    let b = rect(&mut e, 1000, 10);
    let t = rect(&mut e, 2000, 50);
    e.execute("arrange.to_front", &json!({"ids": [t.0]})).unwrap();
    assert_eq!(depth(&e, t), 0);
    assert_eq!((depth(&e, a), depth(&e, b)), (1, 11), "the others moved back one");

    // Already in front: nothing changes, and no undo step is made.
    let undo_before = e.can_undo();
    let doc = e.doc().clone();
    let r = e.execute("arrange.to_front", &json!({"ids": [t.0]})).unwrap();
    assert_eq!(r["count"], 0);
    assert_eq!(e.doc(), &doc);
    assert!(e.undo() && undo_before);
    assert_eq!(depth(&e, t), 50, "the one undo step was the real restack");
}

#[test]
fn to_back_goes_past_999() {
    // Depths have no upper limit (V3): the target goes one behind, nothing moves.
    let mut e = Engine::new();
    let a = rect(&mut e, 0, 999);
    let t = rect(&mut e, 1000, 50);
    e.execute("arrange.to_back", &json!({"ids": [t.0]})).unwrap();
    assert_eq!((depth(&e, t), depth(&e, a)), (1000, 999));
    // Alone in the figure: nothing to get behind.
    let mut e = Engine::new();
    let t = rect(&mut e, 0, 50);
    assert_eq!(
        e.execute("arrange.to_back", &json!({"ids": [t.0]})).unwrap()["count"],
        0
    );
    assert_eq!(depth(&e, t), 50);
}

#[test]
fn copies_keep_the_figures_order() {
    let mut e = Engine::new();
    let a = rect(&mut e, 0, 50);
    let b = rect(&mut e, 300, 50);
    e.execute(
        "transform.flip_horizontal",
        &json!({"ids": [b.0, a.0, b.0], "copy": true}),
    )
    .unwrap();
    let objs = &e.doc().objects;
    assert_eq!(objs.len(), 4, "each object copied once");
    // The copies come in a's, then b's order: a's copy is the mirror of the left box.
    let x = |i: usize| objs[i].geometry_bbox().min.x;
    assert!(x(2) > x(3), "{} {}", x(2), x(3));
}
