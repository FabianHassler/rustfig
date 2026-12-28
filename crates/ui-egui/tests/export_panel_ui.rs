#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! W10-4, W10-10, W10-11: the Export panel shows the rows xfig shows for
//! the language, previews the result, keeps its values and resets them.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use rustfig_engine::Engine;
use rustfig_ui_egui::dialogs::ScriptedDialogs;
use rustfig_ui_egui::App;
use serde_json::json;

fn harness(app: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 1400.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app);
    h.run_steps(3);
    h
}

fn language(h: &mut Harness<'static, App>, id: &str) {
    let lang = rustfig_engine::export::languages::language(id).unwrap();
    h.state_mut().dialogs.export.format = lang.id;
    h.run_steps(3);
}

fn count(h: &Harness<'static, App>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn rows_follow_the_language() {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a.run(
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    );
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(3);
    // V26: the rows are the language's settings from the one table.
    language(&mut h, "pdf");
    assert!(count(&h, "Page") >= 1);
    assert!(count(&h, "Margin") >= 1);
    assert!(count(&h, "Fit") >= 1);
    assert_eq!(count(&h, "Resolution (dpi)"), 0);
    language(&mut h, "png");
    assert_eq!(count(&h, "Page"), 0);
    assert!(count(&h, "Margin") >= 1);
    assert!(count(&h, "Resolution (dpi)") >= 1);
    assert!(count(&h, "Antialias") >= 1);
    assert_eq!(count(&h, "Quality"), 0);
    language(&mut h, "jpeg");
    assert!(count(&h, "Quality") >= 1);
    language(&mut h, "svg");
    assert_eq!(count(&h, "Margin"), 0);
    assert!(count(&h, "Embed the figure") >= 1);
    for lang in [
        "pdf", "png", "svg", "tikz", "pict2e", "asy", "mp", "emf", "dxf", "pdftex",
    ] {
        language(&mut h, lang);
        for s in rustfig_engine::export::settings::settings_for(lang)
            .filter(|s| s.group != rustfig_engine::export::settings::Group::More)
        {
            assert!(count(&h, s.label) >= 1, "{lang}: no row {}", s.label);
        }
    }
    h.get_by_label("Figure size");
}

#[test]
fn preview_keep_reset_and_fit() {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a.run(
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    );
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(3);
    language(&mut h, "png");
    assert!(h.state().dialogs.export.preview.texture.is_some(), "no preview");
    // Values are kept per language, in the settings and not the drawing.
    h.state_mut()
        .dialogs
        .export
        .settings
        .insert("margin".into(), json!("7pt"));
    h.run_steps(3);
    let kept = h.state_mut().run("export.settings", json!({"format": "png"})).unwrap();
    assert_eq!(kept["settings"]["margin"], "7pt");
    assert!(h
        .state()
        .engine
        .prefs
        .to_toml()
        .unwrap()
        .contains("[rustfig.export_settings.png]"));
    // They go back to the defaults with the reset button.
    h.get_by_label("Reset to defaults").click();
    h.run_steps(3);
    assert_eq!(h.state().dialogs.export.settings["margin"], "0");
    let kept = h.state_mut().run("export.settings", json!({"format": "png"})).unwrap();
    assert_eq!(kept["settings"]["margin"], "0");
    // A field takes text: typed into the Margin field, kept once it reads.
    h.get_by_role_and_label(Role::TextInput, "Margin").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Margin").type_text("5mm");
    h.run_steps(3);
    assert_eq!(h.state().dialogs.export.settings["margin"], "05mm");
    let kept = h.state_mut().run("export.settings", json!({"format": "png"})).unwrap();
    assert_eq!(kept["settings"]["margin"], "05mm");
    // A text that does not read is not kept.
    h.get_by_role_and_label(Role::TextInput, "Margin").type_text("x");
    h.run_steps(3);
    assert_eq!(h.state().dialogs.export.settings["margin"], "05mm");
}
