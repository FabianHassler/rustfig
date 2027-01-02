//! The mode panel's icons as vectors (plan W9 b): each is a small Fig
//! drawing, rendered by RustFig's rasterizer at the screen's density, smooth
//! at any scale. The panel's own icons (`ORIGINAL`) are drawn for RustFig:
//! outlines of one weight with round ends, at most one small filled detail,
//! dashes only for ghost copies and bounding boxes, no lettering. The
//! pictures of other xfig bitmaps (grids, alignment arrows, the unused
//! modes) are still traced from `w_icons.c`; tiny lettering and pixel art
//! among them are copied as one square per pixel.
//
// The traced pictures: xfig src/w_icons.c (xfig license, see LICENSE-xfig).

use crate::xfig_icons::{self as xi, Xbm};
use rustfig_geom::Point;
use rustfig_model::{
    Arc, Bezier, BezierNode, CapStyle, Color, Ellipse, EllipseKind, JoinStyle, LineKind, Object, ObjectKind, PolyKind,
    Polyline, Spline, SplineKind, Style,
};

/// Fig units per icon pixel.
pub const U: f64 = 15.0;

/// Pixel center of pixel column `x`, row `y`, in Fig units.
fn c(x: f64, y: f64) -> Point {
    Point::new((x + 0.5) * U, (y + 0.5) * U)
}

fn pen(thickness: i32) -> Style {
    Style {
        line: LineKind::Solid,
        thickness: rustfig_model::LineWidth::whole(thickness),
        pen_color: Color::BLACK,
        ..Style::default()
    }
}

/// One-pixel ink: thickness 2 is drawn 1/80 inch wide, one icon pixel.
const PX: i32 = 2;

/// Thickness of the panel icons' outlines: two icon pixels (drawn 1.6).
const W: i32 = 3;

/// Radius of the dot marking a point.
const DOT: f64 = 2.0;

/// Length of a dash and of the gap after it, in icon pixels.
const DASH: f64 = 2.6;

/// `v` as a unit vector (the x axis for a zero vector).
fn unit(v: (f64, f64)) -> (f64, f64) {
    let l = v.0.hypot(v.1);
    if l > 1e-9 {
        (v.0 / l, v.1 / l)
    } else {
        (1.0, 0.0)
    }
}

/// `a` moved `k` along the unit vector `d`.
fn along(a: (f64, f64), d: (f64, f64), k: f64) -> (f64, f64) {
    (a.0 + d.0 * k, a.1 + d.1 * k)
}

/// A drawing in icon pixel coordinates.
struct Ic {
    bitmap: &'static Xbm,
    objs: Vec<Object>,
    /// Thickness of the outlines (`PX`: one pixel; `W`: the panel icons').
    w: i32,
    /// Round caps and joins (the panel icons').
    round: bool,
}

impl Ic {
    fn new(bitmap: &'static Xbm) -> Ic {
        Ic {
            bitmap,
            objs: Vec::new(),
            w: PX,
            round: false,
        }
    }

    /// A drawing for RustFig's panel: one stroke weight, round caps and joins.
    fn bold(bitmap: &'static Xbm) -> Ic {
        Ic {
            w: W,
            round: true,
            ..Ic::new(bitmap)
        }
    }

    /// The outline style of this drawing.
    fn st(&self) -> Style {
        Style {
            cap: if self.round { CapStyle::Round } else { CapStyle::Butt },
            join: if self.round { JoinStyle::Round } else { JoinStyle::Miter },
            ..pen(self.w)
        }
    }

    fn push(&mut self, k: ObjectKind) -> &mut Ic {
        self.objs.push(Object::new(k));
        self
    }

    fn poly(&mut self, kind: PolyKind, st: Style, pts: &[(f64, f64)]) -> &mut Ic {
        let pts = pts.iter().map(|&(x, y)| c(x, y)).collect();
        self.push(ObjectKind::Polyline(Polyline::new(kind, st, pts)))
    }

    /// An open polyline through pixel centers.
    fn line(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = self.st();
        self.poly(PolyKind::Polyline, st, pts)
    }

    /// A two-pixel-wide polyline (thickness 3).
    fn wide(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        self.poly(PolyKind::Polyline, pen(3), pts)
    }

    /// A dotted line through pixel centers: one pixel on, one off.
    fn dotted(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = Style {
            line: LineKind::Dotted,
            style_val: 1.0,
            ..pen(PX)
        };
        self.poly(PolyKind::Polyline, st, pts)
    }

    fn polygon(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = self.st();
        self.poly(PolyKind::Polygon, st, pts)
    }

    /// A polygon filled black: arrowheads.
    fn fill_polygon(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = Style {
            area_fill: 20,
            fill_color: Color::BLACK,
            ..pen(PX)
        };
        self.poly(PolyKind::Polygon, st, pts)
    }

    /// A box through the centers of its corner pixels.
    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> &mut Ic {
        let st = self.st();
        self.poly(PolyKind::Box, st, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    fn round_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, radius: i32) -> &mut Ic {
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| c(x, y)).to_vec();
        let mut b = Polyline::new(PolyKind::ArcBox, self.st(), pts);
        b.radius = radius;
        self.push(ObjectKind::Polyline(b))
    }

    /// A filled square of `size` pixels centered on pixel (x, y): xfig's
    /// point markers.
    fn marker(&mut self, x: f64, y: f64, size: f64) -> &mut Ic {
        let h = size / 2.0;
        let st = Style {
            area_fill: 20,
            fill_color: Color::BLACK,
            ..pen(0)
        };
        let (x, y) = (x + 0.5, y + 0.5);
        let pts = [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]
            .map(|(x, y)| Point::new(x * U, y * U))
            .to_vec();
        self.push(ObjectKind::Polyline(Polyline::new(PolyKind::Box, st, pts)))
    }

    fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64) -> &mut Ic {
        self.ellipse_styled(self.st(), cx, cy, rx, ry)
    }

    /// A two-pixel-wide ellipse.
    fn wide_ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64) -> &mut Ic {
        self.ellipse_styled(pen(3), cx, cy, rx, ry)
    }

    fn dotted_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> &mut Ic {
        let st = Style {
            line: LineKind::Dotted,
            style_val: 1.0,
            ..pen(PX)
        };
        self.poly(PolyKind::Box, st, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    /// A filled ellipse (black, or white to punch a hole into black).
    fn fill_ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, white: bool) -> &mut Ic {
        let st = Style {
            area_fill: 20,
            fill_color: if white { Color::WHITE } else { Color::BLACK },
            ..pen(0)
        };
        self.ellipse_styled(st, cx, cy, rx, ry)
    }

    /// A filled rectangle over pixels x0..=x1, y0..=y1 (black or white).
    fn fill_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, white: bool) -> &mut Ic {
        let st = Style {
            area_fill: 20,
            fill_color: if white { Color::WHITE } else { Color::BLACK },
            ..pen(0)
        };
        let pts = [(x0, y0), (x1 + 1.0, y0), (x1 + 1.0, y1 + 1.0), (x0, y1 + 1.0)]
            .map(|(x, y)| Point::new(x * U, y * U))
            .to_vec();
        self.push(ObjectKind::Polyline(Polyline::new(PolyKind::Box, st, pts)))
    }

    /// A dashed line through the points (ghost copies, bounding boxes).
    fn dashed(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = Style {
            line: LineKind::Dashed,
            style_val: DASH,
            ..self.st()
        };
        self.poly(PolyKind::Polyline, st, pts)
    }

    /// A dashed rectangle.
    fn dashed_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> &mut Ic {
        let st = Style {
            line: LineKind::Dashed,
            style_val: DASH,
            ..self.st()
        };
        self.poly(PolyKind::Box, st, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    /// A closed polygon filled white: it hides what lies under it.
    fn solid_polygon(&mut self, pts: &[(f64, f64)]) -> &mut Ic {
        let st = Style {
            area_fill: 20,
            fill_color: Color::WHITE,
            ..self.st()
        };
        self.poly(PolyKind::Polygon, st, pts)
    }

    /// A small hollow square handle centered on (x, y).
    fn handle(&mut self, x: f64, y: f64, half: f64) -> &mut Ic {
        self.solid_polygon(&[
            (x - half, y - half),
            (x + half, y - half),
            (x + half, y + half),
            (x - half, y + half),
        ])
    }

    /// A round dot: the one filled detail of an icon.
    fn dot(&mut self, x: f64, y: f64) -> &mut Ic {
        self.fill_ellipse(x, y, DOT, DOT, false)
    }

    /// An open arrowhead (two strokes) at `tip`, the line coming in along
    /// `dir` (the direction the arrow points).
    fn chevron(&mut self, tip: (f64, f64), dir: (f64, f64), len: f64) -> &mut Ic {
        let (dx, dy) = unit(dir);
        let (s, c) = (0.62_f64.sin(), 0.62_f64.cos());
        let wing = |k: f64| {
            (
                tip.0 + len * (-dx * c + k * dy * s),
                tip.1 + len * (-k * dx * s - dy * c),
            )
        };
        self.line(&[wing(1.0), tip, wing(-1.0)])
    }

    /// A line from `a` to `b` with an open arrowhead at `b`.
    fn arrow(&mut self, a: (f64, f64), b: (f64, f64), len: f64) -> &mut Ic {
        self.line(&[a, b]);
        self.chevron(b, (b.0 - a.0, b.1 - a.1), len)
    }

    /// An arc of the circle around (cx, cy), from angle `a0` to `a1`
    /// degrees (y grows downwards, so growing angles turn clockwise).
    fn circle_arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> &mut Ic {
        let p = |a: f64| {
            let t = a.to_radians();
            (cx + r * t.cos(), cy + r * t.sin())
        };
        self.arc(p(a0), p((a0 + a1) / 2.0), p(a1))
    }

    fn ellipse_styled(&mut self, style: Style, cx: f64, cy: f64, rx: f64, ry: f64) -> &mut Ic {
        self.push(ObjectKind::Ellipse(Ellipse {
            kind: EllipseKind::EllipseRadii,
            style,
            direction: 1,
            angle: 0.0,
            center: c(cx, cy),
            radii: Point::new(rx * U, ry * U),
            start: c(cx, cy),
            end: c(cx + rx, cy),
        }))
    }

    fn arc(&mut self, a: (f64, f64), b: (f64, f64), e: (f64, f64)) -> &mut Ic {
        if let Some(arc) = Arc::through(self.st(), c(a.0, a.1), c(b.0, b.1), c(e.0, e.1), false) {
            self.push(ObjectKind::Arc(arc));
        }
        self
    }

    /// A smooth curve through the points (an interpolated X-spline).
    fn curve(&mut self, closed: bool, pts: &[(f64, f64)]) -> &mut Ic {
        let pts = pts.iter().map(|&(x, y)| c(x, y)).collect();
        self.push(ObjectKind::Spline(Spline::new(
            SplineKind::Interpolated,
            closed,
            self.st(),
            pts,
        )))
    }

    /// The bitmap's pixels in columns x0..=x1, rows y0..=y1, one filled
    /// square each: lettering and pixel art.
    fn pixels(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) -> &mut Ic {
        let st = Style {
            area_fill: 20,
            fill_color: Color::BLACK,
            ..pen(0)
        };
        let b = self.bitmap;
        for y in y0..=y1.min(b.height.saturating_sub(1)) {
            let mut x = x0;
            while x <= x1.min(b.width.saturating_sub(1)) {
                if !b.get(x, y) {
                    x += 1;
                    continue;
                }
                // One rectangle per run of set pixels in the row.
                let start = x;
                while x <= x1 && x < b.width && b.get(x, y) {
                    x += 1;
                }
                let (fx0, fx1, fy0, fy1) = (start as f64, x as f64, y as f64, y as f64 + 1.0);
                let pts = [(fx0, fy0), (fx1, fy0), (fx1, fy1), (fx0, fy1)]
                    .map(|(x, y)| Point::new(x * U, y * U))
                    .to_vec();
                self.objs
                    .push(Object::new(ObjectKind::Polyline(Polyline::new(PolyKind::Box, st, pts))));
            }
        }
        self
    }

    fn done(&mut self) -> Vec<Object> {
        std::mem::take(&mut self.objs)
    }

    /// The drawing moved up or down to the middle of the picture: for the
    /// pictures whose word under the drawing was left out (owner
    /// 2026-12-31: unreadable at the button's size; the tooltip names the
    /// mode).
    fn centered(&mut self) -> Vec<Object> {
        let mut objs = self.done();
        let mut r = rustfig_geom::Rect::EMPTY;
        for o in &objs {
            let b = o.geometry_bbox();
            if !b.is_empty() {
                r.add_point(b.min);
                r.add_point(b.max);
            }
        }
        if !r.is_empty() {
            // Whole icon pixels, so pixel art stays on the pixel grid.
            let dy = ((self.bitmap.height as f64 * U - (r.min.y + r.max.y)) / 2.0 / U).round() * U;
            objs.iter_mut().for_each(|o| o.translate(0.0, dy));
        }
        objs
    }
}

/// xfig's bitmaps traced so far (attribute pictures and modes without a
/// button); the others keep their bitmap.
pub const TRACED: &[&Xbm] = &[
    &xi::CIRRAD,
    &xi::CIRDIA,
    &xi::C_SPL,
    &xi::C_INTSPL,
    &xi::POLYGON,
    &xi::BREAK,
    &xi::COPY,
    &xi::ADDPT,
    &xi::C_XSPL,
    &xi::XSPL,
    &xi::FLIP_X,
    &xi::OPEN_COMP,
    &xi::ANGLEMEAS,
    &xi::DELETEPT,
    &xi::CHOP,
    &xi::AREAMEAS,
    &xi::LIBRARY,
    &xi::NONE,
    &xi::ANY,
    &xi::FINE_GRID,
    &xi::GRID1,
    &xi::GRID2,
    &xi::GRID3,
    &xi::GRID4,
    &xi::VALIGNT,
    &xi::VALIGNC,
    &xi::VALIGNB,
    &xi::HALIGNL,
    &xi::HALIGNC,
    &xi::HALIGNR,
];

/// Mode icons RustFig draws itself (the panel's): no bitmap to trace, so the
/// xfig bitmap only carries the name and size.
pub const ORIGINAL: &[&Xbm] = &[
    &xi::ELLRAD,
    &xi::ELLDIA,
    &xi::ARC,
    &xi::REGPOLY,
    &xi::BOX,
    &xi::ARC_BOX,
    &xi::LINE,
    &xi::SPL,
    &xi::INTSPL,
    &xi::PICOBJ,
    &xi::TEXT,
    &xi::GLUE,
    &xi::SCALE,
    &xi::ALIGN,
    &xi::MOVE,
    &xi::EDIT,
    &xi::FLIP_Y,
    &xi::CONVERT,
    &xi::AUTOARROW,
    &xi::TANGENT,
    &xi::LENMEAS,
    &xi::DELETE,
    &xi::UPDATE,
    &xi::MOVEPT,
    &xi::ROTCW,
    &xi::ROTCCW,
    &xi::JOIN_SPLIT,
    &xi::TRIM,
    &xi::PLOT,
    &xi::MARK,
    &xi::BRACE,
    &xi::AXES,
    &xi::CONNECT,
    &xi::ARRAY,
    &xi::GUIDE,
    &xi::FILL_REGION,
    &xi::BEZIER,
];

/// The traced bitmap called `name`.
pub fn bitmap(name: &str) -> Option<&'static Xbm> {
    TRACED.iter().chain(ORIGINAL).find(|b| b.name == name).copied()
}

/// Whether `name` has a vector drawing.
pub fn traced(name: &str) -> bool {
    bitmap(name).is_some()
}

/// Size in pixels of the traced bitmap `name` (36×32 for unknown names).
pub fn size(name: &str) -> (usize, usize) {
    bitmap(name).map_or((36, 32), |b| (b.width, b.height))
}

/// The figure eight of the closed spline icons (traced).
const EIGHT: &[(f64, f64)] = &[
    (18.0, 13.0),
    (22.5, 11.0),
    (24.0, 7.5),
    (21.0, 4.5),
    (16.0, 4.0),
    (10.5, 5.0),
    (8.0, 8.0),
    (10.0, 11.5),
    (18.0, 13.0),
    (25.5, 14.0),
    (29.0, 18.5),
    (27.5, 23.5),
    (21.0, 26.5),
    (14.0, 27.0),
    (8.0, 25.5),
    (5.0, 21.0),
    (6.5, 17.0),
    (11.0, 14.5),
];

/// The S of the open spline icons (traced).
const ESS: &[(f64, f64)] = &[
    (23.0, 6.0),
    (16.0, 4.0),
    (9.0, 5.5),
    (7.0, 9.0),
    (10.0, 12.0),
    (17.0, 13.0),
    (25.0, 14.0),
    (28.5, 18.0),
    (27.0, 22.5),
    (22.0, 25.0),
    (16.0, 26.0),
    (10.5, 24.5),
    (7.0, 20.0),
];

/// The sample objects inside the Glue and Break icons: an S, an ellipse,
/// a T, a box and an arc.
fn glue_contents(ic: &mut Ic) -> &mut Ic {
    ic.curve(
        false,
        &[
            (15.0, 9.0),
            (14.0, 7.5),
            (11.5, 7.0),
            (9.0, 7.8),
            (8.0, 9.8),
            (9.2, 11.2),
            (11.5, 12.0),
            (14.0, 13.2),
            (15.0, 14.8),
            (14.0, 16.4),
            (11.5, 17.0),
            (9.0, 16.4),
            (8.2, 15.0),
        ],
    )
    .ellipse(22.0, 9.0, 4.0, 3.0)
    .line(&[(17.0, 18.0), (23.0, 18.0)])
    .line(&[(20.0, 18.0), (20.0, 25.0)])
    .rect(8.0, 21.0, 15.0, 25.0)
    .arc((24.0, 15.0), (27.0, 20.0), (24.0, 25.0))
}

/// A grid picture: vertical lines at `xs` from `y.0` to `y.1`, horizontal
/// lines at `ys` from `x.0` to `x.1`.
fn grid(b: &'static Xbm, xs: &[f64], ys: &[f64], x: (f64, f64), y: (f64, f64)) -> Vec<Object> {
    let mut ic = Ic::new(b);
    for &gx in xs {
        ic.line(&[(gx, y.0), (gx, y.1)]);
    }
    for &gy in ys {
        ic.line(&[(x.0, gy), (x.1, gy)]);
    }
    ic.done()
}

/// A pencil from its `tip` to its `tail`: a body with a sharpened end.
fn pencil(ic: &mut Ic, tip: (f64, f64), tail: (f64, f64), hw: f64) {
    let d = unit((tail.0 - tip.0, tail.1 - tip.1));
    let n = (-d.1, d.0);
    let s = along(tip, d, 5.0);
    let (a, b) = (along(s, n, hw), along(s, n, -hw));
    ic.solid_polygon(&[tip, a, along(tail, n, hw), along(tail, n, -hw), b]);
    ic.line(&[a, b]);
}

/// The sine of the Plot icon and the hump of Derive's, as samples.
fn samples(n: usize, f: impl Fn(f64) -> (f64, f64)) -> Vec<(f64, f64)> {
    (0..=n).map(|i| f(i as f64 / n as f64)).collect()
}

/// The icons drawn for RustFig's panel (owner 2026-12-31: modern and
/// clear, no lettering): outlines of one weight with round ends, one small
/// filled detail at most, dashes only for ghosts and bounding boxes, each
/// about 29×25 pixels around the middle of the 36×32 box.
fn redrawn(name: &str) -> Option<Vec<Object>> {
    Some(match name {
        // Circle: the circle, one radius (dashed, a construction line) and
        // its center.
        "ellrad" => Ic::bold(&xi::ELLRAD)
            .ellipse(17.5, 15.5, 12.0, 12.0)
            .dashed(&[(17.5, 15.5), (26.0, 24.0)])
            .dot(17.5, 15.5)
            .done(),
        // Ellipse: its two semi-axes, of different lengths, dashed (not a
        // pie chart).
        "elldia" => Ic::bold(&xi::ELLDIA)
            .ellipse(17.5, 15.5, 14.0, 8.5)
            .dashed(&[(17.5, 15.5), (31.5, 15.5)])
            .dashed(&[(17.5, 15.5), (17.5, 7.0)])
            .dot(17.5, 15.5)
            .done(),
        // Arc: a quarter circle with dots at both ends and the middle.
        "arc" => Ic::bold(&xi::ARC)
            .circle_arc(6.5, 4.5, 22.0, 0.0, 90.0)
            .dot(28.5, 4.5)
            .dot(22.06, 20.06)
            .dot(6.5, 26.5)
            .done(),
        "regpoly" => Ic::bold(&xi::REGPOLY)
            .polygon(&[
                (31.5, 15.5),
                (24.5, 27.6),
                (10.5, 27.6),
                (3.5, 15.5),
                (10.5, 3.4),
                (24.5, 3.4),
            ])
            .dot(17.5, 15.5)
            .done(),
        "box" => Ic::bold(&xi::BOX).rect(3.5, 7.5, 31.5, 23.5).done(),
        "arc_box" => Ic::bold(&xi::ARC_BOX).round_rect(3.5, 7.5, 31.5, 23.5, 6).done(),
        "line" => Ic::bold(&xi::LINE)
            .line(&[(4.0, 24.0), (11.5, 6.5), (19.5, 21.5), (25.5, 8.5), (31.5, 15.5)])
            .done(),
        // Splines: an S, and the same with dots on the points it goes through.
        "spl" => Ic::bold(&xi::SPL).curve(false, ESS).done(),
        "intspl" => Ic::bold(&xi::INTSPL)
            .curve(false, ESS)
            .dot(9.0, 5.5)
            .dot(17.0, 13.0)
            .dot(22.0, 25.0)
            .done(),
        // Connect: two boxes and an elbow link with an arrowhead.
        "connect" => {
            let mut ic = Ic::bold(&xi::CONNECT);
            ic.rect(4.0, 4.0, 13.0, 11.0)
                .rect(22.0, 20.0, 31.0, 27.0)
                .line(&[(13.0, 7.5), (17.5, 7.5), (17.5, 23.5), (22.0, 23.5)])
                .chevron((22.0, 23.5), (1.0, 0.0), 4.0)
                .done()
        }
        // Text: a T drawn with strokes and the text cursor.
        // Text: a T and the text cursor after it (a plain bar, so the two
        // don't read as the letters TI).
        "text" => Ic::bold(&xi::TEXT)
            .line(&[(3.5, 5.5), (23.5, 5.5)])
            .line(&[(13.5, 5.5), (13.5, 26.5)])
            .line(&[(30.0, 9.0), (30.0, 27.5)])
            .done(),
        // Dimension: a line with arrowheads between two extension lines.
        "lenmeas" => Ic::bold(&xi::LENMEAS)
            .line(&[(5.0, 5.0), (5.0, 26.0)])
            .line(&[(30.0, 5.0), (30.0, 26.0)])
            .line(&[(5.0, 17.0), (30.0, 17.0)])
            .chevron((5.0, 17.0), (-1.0, 0.0), 4.5)
            .chevron((30.0, 17.0), (1.0, 0.0), 4.5)
            .done(),
        // Mark: a crosshair with a gap in the middle.
        "mark" => Ic::bold(&xi::MARK)
            .line(&[(4.0, 15.5), (13.0, 15.5)])
            .line(&[(22.0, 15.5), (31.0, 15.5)])
            .line(&[(17.5, 4.0), (17.5, 11.0)])
            .line(&[(17.5, 20.0), (17.5, 27.0)])
            .dot(17.5, 15.5)
            .done(),
        // Brace: a curly brace opening upwards.
        "brace" => {
            let pts: Vec<(f64, f64)> = [
                (3.0, 9.0),
                (3.4, 11.3),
                (4.5, 13.2),
                (6.1, 14.5),
                (8.0, 15.0),
                (13.0, 15.0),
                (14.9, 15.5),
                (16.5, 16.8),
                (17.6, 18.7),
                (18.0, 21.0),
                (18.4, 18.7),
                (19.5, 16.8),
                (21.1, 15.5),
                (23.0, 15.0),
                (28.0, 15.0),
                (29.9, 14.5),
                (31.5, 13.2),
                (32.6, 11.3),
                (33.0, 9.0),
            ]
            .iter()
            .map(|&(x, y)| (x - 0.5, 15.0 + (y - 15.0) * 0.9))
            .collect();
            Ic::bold(&xi::BRACE).line(&pts).done()
        }
        // Axes: x, y and an oblique z.
        "axes" => Ic::bold(&xi::AXES)
            .arrow((11.5, 19.5), (32.0, 19.5), 4.5)
            .arrow((11.5, 19.5), (11.5, 3.5), 4.5)
            .arrow((11.5, 19.5), (3.5, 27.5), 4.5)
            .done(),
        // Plot: two axes and a sine wave.
        "plot" => Ic::bold(&xi::PLOT)
            .line(&[(4.0, 4.0), (4.0, 27.0), (31.0, 27.0)])
            .curve(
                false,
                &samples(8, |t| (8.0 + 22.0 * t, 15.5 - 8.0 * (std::f64::consts::TAU * t).sin())),
            )
            .done(),
        // Picture: a frame with a mountain and the sun.
        "picobj" => Ic::bold(&xi::PICOBJ)
            .rect(5.5, 4.5, 29.5, 26.5)
            .line(&[(8.5, 23.0), (14.0, 14.5), (18.5, 20.5), (21.5, 16.5), (26.5, 23.0)])
            .dot(23.5, 9.5)
            .done(),
        // Move: arrows in four directions.
        "move" => Ic::bold(&xi::MOVE)
            .arrow((17.5, 15.5), (30.0, 15.5), 4.2)
            .arrow((17.5, 15.5), (5.0, 15.5), 4.2)
            .arrow((17.5, 15.5), (17.5, 4.0), 4.2)
            .arrow((17.5, 15.5), (17.5, 27.0), 4.2)
            .done(),
        // Edit: a pencil over a small rectangle.
        "edit" => {
            let mut ic = Ic::bold(&xi::EDIT);
            ic.rect(4.5, 8.5, 22.5, 26.5);
            pencil(&mut ic, (14.5, 19.5), (28.0, 6.0), 2.8);
            ic.done()
        }
        // Delete: a trash can.
        "delete" => Ic::bold(&xi::DELETE)
            .line(&[(6.5, 8.0), (28.5, 8.0)])
            .line(&[(13.5, 8.0), (13.5, 4.5), (21.5, 4.5), (21.5, 8.0)])
            .polygon(&[(9.0, 11.5), (10.5, 27.0), (24.5, 27.0), (26.0, 11.5)])
            .line(&[(15.0, 15.0), (15.0, 23.5)])
            .line(&[(20.0, 15.0), (20.0, 23.5)])
            .done(),
        // Update: a brush paints a shape.
        // Update: a paint bucket tipped over (an upright one turned by
        // 55°), its handle a loop across the mouth, a drop falling from the
        // lower lip (the owner's choice over a brush, 2026-12-31).
        "update" => {
            let (lip_top, lip_low) = ((15.1, 7.4), (24.3, 20.5));
            Ic::bold(&xi::UPDATE)
                .polygon(&[lip_top, lip_low, (10.6, 27.1), (4.3, 18.1)])
                .arc(lip_top, (26.3, 9.4), lip_low)
                .fill_ellipse(28.5, 26.5, 2.8, 2.8, false)
                .solid_polygon(&[(26.0, 21.0), (25.9, 25.6), (30.3, 24.3)])
                .done()
        }
        // Rotate: one long arc with an arrowhead around a small square.
        "rotCCW" | "rotCW" => {
            let mirror = name == "rotCW";
            let m = |(x, y): (f64, f64)| (if mirror { 35.0 - x } else { x }, y);
            let p = |a: f64| {
                let t = a.to_radians();
                m((17.5 + 12.0 * t.cos(), 15.5 + 12.0 * t.sin()))
            };
            // A 240° arc (not a closed ring: it read as @) around the
            // square turned by 20°.
            let end = p(-270.0);
            let dir = (if mirror { -1.0 } else { 1.0 }, 0.0);
            let sq: Vec<(f64, f64)> = [45.0f64, 135.0, 225.0, 315.0]
                .iter()
                .map(|a| {
                    let t = (a - 20.0).to_radians();
                    m((17.5 + 5.7 * t.cos(), 15.5 + 5.7 * t.sin()))
                })
                .collect();
            Ic::bold(if mirror { &xi::ROTCW } else { &xi::ROTCCW })
                .arc(p(-30.0), p(-150.0), end)
                .chevron(end, dir, 4.5)
                .polygon(&sq)
                .done()
        }
        // Flip: a triangle and its mirror image across a dashed axis.
        "flip_y" => Ic::bold(&xi::FLIP_Y)
            .polygon(&[(8.0, 12.0), (8.0, 4.0), (27.0, 12.0)])
            .polygon(&[(8.0, 19.0), (8.0, 27.0), (27.0, 19.0)])
            .dashed(&[(3.5, 15.5), (31.5, 15.5)])
            .done(),
        // Scale: a small square in a larger one, a two-headed arrow at the corner.
        "scale" => Ic::bold(&xi::SCALE)
            .rect(6.0, 8.0, 26.0, 27.0)
            .rect(6.0, 18.0, 15.0, 27.0)
            .line(&[(21.5, 12.5), (30.5, 3.5)])
            .chevron((21.5, 12.5), (-1.0, 1.0), 3.8)
            .chevron((30.5, 3.5), (1.0, -1.0), 3.8)
            .done(),
        // Bézier: an arch through a smooth point, its handle line with a
        // square at each end.
        "bezier" => {
            let st = Ic::bold(&xi::BEZIER).st();
            let mut ic = Ic::bold(&xi::BEZIER);
            ic.push(ObjectKind::Bezier(Bezier {
                style: st,
                nodes: vec![
                    BezierNode::corner(c(3.5, 28.5)),
                    BezierNode::smooth(c(17.5, 10.5), c(27.5, 10.5)),
                    BezierNode::corner(c(31.5, 28.5)),
                ],
                closed: false,
                forward_arrow: None,
                backward_arrow: None,
            }));
            ic.line(&[(7.5, 10.5), (27.5, 10.5)])
                .handle(7.5, 10.5, 2.0)
                .handle(27.5, 10.5, 2.0)
                .dot(17.5, 10.5)
                .done()
        }
        // Fill region: a box with a round island, the area between them
        // filled and the island left empty.
        // (The island is a polygon: at one depth lines draw after
        // ellipses, in their order.)
        "fill_region" => {
            let ring: Vec<(f64, f64)> = (0..32)
                .map(|i| {
                    let t = f64::from(i) / 32.0 * std::f64::consts::TAU;
                    (17.5 + 6.5 * t.cos(), 15.5 + 6.5 * t.sin())
                })
                .collect();
            let white = Style {
                area_fill: 20,
                fill_color: Color::WHITE,
                ..pen(0)
            };
            let mut ic = Ic::bold(&xi::FILL_REGION);
            ic.fill_rect(5.0, 4.0, 29.0, 27.0, false).rect(4.5, 3.5, 29.5, 27.5);
            ic.poly(PolyKind::Polygon, white, &ring);
            ic.polygon(&ring).done()
        }
        // Array: the original and its dashed copies in a grid.
        // Guide: dashed help lines crossing, a dashed guide circle and a
        // solid stroke laid along one of them.
        "guide" => Ic::bold(&xi::GUIDE)
            .dashed(&[(2.5, 11.5), (33.0, 11.5)])
            .dashed(&[(12.5, 2.5), (12.5, 29.0)])
            .ellipse(23.0, 21.0, 7.0, 7.0)
            .line(&[(12.5, 11.5), (28.0, 11.5)])
            .done(),
        "array" => {
            let mut ic = Ic::bold(&xi::ARRAY);
            for (row, y) in [4.5, 19.5].into_iter().enumerate() {
                for (col, x) in [3.5, 14.25, 25.0].into_iter().enumerate() {
                    if row == 0 && col == 0 {
                        ic.rect(x, y, x + 7.5, y + 7.5);
                    } else {
                        ic.dashed_rect(x, y, x + 7.5, y + 7.5);
                    }
                }
            }
            ic.done()
        }
        // Points: a polyline with a handle at each of its points.
        "movept" => {
            let pts = [(6.5, 23.5), (14.0, 8.0), (22.0, 21.0), (29.5, 7.5)];
            let mut ic = Ic::bold(&xi::MOVEPT);
            ic.line(&pts);
            for (x, y) in pts {
                ic.handle(x, y, 2.5);
            }
            ic.done()
        }
        // Convert: an open polyline and the same closed, a two-way arrow between.
        "convert" => Ic::bold(&xi::CONVERT)
            .line(&[(4.5, 7.5), (8.5, 3.5), (26.5, 3.5), (30.5, 7.5)])
            .polygon(&[(4.5, 27.5), (8.5, 23.5), (26.5, 23.5), (30.5, 27.5)])
            .line(&[(17.5, 10.0), (17.5, 21.0)])
            .chevron((17.5, 10.0), (0.0, -1.0), 4.0)
            .chevron((17.5, 21.0), (0.0, 1.0), 4.0)
            .done(),
        // Join or split: a line in two pieces and in one, a two-way arrow between.
        "join_split" => Ic::bold(&xi::JOIN_SPLIT)
            .line(&[(4.0, 5.5), (14.0, 5.5)])
            .line(&[(21.0, 5.5), (31.0, 5.5)])
            .line(&[(4.0, 25.5), (31.0, 25.5)])
            .line(&[(17.5, 10.0), (17.5, 21.0)])
            .chevron((17.5, 10.0), (0.0, -1.0), 4.5)
            .chevron((17.5, 21.0), (0.0, 1.0), 4.5)
            .done(),
        // Trim: a cutting edge across a line; the piece past it, dashed,
        // falls away.
        "trim" => Ic::bold(&xi::TRIM)
            .line(&[(17.5, 4.0), (17.5, 27.5)])
            .line(&[(3.5, 13.5), (17.5, 13.5)])
            .dashed(&[(21.0, 15.5), (32.0, 21.0)])
            .done(),
        // Derive: a curve, its tangent and the point where they touch.
        "tangent" => {
            let hump = |t: f64| (4.0 + 27.0 * t, 26.0 - 16.0 * (std::f64::consts::PI * t).sin());
            let t = 0.7;
            let p = hump(t);
            let slope = -16.0 * std::f64::consts::PI * (std::f64::consts::PI * t).cos() / 27.0;
            let d = unit((1.0, slope));
            Ic::bold(&xi::TANGENT)
                .curve(false, &samples(6, hump))
                .line(&[along(p, d, -9.5), along(p, d, 9.5)])
                .dot(p.0, p.1)
                .done()
        }
        // Align: three bars against a guide line.
        "align" => Ic::bold(&xi::ALIGN)
            .line(&[(4.0, 3.0), (4.0, 28.0)])
            .rect(8.0, 4.0, 26.0, 9.0)
            .rect(8.0, 13.0, 32.0, 18.0)
            .rect(8.0, 22.0, 20.0, 27.0)
            .done(),
        // Group: two shapes in a dashed box with handles at its corners.
        "glue" => {
            let mut ic = Ic::bold(&xi::GLUE);
            ic.dashed_rect(5.0, 5.0, 30.0, 26.0)
                .ellipse(13.5, 13.0, 5.0, 5.0)
                .solid_polygon(&[(15.5, 14.5), (25.5, 14.5), (25.5, 22.5), (15.5, 22.5)]);
            for (x, y) in [(5.0, 5.0), (30.0, 5.0), (5.0, 26.0), (30.0, 26.0)] {
                ic.handle(x, y, 2.2);
            }
            ic.done()
        }
        // Arrow: a line with a filled arrowhead.
        "autoarrow" => Ic::bold(&xi::AUTOARROW)
            .line(&[(4.5, 26.5), (25.0, 10.5)])
            .fill_polygon(&[(31.0, 5.5), (22.5, 8.5), (27.5, 15.0)])
            .done(),
        _ => return None,
    })
}

/// The vector drawing of xfig's mode icon `name` (`Xbm::name`), if it has
/// been traced; others keep their bitmap.
pub fn drawing(name: &str) -> Option<Vec<Object>> {
    if let Some(d) = redrawn(name) {
        return Some(d);
    }
    Some(match name {
        "cirrad" => Ic::new(&xi::CIRRAD)
            .ellipse(18.0, 15.5, 13.0, 12.5)
            .line(&[(16.0, 15.0), (20.0, 15.0)])
            .line(&[(18.0, 13.0), (18.0, 17.0)])
            .dotted(&[(22.0, 15.0), (30.0, 15.0)])
            .done(),
        "cirdia" => Ic::new(&xi::CIRDIA)
            .ellipse(18.0, 15.5, 13.0, 12.5)
            .line(&[(16.0, 15.0), (20.0, 15.0)])
            .line(&[(18.0, 13.0), (18.0, 17.0)])
            .dotted(&[(6.0, 15.0), (14.0, 15.0)])
            .dotted(&[(22.0, 15.0), (30.0, 15.0)])
            .done(),
        // Splines: a figure eight (closed) or an S (open); the interpolated
        // ones show their control points.
        "c_spl" => Ic::new(&xi::C_SPL).curve(true, EIGHT).done(),
        "c_intspl" => Ic::new(&xi::C_INTSPL)
            .curve(true, EIGHT)
            .marker(16.0, 4.0, 3.0)
            .marker(23.0, 7.0, 3.0)
            .marker(8.0, 8.0, 3.0)
            .marker(19.0, 13.0, 3.0)
            .marker(29.0, 19.0, 3.0)
            .marker(6.0, 21.0, 3.0)
            .marker(15.0, 27.0, 3.0)
            .done(),
        "polygon" => Ic::new(&xi::POLYGON)
            .polygon(&[
                (8.0, 4.0),
                (22.0, 4.0),
                (27.0, 9.0),
                (27.0, 13.0),
                (22.0, 18.0),
                (16.0, 18.0),
                (16.0, 27.0),
                (8.0, 27.0),
            ])
            .done(),
        // Break: the same objects in a dotted frame.
        "break" => {
            let mut ic = Ic::new(&xi::BREAK);
            ic.dotted_rect(4.0, 4.0, 30.0, 28.0);
            glue_contents(&mut ic).done()
        }
        // Copy: the object, an arrow, its copy.
        "copy" => Ic::new(&xi::COPY)
            .wide_ellipse(8.5, 9.5, 3.5, 7.0)
            .line(&[(14.0, 10.0), (21.0, 10.0)])
            .line(&[(19.0, 8.0), (21.0, 10.0), (19.0, 12.0)])
            .wide_ellipse(27.5, 9.5, 3.5, 7.0)
            .centered(),
        // Add point: a new point pushed into a line.
        "addpt" => Ic::new(&xi::ADDPT)
            .wide(&[(3.5, 21.5), (14.5, 10.5), (21.5, 10.5), (32.5, 21.5)])
            .poly(
                PolyKind::Box,
                pen(3),
                &[(15.5, 5.5), (19.5, 5.5), (19.5, 8.5), (15.5, 8.5)],
            )
            .line(&[(17.0, 15.0), (17.0, 22.0)])
            .line(&[(15.0, 16.0), (17.0, 14.0), (19.0, 16.0)])
            .dotted(&[(3.0, 25.0), (31.0, 25.0)])
            .done(),
        // X-splines: their control polygons, closed and open.
        "c_xspl" => Ic::new(&xi::C_XSPL)
            .polygon(&[
                (3.0, 3.0),
                (11.0, 3.0),
                (16.0, 12.0),
                (18.0, 12.0),
                (25.0, 3.0),
                (33.0, 3.0),
                (27.0, 12.0),
                (27.0, 17.0),
                (33.0, 27.0),
                (24.0, 27.0),
                (19.0, 18.0),
                (16.0, 18.0),
                (11.0, 27.0),
                (3.0, 27.0),
                (8.0, 17.0),
                (8.0, 12.0),
            ])
            .done(),
        "xspl" => Ic::new(&xi::XSPL)
            .line(&[(23.0, 5.0), (11.0, 5.0), (11.0, 13.0), (19.0, 13.0)])
            .curve(
                false,
                &[
                    (19.0, 13.0),
                    (22.0, 15.0),
                    (24.0, 19.0),
                    (24.0, 22.0),
                    (21.5, 25.0),
                    (17.0, 26.0),
                    (13.0, 25.0),
                    (10.0, 23.0),
                ],
            )
            .done(),
        // Flip left/right: the mirrored figure stays as pixels; its axis is a line.
        "flip_x" => Ic::new(&xi::FLIP_X)
            .pixels(3, 2, 16, 29)
            .pixels(18, 2, 33, 29)
            .dotted(&[(17.0, 2.0), (17.0, 29.0)])
            .done(),
        // Attribute pictures: no grid / any position (a framed word) …
        "none" => Ic::new(&xi::NONE)
            .rect(3.0, 4.0, 28.0, 27.0)
            .pixels(5, 10, 26, 21)
            .done(),
        "any" => Ic::new(&xi::ANY)
            .rect(3.0, 4.0, 28.0, 27.0)
            .pixels(5, 10, 26, 21)
            .done(),
        // … grids of xfig's spacings …
        "fine_grid" => grid(
            &xi::FINE_GRID,
            &[3.0, 6.0, 9.0, 12.0, 15.0, 18.0, 21.0, 24.0, 27.0],
            &[4.0, 7.0, 10.0, 13.0, 16.0, 19.0, 22.0, 25.0, 28.0],
            (0.0, 31.0),
            (0.0, 31.0),
        ),
        "grid1" => grid(
            &xi::GRID1,
            &[5.0, 9.0, 13.0, 17.0, 21.0, 25.0],
            &[5.0, 9.0, 13.0, 17.0, 21.0, 25.0],
            (1.0, 29.0),
            (1.0, 29.0),
        ),
        "grid2" => grid(
            &xi::GRID2,
            &[3.0, 8.0, 13.0, 18.0, 23.0, 28.0],
            &[4.0, 9.0, 14.0, 19.0, 24.0, 29.0],
            (0.0, 31.0),
            (0.0, 31.0),
        ),
        "grid3" => grid(
            &xi::GRID3,
            &[5.0, 15.0, 25.0],
            &[5.0, 15.0, 25.0],
            (0.0, 31.0),
            (0.0, 31.0),
        ),
        "grid4" => grid(&xi::GRID4, &[6.0, 26.0], &[6.0, 26.0], (0.0, 31.0), (0.0, 31.0)),
        // … and alignment: two boxes and the arrow pointing at the edge or center.
        "valignt" => Ic::new(&xi::VALIGNT)
            .rect(3.0, 3.0, 12.0, 12.0)
            .rect(24.0, 3.0, 28.0, 20.0)
            .line(&[(15.0, 3.0), (21.0, 3.0)])
            .line(&[(15.0, 4.0), (18.0, 10.0), (21.0, 4.0)])
            .done(),
        "valignc" => Ic::new(&xi::VALIGNC)
            .rect(3.0, 11.0, 12.0, 20.0)
            .rect(24.0, 7.0, 28.0, 24.0)
            .line(&[(21.0, 12.0), (15.0, 15.0), (21.0, 18.0), (21.0, 12.0)])
            .done(),
        "valignb" => Ic::new(&xi::VALIGNB)
            .rect(3.0, 19.0, 12.0, 28.0)
            .rect(24.0, 11.0, 28.0, 28.0)
            .line(&[(15.0, 28.0), (21.0, 28.0)])
            .line(&[(15.0, 27.0), (18.0, 21.0), (21.0, 27.0)])
            .done(),
        "halignl" => Ic::new(&xi::HALIGNL)
            .rect(3.0, 3.0, 14.0, 12.0)
            .rect(3.0, 24.0, 23.0, 28.0)
            .line(&[(3.0, 15.0), (3.0, 21.0)])
            .line(&[(4.0, 15.0), (10.0, 18.0), (4.0, 21.0)])
            .done(),
        "halignc" => Ic::new(&xi::HALIGNC)
            .rect(10.0, 3.0, 21.0, 12.0)
            .rect(5.0, 24.0, 26.0, 28.0)
            .polygon(&[(16.0, 15.0), (19.0, 21.0), (13.0, 21.0)])
            .done(),
        "halignr" => Ic::new(&xi::HALIGNR)
            .rect(17.0, 3.0, 28.0, 12.0)
            .rect(8.0, 24.0, 28.0, 28.0)
            .line(&[(28.0, 15.0), (28.0, 21.0)])
            .line(&[(27.0, 15.0), (21.0, 18.0), (27.0, 21.0)])
            .done(),
        // Open compound: the compound's bracketed frame with its contents.
        "open_comp" => Ic::new(&xi::OPEN_COMP)
            .line(&[(3.0, 6.0), (19.0, 6.0)])
            .line(&[(3.0, 18.0), (19.0, 18.0)])
            .line(&[(4.0, 6.0), (4.0, 18.0)])
            .line(&[(18.0, 6.0), (18.0, 18.0)])
            .pixels(3, 5, 19, 5)
            .pixels(3, 19, 19, 19)
            .pixels(5, 7, 17, 17)
            .pixels(20, 19, 33, 29)
            .done(),
        // Angle: three numbered points, their rays and the arc between.
        "anglemeas" => Ic::new(&xi::ANGLEMEAS)
            .line(&[(11.0, 5.5), (18.0, 10.5)])
            .line(&[(21.0, 13.0), (24.0, 14.0)])
            .line(&[(19.0, 19.0), (10.0, 24.5)])
            .ellipse(18.5, 15.0, 3.5, 4.0)
            .marker(9.0, 5.0, 3.0)
            .fill_rect(24.0, 14.0, 27.0, 16.0, false)
            .marker(9.0, 25.0, 3.0)
            .pixels(3, 3, 7, 10)
            .pixels(28, 11, 33, 19)
            .pixels(2, 19, 7, 27)
            .done(),
        // Pixel drawings in xfig, kept as crisp pixels: the pencil of delete
        // point, the blade of chop, the hatching of area, the books of the
        // library.
        "deletept" => Ic::new(&xi::DELETEPT).pixels(0, 0, 35, 31).done(),
        "chop" => Ic::new(&xi::CHOP).pixels(0, 0, 35, 31).done(),
        "areameas" => Ic::new(&xi::AREAMEAS).pixels(0, 0, 35, 31).done(),
        "library" => Ic::new(&xi::LIBRARY).pixels(0, 0, 72, 31).done(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_icons::render_objects;

    #[test]
    fn traced_bitmaps_have_drawings() {
        for b in TRACED {
            assert!(drawing(b.name).is_some_and(|d| !d.is_empty()), "{}", b.name);
            assert_eq!(size(b.name), (b.width, b.height));
        }
    }

    /// A review sheet: per traced icon, xfig's bitmap, the vector at 1× and
    /// at 3×. `RUSTFIG_ICON_SHEET=path.png cargo test -p rustfig-ui-egui
    /// --lib icon_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn icon_sheet() {
        let path = std::env::var("RUSTFIG_ICON_SHEET").unwrap_or_else(|_| "icon_sheet.png".into());
        let (cw, ch) = (36 * 5 + 16, 32 * 3 + 8);
        let rows = TRACED.len();
        let (w, h) = (cw * 2, ch * rows.div_ceil(2));
        let mut pm = rustfig_render::raster::Pixmap::new(w as u32, h as u32).unwrap();
        pm.data_mut().fill(255);
        let mut put = |x: usize, y: usize, v: u8| {
            if x < w && y < h {
                let o = (y * w + x) * 4;
                let d = pm.data_mut();
                d[o] = 255 - v;
                d[o + 1] = 255 - v;
                d[o + 2] = 255 - v;
            }
        };
        for (i, b) in TRACED.iter().enumerate() {
            let (ox, oy) = ((i % 2) * cw, (i / 2) * ch);
            for y in 0..b.height {
                for x in 0..b.width {
                    if b.get(x, y) {
                        put(ox + x, oy + y, 255);
                    }
                }
            }
            let one = render_objects(drawing(b.name).unwrap(), b.width, b.height, 1.0).unwrap();
            for y in 0..one.size[1] {
                for x in 0..one.size[0] {
                    put(ox + 40 + x, oy + y, one.pixels[y * one.size[0] + x].a());
                }
            }
            let three = render_objects(drawing(b.name).unwrap(), b.width, b.height, 3.0).unwrap();
            for y in 0..three.size[1] {
                for x in 0..three.size[0] {
                    put(ox + 80 + x, oy + y, three.pixels[y * three.size[0] + x].a());
                }
            }
        }
        pm.save_png(&path).unwrap();
    }

    /// A review sheet of the panel's own icons (`ORIGINAL`, in that order,
    /// four to a row): each at 1× and at 3×. `RUSTFIG_PANEL_SHEET=path.png
    /// cargo test -p rustfig-ui-egui --lib panel_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn panel_sheet() {
        let path = std::env::var("RUSTFIG_PANEL_SHEET").unwrap_or_else(|_| "panel_sheet.png".into());
        let (cw, ch) = (36 * 4 + 24, 32 * 3 + 12);
        let per_row = 4;
        let (w, h) = (cw * per_row, ch * ORIGINAL.len().div_ceil(per_row));
        let mut pm = rustfig_render::raster::Pixmap::new(w as u32, h as u32).unwrap();
        pm.data_mut().fill(255);
        let mut put = |x: usize, y: usize, v: u8| {
            if x < w && y < h {
                let o = (y * w + x) * 4;
                let d = pm.data_mut();
                d[o] = 255 - v;
                d[o + 1] = 255 - v;
                d[o + 2] = 255 - v;
            }
        };
        for (i, b) in ORIGINAL.iter().enumerate() {
            let (ox, oy) = ((i % per_row) * cw, (i / per_row) * ch);
            let objs = drawing(b.name).unwrap();
            for (scale, dx) in [(1.0, 0), (3.0, 40)] {
                let img = render_objects(objs.clone(), b.width, b.height, scale).unwrap();
                for y in 0..img.size[1] {
                    for x in 0..img.size[0] {
                        put(ox + dx + x, oy + y, img.pixels[y * img.size[0] + x].a());
                    }
                }
            }
        }
        pm.save_png(&path).unwrap();
    }
}
