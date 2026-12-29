//! Trim mode (V16; RustFig's own, with xfig's Chop in it): left cuts away
//! the clicked piece between its nearest intersections, or with the bar's
//! Trim Scope "at all intersections" splits the object there and removes
//! nothing (xfig's Chop, every other object an axe); middle extends the
//! clicked end to the next boundary; right rounds a line's corner (one
//! click near it) or joins two lines with an arc (one click on each), the
//! bar's Fillet Radius.
//
// Ported from xfig src/e_chop.c (xfig license, see LICENSE-xfig).

use super::{markers::ObjMask, Button, ToolEvent, ToolKind, ToolState};
use crate::{Engine, EngineError};
use serde_json::json;

impl Engine {
    /// The three buttons' labels in Trim mode.
    pub(super) fn trim_hints(&self) -> (&'static str, &'static str, &'static str) {
        let left = if self.indicator.trim_all {
            "split at intersections"
        } else {
            "trim piece"
        };
        (left, "extend end", "fillet")
    }

    /// Trim mode: left trims (`object.trim`) or chops (`object.chop`),
    /// middle extends (`object.extend`), right fillets (`object.fillet`).
    /// The other objects are the boundaries.
    pub(super) fn trim_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let ToolEvent::Press { pos, button, .. } = ev else {
            return Ok(());
        };
        if self.tool != ToolKind::Trim {
            return Ok(());
        }
        let tol = self.pick_tol();
        let mask = ObjMask::POLYLINE
            .union(ObjMask::ARC)
            .union(ObjMask::ELLIPSE)
            .union(ObjMask::SPLINE)
            .union(ObjMask::COMPOUND);
        let pending = match std::mem::take(&mut self.tool_state) {
            ToolState::Fillet { first, at } => Some((first, at)),
            other => {
                self.tool_state = other;
                None
            }
        };
        let Some(id) = self.hit_test_where(pos, tol, &|o| mask.admits(o)) else {
            if pending.is_some() {
                self.set_status("Fillet canceled.");
            }
            return Ok(());
        };
        let params = json!({"id": id.0, "x": pos.x, "y": pos.y});
        let (command, params) = match button {
            Button::Left if self.indicator.trim_all => ("object.chop", json!({"id": id.0})),
            Button::Left => ("object.trim", params),
            Button::Middle => ("object.extend", params),
            Button::Right => match pending {
                Some((first, at)) => (
                    "object.fillet",
                    json!({"id": first.0, "x": at.x, "y": at.y, "id2": id.0, "x2": pos.x, "y2": pos.y}),
                ),
                None if self.near_corner(id, pos, tol) => ("object.fillet", params),
                None => {
                    if !self.is_open_line(id) {
                        self.set_status("Fillet: click near a corner, or on an open line and then on another.");
                        return Ok(());
                    }
                    self.tool_state = ToolState::Fillet { first: id, at: pos };
                    self.set_status("Fillet: now click the second line.");
                    return Ok(());
                }
            },
        };
        self.set_selection(vec![id]);
        match self.execute(command, &params) {
            Ok(v) => {
                let n = v
                    .get("ids")
                    .and_then(serde_json::Value::as_array)
                    .map_or(0, |a| a.len());
                let pieces = v.get("pieces").and_then(serde_json::Value::as_u64).unwrap_or(0);
                let msg = match command {
                    "object.trim" if n == 0 && v.get("removed") == Some(&json!(false)) => {
                        "Nothing to trim: the object has no piece between two intersections.".to_string()
                    }
                    "object.trim" => "Piece trimmed.".into(),
                    "object.chop" if pieces == 0 => "The object meets no other object.".into(),
                    "object.chop" => format!("Object split into {pieces} pieces."),
                    "object.extend" => "Line extended.".into(),
                    _ => "Fillet done.".into(),
                };
                self.set_status(msg);
            }
            Err(err) => self.set_status(err.message),
        }
        Ok(())
    }

    /// Whether `pos` is within `tol` of a corner of the line, polygon or
    /// box `id` (a fillet of one object rather than of two lines).
    fn near_corner(&self, id: rustfig_model::ObjectId, pos: rustfig_geom::Point, tol: f64) -> bool {
        use rustfig_model::{ObjectKind, PolyKind};
        let Some(ObjectKind::Polyline(l)) = self.doc().get(id).map(|o| &o.kind) else {
            return false;
        };
        let n = l.points.len();
        match l.kind {
            PolyKind::Polyline if n >= 3 => l
                .points
                .get(1..n - 1)
                .is_some_and(|s| s.iter().any(|q| q.dist(pos) <= tol)),
            PolyKind::Polygon | PolyKind::Box => l.points.iter().any(|q| q.dist(pos) <= tol),
            _ => false,
        }
    }

    fn is_open_line(&self, id: rustfig_model::ObjectId) -> bool {
        use rustfig_model::{ObjectKind, PolyKind};
        matches!(self.doc().get(id).map(|o| &o.kind), Some(ObjectKind::Polyline(l)) if l.kind == PolyKind::Polyline)
    }
}
