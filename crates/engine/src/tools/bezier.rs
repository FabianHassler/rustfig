//! Bézier mode (V16, rule 2; modes.md): left adds a point, a click a
//! corner and a drag a smooth point whose handle follows the pointer;
//! middle finishes open, right finishes closed; Backspace removes the last
//! point, Esc cancels, Shift keeps 45° steps from the last point.

use super::{constrain_45, Button, Key, Overlay, ToolEvent, ToolState};
use crate::{Engine, EngineError};
use rustfig_model::{Bezier, BezierNode, Object, ObjectKind};
use serde_json::{json, Value};

impl Engine {
    pub(super) fn bezier_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        let tol = self.pick_tol();
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                let p = self.snap(pos);
                if let ToolState::Bezier { nodes, drag, cursor } = &mut self.tool_state {
                    *cursor = p;
                    if *drag {
                        if let Some(last) = nodes.last_mut() {
                            // A drag pulls the handle out; back near the
                            // point it is a corner again.
                            *last = if last.at.dist(p) > tol {
                                BezierNode::smooth(last.at, p)
                            } else {
                                BezierNode::corner(last.at)
                            };
                        }
                    }
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, shift } if pos.is_finite() => {
                let mut p = self.snap(pos);
                match button {
                    Button::Left => {
                        match &mut self.tool_state {
                            ToolState::Bezier { nodes, drag, cursor } => {
                                if let (true, Some(last)) = (shift, nodes.last()) {
                                    p = constrain_45(last.at, p);
                                }
                                nodes.push(BezierNode::corner(p));
                                *drag = true;
                                *cursor = p;
                            }
                            _ => {
                                self.tool_state = ToolState::Bezier {
                                    nodes: vec![BezierNode::corner(p)],
                                    drag: true,
                                    cursor: p,
                                };
                            }
                        }
                        Ok(())
                    }
                    Button::Middle | Button::Right => self.finish_bezier(button == Button::Right),
                }
            }
            ToolEvent::Release {
                button: Button::Left, ..
            } => {
                if let ToolState::Bezier { drag, .. } = &mut self.tool_state {
                    *drag = false;
                }
                Ok(())
            }
            ToolEvent::Key(Key::Backspace) | ToolEvent::Key(Key::Delete) => {
                if let ToolState::Bezier { nodes, drag, .. } = &mut self.tool_state {
                    nodes.pop();
                    *drag = false;
                    if nodes.is_empty() {
                        self.tool_state = ToolState::Idle;
                    }
                }
                Ok(())
            }
            ToolEvent::Key(Key::Escape) => {
                self.tool_state = ToolState::Idle;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Middle (open) or right (closed): the curve drawn so far, the
    /// pointer's position taken as a last corner if it is away from the
    /// last point (as the point by point modes take the finishing click).
    fn finish_bezier(&mut self, closed: bool) -> Result<(), EngineError> {
        let ToolState::Bezier { mut nodes, cursor, .. } = std::mem::replace(&mut self.tool_state, ToolState::Idle)
        else {
            return Ok(());
        };
        if nodes.last().is_some_and(|l| l.at.dist(cursor) > self.pick_tol()) {
            nodes.push(BezierNode::corner(cursor));
        }
        if nodes.len() < if closed { 3 } else { 2 } {
            self.set_status("A Bézier curve needs two points (closed: three).".to_string());
            return Ok(());
        }
        let pts: Vec<Value> = nodes
            .iter()
            .map(|n| {
                if n.is_corner() {
                    json!([n.at.x, n.at.y])
                } else {
                    json!([
                        n.at.x,
                        n.at.y,
                        n.handle_in.x,
                        n.handle_in.y,
                        n.handle_out.x,
                        n.handle_out.y
                    ])
                }
            })
            .collect();
        self.execute("shape.bezier", &json!({"points": pts, "closed": closed}))
            .map(|_| ())
    }

    /// The curve being drawn, its last piece to the pointer, and the last
    /// point's handles.
    pub(super) fn bezier_overlay(&self, ov: &mut Overlay) {
        let ToolState::Bezier { nodes, drag, cursor } = &self.tool_state else {
            return;
        };
        let mut shown = nodes.clone();
        if !*drag {
            shown.push(BezierNode::corner(*cursor));
        }
        if shown.len() >= 2 {
            ov.preview.push(Object::new(ObjectKind::Bezier(Bezier {
                style: self.indicator.style(),
                nodes: shown,
                closed: false,
                forward_arrow: None,
                backward_arrow: None,
            })));
        }
        ov.handles.extend(nodes.iter().map(|n| n.at));
        if let Some(last) = nodes.last().filter(|n| !n.is_corner()) {
            ov.handles.push(last.handle_in);
            ov.handles.push(last.handle_out);
            ov.guides.push(vec![last.handle_in, last.handle_out]);
        }
    }
}
