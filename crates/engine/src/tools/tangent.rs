//! Derive mode's tangent and normal (plan D4, V16): the middle button adds a
//! tangent line, the right button a normal line, at the clicked point of a
//! curve. The left button (the parallel offset) comes with V16 step 7.
//
// Ported from xfig src/e_tangent.c (`tangent_selected`,
// `init_tangent_adding`, `init_normal_adding`) and src/u_smartsearch.c
// (`do_smart_object_search`: the search order) (xfig license, see
// LICENSE-xfig).

use super::{markers::ObjMask, Button, ToolEvent, ToolKind};
use crate::cmd::tangent::{accepts, curve_point};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::{ObjectId, ObjectKind};
use serde_json::json;

impl Engine {
    /// The object a click at `pos` is on, searched as xfig's smart search
    /// does: ellipses, lines, splines, then arcs, each from the last drawn
    /// to the first, the first with a curve point under the click.
    pub fn tangent_target(&self, pos: Point, tol: f64) -> Option<ObjectId> {
        let rank = |k: &ObjectKind| match k {
            ObjectKind::Ellipse(_) => Some(0),
            ObjectKind::Polyline(_) => Some(1),
            ObjectKind::Spline(_) => Some(2),
            ObjectKind::Arc(_) => Some(3),
            ObjectKind::Text(_) | ObjectKind::Compound(_) => None,
        };
        (0..4).find_map(|want| {
            self.doc()
                .objects
                .iter()
                .rev()
                .filter(|o| rank(&o.kind) == Some(want) && accepts(o) && ObjMask::TANGENT_OBJECT.admits(o))
                .filter(|o| self.is_visible(o))
                .find(|o| curve_point(o, pos.x, pos.y, tol).is_some())
                .map(|o| o.id)
        })
    }

    /// Derive mode (xfig's `tangent_selected`, whose left button is the
    /// tangent and middle the normal): middle button tangent, right button
    /// normal.
    pub(super) fn tangent_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let ToolEvent::Press { pos, button, .. } = ev else {
            return Ok(());
        };
        if self.tool != ToolKind::Derive {
            return Ok(());
        }
        let normal = match button {
            Button::Middle => false,
            Button::Right => true,
            Button::Left => {
                self.set_status("The parallel offset is not available yet: middle adds a tangent, right a normal.");
                return Ok(());
            }
        };
        let tol = self.pick_tol();
        let Some(id) = self.tangent_target(pos, tol) else {
            return Ok(());
        };
        let params = json!({"id": id.0, "x": pos.x, "y": pos.y, "normal": normal, "tolerance": tol});
        match self.execute("object.tangent_line", &params) {
            Ok(_) => self.set_status(if normal { "added normal" } else { "added tangent" }),
            Err(err) => self.set_status(err.message),
        }
        Ok(())
    }
}
