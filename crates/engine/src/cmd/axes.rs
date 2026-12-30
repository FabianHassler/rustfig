//! Schematic axes (V16, Axes mode; RustFig's own): up to three axis lines,
//! each from its start to its tip, with an arrowhead at the tip and a LaTeX
//! label (`$x$`, `$y$`, `$z$`) beyond it, glued into one compound. For
//! diagrams, not data: plots have their own axes (Plot mode).

use super::{opt_bool, param, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::{Compound, Justify, Object, ObjectKind, PolyKind, Polyline};
use serde_json::{json, Value};

/// The most axes in one call.
const MAX_AXES: usize = 3;
/// The longest label accepted, in characters.
const MAX_LABEL: usize = 200;
/// Fig units per point of text size.
const FIG_PER_POINT: f64 = 1200.0 / 72.0;
/// The default labels, one per axis.
pub const LABELS: [&str; 3] = ["$x$", "$y$", "$z$"];

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "shape.axes",
        label: "Add axes",
        menu: "",
        shortcut: "",
        params: "{\"axes\": [[x1, y1, x2, y2], ...] (1 to 3 axis lines, each from its start to its tip, Fig units), \"labels\"?: [string, ...] (one per axis, LaTeX texts placed beyond the tips; default \"$x$\", \"$y$\", \"$z$\"; an empty string: no label), \"arrows\"?: bool (arrowheads at the tips; default the indicator's axes_arrows)} + style (line, thickness, pen_color, depth); the labels take the indicator's font size  — schematic axes glued into a compound; Axes mode's buttons. Returns {\"id\"}",
        mutates: true,
        enabled: super::always,
        run: axes,
    }]
}

/// One axis: its start and tip.
pub type Axis = (Point, Point);

/// The axes as a compound in the engine's current attributes, or None when
/// an axis has no length.
pub(crate) fn axes_object(
    e: &Engine,
    style: rustfig_model::Style,
    axes: &[Axis],
    labels: &[String],
    arrows: bool,
) -> Option<Object> {
    let mut style = style;
    style.area_fill = -1;
    let arrow = arrows.then(|| e.indicator.arrow_value());
    let mut members = Vec::new();
    for (i, &(a, b)) in axes.iter().enumerate() {
        let len = a.dist(b);
        if !(len.is_finite() && len >= 1.0) {
            return None;
        }
        let mut line = Polyline::new(PolyKind::Polyline, style, vec![a, b]);
        line.forward_arrow = arrow;
        members.push(Object::new(ObjectKind::Polyline(line)));
        let Some(label) = labels.get(i).filter(|s| !s.is_empty()) else {
            continue;
        };
        // Beyond the tip, the label's middle one text size away.
        let mut t = super::shape::make_text(e, Point::new(0.0, 0.0), label.clone());
        let size = t.size * FIG_PER_POINT;
        let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
        let center = Point::new(b.x + ux * size, b.y + uy * size);
        t.origin = Point::new(center.x.round(), (center.y + 0.35 * size).round());
        t.justify = Justify::Center;
        t.angle = 0.0;
        // A LaTeX text in the LaTeX default font.
        super::shape::latex_text(&mut t, true, &json!({})).ok()?;
        members.push(Object::new(ObjectKind::Text(t)));
    }
    if members.is_empty() {
        return None;
    }
    Some(Object::new(ObjectKind::Compound(Compound { objects: members })))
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
    let arrows = opt_bool(p, "arrows")?.unwrap_or(e.indicator.axes_arrows);
    let style = super::shape::style_from(e, p)?;
    let o = axes_object(e, style, &axes, &labels, arrows).ok_or_else(|| bad("an axis has no length"))?;
    super::shape::added(e, o)
}

/// The three kinds of axes, one per mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxesKind {
    /// x to the right and y up from an origin (left button).
    Plain,
    /// Crossing in the middle of a box (middle button).
    Cross,
    /// An oblique x, y to the right and z up (right button).
    ThreeD,
}

impl AxesKind {
    /// The points the mode takes: the origin and one more, the box's two
    /// corners, or the origin and the x, y and z tips.
    pub fn points(self) -> usize {
        match self {
            AxesKind::Plain | AxesKind::Cross => 2,
            AxesKind::ThreeD => 4,
        }
    }

    /// The axes for the points placed (and the pointer as the last one),
    /// those without length left out. `angle`: the oblique x axis in 3D,
    /// degrees counter-clockwise from the right.
    pub fn axes(self, pts: &[Point], angle: f64) -> Vec<Axis> {
        let mut out = Vec::new();
        let mut push = |a: Point, b: Point| {
            if a.dist(b) >= 1.0 {
                out.push((a, b));
            }
        };
        match (self, pts) {
            (AxesKind::Plain, [o, p, ..]) => {
                push(*o, Point::new(p.x, o.y));
                push(*o, Point::new(o.x, p.y));
            }
            (AxesKind::Cross, [a, b, ..]) => {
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
}
