//! Side and bottom panels: mode (tool) panel, attribute (indicator) panel,
//! depth manager and status bar.
//
// Ported from xfig src/w_modepanel.c (mode order, tooltips) and
// src/w_mousefun.c (mouse-function indicator); the depth panel follows
// src/w_layers.c and the Snap Mode indicator src/w_snap.c (xfig license, see
// LICENSE-xfig).

use crate::theme::Tokens;
use crate::{xfig_icons, App};
use egui::{vec2, Color32, RichText, Sense, Stroke};
use rustfig_engine::ToolKind;
use rustfig_model::{Color, Document, LineKind, Rgb, STANDARD_COLORS};
use serde_json::json;

/// A mode panel button: one of RustFig's tools with xfig's icon, or an xfig
/// mode RustFig doesn't have yet (shown grayed out, with the plan task).
/// RustFig's tools without an xfig mode (Select, Open/close, X-splines,
/// separate ellipse tools) are reached through Go to mode only.
#[derive(Clone, Copy)]
enum Slot {
    Tool(ToolKind, &'static xfig_icons::Xbm),
}

/// The mode panel's eight groups (V15, `docs/redesign.md` §6) with today's
/// modes: the four drawing groups, then (below a line, as xfig's two panels)
/// the four editing groups. The circle buttons draw ellipses with the middle
/// button as xfig does. No library button: the side panel's Library tab is the
/// way in (owner 2026-12-31).
const GROUPS: [(&str, &[Slot]); 8] = [
    (
        "Shapes",
        &[
            // One Circle and one Ellipse mode (rule 3, V16).
            Slot::Tool(ToolKind::CircleRadius, &xfig_icons::ELLRAD),
            Slot::Tool(ToolKind::EllipseRadii, &xfig_icons::ELLDIA),
            Slot::Tool(ToolKind::Arc, &xfig_icons::ARC),
            Slot::Tool(ToolKind::RegularPolygon, &xfig_icons::REGPOLY),
            Slot::Tool(ToolKind::Box, &xfig_icons::BOX),
            Slot::Tool(ToolKind::ArcBox, &xfig_icons::ARC_BOX),
        ],
    ),
    (
        "Lines",
        &[
            // Rule 2 (V16): the right button finishes each closed, so the
            // polygon and closed spline modes are gone. Bézier (V16) took
            // Connect's place; Connect went to Arrange, beside Arrow.
            Slot::Tool(ToolKind::Polyline, &xfig_icons::LINE),
            Slot::Tool(ToolKind::SplineApprox, &xfig_icons::SPL),
            Slot::Tool(ToolKind::SplineInterp, &xfig_icons::INTSPL),
            Slot::Tool(ToolKind::Bezier, &xfig_icons::BEZIER),
        ],
    ),
    (
        "Annotate",
        &[
            Slot::Tool(ToolKind::Text, &xfig_icons::TEXT),
            // Dimension holds xfig's three Measure modes (V16).
            Slot::Tool(ToolKind::Dimension, &xfig_icons::LENMEAS),
            Slot::Tool(ToolKind::Mark, &xfig_icons::MARK),
            Slot::Tool(ToolKind::Brace, &xfig_icons::BRACE),
        ],
    ),
    (
        "Insert",
        &[
            Slot::Tool(ToolKind::Axes, &xfig_icons::AXES),
            Slot::Tool(ToolKind::Plot, &xfig_icons::PLOT),
            Slot::Tool(ToolKind::Picture, &xfig_icons::PICOBJ),
            Slot::Tool(ToolKind::Guide, &xfig_icons::GUIDE),
        ],
    ),
    (
        "Basics",
        &[
            // The editing modes used most, first (owner 2026-12-31). Copy
            // is Move's middle button (V16).
            Slot::Tool(ToolKind::Move, &xfig_icons::MOVE),
            Slot::Tool(ToolKind::Edit, &xfig_icons::EDIT),
            Slot::Tool(ToolKind::Delete, &xfig_icons::DELETE),
            Slot::Tool(ToolKind::Update, &xfig_icons::UPDATE),
        ],
    ),
    (
        "Transform",
        &[
            // Rotate's angle sign and Flip's axis choose what xfig had two
            // modes for (V16).
            Slot::Tool(ToolKind::RotateCcw, &xfig_icons::ROTCCW),
            Slot::Tool(ToolKind::FlipV, &xfig_icons::FLIP_Y),
            Slot::Tool(ToolKind::Scale, &xfig_icons::SCALE),
            Slot::Tool(ToolKind::Array, &xfig_icons::ARRAY),
        ],
    ),
    (
        "Reshape",
        &[
            // Points has Move, Add and Delete point; Convert opens and
            // closes (rule 4, V16).
            Slot::Tool(ToolKind::MovePoint, &xfig_icons::MOVEPT),
            Slot::Tool(ToolKind::Convert, &xfig_icons::CONVERT),
            Slot::Tool(ToolKind::JoinSplit, &xfig_icons::JOIN_SPLIT),
            Slot::Tool(ToolKind::Trim, &xfig_icons::TRIM),
            Slot::Tool(ToolKind::Derive, &xfig_icons::TANGENT),
            Slot::Tool(ToolKind::FillRegion, &xfig_icons::FILL_REGION),
        ],
    ),
    (
        "Arrange",
        &[
            Slot::Tool(ToolKind::Align, &xfig_icons::ALIGN),
            // Group tags, glues and breaks (V16).
            Slot::Tool(ToolKind::Glue, &xfig_icons::GLUE),
            Slot::Tool(ToolKind::Arrow, &xfig_icons::AUTOARROW),
            Slot::Tool(ToolKind::Connect, &xfig_icons::CONNECT),
        ],
    ),
];

/// The first editing group: a line above it separates the drawing groups.
const FIRST_EDITING_GROUP: usize = 4;

fn slots() -> impl Iterator<Item = &'static Slot> {
    GROUPS.iter().flat_map(|(_, s)| s.iter())
}

fn tools_of<'a>(slots: impl Iterator<Item = &'a Slot>) -> Vec<ToolKind> {
    slots
        .map(|s| match s {
            Slot::Tool(t, _) => *t,
        })
        .collect()
}

/// The panel group a mode's button is in.
pub fn group_of(t: ToolKind) -> Option<&'static str> {
    GROUPS
        .iter()
        .find(|(_, s)| s.iter().any(|x| matches!(x, Slot::Tool(k, _) if *k == t)))
        .map(|(name, _)| *name)
}

/// The editing modes in the panel's order.
pub fn editing_tools() -> Vec<ToolKind> {
    tools_of(GROUPS.iter().skip(FIRST_EDITING_GROUP).flat_map(|(_, s)| s.iter()))
}

/// Every mode with a button in the panel, in its order.
pub fn panel_tools() -> Vec<ToolKind> {
    tools_of(slots())
}

/// A mode's panel icon; modes without a button have none (only pictures
/// the window has).
pub(crate) fn icon_of(t: ToolKind) -> Option<&'static xfig_icons::Xbm> {
    slots().find_map(|s| match s {
        Slot::Tool(k, icon) if *k == t => Some(*icon),
        _ => None,
    })
}

/// The right-click menu of a mode button: add the mode to the Favorites
/// strip or remove it.
pub(crate) fn favorite_menu(app: &mut App, resp: &egui::Response, t: ToolKind) {
    let on = app.engine.prefs.rustfig.mode_favorites.iter().any(|x| x == t.id());
    let full = app.engine.prefs.rustfig.mode_favorites.len() >= rustfig_engine::prefs::MAX_MODE_FAVORITES;
    resp.context_menu(|ui| {
        let text = if on {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        if ui.add_enabled(on || !full, egui::Button::new(text)).clicked() {
            app.run("mode.favorite", json!({"mode": t.id(), "on": !on}));
            ui.close();
        }
    });
}

/// A mode's balloon text for this system.
pub(crate) fn tip_text(t: ToolKind, mac: bool) -> String {
    let tip = match xfig_tip(t) {
        Some(tip) => tip.to_string(),
        None if crate::keymap::shortcut(t.id()).is_empty() => t.label().to_string(),
        None => format!("{} ({})", t.label(), crate::keymap::shortcut(t.id())),
    };
    tip_for_os(&tip, mac)
}

/// Width of the mode panel: `COLUMNS` columns of buttons, the frame's margin and
/// stroke (nothing is clipped).
pub const MODE_PANEL_MARGIN: f32 = 3.0;
pub const MODE_PANEL_WIDTH: f32 = GRID_WIDTH + 2.0 * MODE_PANEL_MARGIN + 2.0;

/// Buttons per row (owner 2026-12-31: two, not three).
const COLUMNS: usize = 2;

/// Width of the button grid: `COLUMNS` buttons with 2 points between.
const GRID_WIDTH: f32 = COLUMNS as f32 * SLOT.x + (COLUMNS as f32 - 1.0) * 2.0;

/// xfig's mode panel: its icons (`w_icons.c`, 36×32), two columns, the
/// active mode shown sunken.
pub fn mode_panel(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    let size = SLOT;
    // A floating scroll bar takes no width from the button grid.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    // The finder and the Favorites strip stay on top while the buttons scroll.
    crate::mode_finder::show(app, ui, tk);
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            // Each group's title above its buttons (owner 2026-12-31).
            group_grids(app, ui, tk, "mode_tools", 0..GROUPS.len(), size, true);
        });
}

/// xfig's "Close Compound" popup (`popup_close_compound`, `e_compound.c`):
/// shown while a compound is open, with the two buttons that close it.
pub fn close_compound_popup(app: &mut App, ctx: &egui::Context) {
    if app.engine.open_compounds() == 0 {
        return;
    }
    egui::Window::new("Xfig: Close Compound")
        .collapsible(false)
        .resizable(false)
        .default_pos(egui::pos2(MODE_PANEL_WIDTH + 60.0, 90.0))
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                ui.horizontal(|ui| {
                    for (label, id) in [
                        ("Close This Compound", "compound.close"),
                        ("Close All Compounds", "compound.close_all"),
                    ] {
                        if ui.button(label).clicked() {
                            // xfig finishes a text being typed before closing.
                            if let Err(e) = app.engine.finish_text() {
                                app.error(e.message);
                            }
                            app.run(id, json!({}));
                        }
                    }
                });
            })
        });
}

/// xfig's mode menus popped up by Alt+wheel (`PopupModePanel` in
/// `w_modepanel.c`): the drawing or editing mode buttons at the pointer.
/// Picking a mode, Escape, a click elsewhere or the wheel the other way
/// (`Fig*draw_menu*translations`) closes it.
pub fn mode_popup(app: &mut App, ctx: &egui::Context, tk: &Tokens) {
    let Some((drawing, pos)) = app.mode_popup else { return };
    let tool = app.engine.tool();
    let resp = egui::Area::new(egui::Id::new("xfig_mode_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let title = if drawing { "Drawing modes" } else { "Editing modes" };
                ui.label(RichText::new(title).small().color(tk.muted));
                if drawing {
                    group_grids(app, ui, tk, "popup_draw_tools", 0..FIRST_EDITING_GROUP, SLOT, true);
                } else {
                    group_grids(
                        app,
                        ui,
                        tk,
                        "popup_edit_tools",
                        FIRST_EDITING_GROUP..GROUPS.len(),
                        SLOT,
                        true,
                    );
                }
            });
        })
        .response;
    let (escape, clicked_outside, wheel) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !resp.rect.contains(p)),
            i.raw_scroll_delta.y,
        )
    });
    let away = (drawing && wheel < 0.0) || (!drawing && wheel > 0.0);
    if app.engine.tool() != tool || escape || clicked_outside || away {
        app.mode_popup = None;
    }
}

/// A mode button: 38 × 34 points with xfig's picture at full size (owner
/// 2026-12-31: V15's 34-point buttons with 22-point pictures were small).
const SLOT: egui::Vec2 = vec2(38.0, 30.0);
const ICON: f32 = 26.0;
/// Where a mode picture goes in its button: xfig's 36×32 pictures carry a
/// blank margin, so a box of 26 points leaves a drawing of about `ICON`.
fn icon_rect(button: egui::Rect) -> egui::Rect {
    let side = ICON * 36.0 / 30.0;
    egui::Rect::from_center_size(button.center(), vec2(side, side))
}

/// The space between two groups.
const GROUP_GAP: f32 = 5.0;

/// The height of a group's title line (small muted text above its
/// buttons); with titles, the title takes the place of the gap.
const TITLE_H: f32 = 12.0;

/// The height of the groups `range` as `group_grids` lays them out.
#[cfg(test)]
fn groups_height(range: std::ops::Range<usize>, size: egui::Vec2, titled: bool) -> f32 {
    let first = range.start;
    let mut h = 0.0;
    for (i, (_, slots)) in GROUPS.iter().enumerate().skip(first).take(range.len()) {
        let rows = slots.len().div_ceil(COLUMNS) as f32;
        h += rows * size.y + (rows - 1.0).max(0.0) * 2.0;
        if titled {
            h += TITLE_H;
        }
        if i > first {
            h += if titled { 2.0 } else { GROUP_GAP };
            if i == FIRST_EDITING_GROUP {
                h += 1.0 + GROUP_GAP;
            }
        }
    }
    h
}

/// The groups `range` of the panel in `COLUMNS` columns, each group starting a
/// row, with a little space between groups and a faint plate behind every
/// other one, so the groups can be told apart (owner 2026-12-31); a line
/// above the first editing group parts them from the drawing groups. With
/// `titled`, each group's name above its buttons (owner 2026-12-31).
fn group_grids(
    app: &mut App,
    ui: &mut egui::Ui,
    tk: &Tokens,
    _id: &str,
    range: std::ops::Range<usize>,
    size: egui::Vec2,
    titled: bool,
) {
    let first = range.start;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for (i, (name, slots)) in GROUPS.iter().enumerate().skip(first).take(range.len()) {
            if i > first {
                // A title parts the groups; without one, a gap does.
                if !titled {
                    ui.add_space(GROUP_GAP - 2.0);
                }
                if i == FIRST_EDITING_GROUP {
                    let w = COLUMNS as f32 * size.x + (COLUMNS as f32 - 1.0) * 2.0;
                    let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
                    ui.painter()
                        .hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, tk.muted));
                    ui.add_space(GROUP_GAP - 2.0);
                }
            }
            // The plate goes under the buttons: its place is kept, its
            // size known once the rows are laid out.
            let plate = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            if titled {
                let (r, _) = ui.allocate_exact_size(
                    vec2(COLUMNS as f32 * size.x + (COLUMNS as f32 - 1.0) * 2.0, TITLE_H - 2.0),
                    Sense::hover(),
                );
                ui.painter().text(
                    egui::pos2(r.left() + 3.0, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    *name,
                    egui::FontId::proportional(10.0),
                    tk.muted,
                );
            }
            for pair in slots.chunks(COLUMNS) {
                ui.horizontal(|ui| {
                    for slot in pair {
                        match slot {
                            Slot::Tool(t, icon) => tool_button(app, ui, tk, *t, icon, name, size),
                        }
                    }
                });
            }
            if i % 2 == 1 {
                let left = ui.min_rect().left();
                let r = egui::Rect::from_min_max(
                    egui::pos2(left, top),
                    egui::pos2(
                        left + COLUMNS as f32 * size.x + (COLUMNS as f32 - 1.0) * 2.0,
                        ui.cursor().top() - 2.0,
                    ),
                )
                .expand(2.0);
                let fill = ui.visuals().faint_bg_color;
                ui.painter().set(plate, egui::Shape::rect_filled(r, 4.0, fill));
            }
        }
    });
}

fn tool_button(
    app: &mut App,
    ui: &mut egui::Ui,
    tk: &Tokens,
    t: ToolKind,
    icon: &'static xfig_icons::Xbm,
    group: &str,
    size: egui::Vec2,
) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let active = app.engine.tool() == t;
    let state = crate::bevel::State::of(&resp, active, false);
    crate::bevel::paint(ui.painter(), rect, tk, state);
    let ink = if active { tk.icon_active } else { tk.icon };
    // A sunken button's picture sinks a pixel with it.
    let sunk = matches!(state, crate::bevel::State::Selected | crate::bevel::State::Pressed) && tk.bevel;
    let inner = if sunk { rect.translate(vec2(1.0, 1.0)) } else { rect };
    paint_mode_icon(ui, icon, icon_rect(inner), ink);
    let label = t.label();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    if resp.hovered() {
        app.context_help.hovered = crate::context_help::mode_topic(t);
        app.hover_mode_next = Some(t);
    }
    let tip = tip_text(t, crate::platform::Os::current(ui.ctx()) == crate::platform::Os::Mac);
    let tip = format!("{tip}\n{group}");
    favorite_menu(app, &resp, t);
    if resp.on_hover_text(tip).clicked() {
        app.run(t.id(), json!({}));
    }
}

/// The balloon text of xfig's mode buttons (`mode_switches`, `w_modepanel.c`).
/// A mode tooltip with its keys in the system's notation: on macOS xfig's
/// "(Shift-c or e)" reads "(⇧ C or e)" and "Ctrl-p" reads "⌃ P", as in the
/// menus; elsewhere xfig's text stays.
fn tip_for_os(tip: &str, mac: bool) -> String {
    let (Some(open), true) = (tip.rfind('('), mac && tip.ends_with(')')) else {
        return tip.to_string();
    };
    let (head, keys) = tip.split_at(open);
    let inner = keys.trim_start_matches('(').trim_end_matches(')');
    let keys: Vec<String> = inner
        .split(" or ")
        .map(|k| {
            let spec = if let Some(key) = k.strip_prefix("Shift-") {
                format!("Shift+{}", key.to_ascii_uppercase())
            } else if let Some(key) = k.strip_prefix("Ctrl-") {
                format!("PhysCtrl+{}", key.to_ascii_uppercase())
            } else {
                return k.to_string();
            };
            crate::menus::key_label_for(&spec, true)
        })
        .collect();
    format!("{head}({})", keys.join(" or "))
}

fn xfig_tip(t: ToolKind) -> Option<&'static str> {
    t.xfig_message()
}

/// A mode icon: the vector redraw when the icon has been traced (W9), else
/// xfig's bitmap.
pub(crate) fn paint_mode_icon(ui: &egui::Ui, icon: &'static xfig_icons::Xbm, rect: egui::Rect, ink: Color32) {
    if crate::mode_icons::traced(icon.name) {
        crate::vector_icons::paint(ui, crate::vector_icons::VIcon::Traced(icon.name), rect, ink);
    } else {
        xfig_icons::paint(ui, icon, rect, ink);
    }
}

/// Color swatch + name.
fn color_label(doc: &Document, c: Color) -> (Color32, String) {
    let rgb = doc.rgb(c);
    (Color32::from_rgb(rgb.r, rgb.g, rgb.b), doc.color_name(c))
}

/// Fill `r` with color `c`; `Color32::TRANSPARENT` is "no color" (the
/// export panel's Default background, None): white crossed by a red
/// diagonal. A Default pen or fill color draws black and shows black.
fn paint_sample(p: &egui::Painter, r: egui::Rect, c: Color32) {
    if c == Color32::TRANSPARENT {
        p.rect_filled(r, 1.0, Color32::WHITE);
        p.line_segment(
            [r.left_bottom() + vec2(1.5, -1.5), r.right_top() + vec2(-1.5, 1.5)],
            egui::Stroke::new(1.5_f32, Color32::from_rgb(220, 30, 30)),
        );
    } else {
        p.rect_filled(r, 1.0, c);
    }
}

/// A color sample ([`paint_sample`]).
fn swatch(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    paint_sample(ui.painter(), r, c);
    ui.painter().rect_stroke(
        r,
        2.0,
        egui::Stroke::new(1.0_f32, Color32::GRAY),
        egui::StrokeKind::Middle,
    );
}

/// A color picker combo: the built-in colors, then the drawing's own by
/// name; returns the chosen color. Hovering a choice notes its index in
/// [`crate::attributes::colors`] under `id` ([`hovered_color`]).
pub fn color_combo(ui: &mut egui::Ui, id: &str, doc: &Document, current: Color) -> Option<Color> {
    let mut chosen = None;
    let (col, name) = color_label(doc, current);
    ui.horizontal(|ui| {
        swatch(ui, col);
        egui::ComboBox::from_id_salt(id)
            .selected_text(name)
            .width(90.0)
            .show_ui(ui, |ui| {
                for (i, c) in crate::attributes::colors(doc).into_iter().enumerate() {
                    let (col, name) = color_label(doc, c);
                    ui.horizontal(|ui| {
                        swatch(ui, col);
                        let r = ui.selectable_label(c == current, name);
                        if r.hovered() {
                            crate::attributes::note_hover(ui.ctx(), id, i as i64);
                        }
                        if r.clicked() {
                            chosen = Some(c);
                        }
                    });
                }
            });
    });
    chosen
}

/// The color hovered in [`color_combo`] `id`, as the commands take it.
pub fn hovered_color(ctx: &egui::Context, doc: &Document, id: &str) -> Option<String> {
    let i = usize::try_from(crate::attributes::hovered(ctx, id)?).ok()?;
    crate::attributes::colors(doc).get(i).map(|c| doc.color_name(*c))
}

/// [`color_combo`] for a color kept as text (a name or `#rrggbb`, as the
/// export and print panels keep theirs), with its own choices ahead of the
/// colors: `extras` are (value, label), such as the export panel's "none"
/// and "background".
pub fn color_menu(
    ui: &mut egui::Ui,
    id: &str,
    doc: &Document,
    current: &str,
    extras: &[(&str, &str)],
) -> Option<String> {
    let mut chosen = None;
    let label = |text: &str| match extras.iter().find(|(v, _)| *v == text) {
        Some((_, name)) => (Color32::TRANSPARENT, (*name).to_string()),
        None => match doc.parse_color(text) {
            Some(c) => color_label(doc, c),
            None => (Color32::TRANSPARENT, text.to_string()),
        },
    };
    let (col, name) = label(current);
    ui.horizontal(|ui| {
        swatch(ui, col);
        let combo = egui::ComboBox::from_id_salt(id)
            .selected_text(name.clone())
            .width(110.0)
            .show_ui(ui, |ui| {
                let mut all: Vec<String> = extras.iter().map(|(v, _)| (*v).to_string()).collect();
                all.extend(crate::attributes::colors(doc).into_iter().map(|c| doc.color_name(c)));
                for text in all {
                    let (col, name) = label(&text);
                    ui.horizontal(|ui| {
                        swatch(ui, col);
                        if ui.selectable_label(text == current, name).clicked() {
                            chosen = Some(text.clone());
                        }
                    });
                }
            });
        combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, name.clone()));
    });
    chosen
}

/// Area fill choices: (value, label).
pub fn fill_choices() -> Vec<(i32, String)> {
    let mut v = vec![(-1, "None".to_string())];
    for f in (0..=40).step_by(5) {
        v.push((f, format!("{f} ({})", if f <= 20 { "shade" } else { "tint" })));
    }
    for (i, name) in rustfig_render::pattern::PATTERN_NAMES.iter().enumerate() {
        v.push((41 + i as i32, format!("{} — {name}", 41 + i)));
    }
    v
}

/// xfig shows no tints for the fill colors black, white and default
/// (`w_indpanel.c`: tints of them are shades or white again).
pub fn plain_fill_color(fill_color: Color) -> bool {
    fill_color.is_xfig_black() || fill_color.is_xfig_white()
}

/// The fill value a plain fill color allows (tints become the full color,
/// shade 20).
pub fn limit_fill(area: i32, fill_color: Color) -> i32 {
    if plain_fill_color(fill_color) && (21..=40).contains(&area) {
        20
    } else {
        area
    }
}

pub fn fill_combo(ui: &mut egui::Ui, id: &str, current: i32) -> Option<i32> {
    fill_combo_for(ui, id, current, false)
}

/// The fill menu; with `plain` (fill color black, white or default) the
/// tints are left out.
pub fn fill_combo_for(ui: &mut egui::Ui, id: &str, current: i32, plain: bool) -> Option<i32> {
    let mut chosen = None;
    let choices: Vec<_> = fill_choices()
        .into_iter()
        .filter(|(v, _)| !(plain && (21..=40).contains(v)))
        .collect();
    let text = choices
        .iter()
        .find(|(v, _)| *v == current)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| current.to_string());
    egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .width(110.0)
        .show_ui(ui, |ui| {
            for (v, l) in choices {
                if ui.selectable_label(v == current, l).clicked() {
                    chosen = Some(v);
                }
            }
        });
    chosen
}

pub fn line_combo(ui: &mut egui::Ui, id: &str, current: LineKind) -> Option<LineKind> {
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(current.name())
        .width(110.0)
        .show_ui(ui, |ui| {
            for k in LineKind::ALL {
                if ui.selectable_label(k == current, k.name()).clicked() {
                    chosen = Some(k);
                }
            }
        });
    chosen
}

pub fn font_combo(
    ui: &mut egui::Ui,
    id: &str,
    font: i32,
    postscript: bool,
    local: Option<&str>,
    system_fonts: i64,
) -> Option<crate::font_chooser::Outcome> {
    // E11: the font chooser in a pop-up under a button labeled with the font.
    let name = match local {
        Some(n) => n.to_string(),
        None => crate::font_chooser::list_name(font, postscript),
    };
    let resp = ui.button(format!("{name}  \u{25be}"));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, name.clone()));
    let mut chosen = None;
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(260.0);
            let out = crate::font_chooser::show(ui, id, font, postscript, local, None, system_fonts);
            if out.font.is_some() {
                chosen = Some(out);
                ui.close();
            }
        });
    chosen
}

/// xfig's depth panel: All On / All Off / Toggle, Gray or Blank display of
/// depths that are off, and one checkbox row per depth in use with its
/// object count. Pressing a checkbox and dragging over others sets them all
/// to the new state of the first one.
pub fn depth_panel(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    // The side panel's tab names it.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (label, cmd, tip) in [
            ("All On", "depth.show_all", "Show and edit every depth"),
            ("All Off", "depth.hide_all", "Hide every depth"),
            ("Toggle", "depth.toggle_all", "Switch every depth"),
        ] {
            if crate::bevel::text_button(ui, tk, label).on_hover_text(tip).clicked() {
                app.run(cmd, json!({}));
            }
        }
        // V7: Renumber depths, with start and step in a pop-up.
        let resp = crate::bevel::text_button(ui, tk, "Renumber\u{2026}")
            .on_hover_text("Renumber the depths in use (start, step), keeping their order");
        let id = egui::Id::new("depth_renumber_values");
        egui::Popup::from_toggle_button_response(&resp)
            .align(egui::RectAlign::BOTTOM_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let (mut start, mut step) = ui.data_mut(|d| *d.get_temp_mut_or(id, (0_i64, 10_i64)));
                egui::Grid::new("depth_renumber").num_columns(2).show(ui, |ui| {
                    ui.label("Start");
                    ui.add(egui::DragValue::new(&mut start).range(0..=i64::from(rustfig_model::MAX_DEPTH)))
                        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "Start"));
                    ui.end_row();
                    ui.label("Step");
                    ui.add(egui::DragValue::new(&mut step).range(1..=1000))
                        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "Step"));
                    ui.end_row();
                });
                ui.data_mut(|d| d.insert_temp(id, (start, step)));
                if ui.button("Renumber").clicked() {
                    app.run("depth.renumber", json!({"start": start, "step": step}));
                    ui.close();
                }
            });
    });
    ui.horizontal(|ui| {
        let gray = app.engine.gray_hidden_depths;
        if ui
            .radio(gray, "Gray")
            .on_hover_text("Draw depths that are off in gray")
            .clicked()
        {
            app.run("depth.set_display", json!({"mode": "gray"}));
        }
        if ui
            .radio(!gray, "Blank")
            .on_hover_text("Don't draw depths that are off")
            .clicked()
        {
            app.run("depth.set_display", json!({"mode": "blank"}));
        }
    });
    ui.separator();
    let counts = app.engine.depth_counts();
    let (pressed, down, pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
        )
    });
    let mut sweep: Vec<i32> = Vec::new();
    egui::ScrollArea::vertical().show(ui, |ui| {
        if counts.is_empty() {
            ui.label(RichText::new("No objects").color(tk.muted));
        }
        let text = ui.visuals().text_color();
        let new_depth = app.engine.indicator.depth;
        for (d, n) in counts {
            let shown = !app.engine.hidden_depths.contains(&d);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
            let over = pos.is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p));
            if pressed && over && app.depth_drag.is_none() {
                app.depth_drag = Some(!shown);
            }
            if app.depth_drag.is_some_and(|target| down && over && shown != target) {
                sweep.push(d);
            }
            // Keyboard or accessibility clicks (a pointer press was handled above).
            if resp.clicked() && app.depth_drag.is_none() {
                app.run("depth.set_visible", json!({"depth": d, "visible": !shown}));
            }
            // xfig's right button sets the depth new objects get
            // (`SetDepthToLayer` in `w_layers.c`).
            if resp.secondary_clicked() {
                app.run("indicator.set", json!({"depth": d}));
            }
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            let bx = egui::Rect::from_center_size(egui::pos2(rect.left() + 10.0, rect.center().y), vec2(13.0, 13.0));
            p.rect_stroke(bx, 2.0, egui::Stroke::new(1.0_f32, tk.muted), egui::StrokeKind::Inside);
            if shown {
                p.rect_filled(bx.shrink(3.0), 1.0, tk.selection);
            }
            let color = if shown { text } else { tk.muted };
            let font = egui::FontId::proportional(13.0);
            let label = p.text(
                egui::pos2(bx.right() + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                d.to_string(),
                font.clone(),
                color,
            );
            // The depth new objects get (review 2026-12-31).
            if d == new_depth {
                p.text(
                    egui::pos2(label.right() + 6.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "new objects",
                    egui::FontId::proportional(11.0),
                    tk.accent,
                );
            }
            p.text(
                egui::pos2(rect.right() - 4.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                n.to_string(),
                egui::FontId::proportional(11.0),
                tk.muted,
            );
            let objects = if n == 1 { "object" } else { "objects" };
            let new = if d == new_depth { " · new objects get it" } else { "" };
            resp.on_hover_text(format!(
                "Depth {d}: {n} {objects}{new}\nClick: show or hide · right: new objects get it"
            ))
            .widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    true,
                    shown,
                    format!("Depth {d} ({n} {objects})"),
                )
            });
        }
    });
    if let (Some(target), false) = (app.depth_drag, sweep.is_empty()) {
        app.run("depth.set_visible", json!({"depths": sweep, "visible": target}));
    }
    if !down {
        app.depth_drag = None;
    }
}

/// The figure's tab (V15): its file name, an orange dot while unsaved, the
/// accent line under it; a click turns the name into a text field. Enter
/// renames the file (`file.rename`), Escape or clicking away cancels.
pub fn figure_tab(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) -> Option<egui::Response> {
    let name = app
        .engine
        .path()
        .and_then(|p| std::path::Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("(untitled)")
        .to_string();
    let saved_name = app.engine.path().is_some();
    let full = app.engine.path().unwrap_or("not saved yet").to_string();
    let id = egui::Id::new("file_name_field");
    if let Some(text) = app.file_edit.as_mut() {
        let width = (text.chars().count() as f32 * 8.0 + 16.0).clamp(120.0, 360.0);
        let len = text.chars().count();
        let mut out = egui::TextEdit::singleline(text)
            .id(id)
            .font(egui::TextStyle::Monospace)
            .desired_width(width)
            .show(ui);
        let resp = out.response.clone();
        if !resp.has_focus() && !resp.lost_focus() {
            // First frame: focus the field with the whole name selected.
            resp.request_focus();
            out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
            out.state.store(ui.ctx(), id);
        }
        let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "File name"));
        resp.clone().on_hover_text(full);
        if escape {
            ui.memory_mut(|m| m.surrender_focus(id));
            app.file_edit = None;
        } else if resp.lost_focus() {
            let typed = app.file_edit.take().unwrap_or_default();
            if enter {
                crate::dialogs::rename_file(app, &typed, false);
            }
        }
        return None;
    }
    let modified = app.engine.is_modified();
    let text = if modified {
        format!("{name} (modified)")
    } else {
        name.clone()
    };
    let galley = ui.painter().layout_no_wrap(
        name.clone(),
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let dot = 10.0;
    let size = galley.size() + vec2(20.0 + dot, 8.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, ui.visuals().widgets.inactive.weak_bg_fill);
    if resp.hovered() {
        p.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let text_pos = rect.left_center() + vec2(8.0, -galley.size().y / 2.0);
    p.galley(text_pos, galley.clone(), ui.visuals().text_color());
    if modified {
        let c = egui::pos2(text_pos.x + galley.size().x + 4.0 + dot / 2.0, rect.center().y);
        p.circle_filled(c, 3.5, tk.unsaved);
    }
    // The active tab's accent line.
    p.line_segment(
        [
            rect.left_bottom() + vec2(2.0, -1.0),
            rect.right_bottom() + vec2(-2.0, -1.0),
        ],
        Stroke::new(2.0_f32, tk.accent),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text.clone()));
    let clicked = resp.clicked();
    let resp = resp.on_hover_text(format!("{full}\nClick to rename the file"));
    if clicked {
        // An unsaved figure starts with an empty field.
        app.file_edit = Some(if saved_name { name } else { String::new() });
    }
    Some(resp)
}

/// A waiting figure's tab: its name and the orange dot while unsaved; a
/// click makes it the current figure.
pub fn other_tab(ui: &mut egui::Ui, t: &crate::tabs::TabInfo, tk: &Tokens) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        t.name.clone(),
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().weak_text_color(),
    );
    let dot = 10.0;
    let size = galley.size() + vec2(20.0 + dot, 8.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let text_pos = rect.left_center() + vec2(8.0, -galley.size().y / 2.0);
    p.galley(text_pos, galley.clone(), ui.visuals().weak_text_color());
    if t.modified {
        let c = egui::pos2(text_pos.x + galley.size().x + 4.0 + dot / 2.0, rect.center().y);
        p.circle_filled(c, 3.5, tk.unsaved);
    }
    let label = if t.modified {
        format!("{} (modified)", t.name)
    } else {
        t.name.clone()
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
    resp.on_hover_text(format!(
        "{}\nClick to show this figure; drag along the row to move it, below the row to give it a window of its own",
        t.path.as_deref().unwrap_or("not saved yet")
    ))
}

/// RGB of a color, for UI swatches.
pub fn rgb_of(doc: &Document, c: Color) -> Rgb {
    doc.rgb(c)
}

/// The standard colors (for tests and pickers).
pub fn standard_colors() -> &'static [Rgb; 32] {
    &STANDARD_COLORS
}

#[cfg(test)]
mod tests {
    use super::tip_for_os;

    /// The titled panel fits a laptop window (about 830 points high: the
    /// panel has some 700 below the mode finder) without scrolling.
    #[test]
    fn titled_panel_fits_a_laptop() {
        let n = super::GROUPS.len();
        let h = super::groups_height(0..n, super::SLOT, true);
        assert!(h <= 690.0, "{h}");
    }

    #[test]
    fn mode_tips_use_the_mac_key_symbols() {
        let t = "CIRCLE/ELLIPSE drawing: specify DIAMETER(S)   (Shift-c or e)";
        assert_eq!(tip_for_os(t, false), t);
        let m = tip_for_os(t, true);
        assert!(
            m.contains('\u{21e7}') && m.ends_with("C or e)") && !m.contains("Shift"),
            "{m}"
        );
        let p = tip_for_os("Picture Object   (Ctrl-p)", true);
        assert!(p.contains('\u{2303}') && !p.contains("Ctrl"), "{p}");
        assert_eq!(tip_for_os("SPLINE   (s)", true), "SPLINE   (s)");
    }
}
