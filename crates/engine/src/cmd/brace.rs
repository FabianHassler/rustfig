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
use rustfig_model::{Arc, Object, ObjectKind, PolyKind, Polyline};
use serde_json::Value;

/// Kappa: the control distance of a quarter circle by one cubic, per radius.
const KAPPA: f64 = 0.552_284_749_8;
/// Points per cubic piece of a curly brace.
const STEPS: usize = 12;
/// The longest span or depth accepted, in Fig units (about 80 inches).
const MAX_LEN: f64 = 100_000.0;

/// The three braces, one per mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BraceKind {
    Curly,
    Square,
    Round,
}

impl BraceKind {
    pub fn name(self) -> &'static str {
        match self {
            BraceKind::Curly => "curly",
            BraceKind::Square => "square",
            BraceKind::Round => "round",
        }
    }

    pub fn from_name(s: &str) -> Option<BraceKind> {
        [BraceKind::Curly, BraceKind::Square, BraceKind::Round]
            .into_iter()
            .find(|k| k.name() == s)
    }
}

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

/// The geometry of a brace, or None when the span or the depth is too
/// small.
pub enum BraceShape {
    Line(Vec<Point>),
    /// An arc through three points.
    Arc([Point; 3]),
}

/// The brace from `a` to `b` reaching `depth` (signed, see the module).
/// `tip` is the curly brace's tip position along the span, 0 to 1.
pub fn brace_shape(kind: BraceKind, a: Point, b: Point, depth: f64, tip: f64) -> Option<BraceShape> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if !(len.is_finite() && depth.is_finite())
        || len < 2.0
        || depth.abs() < 1.0
        || len > MAX_LEN
        || depth.abs() > MAX_LEN
    {
        return None;
    }
    let u = Point::new(dx / len, dy / len);
    // Right of the way from a to b on the page (y grows downwards).
    let n = Point::new(-u.y, u.x);
    let at = |s: f64, h: f64| Point::new(a.x + u.x * s + n.x * h, a.y + u.y * s + n.y * h);
    match kind {
        BraceKind::Square => Some(BraceShape::Line(rounded(vec![a, at(0.0, depth), at(len, depth), b]))),
        BraceKind::Round => Some(BraceShape::Arc([a, at(len / 2.0, depth), b])),
        BraceKind::Curly => {
            let t = if tip.is_finite() { tip.clamp(0.0, 1.0) } else { 0.5 } * len;
            let d = depth;
            let h = d / 2.0;
            // The curls' radius along the span: at most the half depth and
            // half of the shorter side of the tip.
            let r = (h.abs()).min(t / 2.0).min((len - t) / 2.0);
            if r < 0.5 {
                return None;
            }
            let k = KAPPA;
            let hk = h * k;
            let rk = r * k;
            // Each cubic as (start, control 1, control 2, end), in (s, h)
            // coordinates along and across the span.
            let cubics = [
                // From a: up to the half depth.
                [(0.0, 0.0), (0.0, hk), (r - rk, h), (r, h)],
                // Toward the tip.
                [(t - r, h), (t - r + rk, h), (t, d - hk), (t, d)],
                // From the tip back to the half depth.
                [(t, d), (t, d - hk), (t + r - rk, h), (t + r, h)],
                // Down to b.
                [(len - r, h), (len - r + rk, h), (len, hk), (len, 0.0)],
            ];
            let mut pts = Vec::with_capacity(4 * STEPS + 4);
            for c in cubics {
                let [p0, p1, p2, p3] = c.map(|(s, h)| at(s, h));
                // Each piece from its start: the straight runs between them
                // begin there (repeats go in `rounded`).
                for i in 0..=STEPS {
                    let s = i as f64 / STEPS as f64;
                    let m = 1.0 - s;
                    let w = [m * m * m, 3.0 * m * m * s, 3.0 * m * s * s, s * s * s];
                    pts.push(Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    ));
                }
            }
            Some(BraceShape::Line(rounded(pts)))
        }
    }
}

/// Whole Fig units, as the file stores them, without repeated points.
fn rounded(pts: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        let p = Point::new(p.x.round(), p.y.round());
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    out
}

/// The brace as an object in `style` (no fill).
pub fn brace_object(
    style: rustfig_model::Style,
    kind: BraceKind,
    a: Point,
    b: Point,
    depth: f64,
    tip: f64,
) -> Option<Object> {
    let mut style = style;
    style.area_fill = -1;
    match brace_shape(kind, a, b, depth, tip)? {
        BraceShape::Line(pts) if pts.len() >= 2 => Some(Object::new(ObjectKind::Polyline(Polyline::new(
            PolyKind::Polyline,
            style,
            pts,
        )))),
        BraceShape::Line(_) => None,
        BraceShape::Arc([p1, p2, p3]) => {
            let r = |p: Point| Point::new(p.x.round(), p.y.round());
            Arc::through(style, r(p1), r(p2), r(p3), false).map(|a| Object::new(ObjectKind::Arc(a)))
        }
    }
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
