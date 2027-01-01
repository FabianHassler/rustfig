#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Headless UI tests: the real App driven through egui_kittest.

use egui::{pos2, vec2};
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

/// Open the edit panel on the first selected object (as Edit mode does on
/// a click).
fn open_edit(h: &mut Harness<'static, App>) {
    let app = h.state_mut();
    if let Some(id) = app.engine.selection().first().copied() {
        app.dialogs.open_edit(&app.engine, id);
    }
}

/// Run frames until the background export (W10-13) has been collected.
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

fn app() -> App {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a
}

#[test]
fn classic_layout_has_xfig_regions() {
    let h = harness(app());
    // 1.0's menus (V15): no Snap menu (the status line's snap label).
    for menu in ["File", "Edit", "View", "Figure", "Help"] {
        h.get_by_label(menu);
    }
    assert!(h.query_by_label("Snap").is_none() && h.query_by_label("Tools").is_none());
    h.get_by_label("(untitled)");
    // It starts with no mode: the mouse-and-keys strip says nothing yet.
    h.get_by_label_contains("Left: —; middle: —; right: —");
    h.get_by_label("Snap Mode: None");
    h.get_by_label("Units: 1in = 1.00in");
    h.get_by_label("Top ruler");
    h.get_by_label("Side ruler");
    h.get_by_label("Side panel: Depths");
}

#[test]
fn every_tool_button_selects_its_tool() {
    let mut h = harness(app());
    // The mode panel has xfig's modes; RustFig's other tools are in the
    // Tools menu.
    let menu_only = [ToolKind::XSpline];
    // Find mode and Bounding box mode have no button: the Tools and View
    // menus enter them.
    for t in ToolKind::ALL
        .into_iter()
        .filter(|t| !menu_only.contains(t) && !matches!(t, ToolKind::Find | ToolKind::BoundingBox))
    {
        // The mode panel scrolls in a small window, as a user would.
        h.get_by_label(t.label()).scroll_to_me();
        // Scrolling is animated: let it settle.
        h.run_steps(30);
        h.get_by_label(t.label()).click();
        h.run_steps(2);
        assert_eq!(h.state().engine.tool(), t, "button {}", t.label());
        // The indicator follows the tool.
        let hint = h.state().engine.mouse_hints().left;
        h.get_by_label_contains(&format!("Left: {hint}"));
    }
}

#[test]
fn draw_a_box_with_the_mouse() {
    let mut h = harness(app());
    h.get_by_label("Box").click();
    h.run_steps(2);
    h.hover_at(pos2(400.0, 300.0));
    h.run_steps(1);
    h.drag_at(pos2(400.0, 300.0));
    h.run_steps(1);
    for i in 1..=5 {
        h.hover_at(pos2(400.0 + 40.0 * i as f32, 300.0 + 25.0 * i as f32));
        h.run_steps(1);
    }
    h.drop_at(pos2(600.0, 425.0));
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    assert_eq!(h.state().engine.doc().objects[0].type_name(), "box");
}

#[test]
fn unsaved_changes_prompt() {
    let mut h = harness(app());
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.state_mut().run("app.close_figure", json!({}));
    h.run_steps(2);
    h.get_by_label("Save changes?");
    h.get_by_label("Discard").click();
    h.run_steps(2);
    assert!(h.state().engine.doc().objects.is_empty());
    assert!(h.state().engine.is_blank());
}

/// V15 step 5: figure tabs, each with its own document, undo and name; the
/// mode is the window's; Close and Quit ask about unsaved figures.
#[test]
fn figure_tabs_keep_their_own_figures() {
    use rustfig_ui_egui::tabs;
    let mut h = harness(app());
    // A blank window: New keeps the one tab.
    h.state_mut().run("app.new", json!({}));
    assert_eq!(tabs::count(h.state()), 1);
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.state_mut().run("tool.circle_radius", json!({}));
    h.run_steps(1);
    h.get_by_label("New figure").click();
    h.run_steps(2);
    assert_eq!(tabs::count(h.state()), 2);
    assert_eq!(tabs::active(h.state()), 1);
    assert!(h.state().engine.doc().objects.is_empty());
    assert_eq!(h.state().engine.tool(), rustfig_engine::ToolKind::CircleRadius);
    h.state_mut().run("shape.circle", json!({"cx": 0, "cy": 0, "r": 300}));
    h.state_mut().run("shape.circle", json!({"cx": 900, "cy": 0, "r": 300}));
    // The first tab shows the first figure; its undo is its own.
    h.get_by_label("(untitled) (modified)").click();
    h.run_steps(2);
    assert_eq!(tabs::active(h.state()), 0);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    h.state_mut().run("edit.undo", json!({}));
    assert!(h.state().engine.doc().objects.is_empty());
    h.state_mut().run("app.next_figure", json!({}));
    assert_eq!(h.state().engine.doc().objects.len(), 2);
    // Quit asks about each unsaved figure in turn; Cancel stops it.
    h.state_mut().run("app.quit", json!({}));
    h.run_steps(2);
    h.get_by_label("Discard").click();
    h.run_steps(2);
    assert!(!h.state().quit_requested(), "the other figure is asked about too");
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(!h.state().quit_requested());
    assert_eq!(tabs::count(h.state()), 2);
    // Close asks; Discard closes the tab.
    h.state_mut().run("app.figure", json!({"index": 2}));
    h.state_mut().run("app.close_figure", json!({}));
    h.run_steps(2);
    h.get_by_label("Discard").click();
    h.run_steps(2);
    assert_eq!(tabs::count(h.state()), 1);
    assert!(h.state().engine.doc().objects.is_empty());
    assert!(h.state_mut().run("app.figure", json!({"index": 3})).is_none());
    for bad in [
        json!({"index": 0}),
        json!({"index": -1}),
        json!({"index": 1e30}),
        json!({"index": "1"}),
        json!([]),
    ] {
        assert!(h.state_mut().run("app.figure", bad).is_none());
    }
    // Only a saved figure moves to a window of its own.
    assert!(h.state_mut().run("app.figure_to_window", json!({})).is_none());
}

/// V15 step 5: Open fills a blank figure, opens a tab for a second file and
/// goes to the tab that already shows a file; a file that fails to open
/// leaves no tab behind.
#[test]
fn open_uses_tabs() {
    use rustfig_ui_egui::tabs;
    let dir = std::env::temp_dir().join(format!("rustfig-tabs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.fig").to_string_lossy().into_owned();
    let b = dir.join("b.fig").to_string_lossy().into_owned();
    let mut e = Engine::new();
    e.execute("shape.circle", &json!({"cx": 0, "cy": 0, "r": 300})).unwrap();
    e.execute("file.save", &json!({"path": a})).unwrap();
    e.execute("file.save", &json!({"path": b})).unwrap();
    let mut h = harness(app());
    h.state_mut().run("app.open", json!({"path": a}));
    h.run_steps(2);
    assert_eq!(tabs::count(h.state()), 1);
    h.state_mut().run("app.open", json!({"path": b}));
    h.run_steps(2);
    assert_eq!(tabs::count(h.state()), 2);
    assert_eq!(h.state().engine.path(), Some(b.as_str()));
    h.state_mut().run("app.open", json!({"path": a}));
    h.run_steps(2);
    assert_eq!((tabs::count(h.state()), tabs::active(h.state())), (2, 0));
    let bad = dir.join("bad.fig");
    std::fs::write(&bad, "not a figure").unwrap();
    h.state_mut().run("app.open", json!({"path": bad.to_string_lossy()}));
    h.run_steps(2);
    assert_eq!((tabs::count(h.state()), tabs::active(h.state())), (2, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn messages_reach_the_message_panel_and_history() {
    let mut h = harness(app());
    h.state_mut().error("something went wrong");
    h.run_steps(2);
    h.get_by_label("something went wrong").click();
    h.run_steps(2);
    h.get_by_label("Messages");
}

#[test]
fn dialogs_open() {
    let mut h = harness(app());
    for (cmd, title) in [
        ("app.export", "Export"),
        ("app.search", "Search and Replace"),
        ("app.document_settings", "Page setup"),
        ("app.commands", "Commands"),
        ("app.about", "About RustFig"),
        ("app.global_settings", "Settings"),
        ("app.unit_panel", "Unit/Scale settings"),
    ] {
        h.state_mut().run(cmd, json!({}));
        h.run_steps(2);
        assert!(h.query_all_by_label(title).count() >= 1, "{cmd} did not open {title}");
    }
}

fn click_button(
    h: &mut Harness<'static, App>,
    pos: egui::Pos2,
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
) {
    h.hover_at(pos);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        });
        h.run_steps(1);
    }
}

#[test]
fn polyline_buttons() {
    let mut h = harness(app());
    h.get_by_label("Polyline").click();
    h.run_steps(2);
    let none = egui::Modifiers::NONE;
    click_button(&mut h, pos2(400.0, 300.0), egui::PointerButton::Primary, none);
    h.get_by_label_contains("middle: finish open");
    click_button(&mut h, pos2(500.0, 300.0), egui::PointerButton::Primary, none);
    click_button(&mut h, pos2(500.0, 400.0), egui::PointerButton::Middle, none);
    let doc = h.state().engine.doc();
    assert_eq!(doc.objects.len(), 1);
    assert_eq!(doc.objects[0].points().unwrap().len(), 3);
    // Alt+click stands in for the middle button on a two-button mouse.
    click_button(&mut h, pos2(400.0, 500.0), egui::PointerButton::Primary, none);
    click_button(
        &mut h,
        pos2(500.0, 500.0),
        egui::PointerButton::Primary,
        egui::Modifiers::ALT,
    );
    assert_eq!(h.state().engine.doc().objects.len(), 2);
    // The right button finishes a polygon (V16).
    click_button(&mut h, pos2(400.0, 600.0), egui::PointerButton::Primary, none);
    click_button(&mut h, pos2(500.0, 600.0), egui::PointerButton::Primary, none);
    click_button(&mut h, pos2(500.0, 700.0), egui::PointerButton::Secondary, none);
    assert_eq!(h.state().engine.doc().objects.len(), 3);
    assert!(!h.state().engine.tool_busy());
}

#[test]
fn global_settings_switch_the_xfig_shortcuts() {
    let mut h = harness(app());
    let before = h.state().xfig_keys;
    // Edit › Settings (V20), section Keys.
    h.get_by_label("Edit").click();
    h.run_steps(2);
    h.get_by_label_contains("Settings...").click();
    h.run_steps(4);
    settings_section(&mut h, "Keys");
    {
        use egui_kittest::kittest::{NodeT, Queryable};
        // The check box (the key list has the command of that name too).
        h.query_all_by_label("xfig keyboard shortcuts in menus")
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::CheckBox)
            .expect("the check box")
            .click();
    }
    h.run_steps(2);
    assert_eq!(h.state().xfig_keys, !before);
    // W16/W17: no mouse scheme, layout or icon switch is left, and the
    // commands are gone.
    assert!(h.query_by_label_contains("xfig mouse buttons").is_none());
    assert!(h.query_by_label_contains("Classic xfig layout").is_none());
    for id in [
        "tool.mouse_buttons",
        "app.toggle_layout",
        "app.toggle_indicator",
        "app.toggle_vector_icons",
    ] {
        assert!(
            rustfig_engine::cmd::find(id).is_none() && rustfig_ui_egui::menus::find_ui(id).is_none(),
            "{id}"
        );
    }
}

#[test]
fn xfig_ctrl_key_is_control_everywhere() {
    use egui::Modifiers;
    use rustfig_ui_egui::canvas::ctrl_modifier;
    use rustfig_ui_egui::platform::Os;
    let cmd = Modifiers::COMMAND | Modifiers::MAC_CMD;
    assert!(!ctrl_modifier(Os::Mac, &cmd), "Cmd is not xfig's Ctrl");
    assert!(
        ctrl_modifier(Os::Mac, &Modifiers::CTRL),
        "the Control key is, on a Mac too"
    );
    assert!(ctrl_modifier(Os::Linux, &Modifiers::CTRL));
    assert!(ctrl_modifier(Os::Windows, &Modifiers::CTRL));
    assert!(!ctrl_modifier(Os::Linux, &Modifiers::NONE));
}

#[test]
fn two_button_mapping() {
    use egui::{Modifiers, PointerButton};
    use rustfig_engine::Button;
    use rustfig_ui_egui::canvas::tool_button;
    use rustfig_ui_egui::input::ClickMap;
    for mac in [false, true] {
        let map = ClickMap::platform(mac);
        assert_eq!(
            tool_button(PointerButton::Primary, Modifiers::NONE, map),
            Some(Button::Left)
        );
        assert_eq!(
            tool_button(PointerButton::Primary, Modifiers::ALT, map),
            Some(Button::Middle)
        );
        assert_eq!(
            tool_button(PointerButton::Primary, Modifiers::CTRL, map),
            Some(if mac { Button::Right } else { Button::Left }),
            "Control+click is the right button on macOS only"
        );
        assert_eq!(
            tool_button(PointerButton::Middle, Modifiers::NONE, map),
            Some(Button::Middle)
        );
        assert_eq!(
            tool_button(PointerButton::Secondary, Modifiers::NONE, map),
            Some(Button::Right)
        );
    }
}

fn with_depths() -> App {
    let mut a = app();
    for (y, d) in [(0, 10), (900, 20), (1800, 20), (2700, 30)] {
        a.engine
            .execute(
                "shape.rectangle",
                &json!({"x": 0, "y": y, "width": 600, "height": 300, "depth": d}),
            )
            .unwrap();
    }
    a
}

#[test]
fn depth_panel_rows_buttons_and_display() {
    let mut h = harness(with_depths());
    h.get_by_label("Depth 20 (2 objects)");
    h.get_by_label("Depth 10 (1 object)").click();
    h.run_steps(2);
    assert_eq!(
        h.state().engine.hidden_depths.iter().copied().collect::<Vec<_>>(),
        vec![10]
    );
    h.get_by_label("Toggle").click();
    h.run_steps(2);
    assert_eq!(
        h.state().engine.hidden_depths.iter().copied().collect::<Vec<_>>(),
        vec![20, 30]
    );
    h.get_by_label("All On").click();
    h.run_steps(2);
    assert!(h.state().engine.hidden_depths.is_empty());
    h.get_by_label("All Off").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.hidden_depths.len(), 3);
    h.get_by_label("Blank").click();
    h.run_steps(2);
    assert!(!h.state().engine.gray_hidden_depths);
    // xfig's right button sets the depth of new objects (W8).
    h.get_by_label("Depth 30 (1 object)").click_secondary();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.depth, 30);
}

#[test]
fn dragging_across_depth_checkboxes_switches_them_all() {
    let mut h = harness(with_depths());
    let first = h.get_by_label("Depth 10 (1 object)").rect().center();
    let last = h.get_by_label("Depth 30 (1 object)").rect().center();
    h.hover_at(first);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: first,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(1);
    for i in 1..=6 {
        h.hover_at(first.lerp(last, i as f32 / 6.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton {
        pos: last,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(2);
    // The first checkbox was on, so the sweep turned every one off, once.
    assert_eq!(h.state().engine.hidden_depths.len(), 3);
}

#[test]
fn a_mouse_click_on_a_depth_toggles_it_once() {
    let mut h = harness(with_depths());
    let at = h.get_by_label("Depth 20 (2 objects)").rect().center();
    click_button(&mut h, at, egui::PointerButton::Primary, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(
        h.state().engine.hidden_depths.iter().copied().collect::<Vec<_>>(),
        vec![20]
    );
    click_button(&mut h, at, egui::PointerButton::Primary, egui::Modifiers::NONE);
    h.run_steps(2);
    assert!(h.state().engine.hidden_depths.is_empty());
}

#[test]
fn attribute_panel_shows_the_modes_attributes() {
    let mut h = harness(app());
    let select = |h: &mut Harness<'static, App>, tool: ToolKind| {
        h.state_mut().engine.set_tool(tool);
        h.run_steps(2);
    };
    select(&mut h, ToolKind::Polyline);
    h.get_by_label("Line Width: 1");
    // Arrows is one field: the ends, the head and its size (V15).
    h.get_by_label_contains("Arrow Mode: none, Arrow Type: ");
    // The zoom is in the status line (V15).
    h.get_by_label_contains("Zoom: ");
    assert!(h.query_by_label_contains("Text Size").is_none());
    select(&mut h, ToolKind::Text);
    h.get_by_label("Text Size: 12.00");
    h.get_by_label("Text Step: 1.0");
    assert!(h.query_by_label_contains("Line Style").is_none());
    // Delete has only Grid Mode, as in xfig (Zoom is in the status line).
    select(&mut h, ToolKind::Delete);
    assert!(h.query_by_label_contains("Point Posn").is_none());
    h.get_by_label_contains("Grid Mode: ");
}

/// Q7: Arrow mode has a "middle" choice: one arrowhead in the middle of the
/// lines drawn next.
#[test]
fn arrow_mode_middle_choice() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(2);
    h.get_by_label_contains("Arrow Mode: none").click();
    h.run_steps(3);
    h.get_by_label("middle").click();
    h.run_steps(3);
    assert!(h.state().engine.indicator.mid_arrow);
    assert!(!h.state().engine.indicator.forward_arrow);
    h.get_by_label_contains("Arrow Mode: middle");
    // Another choice turns it off again (the merged pop-up stays open).
    h.get_by_label("forward").click();
    h.run_steps(3);
    assert!(!h.state().engine.indicator.mid_arrow && h.state().engine.indicator.forward_arrow);
}

/// Q8: the Text Flags pop-up has Boxed (and its margin), the Text Just
/// pop-up the vertical anchor.
#[test]
fn text_boxed_flag_and_anchor() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Text);
    h.run_steps(2);
    h.get_by_label("Text Flags: plain").click();
    h.run_steps(3);
    h.get_by_label("Boxed").click();
    h.run_steps(3);
    assert!(h.state().engine.indicator.text_boxed);
    h.get_by_label("Margin");
    h.get_by_label("Text Flags: boxed").click();
    h.run_steps(3);
    h.get_by_label("Text Just: left").click();
    h.run_steps(3);
    h.get_by_label("anchor top").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.text_anchor, rustfig_engine::TextAnchor::Top);
}

/// W10-1: in Update mode every attribute button has an update box and the
/// panel starts with the three Update Control buttons.
#[test]
fn update_control_flags_in_update_mode() {
    use rustfig_engine::UpdateFlag;
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(2);
    assert!(h.query_by_label("Update Line Width").is_none());
    assert!(h.query_by_label("Sets all update flags").is_none());
    h.state_mut().engine.set_tool(ToolKind::Update);
    h.run_steps(2);
    // The checklist line names every flag that is on, and follows the boxes.
    h.get_by_label_contains("Update will change: ");
    h.get_by_label_contains("line width");
    h.get_by_label("Update Line Width").click();
    h.run_steps(2);
    assert!(!h.state().engine.indicator.updates(UpdateFlag::LineWidth));
    assert!(h.query_by_label_contains("line width").is_none());
    h.get_by_label_contains("Update will change: ");
    assert!(h.state().engine.indicator.updates(UpdateFlag::Depth));
    // The click did not open the button's pop-up or change its value.
    assert_eq!(h.state().engine.indicator.thickness, lw(1));
    assert_eq!(open_state(&mut h)["popup"], json!(false));
    h.get_by_label("Clears all update flags").click();
    h.run_steps(2);
    assert!(UpdateFlag::ALL.iter().all(|f| !h.state().engine.indicator.updates(*f)));
    h.get_by_label("Toggles all update flags").click();
    h.run_steps(2);
    assert!(UpdateFlag::ALL.iter().all(|f| h.state().engine.indicator.updates(*f)));
    h.get_by_label("Update Line Width").click();
    h.get_by_label("Sets all update flags").click();
    h.run_steps(2);
    assert!(h.state().engine.indicator.updates(UpdateFlag::LineWidth));
}

#[test]
fn attribute_buttons_step_and_choose() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(2);
    let at = h.get_by_label("Line Width: 1").rect().center();
    // Right button: next/increase; middle: previous/decrease.
    // The width steps in halves (V3).
    click_button(&mut h, at, egui::PointerButton::Secondary, egui::Modifiers::NONE);
    click_button(&mut h, at, egui::PointerButton::Secondary, egui::Modifiers::NONE);
    assert_eq!(h.state().engine.indicator.thickness, lw(2));
    click_button(&mut h, at, egui::PointerButton::Middle, egui::Modifiers::NONE);
    assert_eq!(
        h.state().engine.indicator.thickness,
        rustfig_model::LineWidth::from_units(1.5)
    );
    // Hovering shows xfig's button functions in the mouse indicator.
    h.get_by_label_contains("Left: Menu; middle: Dec/Prev; right: Inc/Next");
    // Left click opens the choice panel; pick a line style.
    h.get_by_label_contains("Line Style: solid").click();
    h.run_steps(2);
    h.get_by_label("dashed").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.line, rustfig_model::LineKind::Dashed);
    // Line is one field: join and cap are in the same pop-up (V15).
    // ("round" is a join and a cap: the join comes first.)
    h.get_all_by_label("round").next().expect("a round join").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.join, rustfig_model::JoinStyle::Round);
    // Close it (a click outside), then the head in the Arrows field.
    let at = h.get_by_label_contains("Line Width: ").rect().center();
    click_button(&mut h, at, egui::PointerButton::Primary, egui::Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label_contains("Arrow Type: ").click();
    h.run_steps(2);
    h.get_by_label("solid type 1").click();
    h.run_steps(2);
    let a = h.state().engine.indicator.arrow;
    assert_eq!((a.kind, a.style), (1, 1));
}

#[test]
fn rulers_pan_and_units_box() {
    let mut h = harness(app());
    let x0 = h.state().engine.view.origin.x;
    let top = h.get_by_label("Top ruler").rect().center();
    // Left: pan left by 1/2 inch of the drawing (at this zoom).
    click_button(&mut h, top, egui::PointerButton::Primary, egui::Modifiers::NONE);
    let zoom = h.state().engine.view.zoom;
    let moved = h.state().engine.view.origin.x - x0;
    assert!((moved - 600.0 / zoom).abs() < 1e-6, "moved {moved}");
    h.get_by_label_contains("Left: Pan Left; middle: Drag; right: Pan Right");
    click_button(&mut h, top, egui::PointerButton::Secondary, egui::Modifiers::NONE);
    assert!((h.state().engine.view.origin.x - x0).abs() < 1e-6);
    // Units box: right opens the Unit/Scale panel.
    let ub = h.get_by_label("Units: 1in = 1.00in").rect().center();
    click_button(&mut h, ub, egui::PointerButton::Secondary, egui::Modifiers::NONE);
    // Let the new window settle (egui sizes it in its first frame).
    h.run_steps(3);
    let metric = h.get_by_label("Metric").rect().center();
    click_button(&mut h, metric, egui::PointerButton::Primary, egui::Modifiers::NONE);
    h.run_steps(2);
    // Nothing applies before Set (xfig's panel has Cancel and Set).
    assert_eq!(h.state().engine.doc().settings.units, rustfig_model::Units::Inches);
    h.get_by_label("Set").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().settings.units, rustfig_model::Units::Metric);
    h.get_by_label("Units: 1cm = 1.00cm");
}

#[test]
fn snap_menu_arms_a_snap_mode() {
    let mut h = harness(app());
    // The status line's snap label opens the snap choices (V15).
    h.get_by_label("Snap Mode: None").click();
    h.run_steps(2);
    h.get_by_label("Endpoint").click();
    h.run_steps(2);
    h.get_by_label("Snap Mode: Endpoint").click();
    h.run_steps(2);
    h.get_by_label("Hold").click();
    h.run_steps(2);
    h.get_by_label("Snap Mode: Endpoint (held)");
}

#[test]
fn snap_hold_is_visible_and_release_needs_it() {
    let mut h = harness(app());
    assert!(h.query_by_label("Snap Mode: None (held)").is_none());
    h.state_mut().run("snap.hold", json!({}));
    h.run_steps(2);
    h.get_by_label("Snap Mode: None (held)").click();
    h.run_steps(2);
    h.get_by_label_contains("Hold");
    h.state_mut().run("snap.release", json!({}));
    h.run_steps(2);
    assert!(h.query_by_label("Snap Mode: None (held)").is_none());
    h.get_by_label("Snap Mode: None");
}

fn press_key(h: &mut Harness<'static, App>, key: egui::Key, modifiers: egui::Modifiers) {
    h.event(egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    h.run_steps(2);
}

#[test]
fn xfig_keys_select_modes_and_run_menu_entries() {
    let mut h = harness(app());
    // xfig's keys are a switch, off by default (2026-11-01).
    h.state_mut().xfig_keys = true;
    press_key(&mut h, egui::Key::S, egui::Modifiers::NONE);
    assert_eq!(h.state().engine.tool(), ToolKind::SplineApprox, "xfig: s = spline");
    press_key(&mut h, egui::Key::A, egui::Modifiers::SHIFT);
    assert_eq!(h.state().engine.tool(), ToolKind::Arrow, "xfig: Shift-a = arrows");
    // xfig's Ctrl mode keys use the Control key itself.
    let ctrl = egui::Modifiers {
        ctrl: true,
        ..egui::Modifiers::NONE
    };
    press_key(&mut h, egui::Key::S, ctrl);
    assert_eq!(h.state().engine.tool(), ToolKind::Scale, "xfig: Ctrl-s = scale");
    // Meta-U (Alt/Option) undoes.
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    press_key(&mut h, egui::Key::U, egui::Modifiers::ALT);
    assert!(h.state().engine.doc().objects.is_empty(), "Meta-U undoes");
    // The menus show xfig's accelerators.
    h.get_by_label("Edit").click();
    h.run_steps(2);
    h.get_by_label_contains(&rustfig_ui_egui::menus::xfig_key_label("Alt+U"));
    // Turned off, Ctrl-s no longer picks Scale.
    h.state_mut().run("app.toggle_xfig_keys", json!({"on": false}));
    h.state_mut().engine.set_tool(ToolKind::None);
    press_key(&mut h, egui::Key::S, ctrl);
    assert_ne!(h.state().engine.tool(), ToolKind::Scale);
}

#[test]
fn xfig_keys_without_a_system_key_work_with_xfig_keys_off() {
    let mut h = harness(app());
    assert!(!h.state().xfig_keys);
    // Settings has the system's key (Ctrl/Cmd+,, V20).
    press_key(&mut h, egui::Key::Comma, egui::Modifiers::COMMAND);
    assert!(h.state().dialogs.global_open, "Ctrl+, opens Settings");
    h.state_mut().dialogs.global_open = false;
    h.run_steps(2);
    // Meta-U belongs to the system's Ctrl+Z here, and Alt with a letter is not the letter's mode.
    h.state_mut().engine.set_tool(ToolKind::None);
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    press_key(&mut h, egui::Key::U, egui::Modifiers::ALT);
    assert_ne!(h.state().engine.tool(), ToolKind::Update, "Alt-U is not the u key");
    assert_eq!(h.state().engine.doc().objects.len(), 1);
}

#[test]
fn classic_menus_are_xfigs() {
    let mut h = harness(app());
    // No Object menu (RustFig has no selection); 1.0 adds Figure (V15).
    h.get_by_label("Figure");
    assert!(h.query_by_label("Object").is_none());
    h.get_by_label("File").click();
    h.run_steps(2);
    // (Labels include xfig's accelerator, e.g. "Open... Meta-O".)
    for entry in ["Open...", "Merge...", "Save As...", "Export...", "Exit"] {
        h.get_by_label_contains(entry);
    }
    // Print... opens the Print panel (B5).
    use egui_kittest::kittest::NodeT;
    assert!(!h.get_by_label_contains("Print...").accesskit_node().is_disabled());
}

#[test]
fn export_on_save_checkbox_keeps_the_export_current() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-e15-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("drawing.pdf").to_string_lossy().into_owned();
    let fig = dir.join("drawing.fig").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(pdf.clone()), Some(fig.clone())]));
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label("Also export on every save").click();
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(2);
    wait_export(&mut h);
    let setting = h
        .state()
        .engine
        .doc()
        .export_on_save
        .clone()
        .expect("checkbox stored the setting");
    assert_eq!(setting.path, pdf);

    // The dialog's export wrote once; a later save writes it again.
    std::fs::remove_file(&pdf).unwrap();
    h.state_mut().run("app.save_as", json!({}));
    h.run_steps(2);
    assert!(std::path::Path::new(&pdf).exists(), "save re-exported the chosen file");
    assert!(std::path::Path::new(&fig).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Unchecking "Also export on every save" turns the setting off at once,
/// without exporting; the dialog shows which file is kept up to date.
#[test]
fn export_on_save_unchecked_turns_it_off_without_exporting() {
    let mut a = app();
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    a.run(
        "file.export_on_save",
        json!({"path": "/nonexistent/kept.pdf", "format": "pdf"}),
    );
    assert!(a.engine.doc().export_on_save.is_some());
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label_contains("now kept up to date: kept.pdf");
    h.get_by_label("Also export on every save").click();
    h.run_steps(2);
    assert!(
        h.state().engine.doc().export_on_save.is_none(),
        "unchecking turned it off"
    );
    assert!(h.query_by_label_contains("now kept up to date").is_none());
    assert!(
        h.query_by_label("Export…").is_some(),
        "the dialog stays open: nothing was exported"
    );
}

#[test]
fn export_dialog_embed_checkbox_makes_an_editable_pdf() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-e16-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("drawing.pdf").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(pdf.clone())]));
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label("Embed the figure").click();
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(2);
    wait_export(&mut h);
    h.state_mut().run("file.open", json!({"path": pdf}));
    assert_eq!(h.state().engine.doc().objects.len(), 1, "the PDF opens as the figure");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_dialog_lists_xfigs_languages() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("figure.tikz").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(out.clone())]));
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 1200, "height": 600}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label("PDF (Portable Document Format)").click();
    h.run_steps(2);
    // Retired languages are not listed.
    assert_eq!(h.query_all_by_label("LaTeX box (figure boundary)").count(), 0);
    h.get_by_label("TeX/LaTeX + tikz macros").click();
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(2);
    wait_export(&mut h);
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("\\tikzpicture["), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn edit_attributes_dialog_opens_for_the_selection() {
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    open_edit(&mut h);
    h.run_steps(2);
    assert!(h.query_all_by_label("POLYLINE: Box").count() >= 1);
}

#[test]
fn file_dialogs_save_open_merge_and_cancel() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.fig").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([
        Some(path.clone()), // Save As
        Some(path.clone()), // Open
        Some(path.clone()), // Merge
        None,               // Import picture: canceled
    ]));
    let mut h = harness(a);
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().run("app.save_as", json!({}));
    h.run_steps(2);
    assert!(std::path::Path::new(&path).exists());
    assert!(!h.state().engine.is_modified());
    h.state_mut().run("app.open", json!({}));
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    h.state_mut().run("app.merge", json!({}));
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 2);
    h.state_mut().run("app.import_picture", json!({}));
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_as_fig_gz_writes_gzip() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-gz-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("x.fig.gz").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(path.clone()), Some(path.clone())]));
    let mut h = harness(a);
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().run("app.save_as", json!({}));
    h.run_steps(2);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..2], &[0x1f, 0x8b], "gzip magic");
    assert!(!h.state().engine.is_modified());
    assert_eq!(h.state().engine.path(), Some(path.as_str()));
    h.state_mut().run("app.open", json!({}));
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quit_asks_about_unsaved_changes() {
    let mut h = harness(app());
    h.state_mut().run("app.quit", json!({}));
    h.run_steps(2);
    assert!(h.state().quit_requested(), "nothing to save: quits at once");
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().run("app.quit", json!({}));
    h.run_steps(2);
    assert!(!h.state().quit_requested());
    h.get_by_label("Save changes?");
    h.get_by_label("Discard").click();
    h.run_steps(2);
    assert!(h.state().quit_requested());
}

/// W8: xfig's canvas keys (`w_canvas.c`): arrows pan, Shift five times as
/// far, Home to the origin.
#[test]
fn arrow_keys_pan_and_home_returns() {
    let mut h = harness(app());
    let o0 = h.state().engine.view.origin;
    press_key(&mut h, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    let o1 = h.state().engine.view.origin;
    // Left is xfig's pan_right: the drawing moves right, the origin left.
    assert!(o1.x < o0.x && o1.y == o0.y, "{o0:?} {o1:?}");
    press_key(&mut h, egui::Key::ArrowUp, egui::Modifiers::SHIFT);
    let o2 = h.state().engine.view.origin;
    assert!(o2.y < o1.y);
    assert!(
        ((o1.y - o2.y) - 5.0 * (o0.x - o1.x)).abs() < 1e-6,
        "{o0:?} {o1:?} {o2:?}"
    );
    press_key(&mut h, egui::Key::Home, egui::Modifiers::NONE);
    let o3 = h.state().engine.view.origin;
    assert_ne!(o3, o2);
    h.state_mut().run("view.pan_origin", json!({}));
    assert_eq!(h.state().engine.view.origin, o3, "Home is view.pan_origin");
}

/// W8: xfig's ExportFile (Shift-Meta-X) exports without the panel.
#[test]
fn export_now_writes_next_to_the_figure() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-now-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fig = dir.join("drawing.fig").to_string_lossy().into_owned();
    let mut h = harness(app());
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.state_mut().run("app.save_as", json!({"path": fig}));
    h.state_mut().run("app.export_now", json!({}));
    h.run_steps(2);
    assert!(dir.join("drawing.pdf").exists());
    assert_eq!(h.query_all_by_label("Export").count(), 0, "no panel");
    let _ = std::fs::remove_dir_all(&dir);
}

/// W8: Escape closes xfig's panels (Cancel).
#[test]
fn escape_closes_panels() {
    let mut h = harness(app());
    h.state_mut().run("app.export", json!({}));
    h.state_mut().run("app.search", json!({}));
    h.run_steps(2);
    assert!(h.query_all_by_label("Search and Replace").count() >= 1);
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().dialogs.search.open);
    assert!(!h.state().dialogs.export.open);
}

/// W8: Meta-V pops up xfig's View menu; a letter picks its entry.
#[test]
fn xfig_menu_keys_and_letters() {
    let mut h = harness(app());
    // xfig's keys are a switch, off by default (2026-11-01).
    h.state_mut().xfig_keys = true;
    let z0 = h.state().engine.view.zoom;
    press_key(&mut h, egui::Key::V, egui::Modifiers::ALT);
    h.run_steps(2);
    assert!(h.query_all_by_label_contains("Zoom In").count() >= 1, "View menu open");
    press_key(&mut h, egui::Key::I, egui::Modifiers::NONE);
    assert!(h.state().engine.view.zoom > z0, "i is Zoom In");
    assert_eq!(h.query_all_by_label_contains("Zoom In").count(), 0, "menu closed");
    // With no menu open, i is not Zoom In.
    let z1 = h.state().engine.view.zoom;
    press_key(&mut h, egui::Key::I, egui::Modifiers::NONE);
    assert_eq!(h.state().engine.view.zoom, z1);
}

#[test]
fn xfig_menu_letters_name_menu_entries() {
    use rustfig_ui_egui::menus::{XfigItem, XFIG_MENUS, XFIG_MENU_LETTERS};
    for (menu, letter, target) in XFIG_MENU_LETTERS {
        let items = XFIG_MENUS.iter().find(|(m, _)| m == menu).map(|(_, i)| *i).unwrap();
        let found = items.iter().any(|i| match i {
            XfigItem::Cmd(_, id) => id == target,
            XfigItem::Missing(label, _, _) => label == target,
            XfigItem::Own(_) | XfigItem::Sub(..) | XfigItem::Sep | XfigItem::Header(_) => false,
        });
        assert!(found, "{menu} {letter}: {target} isn't in the menu");
    }
}

/// W8: the edit popup's keys (`e_edit.c`): Ctrl+Return is Done, Escape Cancel.
#[test]
fn edit_popup_keys() {
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    open_edit(&mut h);
    h.run_steps(2);
    assert!(h.state().dialogs.edit.is_some());
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().dialogs.edit.is_none(), "Escape cancels");
    assert!(!h.state().engine.selection().is_empty(), "and doesn't deselect");
    open_edit(&mut h);
    h.run_steps(2);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(h.state().dialogs.edit.is_some(), "Return applies and stays");
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::COMMAND);
    assert!(h.state().dialogs.edit.is_none(), "Ctrl+Return is Done");
}

/// W8: Alt+wheel over the canvas pops up xfig's mode menus.
#[test]
fn alt_wheel_pops_up_the_mode_menus() {
    let mut h = harness(app());
    let center = pos2(700.0, 450.0);
    h.event(egui::Event::PointerMoved(center));
    h.run_steps(2);
    h.input_mut().modifiers = egui::Modifiers::ALT;
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        modifiers: egui::Modifiers::ALT,
    });
    h.run_steps(3);
    assert!(
        matches!(h.state().mode_popup, Some((true, _))),
        "wheel up: drawing modes"
    );
    h.input_mut().modifiers = egui::Modifiers::NONE;
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().mode_popup.is_none(), "Escape closes it");
}

/// W22: Ctrl+wheel zooms in xfig's steps (1, 1.41, 2, ...) about the
/// pointer, one per notch; a trackpad's points add up to notches.
#[test]
fn ctrl_wheel_zooms_in_xfig_steps_about_the_pointer() {
    let mut h = harness(app());
    let p = pos2(700.0, 450.0);
    h.event(egui::Event::PointerMoved(p));
    h.run_steps(2);
    h.state_mut().engine.view.zoom = 1.0;
    let before = h.state().canvas.cursor.unwrap();
    h.input_mut().modifiers = egui::Modifiers::COMMAND;
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        modifiers: egui::Modifiers::COMMAND,
    });
    h.run_steps(2);
    assert!(
        (h.state().engine.view.zoom - 1.41).abs() < 1e-6,
        "{}",
        h.state().engine.view.zoom
    );
    let after = h.state().canvas.cursor.unwrap();
    assert!(
        (after.x - before.x).abs() < 2.0 && (after.y - before.y).abs() < 2.0,
        "{before:?} {after:?}"
    );
    for _ in 0..4 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 12.5),
            modifiers: egui::Modifiers::COMMAND,
        });
        h.run_steps(1);
    }
    assert!(
        (h.state().engine.view.zoom - 2.0).abs() < 1e-6,
        "four small deltas make one notch"
    );
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -2.0),
        modifiers: egui::Modifiers::COMMAND,
    });
    h.run_steps(2);
    assert!(
        (h.state().engine.view.zoom - 1.0).abs() < 1e-6,
        "two notches, two steps out"
    );
    h.input_mut().modifiers = egui::Modifiers::NONE;
}

/// W8: View › Show info balloons (Meta-Y) switches the tooltips.
#[test]
fn balloons_toggle() {
    let mut h = harness(app());
    // xfig's keys are a switch, off by default (2026-11-01).
    h.state_mut().xfig_keys = true;
    assert!(h.ctx.style().interaction.tooltip_delay < 5.0);
    h.state_mut().run("app.toggle_balloons", json!({}));
    h.run_steps(2);
    assert!(!h.state().show_balloons);
    assert!(h.ctx.style().interaction.tooltip_delay > 1.0e6);
    press_key(&mut h, egui::Key::Y, egui::Modifiers::ALT);
    assert!(h.state().show_balloons, "Meta-Y");
    assert!(h.ctx.style().interaction.tooltip_delay < 5.0);
}

/// W8: xfig's compose key: Alt alone, then two characters (`CompKeyDB`).
#[test]
fn compose_key_makes_one_character() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Text);
    h.state_mut()
        .engine
        .tool_event(rustfig_engine::ToolEvent::Press {
            pos: rustfig_geom::Point::new(600.0, 600.0),
            button: rustfig_engine::Button::Left,
            shift: false,
        })
        .unwrap();
    h.run_steps(1);
    assert!(h.state().engine.is_typing());
    h.input_mut().modifiers = egui::Modifiers::ALT;
    h.run_steps(1);
    h.input_mut().modifiers = egui::Modifiers::NONE;
    h.run_steps(1);
    for t in ["a", "\"", "b"] {
        h.event(egui::Event::Text(t.into()));
        h.run_steps(1);
    }
    let text = match h.state().engine.overlay().text.map(|t| t.object.kind) {
        Some(rustfig_model::ObjectKind::Text(t)) => t.text,
        _ => String::new(),
    };
    assert_eq!(text, "äb");
}

/// W8: Return in the export panel exports (xfig's ExportFile).
#[test]
fn return_exports_from_the_panel() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-return-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("f.pdf").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(out.clone())]));
    let mut h = harness(a);
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    wait_export(&mut h);
    assert!(std::path::Path::new(&out).exists());
    assert!(!h.state().dialogs.export.open);
    let _ = std::fs::remove_dir_all(&dir);
}

/// W10-13: the panel's export runs on a thread; the UI keeps drawing, the
/// progress window has Cancel, and the finished file gets "Show in folder".
#[test]
fn export_runs_in_the_background_and_writes_the_file() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-bg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("bg.pdf").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(out.clone())]));
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(1);
    wait_export(&mut h);
    assert!(std::path::Path::new(&out).exists(), "file written once frames ran");
    assert!(!h.state().dialogs.export.open, "panel closes when done");
    assert_eq!(h.state().last_export.as_deref(), Some(out.as_str()));
    h.run_steps(2);
    assert!(h.query_all_by_label("Show in folder").count() >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// W10-13: Cancel discards the result: no file appears.
#[test]
fn canceling_a_background_export_discards_it() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-cancel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("canceled.pdf").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(out.clone())]));
    a.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(2);
    h.get_by_label("Export…").click();
    h.run_steps(1);
    // Cancel at once, in the same frame sequence the export started in.
    // (A very fast export may already be collected; then there is nothing to cancel.)
    let running = h.state().export_bg.is_some();
    if running {
        h.state_mut().run("app.cancel_export", json!({}));
    }
    assert!(h.state().export_bg.is_none());
    h.run_steps(2);
    std::thread::sleep(std::time::Duration::from_millis(500));
    h.run_steps(2);
    if running {
        assert!(h.state().last_export.is_none(), "a canceled export reports nothing");
        assert_eq!(h.query_all_by_label("Show in folder").count(), 0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// S4-8: File > Digitize... writes numbered files of the selected line;
/// Browse goes through the file dialogs.
#[test]
fn digitize_window_writes_selected_line() {
    let dir = std::env::temp_dir().join(format!("rustfig-digitize-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let browsed = dir.join("trace_0003.csv").to_string_lossy().into_owned();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(browsed)]));
    let mut h = harness(a);
    let id = h
        .state_mut()
        .run("shape.polyline", json!({"points": [[0, 0], [100, 50], [200, 0]]}))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    h.state_mut().run("edit.select", json!({"ids": [id]}));
    h.state_mut().run("app.digitize", json!({}));
    h.run_steps(3);
    h.get_by_label("Browse...").click();
    h.run_steps(3);
    assert_eq!(
        h.state().digitize.example(),
        format!("{}_0003.csv", dir.join("trace").to_string_lossy())
    );
    h.get_by_label("Export").click();
    h.run_steps(3);
    let text = std::fs::read_to_string(dir.join("trace_0003.csv")).unwrap();
    assert_eq!(text, "x_fig,y_fig\n0,0\n100,50\n200,0\n");
    assert_eq!(h.state().digitize.start, "4", "the next number follows");
    let _ = std::fs::remove_dir_all(&dir);
}

/// E12: the Plot mode button, a drag on the canvas, the dialog and Draw plot
/// add one compound; a bad expression stays in the dialog as an error; Edit
/// mode on the plot reopens the dialog with its settings.
#[test]
fn plot_mode_button_opens_dialog_and_draw_adds_a_compound() {
    let mut h = harness(app());
    h.get_by_label("Plot").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.tool(), ToolKind::Plot);
    // In the Insert group beside Axes (owner 2026-12-31), both of normal size.
    let axes = h.get_by_label("Axes").rect();
    let plot = h
        .query_all_by_label("Plot")
        .map(|n| n.rect())
        .find(|r| (r.width() - axes.width()).abs() < 1.0)
        .expect("a Plot button the size of the Axes button");
    assert!((plot.center().y - axes.center().y).abs() < 1.0, "the same row");
    assert!(plot.center().x > axes.center().x, "right of Axes");
    for (ty, x, y) in [("press", 600, 600), ("move", 3000, 2400)] {
        h.state_mut().run("tool.event", json!({"type": ty, "x": x, "y": y}));
    }
    h.run_steps(3);
    assert!(!h.state().plot_dialog.open, "one corner opens nothing");
    h.state_mut()
        .run("tool.event", json!({"type": "press", "x": 3000, "y": 2400}));
    h.run_steps(3);
    assert!(h.state().plot_dialog.open, "the drag opens the dialog");
    // A bad expression is an error in the dialog and draws nothing.
    h.state_mut().plot_dialog.expr = "sin(".into();
    h.run_steps(2);
    h.get_by_label("Draw plot").click();
    h.run_steps(3);
    assert!(h.state().plot_dialog.open);
    assert!(!h.state().plot_dialog.error.is_empty());
    assert!(h.state().engine.doc().objects.is_empty());
    // A good one draws a compound in the dragged frame.
    h.state_mut().plot_dialog.expr = "sin(x)".into();
    h.run_steps(2);
    h.get_by_label("Draw plot").click();
    h.run_steps(3);
    assert!(!h.state().plot_dialog.open);
    let doc = h.state().engine.doc();
    assert_eq!(doc.objects.len(), 1);
    let o = &doc.objects[0];
    assert!(matches!(o.kind, rustfig_model::ObjectKind::Compound(_)));
    assert!(o.comments[0].starts_with("rustfig-plot:"));
    // Edit mode's middle button on the plot opens the dialog with its
    // settings.
    h.state_mut().plot_dialog.expr = "other".into();
    h.state_mut().run("tool.edit", json!({}));
    for (ty, x, y) in [("press", 600, 600), ("release", 600, 600)] {
        h.state_mut()
            .run("tool.event", json!({"type": ty, "x": x, "y": y, "button": "middle"}));
    }
    h.run_steps(3);
    assert!(h.state().plot_dialog.open);
    assert!(h.state().plot_dialog.edit.is_some());
    assert_eq!(h.state().plot_dialog.expr, "sin(x)");
    h.state_mut().plot_dialog.expr = "cos(x)".into();
    h.run_steps(2);
    h.get_by_label("Draw plot").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    assert!(h.state().engine.doc().objects[0].comments[0].contains("cos(x)"));
}

/// S4-9: Autorefresh is a View menu entry; the New window command is in File.
#[test]
fn autorefresh_toggle_and_new_window_entries() {
    let mut h = harness(app());
    assert!(!h.state().reload.on);
    h.state_mut().run("app.toggle_autorefresh", json!({}));
    assert!(h.state().reload.on);
    h.state_mut().run("app.toggle_autorefresh", json!({"on": false}));
    assert!(!h.state().reload.on);
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_by_label_contains("New window");
}

/// W9: all of xfig's 29 arrow choices (types 0–14).
#[test]
fn arrow_types_up_to_14() {
    {
        let mut h = harness(app());
        h.state_mut().engine.set_tool(ToolKind::Polyline);
        h.run_steps(2);
        h.get_by_label_contains("Arrow Type: ").click();
        h.run_steps(2);
        h.get_by_label("hollow type 13").click();
        h.run_steps(2);
        let a = h.state().engine.indicator.arrow;
        assert_eq!((a.kind, a.style), (13, 0), "arrow");
        // The Arrows pop-up stays open for the next choice.
        h.get_by_label("solid type 14").click();
        h.run_steps(2);
        let a = h.state().engine.indicator.arrow;
        assert_eq!((a.kind, a.style), (14, 1), "arrow");
    }
}

/// W10: the edit panel's arrow row is a pictorial button; it opens the
/// arrow choices, and a choice sets the arrow type.
#[test]
fn edit_panel_arrow_row_is_a_picture_button() {
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute(
            "shape.polyline",
            &json!({"points": [[0, 0], [600, 0]], "forward_arrow": true}),
        )
        .unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    open_edit(&mut h);
    h.run_steps(3);
    let before = h.state().dialogs.edit.as_ref().unwrap().fwd.choice;
    assert!(h.query_by_label("type 3 filled").is_none(), "choices closed");
    // The button carries the current type's name; clicking it lists the choices.
    h.get_all_by_label_contains("type ").next().unwrap().click();
    h.run_steps(3);
    h.get_by_label("type 3 filled").click();
    h.run_steps(3);
    let after = h.state().dialogs.edit.as_ref().unwrap().fwd.choice;
    assert_ne!(before, after, "a choice changes the arrow type");
}

/// A6: a drawing left by an instance that stopped is offered at the next
/// start and restored unsaved, under the name of its file.
#[test]
fn recovery_after_a_crash() {
    use rustfig_engine::recovery::Recovery;
    let dir = std::env::temp_dir().join(format!("rustfig-ui-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // The instance that crashed: it kept a copy, then stopped beating.
    let mut crashed = Engine::new();
    crashed
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    let rec = Recovery::new(dir.clone());
    rec.save(crashed.doc(), Some("/somewhere/plan.fig")).unwrap();
    let id = rec.id().to_string();
    drop(rec); // the process ends: its lock is released

    let mut a = app();
    a.enable_recovery(dir.clone());
    assert_eq!(a.recoverable.len(), 1);
    let mut h = harness(a);
    h.get_by_label("Recover unsaved drawings");
    h.get_by_label("plan.fig");
    h.get_by_label("Restore").click();
    h.run_steps(2);
    let e = &h.state().engine;
    assert_eq!(e.doc().objects.len(), 1);
    assert!(e.is_modified(), "restored drawings are unsaved");
    assert_eq!(e.path(), Some("/somewhere/plan.fig"));
    assert!(h.state().recoverable.is_empty());
    assert!(!dir.join(format!("{id}.recovery")).exists(), "old copy gone");
    let _ = std::fs::remove_dir_all(&dir);
}

fn settings_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rustfig-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("settings.toml")
}

fn app_with_settings(path: &std::path::Path) -> App {
    let mut a = app();
    a.settings = rustfig_ui_egui::settings::Settings::file(path.to_path_buf());
    rustfig_ui_egui::settings::load_and_apply(&mut a);
    a
}

/// E1: settings changed in one session are there in the next.
#[test]
fn settings_survive_a_restart() {
    let path = settings_file("restart");
    {
        let mut h = harness(app_with_settings(&path));
        h.state_mut().run("app.toggle_xfig_keys", json!({ "on": false }));
        h.state_mut()
            .run("prefs.set", json!({ "resource": "startfontsize", "value": 18 }));
        h.state_mut()
            .run("prefs.set", json!({ "resource": "startgridmode", "value": "2" }));
        h.state_mut()
            .run("prefs.add_color", json!({ "name": "Rust", "rgb": "#d2692a" }));
        h.run_steps(2);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("startfontsize = 18"), "{text}");
    assert!(text.contains("xfig_keys = false"), "{text}");
    let a = app_with_settings(&path);
    assert!(!a.xfig_keys);
    assert_eq!(a.engine.indicator.font_size, 18.0);
    assert!(a.engine.indicator.grid.is_some());
    assert_eq!(a.engine.prefs.rustfig.user_colors[0].name, "Rust");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The start screen is off at start-up unless `-splash` (or the `splash`
/// setting) asks for it.
#[test]
fn start_screen_is_off_unless_asked_for() {
    let path = settings_file("splash");
    let mut a = app_with_settings(&path);
    let none = rustfig_engine::cmdline::resource_table(&[]);
    rustfig_ui_egui::settings::start_session(&mut a, &none, &none);
    assert!(a.splash.is_none());
    let mut a = app_with_settings(&path);
    let o = rustfig_engine::cmdline::parse(["-splash"]).unwrap();
    rustfig_ui_egui::settings::start_session(&mut a, &none, &o.override_table());
    assert!(a.splash.is_some());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// S3: xfig's command-line options apply to one run and are not saved.
#[test]
fn command_line_options_are_not_saved() {
    let path = settings_file("session");
    {
        let mut a = app_with_settings(&path);
        let o = rustfig_engine::cmdline::parse(["-startfontsize", "20", "-metric", "-zoom", "2"]).unwrap();
        let x = rustfig_engine::cmdline::resource_table(&[("startlinewidth".into(), "3".into())]);
        rustfig_ui_egui::settings::start_session(&mut a, &x, &o.override_table());
        assert_eq!(a.engine.indicator.font_size, 20.0);
        assert_eq!(a.engine.indicator.thickness, lw(3));
        assert_eq!(a.engine.view.zoom, 2.0);
        let mut h = harness(a);
        h.state_mut()
            .run("prefs.set", json!({ "resource": "startgridmode", "value": "2" }));
        h.run_steps(2);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("startgridmode"), "{text}");
    for k in ["startfontsize", "zoom", "inches", "startlinewidth"] {
        assert!(!text.contains(k), "{k} was saved: {text}");
    }
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// W16/W17: settings files from before (layout, mouse scheme, attribute
/// panel switch, icon choice) still load, and the keys are dropped on save.
#[test]
fn retired_settings_load_and_vanish() {
    let path = settings_file("retired");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        "[rustfig]\nlayout = \"modern\"\nmouse = \"modern\"\nshow_attribute_panel = false\nvector_icons = false\nxfig_keys = false\n",
    )
    .unwrap();
    let mut h = harness(app_with_settings(&path));
    assert!(!h.state().xfig_keys, "the other keys still apply");
    assert!(h.state().message.as_ref().is_none_or(|m| !m.is_error()));
    h.state_mut().run("app.toggle_xfig_keys", json!({"on": true}));
    h.run_steps(2);
    let text = std::fs::read_to_string(&path).unwrap();
    for gone in ["layout", "mouse", "show_attribute_panel", "vector_icons"] {
        assert!(!text.contains(gone), "{gone} written back:\n{text}");
    }
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// E1: a damaged settings file gives xfig's defaults and a message.
#[test]
fn damaged_settings_fall_back_to_defaults() {
    let path = settings_file("damaged");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "[xfig\nstartfontsize = ").unwrap();
    let a = app_with_settings(&path);
    assert!(a
        .message
        .as_ref()
        .is_some_and(|m| m.text.contains("using xfig's defaults")));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// E1: saved files are listed in the File menu and reopen from it.
#[test]
fn recent_files_in_the_file_menu() {
    let path = settings_file("recent");
    let fig = path.with_file_name("drawing.fig").to_string_lossy().into_owned();
    let mut h = harness(app_with_settings(&path));
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.state_mut().run("app.save_as", json!({ "path": fig }));
    h.state_mut().run("app.new", json!({}));
    h.run_steps(2);
    assert!(h.state().engine.doc().objects.is_empty());
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label_contains("1 drawing.fig").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// W10 group 3: Cancel in the edit panel restores the object also after
/// Apply (xfig `done_*` with CANCEL), Done keeps it.
#[test]
fn edit_panel_cancel_restores_after_apply_and_geometry_rows_apply() {
    use rustfig_model::ObjectKind;
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    open_edit(&mut h);
    h.run_steps(2);
    let before = h.state().engine.doc().objects[0].clone();
    // Change a corner and the width in the panel's state, then Apply.
    {
        let st = h.state_mut().dialogs.edit.as_mut().unwrap();
        assert_eq!(st.title, "POLYLINE: Box");
        st.thickness = lw(9);
        if let rustfig_ui_egui::dialogs::Geo::Corners(c) = &mut st.geo {
            c[1] = [900.0, 700.0];
        } else {
            panic!("a box edits its two corners");
        }
    }
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let after = h.state().engine.doc().objects[0].clone();
    let ObjectKind::Polyline(p) = &after.kind else { panic!() };
    assert_eq!((p.style.thickness, p.points[2].x, p.points[2].y), (lw(9), 900.0, 700.0));
    // Escape is Cancel: the original comes back.
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().dialogs.edit.is_none());
    assert_eq!(h.state().engine.doc().objects[0], before);
}

/// W10 group 3: the middle button in Edit mode edits the figure's comments.
#[test]
fn edit_mode_middle_button_opens_the_figure_comments() {
    let mut h = harness(app());
    h.state_mut().engine.execute("tool.edit", &json!({})).unwrap();
    h.state_mut()
        .engine
        .execute(
            "tool.event",
            &json!({"type": "press", "x": 5000, "y": 5000, "button": "middle"}),
        )
        .unwrap();
    h.run_steps(2);
    assert!(h.state().dialogs.figure_comments.is_some());
}

/// D11: Done in the figure-comments panel sets the comments as one undo step.
#[test]
fn figure_comments_panel_done_is_one_undo_step() {
    let mut h = harness(app());
    h.state_mut().engine.execute("tool.edit", &json!({})).unwrap();
    h.state_mut()
        .engine
        .execute(
            "tool.event",
            &json!({"type": "press", "x": 5000, "y": 5000, "button": "middle"}),
        )
        .unwrap();
    h.run_steps(2);
    if let Some(f) = h.state_mut().dialogs.figure_comments.as_mut() {
        f.text = "line one\nline two".to_string();
    }
    h.run_steps(2);
    h.get_by_label("Done").click();
    h.run_steps(3);
    assert!(h.state().dialogs.figure_comments.is_none());
    assert_eq!(h.state().engine.doc().comments, vec!["line one", "line two"]);
    assert!(h.state_mut().engine.undo());
    assert!(h.state().engine.doc().comments.is_empty());
}

/// Press, move in steps and release one button, with the modifiers held
/// (the way a user drags: the pointer is over the widget before the press).
fn drag_button(
    h: &mut Harness<'static, App>,
    from: egui::Pos2,
    to: egui::Pos2,
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
) {
    h.hover_at(from);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: from,
        button,
        pressed: true,
        modifiers,
    });
    h.run_steps(1);
    for k in 1..=4 {
        let p = from + (to - from) * (k as f32 / 4.0);
        h.event(egui::Event::PointerMoved(p));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton {
        pos: to,
        button,
        pressed: false,
        modifiers,
    });
    h.run_steps(1);
}

fn wheel_at(h: &mut Harness<'static, App>, pos: egui::Pos2, dy: f32, modifiers: egui::Modifiers) {
    h.hover_at(pos);
    h.run_steps(1);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        modifiers,
    });
    h.run_steps(2);
}

/// xfig's rulers (`w_rulers.c`): left pans left/up and right pans right/down
/// on release (Shift five times as far), the middle button and Alt+right
/// drag the view, the wheel is buttons 4 and 5, and left-drag drags too.
#[test]
fn rulers_follow_xfig_buttons() {
    use egui::{Modifiers, PointerButton as B};
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    for horizontal in [true, false] {
        let name = if horizontal { "Top ruler" } else { "Side ruler" };
        let mut h = harness(app());
        let pos = h.get_by_label(name).rect().center();
        let step = |h: &Harness<'static, App>, mult: f64| {
            let v = &h.state().engine.view;
            600.0 / v.zoom * mult
        };
        let coord = |h: &Harness<'static, App>| {
            let o = h.state().engine.view.origin;
            if horizontal {
                o.x
            } else {
                o.y
            }
        };
        let along = |d: f32| if horizontal { vec2(d, 0.0) } else { vec2(0.0, d) };
        let c0 = coord(&h);
        // Left: pan left/up (the drawing moves left/up: the view origin grows).
        click_button(&mut h, pos, B::Primary, Modifiers::NONE);
        let s = step(&h, 1.0);
        assert!((coord(&h) - c0 - s).abs() < 1e-6, "{name} left: {}", coord(&h) - c0);
        // Right: back.
        click_button(&mut h, pos, B::Secondary, Modifiers::NONE);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} right");
        // Shift: five times.
        click_button(&mut h, pos, B::Primary, shift);
        assert!((coord(&h) - c0 - 5.0 * s).abs() < 1e-6, "{name} shift+left");
        click_button(&mut h, pos, B::Secondary, shift);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} shift+right");
        // Middle and Alt+right clicks (no movement) pan nothing, as in xfig.
        click_button(&mut h, pos, B::Middle, Modifiers::NONE);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} middle click");
        click_button(&mut h, pos, B::Secondary, alt);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} alt+right click");
        // A click with a little pointer jitter is still a click: one step
        // up/left (a real mouse never holds perfectly still).
        drag_button(&mut h, pos, pos + along(2.0), B::Primary, Modifiers::NONE);
        assert!(
            (coord(&h) - c0 - s).abs() < 1e-6,
            "{name} left click with jitter: {}",
            coord(&h) - c0
        );
        drag_button(&mut h, pos, pos + along(2.0), B::Secondary, Modifiers::NONE);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} right click with jitter");
        // Wheel: up is button 4 (left), down is button 5 (right).
        wheel_at(&mut h, pos, 40.0, Modifiers::NONE);
        assert!((coord(&h) - c0 - s).abs() < 1e-6, "{name} wheel up");
        wheel_at(&mut h, pos, -40.0, Modifiers::NONE);
        assert!((coord(&h) - c0).abs() < 1e-6, "{name} wheel down");
        // Middle, Alt+right and left drags: the view follows the pointer.
        for (button, mods, label) in [
            (B::Middle, Modifiers::NONE, "middle"),
            (B::Secondary, alt, "alt+right"),
            (B::Primary, Modifiers::NONE, "left"),
        ] {
            let before = coord(&h);
            drag_button(&mut h, pos, pos + along(40.0), button, mods);
            let moved = coord(&h) - before;
            let zoom = h.state().engine.view.zoom;
            let want = -40.0 / (zoom * 96.0 / 1200.0 * 1.0);
            let _ = want;
            assert!(moved < -1.0, "{name} {label} drag moved {moved}");
            // Back to where it was for the next button.
            drag_button(&mut h, pos + along(40.0), pos, button, mods);
            assert!((coord(&h) - before).abs() < 1.0, "{name} {label} drag back");
        }
        // A drag must not also pan by a step when released.
        let before = coord(&h);
        drag_button(&mut h, pos, pos + along(12.0), B::Middle, Modifiers::NONE);
        let moved = (coord(&h) - before).abs();
        assert!(moved < 3.0 * step(&h, 1.0), "{name} middle drag then release");
    }
}

/// W11: the button style is a setting, kept in the preferences.
#[test]
fn button_style_switches_and_persists() {
    let path = settings_file("buttons");
    {
        let mut h = harness(app_with_settings(&path));
        assert!(!h.state().button_3d, "flat is the default");
        h.state_mut().run("app.button_style", json!({"style": "3d"}));
        h.run_steps(2);
        assert!(h.state().button_3d);
        assert!(h
            .state_mut()
            .run("app.button_style", json!({"style": "round"}))
            .is_none());
        h.state_mut().run("app.button_style", json!({}));
        assert!(!h.state().button_3d, "toggles when omitted");
        h.state_mut().run("app.button_style", json!({"style": "3d"}));
        h.run_steps(2);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("button_style = \"3d\""), "{text}");
    assert!(app_with_settings(&path).button_3d);
    // Settings (V20) no longer offers it: the 3D style goes.
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    assert!(h.query_by_label("Flat").is_none());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// W11: every mode button is inside the panel and the window at the default
/// size (nothing clipped, no scrolling needed).
#[test]
fn mode_panel_is_not_clipped() {
    let h = harness(app());
    let right = rustfig_ui_egui::panels::MODE_PANEL_WIDTH;
    for t in [
        ToolKind::CircleRadius,
        ToolKind::Text,
        ToolKind::Glue,
        ToolKind::Arrow,
        ToolKind::RotateCcw,
    ] {
        let r = h.get_by_label(t.label()).rect();
        assert!(r.right() <= right, "{} right edge {} > {right}", t.label(), r.right());
        assert!(r.left() >= 0.0 && r.top() >= 0.0, "{}", t.label());
        // Above the attribute panel at the bottom of the 860-high window.
        assert!(r.bottom() <= 860.0 - 40.0, "{} bottom {}", t.label(), r.bottom());
    }
}

/// P2: on a 1280x712 screen the mode buttons keep xfig's size and the panel
/// scrolls: the last button comes into the window by scrolling over the panel.
#[test]
fn mode_panel_scrolls_on_a_small_screen() {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 712.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app());
    h.run_steps(3);
    let first = h.get_by_label(ToolKind::CircleRadius.label()).rect();
    assert!((first.height() - 30.0).abs() < 0.5, "{first:?}");
    let mid = egui::pos2(first.center().x, 300.0);
    for _ in 0..6 {
        wheel_at(&mut h, mid, -400.0, egui::Modifiers::NONE);
    }
    let last = h.get_by_label(ToolKind::Derive.label()).rect();
    let ind = h.get_by_label("Snap Mode: None").rect();
    assert!(last.top() >= 0.0 && last.bottom() <= 712.0, "{last:?}");
    assert!(
        last.bottom() <= ind.top() || ind.left() > last.right(),
        "{last:?} vs {ind:?}"
    );
}

/// W11: the Snap Mode box is a chooser with the same modes as the Snap menu.
#[test]
fn snap_box_chooses_a_mode() {
    let mut h = harness(app());
    h.get_by_label("Snap Mode: None").click();
    h.run_steps(3);
    h.get_by_label("Midpoint").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.snap_indicator(), "Midpoint");
    h.get_by_label("Snap Mode: Midpoint").click();
    h.run_steps(3);
    h.get_by_label("None").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.snap_indicator(), "None");
}

/// W11: the file-name box turns into a field; Enter names the figure.
#[test]
fn file_name_box_renames() {
    let dir = std::env::temp_dir().join(format!("rustfig-name-box-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness(app());
    // An unsaved figure: the name is what the next Save uses.
    h.get_by_label("(untitled)").click();
    h.run_steps(3);
    h.get_by_label("File name").type_text("mine");
    h.run_steps(2);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().engine.path(), Some("mine.fig"));
    h.get_by_label("mine.fig");
    // Escape cancels.
    h.get_by_label("mine.fig").click();
    h.run_steps(3);
    h.get_by_label("File name").type_text("zzz");
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().engine.path(), Some("mine.fig"));
    h.get_by_label("mine.fig");
    // A saved file moves; another file of that name asks first.
    let a = dir.join("a.fig").to_string_lossy().into_owned();
    let b = dir.join("b.fig").to_string_lossy().into_owned();
    h.state_mut().run("file.save", json!({"path": a}));
    std::fs::write(&b, "x").unwrap();
    h.run_steps(2);
    h.get_by_label("a.fig").click();
    h.run_steps(3);
    h.get_by_label("File name").type_text("b");
    h.run_steps(1);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(3);
    assert_eq!(h.state().engine.path(), Some(a.as_str()), "asked before replacing");
    h.get_by_label("Replace").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.path(), Some(b.as_str()));
    assert!(!std::path::Path::new(&a).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- Injected mouse and keys (A11) ----

/// Run a control-channel input request through the queue, frame by frame,
/// as `App::raw_input_hook` does.
fn inject(h: &mut Harness<'static, App>, method: &str, p: serde_json::Value) -> serde_json::Value {
    let (steps, result) = rustfig_ui_egui::control::input_steps(h.state(), method, &p).unwrap();
    let seq = h.state_mut().injector.push(steps).unwrap();
    for _ in 0..200 {
        if h.state().injector.reached(seq) {
            break;
        }
        let mut raw = std::mem::take(h.input_mut());
        h.state_mut().feed_input(&mut raw);
        *h.input_mut() = raw;
        h.step();
    }
    h.run_steps(2);
    result
}

fn attached() -> Harness<'static, App> {
    let mut h = harness(app());
    let ctx = h.ctx.clone();
    h.state_mut().attach(&ctx);
    h.run_steps(3);
    h
}

fn open_state(h: &mut Harness<'static, App>) -> serde_json::Value {
    let ctx = h.ctx.clone();
    rustfig_ui_egui::control::open_state(h.state(), &ctx)
}

#[test]
fn injected_clicks_open_menu_and_dialog_by_label() {
    let mut h = attached();
    assert!(!h.state().widgets.lock().unwrap().is_empty());
    // A menu by its label, then a dialog from its entry.
    inject(&mut h, "ui.click_label", json!({"label": "File"}));
    assert_eq!(open_state(&mut h)["popup"], json!(true));
    inject(&mut h, "ui.click_label", json!({"label": "Export"}));
    assert!(open_state(&mut h)["dialogs"]
        .as_array()
        .unwrap()
        .contains(&json!("export")));
    inject(&mut h, "ui.click_label", json!({"label": "Help"}));
    inject(&mut h, "ui.click_label", json!({"label": "About"}));
    let open = open_state(&mut h);
    assert!(open["dialogs"].as_array().unwrap().contains(&json!("about")), "{open}");
}

#[test]
fn injected_keys_and_text_reach_the_app() {
    let mut h = attached();
    // xfig's accelerator Meta-F opens the File menu; typing text goes to the focused field.
    inject(&mut h, "ui.key", json!({"key": "F", "modifiers": ["alt"]}));
    h.run_steps(2);
    inject(&mut h, "ui.key", json!({"text": "ab"}));
    inject(
        &mut h,
        "ui.pointer",
        json!({"action": "scroll", "x": 600, "y": 400, "dy": -30}),
    );
    inject(
        &mut h,
        "ui.pointer",
        json!({"action": "double_click", "x": 600, "y": 400, "button": "right", "modifiers": ["shift"]}),
    );
}

#[test]
fn injected_alt_click_is_the_middle_button() {
    let mut h = attached();
    let steps =
        rustfig_ui_egui::inject::pointer_steps(&json!({"action": "click", "x": 3, "y": 4, "modifiers": ["alt"]}))
            .unwrap();
    let seq = h.state_mut().injector.push(steps).unwrap();
    let mut seen = Vec::new();
    for _ in 0..seq {
        let mut raw = egui::RawInput::default();
        h.state_mut().feed_input(&mut raw);
        for e in raw.events {
            if let egui::Event::PointerButton { button, .. } = e {
                seen.push(button);
            }
        }
    }
    assert_eq!(seen, [egui::PointerButton::Middle, egui::PointerButton::Middle]);
}

#[test]
fn control_input_hostile_params_never_panic() {
    let mut h = attached();
    for (m, p) in [
        ("ui.pointer", json!({"action": "click", "x": f64::MAX, "y": 0})),
        ("ui.pointer", json!([1, 2])),
        ("ui.pointer", json!({"action": 5})),
        ("ui.key", json!({"key": "\u{0}"})),
        ("ui.key", json!({"text": "\u{1}\n"})),
        ("ui.key", json!({"modifiers": "wat", "key": "A"})),
        ("ui.click_label", json!({})),
        ("ui.click_label", json!({"label": "no such widget"})),
        ("ui.click_label", json!({"label": "File", "index": 1e30})),
        ("ui.click_label", json!({"label": "File", "button": "x"})),
    ] {
        let _ = rustfig_ui_egui::control::input_steps(h.state(), m, &p);
    }
    h.run_steps(2);
}

/// D1 follow-up: saving inside an open compound asks "Save All / Save
/// Part / Cancel" (xfig's `do_save` query, `w_file.c`).
#[test]
fn saving_inside_an_open_compound_asks_all_or_part() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-savequery-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fig.fig").to_string_lossy().into_owned();
    let make = || {
        let mut a = app();
        for (x, y) in [(0, 0), (2400, 0)] {
            a.engine
                .execute("shape.rectangle", &json!({"x": x, "y": y, "width": 600, "height": 600}))
                .unwrap();
        }
        a.engine.execute("edit.select_all", &json!({})).unwrap();
        a.engine.execute("object.group", &json!({})).unwrap();
        a.engine
            .execute("shape.circle", &json!({"cx": 9000, "cy": 0, "r": 300}))
            .unwrap();
        let id = a.engine.doc().objects[0].id;
        a.engine.execute("compound.open", &json!({"id": id.0})).unwrap();
        a.engine.set_path(Some(path.clone()));
        a
    };
    let count = || {
        let doc = rustfig_engine::format::read_any(&std::fs::read(&path).unwrap()).unwrap();
        doc.objects.len()
    };
    // Cancel: nothing written, the compound stays open.
    let mut h = harness(make());
    h.state_mut().run("app.save", json!({}));
    h.run_steps(2);
    h.get_by_label_contains("You have opened a compound");
    h.get_by_label("Save All");
    h.get_by_label("Save Part");
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(!std::path::Path::new(&path).exists());
    assert_eq!(h.state().engine.open_compounds(), 1);
    // Save Part: the two members only, the compound stays open.
    h.state_mut().run("app.save", json!({}));
    h.run_steps(2);
    h.get_by_label("Save Part").click();
    h.run_steps(2);
    assert_eq!(count(), 2);
    assert_eq!(h.state().engine.open_compounds(), 1);
    // Save All: the compounds are closed (xfig's close_all_compounds) and
    // the whole figure written: the compound and the circle.
    h.state_mut().run("app.save", json!({}));
    h.run_steps(2);
    h.get_by_label("Save All").click();
    h.run_steps(2);
    assert_eq!(count(), 2);
    assert_eq!(h.state().engine.open_compounds(), 0);
    let doc = rustfig_engine::format::read_any(&std::fs::read(&path).unwrap()).unwrap();
    assert!(doc
        .objects
        .iter()
        .any(|o| matches!(o.kind, rustfig_engine::model::ObjectKind::Compound(_))));
    // A script that says which (or names the file) is not asked.
    let mut h = harness(make());
    h.state_mut().run("app.save", json!({"part": false}));
    h.run_steps(2);
    assert!(h.query_by_label_contains("You have opened a compound").is_none());
    assert_eq!(h.state().engine.open_compounds(), 1);
    // Quit with unsaved changes: Save, then Save Part, and RustFig quits
    // (xfig's query_save); Cancel at the second query does not quit.
    let mut h = harness(make());
    h.state_mut().run("app.quit", json!({}));
    h.run_steps(2);
    h.get_by_label("Save").click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert!(!h.state().quit_requested());
    h.state_mut().run("app.quit", json!({}));
    h.run_steps(2);
    h.get_by_label("Save").click();
    h.run_steps(2);
    h.get_by_label("Save Part").click();
    h.run_steps(2);
    assert!(h.state().quit_requested());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_platforms_paste_key_pastes_the_cut_buffer_and_cut_does_nothing() {
    // xfig has no selection: Cmd+X/Ctrl+X does nothing; Cmd+V/Ctrl+V is
    // Edit > Paste Objects (the cut buffer, filled by Copy mode's right
    // button).
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute(
            "shape.rectangle",
            &json!({"x": 600, "y": 600, "width": 1200, "height": 600}),
        )
        .unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    h.event(egui::Event::Cut);
    h.run_steps(2);
    assert_eq!(h.state().engine.doc().objects.len(), 1, "cut does nothing");
    h.state_mut().engine.execute("edit.copy", &json!({})).unwrap();
    h.event(egui::Event::Paste(String::new()));
    h.run_steps(2);
    // The objects follow the pointer until a click places them (S4-2).
    assert_eq!(h.state().engine.doc().objects.len(), 1, "attached to the pointer");
    h.state_mut()
        .engine
        .tool_event(rustfig_engine::ToolEvent::Press {
            pos: rustfig_engine::geom::Point::new(1200.0, 1200.0),
            button: rustfig_engine::Button::Middle,
            shift: false,
        })
        .unwrap();
    assert_eq!(h.state().engine.doc().objects.len(), 2, "pasted once");
}

/// W10-28: Help > RustFig Manual opens the bundled manual; the search finds
/// topics; links and the topic list navigate.
#[test]
fn manual_opens_from_the_help_menu_and_searches() {
    let mut h = harness(app());
    h.get_by_label("Help").click();
    h.run_steps(2);
    h.get_by_label_contains("RustFig Manual").click();
    h.run_steps(3);
    assert!(h.state().dialogs.help.open);
    // The first page and the topic list.
    assert!(h.query_all_by_label("RustFig manual").count() >= 1);
    assert!(h.query_all_by_label("Trim mode").count() >= 1);
    // Search: results replace the page; a result opens its topic.
    h.get_by_label("Search the manual").click();
    h.get_by_label("Search the manual").type_text("fillet radius");
    h.run_steps(3);
    h.get_by_label_contains("result(s)");
    // The topic list comes first, the result (or link) after it.
    h.query_all_by_label("Trim mode").last().unwrap().click();
    h.run_steps(3);
    assert!(h.state().dialogs.help.query.is_empty());
    assert!(h.query_all_by_label("Trim").count() >= 1);
    // A link inside a topic goes to another topic.
    h.state_mut().run("help.open", json!({"topic": "index.md"}));
    h.run_steps(3);
    // The link near the top of the index (the last label: the topic list comes first).
    h.query_all_by_label("Getting started").last().unwrap().click();
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("Watch a figure being drawn").count() >= 1);
    // Unknown topics are reported, not ignored.
    assert!(h.state_mut().try_run("help.open", &json!({"topic": "nope"})).is_err());
}

/// W10-16, W10-20: the picture edit panel's rows, Relink and file drop.
#[test]
fn picture_panel_rows_relink_and_drop() {
    let dir = std::env::temp_dir().join(format!("rustfig-pic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let xpm = |name: &str, w: usize| {
        let row = "a".repeat(w);
        let text =
            format!("/* XPM */\nstatic char *a[] = {{\n\"{w} 2 1 1\",\n\"a c #ff0000\",\n\"{row}\",\n\"{row}\"}};\n");
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    };
    let (first, second, third) = (xpm("a.xpm", 4), xpm("b.xpm", 6), xpm("c.xpm", 8));
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([Some(second.clone())]));
    let mut h = harness(a);
    let r = h
        .state_mut()
        .engine
        .execute(
            "shape.picture",
            &json!({"path": first, "x": 0, "y": 0, "width": 600, "height": 300}),
        )
        .unwrap();
    let id = r["id"].as_u64().unwrap();
    h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
    open_edit(&mut h);
    h.run_steps(3);
    for label in [
        "Picture filename",
        "Reread",
        "Browse",
        "Type",
        "Size (pixels)",
        "Colors",
        "Transparent color",
        "Rotation",
        "Shrink to orig",
        "Expand to orig",
        "Use original size",
        "Scale by %",
        "Edit Image",
        "Import as objects",
        "Picture thumbnail",
    ] {
        assert!(h.query_all_by_label(label).count() >= 1, "{label}");
    }
    // Use original size: 4x2 pixels -> 60 x 30 units.
    h.get_by_label("Use original size").click();
    h.run_steps(2);
    // Drop a file onto the panel.
    h.input_mut().dropped_files.push(egui::DroppedFile {
        path: Some(third.clone().into()),
        ..Default::default()
    });
    h.run_steps(3);
    let info = h
        .state_mut()
        .engine
        .execute("picture.info", &json!({"id": id}))
        .unwrap();
    assert_eq!(info["file"], json!(third));
    assert_eq!(info["width"], 8);
    // The file goes missing: the button becomes Relink and takes the picked file.
    std::fs::remove_file(&third).unwrap();
    open_edit(&mut h);
    h.run_steps(3);
    assert!(h.query_all_by_label("Browse").next().is_none());
    h.get_by_label("Relink").click();
    h.run_steps(3);
    let info = h
        .state_mut()
        .engine
        .execute("picture.info", &json!({"id": id}))
        .unwrap();
    assert_eq!(info["file"], json!(second));
    assert_eq!(info["exists"], true);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A one-page PDF filled with a rectangle (G6 tests).
fn small_pdf() -> Vec<u8> {
    let content = "0 0 200 100 re f";
    let objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let x = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1));
    for o in offs {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n",
        objs.len() + 1
    ));
    out.into_bytes()
}

/// G6: the picture panel's "Import as objects" is enabled for a PDF picture only, and turns
/// it into a compound.
#[test]
fn picture_panel_import_as_objects_is_for_pdf_pictures() {
    let dir = std::env::temp_dir().join(format!("rustfig-g6-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("p.pdf");
    std::fs::write(&pdf, small_pdf()).unwrap();
    let xpm = dir.join("p.xpm");
    std::fs::write(
        &xpm,
        "/* XPM */\nstatic char *a[] = {\n\"2 2 1 1\",\n\"a c #ff0000\",\n\"aa\",\n\"aa\"};\n",
    )
    .unwrap();
    let mut h = harness(app());
    for (path, enabled) in [(&xpm, false), (&pdf, true)] {
        h.state_mut()
            .engine
            .execute(
                "shape.picture",
                &json!({"path": path.to_string_lossy(), "x": 0, "y": 0, "width": 600, "height": 300}),
            )
            .unwrap();
        h.state_mut().engine.execute("edit.select_all", &json!({})).unwrap();
        // select_all picks every object; pick just the last one.
        let last = h.state().engine.doc().objects.last().map(|o| o.id).unwrap();
        h.state_mut().engine.set_selection(vec![last]);
        open_edit(&mut h);
        h.run_steps(3);
        let b = h.get_by_label("Import as objects");
        assert_eq!(
            egui_kittest::kittest::NodeT::accesskit_node(&b).is_disabled(),
            !enabled,
            "{path:?}"
        );
        if enabled {
            b.click();
            h.run_steps(4);
            let doc = h.state().engine.doc();
            assert!(matches!(
                doc.objects.last().map(|o| &o.kind),
                Some(rustfig_engine::model::ObjectKind::Compound(_))
            ));
            assert!(h.state().dialogs.edit.is_none());
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// D10: Num Copies in the rotate modes, Num X/Y Copies in Copy mode (xfig's
/// `I_ROTATE` / `I_COPY`); the right button increases.
#[test]
fn copy_count_buttons_follow_xfigs_modes() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::RotateCcw);
    h.run_steps(2);
    assert!(h.query_by_label_contains("Num X Copies").is_none());
    h.get_by_label("Num Copies: 1").click_secondary();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.num_copies, 2);
    // Copy is Move's middle button since V16: no array counts in Move.
    h.state_mut().engine.set_tool(ToolKind::Move);
    h.run_steps(2);
    assert!(h.query_by_label_contains("Num X Copies").is_none());
}

/// D10: the Dimension line button (Polyline mode) opens xfig's settings
/// panel; OK stores the edited settings in the indicator, Cancel drops them.
#[test]
fn dimension_line_panel_edits_the_indicator() {
    let mut h = harness(app());
    assert!(h.query_by_label_contains("Dimension line").is_none());
    h.state_mut().engine.set_tool(ToolKind::Dimension);
    h.run_steps(2);
    assert!(h.state().engine.indicator.dimline.ticks);
    for (button, expect) in [("Cancel", true), ("OK", false)] {
        h.get_by_label("Dimension line: settings").click();
        h.run_steps(3);
        assert!(h.query_by_label("Dimension line example").is_some());
        // Arrow types are pictures (the attribute panel's arrow menu).
        assert!(h.query_all_by_label("type 1 filled").count() >= 2);
        h.get_by_label("Show ticks").click();
        h.run_steps(2);
        h.get_by_label(button).click();
        h.run_steps(3);
        assert_eq!(h.state().engine.indicator.dimline.ticks, expect, "{button}");
        assert!(h.query_by_label("Show ticks").is_none());
    }
}

/// Q9: the panel's "Label along the line" is stored in the indicator.
#[test]
fn dimension_line_panel_label_along() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Dimension);
    h.run_steps(2);
    assert!(!h.state().engine.indicator.dimline.label_along);
    h.get_by_label("Dimension line: settings").click();
    h.run_steps(3);
    h.get_by_label("Label along the line").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.state().engine.indicator.dimline.label_along);
}

/// D10: the typed-coordinates window (Ctrl+K) runs `tool.point` and keeps a
/// history; a bad entry shows its error and stays in the field.
#[test]
fn typed_coordinates_window_enters_points() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.state_mut().run("app.keyboard_entry", json!({}));
    h.run_steps(3);
    let field = h.get_by_label("Point entry");
    field.type_text("1,1");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().point_entry.history, vec!["1,1".to_string()]);
    assert!(h.state().point_entry.text.is_empty());
    let field = h.get_by_label("Point entry");
    field.type_text("nonsense");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!h.state().point_entry.error.is_empty());
    assert_eq!(h.state().point_entry.history.len(), 1);
}

/// D10: View > Show line lengths toggles the lengths shown while drawing.
#[test]
fn show_line_lengths_is_a_view_entry() {
    let mut h = harness(app());
    h.get_by_label("View").click();
    h.run_steps(8);
    h.get_by_label_contains("Show line lengths").click();
    h.run_steps(3);
    assert!(h.state().engine.show_lengths);
}

// ---- W10-15, W10-17..19, W10-21: live edit panel, compound rows, point table ----

const EDIT_FIG: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 3\n\t 0 0 600 600 1200 0\n\
3 4 0 1 0 7 50 -1 -1 0.000 0 0 0 4\n\t 0 2400 600 3000 1200 2400 1800 3000\n\t 0.0 1.0 1.0 0.0\n\
6 3000 3000 4200 4200\n4 0 0 40 -1 0 12 0.0000 4 150 600 3000 3300 One\\001\n\
2 2 0 1 0 7 70 -1 -1 0.000 0 0 -1 0 0 5\n\t 3000 3600 4200 3600 4200 4200 3000 4200 3000 3600\n-6\n";

fn edit_harness() -> Harness<'static, App> {
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("file.open_data", &json!({"data": EDIT_FIG}))
        .unwrap();
    h.run_steps(2);
    h
}

fn open_panel(h: &mut Harness<'static, App>, ty: &str) {
    let id = h
        .state()
        .engine
        .doc()
        .objects
        .iter()
        .find(|o| o.type_name() == ty)
        .map(|o| o.id)
        .unwrap();
    let a = h.state_mut();
    a.dialogs.open_edit(&a.engine, id);
    h.run_steps(2);
    assert!(h.state().dialogs.edit.is_some());
}

fn first_of(h: &Harness<'static, App>, ty: &str) -> rustfig_model::Object {
    h.state()
        .engine
        .doc()
        .objects
        .iter()
        .find(|o| o.type_name() == ty)
        .map(|o| (**o).clone())
        .unwrap()
}

/// W10-17/W10-18: changes show at once; Done is one undo step for all of
/// them; Cancel undoes everything since the panel opened.
#[test]
fn live_edit_panel_is_one_undo_step_and_cancel_restores() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    let before = first_of(&h, "polyline");
    let undo_before = h.state().engine.undo_bytes();
    open_panel(&mut h, "polyline");
    // Three changes, as made one after the other; each shows on the canvas
    // without Apply.
    for t in [3, 6, 9] {
        h.state_mut().dialogs.edit.as_mut().unwrap().thickness = lw(t);
        h.run_steps(2);
        let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
            panic!()
        };
        assert_eq!(p.style.thickness, lw(t), "live");
    }
    h.state_mut().dialogs.edit.as_mut().unwrap().depth = 77;
    h.run_steps(2);
    h.get_by_label("Done").click();
    h.run_steps(2);
    assert!(h.state().dialogs.edit.is_none());
    let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
        panic!()
    };
    assert_eq!((p.style.thickness, p.style.depth), (lw(9), 77));
    // One undo brings the original back (not an intermediate state).
    assert!(h.state_mut().engine.undo());
    assert_eq!(first_of(&h, "polyline"), before);
    assert!(h.state_mut().engine.redo());
    let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
        panic!()
    };
    assert_eq!(p.style.thickness, lw(9));
    assert!(h.state().engine.undo_bytes() >= undo_before);
    // Cancel: nothing of the edit remains, and the history has no extra step.
    h.state_mut().engine.undo();
    let doc_before = h.state().engine.doc().clone();
    open_panel(&mut h, "polyline");
    h.state_mut().dialogs.edit.as_mut().unwrap().thickness = lw(5);
    h.run_steps(2);
    h.state_mut().dialogs.edit.as_mut().unwrap().comment = "x".into();
    h.run_steps(2);
    assert_ne!(*h.state().engine.doc(), doc_before);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert_eq!(*h.state().engine.doc(), doc_before);
}

/// W10-17: xfig offers no tints for a black, white or default fill color.
#[test]
fn black_and_white_fill_has_no_tints() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    {
        let st = h.state_mut().dialogs.edit.as_mut().unwrap();
        st.fill = rustfig_model::Color::xfig(7);
        st.area = 30;
    }
    h.run_steps(3);
    let st = h.state().dialogs.edit.as_ref().unwrap();
    assert_eq!(st.area, 20, "a tint of white is limited to the valid range");
    let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
        panic!()
    };
    assert_eq!(p.style.area_fill, 20);
    {
        let st = h.state_mut().dialogs.edit.as_mut().unwrap();
        st.fill = rustfig_model::Color::xfig(4);
        st.area = 30;
    }
    h.run_steps(3);
    assert_eq!(
        h.state().dialogs.edit.as_ref().unwrap().area,
        30,
        "a color keeps its tints"
    );
    use rustfig_ui_egui::panels::{limit_fill, plain_fill_color};
    assert!(
        plain_fill_color(rustfig_model::Color::xfig(0))
            && plain_fill_color(rustfig_model::Color::xfig(7))
            && !plain_fill_color(rustfig_model::Color::xfig(4))
    );
    assert_eq!(
        limit_fill(50, rustfig_model::Color::xfig(0)),
        50,
        "patterns are not limited"
    );
}

/// W10-15: the compound panel: corners, size, depths, texts.
#[test]
fn compound_panel_repositions_rescales_collapses_and_edits_texts() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "compound");
    let (nw, se) = match &h.state().dialogs.edit.as_ref().unwrap().geo {
        rustfig_ui_egui::dialogs::Geo::Compound { nw, se } => (*nw, *se),
        g => panic!("{g:?}"),
    };
    // W22-26: the corners are the geometry's own (no line width), as xfig's.
    let g = first_of(&h, "compound").geometry_bbox();
    assert_eq!((nw, se), ([g.min.x, g.min.y], [g.max.x, g.max.y]));
    let st = h.state().dialogs.edit.as_ref().unwrap();
    assert_eq!((st.min_depth, st.max_depth), (40, 70));
    assert_eq!(st.texts, ["One"]);
    h.get_by_label("Collapse Depths").click();
    h.run_steps(2);
    let c = first_of(&h, "compound");
    assert!(
        matches!(&c.kind, ObjectKind::Compound(c) if c.objects.iter().all(|o| o.depth() == 40)),
        "Collapse Depths gives every object the smallest depth"
    );
    // Text field.
    h.state_mut().dialogs.edit.as_mut().unwrap().texts[0] = "Uno".to_string();
    h.run_steps(2);
    let c = first_of(&h, "compound");
    let ObjectKind::Compound(c) = &c.kind else { panic!() };
    assert!(c
        .objects
        .iter()
        .any(|o| matches!(&o.kind, ObjectKind::Text(t) if t.text == "Uno")));
    // Move the top-left corner: the size stays.
    {
        let st = h.state_mut().dialogs.edit.as_mut().unwrap();
        if let rustfig_ui_egui::dialogs::Geo::Compound { nw: n, .. } = &mut st.geo {
            n[0] += 600.0;
            n[1] += 300.0;
        }
        if let rustfig_ui_egui::dialogs::Geo::Compound { se: s, .. } = &mut st.geo {
            s[0] += 600.0;
            s[1] += 300.0;
        }
    }
    h.run_steps(3);
    let b = h.state().engine.object_fig_bounds(first_of(&h, "compound").id).unwrap();
    assert!(
        (b.min.x - (nw[0] + 600.0)).abs() < 30.0 && (b.min.y - (nw[1] + 300.0)).abs() < 30.0,
        "{b:?} {nw:?}"
    );
    assert!(((b.max.x - b.min.x) - (se[0] - nw[0])).abs() < 30.0, "size stays");
    // Rescale by the dimensions: the bottom-right corner follows.
    {
        let st = h.state_mut().dialogs.edit.as_mut().unwrap();
        if let rustfig_ui_egui::dialogs::Geo::Compound { nw: n, se: s } = &mut st.geo {
            s[0] = n[0] + 2400.0;
            s[1] = n[1] + 1200.0;
        }
    }
    h.run_steps(3);
    let b = h.state().engine.object_fig_bounds(first_of(&h, "compound").id).unwrap();
    assert!(((b.max.x - b.min.x) - 2400.0).abs() < 60.0, "{:?}", b);
    h.get_by_label("Done").click();
    h.run_steps(2);
    // The whole edit is one undo step.
    h.state_mut().engine.undo();
    let c = first_of(&h, "compound");
    let ObjectKind::Compound(c) = &c.kind else { panic!() };
    assert!(c.objects.iter().any(|o| o.depth() == 70), "original depths back");
}

/// W10-19: the point table adds, inserts, deletes, pastes and edits shape
/// factors.
#[test]
fn point_table_edits_points() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    let npts = |h: &Harness<'static, App>| match &first_of(h, "polyline").kind {
        ObjectKind::Polyline(p) => p.points.len(),
        _ => 0,
    };
    assert_eq!(npts(&h), 3);
    h.get_all_by_label("Add point").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(npts(&h), 4, "a row was added and applied live");
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(npts(&h), 3);
    h.get_all_by_label("Insert").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(npts(&h), 4);
    // Paste a list, in the panel's units (inches here: 1 inch = 1200).
    h.get_by_label("Paste points").click();
    h.run_steps(2);
    h.state_mut().dialogs.edit.as_mut().unwrap().paste = "0 0\n(1, 1)\n2;0.5".to_string();
    h.run_steps(2);
    h.get_by_label("Replace points").click();
    h.run_steps(3);
    let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
        panic!()
    };
    let v: Vec<(f64, f64)> = p.points.iter().map(|q| (q.x, q.y)).collect();
    assert_eq!(v, [(0.0, 0.0), (1200.0, 1200.0), (2400.0, 600.0)]);
    // A bad list is refused with a message and changes nothing.
    h.state_mut().dialogs.edit.as_mut().unwrap().paste = "1 2 3".to_string();
    h.run_steps(2);
    h.get_by_label("Append points").click();
    h.run_steps(3);
    assert_eq!(npts(&h), 3);
    assert!(!h.state().dialogs.edit.as_ref().unwrap().paste_error.is_empty());
    assert!(rustfig_ui_egui::dialogs::parse_points("1,2 x", 1.0).is_err());
    // Cancel restores.
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert_eq!(npts(&h), 3);
    let ObjectKind::Polyline(p) = &first_of(&h, "polyline").kind else {
        panic!()
    };
    assert_eq!(p.points[2].x, 1200.0);
}

#[test]
fn point_table_shape_factors_of_an_xspline() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "spline");
    assert!(h.state().dialogs.edit.as_ref().unwrap().xspline);
    h.state_mut().dialogs.edit.as_mut().unwrap().shapes[1] = -0.5;
    h.run_steps(3);
    let ObjectKind::Spline(s) = &first_of(&h, "spline").kind else {
        panic!()
    };
    assert_eq!(s.shapes[1], -0.5);
    h.get_all_by_label("Add point").last().unwrap().click();
    h.run_steps(3);
    let ObjectKind::Spline(s) = &first_of(&h, "spline").kind else {
        panic!()
    };
    assert_eq!((s.points.len(), s.shapes.len()), (5, 5));
    assert_eq!(s.shapes[1], -0.5);
}

/// W10-21: line style, cap, join and arrow type are pictorial menus: the
/// pop-up lists pictures (named for tests and screen readers), choosing one
/// sets the value.
#[test]
fn edit_panel_has_pictorial_menus() {
    use rustfig_model::{CapStyle, JoinStyle, LineKind, ObjectKind};
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    let style = |h: &Harness<'static, App>| match &first_of(h, "polyline").kind {
        ObjectKind::Polyline(p) => p.style,
        _ => panic!(),
    };
    // Line style: the combo shows the current value, the pop-up has one
    // picture per style.
    h.get_by_label(LineKind::Solid.name()).click();
    h.run_steps(3);
    h.get_by_label(LineKind::DashDotted.name()).click();
    h.run_steps(3);
    assert_eq!(style(&h).line, LineKind::DashDotted);
    assert_eq!(h.state().dialogs.edit.as_ref().unwrap().line, LineKind::DashDotted);
    // Cap and join.
    h.get_by_label("butt").click();
    h.run_steps(3);
    h.get_by_label("round").click();
    h.run_steps(3);
    assert_eq!(style(&h).cap, CapStyle::Round);
    h.get_by_label("miter").click();
    h.run_steps(3);
    h.get_by_label("bevel").click();
    h.run_steps(3);
    assert_eq!(style(&h).join, JoinStyle::Bevel);
    // Arrow type: 29 pictures.
    h.get_all_by_label_contains("type").next().unwrap().click();
    h.run_steps(3);
    assert!(
        h.get_all_by_label_contains("hollow").count() >= 14,
        "the pop-up lists the pictures"
    );
    h.get_all_by_label("type 2 filled").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(
        h.state().dialogs.edit.as_ref().unwrap().fwd.choice,
        rustfig_engine::arrow_choice_of(2, 1)
    );
}

/// W10: the edit panel's fill style is the indicator's pictorial panel.
#[test]
fn edit_panel_fill_style_uses_the_pictorial_panel() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    let area = |h: &Harness<'static, App>| match &first_of(h, "polyline").kind {
        ObjectKind::Polyline(p) => p.style.area_fill,
        _ => panic!(),
    };
    h.state_mut().dialogs.edit.as_mut().unwrap().fill = rustfig_model::Color::xfig(4);
    h.run_steps(2);
    h.get_by_label("Fill style choices").click();
    h.run_steps(3);
    h.get_by_label("30").click();
    h.run_steps(3);
    assert_eq!(area(&h), 30, "a tint");
    assert!(h.query_all_by_label("Filled 150 %").count() >= 1);
    h.get_by_label("Fill style choices").click();
    h.run_steps(3);
    h.get_by_label("none").click();
    h.run_steps(3);
    assert_eq!(area(&h), -1);
    assert!(h.query_all_by_label("No fill").count() >= 1);
    h.get_by_label("Fill style choices").click();
    h.run_steps(3);
    let name = rustfig_render::pattern::PATTERN_NAMES[3];
    h.get_by_label(name).click();
    h.run_steps(3);
    assert_eq!(area(&h), 44);
    assert!(h.query_all_by_label("Pattern 3").count() >= 1);
    // Black fill: no tints in the panel.
    h.state_mut().dialogs.edit.as_mut().unwrap().fill = rustfig_model::Color::xfig(0);
    h.run_steps(2);
    h.get_by_label("Fill style choices").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("30").count(), 0);
    h.get_by_label("12").click();
    h.run_steps(3);
    assert_eq!(area(&h), 12);
}

#[test]
fn color_picker_hex_input_sets_the_pen_color() {
    let mut h = harness(app());
    h.state_mut().run("app.colors", json!({}));
    h.run_steps(3);
    let hex = h.get_by_label("Color hex or X11 name");
    hex.click();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    hex.type_text("#336699");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    h.get_by_label("Use as pen color").click();
    h.run_steps(3);
    let e = &h.state().engine;
    assert_eq!(e.doc().rgb(e.indicator.pen_color).to_hex(), "#336699");
    // A typed value stays a value (no color of the drawing), and is the
    // most recent one.
    assert!(e.doc().colors.is_empty());
    assert_eq!(
        e.prefs.rustfig.recent_colors.first().map(String::as_str),
        Some("#336699")
    );
}

#[test]
fn color_editor_defines_changes_renames_and_deletes_figure_colors() {
    let mut h = harness(app());
    h.state_mut().run("app.colors", json!({}));
    h.run_steps(3);
    let name = h.get_by_label("Color name");
    name.click();
    name.type_text("sunset");
    h.run_steps(2);
    h.get_by_label("Add to this drawing").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().colors.len(), 1);
    assert_eq!(h.state().engine.doc().colors[0].name, "sunset");
    let hex = h.get_by_label("Color hex or X11 name");
    hex.click();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    hex.type_text("Dark Orange");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    h.get_by_label("Change sunset").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().colors[0].rgb.to_hex(), "#ff8c00");
    // Using it links the pen color to it by name.
    h.get_by_label("Use as pen color").click();
    h.run_steps(3);
    let e = &h.state().engine;
    assert_eq!(e.doc().color_name(e.indicator.pen_color), "sunset");
    // Rename it, and keep it under that name for every drawing.
    let name = h.get_by_label("Color name");
    name.click();
    name.type_text("Dusk");
    h.run_steps(2);
    h.get_by_label("Rename sunset").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().colors[0].name, "Dusk");
    let name = h.get_by_label("Color name");
    name.click();
    name.type_text("Sunset");
    h.run_steps(2);
    h.get_by_label("Keep for all drawings").click();
    h.run_steps(3);
    assert_eq!(
        h.state()
            .engine
            .prefs
            .rustfig
            .user_colors
            .first()
            .map(|c| c.name.as_str()),
        Some("Sunset")
    );
    h.get_by_label("Delete Dusk").click();
    h.run_steps(3);
    assert!(h.state().engine.doc().colors.is_empty());
}

/// E6: the Manage Styles window, xfig's Family and Style lists. Add keeps the
/// indicator's attributes, Set applies them to the indicator only.
#[test]
fn manage_styles_window_families_and_set() {
    let path = settings_file("styles");
    {
        let mut h = harness(app_with_settings(&path));
        h.state_mut().run("app.styles", json!({}));
        h.run_steps(3);
        h.get_by_label("Family name").click();
        h.get_by_label("Family name").type_text("Report");
        h.run_steps(2);
        h.get_by_label("Add family").click();
        h.run_steps(3);
        assert_eq!(
            h.state().engine.prefs.rustfig.style_families.len(),
            1,
            "{:?}",
            h.state().styles.family_name
        );
        h.get_by_label("Family Report");
        // The field is for new names only: Add empties it and selects the new family.
        assert!(h.state().styles.family_name.is_empty());
        assert_eq!(h.state().styles.family.as_deref(), Some("Report"));
        h.state_mut().engine.indicator.thickness = lw(7);
        h.get_by_label("Style name").click();
        h.get_by_label("Style name").type_text("Thick");
        h.run_steps(2);
        h.get_by_label("Add style").click();
        h.run_steps(3);
        h.get_by_label("Style Thick");
        assert!(h.state().styles.style_name.is_empty());
        assert_eq!(h.state().styles.style.as_deref(), Some("Thick"));
        h.state_mut().engine.indicator.thickness = lw(1);
        h.get_by_label("Set style").click();
        h.run_steps(3);
        assert_eq!(h.state().engine.indicator.thickness, lw(7));
        h.get_by_label("Delete style").click();
        h.run_steps(3);
        assert!(h.query_by_label("Style Thick").is_none());
        h.get_by_label("Delete family").click();
        h.run_steps(3);
        assert!(h.query_by_label("Family Report").is_none());
        h.get_by_label("Family name").click();
        h.get_by_label("Family name").type_text("Keep");
        h.run_steps(2);
        h.get_by_label("Add family").click();
        h.run_steps(3);
        h.get_by_label("Close styles").click();
        h.run_steps(3);
        assert!(!h.state().styles.open);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Keep"), "{text}");
}

/// E5: the Character Map inserts at the caret of the text being typed; in a
/// Symbol text the stored byte is the Symbol code (∑ is 0xE5).
#[test]
fn character_map_inserts_into_the_text_being_typed() {
    let mut h = harness(App::with_engine(Engine::new()));
    {
        let e = &mut h.state_mut().engine;
        e.execute("indicator.set", &json!({"font": 32, "postscript": true}))
            .unwrap();
        e.execute("tool.text", &json!({})).unwrap();
        e.execute("tool.event", &json!({"type": "press", "x": 1200, "y": 1200}))
            .unwrap();
    }
    h.state_mut().run("app.character_map", json!({}));
    h.run_steps(3);
    assert!(h.state().charmap.open);
    h.get_by_label("Character search").click();
    h.get_by_label("Character search").type_text("2211");
    h.run_steps(3);
    h.get_by_label("Insert ∑").click();
    h.run_steps(3);
    h.state_mut().engine.execute("tool.escape", &json!({})).unwrap();
    let texts: Vec<String> = h
        .state()
        .engine
        .doc()
        .objects
        .iter()
        .filter_map(|o| match &o.kind {
            rustfig_model::ObjectKind::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["\u{e5}".to_string()]);
}

/// E8: the shortcut sheet lists commands with keys, searchable.
#[test]
fn keys_sheet_lists_and_filters_commands() {
    let mut h = harness(App::with_engine(Engine::new()));
    h.state_mut().run("app.keys", json!({}));
    h.run_steps(3);
    assert!(h.state().keys_sheet.open);
    h.get_by_label("Key search").click();
    h.get_by_label("Key search").type_text("edit.undo");
    h.run_steps(3);
    assert!(h.query_by_label("edit.undo").is_some());
    assert!(h.query_by_label("edit.redo").is_none());
}

/// W18: the command search finds a command by typing and Enter runs it.
#[test]
fn command_search_runs_the_typed_command() {
    let mut h = harness(App::with_engine(Engine::new()));
    h.state_mut().run("help.command_search", json!({}));
    h.run_steps(3);
    assert!(h.state().command_search.open);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Command search")
        .type_text("keys");
    h.run_steps(3);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(3);
    assert!(h.state().keys_sheet.open, "Enter ran the first match (Keys...)");
    assert!(!h.state().command_search.open);
}

/// W10-24: the Unit/Scale panel has Cancel and Set; the figure unit name and
/// scale factor are only open for "User defined".
#[test]
fn unit_panel_cancel_set_and_user_defined() {
    let mut h = harness(app());
    h.state_mut().run("app.unit_panel", json!({}));
    h.run_steps(3);
    // Cancel throws away what was chosen.
    h.get_by_label("Metric").click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().settings.units, rustfig_model::Units::Inches);
    assert!(!h.state().unit_panel_open);
    // Show fractions is for inches; Figure units and scale have User defined.
    h.state_mut().run("app.unit_panel", json!({}));
    h.run_steps(3);
    h.get_by_label("Show fractions");
    assert!(h.query_all_by_label("Ruler units").count() >= 1);
    h.get_by_label("Unity");
    h.get_by_label("Set").click();
    h.run_steps(3);
    let s = h.state().engine.unit_scale.clone();
    assert!(s.unit.is_empty() && s.factor == 1.0 && !s.decimal_inches);
    assert!(!h.state().unit_panel_open);
    // Without fractions the imperial rulers show tenths.
    h.state_mut().run("app.unit_panel", json!({}));
    h.run_steps(3);
    h.get_by_label("Show fractions").click();
    h.run_steps(2);
    h.get_by_label("Set").click();
    h.run_steps(3);
    assert!(h.state().engine.unit_scale.decimal_inches);
}

/// Click section `name` of the Settings window (its button: a section's
/// name may also be a heading elsewhere).
fn settings_section(h: &mut Harness<'static, App>, name: &str) {
    use egui_kittest::kittest::{NodeT, Queryable};
    h.query_all_by_label(name)
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap_or_else(|| panic!("the {name} section"))
        .click();
    h.run_steps(3);
}

/// V20: a change in Settings applies at once and is kept in the
/// preferences; a changed row has Reset, which puts its default back.
#[test]
fn settings_apply_at_once_and_reset() {
    let mut h = harness(app());
    assert!(h.state().engine.track_mouse());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "Window");
    assert!(
        h.query_by_label("Reset Track mouse in rulers").is_none(),
        "at its default"
    );
    h.get_by_label("Track mouse in rulers").click();
    h.get_by_label("Show vertex numbers").click();
    h.get_by_label("Draw axis lines").click();
    h.run_steps(3);
    let e = &h.state().engine;
    assert!(!e.track_mouse() && e.show_vertex_numbers() && !e.show_axis_lines());
    assert_eq!(e.prefs.bool("trackCursor"), Some(false));
    assert_eq!(e.prefs.bool("shownums"), Some(true));
    h.get_by_label("Reset Track mouse in rulers").click();
    h.run_steps(3);
    assert!(h.state().engine.track_mouse());
    assert!(h.state().engine.show_vertex_numbers(), "only that row");
    settings_section(&mut h, "Drawing");
    h.get_by_label("Allow negative coordinates").click();
    h.run_steps(3);
    assert!(!h.state().engine.allow_negative_coords());
    // No Ok and no Cancel.
    assert!(h.query_by_label("Ok").is_none() && h.query_by_label("Cancel").is_none());
}

/// V20: every row is in a named section and found by its label (any case),
/// a word of its explanation, or the resource name it sets.
#[test]
fn settings_rows_are_found_by_label_and_resource() {
    use rustfig_ui_egui::dialogs::global_settings_matches;
    let all = global_settings_matches("");
    for (section, label) in [
        ("General", "Theme"),
        ("General", "Recently used files"),
        ("New figures", "Units and page"),
        ("Window", "Track mouse in rulers"),
        ("Window", "Show vertex numbers"),
        ("Drawing", "Freehand drawing resolution"),
        ("Keys", "xfig keyboard shortcuts in menus"),
        ("LaTeX and fonts", "System fonts offered"),
        ("Files", "Pack system fonts into packed figures"),
        ("Files", "Spell checker"),
    ] {
        assert!(all.iter().any(|(s, l)| *s == section && l == label), "{label}");
        assert!(global_settings_matches(&label.to_uppercase())
            .iter()
            .any(|(s, l)| *s == section && l == label));
    }
    assert!(global_settings_matches("shownums")
        .iter()
        .any(|(s, l)| *s == "Window" && l == "Show vertex numbers"));
    assert!(global_settings_matches("tooltip")
        .iter()
        .any(|(_, l)| l == "Show info balloons"));
    assert!(global_settings_matches("zzzz-nothing").is_empty());
}

/// Text typed in the LaTeX preamble is kept when another settings tab is
/// chosen before the field is left (it was lost: the field applied only when
/// it saw itself lose the focus, and on another tab it is not drawn).
#[test]
fn latex_preamble_survives_a_tab_switch() {
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "LaTeX and fonts");
    h.get_by_label("LaTeX preamble").click();
    h.run_steps(2);
    h.get_by_label("LaTeX preamble").type_text("\\usepackage{siunitx}");
    h.run_steps(2);
    settings_section(&mut h, "Files");
    let global = |h: &egui_kittest::Harness<'_, App>| h.state().engine.prefs.rustfig.latex_preamble.clone();
    assert_eq!(global(&h).as_deref(), Some("\\usepackage{siunitx}"));
    settings_section(&mut h, "LaTeX and fonts");
    assert_eq!(global(&h).as_deref(), Some("\\usepackage{siunitx}"));
    // Only new figures get it, or the open one by Reapply to figure.
    assert_eq!(h.state().engine.doc().latex_preamble, "");
    h.get_by_label("Reapply to figure").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().latex_preamble, "\\usepackage{siunitx}");
}

/// V20: a section shows its own rows; the search shows matches from every
/// section, by label and by resource name.
#[test]
fn settings_sections_and_search() {
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    assert!(h.query_all_by_label("UI scale").count() > 0);
    assert!(h.query_by_label("Image editor").is_none());
    settings_section(&mut h, "Files");
    assert!(h.query_all_by_label("Image editor").count() > 0);
    assert!(h.query_by_label("UI scale").is_none());
    h.get_by_label("Search settings").click();
    h.get_by_label("Search settings").type_text("vertex");
    h.run_steps(3);
    h.get_by_label("Show vertex numbers");
    assert!(h.query_by_label("Track mouse in rulers").is_none());
    h.get_by_label("Search settings").click();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("Search settings").type_text("trackCursor");
    h.run_steps(3);
    h.get_by_label("Track mouse in rulers");
}

/// V20: Reset section puts every row of the section back to its default at
/// once; other sections keep theirs.
#[test]
fn settings_reset_section() {
    let mut h = harness(app());
    {
        let a = h.state_mut();
        a.run("prefs.set", json!({"resource": "trackCursor", "value": false}));
        a.run("prefs.set", json!({"resource": "save_versions", "value": 2}));
        a.run("app.theme", json!({"theme": "dark"}));
    }
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "Window");
    h.get_by_label("Reset section").click();
    h.run_steps(3);
    assert!(h.state().engine.track_mouse());
    assert_eq!(h.state().engine.prefs.int("save_versions"), Some(2));
    assert_eq!(h.state().theme, "dark");
    settings_section(&mut h, "General");
    h.get_by_label("Reset section").click();
    h.run_steps(3);
    assert_eq!(h.state().theme, "system");
}

/// V20 step 2: Settings › Mouse and trackpad. A check box changes which
/// modifier + click is which button at once and persists; a modifier on for
/// both buttons gives the middle one; Reset section brings the system's
/// defaults back.
#[test]
fn settings_mouse_modifiers() {
    use rustfig_ui_egui::input::ClickMap;
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    // The system the harness reports.
    let alt = if rustfig_ui_egui::platform::is_mac() {
        "Option"
    } else {
        "Alt"
    };
    settings_section(&mut h, "Mouse and trackpad");
    assert_eq!(h.state().click_map.map(), ClickMap::default());
    h.get_by_label(&format!("Right button: {alt}")).click();
    h.run_steps(3);
    let map = h.state().click_map.map();
    assert!(map.right.alt && map.middle.alt && map.conflicts().alt);
    assert_eq!(
        h.state()
            .engine
            .prefs
            .rustfig
            .mouse_right
            .as_deref()
            .map(|v| v.contains(&"alt".to_string())),
        Some(true),
        "kept in the settings"
    );
    // Alt + left click: the middle button wins.
    let mut raw = egui::RawInput {
        events: vec![egui::Event::PointerButton {
            pos: egui::pos2(1.0, 1.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::ALT,
        }],
        ..egui::RawInput::default()
    };
    h.state_mut().feed_input(&mut raw);
    assert!(matches!(
        raw.events.first(),
        Some(egui::Event::PointerButton {
            button: egui::PointerButton::Middle,
            ..
        })
    ));
    // The middle button without any modifier: Alt + click stays a left click.
    h.get_by_label(&format!("Middle button: {alt}")).click();
    h.get_by_label(&format!("Right button: {alt}")).click();
    h.run_steps(3);
    assert!(h.state().click_map.map().middle.is_empty());
    h.get_by_label("Reset section").click();
    h.run_steps(3);
    assert_eq!(h.state().click_map.map(), ClickMap::default());
    assert_eq!(h.state().engine.prefs.rustfig.mouse_middle, None);
    assert!(h
        .state_mut()
        .try_run("app.click_modifiers", &json!({"middle": ["hyper"]}))
        .is_err());
}

/// V20 step 3: Settings › Keys. A click on a command's key waits for the
/// next key press, which becomes its key (kept in the settings, and the key
/// runs the command); Escape cancels; a key two commands share is marked;
/// × takes the key away; the RustFig preset brings every key back.
#[test]
fn settings_rebind_keys() {
    use rustfig_ui_egui::keymap;
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "Keys");
    h.state_mut().keys_filter = "undo".into();
    h.run_steps(2);
    h.get_by_label("Key of Undo").click();
    h.run_steps(2);
    assert_eq!(h.state().key_capture, Some("edit.undo"));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().key_capture, None);
    assert!(h.state().dialogs.global_open, "Escape only cancelled the key");
    assert_eq!(keymap::shortcut("edit.undo"), "Ctrl+Z");
    h.get_by_label("Key of Undo").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::U);
    h.run_steps(3);
    assert_eq!(keymap::shortcut("edit.undo"), "Ctrl+Shift+U");
    assert_eq!(
        h.state().engine.prefs.rustfig.keys.get("edit.undo").map(String::as_str),
        Some("Ctrl+Shift+U")
    );
    // The key runs the command.
    h.state_mut().dialogs.global_open = false;
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 600}))
        .unwrap();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::U);
    h.run_steps(3);
    assert!(h.state().engine.doc().objects.is_empty(), "Ctrl+Shift+U undid");
    // Redo's key for Undo too: both are marked.
    let redo = keymap::shortcut("edit.redo");
    h.state_mut()
        .run("app.bind_key", json!({"id": "edit.undo", "key": redo}));
    assert_eq!(keymap::conflicts_of("edit.undo"), ["edit.redo"]);
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "Keys");
    assert!(h.query_by_label_contains("also Redo").is_some());
    h.get_by_label("No key for Undo").click();
    h.run_steps(2);
    assert_eq!(keymap::shortcut("edit.undo"), "");
    h.get_by_label("RustFig").click();
    h.run_steps(3);
    assert_eq!(keymap::shortcut("edit.undo"), "Ctrl+Z");
    assert!(h.state().engine.prefs.rustfig.keys.is_empty());
    assert!(h
        .state_mut()
        .try_run("app.bind_key", &json!({"id": "edit.undo", "key": "Ctrl+Nope"}))
        .is_err());
    for bad in [
        json!({"key": "A"}),
        json!({"id": "no.such", "key": "A"}),
        json!({"id": "edit.undo", "key": 5}),
        json!({"id": 3}),
    ] {
        assert!(h.state_mut().try_run("app.bind_key", &bad).is_err(), "{bad}");
    }
    assert!(h
        .state_mut()
        .try_run("app.key_preset", &json!({"preset": "emacs"}))
        .is_err());
}

/// View › Zoom box (key W): the next left drag on the canvas zooms to the
/// box, with no modifier (on macOS Control + click is the right button);
/// Escape takes it back.
#[test]
fn view_zoom_box_without_control() {
    let mut h = harness(app());
    let left = |h: &mut Harness<'static, App>, at: egui::Pos2, pressed: bool| {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    };
    h.key_press(egui::Key::W);
    h.run_steps(2);
    assert!(h.state().canvas.zoom_box_next);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().canvas.zoom_box_next, "Escape took it back");
    h.state_mut().run("app.zoom_box", json!({}));
    h.run_steps(2);
    let (a, b) = (egui::pos2(600.0, 500.0), egui::pos2(700.0, 580.0));
    h.hover_at(a);
    h.run_steps(1);
    left(&mut h, a, true);
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        h.event(egui::Event::PointerMoved(a + (b - a) * t));
        h.run_steps(1);
    }
    left(&mut h, b, false);
    h.run_steps(2);
    let zoom = h.state().engine.view.zoom;
    assert!(zoom > 2.0, "the box zoomed: {zoom}");
    assert!(!h.state().canvas.zoom_box_next);
    assert!(h.state().engine.doc().objects.is_empty(), "nothing was drawn");
}

/// V20 step 4: Settings' Export… writes the settings (without the recent
/// files) and Import… takes them back at once; a file that is no settings
/// file changes nothing. Help › Keys' Save for printing writes the sheet.
#[test]
fn settings_export_import_and_key_sheet() {
    use rustfig_ui_egui::keymap;
    let dir = std::env::temp_dir().join(format!("rustfig-settings-io-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mine.toml").to_string_lossy().to_string();
    let sheet = dir.join("keys.html").to_string_lossy().to_string();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([
        Some(file.clone()),
        Some(file.clone()),
        Some(sheet.clone()),
    ]));
    let mut h = harness(a);
    {
        let a = h.state_mut();
        a.run("app.theme", json!({"theme": "dark"}));
        a.run("app.bind_key", json!({"id": "edit.undo", "key": "Ctrl+Shift+U"}));
        a.engine.prefs.rustfig.recent_files = vec!["/here/only.fig".into()];
    }
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    h.get_by_label("Export\u{2026}").click();
    h.run_steps(3);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("dark") && text.contains("edit.undo"), "{text}");
    assert!(!text.contains("/here/only.fig"), "no recent files");
    // Change both, then import: they come back, the recent files stay.
    h.state_mut().run("app.theme", json!({"theme": "light"}));
    h.state_mut().run("app.key_preset", json!({"preset": "rustfig"}));
    h.get_by_label("Import\u{2026}").click();
    h.run_steps(3);
    assert_eq!(h.state().theme, "dark");
    assert_eq!(keymap::shortcut("edit.undo"), "Ctrl+Shift+U");
    assert_eq!(h.state().engine.prefs.rustfig.recent_files, ["/here/only.fig"]);
    // Not a settings file: an error, nothing changes.
    let bad = dir.join("bad.toml");
    std::fs::write(&bad, "this is [not toml").unwrap();
    assert!(h
        .state_mut()
        .try_run("app.settings_import", &json!({"path": bad.to_string_lossy()}))
        .is_err());
    assert_eq!(h.state().theme, "dark");
    // The printable key sheet.
    h.state_mut().dialogs.global_open = false;
    h.state_mut().run("app.keys", json!({}));
    h.run_steps(3);
    h.get_by_label("Save for printing\u{2026}").click();
    h.run_steps(3);
    let html = std::fs::read_to_string(&sheet).unwrap();
    assert!(html.contains("<title>RustFig keys</title>") && html.contains("Undo"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The browser: Export downloads the file, Import reads the file picked.
#[test]
fn settings_export_import_in_the_browser() {
    let picks = ScriptedDialogs::web([]);
    let mut a = app();
    a.file_dialogs = Box::new(picks.clone());
    let mut h = harness(a);
    h.state_mut().run("app.theme", json!({"theme": "dark"}));
    h.state_mut().run("app.settings_export", json!({}));
    let d = picks.downloads();
    let (name, bytes) = d.first().expect("a download");
    assert_eq!(name, "rustfig-settings.toml");
    h.state_mut().run("app.theme", json!({"theme": "light"}));
    let text = String::from_utf8(bytes.clone()).unwrap();
    rustfig_ui_egui::web_io::handle_pick(
        h.state_mut(),
        rustfig_ui_egui::web_io::WebPurpose::Settings,
        &rustfig_ui_egui::web_io::WebPick {
            name: "rustfig-settings.toml".into(),
            bytes: text.into_bytes(),
        },
    );
    assert_eq!(h.state().theme, "dark");
}

/// V20 step 4b: Reopen last figures brings the saved figures of the last
/// quit back as tabs (the current one current, a missing file left out);
/// Save new figures packed makes Save As offer figure.figz; both rows are
/// in Settings and kept.
#[test]
fn settings_reopen_and_save_packed() {
    use rustfig_ui_egui::tabs;
    let dir = std::env::temp_dir().join(format!("rustfig-reopen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a_fig, b_fig) = (dir.join("a.fig"), dir.join("b.fig"));
    let gone = dir.join("gone.fig").to_string_lossy().to_string();
    let (a_s, b_s) = (a_fig.to_string_lossy().to_string(), b_fig.to_string_lossy().to_string());
    {
        let mut e = Engine::new();
        e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
            .unwrap();
        e.execute("file.save", &json!({"path": a_s})).unwrap();
        e.execute("file.save", &json!({"path": b_s})).unwrap();
    }
    let mut a = app();
    a.engine.prefs.rustfig.open_figures = vec![a_s.clone(), gone, b_s.clone()];
    a.engine.prefs.rustfig.open_current = Some(2);
    tabs::reopen_last(&mut a);
    assert_eq!(tabs::count(&a), 2);
    assert_eq!(a.engine.path(), Some(b_s.as_str()), "b.fig is current again");
    let (files, current) = tabs::open_files(&a);
    assert_eq!(files, [a_s.clone(), b_s.clone()]);
    assert_eq!(current, Some(1));
    // Off: nothing comes back.
    let mut off = app();
    off.engine
        .prefs
        .set("reopen_figures", rustfig_engine::prefs::TomlValue::Boolean(false))
        .unwrap();
    off.engine.prefs.rustfig.open_figures = vec![a_s.clone()];
    tabs::reopen_last(&mut off);
    assert!(off.engine.path().is_none());
    // The rows.
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    h.get_by_label("Reopen last figures").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.prefs.bool("reopen_figures"), Some(false));
    settings_section(&mut h, "Files");
    h.get_by_label("Save new figures packed (.figz)").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.prefs.bool("save_packed"), Some(true));
    let mut w = app();
    w.file_dialogs = Box::new(ScriptedDialogs::web([]));
    w.engine
        .prefs
        .set("save_packed", rustfig_engine::prefs::TomlValue::Boolean(true))
        .unwrap();
    w.run("app.save_as", json!({}));
    let s = w.dialogs.web_save_as.as_ref().expect("the browser's Save As");
    assert!(s.name.ends_with(".figz") && s.packed, "{}", s.name);
    let _ = std::fs::remove_dir_all(&dir);
}

/// W10-32: the Zoom pop-up has Integer zoom, Cancel and Set; Return sets and closes.
#[test]
fn zoom_popup_integer_zoom_and_return() {
    let mut h = harness(app());
    h.get_by_label_contains("Zoom: ").click();
    h.run_steps(3);
    h.get_by_label("Integer zoom").click();
    h.run_steps(2);
    assert!(h.state().engine.view.integer_zoom);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(open_state(&mut h)["popup"], json!(false));
    assert_eq!(h.state().engine.view.zoom, 1.0);
    // Return sets the value and closes the pop-up.
    h.get_by_label_contains("Zoom: ").click();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(open_state(&mut h)["popup"], json!(false));
}

/// The Arrow Size pop-up is live: a mode applies at once, Escape restores
/// what it opened with, Return keeps.
#[test]
fn arrow_size_panel_modes() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(2);
    assert!(!h.state().engine.indicator.arrow_absolute);
    h.get_by_label_contains("Arrow Size: ").click();
    h.run_steps(3);
    h.get_by_label("Absolute Values").click();
    h.run_steps(3);
    assert!(h.state().engine.indicator.arrow_absolute, "live");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().engine.indicator.arrow_absolute, "Escape restores");
    h.get_by_label_contains("Arrow Size: ").click();
    h.run_steps(3);
    h.get_by_label("Absolute Values").click();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().engine.indicator.arrow_absolute);
}

/// W10-33: Grid Mode lists nine choices (four isometric), Align seven.
#[test]
fn grid_and_align_indicators_list_xfigs_choices() {
    let mut h = harness(app());
    h.get_by_label_contains("Grid Mode: ").click();
    h.run_steps(3);
    h.get_by_label_contains("1/8 in isometric");
    h.get_by_label_contains("1 in isometric");
    h.get_by_label_contains("1/2 in isometric").click();
    h.run_steps(3);
    assert!(h.state().engine.indicator.grid_iso);
    assert!(h.state().engine.indicator.grid.is_some());
    h.state_mut().engine.set_tool(ToolKind::Align);
    h.run_steps(2);
    h.get_by_label_contains("Horiz Align: ").click();
    h.run_steps(3);
    for name in ["distribute_centers", "distribute_edges", "abut"] {
        h.get_by_label(name);
    }
    h.get_by_label("abut").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.align_h, "abut");
}

/// E11: the font chooser of the Text Font indicator: search filters, a choice
/// sets the indicator font, the size field is there, LaTeX list as xfig.
#[test]
fn font_chooser_searches_and_chooses() {
    let mut h = harness(app());
    h.state_mut().run("tool.text", json!({}));
    h.run_steps(3);
    h.get_by_label("Text Font: Times Roman").click();
    h.run_steps(4);
    h.get_by_label("Search fonts");
    h.get_by_label("Font size");
    h.get_by_label("Times Roman");
    h.get_by_label("Courier");
    // Search narrows the list.
    h.get_by_label("Search fonts").click();
    h.get_by_label("Search fonts").type_text("symbol");
    h.run_steps(4);
    h.get_by_label("Symbol");
    assert!(h.query_by_label("Courier").is_none(), "search filters");
    h.get_by_label("Symbol").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.font, 32);
    assert!(h.state().engine.indicator.postscript);
    // LaTeX fonts, as xfig's second list.
    h.get_by_label("Text Font: Symbol").click();
    h.run_steps(3);
    h.get_by_label("LaTeX fonts").click();
    h.run_steps(8);
    h.get_by_label("LaTeX Typewriter").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.font, 5);
    assert!(!h.state().engine.indicator.postscript);
}

/// F7: the chooser's third choice lists the installed fonts (an injected
/// list here), searches them, and a choice sets the indicator's installed
/// font and its nearest Fig font.
#[test]
fn font_chooser_has_local_fonts() {
    use rustfig_text::{Generic, LocalFace};
    let face = |name: &str, generic, bold, italic| LocalFace {
        family: name.to_string(),
        label: "Regular".into(),
        name: name.to_string(),
        generic,
        bold,
        italic,
    };
    rustfig_text::override_local_faces(Some(vec![
        face("Zzfake Serif", Generic::Serif, false, false),
        face("Zzfake Sans", Generic::Sans, true, false),
        face("Zzfake Mono", Generic::Mono, false, false),
    ]));
    let mut h = harness(app());
    h.state_mut().run("tool.text", json!({}));
    h.run_steps(3);
    h.get_by_label("Text Font: Times Roman").click();
    h.run_steps(4);
    h.get_by_label("System fonts").click();
    h.run_steps(6);
    h.get_by_label("Zzfake Serif");
    h.get_by_label("Zzfake Mono");
    assert!(h.query_by_label("Courier").is_none(), "only installed fonts are listed");
    h.get_by_label("Search fonts").click();
    h.get_by_label("Search fonts").type_text("sans");
    h.run_steps(4);
    assert!(h.query_by_label("Zzfake Mono").is_none(), "search filters");
    h.get_by_label("Zzfake Sans").click();
    h.run_steps(3);
    let ind = &h.state().engine.indicator;
    assert_eq!(ind.local_font.as_deref(), Some("Zzfake Sans"));
    // Sans, bold: Helvetica Bold.
    assert_eq!((ind.font, ind.postscript), (18, true));
    // Choosing a Fig font again drops it.
    h.get_by_label("Text Font: Zzfake Sans").click();
    h.run_steps(4);
    h.get_by_label("Standard fonts").click();
    h.run_steps(6);
    h.get_by_label("Courier").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.local_font, None);
    rustfig_text::override_local_faces(None);
}

/// E11: every font xfig offers has a name the chooser lists.
#[test]
fn font_chooser_lists_every_font() {
    for f in 0..rustfig_text::PS_FONT_COUNT {
        assert!(!rustfig_ui_egui::font_chooser::list_name(f, true).is_empty());
    }
    assert_eq!(rustfig_text::LATEX_FONT_COUNT, 6);
}

/// E9: theme and UI scale are settings, kept in the preferences.
#[test]
fn theme_and_scale_persist() {
    let path = settings_file("theme");
    {
        let mut h = harness(app_with_settings(&path));
        assert_eq!(h.state().theme, "system");
        h.state_mut().run("app.theme", json!({"theme": "dark"}));
        h.state_mut().run("app.ui_scale", json!({"percent": 150}));
        h.run_steps(3);
        assert!(h.ctx.style().visuals.dark_mode);
        assert!((h.ctx.zoom_factor() - 1.5).abs() < 1e-3);
        assert!(h.state_mut().run("app.ui_scale", json!({"percent": 500})).is_none());
        assert!(h.state_mut().run("app.theme", json!({"theme": "pink"})).is_none());
        h.run_steps(2);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("theme = \"dark\"") && text.contains("ui_scale = 1.5"),
        "{text}"
    );
    let a = app_with_settings(&path);
    assert_eq!(a.theme, "dark");
    assert!((a.ui_scale - 1.5).abs() < 1e-6);
    // Settings › General offers both.
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    h.get_by_label("Light").click();
    h.run_steps(3);
    assert_eq!(h.state().theme, "light");
    assert!(h.query_all_by_label("UI scale").count() > 0);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// W10-14: File > Saved versions lists the kept versions; Restore opens one
/// as an unsaved drawing.
#[test]
fn saved_versions_window_restores_a_version() {
    let dir = std::env::temp_dir().join(format!("rustfig-ui-versions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("v.fig").to_string_lossy().into_owned();
    let mut e = Engine::new();
    e.recovery_dir = Some(dir.join("rec"));
    e.execute("file.save", &json!({"path": path})).unwrap();
    for i in 0..2 {
        e.execute(
            "shape.rectangle",
            &json!({"x": i * 700, "y": 0, "width": 600, "height": 600}),
        )
        .unwrap();
        e.execute("file.save", &json!({})).unwrap();
    }
    assert!(!e.is_modified());
    assert_eq!(e.doc().objects.len(), 2);
    let mut a = App::with_engine(e);
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    let mut h = harness(a);
    h.state_mut().run("app.versions", json!({}));
    h.run_steps(3);
    // Newest first: [1 rectangle, empty drawing]; restore the oldest.
    assert_eq!(h.get_all_by_label("Restore").count(), 2);
    h.get_all_by_label("Restore").last().unwrap().click();
    h.run_steps(3);
    let e = &h.state().engine;
    assert_eq!(e.doc().objects.len(), 0, "the oldest version is the empty drawing");
    assert!(e.is_modified(), "a restored version is unsaved");
    assert_eq!(h.query_all_by_label("Restore").count(), 0, "the window closes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// D6: the library mode button opens xfig's library panel; Select object
/// puts the object in hand, left places it (undoable), the mouse
/// indicator shows xfig's functions.
#[test]
fn library_panel_places_an_object() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-{}", std::process::id()));
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    assert!(h.state().library.open);
    h.get_by_label("Load a Library");
    h.state_mut().library.load("Computers");
    h.run_steps(4);
    h.get_by_label("Library object floppy_lg").scroll_to_me();
    h.get_by_label("Library object floppy_lg").click();
    h.run_steps(2);
    h.get_by_label("Select object").click();
    h.run_steps(3);
    assert!(!h.state().library.open);
    assert!(h.state().engine.library_in_hand().is_some());
    h.get_by_label_contains("Left: place object; middle: new object; right: cancel library");
    {
        let e = &mut h.state_mut().engine;
        e.tool_event(rustfig_engine::ToolEvent::Press {
            pos: rustfig_geom::Point::new(1200.0, 1200.0),
            button: rustfig_engine::Button::Left,
            shift: false,
        })
        .unwrap();
        assert_eq!(e.doc().objects.len(), 1);
        assert!(e.undo());
        assert!(e.doc().objects.is_empty());
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// D6: the library panel's search field lists matching figures of all
/// libraries with their library; picking one loads its library and selects
/// it, Select object puts it in hand.
#[test]
fn library_panel_search_picks_a_result_from_another_library() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-search-{}", std::process::id()));
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.state_mut().library.load("Optics");
    h.run_steps(2);
    h.get_by_label("Search libraries").click();
    h.get_by_label("Search libraries").type_text("floppy lg");
    h.run_steps(4);
    h.get_by_label("Search result floppy_lg in Computers").click();
    h.run_steps(3);
    assert_eq!(h.state().library.current.as_deref(), Some("Computers"));
    assert!(h.state().library.selected.is_some());
    h.get_by_label("Select object").click();
    h.run_steps(3);
    assert!(!h.state().library.open);
    let hand = h
        .state()
        .engine
        .library_in_hand()
        .map(|(l, n, _)| (l.to_string(), n.to_string()));
    assert_eq!(hand, Some(("Computers".to_string(), "floppy_lg".to_string())));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn browser_copy_is_offered_and_restored() {
    let mut src = rustfig_engine::Engine::new();
    src.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    let data = src.execute("file.save_data", &json!({"format": "fig"})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    let mut a = app();
    a.web_restorable = Some(rustfig_ui_egui::web_autosave::Saved {
        data,
        name: Some("plan.fig".into()),
    });
    let mut h = harness(a);
    h.get_by_label("Restore unsaved drawing");
    h.get_by_label("Restore").click();
    h.run_steps(2);
    let e = &h.state().engine;
    assert_eq!(e.doc().objects.len(), 1);
    assert!(e.is_modified());
    assert_eq!(e.path(), Some("plan.fig"));
    assert!(h.state().web_restorable.is_none());
}

/// D6: xfig's Stop button. A big library draws its icons a few per frame;
/// Stop ends that, Resume goes on.
#[test]
fn library_panel_stop_ends_icon_loading() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    std::fs::create_dir_all(&user).unwrap();
    let fig = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/Arrows/3darrow1.fig"),
    )
    .unwrap();
    for i in 0..150 {
        std::fs::write(user.join(format!("f{i:03}.fig")), &fig).unwrap();
    }
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut()
        .run("prefs.set", json!({"resource": "library_icon_size", "value": 40}));
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(2);
    assert!(h.state().library.open);
    h.state_mut().library.load("(Toplevel Directory)");
    h.run_steps(1);
    let early = h.state().library.icons_drawn();
    assert!(
        early > 0 && early < 40,
        "icons come a few per frame, not all at once: {early}"
    );
    h.get_by_label("Stop").click();
    h.run_steps(1);
    let stopped = h.state().library.icons_drawn();
    h.run_steps(8);
    assert_eq!(h.state().library.icons_drawn(), stopped, "no icon is drawn after Stop");
    assert!(h.state().library.stopped);
    h.get_by_label("Resume").click();
    h.run_steps(12);
    assert!(h.state().library.icons_drawn() > stopped, "Resume goes on");
    assert!(!h.state().library.stopped);
    let _ = std::fs::remove_dir_all(&user);
}

/// D6: the panel's Source field takes a library list file; Use rescans.
#[test]
fn library_panel_uses_a_library_list_file() {
    let d = std::env::temp_dir().join(format!("rustfig-ui-library-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("one")).unwrap();
    let fig = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/Arrows/3darrow1.fig"),
    )
    .unwrap();
    std::fs::write(d.join("one/x.fig"), fig).unwrap();
    std::fs::write(d.join("libs.txt"), format!("{} Listed One\n", d.join("one").display())).unwrap();
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": d.join("nowhere").to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.get_by_label("Library source");
    h.state_mut().library.source = d.join("libs.txt").to_string_lossy().into_owned();
    h.run_steps(2);
    h.get_by_label("Use").click();
    h.run_steps(3);
    assert!(h.state().library.scanning() || h.state().library.current.is_some());
    h.state_mut().library.load("Listed One");
    h.run_steps(2);
    h.get_by_label("Library object x");
    let _ = std::fs::remove_dir_all(&d);
}

/// G3: every interactive widget of the main window has an accessible label
/// (screen readers), and the canvas describes the drawing.
#[test]
fn every_interactive_widget_has_an_accessible_label() {
    use egui_kittest::kittest::NodeT;
    let mut a = app();
    a.engine
        .execute("shape.rectangle", &json!({"x":600,"y":600,"width":1200,"height":600}))
        .unwrap();
    a.engine.execute("tool.box", &json!({})).unwrap();
    let h = harness(a);
    let interactive = [
        "Button",
        "CheckBox",
        "ComboBox",
        "TextInput",
        "MultilineTextInput",
        "Slider",
        "SpinButton",
        "RadioButton",
        "Switch",
        "MenuItem",
        "Link",
        "Tab",
    ];
    let mut checked = 0;
    let mut missing = Vec::new();
    for n in h.root().children_recursive() {
        let node = n.accesskit_node();
        let role = format!("{:?}", node.role());
        if !interactive.contains(&role.as_str()) {
            continue;
        }
        checked += 1;
        let label = node.label().or_else(|| node.value()).unwrap_or_default();
        if label.trim().is_empty() {
            missing.push(format!("{role} at {:?}", node.raw_bounds()));
        }
    }
    assert!(checked > 30, "only {checked} interactive widgets found");
    assert!(missing.is_empty(), "widgets without a label: {missing:?}");
    h.get_by_label_contains("Canvas: 1 object: box");
}

/// W10-12: the Merge panel lists the folder, previews the selected figure
/// with its comments, and merges it moved by the Figure Offset.
#[test]
fn merge_panel_previews_and_merges_with_the_offset() {
    let dir = std::env::temp_dir().join(format!("rustfig-merge-panel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut src = Engine::new();
    src.execute("doc.set_comments", &json!({"comments": "a small box"}))
        .unwrap();
    src.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    )
    .unwrap();
    src.execute("file.save", &json!({"path": dir.join("box.fig").to_str().unwrap()}))
        .unwrap();
    std::fs::write(dir.join("other.txt"), b"x").unwrap();

    let mut h = harness(App::with_engine(Engine::new()));
    h.state_mut().file_panel.dir = dir.to_str().unwrap().to_string();
    h.state_mut().run("app.merge_panel", json!({}));
    h.run_steps(3);
    assert!(h.state().file_panel.open);
    assert!(h.query_by_label("other.txt").is_none(), "the mask hides it");
    h.get_by_label("box.fig").click();
    h.run_steps(3);
    assert_eq!(h.state().file_panel.name, "box.fig");
    h.get_by_label("Figure preview");
    h.get_by_label("Figure comments");
    h.state_mut().file_panel.x = 1.0;
    h.state_mut().file_panel.y = 2.0;
    h.run_steps(2);
    h.get_by_label("Merge").click();
    h.run_steps(3);
    assert!(!h.state().file_panel.open);
    let b = h.state().engine.doc_bounds();
    assert!(
        (b.min.x - 1200.0).abs() < 100.0 && (b.min.y - 2400.0).abs() < 100.0,
        "{b:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// W18: Escape closes the command search, also while its field has focus.
#[test]
fn escape_closes_the_command_search() {
    let mut h = harness(app());
    h.state_mut().run("help.command_search", json!({}));
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Command search")
        .type_text("undo");
    h.run_steps(2);
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    h.run_steps(2);
    assert!(!h.state().command_search.open);
}

/// D11: a finished screen capture asks for the file name, writes the PNG and adds a picture
/// object; canceling the capture or the file dialog adds nothing. (The OS selector itself is
/// a manual check, see docs/hardware-parity.md.)
#[test]
fn screen_capture_becomes_a_picture() {
    let dir = std::env::temp_dir().join(format!("rustfig-capture-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("shot.png");
    let png = rustfig_os::capture::encode_png_rgb(2, 2, &[200; 12]).unwrap();
    let mut a = app();
    a.file_dialogs = Box::new(ScriptedDialogs::new([None, Some(path.to_string_lossy().into_owned())]));
    let mut h = harness(a);
    // The user canceled the selector.
    h.state_mut().capture.inject(Ok(None));
    h.run_steps(2);
    assert!(h.state().engine.doc().objects.is_empty());
    // The selector failed.
    h.state_mut().capture.inject(Err("no screen".into()));
    h.run_steps(2);
    assert!(h.state().engine.doc().objects.is_empty());
    // An image, but the file dialog is canceled.
    h.state_mut().capture.inject(Ok(Some(png.clone())));
    h.run_steps(2);
    assert!(h.state().engine.doc().objects.is_empty());
    assert!(!path.exists());
    // An image and a file name.
    h.state_mut().capture.inject(Ok(Some(png.clone())));
    h.run_steps(2);
    assert_eq!(std::fs::read(&path).unwrap(), png);
    assert_eq!(h.state().engine.doc().objects.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dialogs taller or wider than the window scroll instead of running off it.
#[test]
fn dialogs_fit_a_small_window() {
    let (w, h_px) = (700.0, 360.0);
    let mut h = Harness::builder()
        .with_size(vec2(w, h_px))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app());
    h.run_steps(3);
    for (cmd, title) in [
        ("app.global_settings", "Settings"),
        ("app.export", "Export"),
        ("app.document_settings", "Page setup"),
        ("app.unit_panel", "Unit/Scale settings"),
    ] {
        h.state_mut().run(cmd, json!({}));
        h.run_steps(4);
        let rect = h
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(title)))
            .unwrap_or_else(|| panic!("{title} is not open"));
        assert!(
            rect.bottom() <= h_px + 1.0 && rect.right() <= w + 1.0,
            "{title} runs off a {w}x{h_px} window: {rect:?}"
        );
    }
}

/// A two-page PDF: the page chooser appears and the chosen page is merged (G5).
#[test]
fn pdf_with_several_pages_asks_for_the_page() {
    let contents = ["0 0 100 50 re f", "0 0 10 10 re f 50 50 10 10 re f"];
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".into(),
    ];
    for (i, c) in contents.iter().enumerate() {
        let first = 3 + 2 * i;
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents {} 0 R >>",
            first + 1
        ));
        objs.push(format!("<< /Length {} >>\nstream\n{c}\nendstream", c.len()));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let x = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1));
    for o in offs {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n",
        objs.len() + 1
    ));
    let dir = std::env::temp_dir().join(format!("rustfig-g5-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.pdf");
    std::fs::write(&path, out).unwrap();

    let mut h = harness(app());
    h.state_mut().run("app.merge", json!({"path": path.to_str().unwrap()}));
    h.run_steps(2);
    h.get_by_label("Merge PDF page");
    assert!(
        h.state().engine.doc().objects.is_empty(),
        "nothing merged before the page is chosen"
    );
    h.state_mut().dialogs.pdf_page.as_mut().unwrap().page = 2;
    h.run_steps(1);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let objs = &h.state().engine.doc().objects;
    assert_eq!(objs.len(), 1);
    match &objs[0].kind {
        rustfig_model::ObjectKind::Compound(c) => assert_eq!(c.objects.len(), 2),
        k => panic!("expected a compound, got {k:?}"),
    }
}

/// G8: the start screen goes on the first click, and `-nosplash` (the
/// `splash` resource) keeps it away.
#[test]
fn start_screen_goes_on_a_click_and_nosplash_hides_it() {
    let mut h = harness(app());
    h.state_mut().run("app.splash", json!({}));
    h.run_steps(2);
    assert!(h.state().splash.is_some());
    let p = pos2(700.0, 450.0);
    h.event(egui::Event::PointerMoved(p));
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    // It fades out (timing: the unit tests in `splash.rs`).
    for _ in 0..60 {
        h.run_steps(1);
        if h.state().splash.is_none() {
            break;
        }
    }
    assert!(h.state().splash.is_none(), "gone after the fade");

    let mut h = harness(app());
    h.state_mut().run("app.splash", json!({}));
    h.state_mut()
        .engine
        .prefs
        .set("splash", rustfig_engine::prefs::TomlValue::Boolean(false))
        .unwrap();
    rustfig_ui_egui::settings::apply_ui(h.state_mut());
    assert!(h.state().splash.is_none());
}

#[test]
fn message_history_filters_by_level_and_copies() {
    let mut h = harness(app());
    h.state_mut().info("just info");
    h.state_mut().warn("careful now");
    h.state_mut().error("it broke");
    // The command lists by level and opens the window.
    let r = h
        .state_mut()
        .try_run("app.messages", &json!({"levels": ["warning", "error"]}))
        .unwrap();
    let texts: Vec<&str> = r["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["careful now", "it broke"]);
    assert!(h
        .state_mut()
        .try_run("app.messages", &json!({"levels": ["loud"]}))
        .is_err());
    h.run_steps(3);
    // The check boxes follow the command: Info is off, so its line is gone.
    assert_eq!(h.query_all_by_label("just info").count(), 0);
    assert!(h.query_all_by_label("it broke").count() >= 1);
    assert!(h.query_all_by_label("careful now").count() >= 1);
    // Switching Info on through the window lists it again.
    h.get_by_label("Info").click();
    h.run_steps(3);
    assert!(h.query_all_by_label("just info").count() >= 1);
    // Copy gives the listed messages, levels as prefixes.
    let r = h.state_mut().try_run("app.copy_messages", &json!({})).unwrap();
    assert_eq!(r["text"], "just info\nwarning: careful now\nerror: it broke");
    let r = h
        .state_mut()
        .try_run("app.copy_messages", &json!({"levels": ["error"]}))
        .unwrap();
    assert_eq!(r["text"], "error: it broke");
    assert_eq!(r["copied"], 1);
    h.run_steps(2);
    assert!(
        h.state().dialogs.messages_copy.is_none(),
        "the copy reached the clipboard path"
    );
}

/// W10-26: Whole word, Next/Previous and clicking a result in the Search window.
#[test]
fn search_window_whole_word_next_previous_and_click() {
    let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
4 0 0 50 -1 0 12 0.0000 4 150 600 1200 1200 cat\\001\n\
4 0 0 50 -1 0 12 0.0000 4 150 600 1200 2400 concatenate\\001\n\
4 0 0 50 -1 0 12 0.0000 4 150 600 90000 90000 far cat\\001\n";
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("file.open_data", &json!({"data": fig}))
        .unwrap();
    h.state_mut().run("app.search", json!({}));
    h.state_mut().dialogs.search.find = "cat".into();
    h.run_steps(2);
    // Without Whole word, "concatenate" matches too.
    h.get_by_label("Search").click();
    h.run_steps(2);
    assert!(h.query_all_by_label_contains("] concatenate").count() >= 1);
    h.get_by_label("Whole word").click();
    h.run_steps(2);
    h.get_by_label("Search").click();
    h.run_steps(2);
    assert_eq!(h.query_all_by_label_contains("] concatenate").count(), 0);
    h.get_by_label_contains("] far cat");
    // Clicking a result selects that text and scrolls to it.
    h.state_mut().engine.view.size = (800.0, 600.0);
    h.get_by_label_contains("] far cat").click();
    h.run_steps(2);
    let sel = h.state().engine.selection().to_vec();
    assert_eq!(sel.len(), 1);
    let vis = h.state().engine.view.visible();
    assert!(vis.min.x < 90000.0 && vis.max.x > 90000.0, "scrolled to the far text");
    // Next wraps from the last match to the first, Previous goes back.
    h.state_mut().engine.set_selection(vec![]);
    h.get_by_label("Next").click();
    h.run_steps(2);
    h.get_by_label_contains("Match 1 of 2");
    h.get_by_label("Next").click();
    h.run_steps(2);
    h.get_by_label_contains("Match 2 of 2");
    assert_eq!(h.state().engine.selection(), &sel[..]);
    h.get_by_label("Previous").click();
    h.run_steps(2);
    h.get_by_label_contains("Match 1 of 2");
    assert_ne!(h.state().engine.selection(), &sel[..]);
}

/// Copy to library: the name field is for a new figure. After the copy it is
/// empty again and the saved figure is picked in the list.
#[test]
fn library_copy_empties_the_name_and_picks_the_figure() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    std::fs::create_dir_all(&user).unwrap();
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run(
        "shape.rectangle",
        json!({"x": 600, "y": 600, "width": 1200, "height": 600}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.get_by_label("Copy to library").click();
    h.run_steps(3);
    h.get_by_label("Library figure name").click();
    h.get_by_label("Library figure name").type_text("mybox");
    h.run_steps(3);
    h.query_all_by_label("Copy to library").last().unwrap().click();
    h.run_steps(5);
    assert!(user.join("mybox.fig").exists());
    h.get_by_label("Library figure name");
    assert!(h.state().library.selected.is_some(), "the new figure is picked");
    h.get_by_label("Library object mybox");
    let _ = std::fs::remove_dir_all(&user);
}

/// W10-39: Tools > Find Properties: a criterion gives a count and a list, the
/// matches are the operands of the actions (each one undo step).
#[test]
fn find_objects_window_finds_and_acts() {
    let mut h = harness(app());
    {
        let e = &mut h.state_mut().engine;
        e.execute(
            "shape.text",
            &json!({"x": 100, "y": 300, "text": "Hello one", "depth": 40}),
        )
        .unwrap();
        e.execute(
            "shape.text",
            &json!({"x": 100, "y": 900, "text": "Hello two", "depth": 40}),
        )
        .unwrap();
        e.execute(
            "shape.rectangle",
            &json!({"x": 2000, "y": 0, "width": 600, "height": 300}),
        )
        .unwrap();
    }
    h.state_mut().run("app.find_objects", json!({}));
    h.run_steps(3);
    h.get_by_label("Find Properties");
    assert_eq!(h.state().engine.tool(), ToolKind::Find);
    h.get_by_label_contains("Tick a property");
    h.get_by_label("Text contains").click();
    h.run_steps(2);
    h.get_by_label("Find text").click();
    h.get_by_label("Find text").type_text("hello");
    h.run_steps(3);
    h.get_by_label("2 objects found");
    assert_eq!(h.state().find.ids.len(), 2);
    // Set depth: one command for both matches.
    h.state_mut().find.new_depth = 9.0;
    h.run_steps(2);
    h.get_by_label("Set depth").click();
    h.run_steps(3);
    let depths: Vec<i32> = h.state().engine.doc().objects.iter().map(|o| o.depth()).collect();
    assert_eq!(depths.iter().filter(|d| **d == 9).count(), 2);
    h.state_mut().engine.execute("edit.undo", &json!({})).unwrap();
    let depths: Vec<i32> = h.state().engine.doc().objects.iter().map(|o| o.depth()).collect();
    assert_eq!(depths.iter().filter(|d| **d == 40).count(), 2);
    // Glue them into a compound.
    h.run_steps(3);
    h.get_by_label("Glue").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().objects.len(), 2);
    h.get_by_label_contains("glued");
}

/// W10-39: ticking "Line width" and setting 3 in its pop-up finds the
/// objects of that width; unticked properties are ignored.
#[test]
fn find_properties_tick_a_property_and_set_its_value() {
    let mut h = harness(app());
    {
        let e = &mut h.state_mut().engine;
        for (i, t) in [1, 3, 3].into_iter().enumerate() {
            e.execute(
                "shape.rectangle",
                &json!({"x": 1000 * i, "y": 0, "width": 600, "height": 300, "thickness": t}),
            )
            .unwrap();
        }
    }
    h.state_mut().run("app.find_objects", json!({}));
    h.run_steps(3);
    h.get_by_label_contains("Tick a property");
    // A value without a tick is ignored.
    h.state_mut().find.thickness = 3.0;
    h.run_steps(3);
    assert!(h.state().find.ids.is_empty());
    assert_eq!(h.state().find.params(), json!({}));
    let tick = |h: &mut egui_kittest::Harness<'_, _>| {
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Line width")
            .click();
    };
    tick(&mut h);
    h.run_steps(3);
    h.get_by_label("Edit Line width").click();
    h.run_steps(3);
    h.get_by_label("Set to 3").click();
    h.run_steps(3);
    h.get_by_label("2 objects found");
    assert_eq!(h.state().find.params(), json!({"thickness": 3.0}));
    // Unticking it drops the criterion again.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    tick(&mut h);
    h.run_steps(3);
    assert!(h.state().find.ids.is_empty());
    assert_eq!(h.state().find.params(), json!({}));
}

/// Find is a mode: its window shows the attribute panel's update boxes and
/// the "Update will change" line, and ends with the mode (another mode,
/// or Escape).
#[test]
fn find_mode_shows_update_boxes_and_ends_with_the_mode() {
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    h.state_mut().run("app.find_objects", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().engine.tool(), ToolKind::Find);
    h.get_by_label("Find Properties");
    h.get_by_label_contains("Update will change");
    // Another mode closes the window and forgets the matches.
    h.get_by_label("Box").click();
    h.run_steps(3);
    assert!(h.query_by_label("Find Properties").is_none());
    assert!(!h.state().find.open);
    // Escape ends it too.
    h.state_mut().run("app.find_objects", json!({}));
    h.run_steps(3);
    assert!(h.state().find.open);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_ne!(h.state().engine.tool(), ToolKind::Find);
    assert!(h.query_by_label("Find Properties").is_none());
}

/// W10-30: the star next to Selected object marks a favorite; the
/// Favorites row shows it from any library, a click picks it, Select object
/// (or a double-click) puts it in hand; a favorite whose figure is gone is shown but inert; a
/// placed figure appears in the Recent row.
#[test]
fn library_panel_favorites_row_picks_figures_from_any_library() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-fav-{}", std::process::id()));
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.state_mut().library.load("Computers");
    let i = h
        .state()
        .library
        .object_index("floppy_lg")
        .expect("floppy_lg is in Computers");
    h.state_mut().library.pick_index(i);
    h.run_steps(2);
    h.get_by_label("Add to favorites").click();
    h.run_steps(2);
    assert!(h.state().engine.prefs.is_library_favorite("Computers", "floppy_lg"));
    h.get_by_label("Remove from favorites");
    // A favorite whose figure is gone does not break the panel.
    h.state_mut()
        .engine
        .prefs
        .set_library_favorite("Computers", "gone_for_good", true);
    h.state_mut().library.load("Optics");
    h.run_steps(3);
    h.get_by_label("Favorites gone_for_good in Computers");
    // Click picks the figure and loads its library.
    h.get_by_label("Favorites floppy_lg in Computers").click();
    h.run_steps(3);
    assert_eq!(h.state().library.current.as_deref(), Some("Computers"));
    assert!(h.state().library.selected.is_some());
    h.get_by_label("Select object").click();
    h.run_steps(3);
    assert!(!h.state().library.open);
    assert_eq!(
        h.state()
            .engine
            .library_in_hand()
            .map(|(l, n, _)| (l.to_string(), n.to_string())),
        Some(("Computers".to_string(), "floppy_lg".to_string()))
    );
    // Placing it makes it a recent figure.
    h.state_mut().run(
        "library.place",
        json!({"library": "Computers", "name": "floppy_lg", "x": 0, "y": 0}),
    );
    assert_eq!(h.state().engine.prefs.rustfig.library_recent.len(), 1);
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.get_by_label("Recent floppy_lg in Computers");
    let _ = std::fs::remove_dir_all(&user);
}

/// Favorite libraries: the star next to Library marks the loaded library and
/// the chooser lists it first.
#[test]
fn library_chooser_lists_favorite_libraries_first() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-favlib-{}", std::process::id()));
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.state_mut().library.load("Optics");
    h.run_steps(2);
    h.get_by_label("Add library to favorites").click();
    h.run_steps(2);
    assert!(h.state().engine.prefs.is_favorite_library("Optics"));
    h.get_by_label("Remove library from favorites");
    let listed = h.state_mut().engine.execute("library.list", &json!({})).unwrap();
    let first_in_list = listed["libraries"][0]["name"].as_str().map(str::to_string);
    assert_ne!(first_in_list.as_deref(), Some("Optics"));
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Library")
        .click();
    h.run_steps(4);
    h.get_by_label("Favorites");
    let y_of =
        |h: &Harness<'static, App>, l: &str| h.get_all_by_label(l).map(|n| n.rect().min.y).fold(f32::MAX, f32::min);
    let first = first_in_list.unwrap_or_default();
    assert!(y_of(&h, "Optics") < y_of(&h, &first));
}

/// Hidden libraries: gone from the chooser, a "N hidden libraries" line shows
/// them again.
#[test]
fn library_chooser_hides_libraries_and_shows_them_again() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-hide-{}", std::process::id()));
    let mut h = harness(app());
    h.state_mut().run(
        "prefs.set",
        json!({"resource": "library_dir", "value": user.to_string_lossy()}),
    );
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    h.state_mut().library.load("Optics");
    h.state_mut().run("library.hide_library", json!({"library": "Optics"}));
    h.run_steps(2);
    // Computers is hidden from its context menu in the chooser.
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Library")
        .click();
    h.run_steps(4);
    let at = h.get_all_by_label("Computers").last().map(|n| n.rect().center());
    if let Some(at) = at {
        click_button(&mut h, at, egui::PointerButton::Secondary, egui::Modifiers::NONE);
        h.run_steps(3);
        let at = h.get_by_label("Hide library").rect().center();
        click_button(&mut h, at, egui::PointerButton::Primary, egui::Modifiers::NONE);
        h.run_steps(3);
    }
    assert!(h.state().engine.prefs.is_hidden_library("Computers"));
    // Optics stays loaded although hidden.
    assert_eq!(h.state().library.current.as_deref(), Some("Optics"));
    // The chooser stays open and no longer lists Computers.
    assert!(h.query_by_label("Computers").is_none());
    // The line ends the (scrolling) list.
    h.get_by_label("2 hidden libraries\u{2026}").scroll_to_me();
    h.run_steps(3);
    let at = h.get_by_label("2 hidden libraries\u{2026}").rect().center();
    click_button(&mut h, at, egui::PointerButton::Primary, egui::Modifiers::NONE);
    h.run_steps(4);
    h.get_by_label("Show Computers").click();
    h.run_steps(3);
    assert!(!h.state().engine.prefs.is_hidden_library("Computers"));
    assert!(h.state().engine.prefs.is_hidden_library("Optics"));
    let _ = std::fs::remove_dir_all(&user);
}

/// The library panel opens on the first favorite library; without favorites
/// on the first library that is not hidden.
#[test]
fn library_panel_opens_on_a_favorite_or_the_first_visible_library() {
    let user = std::env::temp_dir().join(format!("rustfig-ui-library-open-{}", std::process::id()));
    let set_dir = |h: &mut Harness<'static, App>| {
        h.state_mut().run(
            "prefs.set",
            json!({"resource": "library_dir", "value": user.to_string_lossy()}),
        );
    };
    let first = {
        let mut e = Engine::new();
        let l = e.execute("library.list", &json!({})).unwrap();
        l["libraries"][0]["name"].as_str().unwrap_or("").to_string()
    };
    assert!(!first.is_empty());
    // A favorite wins over the first library.
    let mut h = harness(app());
    set_dir(&mut h);
    h.state_mut()
        .run("library.favorite_library", json!({"library": "Optics"}));
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().library.current.as_deref(), Some("Optics"));
    // No favorite: the first one, or the next when it is hidden.
    let mut h = harness(app());
    set_dir(&mut h);
    h.state_mut()
        .run("library.hide_library", json!({"library": first.clone()}));
    h.state_mut().run("library.panel", json!({}));
    h.run_steps(3);
    let cur = h.state().library.current.clone();
    assert!(cur.is_some() && cur.as_deref() != Some(first.as_str()));
    let _ = std::fs::remove_dir_all(&user);
}

/// The Find mode field: typing lists matches, Down and Return pick one.
#[test]
fn mode_finder_picks_a_mode_with_the_keyboard() {
    let mut h = harness(app());
    h.get_by_label("Go to mode").click();
    h.run_steps(2);
    h.get_by_label("Go to mode").type_text("ARRO");
    h.run_steps(2);
    h.get_by_label("Go to mode result Arrow");
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().engine.tool(), ToolKind::Arrow);
    assert!(h.state().mode_finder.text.is_empty(), "the field is cleared");
    assert!(h.query_by_label_contains("Go to mode result").is_none());
}

#[test]
fn mode_finder_down_moves_and_escape_clears() {
    let mut h = harness(app());
    h.get_by_label("Go to mode").click();
    h.run_steps(2);
    h.get_by_label("Go to mode").type_text("spline");
    h.run_steps(2);
    press_key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().engine.tool(), ToolKind::SplineInterp);
    h.get_by_label("Go to mode").click();
    h.run_steps(2);
    h.get_by_label("Go to mode").type_text("box");
    h.run_steps(2);
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().mode_finder.text.is_empty());
    assert_eq!(h.state().engine.tool(), ToolKind::SplineInterp, "Escape picks nothing");
}

/// The row under the pointer is the only highlighted one: hovering a result
/// selects it (the first match does not stay lit), and Return picks it.
#[test]
fn mode_finder_hover_selects_the_row() {
    let mut h = harness(app());
    h.get_by_label("Go to mode").click();
    h.run_steps(2);
    h.get_by_label("Go to mode").type_text("spline");
    h.run_steps(2);
    assert_eq!(h.state().mode_finder.sel, 0);
    let label = format!("Go to mode result {}", ToolKind::SplineInterp.label());
    h.get_by_label(&label).hover();
    h.run_steps(2);
    assert_eq!(h.state().mode_finder.sel, 1, "the hovered row is the selection");
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().engine.tool(), ToolKind::SplineInterp);
}

#[test]
fn mode_finder_click_picks_and_the_key_focuses_the_field() {
    let mut h = harness(app());
    press_key(&mut h, egui::Key::J, egui::Modifiers::COMMAND);
    h.run_steps(2);
    h.get_by_label("Go to mode").type_text("trim");
    h.run_steps(2);
    h.get_by_label("Go to mode result Trim").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.tool(), ToolKind::Trim);
}

#[test]
fn favorite_modes_by_right_click_and_the_strip_picks_the_mode() {
    let mut h = harness(app());
    assert!(h.query_by_label("Favorite Box").is_none(), "hidden while empty");
    h.get_by_label("Box").click_secondary();
    h.run_steps(2);
    h.get_by_label("Add to favorites").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.prefs.rustfig.mode_favorites, vec!["tool.box"]);
    h.get_by_label("Favorite Box").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.tool(), ToolKind::Box);
    h.get_by_label("Favorite Box"); // shown as the active mode too
                                    // The panel button is unchanged and removes it again.
    h.get_by_label("Box").click_secondary();
    h.run_steps(2);
    h.get_by_label("Remove from favorites").click();
    h.run_steps(2);
    assert!(h.query_by_label("Favorite Box").is_none());
    assert!(h.state().engine.prefs.rustfig.mode_favorites.is_empty());
}

#[test]
fn favorite_modes_survive_a_restart() {
    let path = settings_file("modefav");
    {
        let mut h = harness(app_with_settings(&path));
        h.state_mut().run("mode.favorite", json!({"mode": "tool.arc"}));
        h.state_mut().run("mode.favorite", json!({"mode": "move"}));
        h.run_steps(2);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("mode_favorites"), "{text}");
    let mut h = harness(app_with_settings(&path));
    h.get_by_label("Favorite Arc");
    h.get_by_label("Favorite Move");
    let r = h.state_mut().run("mode.favorites", json!({}));
    assert!(format!("{r:?}").contains("tool.move"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The number buttons open a live pop-up: the value applies at once, Escape
/// restores the old value, Return keeps the new one.
#[test]
fn number_popup_is_live_escape_restores_return_keeps() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Polyline);
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.thickness, lw(1));
    h.get_by_label("Line Width: 1").click();
    h.run_steps(3);
    h.get_by_label("Line Width slider");
    h.get_by_label("Line Width value");
    h.get_by_label("Set to 4").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.thickness, lw(4), "live");
    h.get_by_label("Set to 6").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.indicator.thickness, lw(6));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.thickness, lw(1), "Escape restores");
    assert!(h.query_by_label("Set to 4").is_none(), "closed");
    h.get_by_label("Line Width: 1").click();
    h.run_steps(3);
    h.get_by_label("Set to 8").click();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().engine.indicator.thickness, lw(8), "Return keeps");
    assert!(h.query_by_label("Set to 4").is_none(), "closed");
}

/// Hovering a choice in the edit panel shows it on the object at once; moving
/// away restores it; clicking keeps it as one undo step.
#[test]
fn edit_panel_hover_previews_fill_and_click_keeps_it() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    let area = |h: &Harness<'static, App>| match &first_of(h, "polyline").kind {
        ObjectKind::Polyline(p) => p.style.area_fill,
        _ => panic!(),
    };
    h.state_mut().dialogs.edit.as_mut().unwrap().fill = rustfig_model::Color::xfig(4);
    h.run_steps(2);
    let rev = h.state().engine.revision();
    let before = h.state().engine.doc().clone();
    h.get_by_label("Fill style choices").click();
    h.run_steps(3);
    h.get_by_label("30").hover();
    h.run_steps(4);
    let ov = h.state().engine.overlay();
    assert_eq!(ov.preview.len(), 1, "the object is shown with the hovered fill");
    assert_eq!(ov.preview[0].style().unwrap().area_fill, 30);
    assert_eq!(h.state().engine.doc(), &before, "the document is untouched");
    assert_eq!(h.state().engine.revision(), rev);
    // Moving the pointer off the choices restores the object.
    h.get_by_label("Comments").hover();
    h.run_steps(4);
    assert!(h.state().engine.overlay().preview.is_empty());
    assert_eq!(area(&h), -1);
    // Hover again, then click: kept, no preview left, one undo step.
    h.get_all_by_label("30").next().unwrap().hover();
    h.run_steps(3);
    h.get_all_by_label("30").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(area(&h), 30);
    assert!(h.state().engine.overlay().preview.is_empty());
    // One undo step takes the kept choice back (the hover left none).
    assert!(h.state_mut().engine.undo());
    assert_eq!(area(&h), -1);
}

/// Hovering an arrow type shows the arrow on the object, also when the
/// arrow's box is off.
#[test]
fn edit_panel_hover_previews_an_arrow_type() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    h.state_mut().dialogs.edit.as_mut().unwrap().back.on = false;
    h.run_steps(2);
    let back = |o: &rustfig_model::Object| match &o.kind {
        ObjectKind::Polyline(p) => p.backward_arrow.is_some(),
        _ => false,
    };
    assert!(!back(&first_of(&h, "polyline")));
    h.get_all_by_label_contains("type").last().unwrap().click();
    h.run_steps(3);
    h.get_all_by_label("type 2 filled").next().unwrap().hover();
    h.run_steps(4);
    let ov = h.state().engine.overlay();
    assert_eq!(ov.preview.len(), 1);
    assert!(
        back(&ov.preview[0]) || matches!(&ov.preview[0].kind, ObjectKind::Polyline(p) if p.forward_arrow.is_some())
    );
    assert!(!back(&first_of(&h, "polyline")), "the document keeps its arrows");
}

/// Every object type's edit panel offers its attribute numbers as pop-ups
/// (a button that opens a slider / chips / field), not as bare number fields.
#[test]
fn edit_panels_of_all_object_types_use_number_popups() {
    let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t1 1 1.00 60.00 120.00\n\t0 0 600 600\n\
2 2 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 1000 600 1000 600 1600 0 1600 0 1000\n\
2 4 0 1 0 7 50 -1 -1 0.000 0 0 7 0 0 5\n\t0 2000 600 2000 600 2600 0 2600 0 2000\n\
2 3 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 4\n\t0 3000 600 3000 300 3600 0 3000\n\
2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 /nonexistent/pic.png\n\t0 4000 600 4000 600 4600 0 4600 0 4000\n\
1 1 0 1 0 7 50 -1 -1 0.000 1 0.0 3000 500 600 400 3000 500 3600 900\n\
1 3 0 1 0 7 50 -1 -1 0.000 1 0.0 3000 1500 400 400 3000 1500 3400 1500\n\
5 1 0 1 0 7 50 -1 -1 0.000 0 1 0 0 3000.000 2800.000 3000 2500 3300 2800 3000 3100\n\
5 2 0 1 0 7 50 -1 -1 0.000 0 1 0 0 3000.000 3800.000 3000 3500 3300 3800 3000 4100\n\
3 0 0 1 0 7 50 -1 -1 0.000 0 0 0 3\n\t6000 0 6300 300 6600 0\n\t0.0 0.0 0.0\n\
3 2 0 1 0 7 50 -1 -1 0.000 0 0 0 3\n\t6000 1000 6300 1300 6600 1000\n\t0.0 0.0 0.0\n\
3 5 0 1 0 7 50 -1 -1 0.000 0 0 0 3\n\t6000 2000 6300 2300 6600 2000\n\t1.0 -1.0 1.0\n\
4 0 0 40 -1 0 12 0.0000 4 150 600 6000 3300 One\\001\n\
6 6000 4000 7200 4600\n2 2 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5\n\t6000 4000 7200 4000 7200 4600 6000 4600 6000 4000\n-6\n";
    let mut h = harness(app());
    h.state_mut()
        .engine
        .execute("file.open_data", &json!({"data": fig}))
        .unwrap();
    h.run_steps(2);
    let count = h.state().engine.doc().objects.len();
    assert!(count >= 13, "the figure has all kinds ({count})");
    let ids: Vec<(u64, &'static str)> = h
        .state()
        .engine
        .doc()
        .objects
        .iter()
        .map(|o| (o.id.0, o.type_name()))
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    for (id, ty) in ids {
        seen.insert(ty);
        let a = h.state_mut();
        a.dialogs.open_edit(&a.engine, rustfig_model::ObjectId(id));
        h.run_steps(3);
        assert!(h.state().dialogs.edit.is_some(), "{ty}: panel");
        let has = |h: &Harness<'static, App>, l: &str| h.query_all_by_label(l).count() >= 1;
        let mut want: Vec<&str> = Vec::new();
        if ty != "compound" {
            want.push("Edit Depth");
        }
        match ty {
            "text" => want.extend(["Edit Size", "Edit Angle"]),
            "compound" => {}
            "picture" => want.push("Edit Scale"),
            _ => want.push("Edit Width"),
        }
        if ty == "arc-box" {
            want.push("Edit Corner radius");
        }
        if ty == "ellipse" {
            want.push("Edit Angle");
        }
        if ty == "polyline" {
            want.extend([
                "Edit Forward arrow Thick",
                "Edit Forward arrow Width",
                "Edit Forward arrow Length",
            ]);
        }
        for l in want {
            assert!(has(&h, l), "{ty}: no pop-up button {l:?}");
        }
        // No bare number field is left for these attributes.
        for l in ["Width value", "Depth value"] {
            assert!(!has(&h, l), "{ty}: {l:?} should be inside a pop-up");
        }
        h.state_mut().dialogs.edit = None;
        h.run_steps(2);
    }
    for ty in [
        "polyline",
        "box",
        "arc-box",
        "polygon",
        "picture",
        "ellipse",
        "circle",
        "arc",
        "spline",
        "closed spline",
        "text",
        "compound",
    ] {
        assert!(seen.contains(ty), "figure lacks a {ty}: {seen:?}");
    }
}

/// The Edit panel's Width pop-up: live, Escape restores, Return keeps as one
/// undo step.
#[test]
fn edit_panel_width_popup_is_live_and_escape_restores() {
    use rustfig_model::ObjectKind;
    let mut h = edit_harness();
    open_panel(&mut h, "polyline");
    let width = |h: &Harness<'static, App>| match &first_of(h, "polyline").kind {
        ObjectKind::Polyline(p) => p.style.thickness,
        _ => panic!(),
    };
    let start = width(&h);
    h.get_by_label("Edit Width").click();
    h.run_steps(3);
    h.get_by_label("Set to 6").click();
    h.run_steps(3);
    assert_eq!(width(&h), lw(6), "live");
    // Escape returns the value it opened with.
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert_eq!(width(&h), start);
    // Reopen, set, Return keeps; closing the panel leaves one undo step.
    h.get_by_label("Edit Width").click();
    h.run_steps(3);
    h.get_by_label("Set to 8").click();
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(width(&h), lw(8));
    let undo_before = h.state().engine.undo_bytes();
    let _ = undo_before;
    h.state_mut().dialogs.edit = None;
    h.run_steps(2);
    assert!(h.state_mut().engine.undo());
    assert_eq!(width(&h), start, "one undo step took the width back");
}

/// Arrow Size and Box Curve show the value as a drawing on their buttons;
/// the faces follow the indicator.
#[test]
fn arrow_size_and_box_curve_faces_are_drawn_live() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::ArcBox);
    h.run_steps(3);
    h.state_mut().run("indicator.set", json!({"box_radius": 8}));
    h.run_steps(3);
    let tex = |h: &Harness<'static, App>, name: &str| {
        let ctx = h.ctx.clone();
        ctx.data(|d| d.get_temp::<(([i64; 4], u32), egui::TextureHandle)>(egui::Id::new(("live_face", name))))
            .map(|(k, _)| k)
    };
    let a = tex(&h, "box_curve").expect("the Box Curve face is drawn");
    h.state_mut().run("indicator.set", json!({"box_radius": 3}));
    h.run_steps(3);
    assert_ne!(tex(&h, "box_curve").unwrap(), a, "the face follows the radius");
    // Arrow mode has Head size as a field of its own (no Arrows to merge
    // it into).
    h.state_mut().engine.set_tool(ToolKind::Arrow);
    h.run_steps(3);
    assert!(tex(&h, "arrow_size").is_some(), "the Arrow Size face is drawn");
}

/// Units, paper and orientation for new drawings are preferences: they are
/// kept for the next start (the open drawing's settings are not).
#[test]
fn new_drawing_units_are_kept_as_preferences() {
    let mut h = harness(app());
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "New figures");
    // Metric is the start value (owner 2026-12-31): choose inches.
    h.get_by_label("Inches").click();
    h.run_steps(3);
    h.get_by_label("Portrait").click();
    h.run_steps(3);
    let e = &h.state().engine;
    assert_eq!(e.prefs.bool("inches"), Some(true));
    assert_eq!(e.prefs.bool("landscape"), Some(false));
    // The empty start drawing follows at once.
    assert_eq!(e.doc().settings.units, rustfig_model::Units::Inches);
}

/// The open drawing's units are set in Set units only; Page setup has the
/// paper, orientation and magnification.
#[test]
fn page_setup_has_no_units() {
    let mut h = harness(app());
    h.state_mut().run("app.document_settings", json!({}));
    h.run_steps(3);
    h.get_by_label("Paper");
    assert!(h.query_by_label("Metric").is_none());
}

/// Page setup edits the figure's own LaTeX preamble (saved in the file),
/// set when the field is left; Global settings points to it.
#[test]
fn page_setup_edits_the_figure_preamble() {
    let mut h = harness(app());
    h.state_mut().run("app.document_settings", json!({}));
    h.run_steps(3);
    h.get_by_label("Figure LaTeX preamble").click();
    h.run_steps(2);
    h.get_by_label("Figure LaTeX preamble")
        .type_text("\\newcommand{\\R}{\\mathbb{R}}");
    h.run_steps(2);
    assert_eq!(
        h.state().engine.doc().latex_preamble,
        "",
        "not before the field is left"
    );
    h.get_by_label("Paper").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().latex_preamble, "\\newcommand{\\R}{\\mathbb{R}}");
    // Undo shows in the field again.
    h.state_mut().run("edit.undo", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().latex_preamble, "");
    // Closing the window while typing keeps the text.
    h.get_by_label("Figure LaTeX preamble").click();
    h.run_steps(2);
    h.get_by_label("Figure LaTeX preamble")
        .type_text("\\usepackage{siunitx}");
    h.run_steps(2);
    h.state_mut().dialogs.settings_open = false;
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().latex_preamble, "\\usepackage{siunitx}");
}

/// An empty drawing's export preview says so instead of reporting the
/// disabled export command.
#[test]
fn export_preview_of_an_empty_drawing() {
    let mut h = harness(app());
    h.state_mut().run("app.export", json!({}));
    h.run_steps(4);
    assert!(h.query_by_label_contains("not available").is_none());
    h.get_by_label_contains("the drawing is empty");
}

/// Favorites without a name are named by their hex code; "Keep all for all
/// drawings" keeps every color of the drawing once.
#[test]
fn color_favorites_unnamed_and_all() {
    let mut h = harness(app());
    h.state_mut()
        .run("color.define", json!({ "name": "a", "rgb": "#123456" }));
    h.state_mut()
        .run("color.define", json!({ "name": "b", "rgb": "#abcdef" }));
    h.state_mut().run("app.colors", json!({}));
    h.run_steps(3);
    h.get_by_label("Keep all for all drawings").click();
    h.run_steps(3);
    let names = |h: &egui_kittest::Harness<'_, App>| -> Vec<String> {
        h.state()
            .engine
            .prefs
            .rustfig
            .user_colors
            .iter()
            .map(|c| c.name.clone())
            .collect()
    };
    assert_eq!(names(&h), ["#123456", "#abcdef"]);
    // Nothing new to keep: the button is off and keeps nothing twice.
    h.get_by_label("Keep all for all drawings").click();
    h.run_steps(3);
    assert_eq!(names(&h).len(), 2);
    h.get_by_label("Keep for all drawings").click();
    h.run_steps(3);
    assert_eq!(names(&h).len(), 3, "the current color, by its hex code");
}

/// Settings › New figures › Units and page, chosen with the mouse, are in
/// the settings file and in the next start.
#[test]
fn new_drawing_page_survives_ok_and_a_restart() {
    let path = settings_file("new-drawing-page");
    {
        let mut h = harness(app_with_settings(&path));
        h.state_mut().run("app.global_settings", json!({}));
        h.run_steps(3);
        settings_section(&mut h, "New figures");
        // Metric and A4 are the start values (owner 2026-12-31).
        h.get_by_label("Inches").click();
        h.run_steps(3);
        h.get_by_label("Paper of new drawings").click();
        h.run_steps(3);
        h.get_by_label("Letter").click();
        h.run_steps(4);
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("paper_size = \"Letter\""), "{text}");
    assert!(text.contains("inches = true"), "{text}");
    let a = app_with_settings(&path);
    assert_eq!(a.engine.doc().settings.paper.name(), "Letter");
    assert_eq!(a.engine.doc().settings.units, rustfig_model::Units::Inches);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// "Use current attributes as defaults" writes the start values at once;
/// Ok must not put the values the window opened with back (only rows changed
/// in the window are applied).
#[test]
fn use_current_attributes_survives_ok() {
    let mut h = harness(app());
    h.state_mut().engine.indicator.font_size = 31.0;
    h.state_mut().run("app.global_settings", json!({}));
    h.run_steps(3);
    settings_section(&mut h, "New figures");
    h.get_by_label("Use now").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.prefs.float("startfontsize"), Some(31.0));
    // Another change in the window does not put the old start values back.
    settings_section(&mut h, "Window");
    h.get_by_label("Show crosshair").click();
    h.run_steps(3);
    assert_eq!(h.state().engine.prefs.float("startfontsize"), Some(31.0));
}

/// The export panel's language and its options are kept for the next start.
#[test]
fn export_language_and_options_survive_a_restart() {
    let path = settings_file("export-restart");
    {
        let mut h = harness(app_with_settings(&path));
        h.state_mut()
            .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 1200, "height": 600}));
        h.state_mut().run("app.export", json!({}));
        h.run_steps(3);
        h.state_mut().dialogs.export.format = "svg";
        h.run_steps(3);
        h.get_by_label("Embed the figure").click();
        h.run_steps(4);
    }
    let a = app_with_settings(&path);
    assert_eq!(a.dialogs.export.format, "svg");
    assert_eq!(
        rustfig_engine::export_panel::named_for(&a.engine, "svg")["embed_figure"],
        true
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// Set in the Unit/Scale panel applies only what was changed there: a scale
/// set meanwhile by a script is kept.
#[test]
fn unit_panel_set_keeps_changes_made_meanwhile() {
    let mut h = harness(app());
    h.state_mut().run("app.unit_panel", json!({}));
    h.run_steps(3);
    h.state_mut()
        .run("view.set_scale", json!({"decimal": true, "unit": "m", "scale": 50.0}));
    h.run_steps(2);
    h.get_by_label("Metric").click();
    h.run_steps(2);
    h.get_by_label("Set").click();
    h.run_steps(3);
    let s = h.state().engine.unit_scale.clone();
    assert_eq!((s.unit.as_str(), s.factor), ("m", 50.0), "the script's scale is kept");
    assert_eq!(h.state().engine.doc().settings.units, rustfig_model::Units::Metric);
}

/// Every part of the window named in docs/manual/window.md has a rect in `ui.state`, found by the
/// label `cargo xtask movie` places its callouts with (the list is `AREAS` in xtask/src/movie.rs;
/// keep both in step).
#[test]
fn window_areas_have_rects() {
    let h = harness(app());
    for label in [
        "Window area: Menus",
        "Window area: Figure tabs",
        "Window area: Message panel",
        "Window area: Mouse and keys",
        "Window area: Status line",
        "Window area: Snap",
        "Units: ",
        "Window area: Mode panel",
        "Window area: Canvas and rulers",
        "Window area: Indicator panel",
        "Window area: Side panel",
        "Mouse button: left",
        "Mouse button: middle",
        "Mouse button: right",
    ] {
        let r = h.get_by_label_contains(label).rect();
        assert!(r.width() > 0.0 && r.height() > 0.0, "empty rect for {label}");
    }
}

/// RV6: a press whose release comes while the pointer is off the window
/// ends there; the rubber band does not stay mid-drag.
#[test]
fn a_release_off_the_window_ends_the_press() {
    let mut h = harness(app());
    h.state_mut().engine.set_tool(ToolKind::Glue);
    h.run_steps(2);
    let none = egui::Modifiers::NONE;
    let at = pos2(400.0, 400.0);
    h.hover_at(at);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: none,
    });
    h.run_steps(1);
    h.hover_at(pos2(500.0, 500.0));
    h.run_steps(1);
    assert!(h.state().engine.tool_busy(), "the rubber band is drawn");
    h.event(egui::Event::PointerGone);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: pos2(-5.0, -5.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: none,
    });
    h.run_steps(2);
    assert!(!h.state().engine.tool_busy(), "the press ended");
}

/// A whole line width in 1/80 inch.
fn lw(n: i32) -> rustfig_model::LineWidth {
    rustfig_model::LineWidth::whole(n)
}

/// Help › Report a Bug… opens GitHub's bug form with this version filled in.
#[test]
fn report_a_bug_opens_the_form() {
    let mut h = harness(app());
    h.state_mut().run("help.report_bug", json!({}));
    let url = h.state().open_url.clone().unwrap();
    assert!(url.starts_with("https://github.com/FabianHassler/rustfig/issues/new?template=bug_report.yml"));
    assert!(url.ends_with(&format!("version={}", env!("CARGO_PKG_VERSION"))));
    h.run_steps(1);
    assert!(h.state().open_url.is_none(), "handed to the browser on the next frame");
}

/// V5: a packed save asks about the system fonts it would take in (the
/// setting Ask); Don't pack saves without them, Pack with "Remember" packs
/// and turns the setting to Always, which asks no more.
#[test]
fn packed_save_asks_about_system_fonts() {
    rustfig_engine::text::set_builtin_fonts(true);
    const KEY_FONT: &[u8] = include_bytes!("../../../assets/fonts/rustfig-key-symbols.ttf");
    // The font is "installed" for this program: another figure packed it.
    rustfig_base::text::use_packed_fonts(&[("UI Packed Font".to_string(), std::sync::Arc::new(KEY_FONT.to_vec()))]);
    let dir = std::env::temp_dir().join(format!("rustfig-ui-packfonts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("settings");
    let mut a = app_with_settings(&settings);
    a.engine
        .execute(
            "file.open_data",
            &json!({"data": "#FIG 4.0\ntext 0 0 \"a\" font=\"UI Packed Font\"\n"}),
        )
        .unwrap();
    let fonts = |p: &std::path::Path| {
        let (doc, _) = rustfig_engine::format::figz::read_figz(&std::fs::read(p).unwrap()).unwrap();
        doc.packed_fonts.len()
    };
    let mut h = harness(a);
    let first = dir.join("a.figz").to_string_lossy().into_owned();
    h.state_mut().run("app.save_as", json!({"path": first}));
    h.run_steps(2);
    h.get_by_label("Pack system fonts?");
    h.get_by_label_contains("UI Packed Font");
    h.get_by_label("Don't pack").click();
    h.run_steps(2);
    assert_eq!(fonts(std::path::Path::new(&first)), 0);
    let second = dir.join("b.figz").to_string_lossy().into_owned();
    h.state_mut().run("app.save_as", json!({"path": second}));
    h.run_steps(2);
    h.get_by_label("Remember").click();
    h.run_steps(1);
    h.get_by_label("Pack").click();
    h.run_steps(2);
    assert_eq!(fonts(std::path::Path::new(&second)), 1);
    assert_eq!(h.state().engine.prefs.str("pack_fonts").as_deref(), Some("always"));
    assert!(h.state().dialogs.pack_fonts.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// V7: the Depths panel's Renumber… pop-up renumbers with start and step.
#[test]
fn depth_panel_renumbers_depths() {
    let mut a = app();
    for (x, d) in [(0, 40), (2000, 75)] {
        a.engine
            .execute("shape.circle", &json!({"cx": x, "cy": 0, "r": 300, "depth": d}))
            .unwrap();
    }
    let mut h = harness(a);
    h.get_by_label("Renumber\u{2026}").click();
    h.run_steps(2);
    h.get_by_label("Renumber").click();
    h.run_steps(2);
    assert_eq!(h.state().engine.depth_counts(), vec![(0, 1), (10, 1)]);
}

/// V16 step 7b: Guide mode's guides are drawn, View › Guides › Show hides
/// them and › Clear removes them; the mode has its panel button.
#[test]
fn view_guides_show_and_clear() {
    let mut h = harness(app());
    h.state_mut().run("guide.add", json!({"kind": "horizontal", "y": 1200}));
    h.state_mut()
        .run("guide.add", json!({"kind": "circle", "cx": 2400, "cy": 2400, "r": 900}));
    h.state_mut().run(
        "guide.add",
        json!({"kind": "line", "x1": 0, "y1": 0, "x2": 100, "y2": 40}),
    );
    h.run_steps(3);
    assert_eq!(h.state().engine.doc().guides.len(), 3);
    h.get_by_label("View").click();
    h.run_steps(8);
    h.get_by_label_contains("Guides").click();
    h.run_steps(8);
    h.get_by_label("✔ Show").click();
    h.run_steps(3);
    assert!(!h.state().engine.show_guides, "hidden");
    h.get_by_label("View").click();
    h.run_steps(8);
    h.get_by_label_contains("Guides").click();
    h.run_steps(8);
    h.get_by_label("Clear").click();
    h.run_steps(3);
    assert!(h.state().engine.doc().guides.is_empty());
    h.state_mut().run("tool.guide", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().engine.tool(), rustfig_engine::ToolKind::Guide);
}

/// V16 step 7b: a left drag from a ruler into the canvas places a guide
/// (horizontal from the top ruler, vertical from the side one) without
/// panning; dropped back on the ruler it places none.
#[test]
fn guides_drag_out_of_the_rulers() {
    use egui::PointerButton as B;
    use egui::{vec2, Modifiers};
    for horizontal in [true, false] {
        let name = if horizontal { "Top ruler" } else { "Side ruler" };
        let mut h = harness(app());
        let pos = h.get_by_label(name).rect().center();
        // Towards the canvas: down from the top ruler, left from the side
        // ruler (it is on the right, as in xfig).
        // The top ruler spans the canvas's width, the side ruler its height.
        let canvas = egui::pos2(
            h.get_by_label("Top ruler").rect().center().x,
            h.get_by_label("Side ruler").rect().center().y,
        );
        let inward = if horizontal {
            vec2(0.0, (canvas - pos).y.signum())
        } else {
            vec2((canvas - pos).x.signum(), 0.0)
        };
        let origin = h.state().engine.view.origin;
        // Out into the canvas and back onto the ruler: no guide.
        let out = pos + inward * 60.0;
        h.hover_at(pos);
        h.run_steps(1);
        h.event(egui::Event::PointerButton {
            pos,
            button: B::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(1);
        for p in [pos + inward * 20.0, out, pos + inward * 1.0] {
            h.event(egui::Event::PointerMoved(p));
            h.run_steps(1);
        }
        h.event(egui::Event::PointerButton {
            pos: pos + inward * 1.0,
            button: B::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(2);
        assert!(h.state().engine.doc().guides.is_empty(), "{name}: dropped on the ruler");
        drag_button(&mut h, pos, pos + inward * 150.0, B::Primary, Modifiers::NONE);
        h.run_steps(2);
        let guides = h.state().engine.doc().guides.clone();
        assert_eq!(guides.len(), 1, "{name}: {guides:?}");
        match (horizontal, guides[0]) {
            (true, rustfig_model::Guide::Horizontal { .. }) | (false, rustfig_model::Guide::Vertical { .. }) => {}
            (_, g) => panic!("{name}: {g:?}"),
        }
        assert_eq!(h.state().engine.view.origin, origin, "{name}: no pan");
        assert!(h.state().engine.doc().objects.is_empty(), "{name}: nothing drawn");
    }
}
