//! Arrays of copies (V16, Array mode; RustFig's own, after xfig's array
//! placement in Copy, `u_drag.c`): copies around a center and copies along
//! a path. The grid of rows and columns is `edit.copy_array`. Each command
//! can glue what it made into one compound (the bar's Glue Group).

use super::{ids_value, num, opt_bool, opt_num, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Affine, Point, Rect};
use rustfig_model::{Object, ObjectId, ObjectKind};
use serde_json::{json, Value};

pub(crate) use super::edit::array_offsets;

/// What Array mode's buttons make: a grid (left), copies around a center
/// (middle), copies along a path (right).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayKind {
    Grid,
    Polar,
    Path,
}

/// The most copies one command makes (as the indicator's Num Copies).
const MAX_COPIES: u32 = 99;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "edit.array_polar",
            label: "Copy around a center",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"cx\", \"cy\", \"copies\"?: 1-99 (default the indicator's num_copies), \"angle\"?: the total angle in degrees, positive counter-clockwise (default array_angle; ±360: evenly round, the copies and the original split the circle; otherwise the last copy is turned by the angle), \"rotate\"?: the copies turn (default array_rotate; false: they keep their orientation and only move round), \"group\"?: glue the originals and the copies into one compound (default array_group)}  — Array mode's middle button. Returns {\"count\", \"ids\"} (or {\"id\"} of the compound)",
            mutates: true,
            enabled: super::always,
            run: polar,
        },
        Command {
            id: "edit.array_path",
            label: "Copy along a path",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"path\": id (a line, spline, arc, ellipse or box; not one of the ids), \"copies\"?: 1-99 (default num_copies), \"rotate\"?: each copy turns to the path's direction (default array_rotate), \"group\"?: glue the copies into one compound (default array_group)}  — the copies' center (of the objects' box) spread evenly by length along the path, from its first point to its last (a closed path: round it); the originals stay. Array mode's right button. Returns {\"count\", \"ids\"} (or {\"id\"})",
            mutates: true,
            enabled: super::always,
            run: path,
        },
    ]
}

/// The objects' box center: the point the copies are placed by.
pub(crate) fn reference(objs: &[&Object]) -> Option<Point> {
    let mut r = Rect::EMPTY;
    for o in objs {
        let b = o.geometry_bbox();
        if !b.is_empty() {
            r.add_point(b.min);
            r.add_point(b.max);
        }
    }
    let c = Point::new((r.min.x + r.max.x) / 2.0, (r.min.y + r.max.y) / 2.0);
    (!r.is_empty() && c.is_finite()).then_some(c)
}

/// The turn between one copy and the next round `center`, in degrees.
fn polar_step(copies: u32, angle: f64) -> f64 {
    let n = f64::from(copies.max(1));
    if (angle.abs() - 360.0).abs() < 1e-9 {
        angle / (n + 1.0)
    } else {
        angle / n
    }
}

/// The copies' transforms round `center` (V16 Array, middle button).
pub(crate) fn polar_transforms(center: Point, copies: u32, angle: f64, rotate: bool, refp: Point) -> Vec<Affine> {
    let step = polar_step(copies, angle);
    (1..=copies.min(MAX_COPIES))
        .map(|k| {
            let turn = Affine::about(Affine::rotate((step * f64::from(k)).to_radians()), center);
            if rotate {
                turn
            } else {
                let to = turn.apply(refp);
                Affine::translate(to.x - refp.x, to.y - refp.y)
            }
        })
        .collect()
}

/// A path's points for Array mode: the first outline of a line, spline,
/// arc, ellipse or box, closed by its first point when it is closed.
pub(crate) fn path_points(o: &Object) -> Option<(Vec<Point>, bool)> {
    let flat = rustfig_model::flatten_object(o);
    let first = flat.into_iter().next()?;
    let mut pts: Vec<Point> = first.pts.into_iter().filter(|p| p.is_finite()).collect();
    if first.closed {
        if let Some(&f) = pts.first() {
            if pts.last().is_some_and(|l| l.dist(f) > 1e-9) {
                pts.push(f);
            }
        }
    }
    let length: f64 = pts.windows(2).map(|w| w[0].dist(w[1])).sum();
    (pts.len() >= 2 && length > 1.0 && length.is_finite()).then_some((pts, first.closed))
}

/// The point and the direction (radians, counter-clockwise on the page)
/// at length `s` along `pts`.
fn at_length(pts: &[Point], s: f64) -> Option<(Point, f64)> {
    let mut left = s.max(0.0);
    let mut last = None;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = a.dist(b);
        if l < 1e-9 {
            continue;
        }
        let dir = (-(b.y - a.y)).atan2(b.x - a.x);
        if left <= l {
            return Some((a.lerp(b, left / l), dir));
        }
        left -= l;
        last = Some((b, dir));
    }
    last
}

/// The copies' transforms along a path (V16 Array, right button): the
/// reference point moved to points spread evenly by length.
pub(crate) fn path_transforms(pts: &[Point], closed: bool, copies: u32, rotate: bool, refp: Point) -> Vec<Affine> {
    let n = copies.clamp(1, MAX_COPIES);
    let length: f64 = pts.windows(2).map(|w| w[0].dist(w[1])).sum();
    let gaps = if closed {
        f64::from(n)
    } else {
        f64::from(n.saturating_sub(1).max(1))
    };
    (0..n)
        .filter_map(|k| {
            let s = if n == 1 && !closed {
                0.0
            } else {
                length * f64::from(k) / gaps
            };
            let (p, dir) = at_length(pts, s)?;
            let to = Affine::translate(p.x - refp.x, p.y - refp.y);
            Some(if rotate {
                Affine::about(Affine::rotate(dir), refp).then(&to)
            } else {
                to
            })
        })
        .collect()
}

/// Whether `t` turns by a multiple of 90 degrees (or not at all).
fn quarter_turn(t: &Affine) -> bool {
    t.a.abs() < 1e-9 || t.b.abs() < 1e-9
}

fn copies_param(e: &Engine, p: &Value) -> Result<u32, EngineError> {
    match opt_num(p, "copies")? {
        None => Ok(e.indicator.num_copies.clamp(1, MAX_COPIES)),
        Some(v) if v.is_finite() && (1.0..=f64::from(MAX_COPIES)).contains(&v) => Ok(v.round() as u32),
        Some(_) => Err(EngineError::bad_params(format!(
            "copies must be between 1 and {MAX_COPIES}"
        ))),
    }
}

/// The originals in the figure's order, checked against the object cap.
fn originals(e: &Engine, p: &Value, copies: u32) -> Result<Vec<Object>, EngineError> {
    let ids = e.target_set(p)?;
    let objs: Vec<Object> = e
        .doc()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .map(|o| (**o).clone())
        .collect();
    if objs.is_empty() {
        return Err(EngineError::bad_params("no objects to copy"));
    }
    let leaves: usize = objs.iter().map(super::edit::leaves).sum();
    if leaves.saturating_mul(copies as usize) > super::edit::MAX_ARRAY_OBJECTS {
        return Err(EngineError::bad_params(format!(
            "the array would make more than {} objects",
            super::edit::MAX_ARRAY_OBJECTS
        )));
    }
    Ok(objs)
}

/// Adds the originals transformed by each of `ts`; refuses a turn a
/// picture cannot take (as Rotate: multiples of 90 degrees only).
fn add_copies(e: &mut Engine, objs: &[Object], ts: &[Affine]) -> Result<Vec<ObjectId>, EngineError> {
    if objs.iter().any(super::transform::has_picture) && !ts.iter().all(quarter_turn) {
        return Err(EngineError::bad_params(
            "Invalid rotation angle for this object: a picture turns only by multiples of 90 degrees",
        ));
    }
    let mut all = Vec::new();
    for t in ts {
        for o in objs {
            let mut c = o.clone();
            c.transform(t, false);
            all.push(e.add_object(c));
        }
    }
    super::transform::check_in_range(e, &all)?;
    Ok(all)
}

/// Glues `ids` into one compound when `group` is set and there are two at
/// least; the result as the commands return it.
pub(super) fn finish(e: &mut Engine, ids: Vec<ObjectId>, copies: &[ObjectId], group: bool) -> CmdResult {
    if group && ids.len() >= 2 {
        let r = super::object::group(e, &json!({ "ids": ids_value(&ids) }))?;
        return Ok(json!({"id": r.get("id").cloned().unwrap_or(Value::Null), "count": copies.len()}));
    }
    e.set_selection(copies.to_vec());
    Ok(json!({"count": copies.len(), "ids": ids_value(copies)}))
}

fn polar(e: &mut Engine, p: &Value) -> CmdResult {
    let center = Point::new(num(p, "cx")?, num(p, "cy")?);
    if !center.is_finite() || center.x.abs() > 1.0e8 || center.y.abs() > 1.0e8 {
        return Err(EngineError::bad_params("cx and cy out of range"));
    }
    let copies = copies_param(e, p)?;
    let angle = opt_num(p, "angle")?.unwrap_or(e.indicator.array_angle);
    if !angle.is_finite() || angle.abs() > 360.0 || angle.abs() < 1e-6 {
        return Err(EngineError::bad_params(
            "angle must be between -360 and 360 degrees, not 0",
        ));
    }
    let rotate = opt_bool(p, "rotate")?.unwrap_or(e.indicator.array_rotate);
    let group = opt_bool(p, "group")?.unwrap_or(e.indicator.array_group);
    let objs = originals(e, p, copies)?;
    let refp = reference(&objs.iter().collect::<Vec<_>>()).unwrap_or(center);
    let ts = polar_transforms(center, copies, angle, rotate, refp);
    let made = add_copies(e, &objs, &ts)?;
    let mut ids: Vec<ObjectId> = objs.iter().map(|o| o.id).collect();
    ids.extend(&made);
    finish(e, ids, &made, group)
}

fn path(e: &mut Engine, p: &Value) -> CmdResult {
    let path_id = num(p, "path")?;
    if !(path_id.is_finite() && path_id >= 0.0) {
        return Err(EngineError::bad_params("path must be an object id"));
    }
    let path_id = ObjectId(path_id as u64);
    let copies = copies_param(e, p)?;
    let rotate = opt_bool(p, "rotate")?.unwrap_or(e.indicator.array_rotate);
    let group = opt_bool(p, "group")?.unwrap_or(e.indicator.array_group);
    let objs = originals(e, p, copies)?;
    if objs.iter().any(|o| o.id == path_id) {
        return Err(EngineError::bad_params("the path cannot be one of the objects copied"));
    }
    let path = e
        .doc()
        .objects
        .iter()
        .find(|o| o.id == path_id)
        .ok_or_else(|| EngineError::bad_params(format!("no top-level object with id {}", path_id.0)))?;
    if matches!(path.kind, ObjectKind::Text(_) | ObjectKind::Compound(_)) {
        return Err(EngineError::bad_params(
            "the path must be a line, spline, arc, ellipse or box",
        ));
    }
    let (pts, closed) = path_points(path).ok_or_else(|| EngineError::bad_params("the path has no length"))?;
    let refp = reference(&objs.iter().collect::<Vec<_>>())
        .ok_or_else(|| EngineError::bad_params("the objects have no extent"))?;
    let ts = path_transforms(&pts, closed, copies, rotate, refp);
    let made = add_copies(e, &objs, &ts)?;
    finish(e, made.clone(), &made, group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evenly_round_splits_the_circle_with_the_original() {
        assert!((polar_step(3, 360.0) - 90.0).abs() < 1e-9);
        assert!((polar_step(2, 90.0) - 45.0).abs() < 1e-9);
        assert!((polar_step(1, -360.0) + 180.0).abs() < 1e-9);
    }

    #[test]
    fn path_copies_spread_by_length() {
        let pts = [
            Point::new(0.0, 0.0),
            Point::new(1000.0, 0.0),
            Point::new(1000.0, 1000.0),
        ];
        let ts = path_transforms(&pts, false, 3, false, Point::ZERO);
        let at: Vec<Point> = ts.iter().map(|t| t.apply(Point::ZERO)).collect();
        assert_eq!(at.len(), 3);
        assert!(at[0].dist(Point::new(0.0, 0.0)) < 1e-6);
        assert!(at[1].dist(Point::new(1000.0, 0.0)) < 1e-6);
        assert!(at[2].dist(Point::new(1000.0, 1000.0)) < 1e-6);
        // Turned to the direction: down the page is -90 degrees.
        let ts = path_transforms(&pts, false, 3, true, Point::ZERO);
        let x = ts[2].apply(Point::new(10.0, 0.0)) - ts[2].apply(Point::ZERO);
        assert!(x.dist(Point::new(0.0, 10.0)) < 1e-6, "{x:?}");
    }

    #[test]
    fn copies_keep_their_orientation_without_rotate() {
        let ts = polar_transforms(Point::ZERO, 1, 180.0, false, Point::new(100.0, 0.0));
        let t = ts[0];
        assert!(quarter_turn(&t) && (t.a - 1.0).abs() < 1e-9);
        assert!(t.apply(Point::new(100.0, 0.0)).dist(Point::new(-100.0, 0.0)) < 1e-6);
    }
}
