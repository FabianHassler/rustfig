//! Connect mode (V16, rule 4; RustFig's own): a link from the object (or
//! empty canvas) pressed on to the object (or empty canvas) clicked next,
//! or where a drag is let go. Left a straight link, middle an elbow, right
//! a curve; the starting button goes on with it. A click near a corner or
//! a side's middle of the object fixes the end there; elsewhere the end
//! slides along the outline toward the other end.

use super::{Button, Overlay, ToolEvent, ToolState};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::annotation::{route_link, LinkEnd, LinkKind};
use rustfig_model::{Object, ObjectKind, PolyKind, Polyline};
use serde_json::{json, Value};

fn kind_button(kind: LinkKind) -> Button {
    match kind {
        LinkKind::Straight => Button::Left,
        LinkKind::Elbow => Button::Middle,
        LinkKind::Curved => Button::Right,
    }
}

/// An end as `shape.link` takes it: the id and the fixed point, or the
/// free point.
fn end_params(e: &LinkEnd) -> (Value, Value) {
    match e {
        LinkEnd::Object { id, at } => (json!(id.0), at.map_or(Value::Null, |f| json!([f.x, f.y]))),
        LinkEnd::Free(p) => (json!([p.x, p.y]), Value::Null),
    }
}

impl Engine {
    /// The end at `pos`: the front-most object that is not a link, fixed
    /// at a corner or a side's middle of its box when the click is near
    /// one; otherwise the snapped free point.
    fn link_end_at(&self, pos: Point, other: Option<&LinkEnd>) -> LinkEnd {
        let tol = self.pick_tol();
        let not_link = |o: &Object| {
            !matches!(
                o.extras.as_ref().and_then(|x| x.annotation.as_ref()),
                Some(rustfig_model::annotation::Annotation::Link { .. })
            )
        };
        let skip = other.and_then(LinkEnd::object);
        let hit = self
            .hits_where(pos, tol, &not_link)
            .into_iter()
            .find(|id| Some(*id) != skip);
        let Some(id) = hit else {
            return LinkEnd::Free(self.snap(pos));
        };
        let at = self.doc().get(id).and_then(|o| {
            let b = o.geometry_bbox();
            let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
            if !(w.is_finite() && h.is_finite()) || w < 1.0 || h < 1.0 {
                return None;
            }
            [0.0, 0.5, 1.0]
                .into_iter()
                .flat_map(|fx| [0.0, 0.5, 1.0].map(|fy| (fx, fy)))
                .filter(|&(fx, fy)| !(fx == 0.5 && fy == 0.5))
                .map(|(fx, fy)| (Point::new(fx, fy), Point::new(b.min.x + fx * w, b.min.y + fy * h)))
                .filter(|(_, p)| p.dist(pos) <= tol)
                .min_by(|a, b| a.1.dist(pos).total_cmp(&b.1.dist(pos)))
                .map(|(f, _)| f)
        });
        LinkEnd::Object { id, at }
    }

    pub(super) fn connect_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                if let ToolState::Connect { cursor, .. } = &mut self.tool_state {
                    *cursor = pos;
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, .. } if pos.is_finite() => self.connect_click(pos, button, false),
            ToolEvent::Release { pos, button } if pos.is_finite() => self.connect_click(pos, button, true),
            _ => Ok(()),
        }
    }

    fn connect_click(&mut self, pos: Point, button: Button, release: bool) -> Result<(), EngineError> {
        match self.tool_state.clone() {
            ToolState::Connect { kind, .. } if button != kind_button(kind) => Ok(()),
            ToolState::Connect { kind, from, start, .. } => {
                // A release ends only a drag away from where it started.
                if release && start.dist(pos) < 2.0 * self.pick_tol() {
                    return Ok(());
                }
                let to = self.link_end_at(pos, Some(&from));
                if from.object().is_none() && to.object().is_none() {
                    self.set_status("A link needs an object at one end at least: click on one.");
                    return Ok(());
                }
                self.tool_state = ToolState::Idle;
                let (f, fa) = end_params(&from);
                let (t, ta) = end_params(&to);
                let r = self.execute(
                    "shape.link",
                    &json!({"from": f, "from_at": fa, "to": t, "to_at": ta, "kind": kind.name()}),
                );
                if let Err(err) = r {
                    self.set_status(format!("No link: {}", err.message));
                }
                Ok(())
            }
            ToolState::Idle if !release => {
                let kind = match button {
                    Button::Left => LinkKind::Straight,
                    Button::Middle => LinkKind::Elbow,
                    Button::Right => LinkKind::Curved,
                };
                let from = self.link_end_at(pos, None);
                self.tool_state = ToolState::Connect {
                    kind,
                    from,
                    start: pos,
                    cursor: pos,
                };
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The link as it would run to the pointer.
    pub(super) fn connect_overlay(&self, kind: LinkKind, from: &LinkEnd, cursor: Point, ov: &mut Overlay) {
        let to = self.link_end_at(cursor, Some(from));
        let Some(pts) = route_link(self.doc(), from, &to, kind) else {
            return;
        };
        let mut style = self.indicator.style();
        style.area_fill = -1;
        let mut line = Polyline::new(PolyKind::Polyline, style, pts.clone());
        let (fwd, back) = self.indicator.arrows();
        line.forward_arrow = fwd;
        line.backward_arrow = back;
        ov.preview.push(Object::new(ObjectKind::Polyline(line)));
        ov.handles = vec![
            pts.first().copied().unwrap_or(cursor),
            pts.last().copied().unwrap_or(cursor),
        ];
    }
}
