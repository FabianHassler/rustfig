//! Brace mode (V16, rule 4; RustFig's own): the button that starts sets
//! the kind (left curly brace, middle square bracket, right round
//! bracket) and goes on with it; two clicks give the span (Shift: horizontal or vertical), the
//! pointer then sets the height and the side, a third click finishes.

use super::{Button, Overlay, ToolEvent, ToolState};
use crate::cmd::brace::{brace_object, BraceKind};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use serde_json::json;

/// `p` moved onto the horizontal or the vertical through `a`, whichever is
/// nearer.
fn hv(a: Point, p: Point) -> Point {
    if (p.x - a.x).abs() >= (p.y - a.y).abs() {
        Point::new(p.x, a.y)
    } else {
        Point::new(a.x, p.y)
    }
}

/// The signed height of `p` over the span from `a` to `b`: positive to the
/// right of the way from `a` to `b` on the page.
fn height(a: Point, b: Point, p: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return 0.0;
    }
    ((p.x - a.x) * -dy + (p.y - a.y) * dx) / len
}

/// The button that draws `kind`.
fn kind_button(kind: BraceKind) -> Button {
    match kind {
        BraceKind::Curly => Button::Left,
        BraceKind::Square => Button::Middle,
        BraceKind::Round => Button::Right,
    }
}

impl Engine {
    pub(super) fn brace_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                let p = self.snap(pos);
                if let ToolState::Brace { cursor, .. } = &mut self.tool_state {
                    *cursor = p;
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, shift } if pos.is_finite() => self.brace_press(pos, button, shift),
            _ => Ok(()),
        }
    }

    fn brace_press(&mut self, pos: Point, button: Button, shift: bool) -> Result<(), EngineError> {
        let p = self.snap(pos);
        match self.tool_state.clone() {
            // Only the button that started the brace goes on with it.
            ToolState::Brace { kind, .. } if button != kind_button(kind) => Ok(()),
            ToolState::Brace { kind, pts, .. } => match pts.as_slice() {
                [a] => {
                    let b = if shift { hv(*a, p) } else { p };
                    if a.dist(b) >= 2.0 {
                        self.tool_state = ToolState::Brace {
                            kind,
                            pts: vec![*a, b],
                            cursor: p,
                        };
                    }
                    Ok(())
                }
                [a, b] => {
                    let h = height(*a, *b, p);
                    let params = json!({"x1": a.x, "y1": a.y, "x2": b.x, "y2": b.y, "height": h, "kind": kind.name()});
                    match self.execute("shape.brace", &params) {
                        Ok(_) => self.tool_state = ToolState::Idle,
                        Err(err) => self.set_status(err.message),
                    }
                    Ok(())
                }
                _ => {
                    self.tool_state = ToolState::Idle;
                    Ok(())
                }
            },
            ToolState::Idle => {
                let kind = match button {
                    Button::Left => BraceKind::Curly,
                    Button::Middle => BraceKind::Square,
                    Button::Right => BraceKind::Round,
                };
                self.tool_state = ToolState::Brace {
                    kind,
                    pts: vec![p],
                    cursor: p,
                };
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The span's rubber band, then the brace as it would be.
    pub(super) fn brace_overlay(&self, kind: BraceKind, pts: &[Point], cursor: Point, ov: &mut Overlay) {
        match pts {
            [a] => ov.guides.push(vec![*a, cursor]),
            [a, b] => {
                let h = height(*a, *b, cursor);
                let tip = self.indicator.brace_tip.clamp(0.0, 100.0) / 100.0;
                match brace_object(self.indicator.style(), kind, *a, *b, h, tip) {
                    Some(o) => ov.preview.push(o),
                    None => ov.guides.push(vec![*a, *b]),
                }
            }
            _ => {}
        }
        ov.handles = pts.to_vec();
    }
}
