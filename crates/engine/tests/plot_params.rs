#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Plot parameters as scripts give them: colors as text, ticks made manual
//! by a step, the font size, and the y label clear of LaTeX numbers.

use rustfig_engine::Engine;
use rustfig_model::{Object, ObjectId, ObjectKind, Text};
use serde_json::{json, Value};

fn parts<'a>(o: &'a Object, part: &str) -> Vec<&'a Object> {
    let ObjectKind::Compound(c) = &o.kind else { panic!() };
    c.objects
        .iter()
        .filter(|m| {
            m.comments
                .iter()
                .any(|c| c.trim_end().ends_with(&format!("part: {part}")))
        })
        .collect()
}

fn texts<'a>(o: &'a Object, part: &str) -> Vec<&'a Text> {
    parts(o, part)
        .into_iter()
        .filter_map(|m| match &m.kind {
            ObjectKind::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

fn add(e: &mut Engine, extra: Value) -> (ObjectId, Value) {
    let mut p = json!({"expr": "x", "xmin": 0, "xmax": 4, "ymin": -4, "ymax": 0, "x": 1200, "y": 1200,
                       "width": 4000, "height": 2500});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    let r = e.execute("plot.add", &p).unwrap();
    (ObjectId(r["id"].as_u64().unwrap()), r)
}

#[test]
fn curve_colors_may_be_text() {
    let mut e = Engine::new();
    let (id, _) = add(
        &mut e,
        json!({"curves": [{"expr": "x", "pen_color": "#257de0", "fill": {"color": "red"}}]}),
    );
    let rgb = e
        .doc()
        .colors
        .iter()
        .find(|c| c.rgb.to_hex() == "#257de0")
        .map(|c| c.number)
        .expect("the color was added");
    let o = e.doc().get(id).unwrap();
    let curve = parts(o, "curve");
    assert!(
        curve
            .iter()
            .any(|m| matches!(&m.kind, ObjectKind::Polyline(p) if p.style.pen_color.0 == rgb)),
        "the curve has the color"
    );
    // The top-level default and plot.update take text too.
    e.execute("plot.update", &json!({"id": id.0, "pen_color": "#00ff00"}))
        .unwrap();
    assert!(e
        .execute("plot.update", &json!({"id": id.0, "pen_color": "no such color"}))
        .is_err());
}

#[test]
fn a_step_makes_the_ticks_manual() {
    let mut e = Engine::new();
    let (auto, _) = add(&mut e, json!({}));
    let (stepped, r) = add(&mut e, json!({"xticks": {"step": 1}}));
    let n = |e: &Engine, id: ObjectId| {
        texts(e.doc().get(id).unwrap(), "number")
            .iter()
            .filter(|t| t.justify == rustfig_model::Justify::Center)
            .count()
    };
    assert_eq!(n(&e, stepped), 5, "0, 1, ..., 4");
    assert_eq!(n(&e, auto), 9, "automatic: 0, 0.5, ..., 4");
    assert_eq!(r["warnings"], json!([]));
    // Said otherwise: a warning, not silence.
    let (_, r) = add(&mut e, json!({"xticks": {"step": 1, "manual": false}}));
    assert!(r["warnings"].to_string().contains("manual"), "{}", r["warnings"]);
    // plot.update too.
    e.execute("plot.update", &json!({"id": auto.0, "xticks": {"step": 1}}))
        .unwrap();
    assert_eq!(n(&e, auto), 5);
}

#[test]
fn the_font_size_is_a_parameter() {
    let mut e = Engine::new();
    let (id, _) = add(&mut e, json!({"xlabel": "x", "font_size": 20}));
    let o = e.doc().get(id).unwrap();
    assert_eq!(texts(o, "label")[0].size, 20.0);
    assert!(texts(o, "number").iter().all(|t| t.size == 16.0));
    assert!(e.execute("plot.add", &json!({"expr": "x", "font_size": 500})).is_err());
}

#[test]
fn the_y_label_clears_latex_numbers() {
    let mut e = Engine::new();
    let (id, _) = add(&mut e, json!({"ylabel": "y", "latex": true, "latex_numbers": true}));
    let o = e.doc().get(id).unwrap();
    let label = texts(o, "label")[0].origin.x;
    // The widest number, $-3.5$ at 9.6 pt as TeX sets it (a minus sign
    // 0.778 em, digits 0.5, the point 0.278), right-justified at the ticks.
    let right = texts(o, "number").iter().find(|t| t.text == "$-3.5$").unwrap().origin.x;
    let left = right - 2.056 * 9.6 * 1200.0 / 72.0;
    // The label's baseline, its descent (a fifth of its height) further right, clears it.
    let label_h = 12.0 * 1200.0 / 72.0 * 0.75;
    assert!(label + 0.2 * label_h < left, "label {label}, numbers from {left}");
}
