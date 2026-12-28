#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! V15: the 1.0 window's strips, headless (egui_kittest): the bar's label,
//! its sliding strip and its place, the mouse-and-keys strip, the status
//! line, the grouped mode panel.

use egui::vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use rustfig_engine::{Engine, ToolKind};
use rustfig_ui_egui::dialogs::ScriptedDialogs;
use rustfig_ui_egui::App;
use serde_json::json;

fn app() -> App {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a
}

fn harness(app: App, width: f32) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(width, 900.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app);
    h.run_steps(3);
    h
}

#[test]
fn the_bar_says_what_it_applies_to() {
    let mut h = harness(app(), 1600.0);
    h.get_by_label("New objects");
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 1200, "height": 600}));
    let id = h.state().engine.doc().objects.first().map(|o| o.id).unwrap();
    {
        let app = h.state_mut();
        app.dialogs.open_edit(&app.engine, id);
    }
    h.run_steps(3);
    h.get_by_label(&format!("Editing Box #{}", id.0));
    assert!(h.query_by_label("New objects").is_none());
}

#[test]
fn pen_fill_width_and_depth_stay_in_view_and_the_rest_slides() {
    // A narrow window: the strip cannot show every field of Polyline mode.
    let mut h = harness(app(), 900.0);
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(3);
    for pinned in ["PenColor: ", "FillColor: ", "Line Width: ", "Depth: "] {
        h.get_by_label_contains(pinned);
    }
    let on = h.get_by_label("Slide on");
    assert!(!on.accesskit_node().is_disabled(), "fields out of view");
    assert!(h.get_by_label("Slide back").accesskit_node().is_disabled());
    let before = h.state().bar_offset;
    h.get_by_label("Slide on").click();
    h.run_steps(2);
    assert_eq!(h.state().bar_offset, before + 1, "one field at a time");
    assert!(!h.get_by_label("Slide back").accesskit_node().is_disabled());
    // The pinned fields are still there.
    for pinned in ["PenColor: ", "FillColor: ", "Line Width: ", "Depth: "] {
        h.get_by_label_contains(pinned);
    }
    h.get_by_label("Slide back").click();
    h.run_steps(2);
    assert_eq!(h.state().bar_offset, before);
}

#[test]
fn a_wide_window_needs_no_sliding() {
    let mut h = harness(app(), 2400.0);
    h.state_mut().engine.set_tool(ToolKind::Box);
    h.run_steps(3);
    assert!(h.query_by_label("Slide on").is_none());
}

#[test]
fn the_bar_can_sit_on_top() {
    let mut h = harness(app(), 1600.0);
    let bottom = h.get_by_label_contains("Window area: Indicator panel").rect();
    let canvas = h.get_by_label_contains("Window area: Canvas and rulers").rect();
    assert!(bottom.top() >= canvas.bottom() - 1.0, "below the canvas by default");
    h.state_mut()
        .run("prefs.set", json!({"resource": "bar_position", "value": "top"}));
    h.run_steps(3);
    let top = h.get_by_label_contains("Window area: Indicator panel").rect();
    let canvas = h.get_by_label_contains("Window area: Canvas and rulers").rect();
    let strip = h.get_by_label_contains("Window area: Mouse and keys").rect();
    assert!(top.bottom() <= canvas.top() + 1.0, "above the canvas");
    // The mouse-and-keys strip stays right above the canvas.
    assert!(strip.bottom() <= canvas.top() + 1.0 && strip.top() >= top.bottom() - 1.0);
}

#[test]
fn the_strip_shows_the_mode_and_a_hovered_mode_button_previews() {
    let mut h = harness(app(), 1600.0);
    h.get_by_label_contains("Left: —; middle: —; right: —");
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(3);
    let strip = h.get_by_label_contains("Window area: Mouse and keys").rect();
    assert!(strip.width() > 100.0);
    assert!(h.query_by_label_contains("Left: —; middle: —; right: —").is_none());
    // Pointing at the Box button previews Box in the strip.
    h.get_by_label("Box").hover();
    h.run_steps(3);
    assert_eq!(h.state().hover_mode, Some(ToolKind::Box));
}

#[test]
fn the_status_line_zoom_opens_the_zoom_panel() {
    let mut h = harness(app(), 1600.0);
    h.get_by_label_contains("Zoom: ").click();
    h.run_steps(3);
    h.get_by_label("Integer zoom");
    h.get_by_label("Fit");
    h.get_by_label("100 %");
}

/// Step 3: the mode panel's eight groups, each mode once, the drawing groups
/// above the line and 34-point square buttons; the group name in the tooltip.
#[test]
fn the_mode_panel_shows_eight_groups() {
    use rustfig_ui_egui::panels::{editing_tools, group_of, panel_tools};
    let all = panel_tools();
    let mut seen = std::collections::HashSet::new();
    let mut groups = Vec::new();
    for t in &all {
        assert!(seen.insert(*t), "{t:?} twice");
        let g = group_of(*t).expect("every button in a group");
        if groups.last() != Some(&g) {
            assert!(!groups.contains(&g), "{g} split");
            groups.push(g);
        }
    }
    assert_eq!(
        groups,
        [
            "Shapes",
            "Lines",
            "Annotate",
            "Insert",
            "Transform",
            "Object",
            "Arrange",
            "Construct"
        ]
    );
    assert_eq!(editing_tools().first(), Some(&ToolKind::Move));
    assert!(!editing_tools().contains(&ToolKind::Text));
    let h = harness(app(), 1600.0);
    let b = h.get_by_label("Box").rect();
    assert_eq!((b.width(), b.height()), (34.0, 34.0));
    // Groups follow one another downwards, Move below the drawing groups.
    let top = |t: ToolKind| h.get_by_label(t.label()).rect().top();
    assert!(top(ToolKind::CircleRadius) < top(ToolKind::Polyline));
    assert!(top(ToolKind::Plot) < top(ToolKind::Move));
    assert!(top(ToolKind::Move) < top(ToolKind::Edit));
    assert!(h.query_by_label("Drawing").is_none());
}
