//! Geometric transforms of objects.

use super::{always, num, num_or, opt_bool, opt_num, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{Affine, Point};
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "transform.move",
            label: "Move by",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"dx\", \"dy\", \"copy\"?: bool, \"reappend\"?: bool}  — Fig units; reappend moves the objects to the end of the list so they draw on top of their depth, as xfig's Move mode does; with smart links on (indicator linkmode move|slide), the end points of lines attached to the objects follow, and a copy copies the attached lines (xfig's linked move/copy)",
            mutates: true,
            enabled: has_selection_or_ids,
            run: move_by,
        },
        Command {
            id: "transform.nudge",
            label: "Nudge",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"dir\": left|right|up|down, \"steps\"?: number (1), \"distance\"?: Fig units per step (15)}  — move the objects a small step; smart links follow as for transform.move",
            mutates: true,
            enabled: always,
            run: nudge,
        },
        Command {
            id: "transform.scale",
            label: "Scale",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"sx\", \"sy\"?, \"cx\"?, \"cy\"?, \"scale_text\"?: bool, \"reappend\"?: bool, \"copy\"?: bool}  — (reappend as for transform.move) about the center of the objects by default; copy scales copies (the originals stay)",
            mutates: true,
            enabled: has_selection_or_ids,
            run: scale,
        },
        Command {
            id: "transform.rotate",
            label: "Rotate",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"angle\": degrees counter-clockwise, \"cx\"?, \"cy\"?, \"copy\"?: bool, \"copies\"?: 1..99, \"reappend\"?: bool (as transform.move)}  — copy: rotate copies, keep the originals; copies: that many copies, turned by 1x, 2x, ... the angle",
            mutates: true,
            enabled: has_selection_or_ids,
            run: rotate,
        },
        Command {
            id: "transform.rotate_ccw",
            label: "Rotate Counter-clockwise",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}  — by the indicator's rotation angle",
            mutates: true,
            enabled: always,
            run: |e, p| {
                let a = e.indicator.rotate_angle;
                rotate_by(e, p, a)
            },
        },
        Command {
            id: "transform.rotate_cw",
            label: "Rotate Clockwise",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}",
            mutates: true,
            enabled: always,
            run: |e, p| {
                let a = -e.indicator.rotate_angle;
                rotate_by(e, p, a)
            },
        },
        Command {
            id: "transform.flip_horizontal",
            label: "Flip Left/Right",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"cx\"?, \"copy\"?: bool, \"reappend\"?: bool}  — copy: flip copies, keep the originals; reappend as for transform.move",
            mutates: true,
            enabled: always,
            run: |e, p| flip(e, p, true),
        },
        Command {
            id: "transform.flip_vertical",
            label: "Flip Up/Down",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"cy\"?, \"copy\"?: bool}",
            mutates: true,
            enabled: always,
            run: |e, p| flip(e, p, false),
        },
    ]
}

fn has_selection_or_ids(_: &Engine) -> bool {
    true
}

/// Apply a transform to the target objects. With smart links on, the end
/// points of lines attached to the shapes go through the same transform
/// (`links`); when copying, the attached lines are copied and the originals
/// follow the copies (xfig's copy with links).
/// The largest coordinate a transform may leave (as the parameters take).
const MAX_COORD: f64 = 1.0e9;

/// An error when an object of `ids` lies (partly) outside the coordinates
/// RustFig takes or is not finite: the command then leaves the figure as it
/// was (repeated scaling by 1e6 gave infinite geometry before).
pub(crate) fn check_in_range(e: &Engine, ids: &[rustfig_model::ObjectId]) -> Result<(), EngineError> {
    let ok = |v: f64| v.is_finite() && v.abs() < MAX_COORD;
    for o in e.doc().get_many(ids) {
        let b = o.geometry_bbox();
        if !b.is_empty() && !(ok(b.min.x) && ok(b.min.y) && ok(b.max.x) && ok(b.max.y)) {
            return Err(EngineError::bad_params(
                "the result would lie outside the coordinates a figure can hold",
            ));
        }
    }
    Ok(())
}

pub(crate) fn apply(e: &mut Engine, p: &Value, t: Affine, scale_text: bool) -> CmdResult {
    let ids = e.target_ids(p)?;
    if ids.is_empty() {
        return Err(EngineError::bad_params("no objects selected"));
    }
    let mode = e.indicator.linkmode;
    let links = crate::links::collect(e, &ids);
    let follow = |q: Point| t.apply(q);
    if opt_bool(p, "copy")?.unwrap_or(false) {
        // In the figure's order, once each (not the ids parameter's): copies
        // at one depth stack as the originals do.
        let wanted: rustfig_model::IdHashSet = ids.iter().copied().collect();
        let copies: Vec<_> = e
            .doc()
            .objects
            .iter()
            .filter(|o| wanted.contains(&o.id))
            .map(|o| (**o).clone())
            .collect();
        let mut new_ids = Vec::new();
        for mut o in copies {
            o.transform(&t, scale_text);
            new_ids.push(e.add_object(o));
        }
        crate::links::copy_adjust(e, mode, &links, &follow);
        check_in_range(e, &new_ids)?;
        e.set_selection(new_ids.clone());
        return Ok(json!({"count": new_ids.len(), "ids": super::ids_value(&new_ids)}));
    }
    let set = rustfig_model::IdSet::new(&ids);
    let mut left = set.len();
    for o in e.doc_mut().objects.iter_mut() {
        if left == 0 {
            break;
        }
        if set.contains(o.id) {
            Arc::make_mut(o).transform(&t, scale_text);
            left -= 1;
        }
    }
    crate::links::adjust(e, mode, &links, &follow);
    check_in_range(e, &ids)?;
    Ok(json!({"count": ids.len()}))
}

fn center(e: &Engine, p: &Value) -> Result<Point, EngineError> {
    let ids = e.target_ids(p)?;
    let bb = e
        .doc()
        .get_many(&ids)
        .into_iter()
        .fold(rustfig_geom::Rect::EMPTY, |r, o| r.union(&o.geometry_bbox()));
    let c = if bb.is_empty() { Point::ZERO } else { bb.center() };
    Ok(Point::new(num_or(p, "cx", c.x)?, num_or(p, "cy", c.y)?))
}

fn move_by(e: &mut Engine, p: &Value) -> CmdResult {
    let (dx, dy) = (num(p, "dx")?, num(p, "dy")?);
    let r = apply(e, p, Affine::translate(dx, dy), false);
    reappend(e, p);
    r
}

/// xfig deletes a moved or scaled object and adds it again (`e_move.c`,
/// `e_scale.c`), so it ends up last in the list and draws on top of the
/// others of its depth (W22-3). Copies are already new objects at the end.
pub(super) fn reappend(e: &mut Engine, p: &Value) {
    if opt_bool(p, "copy").ok().flatten().unwrap_or(false) || !opt_bool(p, "reappend").ok().flatten().unwrap_or(false) {
        return;
    }
    let Ok(ids) = e.target_ids(p) else { return };
    move_to_end(e, &ids);
}

/// Move the objects to the end of the list, keeping their order.
pub(super) fn move_to_end(e: &mut Engine, ids: &[rustfig_model::ObjectId]) {
    let ids: rustfig_model::IdHashSet = ids.iter().copied().collect();
    let objs = &mut e.doc_mut().objects;
    let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(objs).into_iter().partition(|o| ids.contains(&o.id));
    rest.extend(moved);
    *objs = rest;
}

/// Nudge by `steps` (default 1) times `distance` (default 15 Fig units, one
/// pixel of xfig's 80 dpi screen) in a direction: what the arrow keys give
/// with the objects in hand. Linked like any move.
fn nudge(e: &mut Engine, p: &Value) -> CmdResult {
    let dir = super::string(p, "dir")?;
    let steps = num_or(p, "steps", 1.0)?;
    let distance = num_or(p, "distance", 15.0)?;
    let d = steps * distance;
    if !d.is_finite() || d.abs() > 1.0e7 {
        return Err(EngineError::bad_params("nudge distance out of range"));
    }
    let (dx, dy) = match dir.as_str() {
        "left" => (-d, 0.0),
        "right" => (d, 0.0),
        "up" => (0.0, -d),
        "down" => (0.0, d),
        other => return Err(EngineError::bad_params(format!("unknown direction {other:?}"))),
    };
    apply(e, p, Affine::translate(dx, dy), false)
}

fn scale(e: &mut Engine, p: &Value) -> CmdResult {
    let sx = num(p, "sx")?;
    let sy = opt_num(p, "sy")?.unwrap_or(sx);
    if sx.abs() < 1e-6 || sy.abs() < 1e-6 || sx.abs() > 1e6 || sy.abs() > 1e6 {
        return Err(EngineError::bad_params("scale factors must be non-zero and reasonable"));
    }
    let c = center(e, p)?;
    let text = opt_bool(p, "scale_text")?.unwrap_or(true);
    let ids = e.target_ids(p)?;
    let r = apply(e, p, Affine::about(Affine::scale(sx, sy), c), text)?;
    reappend(e, p);
    // A scaled dimension line shows its new length (`rescale_dimension_line`);
    // with "copy", the copies' do.
    let scaled = match r.get("ids").and_then(Value::as_array) {
        Some(new) => new
            .iter()
            .filter_map(Value::as_u64)
            .map(rustfig_model::ObjectId)
            .collect(),
        None => ids,
    };
    super::dimline::recompute_objects(e, &scaled);
    Ok(r)
}

/// Whether `o` is or holds a picture.
pub(super) fn has_picture(o: &rustfig_model::Object) -> bool {
    match &o.kind {
        rustfig_model::ObjectKind::Polyline(pl) => pl.kind == rustfig_model::PolyKind::Picture,
        rustfig_model::ObjectKind::Compound(c) => c.objects.iter().any(has_picture),
        _ => false,
    }
}

fn rotate_by(e: &mut Engine, p: &Value, deg: f64) -> CmdResult {
    // As xfig (`M_ROTATE_ANGLE`, `valid_rot_angle`): a picture turns only by a
    // multiple of 90 degrees; a file holds it as a box along the axes.
    let quarter = (deg / 90.0 - (deg / 90.0).round()).abs() < 1e-9;
    if !quarter {
        let ids = e.target_set(p)?;
        if e.doc().objects.iter().any(|o| ids.contains(&o.id) && has_picture(o)) {
            return Err(EngineError::bad_params(
                "Invalid rotation angle for this object: a picture turns only by multiples of 90 degrees",
            ));
        }
    }
    let c = center(e, p)?;
    let copy = opt_bool(p, "copy")?.unwrap_or(false);
    let n = if copy {
        opt_num(p, "copies")?.unwrap_or(1.0).clamp(1.0, 99.0) as u32
    } else {
        1
    };
    if n <= 1 {
        let r = apply(e, p, Affine::about(Affine::rotate(deg.to_radians()), c), false);
        reappend(e, p);
        return r;
    }
    // xfig's copy & rotate (`init_copynrotate`, `e_rotate.c`): `n` copies of
    // the originals, the k-th turned by k times the angle about one center.
    let ids = e.target_ids(p)?;
    let ids_v = super::ids_value(&ids);
    let mut all = Vec::new();
    for k in 1..=n {
        let q = json!({"ids": ids_v, "copy": true});
        let r = apply(
            e,
            &q,
            Affine::about(Affine::rotate((deg * f64::from(k)).to_radians()), c),
            false,
        )?;
        if let Some(Value::Array(a)) = r.get("ids") {
            all.extend(a.iter().filter_map(Value::as_u64).map(rustfig_model::ObjectId));
        }
    }
    e.set_selection(all.clone());
    Ok(json!({"count": all.len(), "ids": super::ids_value(&all)}))
}

fn rotate(e: &mut Engine, p: &Value) -> CmdResult {
    let a = num(p, "angle")?;
    rotate_by(e, p, a)
}

fn flip(e: &mut Engine, p: &Value, horizontal: bool) -> CmdResult {
    let c = center(e, p)?;
    let t = if horizontal {
        Affine::scale(-1.0, 1.0)
    } else {
        Affine::scale(1.0, -1.0)
    };
    let r = apply(e, p, Affine::about(t, c), false);
    // `change_*` deletes and adds the object again (W22-22).
    reappend(e, p);
    r
}
