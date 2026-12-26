#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Color commands: parsing, the figure's colors by name (V3), recent
//! colors, and figure colors surviving a save and reopen in the Fig file.

use rustfig_engine::Engine;
use serde_json::json;

fn run(e: &mut Engine, id: &str, p: serde_json::Value) -> serde_json::Value {
    e.execute(id, &p).unwrap()
}

#[test]
fn parse_hex_and_x11_names() {
    let mut e = Engine::new();
    assert_eq!(run(&mut e, "color.parse", json!({"text": "#ff8000"}))["rgb"], "#ff8000");
    assert_eq!(run(&mut e, "color.parse", json!({"text": "#f80"}))["rgb"], "#ff8800");
    let r = run(&mut e, "color.parse", json!({"text": "Dark Orange"}));
    assert_eq!(r["rgb"], "#ff8c00");
    let r = run(&mut e, "color.parse", json!({"text": "#00ff00"}));
    assert_eq!(
        (r["h"].as_f64(), r["s"].as_f64(), r["v"].as_f64()),
        (Some(120.0), Some(100.0), Some(100.0))
    );
    assert!(e.execute("color.parse", &json!({"text": "nonsense"})).is_err());
    let r = run(&mut e, "color.from_hsv", json!({"h": 240, "s": 100, "v": 100}));
    assert_eq!(r["rgb"], "#0000ff");
    let r = run(&mut e, "color.names", json!({"prefix": "darko", "limit": 3}));
    assert!(!r["names"].as_array().unwrap().is_empty());
}

#[test]
fn figure_colors_by_name() {
    let mut e = Engine::new();
    run(&mut e, "color.define", json!({"name": "signal", "rgb": "#102030"}));
    assert!(
        e.execute("color.define", &json!({"name": "signal", "rgb": "red"}))
            .is_err(),
        "taken"
    );
    assert!(
        e.execute("color.define", &json!({"name": "2bad", "rgb": "red"}))
            .is_err(),
        "bad name"
    );
    assert!(e
        .execute("color.define", &json!({"name": "ok", "rgb": "nocolor"}))
        .is_err());
    run(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 600, "height": 600, "pen_color": "signal"}),
    );
    let pen = |e: &Engine| match &e.doc().objects[0].kind {
        rustfig_model::ObjectKind::Polyline(p) => e.doc().rgb(p.style.pen_color).to_hex(),
        _ => panic!("box"),
    };
    assert_eq!(pen(&e), "#102030");
    // The object follows the color's value and its name.
    run(&mut e, "color.set", json!({"color": "signal", "rgb": "red"}));
    assert_eq!(pen(&e), "#ff0000");
    run(&mut e, "color.rename", json!({"color": "signal", "name": "alarm"}));
    let l = run(&mut e, "color.list", json!({}));
    assert_eq!(l["colors"][0]["name"], "alarm");
    assert_eq!(l["colors"][0]["used"], true);
    assert!(e
        .execute("color.set", &json!({"color": "signal", "rgb": "red"}))
        .is_err());
    // Deleting keeps the objects' look: they get the value.
    run(&mut e, "color.delete", json!({"color": "alarm"}));
    assert!(e.doc().colors.is_empty());
    assert_eq!(pen(&e), "#ff0000");
    run(&mut e, "edit.undo", json!({}));
    assert_eq!(e.doc().colors.len(), 1, "undo gives the color back");
    // Built-in names and xfig's standard numbers work everywhere; user
    // color numbers are gone.
    run(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 600, "height": 600, "pen_color": "gray50", "fill_color": 4}),
    );
    assert!(e
        .execute(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 6, "height": 6, "pen_color": 33})
        )
        .is_err());
}

#[test]
fn many_colors_are_fine() {
    let mut e = Engine::new();
    for i in 0..700 {
        run(
            &mut e,
            "color.define",
            json!({"name": format!("c{i}"), "rgb": format!("#{:06x}", 0x100000 + i)}),
        );
        run(
            &mut e,
            "shape.rectangle",
            json!({"x": i, "y": 0, "width": 6, "height": 6, "pen_color": format!("#{:06x}", 0x200000 + i)}),
        );
    }
    assert_eq!(e.doc().colors.len(), 700);
    // Fig 3.2 keeps 512 of them; the save says how many took the nearest.
    let dir = std::env::temp_dir().join(format!("rustfig-v3-many-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("many.fig");
    let r = run(&mut e, "file.save", json!({"path": path.to_string_lossy()}));
    assert_eq!(r["colors_merged"], 700 + 700 - 512, "{r}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn recent_colors_newest_first_unique_capped() {
    let mut e = Engine::new();
    for i in 0..20 {
        run(&mut e, "color.use", json!({"rgb": format!("#0000{i:02x}")}));
    }
    run(&mut e, "color.use", json!({"rgb": "#000005"}));
    let r = run(&mut e, "color.recent", json!({}));
    let l = r["colors"].as_array().unwrap();
    assert_eq!(l.len(), 12);
    assert_eq!(l[0], "#000005");
    assert_eq!(l.iter().filter(|c| *c == "#000005").count(), 1);
    run(&mut e, "color.use", json!({"color": "red"}));
    assert_eq!(run(&mut e, "color.recent", json!({}))["colors"][0], "#ff0000");
    assert!(e.prefs_dirty);
}

#[test]
fn figure_colors_survive_save_and_reopen() {
    let mut e = Engine::new();
    run(&mut e, "color.define", json!({"name": "sea", "rgb": "#336699"}));
    let c = "sea";
    run(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 600, "height": 600, "fill_color": c, "area_fill": 20}),
    );
    let dir = std::env::temp_dir().join(format!("rustfig-e4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("c.fig");
    run(&mut e, "file.save", json!({"path": path.to_string_lossy()}));
    let mut f = Engine::new();
    run(&mut f, "file.open", json!({"path": path.to_string_lossy()}));
    assert_eq!(f.doc().colors.len(), 1);
    assert_eq!(f.doc().colors[0].rgb.to_hex(), "#336699");
    assert_eq!(f.doc().colors[0].name, "sea");
    std::fs::remove_dir_all(&dir).ok();
}
