//! Annotations (V16, Fig 4's `mark`, `brace` and `axes`): objects that keep
//! what defines them. The definition rides in the extras of the object that
//! draws it (decided by the owner 2026-12-30): a circle for a dot or an open
//! circle, a group for a cross, a polyline or arc for a brace, a group for
//! axes. Everything that handles those objects keeps working; the Fig 4
//! writer writes the definition when rebuilding it gives what is drawn, the
//! reader rebuilds the drawing from it. A transform that keeps shapes
//! (move, rotate, flip, uniform scale) carries the definition along; any
//! other drops it, and the drawing stays.

use crate::{
    Arrow, Compound, Ellipse, EllipseKind, Justify, LineKind, Object, ObjectKind, PolyKind, Polyline, Style, Text,
};
use rustfig_geom::{Affine, Point};
use serde::{Deserialize, Serialize};

/// Fig units per point of text size.
const FIG_PER_POINT: f64 = 1200.0 / 72.0;
/// Fig's full saturation of the fill color.
const FULL_FILL: i32 = 20;
/// Kappa: the control distance of a quarter circle by one cubic, per radius.
const KAPPA: f64 = 0.552_284_749_8;
/// Points per cubic piece of a curly brace.
const STEPS: usize = 12;
/// The longest span or height of a brace, in Fig units (about 80 inches).
const MAX_BRACE: f64 = 100_000.0;
/// Drawn and rebuilt geometry may differ this much (Fig units) and still
/// count as the same.
const SAME: f64 = 1.0;

/// Mark mode's three marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkKind {
    /// A dot filled in the pen color.
    Dot,
    /// A circle filled white, covering the lines it sits on.
    Circle,
    /// Two strokes crossing at 45 degrees, grouped.
    Cross,
}

impl MarkKind {
    pub const ALL: [MarkKind; 3] = [MarkKind::Dot, MarkKind::Circle, MarkKind::Cross];

    pub fn name(self) -> &'static str {
        match self {
            MarkKind::Dot => "dot",
            MarkKind::Circle => "circle",
            MarkKind::Cross => "cross",
        }
    }

    pub fn from_name(s: &str) -> Option<MarkKind> {
        MarkKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// Brace mode's three braces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BraceKind {
    Curly,
    Square,
    Round,
}

impl BraceKind {
    pub const ALL: [BraceKind; 3] = [BraceKind::Curly, BraceKind::Square, BraceKind::Round];

    pub fn name(self) -> &'static str {
        match self {
            BraceKind::Curly => "curly",
            BraceKind::Square => "square",
            BraceKind::Round => "round",
        }
    }

    pub fn from_name(s: &str) -> Option<BraceKind> {
        BraceKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// Axes mode's three kinds of axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AxesKind {
    /// x to the right and y up from an origin.
    Corner,
    /// Crossing in the middle of a box.
    Middle,
    /// An oblique x, y to the right and z up.
    #[serde(rename = "3d")]
    ThreeD,
}

impl AxesKind {
    pub const ALL: [AxesKind; 3] = [AxesKind::Corner, AxesKind::Middle, AxesKind::ThreeD];

    pub fn name(self) -> &'static str {
        match self {
            AxesKind::Corner => "corner",
            AxesKind::Middle => "middle",
            AxesKind::ThreeD => "3d",
        }
    }

    pub fn from_name(s: &str) -> Option<AxesKind> {
        AxesKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// One axis: its start and its tip.
pub type Axis = (Point, Point);

/// What defines an annotation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "annotation", rename_all = "lowercase")]
pub enum Annotation {
    /// A mark centered at `at`, `size` wide (Fig units), turned by `angle`
    /// (radians, counter-clockwise on the page; only a cross shows it).
    Mark {
        at: Point,
        kind: MarkKind,
        size: f64,
        angle: f64,
    },
    /// A brace over the span `from`-`to`, reaching `height` from it
    /// (positive: to the right of the way from `from` to `to` on the page);
    /// `tip`: the curly brace's tip along the span, 0 to 1.
    Brace {
        from: Point,
        to: Point,
        height: f64,
        kind: BraceKind,
        tip: f64,
    },
    /// Axis lines with an arrowhead each (or none) and a LaTeX label beyond
    /// each tip, of `label_size` points.
    Axes {
        kind: AxesKind,
        axes: Vec<Axis>,
        labels: Vec<String>,
        label_size: f64,
        arrow: Option<Arrow>,
    },
}

impl Annotation {
    /// The Fig 4 node name.
    pub fn node_name(&self) -> &'static str {
        match self {
            Annotation::Mark { .. } => "mark",
            Annotation::Brace { .. } => "brace",
            Annotation::Axes { .. } => "axes",
        }
    }

    /// The definition after `t`, or None when `t` does not keep shapes (a
    /// shear or an unequal scale).
    pub fn transformed(&self, t: &Affine) -> Option<Annotation> {
        let (s, phi, mirror) = crate::object::similarity(t)?;
        let p = |q: Point| t.apply(q);
        Some(match self {
            Annotation::Mark { at, kind, size, angle } => Annotation::Mark {
                at: p(*at),
                kind: *kind,
                size: size * s,
                // `phi` turns clockwise; a mirror reverses the turn.
                angle: if mirror { -angle } else { angle - phi },
            },
            Annotation::Brace {
                from,
                to,
                height,
                kind,
                tip,
            } => Annotation::Brace {
                from: p(*from),
                to: p(*to),
                height: if mirror { -height * s } else { height * s },
                kind: *kind,
                tip: *tip,
            },
            Annotation::Axes {
                kind,
                axes,
                labels,
                label_size,
                arrow,
            } => Annotation::Axes {
                kind: *kind,
                axes: axes.iter().map(|(a, b)| (p(*a), p(*b))).collect(),
                labels: labels.clone(),
                label_size: *label_size,
                arrow: *arrow,
            },
        })
    }

    /// The drawing: one object, the annotation's definition not attached.
    /// `style`: the line attributes (fills follow the kind); `label`: the
    /// template of the axes' labels (font, color, depth; the text, place and
    /// size come from the definition). None when the definition draws
    /// nothing (no span, no height, an axis without length).
    pub fn build(&self, style: Style, label: &Text) -> Option<Object> {
        let mut style = style;
        style.area_fill = -1;
        match self {
            Annotation::Mark { at, kind, size, angle } => {
                let half = (size / 2.0).max(2.0);
                if !(at.is_finite() && half.is_finite()) {
                    return None;
                }
                style.line = LineKind::Solid;
                match kind {
                    MarkKind::Dot | MarkKind::Circle => {
                        style.fill_color = if *kind == MarkKind::Dot {
                            style.pen_color
                        } else {
                            crate::Color::WHITE
                        };
                        style.area_fill = FULL_FILL;
                        let r = half.round();
                        Some(Object::new(ObjectKind::Ellipse(Ellipse {
                            kind: EllipseKind::CircleRadius,
                            style,
                            direction: 1,
                            angle: 0.0,
                            center: *at,
                            radii: Point::new(r, r),
                            start: *at,
                            end: Point::new(at.x + r, at.y + r),
                        })))
                    }
                    MarkKind::Cross => {
                        let d = (half / std::f64::consts::SQRT_2).round().max(1.0);
                        let turn = Affine::about(Affine::rotate(if angle.is_finite() { *angle } else { 0.0 }), *at);
                        let q = |dx: f64, dy: f64| {
                            let r = turn.apply(Point::new(at.x + dx, at.y + dy));
                            Point::new(r.x.round(), r.y.round())
                        };
                        let stroke = |a: Point, b: Point| {
                            Object::new(ObjectKind::Polyline(Polyline::new(
                                PolyKind::Polyline,
                                style,
                                vec![a, b],
                            )))
                        };
                        let objects = vec![stroke(q(-d, -d), q(d, d)), stroke(q(-d, d), q(d, -d))];
                        Some(Object::new(ObjectKind::Compound(Compound { objects })))
                    }
                }
            }
            Annotation::Brace {
                from,
                to,
                height,
                kind,
                tip,
            } => match brace_shape(*kind, *from, *to, *height, *tip)? {
                BraceShape::Line(pts) if pts.len() >= 2 => Some(Object::new(ObjectKind::Polyline(Polyline::new(
                    PolyKind::Polyline,
                    style,
                    pts,
                )))),
                BraceShape::Line(_) => None,
                BraceShape::Arc([p1, p2, p3]) => {
                    let r = |p: Point| Point::new(p.x.round(), p.y.round());
                    crate::Arc::through(style, r(p1), r(p2), r(p3), false).map(|a| Object::new(ObjectKind::Arc(a)))
                }
            },
            Annotation::Axes {
                axes,
                labels,
                label_size,
                arrow,
                ..
            } => {
                let mut members = Vec::new();
                for (i, &(a, b)) in axes.iter().enumerate() {
                    let len = a.dist(b);
                    if !(len.is_finite() && len >= 1.0) {
                        return None;
                    }
                    let mut line = Polyline::new(PolyKind::Polyline, style, vec![a, b]);
                    line.forward_arrow = *arrow;
                    members.push(Object::new(ObjectKind::Polyline(line)));
                    let Some(text) = labels.get(i).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    // Beyond the tip, the label's middle one text size away.
                    let mut t = label.clone();
                    t.text = text.clone();
                    t.size = if label_size.is_finite() {
                        label_size.clamp(1.0, 2000.0)
                    } else {
                        12.0
                    };
                    let gap = t.size * FIG_PER_POINT;
                    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
                    let center = Point::new(b.x + ux * gap, b.y + uy * gap);
                    t.origin = Point::new(center.x.round(), (center.y + 0.35 * gap).round());
                    t.justify = Justify::Center;
                    t.angle = 0.0;
                    t.height = 0.0;
                    t.length = 0.0;
                    members.push(Object::new(ObjectKind::Text(t)));
                }
                if members.is_empty() {
                    return None;
                }
                Some(Object::new(ObjectKind::Compound(Compound { objects: members })))
            }
        }
    }

    /// The axes' labels and their size as `o` draws them now (they are
    /// edited as texts), so a writer keeps the edits.
    pub fn synced(&self, o: &Object) -> Annotation {
        let mut a = self.clone();
        if let (Annotation::Axes { labels, label_size, .. }, ObjectKind::Compound(c)) = (&mut a, &o.kind) {
            let texts: Vec<&Text> = c
                .objects
                .iter()
                .filter_map(|m| match &m.kind {
                    ObjectKind::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
            let wanted = labels.iter().filter(|s| !s.is_empty()).count();
            if texts.len() == wanted {
                let mut it = texts.iter();
                for l in labels.iter_mut().filter(|s| !s.is_empty()) {
                    if let Some(t) = it.next() {
                        l.clone_from(&t.text);
                    }
                }
                if let Some(t) = texts.first() {
                    *label_size = t.size;
                }
            }
        }
        a
    }

    /// The line attributes and the label template of what `o` draws, as
    /// `build` takes them.
    pub fn parts_of(o: &Object) -> Option<(Style, Option<Text>)> {
        match &o.kind {
            ObjectKind::Compound(c) => {
                let style = c.objects.iter().find_map(|m| m.style().copied())?;
                let label = c.objects.iter().find_map(|m| match &m.kind {
                    ObjectKind::Text(t) => Some(t.clone()),
                    _ => None,
                });
                Some((style, label))
            }
            _ => o.style().copied().map(|s| (s, None)),
        }
    }

    /// Whether `o` draws exactly what this definition builds (after
    /// [`Annotation::synced`]): then a writer may store the definition
    /// alone.
    pub fn matches(&self, o: &Object) -> bool {
        let Some((style, label)) = Annotation::parts_of(o) else {
            return false;
        };
        let label = label.unwrap_or_else(|| default_label(&style));
        match self.build(style, &label) {
            Some(b) => same(&b, o),
            None => false,
        }
    }
}

/// A LaTeX label in the pen color, as the reader makes the axes' labels.
pub fn default_label(style: &Style) -> Text {
    Text {
        justify: Justify::Center,
        color: style.pen_color,
        depth: style.depth,
        pen_style: -1,
        font: 0,
        size: 12.0,
        angle: 0.0,
        flags: crate::text_flags::SPECIAL,
        height: 0.0,
        length: 0.0,
        origin: Point::new(0.0, 0.0),
        text: String::new(),
        local_font: None,
    }
}

fn close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() <= SAME && (a.y - b.y).abs() <= SAME
}

fn close_all(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| close(*p, *q))
}

/// The same drawing: kinds, attributes and geometry within [`SAME`].
fn same(a: &Object, b: &Object) -> bool {
    match (&a.kind, &b.kind) {
        (ObjectKind::Compound(x), ObjectKind::Compound(y)) => {
            x.objects.len() == y.objects.len() && x.objects.iter().zip(&y.objects).all(|(p, q)| same(p, q))
        }
        (ObjectKind::Polyline(x), ObjectKind::Polyline(y)) => {
            x.kind == y.kind
                && x.style == y.style
                && x.forward_arrow == y.forward_arrow
                && x.backward_arrow == y.backward_arrow
                && close_all(&x.points, &y.points)
        }
        (ObjectKind::Ellipse(x), ObjectKind::Ellipse(y)) => {
            // A circle's angle means nothing.
            x.style == y.style
                && close(x.center, y.center)
                && close(x.radii, y.radii)
                && (x.radii.x - x.radii.y).abs() < 1e-6
        }
        (ObjectKind::Arc(x), ObjectKind::Arc(y)) => {
            x.style == y.style
                && x.forward_arrow.is_none()
                && y.forward_arrow.is_none()
                && x.backward_arrow.is_none()
                && y.backward_arrow.is_none()
                && close_all(&x.points, &y.points)
        }
        (ObjectKind::Text(x), ObjectKind::Text(y)) => {
            x.text == y.text
                && close(x.origin, y.origin)
                && x.color == y.color
                && x.font == y.font
                && x.flags == y.flags
                && (x.size - y.size).abs() < 1e-6
                && x.justify == y.justify
                && x.angle.abs() < 1e-9
                && y.angle.abs() < 1e-9
        }
        _ => false,
    }
}

/// A brace's geometry.
pub enum BraceShape {
    Line(Vec<Point>),
    /// An arc through three points.
    Arc([Point; 3]),
}

/// The brace from `a` to `b` reaching `height` (signed: positive to the
/// right of the way from `a` to `b` on the page). `tip` is the curly
/// brace's tip position along the span, 0 to 1. None when the span or the
/// height is too small or too large. Until the Bézier object the curly
/// brace is a polyline through its four cubics, finely divided.
pub fn brace_shape(kind: BraceKind, a: Point, b: Point, height: f64, tip: f64) -> Option<BraceShape> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    let d = height;
    if !(len.is_finite() && d.is_finite()) || len < 2.0 || d.abs() < 1.0 || len > MAX_BRACE || d.abs() > MAX_BRACE {
        return None;
    }
    let u = Point::new(dx / len, dy / len);
    // Right of the way from a to b on the page (y grows downwards).
    let n = Point::new(-u.y, u.x);
    let at = |s: f64, h: f64| Point::new(a.x + u.x * s + n.x * h, a.y + u.y * s + n.y * h);
    match kind {
        BraceKind::Square => Some(BraceShape::Line(rounded(vec![a, at(0.0, d), at(len, d), b]))),
        BraceKind::Round => Some(BraceShape::Arc([a, at(len / 2.0, d), b])),
        BraceKind::Curly => {
            let t = if tip.is_finite() { tip.clamp(0.0, 1.0) } else { 0.5 } * len;
            let h = d / 2.0;
            // The curls' radius along the span: at most the half height and
            // half of the shorter side of the tip.
            let r = h.abs().min(t / 2.0).min((len - t) / 2.0);
            if r < 0.5 {
                return None;
            }
            let (hk, rk) = (h * KAPPA, r * KAPPA);
            // Each cubic as (start, control 1, control 2, end), in (s, h)
            // coordinates along and across the span.
            let cubics = [
                [(0.0, 0.0), (0.0, hk), (r - rk, h), (r, h)],
                [(t - r, h), (t - r + rk, h), (t, d - hk), (t, d)],
                [(t, d), (t, d - hk), (t + r - rk, h), (t + r, h)],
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

/// The annotation's drawing with its definition attached.
pub fn annotated(a: Annotation, style: Style, label: &Text) -> Option<Object> {
    let mut o = a.build(style, label)?;
    o.extras_mut().annotation = Some(a);
    Some(o)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn style() -> Style {
        Style::default()
    }

    #[test]
    fn a_mark_survives_a_turn_and_a_move() {
        let a = Annotation::Mark {
            at: Point::new(600.0, 600.0),
            kind: MarkKind::Cross,
            size: 120.0,
            angle: 0.0,
        };
        let mut o = annotated(a, style(), &default_label(&style())).unwrap();
        let t = Affine::about(Affine::rotate(0.3), Point::new(100.0, 50.0)).then(&Affine::translate(40.0, -70.0));
        o.transform(&t, false);
        let a2 = o.extras.as_ref().unwrap().annotation.clone().unwrap();
        assert!(a2.matches(&o));
        // An unequal scale drops the definition; the drawing stays.
        o.transform(&Affine::scale(2.0, 1.0), false);
        assert!(o.extras.as_ref().and_then(|x| x.annotation.as_ref()).is_none());
        assert!(matches!(o.kind, ObjectKind::Compound(_)));
    }

    #[test]
    fn a_brace_survives_a_flip() {
        let a = Annotation::Brace {
            from: Point::new(0.0, 0.0),
            to: Point::new(2400.0, 0.0),
            height: 300.0,
            kind: BraceKind::Curly,
            tip: 0.3,
        };
        let mut o = annotated(a, style(), &default_label(&style())).unwrap();
        o.transform(&Affine::scale(1.0, -1.0), false);
        let a2 = o.extras.as_ref().unwrap().annotation.clone().unwrap();
        assert!(a2.matches(&o), "{a2:?}");
    }

    #[test]
    fn an_edited_drawing_no_longer_matches() {
        let a = Annotation::Axes {
            kind: AxesKind::Corner,
            axes: vec![(Point::new(0.0, 0.0), Point::new(1200.0, 0.0))],
            labels: vec!["$x$".into()],
            label_size: 12.0,
            arrow: None,
        };
        let mut o = annotated(a.clone(), style(), &default_label(&style())).unwrap();
        assert!(a.matches(&o));
        // A label edited as text: synced, it still matches.
        if let ObjectKind::Compound(c) = &mut o.kind {
            if let ObjectKind::Text(t) = &mut c.objects[1].kind {
                t.text = "$t$".into();
            }
        }
        assert!(!a.matches(&o));
        assert!(a.synced(&o).matches(&o));
        // A line moved inside the group: no longer the axes.
        if let ObjectKind::Compound(c) = &mut o.kind {
            c.objects[0].translate(10.0, 0.0);
        }
        assert!(!a.synced(&o).matches(&o));
    }
}
