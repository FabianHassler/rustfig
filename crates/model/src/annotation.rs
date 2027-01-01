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

/// Connect mode's three links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Straight,
    /// Orthogonal, leaving from the side facing the other end.
    Elbow,
    /// A curve leaving each end away from its object.
    Curved,
}

impl LinkKind {
    pub const ALL: [LinkKind; 3] = [LinkKind::Straight, LinkKind::Elbow, LinkKind::Curved];

    pub fn name(self) -> &'static str {
        match self {
            LinkKind::Straight => "straight",
            LinkKind::Elbow => "elbow",
            LinkKind::Curved => "curved",
        }
    }

    pub fn from_name(s: &str) -> Option<LinkKind> {
        LinkKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// One end of a link.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkEnd {
    /// On a top-level object: on its outline toward the other end, or, with
    /// `at`, fixed at that point given as fractions of its box (0,0 the
    /// top left corner, 1,1 the bottom right).
    Object { id: crate::ObjectId, at: Option<Point> },
    /// A free end.
    Free(Point),
}

impl LinkEnd {
    pub fn object(&self) -> Option<crate::ObjectId> {
        match self {
            LinkEnd::Object { id, .. } => Some(*id),
            LinkEnd::Free(_) => None,
        }
    }
}

/// One axis: its start and its tip.
pub type Axis = (Point, Point);

/// Ticks along schematic axes: one every `spacing` Fig units from where the
/// axes start (crossing axes: from their crossing), numbered 1, 2, 3 ...
/// (and -1, -2 ... behind the crossing) when `numbers`. Placed by the tick
/// engine Plot uses ([`crate::ticks`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AxesTicks {
    pub spacing: f64,
    pub numbers: bool,
}

/// The shortest tick spacing, in Fig units (about 0.4 mm).
pub const MIN_TICK_SPACING: f64 = 20.0;
/// Half a tick mark's length, in Fig units (each side of the axis).
const TICK_HALF: f64 = 45.0;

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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ticks: Option<AxesTicks>,
    },
    /// A line from one object (or free point) to another, rerouted when
    /// they move; its arrows and attributes are the line's own. Drawn by a
    /// polyline that [`route_link`] computes from the figure.
    Link { from: LinkEnd, to: LinkEnd, kind: LinkKind },
}

impl Annotation {
    /// The Fig 4 node name.
    pub fn node_name(&self) -> &'static str {
        match self {
            Annotation::Mark { .. } => "mark",
            Annotation::Brace { .. } => "brace",
            Annotation::Axes { .. } => "axes",
            Annotation::Link { .. } => "link",
        }
    }

    /// The definition after `t`, or None when `t` does not keep shapes (a
    /// shear or an unequal scale).
    pub fn transformed(&self, t: &Affine) -> Option<Annotation> {
        if let Annotation::Link { from, to, kind } = self {
            // Free ends go along; object ends follow their objects.
            let end = |e: &LinkEnd| match e {
                LinkEnd::Free(p) => LinkEnd::Free(t.apply(*p)),
                other => *other,
            };
            return Some(Annotation::Link {
                from: end(from),
                to: end(to),
                kind: *kind,
            });
        }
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
                ticks,
            } => Annotation::Axes {
                kind: *kind,
                axes: axes.iter().map(|(a, b)| (p(*a), p(*b))).collect(),
                labels: labels.clone(),
                label_size: *label_size,
                arrow: *arrow,
                ticks: ticks.map(|t| AxesTicks {
                    spacing: t.spacing * s,
                    ..t
                }),
            },
            Annotation::Link { .. } => self.clone(),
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
                kind,
                axes,
                labels,
                label_size,
                arrow,
                ticks,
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
                if let Some(t) = ticks {
                    let size = if label_size.is_finite() {
                        label_size.clamp(1.0, 2000.0)
                    } else {
                        12.0
                    };
                    let marks = axes_ticks(*kind, axes, t, arrow.as_ref(), style, label, size);
                    if !marks.is_empty() {
                        members.push(Object::new(ObjectKind::Compound(Compound { objects: marks })));
                    }
                }
                Some(Object::new(ObjectKind::Compound(Compound { objects: members })))
            }
            // Routed with the figure: `route_link`.
            Annotation::Link { .. } => None,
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

/// The tick marks and numbers of schematic axes, in the axes' line style
/// and the label template: a short stroke across each axis at every
/// multiple of the spacing from the origin (not at the origin, not under
/// the arrowhead), its number on the side below or left of the axis.
fn axes_ticks(
    kind: AxesKind,
    axes: &[Axis],
    t: &AxesTicks,
    arrow: Option<&Arrow>,
    style: Style,
    label: &Text,
    size: f64,
) -> Vec<Object> {
    use crate::ticks::{latex_number, number_width_em, ticks, TickSpec};
    let mut out = Vec::new();
    if !(t.spacing.is_finite() && t.spacing >= MIN_TICK_SPACING) {
        return out;
    }
    let spec = TickSpec {
        manual: true,
        step: Some(1.0),
        numbers: t.numbers,
        ..TickSpec::default()
    };
    let em = size * FIG_PER_POINT;
    let r = |p: Point| Point::new(p.x.round(), p.y.round());
    // The numbers placed so far (middle, half width, half height): one
    // that would overlap them is left out (near crossing axes).
    let mut placed: Vec<(Point, f64, f64)> = Vec::new();
    for &(a, b) in axes {
        let len = a.dist(b);
        if !(len.is_finite() && len >= 1.0) {
            continue;
        }
        let u = Point::new((b.x - a.x) / len, (b.y - a.y) / len);
        // Crossing axes count from the middle; the others from the start.
        let origin = match kind {
            AxesKind::Middle => Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
            AxesKind::Corner | AxesKind::ThreeD => a,
        };
        let along = |p: Point| ((p.x - origin.x) * u.x + (p.y - origin.y) * u.y) / t.spacing;
        let (lo, hi) = (along(a), along(b));
        // The tip under the arrowhead stays clear.
        let clear = arrow.map_or(0.0, |h| h.height.max(0.0)) / t.spacing;
        let Ok(list) = ticks(lo, hi - clear, false, &spec) else {
            continue;
        };
        // The numbers' side: below, or left of an upright axis.
        let mut n = Point::new(-u.y, u.x);
        if n.y - n.x < 0.0 {
            n = Point::new(-n.x, -n.y);
        }
        for tk in list.iter().filter(|tk| tk.at.abs() > 1e-9) {
            let c = Point::new(origin.x + u.x * tk.at * t.spacing, origin.y + u.y * tk.at * t.spacing);
            let (p, q) = (
                Point::new(c.x + n.x * TICK_HALF, c.y + n.y * TICK_HALF),
                Point::new(c.x - n.x * TICK_HALF, c.y - n.y * TICK_HALF),
            );
            out.push(Object::new(ObjectKind::Polyline(Polyline::new(
                PolyKind::Polyline,
                style,
                vec![r(p), r(q)],
            ))));
            let Some(l) = &tk.label else { continue };
            // The number's middle beyond the tick by half its extent.
            let (w, h) = (number_width_em(l, true) * em, 0.7 * em);
            let d = TICK_HALF + 0.3 * em + (n.x.abs() * w + n.y.abs() * h) / 2.0;
            let mid = Point::new(c.x + n.x * d, c.y + n.y * d);
            if placed
                .iter()
                .any(|(m, hw, hh)| (m.x - mid.x).abs() < hw + w / 2.0 && (m.y - mid.y).abs() < hh + h / 2.0)
            {
                continue;
            }
            placed.push((mid, w / 2.0, h / 2.0));
            let mut txt = label.clone();
            txt.text = latex_number(l);
            txt.size = size;
            txt.origin = r(Point::new(mid.x, mid.y + 0.35 * em));
            txt.justify = Justify::Center;
            txt.angle = 0.0;
            txt.height = 0.0;
            txt.length = 0.0;
            out.push(Object::new(ObjectKind::Text(txt)));
        }
    }
    out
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
        wrap: None,
        wrapped_lines: 0,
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

/// The longest route accepted: a link to an object farther away than this
/// (Fig units) is not drawn.
const MAX_LINK: f64 = 10_000_000.0;
/// Points per curved link.
const CURVE_STEPS: usize = 24;

/// Where an end stands before it is moved onto its object's outline: the
/// fixed point, the object's center, or the free point. None for an object
/// that is not in the figure.
fn end_ref(doc: &crate::Document, e: &LinkEnd) -> Option<(Point, Option<rustfig_geom::Rect>, bool)> {
    match e {
        LinkEnd::Free(p) => Some((*p, None, true)),
        LinkEnd::Object { id, at } => {
            let o = doc.get(*id)?;
            let b = o.geometry_bbox();
            if !(b.min.is_finite() && b.max.is_finite()) {
                return None;
            }
            match at {
                Some(f) => Some((
                    Point::new(b.min.x + f.x * (b.max.x - b.min.x), b.min.y + f.y * (b.max.y - b.min.y)),
                    Some(b),
                    true,
                )),
                None => Some((
                    Point::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0),
                    Some(b),
                    false,
                )),
            }
        }
    }
}

/// The point where the way from `from` (inside the object) toward `to`
/// leaves the object's outline: the crossing nearest to `to`; the box's
/// edge for texts and groups; `from` when nothing is crossed.
fn leave(o: &Object, from: Point, to: Point) -> Point {
    let mut paths: Vec<(Vec<Point>, bool)> = crate::flatten_object(o)
        .into_iter()
        .map(|f| (f.pts, f.closed))
        .collect();
    if paths.is_empty() {
        let b = o.geometry_bbox();
        paths.push((b.corners().to_vec(), true));
    }
    let d = Point::new(to.x - from.x, to.y - from.y);
    let mut best: Option<f64> = None;
    for (pts, closed) in &paths {
        let n = pts.len();
        let segs = if *closed { n } else { n.saturating_sub(1) };
        for i in 0..segs {
            let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n.max(1))) else {
                continue;
            };
            let e = Point::new(b.x - a.x, b.y - a.y);
            let den = d.x * e.y - d.y * e.x;
            if den.abs() < 1e-12 {
                continue;
            }
            let w = Point::new(a.x - from.x, a.y - from.y);
            let t = (w.x * e.y - w.y * e.x) / den;
            let u = (w.x * d.y - w.y * d.x) / den;
            if (0.0..=1.0).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) && best.is_none_or(|b| t > b) {
                best = Some(t);
            }
        }
    }
    match best {
        Some(t) => Point::new(from.x + d.x * t, from.y + d.y * t),
        None => from,
    }
}

/// The polyline that draws a link in `doc`, or None when an end's object is
/// not in the figure (or the ends coincide).
pub fn route_link(doc: &crate::Document, from: &LinkEnd, to: &LinkEnd, kind: LinkKind) -> Option<Vec<Point>> {
    let (a, _, a_fixed) = end_ref(doc, from)?;
    let (b, _, b_fixed) = end_ref(doc, to)?;
    if a.dist(b) > MAX_LINK {
        return None;
    }
    // An end on an object's outline, leaving toward `toward`.
    let on = |e: &LinkEnd, r: Point, fixed: bool, toward: Point| -> Point {
        match e {
            LinkEnd::Object { id, .. } if !fixed => doc.get(*id).map_or(r, |o| leave(o, r, toward)),
            _ => r,
        }
    };
    let pts = match kind {
        LinkKind::Straight => vec![on(from, a, a_fixed, b), on(to, b, b_fixed, a)],
        LinkKind::Elbow => {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            if dx.abs() >= dy.abs() {
                // Leaving sideways, turning at the middle.
                let p0 = on(from, a, a_fixed, Point::new(b.x, a.y));
                let p1 = on(to, b, b_fixed, Point::new(a.x, b.y));
                let mx = ((p0.x + p1.x) / 2.0).round();
                vec![p0, Point::new(mx, p0.y), Point::new(mx, p1.y), p1]
            } else {
                let p0 = on(from, a, a_fixed, Point::new(a.x, b.y));
                let p1 = on(to, b, b_fixed, Point::new(b.x, a.y));
                let my = ((p0.y + p1.y) / 2.0).round();
                vec![p0, Point::new(p0.x, my), Point::new(p1.x, my), p1]
            }
        }
        LinkKind::Curved => {
            let p0 = on(from, a, a_fixed, b);
            let p3 = on(to, b, b_fixed, a);
            let len = p0.dist(p3);
            // Away from each object: along the way from its center to the
            // end (toward the other end for a free or fixed end).
            let away = |p: Point, c: Point, other: Point| {
                let (vx, vy) = if p.dist(c) > 1.0 {
                    (p.x - c.x, p.y - c.y)
                } else {
                    (other.x - p.x, other.y - p.y)
                };
                let l = vx.hypot(vy).max(1e-9);
                Point::new(p.x + vx / l * len / 3.0, p.y + vy / l * len / 3.0)
            };
            let p1 = away(p0, a, p3);
            let p2 = away(p3, b, p0);
            (0..=CURVE_STEPS)
                .map(|i| {
                    let s = i as f64 / CURVE_STEPS as f64;
                    let m = 1.0 - s;
                    let w = [m * m * m, 3.0 * m * m * s, 3.0 * m * s * s, s * s * s];
                    Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    )
                })
                .collect()
        }
    };
    let pts = rounded(pts);
    (pts.len() >= 2).then_some(pts)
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
            ticks: None,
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
