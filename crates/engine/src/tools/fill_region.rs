//! Fill region mode (V16 step 7b; modes.md A8): the left button fills the
//! area around the click that the visible lines and curves enclose
//! (`shape.fill_region`), the middle button hatches it. Gaps smaller than
//! the pick distance count as closed.

use super::{Button, ToolEvent};
use crate::{Engine, EngineError};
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
            Button::Right => return Ok(()),
        };
        let gap = self.pick_tol();
        let params = json!({"x": pos.x, "y": pos.y, "hatch": hatch, "gap": gap.clamp(0.0, 12_000.0)});
        match self.execute("shape.fill_region", &params) {
            Ok(_) => self.set_status(if hatch { "hatched region" } else { "filled region" }),
            Err(err) => self.set_status(err.message),
        }
        Ok(())
    }
}
