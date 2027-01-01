//! Guide mode (V16 step 7b; modes.md A10): left keeps a guide line through
//! two points, middle a guide circle (center, then radius), right a
//! horizontal or vertical guide through the point clicked, chosen by the
//! pointer's first movement after it. A drag does the same as two clicks.

use super::{Button, Overlay, ToolEvent, ToolState};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use serde_json::{json, Value};

/// The points of a circle's outline for the preview.
fn circle_points(c: Point, r: f64) -> Vec<Point> {
    (0..=64)
        .map(|i| {
            let t = f64::from(i) / 64.0 * std::f64::consts::TAU;
            Point::new(c.x + r * t.cos(), c.y + r * t.sin())
        })
        .collect()
}

impl Engine {
    pub(super) fn guide_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let tol = self.pick_tol();
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                let p = self.snap(pos);
                if let ToolState::Guide { button, start, cursor } = &mut self.tool_state {
                    *cursor = p;
                    // Right: the first movement chooses.
                    if *button == Button::Right && start.dist(p) > tol {
                        let (s, p) = (*start, p);
                        self.finish_guide(Button::Right, s, p);
                    }
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, .. } if pos.is_finite() => {
                let p = self.snap(pos);
                match self.tool_state.clone() {
                    ToolState::Guide { button: b, .. } if b != button => Ok(()),
                    ToolState::Guide { start, .. } => {
                        if start.dist(p) > 0.5 {
                            self.finish_guide(button, start, p);
                        }
                        Ok(())
                    }
                    ToolState::Idle => {
                        self.tool_state = ToolState::Guide {
                            button,
                            start: p,
                            cursor: p,
                        };
                        Ok(())
                    }
                    _ => Ok(()),
                }
            }
            // A drag: the release finishes.
            ToolEvent::Release { pos, button } if pos.is_finite() => {
                let p = self.snap(pos);
                if let ToolState::Guide { button: b, start, .. } = self.tool_state {
                    if b == button && start.dist(p) > tol {
                        self.finish_guide(button, start, p);
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The guide the button makes from `a` to `b` (`b` unused for none).
    fn guide_params(button: Button, a: Point, b: Point) -> Value {
        match button {
            Button::Left => json!({"kind": "line", "x1": a.x, "y1": a.y, "x2": b.x, "y2": b.y}),
            Button::Middle => json!({"kind": "circle", "cx": a.x, "cy": a.y, "r": a.dist(b)}),
            Button::Right if (b.x - a.x).abs() >= (b.y - a.y).abs() => json!({"kind": "horizontal", "y": a.y}),
            Button::Right => json!({"kind": "vertical", "x": a.x}),
        }
    }

    fn finish_guide(&mut self, button: Button, a: Point, b: Point) {
        self.tool_state = ToolState::Idle;
        let params = Self::guide_params(button, a, b);
        match self.execute("guide.add", &params) {
            Ok(_) => self.set_status("added guide"),
            Err(err) => self.set_status(err.message),
        }
    }

    pub(super) fn guide_overlay(&self, button: Button, start: Point, cursor: Point, ov: &mut Overlay) {
        match button {
            Button::Left => ov.guides.push(vec![start, cursor]),
            Button::Middle => {
                ov.guides.push(vec![start, cursor]);
                let r = start.dist(cursor);
                if r > 0.0 {
                    ov.guides.push(circle_points(start, r));
                }
            }
            Button::Right => {}
        }
        ov.handles = vec![start];
    }
}
