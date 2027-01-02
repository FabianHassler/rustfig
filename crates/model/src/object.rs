//! Drawing objects and their attributes.
//
// Ported in parts from xfig src/u_redraw.c and src/f_save.c (object type
// order) (xfig license, see LICENSE-xfig).

use crate::Color;
use rustfig_geom::{arc_from_three_points, Affine, Point, Rect};
use serde::{Deserialize, Serialize};
use std::sync::Arc as Shared;

pub use rustfig_base::image::RasterImage;
pub use rustfig_base::style::{CapStyle, JoinStyle, Justify, LineKind};

/// Stable identity of an object within a document session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

/// A line width in 1/80 inch (xfig's unit), kept in tenths: Fig 4 stores
/// one decimal (V3). Serialized as the number of 1/80 inch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LineWidth(i32);

impl LineWidth {
    /// No line.
    pub const ZERO: LineWidth = LineWidth(0);
    /// 1/80 inch, the default.
    pub const ONE: LineWidth = LineWidth(10);
    /// The widest line a figure holds: 10000/80 inch.
    pub const MAX: LineWidth = LineWidth(100_000);

    /// `v` in 1/80 inch, rounded to a tenth and kept between 0 and
    /// [`Self::MAX`]; not finite is 0.
    pub fn from_units(v: f64) -> LineWidth {
        if !v.is_finite() {
            return LineWidth::ZERO;
        }
        LineWidth((v * 10.0).round().clamp(0.0, f64::from(Self::MAX.0)) as i32)
    }

    /// `n` whole 1/80 inch (Fig 3.2's integer widths), clamped as [`Self::from_units`].
    pub fn whole(n: i32) -> LineWidth {
        LineWidth(n.clamp(0, Self::MAX.0 / 10).saturating_mul(10))
    }

    /// The width in 1/80 inch.
    pub fn units(self) -> f64 {
        f64::from(self.0) / 10.0
    }

    /// The width in tenths of 1/80 inch.
    pub fn tenths(self) -> i32 {
        self.0
    }

    /// The nearest whole 1/80 inch (halves round up), for Fig 3.2.
    pub fn rounded(self) -> i32 {
        (self.0 + 5) / 10
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Display for LineWidth {
    /// `1`, `1.5`: whole widths without a decimal.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 % 10 == 0 {
            write!(f, "{}", self.0 / 10)
        } else {
            write!(f, "{}.{}", self.0 / 10, self.0 % 10)
        }
    }
}

impl Serialize for LineWidth {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0 % 10 == 0 {
            s.serialize_i32(self.0 / 10)
        } else {
            s.serialize_f64(self.units())
        }
    }
}

impl<'de> Deserialize<'de> for LineWidth {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(LineWidth::from_units(f64::deserialize(d)?))
    }
}

/// Graphic attributes shared by ellipses, polylines, splines and arcs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub line: LineKind,
    /// Line width in 1/80 inch, in tenths.
    pub thickness: LineWidth,
    pub pen_color: Color,
    pub fill_color: Color,
    /// 0 or more, larger is further back (Fig 3.2: 0–999).
    pub depth: i32,
    pub pen_style: i32,
    /// -1 no fill, 0–40 shades/tints, 41–62 patterns.
    pub area_fill: i32,
    /// Dash length / dot gap in 1/80 inch.
    pub style_val: f64,
    pub cap: CapStyle,
    pub join: JoinStyle,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            line: LineKind::Solid,
            thickness: LineWidth::ONE,
            pen_color: Color::BLACK,
            fill_color: Color::WHITE,
            depth: 50,
            pen_style: -1,
            area_fill: -1,
            style_val: 0.0,
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
        }
    }
}

impl Style {
    pub fn is_filled(&self) -> bool {
        self.area_fill >= 0
    }
}

/// The deepest object depth. Fig 4 has no upper limit (V3); this cap
/// keeps depth arithmetic within `i32`. Fig 3.2 files hold 0–999.
pub const MAX_DEPTH: i32 = 1_000_000_000;

/// An arrowhead specification.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Arrow {
    /// 0 stick, 1 triangle, 2 indented, 3 pointed, 4+ extended shapes.
    pub kind: i32,
    /// 0 hollow (white), 1 filled with pen color.
    pub style: i32,
    /// Outline thickness in 1/80 inch.
    pub thickness: f64,
    /// Width in Fig units.
    pub width: f64,
    /// Length in Fig units.
    pub height: f64,
}

impl Default for Arrow {
    fn default() -> Self {
        Arrow {
            kind: 1,
            style: 1,
            thickness: 1.0,
            width: 60.0,
            height: 120.0,
        }
    }
}

/// Ellipse sub-types (how it was entered).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EllipseKind {
    EllipseRadii,
    EllipseDiameter,
    CircleRadius,
    CircleDiameter,
}

impl EllipseKind {
    pub fn from_fig(v: i32) -> EllipseKind {
        match v {
            2 => EllipseKind::EllipseDiameter,
            3 => EllipseKind::CircleRadius,
            4 => EllipseKind::CircleDiameter,
            _ => EllipseKind::EllipseRadii,
        }
    }
    pub fn to_fig(self) -> i32 {
        match self {
            EllipseKind::EllipseRadii => 1,
            EllipseKind::EllipseDiameter => 2,
            EllipseKind::CircleRadius => 3,
            EllipseKind::CircleDiameter => 4,
        }
    }
    pub fn is_circle(self) -> bool {
        matches!(self, EllipseKind::CircleRadius | EllipseKind::CircleDiameter)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ellipse {
    pub kind: EllipseKind,
    pub style: Style,
    pub direction: i32,
    /// Angle of the x axis, radians counter-clockwise.
    pub angle: f64,
    pub center: Point,
    pub radii: Point,
    pub start: Point,
    pub end: Point,
}

/// Polyline sub-types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolyKind {
    Polyline,
    Box,
    Polygon,
    ArcBox,
    Picture,
}

impl PolyKind {
    pub fn from_fig(v: i32) -> PolyKind {
        match v {
            2 => PolyKind::Box,
            3 => PolyKind::Polygon,
            4 => PolyKind::ArcBox,
            5 => PolyKind::Picture,
            _ => PolyKind::Polyline,
        }
    }
    pub fn to_fig(self) -> i32 {
        match self {
            PolyKind::Polyline => 1,
            PolyKind::Box => 2,
            PolyKind::Polygon => 3,
            PolyKind::ArcBox => 4,
            PolyKind::Picture => 5,
        }
    }
    pub fn is_closed(self) -> bool {
        !matches!(self, PolyKind::Polyline)
    }
    /// Box-like kinds whose points form an axis-aligned rectangle.
    pub fn is_rect(self) -> bool {
        matches!(self, PolyKind::Box | PolyKind::ArcBox | PolyKind::Picture)
    }
}

/// An imported picture inside a picture polyline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub flipped: bool,
    pub file: String,
    /// Decoded pixels, if the file could be loaded. Not saved.
    #[serde(skip)]
    pub image: Option<Shared<RasterImage>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polyline {
    pub kind: PolyKind,
    pub style: Style,
    /// Corner radius of arc-boxes in 1/80 inch; -1 for lines that have none.
    pub radius: i32,
    pub forward_arrow: Option<Arrow>,
    pub backward_arrow: Option<Arrow>,
    /// Vertices. Closed kinds do not repeat the first point.
    pub points: Vec<Point>,
    pub picture: Option<Picture>,
}

impl Polyline {
    pub fn new(kind: PolyKind, style: Style, points: Vec<Point>) -> Polyline {
        Polyline {
            kind,
            style,
            // xfig: -1 for everything but arc-boxes (`u_create.c`).
            radius: -1,
            forward_arrow: None,
            backward_arrow: None,
            points,
            picture: None,
        }
    }

    /// A box from two opposite corners.
    pub fn rect(style: Style, a: Point, b: Point) -> Polyline {
        let r = Rect::new(a, b);
        Polyline::new(PolyKind::Box, style, r.corners().to_vec())
    }

    /// A box or rounded box's frame (V16, tilted boxes): see [`BoxFrame`].
    /// `None` for other kinds and for four points that are no rectangle.
    pub fn box_frame(&self) -> Option<BoxFrame> {
        if !matches!(self.kind, PolyKind::Box | PolyKind::ArcBox) {
            return None;
        }
        BoxFrame::of(&self.points)
    }

    /// A box or rounded box turned away from the axes (V16): Fig 3.2 and
    /// fig2dev cannot hold it as a box.
    pub fn is_tilted_box(&self) -> bool {
        self.box_frame().is_some_and(|f| f.angle != 0.0)
    }

    /// The outline as drawn: a rounded box's corners rounded (turned with
    /// the box), else the points.
    pub fn outline(&self) -> Vec<Point> {
        if self.kind != PolyKind::ArcBox {
            return self.points.clone();
        }
        let radius = f64::from(self.radius.max(0)) * rustfig_geom::FIG_PER_STYLE_UNIT;
        match self.box_frame() {
            Some(f) if f.angle != 0.0 => {
                let local = Rect::new(Point::new(-f.half_w, -f.half_h), Point::new(f.half_w, f.half_h));
                rustfig_geom::flatten_round_rect(&local, radius)
                    .into_iter()
                    .map(|p| f.at(p.x, p.y))
                    .collect()
            }
            _ => rustfig_geom::flatten_round_rect(&Rect::from_points(self.points.iter().copied()), radius),
        }
    }
}

/// Where a (possibly tilted) box lies (V16): its center, half sizes along
/// its own axes, and the angle of its x axis, counter-clockwise on screen
/// in radians, within (−45°, 45°]; 0 for a box along the axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxFrame {
    pub center: Point,
    pub half_w: f64,
    pub half_h: f64,
    pub angle: f64,
}

impl BoxFrame {
    /// Below this (radians) a box counts as along the axes.
    const FLAT: f64 = 1e-7;

    /// The frame of four corners in order round a rectangle.
    pub fn of(pts: &[Point]) -> Option<BoxFrame> {
        let [p0, p1, p2, p3] = pts else { return None };
        let center = Point::new((p0.x + p2.x) / 2.0, (p0.y + p2.y) / 2.0);
        let e = *p1 - *p0;
        if !(e.x.is_finite() && e.y.is_finite()) {
            return None;
        }
        // A rectangle: the diagonals share a middle and have one length.
        let d = (p0.dist(*p2) - p1.dist(*p3)).abs();
        let m = center.dist(Point::new((p1.x + p3.x) / 2.0, (p1.y + p3.y) / 2.0));
        let size = p0.dist(*p2);
        if size.is_nan() || size <= 0.0 || d > 1e-6 * size + 1e-6 || m > 1e-6 * size + 1e-6 {
            return None;
        }
        let q = std::f64::consts::FRAC_PI_2;
        let mut angle = if e.len() > 0.0 { (-e.y).atan2(e.x) } else { 0.0 };
        // Reduce to (−45°, 45°]: the box is the same a quarter turn on.
        angle -= q * (angle / q).round();
        if angle <= -q / 2.0 {
            angle += q;
        }
        if angle.abs() < Self::FLAT {
            angle = 0.0;
        }
        let (ex, ey) = Self::axes(angle);
        let half = |axis: Point| {
            [p0, p1, p2, p3]
                .iter()
                .map(|p| (**p - center).dot(axis).abs())
                .fold(0.0, f64::max)
        };
        Some(BoxFrame {
            center,
            half_w: half(ex),
            half_h: half(ey),
            angle,
        })
    }

    /// The box's x axis and y axis (y pointing down the page when flat).
    pub fn axes(angle: f64) -> (Point, Point) {
        let (s, c) = angle.sin_cos();
        (Point::new(c, -s), Point::new(s, c))
    }

    /// The point at (u, v) in the box's own coordinates about its center.
    pub fn at(&self, u: f64, v: f64) -> Point {
        let (ex, ey) = Self::axes(self.angle);
        self.center + ex * u + ey * v
    }

    /// The four corners, in the order of a box drawn corner to corner.
    pub fn corners(&self) -> Vec<Point> {
        let (w, h) = (self.half_w, self.half_h);
        vec![self.at(-w, -h), self.at(w, -h), self.at(w, h), self.at(-w, h)]
    }
}

/// The corners of a box with corner `idx` moved to `pt` and the opposite
/// one kept, the box keeping its angle (Points mode on a box). `None` if
/// the points are no box.
pub fn box_with_corner(pts: &[Point], idx: usize, pt: Point) -> Option<Vec<Point>> {
    let f = BoxFrame::of(pts)?;
    let opp = *pts.get((idx + 2) % 4)?;
    if idx >= 4 {
        return None;
    }
    if f.angle == 0.0 {
        return Some(Rect::new(opp, pt).corners().to_vec());
    }
    let (ex, ey) = BoxFrame::axes(f.angle);
    let d = pt - opp;
    let (u, v) = (d.dot(ex), d.dot(ey));
    let (a, b) = (opp + ex * u, opp + ey * v);
    let mut out = pts.to_vec();
    // The neighbors keep their sides: each goes to the nearer new corner.
    let (n1, n3) = ((idx + 1) % 4, (idx + 3) % 4);
    let near1 = pts.get(n1)?.dist(a) <= pts.get(n1)?.dist(b);
    *out.get_mut(idx)? = pt;
    *out.get_mut(n1)? = if near1 { a } else { b };
    *out.get_mut(n3)? = if near1 { b } else { a };
    Some(out)
}

/// Spline sub-types (the curve model of each point lives in `shapes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplineKind {
    Approximated,
    Interpolated,
    X,
}

impl SplineKind {
    pub fn default_shape(self) -> f64 {
        match self {
            SplineKind::Approximated => 1.0,
            SplineKind::Interpolated => -0.5,
            SplineKind::X => 0.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spline {
    pub kind: SplineKind,
    pub closed: bool,
    pub style: Style,
    pub forward_arrow: Option<Arrow>,
    pub backward_arrow: Option<Arrow>,
    pub points: Vec<Point>,
    /// One shape factor per point, in [-1, 1].
    pub shapes: Vec<f64>,
}

impl Spline {
    pub fn new(kind: SplineKind, closed: bool, style: Style, points: Vec<Point>) -> Spline {
        let n = points.len();
        let mut shapes = vec![kind.default_shape(); n];
        if !closed {
            if let Some(s) = shapes.first_mut() {
                *s = 0.0;
            }
            if let Some(s) = shapes.last_mut() {
                *s = 0.0;
            }
        }
        Spline {
            kind,
            closed,
            style,
            forward_arrow: None,
            backward_arrow: None,
            points,
            shapes,
        }
    }

    pub fn fig_subtype(&self) -> i32 {
        let base = match self.kind {
            SplineKind::Approximated => 0,
            SplineKind::Interpolated => 2,
            SplineKind::X => 4,
        };
        base + i32::from(self.closed)
    }
}

/// Text flag bits.
pub mod text_flags {
    pub const RIGID: i32 = 1;
    pub const SPECIAL: i32 = 2;
    pub const POSTSCRIPT: i32 = 4;
    pub const HIDDEN: i32 = 8;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub justify: Justify,
    pub color: Color,
    pub depth: i32,
    pub pen_style: i32,
    /// Font number; meaning depends on the PostScript flag.
    pub font: i32,
    /// Size in points.
    pub size: f64,
    /// Radians, counter-clockwise.
    pub angle: f64,
    pub flags: i32,
    /// Height in Fig units (ascent of the string).
    pub height: f64,
    /// Length in Fig units (advance width of the longest line).
    pub length: f64,
    /// Baseline anchor; meaning depends on `justify`.
    pub origin: Point,
    pub text: String,
    /// An installed font (F7), `Family Style` as [`local_font_name`] gives
    /// it, drawn instead of the Fig font `font`, which is its nearest Fig
    /// font ([`nearest_ps_font`]). Fig 3.2 keeps it as a comment of the text
    /// ([`local_font_comment`]); xfig and fig2dev ignore that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_font: Option<String>,
    /// Wrapped text (V16, Text mode's right button; Fig 4 `wrap=`): the
    /// width in Fig units the lines break within, at spaces. A font text is
    /// drawn and exported as its lines; a LaTeX text is set in a `\parbox`
    /// of that width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<f64>,
    /// How many lines a wrapped text has, as last measured (with `length`
    /// and `height`); 0 or 1: one.
    #[serde(skip)]
    pub wrapped_lines: u32,
}

/// The prefix of the text comment that carries [`Text::local_font`].
pub const LOCAL_FONT_PREFIX: &str = "rustfig-font:";

/// The comment line (without the `# `) for a local font.
pub fn local_font_comment(name: &str) -> String {
    format!("{LOCAL_FONT_PREFIX} {}", name.replace('\n', " "))
}

/// The local font a comment line names, if it is such a line.
pub fn parse_local_font_comment(line: &str) -> Option<&str> {
    let name = line.trim().strip_prefix(LOCAL_FONT_PREFIX)?.trim();
    (!name.is_empty()).then_some(name)
}

/// The generic kind of a local font, for choosing its nearest Fig font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    Serif,
    Sans,
    Mono,
}

/// The PostScript font number nearest to a local font: serif is Times (0),
/// sans Helvetica (16), mono Courier (12); bold adds 2 and italic 1 (xfig's
/// order Roman, Italic, Bold, Bold Italic).
pub fn nearest_ps_font(kind: FontKind, bold: bool, italic: bool) -> i32 {
    let base = match kind {
        FontKind::Serif => 0,
        FontKind::Sans => 16,
        FontKind::Mono => 12,
    };
    base + if bold { 2 } else { 0 } + i32::from(italic)
}

/// The comments of `o` as the Fig file keeps them: a text's local font
/// first, then the name, then the user's comments.
pub fn comments_for_file(o: &Object) -> Vec<String> {
    let mut v = Vec::with_capacity(o.comments.len() + 2);
    if let ObjectKind::Text(Text {
        local_font: Some(n), ..
    }) = &o.kind
    {
        v.push(local_font_comment(n));
    }
    if let Some(n) = o.name() {
        v.push(crate::name_comment(n));
    }
    v.extend(o.comments.iter().cloned());
    v
}

impl Text {
    pub fn is_postscript(&self) -> bool {
        self.flags & text_flags::POSTSCRIPT != 0
    }
    pub fn is_hidden(&self) -> bool {
        self.flags & text_flags::HIDDEN != 0
    }
    pub fn is_special(&self) -> bool {
        self.flags & text_flags::SPECIAL != 0
    }
    pub fn is_rigid(&self) -> bool {
        self.flags & text_flags::RIGID != 0
    }

    /// The four corners of the text box (baseline-left first), from the
    /// stored `length` and `height`.
    pub fn corners(&self) -> [Point; 4] {
        let l = if self.length.is_finite() {
            self.length.max(0.0)
        } else {
            0.0
        };
        let h = if self.height.is_finite() {
            self.height.max(0.0)
        } else {
            0.0
        };
        let x0 = match self.justify {
            Justify::Left => 0.0,
            Justify::Center => -l / 2.0,
            Justify::Right => -l,
        };
        let rot = Affine::rotate(if self.angle.is_finite() { self.angle } else { 0.0 });
        let lines = self.text.lines().count().max(self.wrapped_lines as usize).max(1) as f64;
        let line_gap = self.size.max(0.0) * rustfig_geom::FIG_PER_POINT * 1.2;
        let descent = h * 0.25 + (lines - 1.0) * line_gap;
        [
            Point::new(x0, descent),
            Point::new(x0 + l, descent),
            Point::new(x0 + l, -h),
            Point::new(x0, -h),
        ]
        .map(|p| self.origin + rot.apply_vec(p))
    }
}

/// Circular arc through three points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arc {
    /// Pie wedge (closed) instead of an open arc.
    pub pie: bool,
    pub style: Style,
    /// Counter-clockwise on screen (Fig direction 1).
    pub ccw: bool,
    pub forward_arrow: Option<Arrow>,
    pub backward_arrow: Option<Arrow>,
    pub center: Point,
    pub points: [Point; 3],
}

impl Arc {
    /// Build an arc through three points; `None` if they are collinear.
    pub fn through(style: Style, p1: Point, p2: Point, p3: Point, pie: bool) -> Option<Arc> {
        let g = arc_from_three_points(p1, p2, p3)?;
        Some(Arc {
            pie,
            style,
            ccw: g.counter_clockwise(),
            forward_arrow: None,
            backward_arrow: None,
            center: g.center,
            points: [p1, p2, p3],
        })
    }

    /// Recompute center and direction from the three points.
    pub fn refit(&mut self) {
        if let Some(g) = arc_from_three_points(self.points[0], self.points[1], self.points[2]) {
            self.center = g.center;
            self.ccw = g.counter_clockwise();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Compound {
    pub objects: Vec<Object>,
}

/// A point of a [`Bezier`] curve: where the curve passes, and the handles
/// that pull it on the way in and on the way out (a corner point has both
/// on the point).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BezierNode {
    pub at: Point,
    pub handle_in: Point,
    pub handle_out: Point,
}

impl BezierNode {
    /// A corner point: no handles.
    pub fn corner(at: Point) -> BezierNode {
        BezierNode {
            at,
            handle_in: at,
            handle_out: at,
        }
    }

    /// A smooth point: the outgoing handle at `out`, the incoming one
    /// opposite it.
    pub fn smooth(at: Point, out: Point) -> BezierNode {
        BezierNode {
            at,
            handle_in: at * 2.0 - out,
            handle_out: out,
        }
    }

    pub fn is_corner(&self) -> bool {
        self.handle_in == self.at && self.handle_out == self.at
    }
}

/// A Bézier curve (V16, Bézier mode; Fig 4 `bezier`): cubic pieces from
/// each point to the next (closed: back to the first), pulled by the
/// handles. RustFig's own: Fig 3.2 and fig2dev's drivers get it as a fine
/// polyline ([`Bezier::to_polyline`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bezier {
    pub style: Style,
    pub nodes: Vec<BezierNode>,
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub forward_arrow: Option<Arrow>,
    #[serde(default)]
    pub backward_arrow: Option<Arrow>,
}

impl Bezier {
    /// The cubic pieces: start, two controls, end.
    pub fn pieces(&self) -> Vec<[Point; 4]> {
        let n = self.nodes.len();
        let count = if self.closed && n > 1 { n } else { n.saturating_sub(1) };
        (0..count)
            .filter_map(|i| {
                let a = self.nodes.get(i)?;
                let b = self.nodes.get((i + 1) % n)?;
                Some([a.at, a.handle_out, b.handle_in, b.at])
            })
            .collect()
    }

    /// The curve as points within `tol` (Fig units); closed ones do not
    /// repeat the first point.
    pub fn flatten(&self, tol: f64) -> Vec<Point> {
        let Some(first) = self.nodes.first() else {
            return Vec::new();
        };
        let mut out = vec![first.at];
        for [p0, c1, c2, p3] in self.pieces() {
            out.extend(rustfig_geom::flatten_cubic(p0, c1, c2, p3, tol));
        }
        if self.closed && out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        out
    }

    /// The polyline (polygon when closed) that stands for it in Fig 3.2
    /// and fig2dev's drivers, with its attributes and arrowheads.
    pub fn to_polyline(&self) -> Polyline {
        let kind = if self.closed {
            PolyKind::Polygon
        } else {
            PolyKind::Polyline
        };
        let mut p = Polyline::new(kind, self.style, self.flatten(rustfig_geom::FLATTEN_TOL));
        if !self.closed {
            p.forward_arrow = self.forward_arrow;
            p.backward_arrow = self.backward_arrow;
        }
        p
    }
}

/// One piece of a [`Path`]: straight segments through `points` (the first
/// point is not repeated at the end of a closed one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subpath {
    pub points: Vec<Point>,
    #[serde(default = "yes")]
    pub closed: bool,
}

fn yes() -> bool {
    true
}

/// An area with holes (V16, Fill region; Fig 4 `path`): several subpaths
/// filled together, by the even-odd rule (or nonzero winding). RustFig's
/// own: Fig 3.2 and fig2dev get one polygon that reaches every subpath
/// through a cut of no width ([`Path::outline`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub style: Style,
    pub subpaths: Vec<Subpath>,
    /// The even-odd fill rule (Fig 4's default); false: nonzero winding.
    #[serde(default = "yes")]
    pub even_odd: bool,
}

impl Path {
    /// The closed subpaths with at least three points: those that bound an
    /// area.
    pub fn areas(&self) -> impl Iterator<Item = &[Point]> {
        self.subpaths
            .iter()
            .filter(|s| s.closed && s.points.len() >= 3)
            .map(|s| s.points.as_slice())
    }

    /// Whether `p` lies in the filled area, by the path's fill rule.
    pub fn contains(&self, p: Point) -> bool {
        if self.even_odd {
            self.areas().filter(|a| rustfig_geom::point_in_polygon(p, a)).count() % 2 == 1
        } else {
            self.areas().map(|a| winding(p, a)).sum::<i32>() != 0
        }
    }

    /// The polygon of [`Path::outline`] with the path's attributes.
    pub fn to_polygon(&self) -> Polyline {
        Polyline::new(PolyKind::Polygon, self.style, self.outline())
    }

    /// One closed outline that covers the same area by either fill rule:
    /// the largest subpath, each other area joined to it by a cut of no
    /// width (there and back along the same segment), turned the opposite
    /// way when it lies inside an odd number of the others (a hole). What
    /// the formats without paths get (Fig 3.2, fig2dev's drivers).
    pub fn outline(&self) -> Vec<Point> {
        let areas: Vec<&[Point]> = self.areas().collect();
        let Some(outer_i) = (0..areas.len()).max_by(|&i, &j| {
            let size = |k: usize| areas.get(k).map_or(0.0, |a| polygon_area(a).abs());
            size(i).total_cmp(&size(j))
        }) else {
            return Vec::new();
        };
        let Some(outer) = areas.get(outer_i) else {
            return Vec::new();
        };
        let mut out: Vec<Point> = oriented(outer, true);
        for (i, a) in areas.iter().enumerate() {
            if i == outer_i {
                continue;
            }
            let Some(first) = a.first().copied() else { continue };
            let depth = areas
                .iter()
                .enumerate()
                .filter(|(j, b)| *j != i && rustfig_geom::point_in_polygon(first, b))
                .count();
            let ring = oriented(a, depth % 2 == 0);
            // The nearest point of the outline so far to the ring's start.
            let Some((k, _)) = out
                .iter()
                .enumerate()
                .map(|(k, q)| (k, (q.x - first.x).powi(2) + (q.y - first.y).powi(2)))
                .min_by(|x, y| x.1.total_cmp(&y.1))
            else {
                continue;
            };
            let Some(at) = out.get(k).copied() else { continue };
            let mut piece = Vec::with_capacity(ring.len() + 2);
            piece.extend(ring.iter().copied());
            if let Some(r0) = ring.first() {
                piece.push(*r0);
            }
            piece.push(at);
            out.splice(k + 1..k + 1, piece);
        }
        out
    }
}

/// Twice the signed area (positive: counter-clockwise with y up, clockwise
/// on the page).
fn polygon_area(pts: &[Point]) -> f64 {
    edges(pts).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

/// The edges of the closed polygon `pts`, the last back to the first.
fn edges(pts: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    pts.iter().copied().zip(pts.iter().copied().cycle().skip(1))
}

/// The points turned so that the signed area is positive (`positive`) or
/// negative.
fn oriented(pts: &[Point], positive: bool) -> Vec<Point> {
    let mut v = pts.to_vec();
    if (polygon_area(pts) > 0.0) != positive {
        v.reverse();
    }
    v
}

/// The winding number of the closed polygon `pts` around `p`.
fn winding(p: Point, pts: &[Point]) -> i32 {
    let mut w = 0;
    for (a, b) in edges(pts) {
        let side = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y {
            if b.y > p.y && side > 0.0 {
                w += 1;
            }
        } else if b.y <= p.y && side < 0.0 {
            w -= 1;
        }
    }
    w
}

/// The kinds of drawing objects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObjectKind {
    Ellipse(Ellipse),
    Polyline(Polyline),
    Spline(Spline),
    Text(Text),
    Arc(Arc),
    Compound(Compound),
    Path(Path),
    Bezier(Bezier),
}

/// A drawing object with its identity and attached comments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    #[serde(default)]
    pub id: ObjectId,
    #[serde(default)]
    pub comments: Vec<String>,
    #[serde(flatten)]
    pub kind: ObjectKind,
    /// What belongs to this object beyond its kind and attributes (V3,
    /// `docs/redesign/extras.md`): its name, style link and unknown 4.x
    /// content. `None` for nearly every object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extras: Option<Box<crate::Extras>>,
}

impl AsRef<Object> for Object {
    fn as_ref(&self) -> &Object {
        self
    }
}

impl Object {
    /// A text's local font (F7), if it has one.
    pub fn local_font(&self) -> Option<&str> {
        match &self.kind {
            ObjectKind::Text(t) => t.local_font.as_deref(),
            _ => None,
        }
    }

    /// Move the comment lines that carry data into their fields (what the
    /// Fig reader does): a text's `rustfig-font:` into [`Text::local_font`],
    /// `rustfig-name:` into the name. Other comments stay.
    pub fn take_data_comments(mut self) -> Object {
        if let ObjectKind::Text(t) = &mut self.kind {
            if let Some(pos) = self.comments.iter().position(|c| parse_local_font_comment(c).is_some()) {
                let line = self.comments.remove(pos);
                t.local_font = parse_local_font_comment(&line).map(str::to_string);
            }
        }
        if let Some(pos) = self
            .comments
            .iter()
            .position(|c| crate::parse_name_comment(c).is_some())
        {
            let line = self.comments.remove(pos);
            // Further name lines are dropped too: one name per object.
            self.comments.retain(|c| crate::parse_name_comment(c).is_none());
            self.set_name(crate::parse_name_comment(&line).map(str::to_string));
        }
        self
    }

    pub fn new(kind: ObjectKind) -> Object {
        Object {
            id: ObjectId(0),
            comments: Vec::new(),
            kind,
            extras: None,
        }
    }

    /// The object's name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.extras.as_ref()?.name.as_deref()
    }

    /// The object this one labels ([`crate::Extras::label_of`]).
    pub fn label_of(&self) -> Option<ObjectId> {
        self.extras.as_ref()?.label_of
    }

    /// Attach the object as a label of `to`, or detach it (`None`).
    pub fn set_label_of(&mut self, to: Option<ObjectId>) {
        if to.is_none() && self.extras.is_none() {
            return;
        }
        self.extras_mut().label_of = to;
        self.drop_empty_extras();
    }

    /// Name the object (`None` or an empty name removes it).
    pub fn set_name(&mut self, name: Option<String>) {
        let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        self.extras_mut().name = name;
        self.drop_empty_extras();
    }

    /// The extras, made when missing.
    pub fn extras_mut(&mut self) -> &mut crate::Extras {
        self.extras.get_or_insert_with(Default::default)
    }

    /// Forget extras that hold nothing (so equal objects compare equal).
    pub fn drop_empty_extras(&mut self) {
        if self.extras.as_ref().is_some_and(|x| x.is_empty()) {
            self.extras = None;
        }
    }

    /// Position of the object's type in xfig's object lists: within a depth
    /// xfig draws arcs, compounds, ellipses, lines, splines, then texts
    /// (one list per type; `u_redraw.c`), and saves them in that order
    /// (`f_save.c`).
    pub fn xfig_type_rank(&self) -> u8 {
        match &self.kind {
            ObjectKind::Arc(_) => 0,
            ObjectKind::Compound(_) => 1,
            ObjectKind::Ellipse(_) => 2,
            ObjectKind::Polyline(_) | ObjectKind::Path(_) => 3,
            ObjectKind::Bezier(_) => 4,
            ObjectKind::Spline(_) => 4,
            ObjectKind::Text(_) => 5,
        }
    }

    /// Short type name ("polyline", "box", "text", ...).
    pub fn type_name(&self) -> &'static str {
        match &self.kind {
            ObjectKind::Ellipse(e) if e.kind.is_circle() => "circle",
            ObjectKind::Ellipse(_) => "ellipse",
            ObjectKind::Polyline(p) => match p.kind {
                PolyKind::Polyline => "polyline",
                PolyKind::Box => "box",
                PolyKind::Polygon => "polygon",
                PolyKind::ArcBox => "arc-box",
                PolyKind::Picture => "picture",
            },
            ObjectKind::Spline(s) if s.closed => "closed spline",
            ObjectKind::Spline(_) => "spline",
            ObjectKind::Text(_) => "text",
            ObjectKind::Arc(_) => "arc",
            ObjectKind::Compound(_) => "compound",
            ObjectKind::Path(_) => "path",
            ObjectKind::Bezier(b) if b.closed => "closed bezier",
            ObjectKind::Bezier(_) => "bezier",
        }
    }

    pub fn style(&self) -> Option<&Style> {
        match &self.kind {
            ObjectKind::Ellipse(e) => Some(&e.style),
            ObjectKind::Polyline(p) => Some(&p.style),
            ObjectKind::Spline(s) => Some(&s.style),
            ObjectKind::Arc(a) => Some(&a.style),
            ObjectKind::Path(p) => Some(&p.style),
            ObjectKind::Bezier(b) => Some(&b.style),
            ObjectKind::Text(_) | ObjectKind::Compound(_) => None,
        }
    }

    pub fn style_mut(&mut self) -> Option<&mut Style> {
        match &mut self.kind {
            ObjectKind::Ellipse(e) => Some(&mut e.style),
            ObjectKind::Polyline(p) => Some(&mut p.style),
            ObjectKind::Spline(s) => Some(&mut s.style),
            ObjectKind::Arc(a) => Some(&mut a.style),
            ObjectKind::Path(p) => Some(&mut p.style),
            ObjectKind::Bezier(b) => Some(&mut b.style),
            ObjectKind::Text(_) | ObjectKind::Compound(_) => None,
        }
    }

    /// Depth (the minimum depth of the children for compounds).
    pub fn depth(&self) -> i32 {
        match &self.kind {
            ObjectKind::Text(t) => t.depth,
            ObjectKind::Compound(c) => c.objects.iter().map(Object::depth).min().unwrap_or(0),
            _ => self.style().map(|s| s.depth).unwrap_or(0),
        }
    }

    /// Calls `f` with the depth of every leaf (the object itself, or a
    /// compound's members at any level).
    pub fn for_each_leaf_depth(&self, f: &mut dyn FnMut(i32)) {
        match &self.kind {
            ObjectKind::Compound(c) => c.objects.iter().for_each(|o| o.for_each_leaf_depth(f)),
            _ => f(self.depth()),
        }
    }

    /// Gives every leaf the depth `f` makes of its own.
    pub fn map_leaf_depths(&mut self, f: &dyn Fn(i32) -> i32) {
        match &mut self.kind {
            ObjectKind::Compound(c) => c.objects.iter_mut().for_each(|o| o.map_leaf_depths(f)),
            _ => {
                let d = f(self.depth());
                self.set_depth(d);
            }
        }
    }

    /// Set the depth (shifting all children of a compound by the same amount).
    pub fn set_depth(&mut self, depth: i32) {
        let depth = depth.clamp(0, MAX_DEPTH);
        match &mut self.kind {
            ObjectKind::Text(t) => t.depth = depth,
            ObjectKind::Compound(c) => {
                let cur = c.objects.iter().map(Object::depth).min().unwrap_or(0);
                let delta = depth - cur;
                for o in &mut c.objects {
                    let d = o.depth() + delta;
                    o.set_depth(d);
                }
            }
            _ => {
                if let Some(s) = self.style_mut() {
                    s.depth = depth;
                }
            }
        }
    }

    /// The arrowheads (forward, backward) of objects that can have them.
    pub fn arrows(&self) -> Option<(Option<Arrow>, Option<Arrow>)> {
        match &self.kind {
            ObjectKind::Polyline(p) if p.kind == PolyKind::Polyline => Some((p.forward_arrow, p.backward_arrow)),
            ObjectKind::Spline(s) if !s.closed => Some((s.forward_arrow, s.backward_arrow)),
            ObjectKind::Arc(a) if !a.pie => Some((a.forward_arrow, a.backward_arrow)),
            ObjectKind::Bezier(b) if !b.closed => Some((b.forward_arrow, b.backward_arrow)),
            _ => None,
        }
    }

    pub fn arrows_mut(&mut self) -> Option<(&mut Option<Arrow>, &mut Option<Arrow>)> {
        match &mut self.kind {
            ObjectKind::Polyline(p) if p.kind == PolyKind::Polyline => {
                Some((&mut p.forward_arrow, &mut p.backward_arrow))
            }
            ObjectKind::Spline(s) if !s.closed => Some((&mut s.forward_arrow, &mut s.backward_arrow)),
            ObjectKind::Arc(a) if !a.pie => Some((&mut a.forward_arrow, &mut a.backward_arrow)),
            ObjectKind::Bezier(b) if !b.closed => Some((&mut b.forward_arrow, &mut b.backward_arrow)),
            _ => None,
        }
    }

    /// Editable vertices, if the object has any.
    pub fn points(&self) -> Option<&[Point]> {
        match &self.kind {
            ObjectKind::Polyline(p) => Some(&p.points),
            ObjectKind::Spline(s) => Some(&s.points),
            ObjectKind::Arc(a) => Some(&a.points),
            _ => None,
        }
    }

    /// A cheap box around the object, line width included: a superset for
    /// pre-filtering picks, not the figure's bounds (those are fig2dev's,
    /// `rustfig_format::bridge::object_bounds`).
    pub fn approx_bbox(&self) -> Rect {
        match &self.kind {
            ObjectKind::Compound(c) => c.objects.iter().fold(Rect::EMPTY, |r, o| r.union(&o.approx_bbox())),
            ObjectKind::Text(t) => Rect::from_points(t.corners()),
            _ => {
                let mut r = Rect::EMPTY;
                for p in crate::flatten_object(self) {
                    for q in p.pts {
                        r.add_point(q);
                    }
                }
                let w = self
                    .style()
                    .map(|s| rustfig_geom::stroke_width(s.thickness.units()) / 2.0)
                    .unwrap_or(0.0);
                r.expand(w)
            }
        }
    }

    /// Bounding box of the geometry only (no line width): what alignment uses.
    pub fn geometry_bbox(&self) -> Rect {
        match &self.kind {
            ObjectKind::Compound(c) => c.objects.iter().fold(Rect::EMPTY, |r, o| r.union(&o.geometry_bbox())),
            ObjectKind::Text(t) => Rect::from_points(t.corners()),
            _ => {
                let mut r = Rect::EMPTY;
                for p in crate::flatten_object(self) {
                    for q in p.pts {
                        r.add_point(q);
                    }
                }
                r
            }
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.transform(&Affine::translate(dx, dy), false);
    }

    /// Apply an affine transform to the geometry. `scale_text` also scales
    /// font sizes of non-rigid texts.
    pub fn transform(&mut self, t: &Affine, scale_text: bool) {
        // An annotation still drawn as its definition builds it is rebuilt
        // from the transformed definition (labels stay upright); one edited
        // away from it, or a transform that does not keep shapes, leaves a
        // plain drawing.
        let link = self
            .extras
            .as_ref()
            .and_then(|x| x.annotation.as_ref())
            .filter(|a| matches!(a, crate::annotation::Annotation::Link { .. }))
            .and_then(|a| a.transformed(t));
        if let Some(link) = link {
            // A link's line moves as drawn; its free ends go along, and the
            // engine reroutes it to its objects afterwards.
            if let Some(x) = self.extras.as_mut() {
                x.annotation = None;
            }
            self.transform(t, scale_text);
            self.extras_mut().annotation = Some(link);
            return;
        }
        if let Some(a) = self.extras.as_mut().and_then(|x| x.annotation.take()) {
            let a = a.synced(self);
            if a.matches(self) {
                if let (Some(moved), Some((style, label))) =
                    (a.transformed(t), crate::annotation::Annotation::parts_of(self))
                {
                    let mut label = label.unwrap_or_else(|| crate::annotation::default_label(&style));
                    if scale_text {
                        let s = t.mean_scale();
                        if s.is_finite() && s > 0.0 {
                            label.size = (label.size * s).clamp(1.0, 2000.0);
                        }
                    }
                    let moved = match moved {
                        crate::annotation::Annotation::Axes {
                            kind,
                            axes,
                            labels,
                            label_size,
                            arrow,
                            ticks,
                        } => {
                            let label_size = if scale_text { label.size } else { label_size };
                            crate::annotation::Annotation::Axes {
                                kind,
                                axes,
                                labels,
                                label_size,
                                arrow,
                                ticks,
                            }
                        }
                        other => other,
                    };
                    if let Some(drawn) = moved.build(style, &label) {
                        self.kind = drawn.kind;
                        self.extras_mut().annotation = Some(moved);
                        return;
                    }
                }
            }
            self.drop_empty_extras();
        }
        let f = |p: &mut Point| *p = t.apply(*p);
        match &mut self.kind {
            ObjectKind::Ellipse(e) if similarity(t).is_some() => {
                // xfig's `flip_ellipse`, `rotate_ellipse` and scale: the radii
                // scale, the angle turns (flip negates it and flips the
                // direction); circles keep their kind (W22-23).
                let Some((s, phi, mirror)) = similarity(t) else {
                    return;
                };
                e.center = t.apply(e.center);
                f(&mut e.start);
                f(&mut e.end);
                e.radii = Point::new(e.radii.x * s, e.radii.y * s);
                if mirror {
                    e.direction ^= 1;
                    e.angle = -e.angle;
                } else if phi != 0.0 {
                    let a = (e.angle - phi).rem_euclid(std::f64::consts::TAU);
                    e.angle = (a * 1024.0).round() / 1024.0;
                }
            }
            ObjectKind::Ellipse(e) => {
                let (rx, ry, angle) = transform_ellipse(t, e.radii.x, e.radii.y, e.angle);
                e.center = t.apply(e.center);
                f(&mut e.start);
                f(&mut e.end);
                e.radii = Point::new(rx, ry);
                e.angle = angle;
                if e.kind.is_circle() && (rx - ry).abs() > 0.5 {
                    e.kind = EllipseKind::EllipseRadii;
                }
                if e.kind.is_circle() {
                    e.angle = 0.0;
                }
            }
            ObjectKind::Polyline(p) => {
                // V16: a box turned by any angle (or mirrored, or scaled
                // evenly) stays a box; stretched askew it becomes a polygon.
                let keeps_box = is_similarity(t) || (preserves_axes(t) && !p.is_tilted_box());
                if p.kind == PolyKind::ArcBox && !keeps_box {
                    p.points = p.outline();
                    p.kind = PolyKind::Polygon;
                }
                if p.kind == PolyKind::Box && !keeps_box {
                    p.kind = PolyKind::Polygon;
                }
                p.points.iter_mut().for_each(f);
                // xfig turns and mirrors the points in place (`flip_line`,
                // `rotate_line`): the first point stays the first (W22-23).
                if p.kind == PolyKind::Picture && preserves_axes(t) && t.is_mirroring() {
                    if let Some(pic) = &mut p.picture {
                        pic.flipped = !pic.flipped;
                    }
                }
            }
            ObjectKind::Spline(s) => s.points.iter_mut().for_each(f),
            ObjectKind::Path(p) => p.subpaths.iter_mut().for_each(|s| s.points.iter_mut().for_each(f)),
            ObjectKind::Bezier(b) => b.nodes.iter_mut().for_each(|n| {
                f(&mut n.at);
                f(&mut n.handle_in);
                f(&mut n.handle_out);
            }),
            ObjectKind::Arc(a) => {
                a.points.iter_mut().for_each(f);
                a.center = t.apply(a.center);
                a.refit();
            }
            ObjectKind::Text(tx) => {
                tx.origin = t.apply(tx.origin);
                let dir = Point::new(tx.angle.cos(), -tx.angle.sin());
                let nd = t.apply_vec(dir);
                let mut angle = (-nd.y).atan2(nd.x);
                if t.is_mirroring() {
                    // Keep text readable: mirror the anchor, not the glyphs.
                    let readable = -tx.angle;
                    if (angle - readable).cos() < 0.0 {
                        angle += std::f64::consts::PI;
                        tx.justify = tx.justify.swapped();
                    }
                }
                if angle.abs() < 1e-9 {
                    angle = 0.0;
                }
                tx.angle = angle.rem_euclid(std::f64::consts::TAU);
                if tx.angle > std::f64::consts::TAU - 1e-9 {
                    tx.angle = 0.0;
                }
                let s = t.mean_scale();
                if scale_text && !tx.is_rigid() && s.is_finite() && s > 0.0 {
                    tx.size = (tx.size * s).clamp(1.0, 2000.0);
                    tx.height *= s;
                    tx.length *= s;
                }
            }
            ObjectKind::Compound(c) => {
                for o in &mut c.objects {
                    o.transform(t, scale_text);
                }
            }
        }
    }

    /// Distance from `p` to the object's outline; 0 inside filled shapes
    /// and inside text boxes.
    pub fn distance(&self, p: Point) -> f64 {
        match &self.kind {
            ObjectKind::Compound(c) => c.objects.iter().map(|o| o.distance(p)).fold(f64::INFINITY, f64::min),
            ObjectKind::Text(t) => {
                let c = t.corners();
                if rustfig_geom::point_in_polygon(p, &c) {
                    0.0
                } else {
                    rustfig_geom::dist_to_polyline(p, &c, true)
                }
            }
            ObjectKind::Polyline(pl) if pl.kind == PolyKind::Picture => {
                if rustfig_geom::point_in_polygon(p, &pl.points) {
                    0.0
                } else {
                    rustfig_geom::dist_to_polyline(p, &pl.points, true)
                }
            }
            ObjectKind::Path(path) if path.style.is_filled() && path.contains(p) => 0.0,
            _ => {
                let filled =
                    self.style().map(|s| s.is_filled()).unwrap_or(false) && !matches!(self.kind, ObjectKind::Path(_));
                let mut best = f64::INFINITY;
                for fp in crate::flatten_object(self) {
                    if filled && fp.closed && rustfig_geom::point_in_polygon(p, &fp.pts) {
                        return 0.0;
                    }
                    best = best.min(rustfig_geom::dist_to_polyline(p, &fp.pts, fp.closed));
                }
                best
            }
        }
    }
}

/// For a rotation, uniform scale or axis flip (what xfig's modes produce):
/// the scale factor, the visual turn (clockwise, y down) and whether it
/// mirrors. `None` for shears and skews.
pub(crate) fn similarity(t: &Affine) -> Option<(f64, f64, bool)> {
    let eps = 1e-9;
    let sc = (t.a * t.a + t.b * t.b).sqrt();
    if !sc.is_finite() || sc < eps {
        return None;
    }
    let tol = 1e-6 * sc;
    if (t.a - t.d).abs() < tol && (t.b + t.c).abs() < tol {
        let phi = t.b.atan2(t.a);
        return Some((sc, if phi.abs() < eps { 0.0 } else { phi }, false));
    }
    if t.b.abs() < tol && t.c.abs() < tol && (t.a + t.d).abs() < tol {
        return Some((sc, 0.0, true));
    }
    None
}

/// True for transforms that keep axis-aligned rectangles axis-aligned.
/// Turns, mirrors and even scales: right angles stay right angles.
fn is_similarity(t: &Affine) -> bool {
    let (c1, c2) = (Point::new(t.a, t.c), Point::new(t.b, t.d));
    let (l1, l2) = (c1.len(), c2.len());
    l1 > 0.0 && (l1 - l2).abs() <= 1e-9 * l1 && c1.dot(c2).abs() <= 1e-9 * l1 * l2
}

fn preserves_axes(t: &Affine) -> bool {
    (t.b.abs() < 1e-9 && t.c.abs() < 1e-9) || (t.a.abs() < 1e-9 && t.d.abs() < 1e-9)
}

/// Transform an ellipse given by radii and angle; returns new radii and angle
/// (via the singular value decomposition of the 2x2 linear part).
fn transform_ellipse(t: &Affine, rx: f64, ry: f64, angle: f64) -> (f64, f64, f64) {
    // M = L * R(angle) * diag(rx, ry), columns are the transformed semi-axes.
    let r = Affine::rotate(angle);
    let u = t.apply_vec(r.apply_vec(Point::new(rx, 0.0)));
    let v = t.apply_vec(r.apply_vec(Point::new(0.0, ry)));
    let (a, b, c, d) = (u.x, v.x, u.y, v.y);
    // SVD of [a b; c d].
    let e = (a + d) / 2.0;
    let f = (a - d) / 2.0;
    let g = (c + b) / 2.0;
    let h = (c - b) / 2.0;
    let q = (e * e + h * h).sqrt();
    let w = (f * f + g * g).sqrt();
    let sx = q + w;
    let sy = (q - w).abs();
    let a1 = g.atan2(f);
    let a2 = h.atan2(e);
    let theta = (a2 - a1) / 2.0;
    let phi = (a2 + a1) / 2.0;
    let _ = theta;
    // `phi` is the rotation of the major axis in y-down maths coordinates.
    let new_angle = -phi;
    if !(sx.is_finite() && sy.is_finite() && new_angle.is_finite()) {
        return (rx, ry, angle);
    }
    let na = new_angle.rem_euclid(std::f64::consts::PI);
    (sx, sy, if na.abs() < 1e-9 { 0.0 } else { na })
}

#[cfg(test)]
mod line_width_tests {
    use super::LineWidth;

    #[test]
    fn tenths_round_and_clamp() {
        assert_eq!(LineWidth::from_units(1.54).tenths(), 15);
        assert_eq!(LineWidth::from_units(-3.0), LineWidth::ZERO);
        assert_eq!(LineWidth::from_units(f64::NAN), LineWidth::ZERO);
        assert_eq!(LineWidth::from_units(1.0e9), LineWidth::MAX);
        assert_eq!(LineWidth::whole(3).units(), 3.0);
        assert_eq!(
            (
                LineWidth::from_units(1.5).rounded(),
                LineWidth::from_units(1.4).rounded()
            ),
            (2, 1)
        );
        assert_eq!(
            (LineWidth::from_units(1.5).to_string(), LineWidth::whole(2).to_string()),
            ("1.5".into(), "2".into())
        );
        let j = serde_json::to_string(&[LineWidth::whole(2), LineWidth::from_units(0.5)]).unwrap();
        assert_eq!(j, "[2,0.5]");
        let back: Vec<LineWidth> = serde_json::from_str("[3, 1.25]").unwrap();
        assert_eq!(back, vec![LineWidth::whole(3), LineWidth::from_units(1.3)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ellipse(rx: f64, ry: f64, angle: f64) -> Object {
        Object::new(ObjectKind::Ellipse(Ellipse {
            kind: EllipseKind::EllipseRadii,
            style: Style::default(),
            direction: 1,
            angle,
            center: Point::new(100.0, 100.0),
            radii: Point::new(rx, ry),
            start: Point::new(100.0, 100.0),
            end: Point::new(100.0 + rx, 100.0 + ry),
        }))
    }

    #[test]
    fn ellipse_scale_and_rotate() {
        let mut e = ellipse(200.0, 100.0, 0.0);
        e.transform(&Affine::scale(2.0, 1.0), false);
        let ObjectKind::Ellipse(el) = &e.kind else { panic!() };
        assert!((el.radii.x - 400.0).abs() < 1e-6 && (el.radii.y - 100.0).abs() < 1e-6);
        assert!(el.angle.abs() < 1e-9);

        let mut e = ellipse(200.0, 100.0, 0.0);
        let before = e.geometry_bbox();
        e.transform(
            &Affine::about(Affine::rotate(std::f64::consts::FRAC_PI_2), Point::new(100.0, 100.0)),
            false,
        );
        let after = e.geometry_bbox();
        assert!((before.width() - after.height()).abs() < 2.0);
        assert!((before.height() - after.width()).abs() < 2.0);
    }

    #[test]
    fn box_rotated_stays_a_box_stretched_askew_a_polygon() {
        let mut o = Object::new(ObjectKind::Polyline(Polyline::rect(
            Style::default(),
            Point::new(0.0, 0.0),
            Point::new(100.0, 50.0),
        )));
        o.transform(&Affine::rotate(std::f64::consts::FRAC_PI_2), false);
        let ObjectKind::Polyline(p) = &o.kind else { panic!() };
        assert_eq!(p.kind, PolyKind::Box);
        // V16: a box turned by any angle stays a box.
        o.transform(&Affine::rotate(0.3), false);
        let ObjectKind::Polyline(p) = &o.kind else { panic!() };
        assert_eq!(p.kind, PolyKind::Box);
        assert!(p.is_tilted_box());
        o.transform(&Affine::scale(2.0, 1.0), false);
        let ObjectKind::Polyline(p) = &o.kind else { panic!() };
        assert_eq!(p.kind, PolyKind::Polygon);
    }

    #[test]
    fn text_flip_keeps_readable() {
        let mut o = Object::new(ObjectKind::Text(Text {
            justify: Justify::Left,
            color: Color::BLACK,
            depth: 50,
            pen_style: -1,
            font: 0,
            size: 12.0,
            angle: 0.0,
            flags: text_flags::POSTSCRIPT,
            height: 100.0,
            length: 300.0,
            origin: Point::new(100.0, 100.0),
            text: "hi".into(),
            local_font: None,
            wrap: None,
            wrapped_lines: 0,
        }));
        o.transform(&Affine::scale(-1.0, 1.0), false);
        let ObjectKind::Text(t) = &o.kind else { panic!() };
        assert_eq!(t.justify, Justify::Right);
        assert!(t.angle.abs() < 1e-9);
        assert_eq!(t.origin, Point::new(-100.0, 100.0));
        o.transform(&Affine::scale(1.0, -1.0), false);
        let ObjectKind::Text(t) = &o.kind else { panic!() };
        assert_eq!(t.justify, Justify::Right);
        assert!(t.angle.abs() < 1e-9);
    }

    #[test]
    fn serde_roundtrip() {
        let o = ellipse(10.0, 20.0, 0.5);
        let s = serde_json::to_string(&o).unwrap();
        let back: Object = serde_json::from_str(&s).unwrap();
        assert_eq!(o, back);
    }

    #[test]
    fn depth_of_compound() {
        let mut a = ellipse(1.0, 1.0, 0.0);
        a.set_depth(30);
        let mut b = ellipse(1.0, 1.0, 0.0);
        b.set_depth(60);
        let mut c = Object::new(ObjectKind::Compound(Compound { objects: vec![a, b] }));
        assert_eq!(c.depth(), 30);
        c.set_depth(10);
        let ObjectKind::Compound(cc) = &c.kind else { panic!() };
        assert_eq!(cc.objects[0].depth(), 10);
        assert_eq!(cc.objects[1].depth(), 40);
    }
}
