//! Marks (V16, Mark mode; RustFig's own): a vertex dot, an open circle or a
//! cross placed at a point. The size is the indicator's Mark Size (inches
//! or cm, as the units box shows), the whole width of the mark. A mark is a
//! plain object: it does not follow what it was placed on.

use super::{num, opt_num, opt_str, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Point, FIG_PER_CM, FIG_PER_INCH};
use rustfig_model::{Color, Compound, EllipseKind, LineKind, Object, ObjectKind, PolyKind, Polyline, Units};
use serde_json::Value;

/// The largest mark accepted, in inches or cm.
pub(crate) const MAX_SIZE: f64 = 10.0;
/// The smallest mark in Fig units (a smaller circle would vanish on save).
const MIN_FIG: f64 = 4.0;
/// Fig's full saturation of the fill color.
const FULL_FILL: i32 = 20;

/// The three marks, one per mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    /// A filled dot in the pen color (left).
    Dot,
    /// A circle filled white, covering the lines it sits on (middle).
    Circle,
    /// Two crossing strokes at 45 degrees (right), grouped.
    Cross,
}

impl MarkKind {
    pub fn name(self) -> &'static str {
        match self {
            MarkKind::Dot => "dot",
            MarkKind::Circle => "circle",
            MarkKind::Cross => "cross",
        }
    }

    pub fn from_name(s: &str) -> Option<MarkKind> {
        [MarkKind::Dot, MarkKind::Circle, MarkKind::Cross]
            .into_iter()
            .find(|k| k.name() == s)
    }
}

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "shape.mark",
        label: "Add mark",
        menu: "",
        shortcut: "",
        params: "{\"x\", \"y\", \"kind\"?: dot|circle|cross (default dot), \"size\"?: its whole width in inches or cm as the units box shows (default: the indicator's mark_size)} + style (thickness, pen_color, depth)  — a dot filled in the pen color, a circle filled white, or a cross of two strokes (a compound), centered on (x, y); Mark mode's left, middle and right buttons. Returns {\"id\"}",
        mutates: true,
        enabled: super::always,
        run: mark,
    }]
}

fn mark(e: &mut Engine, p: &Value) -> CmdResult {
    let at = Point::new(num(p, "x")?, num(p, "y")?);
    if !at.is_finite() {
        return Err(EngineError::bad_params("x and y must be finite"));
    }
    let kind = match opt_str(p, "kind")? {
        None => MarkKind::Dot,
        Some(s) => MarkKind::from_name(s).ok_or_else(|| EngineError::bad_params(format!("unknown mark kind {s:?}")))?,
    };
    let size = match opt_num(p, "size")? {
        Some(s) if s > 0.0 && s <= MAX_SIZE => s,
        Some(_) => {
            return Err(EngineError::bad_params(format!(
                "size must be above 0 and at most {MAX_SIZE}"
            )))
        }
        None => e.indicator.mark_size.clamp(0.0, MAX_SIZE),
    };
    let per_unit = match e.doc().settings.units {
        Units::Inches => FIG_PER_INCH,
        Units::Metric => FIG_PER_CM,
    };
    let half = (size * per_unit / 2.0).max(MIN_FIG / 2.0);
    let mut style = super::shape::style_from(e, p)?;
    style.line = LineKind::Solid;
    let o = match kind {
        MarkKind::Dot | MarkKind::Circle => {
            style.fill_color = if kind == MarkKind::Dot {
                style.pen_color
            } else {
                Color::WHITE
            };
            style.area_fill = FULL_FILL;
            super::shape::make_ellipse(style, at, half.round(), half.round(), 0.0, EllipseKind::CircleRadius)
        }
        MarkKind::Cross => {
            style.area_fill = -1;
            let d = (half / std::f64::consts::SQRT_2).round().max(1.0);
            let stroke = |a: Point, b: Point| {
                Object::new(ObjectKind::Polyline(Polyline::new(
                    PolyKind::Polyline,
                    style,
                    vec![a, b],
                )))
            };
            let (x, y) = (at.x.round(), at.y.round());
            let objects = vec![
                stroke(Point::new(x - d, y - d), Point::new(x + d, y + d)),
                stroke(Point::new(x - d, y + d), Point::new(x + d, y - d)),
            ];
            Object::new(ObjectKind::Compound(Compound { objects }))
        }
    };
    super::shape::added(e, o)
}
