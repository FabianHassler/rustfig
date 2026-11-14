//! Arrowhead outlines, as fig2dev draws them.
//
// Ported from fig2dev bound.c (`arrow_shapes`, `calc_arrow`) and the arrow
// painting in dev/genps.c, and the clip area of xfig's u_draw.c (`calc_arrow`,
// `clip_arrows`) (xfig licence, see LICENSE-xfig).

use crate::geom::{stroke_width, Point};

/// How an arrowhead is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowFill {
    /// Outline only (stick, wye, bar and fork arrows).
    None,
    /// Filled with white ("hollow" arrows).
    White,
    /// Filled with the pen colour.
    Pen,
}

/// An arrow as stored in a Fig file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowSpec {
    /// Type 0–14.
    pub kind: i32,
    /// 0 hollow, 1 filled (for types 13 and 14: the second variant).
    pub style: i32,
    /// Outline thickness in 1/80 inch.
    pub thickness: f64,
    /// Width in Fig units.
    pub width: f64,
    /// Length in Fig units.
    pub height: f64,
}

/// An arrowhead ready to paint.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowShape {
    /// Outline points.
    pub outline: Vec<Point>,
    /// Whether the outline is stroked as a closed path.
    pub closed: bool,
    pub fill: ArrowFill,
    /// A part filled with the pen colour on top of a white fill (types 9).
    pub pen_part: Option<Vec<Point>>,
    /// Where the line should end so it does not poke through the head, for code that splits
    /// lines (the drawing clips with [`ArrowShape::clip`] instead).
    pub line_end: Point,
    /// The region where the line is not drawn (xfig's `clip_arrows`: the window minus this
    /// polygon, nonzero rule): the head's front and a box around the line beyond its back, so a
    /// thick line ends at the head as xfig and fig2dev draw it. Empty: no clip (xfig's reverse
    /// triangle, whose head covers the line).
    pub clip: Vec<Point>,
}

/// One entry of fig2dev's `arrow_shapes[]` (bound.c), indexed by `2 * type + style`: the one
/// table of arrowhead shapes, read by fig2dev's C-exact `calc_arrow` and by [`arrowhead`].
/// Points are in units of (length, width), the tip at (0, 0) and the line arriving along
/// negative x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowShapeDef {
    /// Which point is the tip.
    pub tipno: usize,
    /// The point at which C's clip region starts.
    pub startclip: usize,
    /// Fill with `points` (true) or with `fillpoints`.
    pub simplefill: bool,
    /// Half-wide arrowhead, shifted to cover the line.
    pub half: bool,
    /// Acuteness of the tip (smaller angle, larger tipmv); 0 blunt, negative: no adjustment.
    pub tipmv: f64,
    /// The outline (C's `numpts` points); empty for the circles, made in code.
    pub points: &'static [Point],
    /// The part filled with the pen color, if not `simplefill`.
    pub fillpoints: &'static [Point],
    /// xfig's clip area (`u_draw.c` `arrow_shapes` and `calc_arrow`): the first three points of
    /// xfig's outline, in its order (the tip's x is 0 for every head); `None` where xfig needs no
    /// clip (the reverse triangle covers the line) and for the circles.
    pub xfig_clip: Option<[Point; 3]>,
}

const fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

const fn shape(
    tipno: usize,
    startclip: usize,
    half: bool,
    tipmv: f64,
    points: &'static [Point],
    xfig_clip: Option<[Point; 3]>,
) -> ArrowShapeDef {
    ArrowShapeDef {
        tipno,
        startclip,
        simplefill: true,
        half,
        tipmv,
        points,
        fillpoints: &[],
        xfig_clip,
    }
}

const STICK: &[Point] = &[p(-1.0, -0.5), p(0.0, 0.0), p(-1.0, 0.5)];
const TRIANGLE: &[Point] = &[p(-1.0, 0.5), p(0.0, 0.0), p(-1.0, -0.5), p(-1.0, 0.5)];
const CONCAVE: &[Point] = &[p(-1.25, 0.5), p(0.0, 0.0), p(-1.25, -0.5), p(-1.0, 0.0), p(-1.25, 0.5)];
const CONVEX: &[Point] = &[p(-0.75, 0.5), p(0.0, 0.0), p(-0.75, -0.5), p(-1.0, 0.0), p(-0.75, 0.5)];
const DIAMOND: &[Point] = &[p(-0.5, 0.5), p(0.0, 0.0), p(-0.5, -0.5), p(-1.0, 0.0), p(-0.5, 0.5)];
const SQUARE: &[Point] = &[p(-1.0, 0.5), p(0.0, 0.5), p(0.0, -0.5), p(-1.0, -0.5), p(-1.0, 0.5)];
const REVERSE: &[Point] = &[p(0.0, 0.5), p(0.0, -0.5), p(-1.0, 0.0), p(0.0, 0.5)];
const HALF_TRIANGLE: &[Point] = &[p(-1.0, 0.5), p(0.0, 0.0), p(-1.0, 0.0), p(-1.0, 0.5)];
const HALF_CONCAVE: &[Point] = &[p(-1.25, 0.5), p(0.0, 0.0), p(-1.0, 0.0), p(-1.25, 0.5)];
const HALF_CONVEX: &[Point] = &[p(-0.75, 0.5), p(0.0, 0.0), p(-1.0, 0.0), p(-0.75, 0.5)];

const X_STICK: Option<[Point; 3]> = Some([p(-1.0, 0.5), p(0.0, 0.0), p(-1.0, -0.5)]);
const X_CONCAVE: Option<[Point; 3]> = Some([p(-1.25, 0.5), p(0.0, 0.0), p(-1.25, -0.5)]);
const X_SQUARE: Option<[Point; 3]> = Some([p(-1.0, 0.5), p(0.0, 0.5), p(0.0, -0.5)]);

/// `arrow_shapes[]`, indexed by `2 * type + style`.
pub const ARROW_SHAPES: [ArrowShapeDef; 30] = [
    // type 0
    shape(1, 0, false, 2.15, STICK, X_STICK),
    // placeholder for type 0 filled: fig2dev repeats the stick (malicious files might choose
    // it); xfig keeps an empty entry and draws no head
    shape(1, 0, false, 2.15, STICK, X_STICK),
    // type 1a simple triangle, 1b filled
    shape(1, 2, false, 2.1, TRIANGLE, X_STICK),
    shape(1, 2, false, 2.1, TRIANGLE, X_STICK),
    // type 2a concave spearhead, 2b filled
    shape(1, 2, false, 2.6, CONCAVE, X_CONCAVE),
    shape(1, 2, false, 2.6, CONCAVE, X_CONCAVE),
    // type 3a convex spearhead, 3b filled
    shape(
        1,
        2,
        false,
        1.5,
        CONVEX,
        Some([p(-0.75, 0.5), p(0.0, 0.0), p(-0.75, -0.5)]),
    ),
    shape(
        1,
        2,
        false,
        1.5,
        CONVEX,
        Some([p(-0.75, 0.5), p(0.0, 0.0), p(-0.75, -0.5)]),
    ),
    // type 4a diamond, 4b filled
    shape(
        1,
        2,
        false,
        1.15,
        DIAMOND,
        Some([p(-0.5, 0.5), p(0.0, 0.0), p(-0.5, -0.5)]),
    ),
    shape(
        1,
        2,
        false,
        1.15,
        DIAMOND,
        Some([p(-0.5, 0.5), p(0.0, 0.0), p(-0.5, -0.5)]),
    ),
    // type 5a/b circle, handled in code
    shape(0, 0, false, 0.0, &[], None),
    shape(0, 0, false, 0.0, &[], None),
    // type 6a/b half circle, handled in code
    shape(0, 0, false, -1.0, &[], None),
    shape(0, 0, false, -1.0, &[], None),
    // type 7a square, 7b filled
    shape(1, 3, false, 0.0, SQUARE, X_SQUARE),
    shape(1, 3, false, 0.0, SQUARE, X_SQUARE),
    // type 8a reverse triangle, 8b filled
    shape(1, 1, false, 0.0, REVERSE, None),
    shape(1, 1, false, 0.0, REVERSE, None),
    // type 9a top-half filled concave spearhead
    ArrowShapeDef {
        simplefill: false,
        fillpoints: &[p(-1.25, -0.5), p(0.0, 0.0), p(-1.0, 0.0)],
        ..shape(1, 2, false, 2.6, CONCAVE, X_CONCAVE)
    },
    // type 9b bottom-half filled concave spearhead
    ArrowShapeDef {
        simplefill: false,
        fillpoints: &[p(-1.25, 0.5), p(0.0, 0.0), p(-1.0, 0.0)],
        ..shape(1, 2, false, 2.6, CONCAVE, X_CONCAVE)
    },
    // type 10o top-half simple triangle, 10f filled
    shape(
        1,
        2,
        true,
        2.5,
        HALF_TRIANGLE,
        Some([p(-1.0, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    shape(
        1,
        2,
        true,
        2.5,
        HALF_TRIANGLE,
        Some([p(-1.0, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    // type 11o top-half concave spearhead, 11f filled
    shape(
        1,
        2,
        true,
        3.5,
        HALF_CONCAVE,
        Some([p(-1.25, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    shape(
        1,
        2,
        true,
        3.5,
        HALF_CONCAVE,
        Some([p(-1.25, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    // type 12o top-half convex spearhead, 12f filled
    shape(
        1,
        2,
        true,
        2.5,
        HALF_CONVEX,
        Some([p(-0.75, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    shape(
        1,
        2,
        true,
        2.5,
        HALF_CONVEX,
        Some([p(-0.75, 0.5), p(0.0, 0.0), p(-1.0, 0.0)]),
    ),
    // type 13a "wye"
    shape(
        0,
        0,
        false,
        -1.0,
        &[p(0.0, -0.5), p(-1.0, 0.0), p(0.0, 0.5)],
        Some([p(0.0, 0.5), p(-1.0, 0.0), p(0.0, -0.5)]),
    ),
    // type 13b bar (xfig's two points and its zeroed third)
    shape(
        1,
        0,
        false,
        0.0,
        &[p(0.0, -0.5), p(0.0, 0.5)],
        Some([p(0.0, 0.5), p(0.0, -0.5), p(0.0, 0.0)]),
    ),
    // type 14a two-prong fork
    shape(
        0,
        0,
        false,
        -1.0,
        &[p(0.0, -0.5), p(-1.0, -0.5), p(-1.0, 0.5), p(0.0, 0.5)],
        Some([p(0.0, 0.5), p(-1.0, 0.5), p(-1.0, -0.5)]),
    ),
    // type 14b backward two-prong fork
    shape(
        1,
        0,
        false,
        0.0,
        &[p(-1.0, -0.5), p(0.0, -0.5), p(0.0, 0.5), p(-1.0, 0.5)],
        X_SQUARE,
    ),
];

/// Where a line ends behind a head of this index, in units of the head's length (for code
/// that splits lines; the drawing clips): at the tip for the stick and the bar, else at the
/// head's back.
fn line_end_factor(index: usize) -> f64 {
    if matches!(index, 0 | 1 | 27) {
        0.0
    } else {
        1.0
    }
}

/// How far xfig's clip box reaches beyond the line's half width (`halfthick`; xfig adds a
/// screen pixel, fig2dev 3 units).
const CLIP_MARGIN: f64 = 3.0;
/// xfig's `ZOOM_FACTOR` pixel past the tip, in Fig units at 80 pixels per inch.
const FIG_PER_PIXEL: f64 = 15.0;

/// Number of arrow types (0–14).
pub const ARROW_TYPES: i32 = 15;

/// Builds the arrowhead for a line ending at `tip`, arriving from `from`.
/// `line_thickness` is the line's thickness in 1/80 inch (half-width heads
/// sit flush with it). Returns `None` for an invalid arrow, as fig2dev
/// ignores those: a type or style out of range, or zero width (except
/// circles).
pub fn arrowhead(tip: Point, from: Point, a: &ArrowSpec, line_thickness: f64) -> Option<ArrowShape> {
    let (wd, len) = (a.width, a.height);
    if !(0..ARROW_TYPES).contains(&a.kind) || !(0..=1).contains(&a.style) || !wd.is_finite() || !len.is_finite() {
        return None;
    }
    let circle = a.kind == 5 || a.kind == 6;
    if wd.abs() < 1e-2 && !circle {
        return None;
    }
    let d = (tip - from).normalized();
    if d == Point::ZERO {
        return None;
    }
    // Screen frame: x along the line towards the tip, y to its right.
    let n = Point::new(-d.y, d.x);
    let thk = stroke_width(a.thickness);
    let line_thk = stroke_width(line_thickness);
    let index = (2 * a.kind + a.style) as usize;
    let fill = if a.style == 1 { ArrowFill::Pen } else { ArrowFill::White };

    if circle {
        // Circles and half circles, approximated with 40 points.
        let radius = len / 2.0;
        // Type 5 moves the tip back by half the outline (a blunt end).
        let end = if a.kind == 5 { tip - d * (thk / 2.0) } else { tip };
        let (centre, sweep) = if a.kind == 5 {
            (end - d * radius, std::f64::consts::TAU)
        } else {
            (end, std::f64::consts::PI)
        };
        // Start at the side, sweep through the back (away from the tip).
        let start = if a.kind == 5 { 0.0 } else { std::f64::consts::FRAC_PI_2 };
        let outline = (0..40)
            .map(|i| {
                let t = start + sweep * f64::from(i) / 39.0;
                centre + d * (radius * t.cos()) + n * (radius * t.sin())
            })
            .collect();
        // xfig's clip: a box from the centre forward, as wide as the circle or the line.
        let halfthick = line_thk / 2.0 + CLIP_MARGIN;
        let r = radius + thk / 2.0;
        let (miny, maxy) = ((-halfthick).min(-r), halfthick.max(r));
        let at = |x: f64, y: f64| centre + d * x + n * y;
        let clip = vec![
            at(0.0, -r),
            at(0.0, miny),
            at(r + halfthick, miny),
            at(r + halfthick, maxy),
            at(0.0, maxy),
        ];
        return Some(ArrowShape {
            outline,
            closed: a.kind == 5,
            fill,
            pen_part: None,
            line_end: if a.kind == 5 { centre } else { centre - d * radius },
            clip,
        });
    }

    let s = ARROW_SHAPES.get(index).filter(|s| !s.points.is_empty())?;
    // How far the stroked tip pokes beyond the end of the line (miter).
    let lpt = if s.tipmv > 0.0 {
        thk * (wd * wd + s.tipmv * s.tipmv * len * len).sqrt() / 2.0 / wd.abs()
    } else if s.tipmv == 0.0 {
        thk / 2.0
    } else {
        0.0
    };
    let end = tip - d * lpt;
    let offset = if s.half { (line_thk - thk) / 2.0 } else { 0.0 };
    let place = |q: &Point| end + d * (q.x * len) + n * (q.y * wd - offset);
    let outline: Vec<Point> = s.points.iter().map(place).collect();
    let closed = a.kind != 0 && a.kind < 13;
    let pen_part = (!s.simplefill).then(|| s.fillpoints.iter().map(place).collect());
    let line_end = end - d * (line_end_factor(index) * len);
    // xfig's clip region, from its own points (their order decides the polygon).
    let halfthick = line_thk / 2.0 + CLIP_MARGIN;
    let ys = s.points.iter().chain(s.fillpoints).map(|q| q.y * wd - offset);
    let miny = ys.clone().fold(-halfthick, f64::min);
    let maxy = ys.fold(halfthick, f64::max);
    let clip = s.xfig_clip.map_or_else(Vec::new, |pts| {
        let at_end = |x: f64, y: f64| end + d * x + n * y;
        let at_tip = |x: f64, y: f64| tip + d * x + n * y;
        // Every head's tip is at x 0.
        let front = halfthick + FIG_PER_PIXEL;
        let mut v: Vec<Point> = pts.iter().map(|q| at_end(q.x * len, q.y * wd - offset)).collect();
        v.push(at_end(pts[2].x * len, miny));
        v.push(at_tip(front, miny));
        v.push(at_tip(front, maxy));
        v.push(at_end(pts[0].x * len, maxy));
        v
    });
    let fill = match a.kind {
        0 | 13 | 14 => ArrowFill::None,
        9 => ArrowFill::White,
        _ => fill,
    };
    Some(ArrowShape {
        outline,
        closed,
        fill,
        pen_part,
        line_end,
        clip,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: i32, style: i32) -> ArrowSpec {
        ArrowSpec {
            kind,
            style,
            thickness: 0.0,
            width: 40.0,
            height: 80.0,
        }
    }

    #[test]
    fn clip_regions_follow_xfig() {
        let tip = Point::new(100.0, 0.0);
        // A stick: the V's front plus a box around the line up to past the tip.
        let a = arrowhead(tip, Point::ZERO, &spec(0, 0), 4.0).unwrap();
        assert_eq!(a.clip.len(), 7);
        assert_eq!(a.clip[1], tip);
        // The line (45 wide) is wider than the head (40): the box takes its half width.
        assert!(
            a.clip.iter().any(|p| (p.y - (22.5 + CLIP_MARGIN)).abs() < 1e-9),
            "{:?}",
            a.clip
        );
        assert!(a
            .clip
            .iter()
            .all(|p| p.x <= 100.0 + 22.5 + CLIP_MARGIN + FIG_PER_PIXEL + 1e-9));
        // The filled stick (a placeholder in xfig) clips as the stick.
        assert_eq!(arrowhead(tip, Point::ZERO, &spec(0, 1), 4.0).unwrap().clip, a.clip);
        // xfig does not clip at a reverse triangle; circles get a box from the centre.
        assert!(arrowhead(tip, Point::ZERO, &spec(8, 0), 4.0).unwrap().clip.is_empty());
        assert_eq!(arrowhead(tip, Point::ZERO, &spec(5, 1), 4.0).unwrap().clip.len(), 5);
    }

    #[test]
    fn triangle_arrow() {
        let a = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(1, 1), 1.0).unwrap();
        assert!(a.closed);
        assert_eq!(a.fill, ArrowFill::Pen);
        assert!(a.line_end.dist(Point::new(20.0, 0.0)) < 1e-9);
        assert_eq!(a.outline.len(), 4);
    }

    #[test]
    fn tip_moves_back_by_the_miter() {
        // fig2dev: lpt = thk * sqrt(wd² + tipmv² len²) / 2 / wd.
        let s = ArrowSpec {
            thickness: 2.0,
            ..spec(1, 0)
        };
        let a = arrowhead(Point::new(1000.0, 0.0), Point::ZERO, &s, 1.0).unwrap();
        let thk = stroke_width(2.0);
        let lpt = thk * (40.0f64 * 40.0 + 2.1 * 2.1 * 80.0 * 80.0).sqrt() / 2.0 / 40.0;
        let tip = a.outline[1];
        assert!((tip.x - (1000.0 - lpt)).abs() < 1e-9, "{tip:?}");
    }

    #[test]
    fn diamond_is_type_4_and_square_type_7() {
        let d = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(4, 0), 1.0).unwrap();
        assert_eq!(d.outline.len(), 5);
        assert!(d.outline.iter().any(|p| (p.x - 20.0).abs() < 1e-9 && p.y.abs() < 1e-9));
        let s = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(7, 1), 1.0).unwrap();
        assert!(s
            .outline
            .iter()
            .any(|p| (p.x - 100.0).abs() < 1e-9 && (p.y - 20.0).abs() < 1e-9));
    }

    #[test]
    fn circles_and_open_shapes() {
        let c = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(5, 0), 1.0).unwrap();
        assert_eq!(c.outline.len(), 40);
        assert!(c.line_end.dist(Point::new(60.0, 0.0)) < 1e-9);
        let h = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(6, 1), 1.0).unwrap();
        assert!(!h.closed);
        assert!(h.outline.iter().all(|p| p.x <= 100.0 + 1e-9));
        let w = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(13, 0), 1.0).unwrap();
        assert_eq!(w.fill, ArrowFill::None);
        let half = arrowhead(Point::new(100.0, 0.0), Point::ZERO, &spec(9, 1), 1.0).unwrap();
        assert_eq!(half.fill, ArrowFill::White);
        assert_eq!(half.pen_part.map(|p| p.len()), Some(3));
    }

    #[test]
    fn invalid_arrows_are_ignored() {
        assert!(arrowhead(Point::ZERO, Point::ZERO, &spec(1, 1), 1.0).is_none());
        for (k, s) in [(-1, 0), (15, 0), (1, 2), (1, -1)] {
            assert!(arrowhead(Point::new(5.0, 5.0), Point::ZERO, &spec(k, s), 1.0).is_none());
        }
        let zero = ArrowSpec {
            width: 0.0,
            ..spec(1, 0)
        };
        assert!(arrowhead(Point::new(5.0, 5.0), Point::ZERO, &zero, 1.0).is_none());
        let nan = ArrowSpec {
            height: f64::NAN,
            ..spec(1, 0)
        };
        assert!(arrowhead(Point::new(5.0, 5.0), Point::ZERO, &nan, 1.0).is_none());
    }

    #[test]
    fn all_kinds_build() {
        for k in 0..ARROW_TYPES {
            for s in 0..2 {
                assert!(
                    arrowhead(Point::new(5.0, 5.0), Point::ZERO, &spec(k, s), 3.0).is_some(),
                    "{k} {s}"
                );
            }
        }
    }
}
