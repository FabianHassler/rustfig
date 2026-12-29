//! Fillet (V16, Trim mode's right button; RustFig's own): round a corner
//! of a line, polygon or box, or round the meeting of two lines with an
//! arc between them. The radius is the indicator's Fillet Radius (inches
//! or cm, as the units box shows); 0 makes two lines meet in a corner.

use super::chop::{bad, id_param, object};
use super::{num, opt_num, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Point, FIG_PER_CM, FIG_PER_INCH};
use rustfig_model::{Arc, Object, ObjectId, ObjectKind, PolyKind, Polyline, Units};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// The largest radius accepted, in inches or cm.
pub(crate) const MAX_RADIUS: f64 = 100.0;
/// The arc of a rounded corner gets a point every this many radians.
const STEP: f64 = PI / 18.0;
/// Corners straighter or sharper than this (radians from straight or
/// from folded back) cannot be rounded.
const MIN_TURN: f64 = 1e-3;

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "object.fillet",
        label: "Fillet",
        menu: "",
        shortcut: "",
        params: "{\"id\", \"x\", \"y\", \"id2\"?, \"x2\"?, \"y2\"?, \"radius\"?: inches or cm as the units box shows (default: the indicator's fillet_radius)}  — without id2: round the corner of a line, polygon or box nearest to (x, y) with points along the arc (a box becomes a polygon). With id2: two open lines, each clicked on the segment at (x, y) and (x2, y2): both are trimmed or extended to where those segments' lines meet and joined there by an arc of the radius (a new object with the first line's style); radius 0 makes them meet in a corner. Returns {\"ids\"}",
        mutates: true,
        enabled: super::always,
        run: fillet,
    }]
}

fn fillet(e: &mut Engine, p: &Value) -> CmdResult {
    let id = id_param(p, "id")?;
    let at = Point::new(num(p, "x")?, num(p, "y")?);
    let radius = match opt_num(p, "radius")? {
        Some(r) if (0.0..=MAX_RADIUS).contains(&r) => r,
        Some(_) => return Err(bad(format!("radius must be 0 to {MAX_RADIUS}"))),
        None => e.indicator.fillet_radius.clamp(0.0, MAX_RADIUS),
    };
    let per_unit = match e.doc().settings.units {
        Units::Inches => FIG_PER_INCH,
        Units::Metric => FIG_PER_CM,
    };
    let r = radius * per_unit;
    match super::param(p, "id2") {
        None | Some(Value::Null) => corner(e, id, at, r),
        Some(_) => {
            let id2 = id_param(p, "id2")?;
            let at2 = Point::new(num(p, "x2")?, num(p, "y2")?);
            two_lines(e, (id, at), (id2, at2), r)
        }
    }
}

fn round(p: Point) -> Point {
    Point::new(p.x.round(), p.y.round())
}

/// The tangent points and the circle's center of a fillet of radius `r`
/// at `x`, between the directions `u` and `v` (unit vectors pointing away
/// from `x` along the two sides), with the most each side can give.
fn fillet_geometry(
    x: Point,
    u: Point,
    v: Point,
    r: f64,
    room: (f64, f64),
) -> Result<(Point, Point, Point), EngineError> {
    let cos = u.dot(v).clamp(-1.0, 1.0);
    let theta = cos.acos();
    if !(MIN_TURN..=PI - MIN_TURN).contains(&theta) {
        return Err(bad("the two sides are in line: there is no corner to round"));
    }
    let half = theta / 2.0;
    let t = r / half.tan();
    if t > room.0 + 0.5 || t > room.1 + 0.5 {
        return Err(bad("the radius is too large for this corner"));
    }
    let center = x + (u + v).normalized() * (r / half.sin());
    Ok((x + u * t, x + v * t, center))
}

/// Points along the arc from `a` to `b` around `c` (the shorter way),
/// `a` and `b` included.
fn arc_points(a: Point, b: Point, c: Point) -> Vec<Point> {
    let (va, vb) = (a - c, b - c);
    let r = va.len();
    let a0 = va.y.atan2(va.x);
    let sweep = va.cross(vb).atan2(va.dot(vb));
    let n = ((sweep.abs() / STEP).ceil() as usize).clamp(2, 64);
    let mut out: Vec<Point> = (0..=n)
        .map(|i| {
            let ang = a0 + sweep * i as f64 / n as f64;
            round(c + Point::new(ang.cos(), ang.sin()) * r)
        })
        .collect();
    out.dedup();
    out
}

/// One polyline's corner rounded with points along the arc.
fn corner(e: &mut Engine, id: ObjectId, at: Point, r: f64) -> CmdResult {
    let o = object(e, id)?;
    let ObjectKind::Polyline(l) = &o.kind else {
        return Err(bad("fillet rounds a corner of a line, polygon or box"));
    };
    let closed = match l.kind {
        PolyKind::Polyline => false,
        PolyKind::Polygon | PolyKind::Box => true,
        PolyKind::ArcBox | PolyKind::Picture => {
            return Err(bad("fillet rounds a corner of a line, polygon or box"));
        }
    };
    if r <= 0.0 {
        return Err(bad("the fillet radius is 0: the corner stays as it is"));
    }
    let mut pts = l.points.clone();
    pts.dedup();
    if closed && pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return Err(bad("the line has no corner"));
    }
    let range = if closed { 0..n } else { 1..n - 1 };
    let Some(k) = range.min_by(|a, b| {
        let (da, db) = (
            pts.get(*a).map_or(f64::MAX, |q| q.dist(at)),
            pts.get(*b).map_or(f64::MAX, |q| q.dist(at)),
        );
        da.total_cmp(&db)
    }) else {
        return Err(bad("the line has no corner"));
    };
    let (Some(&x), Some(&a), Some(&b)) = (pts.get(k), pts.get((k + n - 1) % n), pts.get((k + 1) % n)) else {
        return Err(bad("the line has no corner"));
    };
    let (u, v) = ((a - x).normalized(), (b - x).normalized());
    let (t1, t2, c) = fillet_geometry(x, u, v, r, (a.dist(x), b.dist(x)))?;
    let arc = arc_points(t1, t2, c);
    let mut new_pts: Vec<Point> = Vec::with_capacity(n + arc.len());
    new_pts.extend(pts.iter().take(k).copied());
    new_pts.extend(arc);
    new_pts.extend(pts.iter().skip(k + 1).copied());
    new_pts.dedup();
    let Some(obj) = e.doc_mut().get_mut(id) else {
        return Err(EngineError::not_found(format!("no top-level object with id {}", id.0)));
    };
    if let ObjectKind::Polyline(pl) = &mut obj.kind {
        if pl.kind == PolyKind::Box {
            pl.kind = PolyKind::Polygon;
        }
        pl.points = new_pts;
    }
    e.set_selection(vec![id]);
    Ok(json!({"ids": [id.0]}))
}

/// The clicked segment of an open line: its index and the line's points.
fn clicked_segment(e: &Engine, id: ObjectId, at: Point) -> Result<(Polyline, usize), EngineError> {
    let o = object(e, id)?;
    let ObjectKind::Polyline(l) = o.kind else {
        return Err(bad("fillet joins two open lines"));
    };
    if l.kind != PolyKind::Polyline || l.points.len() < 2 {
        return Err(bad("fillet joins two open lines"));
    }
    let seg = l
        .points
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] != w[1])
        .map(|(i, w)| (i, rustfig_geom::dist_to_polyline(at, w, false)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
        .ok_or_else(|| bad("the line has no length"))?;
    Ok((l, seg))
}

/// What is kept of a line clicked on segment `i` when its end moves to
/// `x` on that segment's line: the points, the direction from `x` into the
/// kept part, the length the fillet may use, and whether `x` is the last
/// point (otherwise the first).
struct Kept {
    points: Vec<Point>,
    dir: Point,
    room: f64,
    at_end: bool,
}

fn keep(l: &Polyline, i: usize, at: Point, x: Point) -> Result<Kept, EngineError> {
    let (Some(&a), Some(&b)) = (l.points.get(i), l.points.get(i + 1)) else {
        return Err(bad("the line has no such segment"));
    };
    let d = b - a;
    let len2 = d.dot(d);
    if len2 < 1e-9 {
        return Err(bad("the line has no length"));
    }
    let (sc, sx) = ((at - a).dot(d) / len2, (x - a).dot(d) / len2);
    let len = len2.sqrt();
    if sx >= sc {
        // The click is before the meeting point: keep the start.
        let mut points: Vec<Point> = l.points.iter().take(i + 1).copied().collect();
        points.push(x);
        Ok(Kept {
            points,
            dir: (a - b).normalized(),
            room: sx * len,
            at_end: true,
        })
    } else {
        let mut points = vec![x];
        points.extend(l.points.iter().skip(i + 1).copied());
        Ok(Kept {
            points,
            dir: (b - a).normalized(),
            room: (1.0 - sx) * len,
            at_end: false,
        })
    }
}

/// Two open lines trimmed or extended to meet, joined by an arc.
fn two_lines(e: &mut Engine, first: (ObjectId, Point), second: (ObjectId, Point), r: f64) -> CmdResult {
    if first.0 == second.0 {
        return Err(bad("pick two different lines (one line's corner: click near it)"));
    }
    let (l1, i1) = clicked_segment(e, first.0, first.1)?;
    let (l2, i2) = clicked_segment(e, second.0, second.1)?;
    let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) = (
        l1.points.get(i1),
        l1.points.get(i1 + 1),
        l2.points.get(i2),
        l2.points.get(i2 + 1),
    ) else {
        return Err(bad("the lines have no such segments"));
    };
    let (da, db) = (a1 - a0, b1 - b0);
    let den = da.cross(db);
    if den.abs() < 1e-9 * da.len() * db.len() {
        return Err(bad("the lines are parallel: they never meet"));
    }
    let x = a0 + da * ((b0 - a0).cross(db) / den);
    if !x.is_finite() || x.x.abs() > 1.0e8 || x.y.abs() > 1.0e8 {
        return Err(bad("the lines meet too far away"));
    }
    let k1 = keep(&l1, i1, first.1, x)?;
    let k2 = keep(&l2, i2, second.1, x)?;
    let mut arc = None;
    let (end1, end2) = if r > 0.0 {
        let (t1, t2, c) = fillet_geometry(x, k1.dir, k2.dir, r, (k1.room, k2.room))?;
        let mid = round(c + (x - c).normalized() * r);
        let (t1, t2) = (round(t1), round(t2));
        arc = Arc::through(l1.style, t1, mid, t2, false);
        if arc.is_none() {
            return Err(bad("the radius is too small to draw an arc"));
        }
        (t1, t2)
    } else {
        (round(x), round(x))
    };
    let mut lines = Vec::with_capacity(2);
    for (id, k, end) in [(first.0, k1, end1), (second.0, k2, end2)] {
        let mut pts = k.points;
        let slot = if k.at_end { pts.last_mut() } else { pts.first_mut() };
        if let Some(s) = slot {
            *s = end;
        }
        pts.dedup();
        if pts.len() < 2 {
            return Err(bad("nothing of a line would be left"));
        }
        lines.push((id, pts));
    }
    for (id, pts) in lines {
        if let Some(ObjectKind::Polyline(pl)) = e.doc_mut().get_mut(id).map(|o| &mut o.kind) {
            pl.points = pts;
        }
    }
    let mut ids = vec![first.0 .0, second.0 .0];
    if let Some(a) = arc {
        let new = e.add_object(Object::new(ObjectKind::Arc(a)));
        ids.push(new.0);
    }
    e.set_selection(ids.iter().map(|i| ObjectId(*i)).collect());
    Ok(json!({ "ids": ids }))
}
