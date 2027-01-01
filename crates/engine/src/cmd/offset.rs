//! Derive mode's parallel offset (V16 step 7b, modes.md A7): a copy of the
//! object clicked at a distance, on the side of the click (or both sides).
//! Lines, polygons and boxes are offset exactly with mitered corners (a
//! bevel where the miter would reach past [`MITER_LIMIT`] times the
//! distance); circles and arcs keep their center; boxes stay boxes.
//! Ellipses and splines wait for the Bézier object.

use super::{opt_bool, opt_num, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Point, FIG_PER_CM, FIG_PER_INCH};
use rustfig_model::{Arc, Ellipse, EllipseKind, Object, ObjectKind, PolyKind, Units};
use serde_json::{json, Value};

/// A miter longer than this many distances becomes a bevel (PostScript's
/// default miter limit is 10; 4 keeps sharp corners from shooting out).
pub const MITER_LIMIT: f64 = 4.0;
/// The largest distance, in inches or cm.
pub const MAX_DISTANCE: f64 = 100.0;

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "object.offset",
        label: "Add parallel offset",
        menu: "",
        shortcut: "",
        params: "{\"id\": line, polygon, box, circle or arc, \"x\", \"y\": a point on the side the copy goes (Fig units), \"distance\"?: in inches or cm as the units box shows (default: the indicator's offset_distance), \"both\"?: bool (default: the indicator's offset_both: a copy on each side)}  — add the object's parallel offset: lines, polygons and boxes with mitered corners (beveled past 4 times the distance), circles and arcs around the same center; the copy keeps the object's style. Derive mode's left button. Returns {\"ids\": [...]}",
        mutates: true,
        enabled: super::always,
        run: offset,
    }]
}

fn offset(e: &mut Engine, p: &Value) -> CmdResult {
    let id = super::chop::id_param(p, "id")?;
    let o = super::chop::object(e, id)?;
    let (x, y) = (super::num(p, "x")?, super::num(p, "y")?);
    let dist = match opt_num(p, "distance")? {
        Some(d) if d > 0.0 && d <= MAX_DISTANCE => d,
        Some(_) => {
            return Err(EngineError::bad_params(format!(
                "distance must be above 0 and at most {MAX_DISTANCE}"
            )))
        }
        None => e.indicator.offset_distance,
    };
    if !(dist.is_finite() && dist > 0.0) {
        return Err(EngineError::bad_params("the offset distance is 0"));
    }
    let both = opt_bool(p, "both")?.unwrap_or(e.indicator.offset_both);
    let per_unit = match e.doc().settings.units {
        Units::Inches => FIG_PER_INCH,
        Units::Metric => FIG_PER_CM,
    };
    let d = dist * per_unit;
    let click = Point::new(x, y);
    let side = side_of(&o.kind, click).ok_or_else(|| {
        EngineError::bad_params(
            "the offset works on lines, polygons, boxes, circles and arcs (ellipses and splines not yet)",
        )
    })?;
    let sides: Vec<f64> = if both { vec![1.0, -1.0] } else { vec![side] };
    let mut made = Vec::new();
    for s in sides {
        let kind = offset_kind(&o.kind, s * d)?;
        made.push(kind);
    }
    let mut ids = Vec::new();
    for kind in made {
        ids.push(e.add_object(Object::new(kind)).0);
    }
    e.set_selection(ids.iter().map(|&i| rustfig_model::ObjectId(i)).collect());
    Ok(json!({ "ids": ids }))
}

/// Which side of the object `click` is on: +1 or −1 in the sense
/// [`offset_kind`] takes (for circles and arcs +1 is outward); `None` for a
/// kind the offset does not take.
fn side_of(k: &ObjectKind, click: Point) -> Option<f64> {
    match k {
        ObjectKind::Polyline(l) if l.kind != PolyKind::Picture => {
            let closed = l.kind != PolyKind::Polyline;
            let pts = &l.points;
            let n = pts.len();
            if n < 2 {
                return None;
            }
            let segs = if closed { n } else { n - 1 };
            let mut best: Option<(f64, f64)> = None;
            for i in 0..segs {
                let (a, b) = (*pts.get(i)?, *pts.get((i + 1) % n)?);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let len2 = dx * dx + dy * dy;
                if len2 <= 0.0 {
                    continue;
                }
                let t = (((click.x - a.x) * dx + (click.y - a.y) * dy) / len2).clamp(0.0, 1.0);
                let (fx, fy) = (a.x + t * dx - click.x, a.y + t * dy - click.y);
                let dist2 = fx * fx + fy * fy;
                let cross = dx * (click.y - a.y) - dy * (click.x - a.x);
                if best.is_none_or(|(bd, _)| dist2 < bd) {
                    best = Some((dist2, if cross >= 0.0 { 1.0 } else { -1.0 }));
                }
            }
            best.map(|(_, s)| s)
        }
        ObjectKind::Ellipse(el) if is_circle(el) => {
            let r = el.radii.x;
            let dc = ((click.x - el.center.x).powi(2) + (click.y - el.center.y).powi(2)).sqrt();
            Some(if dc >= r { 1.0 } else { -1.0 })
        }
        ObjectKind::Arc(a) => {
            let r = dist(a.center, a.points[0]);
            Some(if dist(a.center, click) >= r { 1.0 } else { -1.0 })
        }
        _ => None,
    }
}

fn is_circle(e: &Ellipse) -> bool {
    matches!(e.kind, EllipseKind::CircleRadius | EllipseKind::CircleDiameter) || (e.radii.x - e.radii.y).abs() < 0.5
}

fn dist(a: Point, b: Point) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

/// The object `k` offset by `d` Fig units (the sign as [`side_of`] gives).
fn offset_kind(k: &ObjectKind, d: f64) -> Result<ObjectKind, EngineError> {
    match k {
        ObjectKind::Polyline(l) => {
            let closed = l.kind != PolyKind::Polyline;
            let pts = offset_points(&l.points, closed, d)
                .ok_or_else(|| EngineError::bad_params("the line has no length to offset"))?;
            let mut out = l.clone();
            out.points = pts;
            if l.kind == PolyKind::ArcBox && l.radius >= 0 {
                // The corner radius (1/80 inch) grows with an outward box.
                let outward = box_outward(&l.points, d);
                let dr = (d.abs() * 80.0 / FIG_PER_INCH).round() as i32;
                out.radius = if outward {
                    l.radius.saturating_add(dr)
                } else {
                    (l.radius - dr).max(0)
                };
            }
            Ok(ObjectKind::Polyline(out))
        }
        ObjectKind::Ellipse(el) => {
            let r = el.radii.x + d;
            if r < 1.0 {
                return Err(EngineError::bad_params("the circle is smaller than the distance"));
            }
            let mut out = el.clone();
            out.radii = Point::new(r, r);
            out.start = el.center;
            out.end = Point::new(el.center.x + r, el.center.y);
            Ok(ObjectKind::Ellipse(out))
        }
        ObjectKind::Arc(a) => {
            let r0 = dist(a.center, a.points[0]);
            let r = r0 + d;
            if r0 <= 0.0 || r < 1.0 {
                return Err(EngineError::bad_params("the arc is smaller than the distance"));
            }
            let f = r / r0;
            let mut out: Arc = a.clone();
            for q in &mut out.points {
                *q = Point::new(a.center.x + (q.x - a.center.x) * f, a.center.y + (q.y - a.center.y) * f);
            }
            Ok(ObjectKind::Arc(out))
        }
        _ => Err(EngineError::bad_params(
            "the offset works on lines, polygons, boxes, circles and arcs",
        )),
    }
}

/// Whether offsetting the closed `pts` by `d` grows them (the offset goes
/// to the left of each segment; the polygon's orientation decides).
fn box_outward(pts: &[Point], d: f64) -> bool {
    let n = pts.len();
    let mut area2 = 0.0;
    for i in 0..n {
        if let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) {
            area2 += a.x * b.y - b.x * a.y;
        }
    }
    // y grows downwards: a positive sum runs clockwise on screen, and the
    // normal (-dy, dx) of its segments points inside.
    (area2 > 0.0) == (d < 0.0)
}

/// The left normal of `a`→`b` (unit), in Fig coordinates.
fn normal(a: Point, b: Point) -> Option<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt();
    (len > 1e-9).then_some((-dy / len, dx / len))
}

/// `pts` offset by `d` to the left of their direction (the side where the
/// cross product of a segment and a point is positive is +): mitered
/// corners, a bevel past [`MITER_LIMIT`]; zero-length segments are skipped.
pub fn offset_points(pts: &[Point], closed: bool, d: f64) -> Option<Vec<Point>> {
    // Without repeated points (a zero-length segment has no direction).
    let mut p: Vec<Point> = Vec::with_capacity(pts.len());
    for &q in pts {
        if p.last().is_none_or(|l: &Point| dist(*l, q) > 1e-9) {
            p.push(q);
        }
    }
    if closed && p.len() > 1 && p.first().zip(p.last()).is_some_and(|(a, b)| dist(*a, *b) <= 1e-9) {
        p.pop();
    }
    let n = p.len();
    if n < 2 || (closed && n < 3) {
        return None;
    }
    // The positive side of the cross product (`side_of`) is the normal
    // (-dy, dx).
    let nrm = normal;
    let segs = if closed { n } else { n - 1 };
    let mut normals = Vec::with_capacity(segs);
    for i in 0..segs {
        normals.push(nrm(*p.get(i)?, *p.get((i + 1) % n)?)?);
    }
    let shifted = |q: Point, (nx, ny): (f64, f64)| Point::new(q.x + nx * d, q.y + ny * d);
    let mut out = Vec::with_capacity(n + 4);
    for j in 0..n {
        let q = *p.get(j)?;
        let (before, after) = if closed {
            (normals.get((j + segs - 1) % segs)?, normals.get(j % segs)?)
        } else if j == 0 {
            out.push(shifted(q, *normals.first()?));
            continue;
        } else if j == n - 1 {
            out.push(shifted(q, *normals.last()?));
            continue;
        } else {
            (normals.get(j - 1)?, normals.get(j)?)
        };
        let (n1, n2) = (*before, *after);
        let (bx, by) = (n1.0 + n2.0, n1.1 + n2.1);
        let cos_half2 = (bx * bx + by * by) / 4.0;
        if cos_half2 < 1e-12 {
            // A full turn back: a bevel across the end.
            out.push(shifted(q, n1));
            out.push(shifted(q, n2));
            continue;
        }
        // The miter point: along the bisector, |d| / cos(half angle) away.
        let miter = 1.0 / cos_half2.sqrt();
        if miter > MITER_LIMIT {
            out.push(shifted(q, n1));
            out.push(shifted(q, n2));
        } else {
            let len = (bx * bx + by * by).sqrt();
            let (ux, uy) = (bx / len, by / len);
            out.push(Point::new(q.x + ux * d * miter, q.y + uy * d * miter));
        }
    }
    // Fig keeps whole units.
    Some(out.into_iter().map(|q| Point::new(q.x.round(), q.y.round())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_model::Polyline;

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_line_moves_to_the_side_of_the_click() {
        let line = [pt(0.0, 0.0), pt(1000.0, 0.0)];
        // Click below (y down): the copy is below.
        let s = side_of(
            &ObjectKind::Polyline(Polyline::new(PolyKind::Polyline, Default::default(), line.to_vec())),
            pt(500.0, 300.0),
        )
        .unwrap();
        let o = offset_points(&line, false, s * 100.0).unwrap();
        assert_eq!(o, [pt(0.0, 100.0), pt(1000.0, 100.0)]);
    }

    #[test]
    fn corners_are_mitered_and_sharp_ones_beveled() {
        // A right angle: the corner point moves diagonally by d·√2.
        let l = [pt(0.0, 0.0), pt(1000.0, 0.0), pt(1000.0, 1000.0)];
        let o = offset_points(&l, false, -100.0).unwrap();
        assert_eq!(o, [pt(0.0, -100.0), pt(1100.0, -100.0), pt(1100.0, 1000.0)]);
        // A very sharp turn: two points (bevel), not one far away.
        let v = [pt(0.0, 0.0), pt(1000.0, 0.0), pt(0.0, 50.0)];
        assert_eq!(offset_points(&v, false, 100.0).unwrap().len(), 4);
    }

    #[test]
    fn a_box_grows_or_shrinks_and_stays_a_box() {
        let b = [pt(0.0, 0.0), pt(1000.0, 0.0), pt(1000.0, 500.0), pt(0.0, 500.0)];
        let poly = Polyline::new(PolyKind::Box, Default::default(), b.to_vec());
        let k = ObjectKind::Polyline(poly);
        let out = side_of(&k, pt(500.0, -200.0)).unwrap();
        let ObjectKind::Polyline(g) = offset_kind(&k, out * 100.0).unwrap() else {
            panic!()
        };
        assert_eq!(g.kind, PolyKind::Box);
        assert_eq!(
            g.points,
            [
                pt(-100.0, -100.0),
                pt(1100.0, -100.0),
                pt(1100.0, 600.0),
                pt(-100.0, 600.0)
            ]
        );
        let inn = side_of(&k, pt(500.0, 250.0)).unwrap();
        let ObjectKind::Polyline(s) = offset_kind(&k, inn * 100.0).unwrap() else {
            panic!()
        };
        assert_eq!(
            s.points,
            [pt(100.0, 100.0), pt(900.0, 100.0), pt(900.0, 400.0), pt(100.0, 400.0)]
        );
    }

    #[test]
    fn degenerate_input_is_refused() {
        assert!(offset_points(&[pt(1.0, 1.0), pt(1.0, 1.0)], false, 10.0).is_none());
        assert!(offset_points(&[pt(0.0, 0.0), pt(1.0, 0.0)], true, 10.0).is_none());
        assert!(offset_points(&[], false, 10.0).is_none());
    }
}
