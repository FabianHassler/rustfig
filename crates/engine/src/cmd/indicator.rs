//! Current attributes (the indicator panel).

use super::{always, CmdResult, Command};
use crate::{Engine, EngineError, Indicator, UpdateFlag};
use serde_json::{json, Value};

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "indicator.get",
            label: "Get current attributes",
            menu: "",
            shortcut: "",
            params: "{}",
            mutates: false,
            enabled: always,
            run: |e, _| serde_json::to_value(&e.indicator).map_err(|err| EngineError::internal(err.to_string())),
        },
        Command {
            id: "indicator.set",
            label: "Set current attributes",
            menu: "",
            shortcut: "",
            params: "{any indicator field: line, thickness, pen_color, fill_color, area_fill, depth, style_val, cap, join, forward_arrow, backward_arrow, arrow, font, font_size, local_font (string|null), postscript, justify, text_angle, box_radius, dot_gap, sides, rotate_angle (positive counter-clockwise), flip_left_right, measure_only (Dimension mode shows values only), text_boxed, text_box_margin (Fig units), text_anchor: baseline|middle|top (new texts: shape.text), mid_arrow, grid, snap, align_h, align_v, pie_arc, text_step, tangent_length (0-20), fillet_radius (Trim's fillet, inches or cm, 0-100), mark_size (Mark mode's marks, inches or cm, up to 10), brace_tip (Brace mode's curly tip along the span, percent 0-100), axes_arrows (Axes mode's arrowheads), axes_angle (Axes mode's oblique x axis in 3D, degrees), axes_ticks (Axes mode's tick spacing, inches or cm, 0-10; 0: no ticks), axes_numbers (Axes mode numbers its ticks), array_angle (Array mode's total angle round a center, degrees -360 to 360, not 0; 360: evenly round), array_rotate (Array mode's copies turn), array_group (Array mode glues what it made into a compound), trim_all (Trim's left splits at all intersections), linkmode: off|move|slide, angle_geom: unconstrained|latex_line|latex_arrow|mount_hattan|manhattan|mountain}",
            mutates: false,
            enabled: always,
            run: set,
        },
        Command {
            id: "indicator.set_update_flag",
            label: "Set update flag",
            menu: "",
            shortcut: "",
            params: "{\"attr\": text_just|font|font_size|pen_color|fill_color|fill_style|line_style|join_style|cap_style|line_width|depth|text_angle|text_flags|arrow_mode|arrow_type|arrow_size|box_radius|arc_type, \"on\"?: bool (default: toggle)}  — whether Update (and update region, update settings) copies this attribute (xfig's update box on the attribute button)",
            mutates: false,
            enabled: always,
            run: set_update_flag,
        },
        Command {
            id: "indicator.update_summary",
            label: "Update will change",
            menu: "",
            shortcut: "",
            params: "{}  — returns {\"flags\": [names of the update flags that are on], \"text\": \"Update will change: …\"}, the checklist the attribute panel shows in Update mode",
            mutates: false,
            enabled: always,
            run: |e, _| {
                let flags: Vec<String> = e.indicator.update_flags_on().into_iter().map(UpdateFlag::name).collect();
                Ok(json!({"flags": flags, "text": e.indicator.update_summary()}))
            },
        },
        Command {
            id: "indicator.update_flags",
            label: "Update control",
            menu: "",
            shortcut: "",
            params: "{\"all\": true | false | \"toggle\"}  — set, clear or toggle every update flag (xfig's Update Control buttons); returns the flags that are on",
            mutates: false,
            enabled: always,
            run: update_flags,
        },
        Command {
            id: "indicator.reset",
            label: "Reset current attributes",
            menu: "",
            shortcut: "",
            params: "{}",
            mutates: false,
            enabled: always,
            run: |e, _| {
                e.indicator = Indicator::default();
                Ok(json!({}))
            },
        },
    ]
}

fn set(e: &mut Engine, p: &Value) -> CmdResult {
    let Value::Object(changes) = p else {
        return Err(EngineError::bad_params("expected an object of indicator fields"));
    };
    // Choosing a Fig font drops the installed one, unless it is set too.
    let drop_local =
        (changes.contains_key("font") || changes.contains_key("postscript")) && !changes.contains_key("local_font");
    let mut cur = serde_json::to_value(&e.indicator).map_err(|err| EngineError::internal(err.to_string()))?;
    let Value::Object(fields) = &mut cur else {
        return Err(EngineError::internal("indicator is not an object"));
    };
    if drop_local {
        fields.insert("local_font".into(), Value::Null);
    }
    for (k, v) in changes {
        // (Every field is read; an unknown one is an error here.)
        let _ = super::param(p, k);
        if !fields.contains_key(k) {
            return Err(EngineError::bad_params(format!("unknown indicator field {k:?}")));
        }
        // A font by name (V3) sets the number, the PostScript flag and the
        // installed font together.
        if k == "font" && v.is_string() {
            use super::shape::FontChoice;
            let (n, ps, local) = match super::shape::font_param(p, k)? {
                Some(FontChoice::Font(rustfig_model::TextFont::PostScript(n))) => (n, true, None),
                Some(FontChoice::Font(rustfig_model::TextFont::Latex(n))) => (n, false, None),
                Some(FontChoice::Installed(name, n)) => (n, true, Some(name)),
                _ => continue,
            };
            fields.insert("font".into(), json!(n));
            fields.insert("postscript".into(), json!(ps));
            fields.insert("local_font".into(), json!(local));
            continue;
        }
        // Colors by the figure's names too (serde alone knows only the
        // built-in ones).
        let v = if matches!(k.as_str(), "pen_color" | "fill_color") {
            let c = super::shape::color_param(e, p, k)?.unwrap_or_default();
            serde_json::to_value(c).map_err(|err| EngineError::internal(err.to_string()))?
        } else {
            v.clone()
        };
        fields.insert(k.clone(), v);
    }
    let mut ind: Indicator =
        serde_json::from_value(cur).map_err(|err| EngineError::bad_params(format!("bad indicator value: {err}")))?;
    // The indicator's ranges are xfig's (resources.h, w_indpanel.c); an
    // object may hold more (read from a figure, set through its panel).
    ind.thickness = ind.thickness.min(rustfig_model::LineWidth::whole(500));
    ind.depth = ind.depth.clamp(0, rustfig_model::MAX_DEPTH);
    ind.area_fill = ind.area_fill.clamp(-1, 62);
    ind.sides = ind.sides.clamp(3, 1000);
    ind.dimline.sanitize();
    ind.text_box_margin = if ind.text_box_margin.is_finite() {
        ind.text_box_margin.clamp(0.0, 10_000.0)
    } else {
        60.0
    };
    // The Arrow Size panel takes 0.1 to 10000 (zero would be 1, as in xfig).
    let unit = rustfig_geom::FIG_PER_STYLE_UNIT;
    let fix = |v: f64, default: f64| if v.is_finite() { v.clamp(0.1, 10_000.0) } else { default };
    ind.arrow_mult = (
        fix(ind.arrow_mult.0, 1.0),
        fix(ind.arrow_mult.1, 4.8),
        fix(ind.arrow_mult.2, 8.0),
    );
    ind.arrow.thickness = fix(ind.arrow.thickness, 1.0);
    ind.arrow.width = fix(ind.arrow.width / unit, 4.0) * unit;
    ind.arrow.height = fix(ind.arrow.height / unit, 8.0) * unit;
    ind.num_copies = ind.num_copies.clamp(1, 99);
    ind.num_x_copies = ind.num_x_copies.min(99);
    ind.num_y_copies = ind.num_y_copies.min(99);
    if !ind.font_size.is_finite() {
        ind.font_size = 12.0;
    }
    ind.font_size = ind.font_size.clamp(1.0, 500.0);
    if !ind.text_angle.is_finite() {
        ind.text_angle = 0.0;
    }
    if !ind.rotate_angle.is_finite() {
        ind.rotate_angle = 90.0;
    }
    if !ind.style_val.is_finite() {
        ind.style_val = 4.0;
    }
    if !ind.tangent_length.is_finite() {
        ind.tangent_length = 1.0;
    }
    ind.tangent_length = ind.tangent_length.clamp(0.0, crate::cmd::tangent::MAX_LENGTH);
    if !ind.fillet_radius.is_finite() {
        ind.fillet_radius = 0.25;
    }
    ind.fillet_radius = ind.fillet_radius.clamp(0.0, crate::cmd::fillet::MAX_RADIUS);
    if !ind.mark_size.is_finite() || ind.mark_size <= 0.0 {
        ind.mark_size = 0.05;
    }
    ind.mark_size = ind.mark_size.min(crate::cmd::mark::MAX_SIZE);
    if !ind.brace_tip.is_finite() {
        ind.brace_tip = 50.0;
    }
    ind.brace_tip = ind.brace_tip.clamp(0.0, 100.0);
    if !ind.axes_angle.is_finite() {
        ind.axes_angle = 225.0;
    }
    ind.axes_angle = ind.axes_angle.rem_euclid(360.0);
    if !ind.axes_ticks.is_finite() {
        ind.axes_ticks = 0.0;
    }
    ind.axes_ticks = ind.axes_ticks.clamp(0.0, crate::cmd::axes::MAX_TICK_SPACING);
    if !ind.offset_distance.is_finite() || ind.offset_distance <= 0.0 {
        ind.offset_distance = 0.25;
    }
    ind.offset_distance = ind.offset_distance.min(crate::cmd::offset::MAX_DISTANCE);
    if !ind.array_angle.is_finite() || ind.array_angle.abs() < 1e-6 {
        ind.array_angle = 360.0;
    }
    ind.array_angle = ind.array_angle.clamp(-360.0, 360.0);
    if !ind.dot_gap.is_finite() {
        ind.dot_gap = 3.0;
    }
    // The rest within what a figure can hold (an object drawn with an
    // out-of-range value was clamped only when written).
    ind.font = ind.font.clamp(-1, 34);
    ind.style_val = ind.style_val.clamp(0.0, 1000.0);
    ind.dot_gap = ind.dot_gap.clamp(0.0, 1000.0);
    ind.text_angle %= 360.0;
    ind.rotate_angle %= 360.0;
    ind.box_radius = ind.box_radius.clamp(0, 1000);
    ind.text_step = if ind.text_step.is_finite() {
        ind.text_step.clamp(0.0, 1000.0)
    } else {
        1.0
    };
    e.indicator = ind;
    Ok(json!({}))
}

fn set_update_flag(e: &mut Engine, p: &Value) -> CmdResult {
    let name = super::param(p, "attr")
        .and_then(Value::as_str)
        .ok_or_else(|| EngineError::bad_params("attr must be an update flag name"))?;
    let flag =
        UpdateFlag::from_name(name).ok_or_else(|| EngineError::bad_params(format!("unknown update flag {name:?}")))?;
    let on = match super::param(p, "on") {
        None | Some(Value::Null) => !e.indicator.updates(flag),
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(EngineError::bad_params("on must be true or false")),
    };
    e.indicator.set_update_flag(flag, on);
    Ok(json!({"attr": flag.name(), "on": on}))
}

fn update_flags(e: &mut Engine, p: &Value) -> CmdResult {
    match super::param(p, "all") {
        Some(Value::Bool(true)) => {
            e.indicator.update_off.clear();
            e.set_status("Update commands are now ENABLED for all buttons");
        }
        Some(Value::Bool(false)) => {
            e.indicator.update_off = UpdateFlag::ALL.into_iter().collect();
            e.set_status("Update commands will be IGNORED for all buttons");
        }
        Some(Value::String(s)) if s == "toggle" => {
            e.indicator.update_off = UpdateFlag::ALL
                .into_iter()
                .filter(|f| e.indicator.updates(*f))
                .collect();
            e.set_status("Update command status TOGGLED for all buttons");
        }
        _ => return Err(EngineError::bad_params("all must be true, false or \"toggle\"")),
    }
    let on: Vec<String> = UpdateFlag::ALL
        .into_iter()
        .filter(|f| e.indicator.updates(*f))
        .map(UpdateFlag::name)
        .collect();
    Ok(json!({"on": on}))
}
