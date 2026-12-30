//! Schematic axes (V16, Axes mode; RustFig's own): up to three axis lines,
//! each from its start to its tip, with an arrowhead at the tip and a LaTeX
//! label (`$x$`, `$y$`, `$z$`) beyond it, glued into one compound. For
//! diagrams, not data: plots have their own axes (Plot mode).

use super::{opt_bool, opt_num, param, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Point, FIG_PER_CM, FIG_PER_INCH};
use rustfig_model::annotation::{annotated, default_label, Annotation, AxesTicks, MIN_TICK_SPACING};
use rustfig_model::{Object, Units};
use serde_json::Value;

/// The most axes in one call.
const MAX_AXES: usize = 3;
/// The longest label accepted, in characters.
const MAX_LABEL: usize = 200;
/// The widest tick spacing, in inches or cm.
pub const MAX_TICK_SPACING: f64 = 10.0;
/// The default labels, one per axis.
pub const LABELS: [&str; 3] = ["$x$", "$y$", "$z$"];

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "shape.axes",
        label: "Add axes",
        menu: "",
        shortcut: "",
        params: "{\"axes\": [[x1, y1, x2, y2], ...] (1 to 3 axis lines, each from its start to its tip, Fig units), \"labels\"?: [string, ...] (one per axis, LaTeX texts placed beyond the tips; default \"$x$\", \"$y$\", \"$z$\"; an empty string: no label), \"arrows\"?: bool (arrowheads at the tips; default the indicator's axes_arrows), \"kind\"?: corner|middle|3d (what made them, kept in the file; default corner), \"ticks\"?: tick spacing in inches or cm as the units box shows, 0 to 10, 0: no ticks (default the indicator's axes_ticks), \"numbers\"?: bool (number the ticks 1, 2, 3 ...; default the indicator's axes_numbers)} + style (line, thickness, pen_color, depth); the labels take the indicator's font size  — schematic axes glued into a compound; Axes mode's buttons. Returns {\"id\"}",
        mutates: true,
        enabled: super::always,
        run: axes,
    }]
}

pub use rustfig_model::annotation::{AxesKind, Axis};

/// The axes as a compound with their definition, in the engine's current
/// attributes (the labels: LaTeX texts of the indicator's size, in the pen
/// color), or None when an axis has no length.
pub(crate) fn axes_object(
    e: &Engine,
    style: rustfig_model::Style,
    kind: AxesKind,
    axes: &[Axis],
    labels: &[String],
    arrows: bool,
    ticks: Option<AxesTicks>,
) -> Option<Object> {
    // LaTeX texts in the LaTeX default font and the pen color, as a reader
    // rebuilds them.
    let mut label = default_label(&style);
    label.size = e.indicator.font_size.clamp(1.0, 2000.0);
    let def = Annotation::Axes {
        kind,
        axes: axes.iter().map(|(a, b)| (round(*a), round(*b))).collect(),
        labels: labels.to_vec(),
        label_size: label.size,
        arrow: arrows.then(|| e.indicator.arrow_value()),
        ticks,
    };
    annotated(def, style, &label)
}

/// Ticks every `spacing` inches or cm (as the figure's units), or None for
/// a spacing of 0.
pub(crate) fn ticks_of(e: &Engine, spacing: f64, numbers: bool) -> Option<AxesTicks> {
    let per_unit = match e.doc().settings.units {
        Units::Inches => FIG_PER_INCH,
        Units::Metric => FIG_PER_CM,
    };
    let spacing = spacing * per_unit;
    (spacing.is_finite() && spacing > 0.0).then(|| AxesTicks {
        spacing: spacing.max(MIN_TICK_SPACING).round(),
        numbers,
    })
}

fn round(p: Point) -> Point {
    Point::new(p.x.round(), p.y.round())
}

fn axes(e: &mut Engine, p: &Value) -> CmdResult {
    let bad = EngineError::bad_params;
    let list = param(p, "axes")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("axes must be a list of [x1, y1, x2, y2]"))?;
    if list.is_empty() || list.len() > MAX_AXES {
        return Err(EngineError::bad_params(format!("axes must have 1 to {MAX_AXES} lines")));
    }
    let mut axes = Vec::with_capacity(list.len());
    for v in list {
        let n: Vec<f64> = v
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        let [x1, y1, x2, y2] = n.as_slice() else {
            return Err(bad("each axis is [x1, y1, x2, y2]"));
        };
        let (a, b) = (Point::new(*x1, *y1), Point::new(*x2, *y2));
        if !(a.is_finite() && b.is_finite()) || a.dist(b) < 1.0 || a.dist(b) > 1.0e6 {
            return Err(bad("an axis needs a length of 1 to 1000000 Fig units"));
        }
        axes.push((a, b));
    }
    let labels: Vec<String> = match param(p, "labels").filter(|v| !v.is_null()) {
        None => LABELS.iter().map(|s| (*s).to_string()).collect(),
        Some(v) => {
            let a = v.as_array().ok_or_else(|| bad("labels must be a list of strings"))?;
            a.iter()
                .map(|s| {
                    s.as_str()
                        .filter(|s| s.chars().count() <= MAX_LABEL)
                        .map(str::to_string)
                        .ok_or_else(|| {
                            EngineError::bad_params(format!("each label is a string of at most {MAX_LABEL} characters"))
                        })
                })
                .collect::<Result<_, _>>()?
        }
    };
    let mut labels = labels;
    labels.truncate(axes.len());
    let arrows = opt_bool(p, "arrows")?.unwrap_or(e.indicator.axes_arrows);
    let kind = match super::opt_str(p, "kind")? {
        None => AxesKind::Corner,
        Some(k) => AxesKind::from_name(k).ok_or_else(|| EngineError::bad_params(format!("unknown axes kind {k:?}")))?,
    };
    let spacing = match opt_num(p, "ticks")? {
        Some(v) if v.is_finite() && (0.0..=MAX_TICK_SPACING).contains(&v) => v,
        Some(_) => {
            return Err(EngineError::bad_params(format!(
                "ticks is a spacing from 0 to {MAX_TICK_SPACING}"
            )))
        }
        None => e.indicator.axes_ticks,
    };
    let numbers = opt_bool(p, "numbers")?.unwrap_or(e.indicator.axes_numbers);
    let ticks = ticks_of(e, spacing, numbers);
    let style = super::shape::style_from(e, p)?;
    let o = axes_object(e, style, kind, &axes, &labels, arrows, ticks).ok_or_else(|| bad("an axis has no length"))?;
    super::shape::added(e, o)
}

/// The points Axes mode takes for `kind`: the origin and one more, the
/// box's two corners, or the origin and the x, y and z tips.
pub fn points_for(kind: AxesKind) -> usize {
    match kind {
        AxesKind::Corner | AxesKind::Middle => 2,
        AxesKind::ThreeD => 4,
    }
}

/// The axes for the points placed (and the pointer as the last one), those
/// without length left out. `angle`: the oblique x axis in 3D, degrees
/// counter-clockwise from the right.
pub fn axes_for(kind: AxesKind, pts: &[Point], angle: f64) -> Vec<Axis> {
    let mut out = Vec::new();
    let mut push = |a: Point, b: Point| {
        if a.dist(b) >= 1.0 {
            out.push((a, b));
        }
    };
    match (kind, pts) {
        (AxesKind::Corner, [o, p, ..]) => {
            push(*o, Point::new(p.x, o.y));
            push(*o, Point::new(o.x, p.y));
        }
        (AxesKind::Middle, [a, b, ..]) => {
            let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
            let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            push(Point::new(x0, cy), Point::new(x1, cy));
            push(Point::new(cx, y1), Point::new(cx, y0));
        }
        (AxesKind::ThreeD, [o, rest @ ..]) => {
            let a = if angle.is_finite() { angle } else { 225.0 }.to_radians();
            // The page's y grows downwards.
            let d = Point::new(a.cos(), -a.sin());
            if let Some(px) = rest.first() {
                let l = ((px.x - o.x) * d.x + (px.y - o.y) * d.y).max(0.0);
                push(*o, Point::new((o.x + d.x * l).round(), (o.y + d.y * l).round()));
            }
            if let Some(py) = rest.get(1) {
                push(*o, Point::new(py.x, o.y));
            }
            if let Some(pz) = rest.get(2) {
                push(*o, Point::new(o.x, pz.y));
            }
        }
        _ => {}
    }
    out
}
