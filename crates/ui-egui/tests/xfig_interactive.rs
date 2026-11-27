#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! xfig 3.2.9a's `tests/interactive` checklist (Thomas Loimer), Test 2, run
//! on RustFig's dialogs: Save as, Export and the picture browser each open
//! in their own folder (xfig's `cur_file_dir`, `cur_export_dir`,
//! `cur_browse_dir`), and a canceled dialog changes none of them. xfig's
//! Results 8 and 10 (the folder a canceled panel was left in) have no
//! counterpart: the system dialogs do not report it.
//!
//! Ported from xfig 3.2.9a `tests/interactive` (xfig license, `LICENSE-xfig`).

use egui::vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use rustfig_ui_egui::dialogs::{DirKind, ScriptedDialogs};
use rustfig_ui_egui::App;
use serde_json::json;
use std::path::PathBuf;

fn harness(app: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 1400.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app);
    h.run_steps(3);
    h
}

fn wait_export(h: &mut Harness<'static, App>) {
    for _ in 0..400 {
        h.run_steps(1);
        if h.state().export_bg.is_none() {
            h.run_steps(1);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the export did not finish");
}

#[test]
fn save_export_and_picture_folders_are_xfigs() {
    let base = std::env::temp_dir().join(format!("rustfig-xfig-interactive-{}", std::process::id()));
    let [save, export, image, new] = ["save", "export", "image", "new"].map(|d| base.join(d));
    for d in [&save, &export, &image, &new] {
        std::fs::create_dir_all(d).unwrap();
    }
    let other = new.join("o.fig");
    std::fs::write(
        &other,
        "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.\nSingle\n-2\n1200 2\n",
    )
    .unwrap();
    let s = |p: &PathBuf| Some(p.to_string_lossy().into_owned());
    let answers = [
        s(&save.join("f.fig")),   // Save as, to save/
        None,                     // Save as, canceled
        None,                     // Save as (Result 1)
        s(&export.join("f.pdf")), // Export, to export/
        None,                     // Save as (Result 2)
        None,                     // Export (Result 4)
        None,                     // Export, canceled
        None,                     // Export (Result 5)
        s(&image.join("a.png")),  // Picture, from image/
        None,                     // Save as (Result 6)
        None,                     // Picture (Result 7)
        s(&other),                // Merge new/o.fig
        None,                     // Save as (Result 9)
    ];
    let dialogs = ScriptedDialogs::new(answers);
    let mut a = App::with_engine(rustfig_engine::Engine::new());
    a.file_dialogs = Box::new(dialogs.clone());
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 1200, "height": 600}));
    let mut h = harness(a);
    let step = |h: &mut Harness<'static, App>, id: &str| {
        h.state_mut().run(id, json!({}));
        h.run_steps(2);
        if id == "app.export" {
            h.get_by_label("Export…").click();
            h.run_steps(2);
            wait_export(h);
            h.state_mut().dialogs.export.open = false;
            h.run_steps(1);
        }
    };
    for id in [
        "app.save_as",
        "app.save_as",
        "app.save_as",
        "app.export",
        "app.save_as",
        "app.export",
        "app.export",
        "app.export",
        "app.import_picture",
        "app.save_as",
        "app.import_picture",
        "app.merge",
        "app.save_as",
    ] {
        step(&mut h, id);
    }
    assert!(export.join("f.pdf").exists(), "the export was written");
    let asked = dialogs.asked_dirs();
    let want = [
        (DirKind::Figure, None),
        (DirKind::Figure, Some(&save)),
        (DirKind::Figure, Some(&save)),   // Result 1
        (DirKind::Export, Some(&save)),   // the export folder follows the figure's
        (DirKind::Figure, Some(&save)),   // Result 2
        (DirKind::Export, Some(&export)), // Result 4
        (DirKind::Export, Some(&export)),
        (DirKind::Export, Some(&export)), // Result 5
        (DirKind::Picture, Some(&save)),
        (DirKind::Figure, Some(&save)),   // Result 6
        (DirKind::Picture, Some(&image)), // Result 7
        (DirKind::Figure, Some(&save)),   // Merge
        (DirKind::Figure, Some(&save)),   // Result 9: merging keeps the figure's folder
    ];
    let want: Vec<_> = want.into_iter().map(|(k, d)| (k, d.cloned())).collect();
    assert_eq!(asked, want);
    let _ = std::fs::remove_dir_all(&base);
}
