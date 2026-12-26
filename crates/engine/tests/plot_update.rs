#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! plot.update moves and resizes the frame, merges the changed settings
//! over the kept ones (curves by position), data files are read beside the
//! figure, and tick numbers can stand on the frame's opposite edge.

use rustfig_engine::Engine;
use rustfig_model::{Justify, Object, ObjectId, ObjectKind, Text};
use serde_json::json;

fn members(o: &Object) -> &[Object] {
    match &o.kind {
        ObjectKind::Compound(c) => &c.objects,
        _ => panic!("not a compound"),
    }
}

fn texts<'a>(o: &'a Object, part: &str) -> Vec<&'a Text> {
    members(o)
        .iter()
        .filter(|m| m.comments.iter().any(|c| c.ends_with(part)))
        .filter_map(|m| match &m.kind {
            ObjectKind::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

fn frame(e: &mut Engine, id: u64) -> Vec<f64> {
    let g = e.execute("plot.get", &json!({"id": id})).unwrap();
    g["frame"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}

#[test]
fn update_moves_and_resizes_the_frame() {
    let mut e = Engine::new();
    let r = e.execute("plot.add", &json!({"expr": "x", "x": 0, "y": 0})).unwrap();
    let id = r["id"].as_u64().unwrap();
    let size = |e: &Engine| texts(e.doc().get(ObjectId(id)).unwrap(), "number")[0].size;
    let before = size(&e);
    e.execute("plot.update", &json!({"id": id, "x": 600, "y": 300, "width": 2400}))
        .unwrap();
    assert_eq!(frame(&mut e, id), [600.0, 300.0, 3000.0, 3300.0]);
    e.execute("plot.update", &json!({"id": id, "rect": [100, 200, 1300, 1400]}))
        .unwrap();
    assert_eq!(frame(&mut e, id), [100.0, 200.0, 1300.0, 1400.0]);
    // The numbers keep their size.
    assert_eq!(size(&e), before);
    assert!(e.execute("plot.update", &json!({"id": id, "rect": [0, 0, 1]})).is_err());
    assert!(e.execute("plot.update", &json!({"id": id, "width": 1})).is_err());
}

#[test]
fn update_keeps_curve_styles_it_does_not_change() {
    let mut e = Engine::new();
    let r = e
        .execute(
            "plot.add",
            &json!({"curves": [{"expr": "x", "line": "dashed", "style_val": 6, "pen_color": 1},
                               {"expr": "2*x", "marker": "circle"}]}),
        )
        .unwrap();
    let id = r["id"].as_u64().unwrap();
    let r = e
        .execute(
            "plot.update",
            &json!({"id": id, "curves": [{"pen_color": 4}, {"bogus": 1}]}),
        )
        .unwrap();
    assert!(r["warnings"].to_string().contains("bogus"), "{r}");
    let g = e.execute("plot.get", &json!({"id": id})).unwrap();
    let c = &g["spec"]["curves"];
    assert_eq!(c[0]["pen_color"], "red");
    assert_eq!(c[0]["line"], "dashed");
    assert_eq!(c[0]["style_val"], 6.0);
    assert_eq!(c[0]["expr"], "x");
    assert_eq!(c[1]["marker"], "circle");
    // A new source drops the old one but keeps the style.
    e.execute(
        "plot.update",
        &json!({"id": id, "curves": [{"xt": "t", "yt": "t*t"}, {}]}),
    )
    .unwrap();
    let g = e.execute("plot.get", &json!({"id": id})).unwrap();
    assert_eq!(g["spec"]["curves"][0]["expr"], "");
    assert_eq!(g["spec"]["curves"][0]["line"], "dashed");
    // A shorter list drops curves; replace_curves takes the list as given.
    e.execute("plot.update", &json!({"id": id, "curves": [{}]})).unwrap();
    let g = e.execute("plot.get", &json!({"id": id})).unwrap();
    assert_eq!(g["spec"]["curves"].as_array().unwrap().len(), 1);
    e.execute(
        "plot.update",
        &json!({"id": id, "replace_curves": true, "curves": [{"expr": "x"}]}),
    )
    .unwrap();
    let g = e.execute("plot.get", &json!({"id": id})).unwrap();
    assert!(g["spec"]["curves"][0]["line"].is_null());
}

#[test]
fn data_files_are_read_beside_the_figure() {
    let dir = std::env::temp_dir().join(format!("rustfig-plotdata-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let name = format!("plotdata-{}.dat", std::process::id());
    std::fs::write(dir.join(&name), "0 0\n1 1\n2 4\n").unwrap();
    let mut e = Engine::new();
    // Not saved yet: the working directory, where the file is not.
    assert!(e.execute("plot.add", &json!({"mode": "data", "file": name})).is_err());
    let fig = dir.join("f.fig");
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let r = e.execute("plot.add", &json!({"mode": "data", "file": name})).unwrap();
    assert_eq!(r["points"], 3);
    let r = e.execute("plot.add", &json!({"curves": [{"file": name}]})).unwrap();
    assert_eq!(r["points"], 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn numbers_on_the_opposite_edge() {
    let mut e = Engine::new();
    let r = e
        .execute(
            "plot.add",
            &json!({"expr": "x", "x": 0, "y": 0, "width": 2400, "height": 2400, "ylabel": "Y", "xlabel": "X",
                    "yticks": {"side": "right"}, "xticks": {"side": "top"}}),
        )
        .unwrap();
    let o = e.doc().get(ObjectId(r["id"].as_u64().unwrap())).unwrap();
    let nums = texts(o, "number");
    let (right, top): (Vec<&&Text>, Vec<&&Text>) = nums.iter().partition(|t| t.justify == Justify::Left);
    assert!(!right.is_empty() && right.iter().all(|t| t.origin.x > 2400.0));
    assert!(!top.is_empty() && top.iter().all(|t| t.origin.y < 0.0));
    let labels = texts(o, "label");
    assert!(labels.iter().any(|t| t.text == "Y" && t.origin.x > 2400.0));
    assert!(labels.iter().any(|t| t.text == "X" && t.origin.y < 0.0));
    let one = nums.len();
    let g = e.execute("plot.get", &json!({"id": r["id"]})).unwrap();
    assert_eq!(g["spec"]["yticks"]["side"], "opposite");
    // Both edges: twice the numbers of one.
    let r = e
        .execute(
            "plot.add",
            &json!({"expr": "x", "width": 2400, "height": 2400, "yticks": {"side": "both"}, "xticks": {"side": "both"}}),
        )
        .unwrap();
    let o = e.doc().get(ObjectId(r["id"].as_u64().unwrap())).unwrap();
    assert_eq!(texts(o, "number").len(), 2 * one);
    assert!(e
        .execute("plot.add", &json!({"expr": "x", "yticks": {"side": "middle"}}))
        .is_err());
}
