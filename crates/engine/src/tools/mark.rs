//! Mark mode (V16, rule 4; RustFig's own): one click places a mark at the
//! snapped point: left a vertex dot, middle an open circle, right a cross,
//! of the bar's Mark Size.

use super::{Button, ToolEvent};
use crate::cmd::mark::MarkKind;
use crate::{Engine, EngineError};
use serde_json::json;

impl Engine {
    pub(super) fn mark_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let ToolEvent::Press { pos, button, .. } = ev else {
            return Ok(());
        };
        if !pos.is_finite() {
            return Ok(());
        }
        let kind = match button {
            Button::Left => MarkKind::Dot,
            Button::Middle => MarkKind::Circle,
            Button::Right => MarkKind::Cross,
        };
        let p = self.snap(pos);
        self.execute("shape.mark", &json!({"x": p.x, "y": p.y, "kind": kind.name()}))?;
        Ok(())
    }
}
