//! The side panel on the right (V15, `docs/redesign.md` §5): the figure's
//! settings, the depths and the library in three tabs; it folds to an icon
//! rail (key `\`, or the panel icon at its top).

use crate::theme::Tokens;
use crate::{dialogs, library, panels, App};
use egui::{vec2, Color32, Sense, Stroke};
use serde_json::{json, Value};

/// The side panel's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SideTab {
    Figure,
    #[default]
    Depths,
    Library,
}

impl SideTab {
    pub const ALL: [SideTab; 3] = [SideTab::Figure, SideTab::Depths, SideTab::Library];

    pub fn label(self) -> &'static str {
        match self {
            SideTab::Figure => "Figure",
            SideTab::Depths => "Depths",
            SideTab::Library => "Library",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            SideTab::Figure => "The figure: page, magnification, units, colors, styles, LaTeX preamble",
            SideTab::Depths => "The depths in use: show, hide, renumber",
            SideTab::Library => "The libraries: pick an object to place (Shift+L)",
        }
    }
}

/// What the side panel shows.
#[derive(Default)]
pub struct SideState {
    pub tab: SideTab,
    /// The tab and fold before the library opened: the library closing (an
    /// object picked, Cancel) goes back to them.
    before_library: Option<(SideTab, bool)>,
}

/// Width of the folded rail.
pub const RAIL_WIDTH: f32 = 34.0;

/// Fold or unfold the side panel (key `\`).
pub fn toggle(app: &mut App) {
    app.show_depths = !app.show_depths;
    if !app.show_depths {
        app.library.open = false;
    }
}

/// Show a tab (unfolding the panel); the Library tab opens the library.
pub fn open_tab(app: &mut App, tab: SideTab) {
    if tab == SideTab::Library {
        if !app.library.open {
            app.run("library.panel", json!({}));
        }
        return;
    }
    app.library.open = false;
    app.side.before_library = None;
    app.side.tab = tab;
    app.show_depths = true;
}

/// The library opening or closing (its button, Shift+L, Select object,
/// Cancel) moves the panel to its tab and back.
fn follow_library(app: &mut App) {
    let showing = app.show_depths && app.side.tab == SideTab::Library;
    if app.library.open && !showing {
        app.side.before_library = Some((app.side.tab, app.show_depths));
        app.side.tab = SideTab::Library;
        app.show_depths = true;
    } else if !app.library.open && app.side.tab == SideTab::Library {
        let (tab, unfolded) = app
            .side
            .before_library
            .take()
            .unwrap_or((SideTab::Depths, app.show_depths));
        app.side.tab = if tab == SideTab::Library { SideTab::Depths } else { tab };
        app.show_depths = unfolded;
    }
}

/// The side panel, or its rail when folded. Shown before the canvas.
pub fn show(app: &mut App, ctx: &egui::Context, tk: &Tokens) -> egui::Rect {
    follow_library(app);
    if !app.show_depths {
        let r = egui::SidePanel::right("side_rail")
            .resizable(false)
            .exact_width(RAIL_WIDTH)
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(2.0))
            .show(ctx, |ui| rail(app, ui, tk));
        return r.response.rect;
    }
    // Each tab keeps its own width (the library wants more room).
    let (id, width) = match app.side.tab {
        SideTab::Library => ("side_library", 380.0),
        _ => ("side", 200.0),
    };
    let r = egui::SidePanel::right(id).default_width(width).show(ctx, |ui| {
        tab_row(app, ui, tk);
        ui.separator();
        match app.side.tab {
            SideTab::Figure => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| figure_tab(app, ui));
            }
            SideTab::Depths => panels::depth_panel(app, ui, tk),
            SideTab::Library => library::show(app, ui),
        }
    });
    r.response.rect
}

/// The tabs as text, and the fold button at the right.
fn tab_row(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    ui.horizontal(|ui| {
        for t in SideTab::ALL {
            let on = app.side.tab == t;
            if tab_button(ui, tk, t, on).clicked() && !on {
                open_tab(app, t);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(
                ui,
                tk,
                Icon::Fold,
                false,
                "Fold the side panel (\\)",
                "Fold the side panel",
            )
            .clicked()
            {
                toggle(app);
            }
        });
    });
}

/// A tab: its name, the active one with the accent line under it. Its
/// accessible name is "Side panel: Figure" (the menu is "Figure").
fn tab_button(ui: &mut egui::Ui, tk: &Tokens, t: SideTab, on: bool) -> egui::Response {
    let color = if on {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(t.label().to_string(), egui::TextStyle::Body.resolve(ui.style()), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(12.0, 8.0), Sense::click());
    if resp.hovered() && !on {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    if on {
        ui.painter().hline(
            rect.x_range().shrink(2.0),
            rect.bottom() - 1.0,
            Stroke::new(2.0_f32, tk.accent),
        );
    }
    let label = format!("Side panel: {}", t.label());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, label.clone()));
    resp.on_hover_text(t.tip())
}

/// The folded panel: the unfold button and one icon per tab.
fn rail(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    ui.vertical_centered(|ui| {
        if icon_button(
            ui,
            tk,
            Icon::Fold,
            false,
            "Unfold the side panel (\\)",
            "Unfold the side panel",
        )
        .clicked()
        {
            toggle(app);
        }
        ui.add_space(6.0);
        for t in SideTab::ALL {
            let icon = match t {
                SideTab::Figure => Icon::Figure,
                SideTab::Depths => Icon::Depths,
                SideTab::Library => Icon::Library,
            };
            let label = format!("Side panel: {}", t.label());
            if icon_button(ui, tk, icon, app.side.tab == t, t.tip(), &label).clicked() {
                open_tab(app, t);
            }
        }
    });
}

#[derive(Clone, Copy)]
enum Icon {
    Fold,
    Figure,
    Depths,
    Library,
}

/// A 28-point icon button drawn with lines (no bitmap).
fn icon_button(ui: &mut egui::Ui, tk: &Tokens, icon: Icon, on: bool, tip: &str, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let v = ui.visuals();
    if on {
        ui.painter().rect_filled(rect, 4.0, v.selection.bg_fill);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, v.widgets.hovered.weak_bg_fill);
    }
    let ink = if on { tk.icon_active } else { tk.icon };
    paint_icon(ui.painter(), icon, rect.shrink(6.0), ink);
    let label = label.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, label.clone()));
    resp.on_hover_text(tip)
}

fn paint_icon(p: &egui::Painter, icon: Icon, r: egui::Rect, ink: Color32) {
    let s = Stroke::new(1.5_f32, ink);
    match icon {
        // A window with its right part set off: the side panel.
        Icon::Fold => {
            p.rect_stroke(r, 2.0, s, egui::StrokeKind::Inside);
            let x = r.right() - r.width() * 0.35;
            p.vline(x, r.y_range(), s);
        }
        // A page with a folded corner.
        Icon::Figure => {
            let c = r.width() * 0.3;
            let (l, t, rt, b) = (r.left() + 2.0, r.top(), r.right() - 2.0, r.bottom());
            let pts = vec![
                egui::pos2(l, t),
                egui::pos2(rt - c, t),
                egui::pos2(rt, t + c),
                egui::pos2(rt, b),
                egui::pos2(l, b),
                egui::pos2(l, t),
            ];
            p.add(egui::Shape::line(pts, s));
            p.line_segment([egui::pos2(rt - c, t), egui::pos2(rt - c, t + c)], s);
            p.line_segment([egui::pos2(rt - c, t + c), egui::pos2(rt, t + c)], s);
        }
        // Three stacked sheets.
        Icon::Depths => {
            let h = r.height() / 4.0;
            for i in 0..3 {
                let off = i as f32 * h * 0.9;
                let sheet = egui::Rect::from_min_size(
                    egui::pos2(r.left() + off * 0.6, r.top() + off),
                    vec2(r.width() * 0.7, h * 1.6),
                );
                p.rect_stroke(sheet, 1.0, s, egui::StrokeKind::Inside);
            }
        }
        // Books on a shelf.
        Icon::Library => {
            let w = r.width() / 4.0;
            for (i, top) in [0.1_f32, 0.0, 0.25].iter().enumerate() {
                let x = r.left() + i as f32 * w * 1.2;
                let book = egui::Rect::from_min_max(
                    egui::pos2(x, r.top() + top * r.height()),
                    egui::pos2(x + w, r.bottom() - 2.0),
                );
                p.rect_stroke(book, 1.0, s, egui::StrokeKind::Inside);
            }
            p.hline(r.x_range(), r.bottom(), s);
        }
    }
}

/// The Figure tab: Page setup's fields, then the figure's own settings
/// windows (Figure menu).
fn figure_tab(app: &mut App, ui: &mut egui::Ui) {
    let mut cmds: Vec<(&str, Value)> = Vec::new();
    dialogs::page_setup_body(app, ui, &mut cmds);
    ui.separator();
    let units = app.engine.doc().settings.units;
    ui.label(format!("Units: {units:?}"));
    ui.horizontal_wrapped(|ui| {
        for (label, id) in [
            ("Set units…", "app.unit_panel"),
            ("User colors…", "app.colors"),
            ("Manage Styles…", "app.styles"),
        ] {
            if ui.button(label).clicked() {
                cmds.push((id, json!({})));
            }
        }
    });
    for (c, p) in cmds {
        app.run(c, p);
    }
}
