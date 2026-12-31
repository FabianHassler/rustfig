#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! W22-8 .. W22-15: details where RustFig differed from the real xfig
//! (`docs/xfig-compare.md`): the mode messages, the Glue hint, the depth
//! pop-up, the order of the edit panel, the mode panel's Trim button, the
//! message after opening a file and the indicator labels.

use egui::vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use rustfig_engine::{Engine, ToolKind};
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

fn app() -> App {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a
}

/// W22-8: selecting a mode puts xfig's sentence with its key in the message
/// panel.
#[test]
fn mode_selection_shows_xfigs_sentence() {
    let table = [
        (ToolKind::Box, "Rectangular BOX drawing   (b)"),
        (ToolKind::Polyline, "POLYLINE drawing   (l)"),
        (ToolKind::Move, "MOVE objects   (m)"),
        (ToolKind::Glue, "GROUP: tag objects, group them, break a group   (g)"),
        (
            ToolKind::CircleRadius,
            "CIRCLE drawing: diameter, center and radius, or 3 points   (c)",
        ),
        (ToolKind::Delete, "DELETE objects   (d)"),
    ];
    let mut h = harness(app());
    for (tool, text) in table {
        h.state_mut().run(tool.id(), json!({}));
        h.run_steps(2);
        assert_eq!(
            h.state().message.as_ref().map(|m| m.text.as_str()),
            Some(text),
            "{tool:?}"
        );
        h.get_by_label(text);
    }
}

/// Every mode that has an xfig sentence puts it in the message.
#[test]
fn every_mode_with_a_sentence_shows_it() {
    let mut e = Engine::new();
    for t in ToolKind::ALL {
        if let Some(text) = t.xfig_message() {
            e.set_tool(t);
            assert_eq!(e.status(), text, "{t:?}");
        }
    }
}

/// W22-9, V16: Group's middle button groups the tagged objects, shown from
/// the start.
#[test]
fn glue_hint_from_the_start() {
    let mut e = Engine::new();
    e.set_tool(ToolKind::Glue);
    assert_eq!(e.mouse_hints().middle, "group tagged");
}

/// The Depth button opens the live number pop-up (preset chips, no Set).
#[test]
fn depth_button_opens_a_popup_that_sets() {
    let mut h = harness(app());
    h.state_mut().run("tool.box", json!({}));
    h.run_steps(2);
    h.get_by_label("Depth: 50").click();
    h.run_steps(3);
    h.get_by_label("Depth value");
    h.get_by_label("Set to 10").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.depth, 10);
    // Escape restores the depth the pop-up opened with.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.depth, 50);
    assert!(h.query_by_label("Depth value").is_none());
}

/// Trim (with Chop in it since V16) is in the Construct group and Flip
/// follows Rotate in the Transform group.
#[test]
fn trim_and_rotate_buttons_have_their_groups() {
    use rustfig_ui_egui::panels::{editing_tools, group_of};
    let order = editing_tools();
    assert_eq!(order.first(), Some(&ToolKind::Move));
    assert_eq!(group_of(ToolKind::Chop), None, "Chop is Trim's scope");
    assert_eq!(group_of(ToolKind::Trim), Some("Reshape"));
    let at = |t| order.iter().position(|x| *x == t);
    assert_eq!(group_of(ToolKind::RotateCcw), Some("Transform"));
    assert_eq!(at(ToolKind::FlipV), at(ToolKind::RotateCcw).map(|i| i + 1));
}

/// W22-14: after opening a file the message names the file, not its path.
#[test]
fn open_message_names_the_file_only() {
    let dir = std::env::temp_dir().join("rustfig_w22_open");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fig one.fig");
    let mut e = Engine::new();
    e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 100, "height": 100}))
        .unwrap();
    e.execute("file.save", &json!({"path": path.to_string_lossy()}))
        .unwrap();
    let mut h = harness(app());
    h.state_mut().run("file.open", json!({"path": path.to_string_lossy()}));
    h.run_steps(2);
    let text = h.state().message.as_ref().unwrap().text.clone();
    assert!(text.contains("fig one.fig"), "{text}");
    assert!(!text.contains(&*dir.to_string_lossy()), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}

/// W22-15: the size with two decimals as xfig; the flags that are on
/// (review 2026-12-31: xfig showed one at a time, "hidden=off").
#[test]
fn indicator_labels_as_xfig() {
    let mut h = harness(app());
    h.state_mut().run("tool.text", json!({}));
    h.run_steps(2);
    h.get_by_label("Text Size: 12.00");
    h.get_by_label("Text Flags: plain");
    // The right button switches LaTeX text.
    h.get_by_label("Text Flags: plain").click_secondary();
    h.run_steps(2);
    h.get_by_label("Text Flags: LaTeX");
    assert!(h.state().engine.indicator.special_text);
}

/// W22-11: Comments is the first row of the edit panel.
#[test]
fn edit_panel_starts_with_comments() {
    let mut h = harness(app());
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.run_steps(2);
    {
        let app = h.state_mut();
        let id = app.engine.selection().first().copied().unwrap();
        app.dialogs.open_edit(&app.engine, id);
    }
    h.run_steps(3);
    let comments = h.get_by_label("Comments").rect().top();
    let depth = h.get_by_label("Depth").rect().top();
    assert!(comments < depth, "{comments} {depth}");
}
