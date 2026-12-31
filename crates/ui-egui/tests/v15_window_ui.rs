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
    let mut h = harness(app(), 520.0);
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(3);
    for pinned in ["PenColor: ", "FillColor: ", "Line Width: ", "Depth: "] {
        h.get_by_label_contains(pinned);
    }
    let on = h.get_by_label("Slide on");
    assert!(!on.accesskit_node().is_disabled(), "fields out of view");
    assert!(h.get_by_label("Slide back").accesskit_node().is_disabled());
    let before = h.state().bar_scroll;
    h.get_by_label("Slide on").click();
    h.run_steps(2);
    assert!(h.state().bar_scroll > before, "slides on");
    assert!(!h.get_by_label("Slide back").accesskit_node().is_disabled());
    // The pinned fields are still there.
    for pinned in ["PenColor: ", "FillColor: ", "Line Width: ", "Depth: "] {
        h.get_by_label_contains(pinned);
    }
    h.get_by_label("Slide back").click();
    h.run_steps(2);
    assert_eq!(h.state().bar_scroll, before);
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
/// above the line, each under its title, and 38 × 30 point buttons; the
/// group name in the tooltip.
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
            "Basics",
            "Transform",
            "Reshape",
            "Arrange"
        ]
    );
    assert_eq!(editing_tools().first(), Some(&ToolKind::Move));
    assert!(!editing_tools().contains(&ToolKind::Text));
    let h = harness(app(), 1600.0);
    let b = h.get_by_label("Box").rect();
    assert_eq!((b.width(), b.height()), (38.0, 30.0));
    // Groups follow one another downwards, Move below the drawing groups.
    let top = |t: ToolKind| h.get_by_label(t.label()).rect().top();
    assert!(top(ToolKind::CircleRadius) < top(ToolKind::Polyline));
    assert!(top(ToolKind::Plot) < top(ToolKind::Move));
    // Move and Edit share the first editing row, Delete below (2026-12-31).
    assert_eq!(top(ToolKind::Move), top(ToolKind::Edit));
    assert!(top(ToolKind::Move) < top(ToolKind::Delete));
    assert!(h.query_by_label("Drawing").is_none());
}

/// Step 4: the side panel's tabs, folding to the rail with `\` and back, a
/// rail icon unfolding at its tab.
#[test]
fn the_side_panel_has_three_tabs_and_folds_to_a_rail() {
    use rustfig_ui_egui::side_panel::SideTab;
    let mut h = harness(app(), 1600.0);
    for t in ["Figure", "Depths", "Library"] {
        h.get_by_label(&format!("Side panel: {t}"));
    }
    assert_eq!(h.state().side.tab, SideTab::Depths);
    h.get_by_label("Side panel: Figure").click();
    h.run_steps(3);
    assert_eq!(h.state().side.tab, SideTab::Figure);
    h.get_by_label("Figure LaTeX preamble");
    let wide = h.get_by_label_contains("Window area: Side panel").rect().width();
    // `\` folds it to the rail.
    h.key_press(egui::Key::Backslash);
    h.run_steps(3);
    assert!(!h.state().show_depths);
    let rail = h.get_by_label_contains("Window area: Side panel").rect().width();
    assert!(rail < 50.0 && rail < wide, "rail {rail}, panel {wide}");
    assert!(h.query_by_label("Figure LaTeX preamble").is_none());
    // A rail icon unfolds the panel at its tab.
    h.get_by_label("Side panel: Depths").click();
    h.run_steps(3);
    assert!(h.state().show_depths);
    assert_eq!(h.state().side.tab, SideTab::Depths);
    // The fold button folds it too.
    h.get_by_label("Fold the side panel").click();
    h.run_steps(3);
    assert!(!h.state().show_depths);
}

/// Step 4: the library opens the Library tab (unfolding the panel) and
/// closing it goes back to the tab and fold before.
#[test]
fn the_library_opens_its_tab_and_goes_back() {
    use rustfig_ui_egui::side_panel::SideTab;
    let mut h = harness(app(), 1600.0);
    h.state_mut().run("app.toggle_side_panel", json!({}));
    h.run_steps(2);
    assert!(!h.state().show_depths);
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    assert!(h.state().library.open);
    assert!(h.state().show_depths);
    assert_eq!(h.state().side.tab, SideTab::Library);
    h.get_by_label("Load a Library");
    // The scan of the libraries ends first (its end shows the library).
    for _ in 0..500 {
        if !h.state().library.scanning() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(!h.state().library.open);
    assert!(!h.state().show_depths, "folded again");
    assert_eq!(h.state().side.tab, SideTab::Depths);
}

/// `\` typed with Option (German macOS layout: Option+Shift+7) folds the
/// side panel too, once.
#[test]
fn a_backslash_typed_with_option_folds_the_side_panel() {
    let mut h = harness(app(), 1600.0);
    assert!(h.state().show_depths);
    let alt_shift = egui::Modifiers {
        alt: true,
        shift: true,
        ..Default::default()
    };
    h.input_mut().events.extend([
        egui::Event::Key {
            key: egui::Key::Num7,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: alt_shift,
        },
        egui::Event::Text("\\".into()),
    ]);
    h.run_steps(2);
    assert!(!h.state().show_depths);
    // A `\` typed alone (no key with Option) is not the key.
    h.event(egui::Event::Text("\\".into()));
    h.run_steps(2);
    assert!(!h.state().show_depths);
}

#[test]
fn axes_in_the_bar_turn_into_a_plot() {
    use rustfig_engine::{geom::Point, Button, ToolEvent};
    let mut h = harness(app(), 1600.0);
    h.state_mut().run(
        "shape.axes",
        json!({"axes": [[1200, 4800, 4800, 4800], [1200, 4800, 1200, 1200]]}),
    );
    h.state_mut().run("tool.edit", json!({}));
    let pos = Point::new(3000.0, 4800.0);
    let e = &mut h.state_mut().engine;
    e.tool_event(ToolEvent::Press {
        pos,
        button: Button::Left,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Release {
        pos,
        button: Button::Left,
    })
    .unwrap();
    h.run_steps(3);
    h.get_by_label("To plot").click();
    h.run_steps(3);
    let id = h.state().engine.doc().objects[0].id;
    assert!(h.state_mut().engine.execute("plot.get", &json!({ "id": id.0 })).is_ok());
}
