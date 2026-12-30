//! Braces (V16, Brace mode; RustFig's own): a curly brace, a square
//! bracket or a round bracket over the span from one point to another,
//! reaching `height` away from it. The far part (the curly brace's tip, the
//! bracket's back) lies on the side of positive height: to the right of the
//! way from the first point to the second, as seen on the page (below a
//! span drawn left to right).
//!
//! Until the Bézier object (V16 step 7) the curly brace is a polyline
//! through its cubic curves, flattened finely; the square bracket is a
//! polyline, the round one an arc.

use super::{num, opt_num, opt_str, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::annotation::{annotated, default_label, Annotation};
use rustfig_model::Object;
use serde_json::Value;

pub use rustfig_model::annotation::BraceKind;

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "shape.brace",
        label: "Add brace",
        menu: "",
        shortcut: "",
        params: "{\"x1\", \"y1\", \"x2\", \"y2\": the span's ends, \"height\": how far it reaches from the span, Fig units (positive: the tip or back lies to the right of the way from 1 to 2 on the page, below a span drawn left to right; negative: the other side), \"kind\"?: curly|square|round (default curly), \"tip\"?: the curly brace's tip along the span in percent (0-100, default the indicator's brace_tip)} + style (line, thickness, pen_color, depth)  — a curly brace (a fine polyline until the Bézier object comes), a square bracket (a polyline) or a round bracket (an arc); Brace mode's left, middle and right buttons. Returns {\"id\"}",
        mutates: true,
        enabled: super::always,
        run: brace,
    }]
}

/// The brace as an object in `style` with its definition attached, or
/// None when the span or the height is too small (or too large).
pub fn brace_object(
    style: rustfig_model::Style,
    kind: BraceKind,
    a: Point,
    b: Point,
    height: f64,
    tip: f64,
) -> Option<Object> {
    let def = Annotation::Brace {
        from: Point::new(a.x.round(), a.y.round()),
        to: Point::new(b.x.round(), b.y.round()),
        height: height.round(),
        kind,
        tip,
    };
    annotated(def, style, &default_label(&style))
}

fn brace(e: &mut Engine, p: &Value) -> CmdResult {
    let a = Point::new(num(p, "x1")?, num(p, "y1")?);
    let b = Point::new(num(p, "x2")?, num(p, "y2")?);
    let depth = num(p, "height")?;
    let kind = match opt_str(p, "kind")? {
        None => BraceKind::Curly,
        Some(s) => {
            BraceKind::from_name(s).ok_or_else(|| EngineError::bad_params(format!("unknown brace kind {s:?}")))?
        }
    };
    let tip = match opt_num(p, "tip")? {
        Some(t) if (0.0..=100.0).contains(&t) => t,
        Some(_) => return Err(EngineError::bad_params("tip must be 0 to 100")),
        None => e.indicator.brace_tip.clamp(0.0, 100.0),
    } / 100.0;
    let style = super::shape::style_from(e, p)?;
    let o = brace_object(style, kind, a, b, depth, tip)
        .ok_or_else(|| EngineError::bad_params("the span or the depth is too small (or too large) for a brace"))?;
    super::shape::added(e, o)
}
