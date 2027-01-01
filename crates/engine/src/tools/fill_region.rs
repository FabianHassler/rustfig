//! Fill region mode (V16 step 7b; modes.md A8): the left button fills the
//! area around the click that the visible lines and curves enclose
//! (`shape.fill_region`), the middle button hatches it. Gaps smaller than
//! the pick distance count as closed. The right button fills between two
//! curves clicked one after the other (`shape.fill_between`).

use super::{Button, ToolEvent, ToolState};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use serde_json::json;

impl Engine {
    pub(super) fn fill_region_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let ToolEvent::Press { pos, button, .. } = ev else {
            return Ok(());
        };
        if !pos.is_finite() {
            return Ok(());
        }
        let hatch = match button {
            Button::Left => false,
            Button::Middle => true,
            Button::Right => return self.fill_between_click(pos),
        };
        let gap = self.pick_tol();
        let params = json!({"x": pos.x, "y": pos.y, "hatch": hatch, "gap": gap.clamp(0.0, 12_000.0)});
        match self.execute("shape.fill_region", &params) {
            Ok(_) => self.set_status(if hatch { "hatched region" } else { "filled region" }),
            Err(err) => self.set_status(err.message),
        }
        Ok(())
    }

    /// The right button: the first curve, then the second, then the fill
    /// between them.
    fn fill_between_click(&mut self, pos: Point) -> Result<(), EngineError> {
        let tol = self.pick_tol();
        let Some(id) = self.pick(pos, tol) else {
            self.set_status("Click a line or curve.");
            return Ok(());
        };
        match std::mem::take(&mut self.tool_state) {
            ToolState::FillBetween { first, at } => {
                let params = json!({
                    "first": first.0, "x1": at.x, "y1": at.y,
                    "second": id.0, "x2": pos.x, "y2": pos.y,
                });
                match self.execute("shape.fill_between", &params) {
                    Ok(_) => self.set_status("filled between curves"),
                    Err(err) => self.set_status(err.message),
                }
            }
            _ => {
                self.tool_state = ToolState::FillBetween { first: id, at: pos };
                self.set_status("Now click the second curve (or an axis or frame line).");
            }
        }
        Ok(())
    }
}
