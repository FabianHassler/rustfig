//! The 1.0 window's strips (V15, `docs/redesign.md` §5): the menu row with
//! the figure's tab, the mouse-and-keys strip above the canvas and the
//! status line at the bottom. xfig's top message strip and its separate
//! mouse box are gone; their jobs moved here.

use crate::theme::Tokens;
use crate::App;
use egui::{vec2, Color32, RichText, Sense, Stroke};
use rustfig_engine::ToolKind;
use serde_json::json;

/// Height of the mouse pictures in the strip.
const MOUSE_H: f32 = 20.0;

/// The menu row: the five menus, then the figure tabs (name, an orange
/// dot while unsaved; a click on the current one renames the file).
pub fn top_row(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    ui.horizontal(|ui| {
        let r = ui.scope(|ui| crate::menus::menu_buttons(app, ui)).response.rect;
        crate::inject::mark_area(ui.ctx(), "Window area: Menus", r);
        ui.add_space(12.0);
        let r = ui.scope(|ui| tab_strip(app, ui, tk)).response.rect;
        crate::inject::mark_area(ui.ctx(), "Window area: Figure tabs", r);
    });
}

/// What a click or drag in the tab strip asks for.
enum TabAction {
    Select(usize),
    Close(usize),
    Move(usize, usize),
    ToWindow(usize),
}

/// Below the row by this much, a dragged tab leaves for a window of its own.
const DRAG_OUT: f32 = 40.0;

/// The figure tabs: one per figure, the current one with the accent line;
/// × closes a tab, + opens a new figure; a tab dragged along the row moves,
/// dragged below it becomes a window of its own (saved figures only).
fn tab_strip(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    let infos = crate::tabs::infos(app);
    let many = infos.len() > 1;
    let mut rects = Vec::with_capacity(infos.len());
    let mut action = None;
    let mut dragged = None;
    ui.spacing_mut().item_spacing.x = 2.0;
    for (i, t) in infos.iter().enumerate() {
        // Ids by the tab's own number, so they stay put when tabs come and go.
        let (resp, close) = ui
            .push_id(("figure tab", t.uid), |ui| {
                let resp = if t.active {
                    crate::panels::figure_tab(app, ui, tk)
                } else {
                    Some(crate::panels::other_tab(ui, t, tk))
                };
                // × on every tab but a lone blank figure.
                let close = (many || t.modified || t.path.is_some() || !app.engine.is_blank()).then(|| {
                    let x = ui
                        .add(egui::Button::new(RichText::new("×").color(ui.visuals().weak_text_color())).frame(false))
                        .on_hover_text(format!(
                            "Close {} ({})",
                            t.name,
                            crate::menus::display_shortcut("Ctrl+W")
                        ));
                    x.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Close {}", t.name))
                    });
                    x.clicked()
                });
                (resp, close.unwrap_or(false))
            })
            .inner;
        if close {
            action = Some(TabAction::Close(i));
        }
        ui.add_space(6.0);
        let Some(resp) = resp else {
            rects.push(egui::Rect::NOTHING);
            continue;
        };
        rects.push(resp.rect);
        if !t.active && resp.clicked() {
            action = Some(TabAction::Select(i));
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if resp.drag_stopped() {
            dragged = ui.ctx().pointer_interact_pos().map(|p| (i, p, resp.rect));
        }
    }
    let plus = ui
        .add(egui::Button::new("+").frame(false))
        .on_hover_text(format!("New figure ({})", crate::menus::display_shortcut("Ctrl+N")));
    plus.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "New figure"));
    if plus.clicked() {
        app.run("app.new", json!({}));
    }
    if let Some((from, p, rect)) = dragged {
        if p.y > rect.bottom() + DRAG_OUT {
            action = Some(TabAction::ToWindow(from));
        } else if let Some(to) = rects.iter().position(|r| r.x_range().contains(p.x)) {
            action = Some(TabAction::Move(from, to));
        }
    }
    match action {
        Some(TabAction::Select(i)) => {
            app.run("app.figure", json!({ "index": i + 1 }));
        }
        Some(TabAction::Close(i)) => {
            if app.run("app.figure", json!({ "index": i + 1 })).is_some() {
                app.run("app.close_figure", json!({}));
            }
        }
        Some(TabAction::Move(from, to)) => crate::tabs::move_tab(app, from, to),
        Some(TabAction::ToWindow(i)) => {
            if app.run("app.figure", json!({ "index": i + 1 })).is_some() {
                app.run("app.figure_to_window", json!({}));
            }
        }
        None => {}
    }
}

/// The top of a mouse: a rounded outline split into three buttons, the
/// button `lit` (0 left, 1 middle, 2 right) filled.
fn mouse_picture(p: &egui::Painter, rect: egui::Rect, lit: usize, ink: Color32, fill: Color32) {
    let stroke = Stroke::new(1.0_f32, ink);
    let r = rect.shrink(0.5);
    let w = r.width() / 3.0;
    let rounding = |k: usize| match k {
        0 => egui::CornerRadius {
            nw: 5,
            ..Default::default()
        },
        2 => egui::CornerRadius {
            ne: 5,
            ..Default::default()
        },
        _ => egui::CornerRadius::ZERO,
    };
    // Mostly the three buttons, a short body under them (owner 2026-12-31).
    let buttons = r.height() * BUTTONS_PART;
    for k in 0..3 {
        let b = egui::Rect::from_min_size(egui::pos2(r.left() + k as f32 * w, r.top()), vec2(w, buttons));
        if k == lit {
            p.rect_filled(b, rounding(k), fill);
        }
        p.rect_stroke(b, rounding(k), stroke, egui::StrokeKind::Inside);
    }
    // The body below the buttons, open at the bottom.
    let y = r.top() + buttons;
    p.line_segment([egui::pos2(r.left(), y), egui::pos2(r.left(), r.bottom())], stroke);
    p.line_segment([egui::pos2(r.right(), y), egui::pos2(r.right(), r.bottom())], stroke);
}

/// The part of the mouse picture's height its buttons take.
const BUTTONS_PART: f32 = 0.78;

/// The mode column's widest.
const MODE_COL_MAX: f32 = 170.0;

/// The mode's picture at the strip's left end.
const MODE_ICON: f32 = 22.0;

/// Width of a mouse button's cell: room for the longest hints, and the
/// three close together so they read as one group.
const CELL_W: f32 = 190.0;

/// How long a cell whose hint just changed keeps its accent tint (seconds).
const CHANGED_FADE: f64 = 1.2;

/// The strip's memory: the hints shown last, and when each one changed
/// (a changed hint's cell lights up and fades, so the eye finds it).
#[derive(Default)]
pub struct StripState {
    shown: Option<(ToolKind, [String; 3])>,
    changed_at: [Option<f64>; 3],
}

/// Width of the mode column: room for the longest mode name with its icon
/// and key, so the cells after it never move.
fn mode_column_width(ui: &egui::Ui, font: &egui::FontId) -> f32 {
    let widest = ToolKind::ALL
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap(t.label().to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    // Icon, name, key chip, gaps.
    // Capped: a longer name is cut with "…" (its tooltip and the panel have it whole).
    (MODE_ICON + 4.0 + widest + 4.0 + 22.0 + 12.0).min(MODE_COL_MAX)
}

/// A mouse cell's height, which is the strip's in every mode (owner
/// 2026-12-31: the strip lower in no mode looked unsteady).
fn cell_height(ui: &egui::Ui) -> f32 {
    (MOUSE_H + 4.0).max(ui.spacing().interact_size.y - 2.0)
}

/// One mouse button's cell: a tinted rounded box with the mouse picture
/// (button `lit` filled) and the hint, cut with "…" when it doesn't fit;
/// an empty hint leaves the cell quiet. `glow` (0..1) tints it with the
/// accent after the hint changed. Returns the picture's rect.
#[allow(clippy::too_many_arguments)]
fn mouse_cell(
    ui: &mut egui::Ui,
    width: f32,
    lit: usize,
    hint: &str,
    font: egui::FontId,
    tk: &Tokens,
    glow: f32,
) -> egui::Rect {
    let h = cell_height(ui);
    let (cell, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let p = ui.painter();
    let ink = ui.visuals().text_color();
    let empty = hint.is_empty();
    let base = ui.visuals().widgets.inactive.weak_bg_fill;
    let fill = if glow > 0.0 {
        let a = (glow * 90.0) as u8;
        let t = egui::Color32::from_rgba_unmultiplied(tk.accent.r(), tk.accent.g(), tk.accent.b(), a);
        blend(base, t)
    } else {
        base
    };
    if empty && glow <= 0.0 {
        // A button with nothing to do now: an outline only, so it doesn't
        // read as a control (review 2026-12-31).
        p.rect_stroke(cell, 5.0, Stroke::new(1.0_f32, fill), egui::StrokeKind::Inside);
    } else {
        p.rect_filled(cell, 5.0, fill);
    }
    if glow > 0.0 {
        let a = (glow * 255.0) as u8;
        let edge = egui::Color32::from_rgba_unmultiplied(tk.accent.r(), tk.accent.g(), tk.accent.b(), a);
        p.rect_stroke(cell, 5.0, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    }
    let pic = egui::Rect::from_min_size(
        egui::pos2(cell.left() + 7.0, cell.center().y - MOUSE_H / 2.0),
        vec2(MOUSE_H * 1.2, MOUSE_H),
    );
    let (pic_ink, pic_fill) = if empty {
        (tk.muted, Color32::TRANSPARENT)
    } else {
        (ink, tk.accent)
    };
    mouse_picture(p, pic, lit, pic_ink, pic_fill);
    let text_left = pic.right() + 6.0;
    let (text, color) = if empty { ("", tk.muted) } else { (hint, ink) };
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: (cell.right() - 6.0 - text_left).max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(text_left, cell.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
    pic
}

/// `top` (with alpha) painted over the opaque `base`.
fn blend(base: Color32, top: Color32) -> Color32 {
    let a = f32::from(top.a()) / 255.0;
    let mix = |b: u8, t: u8| (f32::from(b) * (1.0 - a) + f32::from(t) * a).round() as u8;
    Color32::from_rgb(mix(base.r(), top.r()), mix(base.g(), top.g()), mix(base.b(), top.b()))
}

/// Text painted in the strip: no widget of its own (the strip as a whole
/// carries the accessible summary; a mode's name here would read as a
/// second mode button).
fn painted(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: Color32) -> egui::Rect {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
    rect
}

/// Text cut with "…" to `max` points.
fn elided(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: Color32, max: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max.max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

/// A key as a small framed chip, then what it does.
/// One allocation for chip and text, so it reads the same in a right-to-left run.
fn key_chip(ui: &mut egui::Ui, tk: &Tokens, key: &str, what: &str) {
    let text = ui.visuals().text_color();
    let small = egui::TextStyle::Small.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(key.to_string(), small.clone(), text);
    let chip = galley.size() + vec2(8.0, 2.0);
    let what_g = (!what.is_empty()).then(|| ui.painter().layout_no_wrap(what.to_string(), small, text));
    let what_w = what_g.as_ref().map_or(0.0, |g| 4.0 + g.size().x);
    let h = chip.y.max(what_g.as_ref().map_or(0.0, |g| g.size().y));
    let (rect, _) = ui.allocate_exact_size(vec2(chip.x + what_w + 6.0, h), Sense::hover());
    let chip_rect = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - chip.y / 2.0), chip);
    ui.painter()
        .rect_stroke(chip_rect, 3.0, Stroke::new(1.0_f32, tk.muted), egui::StrokeKind::Inside);
    ui.painter().galley(chip_rect.min + vec2(4.0, 1.0), galley, text);
    if let Some(g) = what_g {
        let pos = egui::pos2(chip_rect.right() + 4.0, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(pos, g, text);
    }
}

/// The mouse-and-keys strip right above the canvas: the mode and its key,
/// what Left, Middle and Right do now (changing with the step of an
/// action, or the hovered mode button's), the keys that work now.
pub fn mouse_strip(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    let os = crate::platform::Os::current(ui.ctx());
    let mac = os == crate::platform::Os::Mac;
    let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, crate::canvas::ctrl_modifier(os, &i.modifiers)));
    // Control + click made a button (Settings): no xfig Ctrl hints.
    let map = app.click_map.map();
    let ctrl = (ctrl && !map.middle.ctrl && !map.right.ctrl) || app.canvas.zoom_box_next;
    let mut h = app.engine.mouse_hints_for(shift, ctrl);
    let t = app.hover_mode.unwrap_or_else(|| app.engine.tool());
    if let Some((left, middle, right)) = app.hint_shown {
        h = rustfig_engine::MouseHints {
            left,
            middle,
            right,
            shift: "",
        };
    }
    let text = ui.visuals().text_color();
    // A hint that changed within the same mode lights its cell up (not the
    // hover preview of another mode, not a mode change).
    let now = ui.input(|i| i.time);
    let hints = [h.left.to_string(), h.middle.to_string(), h.right.to_string()];
    let previewing = app.hover_mode.is_some() || app.hint_shown.is_some();
    if !previewing {
        let st = &mut app.strip;
        match &st.shown {
            Some((tool, old)) if *tool == t => {
                for k in 0..3 {
                    if old[k] != hints[k] && !hints[k].is_empty() {
                        st.changed_at[k] = Some(now);
                    }
                }
            }
            _ => st.changed_at = [None; 3],
        }
        st.shown = Some((t, hints.clone()));
    }
    let glow: Vec<f32> = app
        .strip
        .changed_at
        .iter()
        .map(|c| c.map_or(0.0, |at| (1.0 - (now - at) / CHANGED_FADE).clamp(0.0, 1.0) as f32))
        .collect();
    if glow.iter().any(|g| *g > 0.0) {
        ui.ctx().request_repaint();
    }
    let backspace = app.engine.tool_busy() && app.engine.tool().is_drawing();
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let body = egui::TextStyle::Body.resolve(ui.style());
        let strong = egui::FontId {
            size: body.size,
            family: body.family.clone(),
        };
        // The mode column: fixed width, so the cells after it stay put.
        let col_w = mode_column_width(ui, &strong);
        let start = ui.cursor().left();
        if t == ToolKind::None {
            painted(ui, "No mode", strong.clone(), text);
        } else {
            if let Some(icon) = crate::panels::icon_of(t) {
                let (r, _) = ui.allocate_exact_size(vec2(MODE_ICON, MODE_ICON), Sense::hover());
                crate::panels::paint_mode_icon(ui, icon, r, text);
            }
            let own = crate::keymap::shortcut(t.id());
            let key = (!own.is_empty()).then(|| crate::menus::key_label_for(own, mac));
            let room = col_w - MODE_ICON - 4.0 - if key.is_some() { 30.0 } else { 0.0 };
            elided(ui, t.label(), strong.clone(), text, room);
            if let Some(key) = key {
                key_chip(ui, tk, &key, "");
            }
        }
        let used = ui.cursor().left() - start;
        if used < col_w {
            ui.add_space(col_w - used);
        }
        // Room kept for the keys, so a key coming or going never resizes the cells.
        let cell_w = ((ui.available_width() - 240.0) / 3.0 - 6.0).clamp(100.0, CELL_W);
        if t == ToolKind::None && hints.iter().all(String::is_empty) {
            // No mode: the hint where the buttons go, not three empty cells.
            // Their places stay known (`cargo xtask movie` lights them up).
            let x0 = ui.cursor().left();
            let y = ui.max_rect().center().y;
            let ch = cell_height(ui);
            for (k, name) in ["left", "middle", "right"].into_iter().enumerate() {
                let r = egui::Rect::from_min_size(
                    egui::pos2(x0 + k as f32 * (cell_w + 2.0), y - ch / 2.0),
                    vec2(cell_w, ch),
                );
                crate::inject::mark_area(ui.ctx(), &format!("Mouse button: {name}"), r);
            }
            ui.add_space(6.0);
            painted(ui, "Pick a mode on the left or press its key", body.clone(), tk.muted);
            // The strip keeps the cells' height, so it doesn't change with the mode.
            ui.allocate_exact_size(vec2(0.0, ch), Sense::hover());
        } else {
            // The three cells close together (2 points apart), each of a
            // fixed width, so they stay put while the hints change.
            ui.spacing_mut().item_spacing.x = 2.0;
            for (k, name) in ["left", "middle", "right"].into_iter().enumerate() {
                let hint = hints.get(k).map_or("", String::as_str);
                let g = glow.get(k).copied().unwrap_or(0.0);
                let r = mouse_cell(ui, cell_w, k, hint, body.clone(), tk, g);
                // Located by `cargo xtask movie`, which lights up the pressed button.
                crate::inject::mark_area(ui.ctx(), &format!("Mouse button: {name}"), r);
            }
            ui.spacing_mut().item_spacing.x = 4.0;
        }
        // The keys at the right end (right to left: the last key first).
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            key_chip(ui, tk, "F1", "help");
            if backspace {
                key_chip(ui, tk, "⌫", "last point");
            }
            key_chip(ui, tk, "Esc", "cancel");
            if !h.shift.is_empty() {
                key_chip(ui, tk, crate::menus::key_label_for("Shift", mac).as_str(), h.shift);
            }
        });
    });
    let summary = format!(
        "Left: {}; middle: {}; right: {}",
        if h.left.is_empty() { "—" } else { h.left },
        if h.middle.is_empty() { "—" } else { h.middle },
        if h.right.is_empty() { "—" } else { h.right }
    );
    let rect = resp.response.rect;
    crate::inject::mark_area(ui.ctx(), "Window area: Mouse and keys", rect);
    let note = os.mouse_note();
    resp.response
        .on_hover_text(format!("{summary}\n\n{note}"))
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, summary.clone()));
}

/// How long an information stays on the status line (seconds).
pub const MESSAGE_SECONDS: f64 = 8.0;

/// The status line: the last message (a click shows the history), the
/// snap label (a click opens the snap choices), the pointer's coordinates
/// and the zoom (Fit and 100 % clickable).
pub fn status_line(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    // An information goes after a while (warnings and errors stay); the
    // history keeps it (review 2026-12-31).
    let now = ui.input(|i| i.time);
    let stale = match &app.message {
        Some(m) if m.level == crate::messages::Level::Info => {
            let since = match &app.message_since {
                Some((t, at)) if *t == m.text => *at,
                _ => {
                    app.message_since = Some((m.text.clone(), now));
                    now
                }
            };
            let left = MESSAGE_SECONDS - (now - since);
            if left > 0.0 {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
            left <= 0.0
        }
        _ => false,
    };
    ui.horizontal(|ui| {
        let right_w = 560.0;
        let msg_w = (ui.available_width() - right_w).max(120.0);
        let (text, color) = match &app.message {
            Some(m) if !stale => (m.text.clone(), tk.message_color(m.level, ui.visuals().text_color())),
            _ => (String::new(), tk.muted),
        };
        let r = ui
            .allocate_ui(vec2(msg_w, ui.spacing().interact_size.y), |ui| {
                ui.set_width(msg_w);
                let resp = ui.add(
                    egui::Label::new(RichText::new(text).color(color))
                        .truncate()
                        .sense(Sense::click()),
                );
                if resp.on_hover_text("Click for the message history").clicked() {
                    app.dialogs.messages_open = !app.dialogs.messages_open;
                }
            })
            .response
            .rect;
        crate::inject::mark_area(ui.ctx(), "Window area: Message panel", r);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("100 %").on_hover_text("Actual size").clicked() {
                app.run("view.zoom_actual", json!({}));
            }
            if ui.small_button("Fit").on_hover_text("Zoom to fit the figure").clicked() {
                app.run("view.zoom_fit", json!({}));
            }
            crate::attributes::zoom_field(app, ui, tk);
            ui.separator();
            crate::attributes::aid_fields(app, ui, tk);
            ui.separator();
            if let Some(c) = app.canvas.cursor {
                let d = app.engine.doc();
                ui.monospace(format!("{:>8.3} {:>8.3}", d.to_units(c.x), d.to_units(c.y)));
                ui.separator();
            }
            // What the next point snaps to (xfig's Snap Mode box, which went):
            // a click opens the choices, HOLD shows while held.
            let snap = app.engine.snap_indicator();
            let held = app.engine.snap_held();
            let armed = snap != "None";
            let text = format!("Snap: {snap}{}", if held { " · HOLD" } else { "" });
            let color = if armed { tk.accent } else { tk.muted };
            let resp = ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false));
            crate::inject::mark_area(ui.ctx(), "Window area: Snap", resp.rect);
            let tip = if held {
                "Snap held: stays on after each point; click and Release to stop"
            } else {
                "Click to choose what the next point snaps to"
            };
            let label = format!("Snap Mode: {snap}{}", if held { " (held)" } else { "" });
            let resp = resp.on_hover_text(tip);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
            egui::Popup::menu(&resp).show(|ui| {
                ui.set_min_width(130.0);
                if ui
                    .add(egui::Button::new("None").selected(!armed))
                    .on_hover_text("Don't snap to objects")
                    .clicked()
                {
                    app.run("snap.mode", json!({"mode": "none"}));
                    ui.close();
                }
                ui.separator();
                crate::menus::snap_menu(app, ui);
            });
        });
    });
}
