//! Axes mode (V16, rule 4; RustFig's own): the starting button chooses the
//! kind and goes on with it. Left: the origin, then the pointer sets the x
//! and y tips (click again, or drag). Middle: a box (two corners, or a
//! drag), axes crossing at its center. Right: 3D: the origin, then the x
//! tip along the bar's Axes Angle, the y tip, the z tip.

use super::{Button, Overlay, ToolEvent, ToolState};
use crate::cmd::axes::{axes_for, axes_object, points_for, AxesKind, LABELS};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use serde_json::json;

/// What the next click gives.
pub(super) fn next_hint(kind: AxesKind, placed: usize) -> &'static str {
    match (kind, placed) {
        (AxesKind::Corner, _) => "axes' tips",
        (AxesKind::Middle, _) => "box corner",
        (AxesKind::ThreeD, 1) => "x tip",
        (AxesKind::ThreeD, 2) => "y tip",
        (AxesKind::ThreeD, _) => "z tip",
    }
}

fn kind_button(kind: AxesKind) -> Button {
    match kind {
        AxesKind::Corner => Button::Left,
        AxesKind::Middle => Button::Middle,
        AxesKind::ThreeD => Button::Right,
    }
}

/// The labels for `n` axes of `kind`.
fn labels(kind: AxesKind) -> Vec<String> {
    let n = if kind == AxesKind::ThreeD { 3 } else { 2 };
    LABELS.iter().take(n).map(|s| (*s).to_string()).collect()
}

impl Engine {
    pub(super) fn axes_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                let p = self.snap(pos);
                if let ToolState::Axes { cursor, .. } = &mut self.tool_state {
                    *cursor = p;
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, .. } if pos.is_finite() => self.axes_click(pos, button, false),
            ToolEvent::Release { pos, button } if pos.is_finite() => self.axes_click(pos, button, true),
            _ => Ok(()),
        }
    }

    /// A click (or the release that ends a drag from the first point).
    fn axes_click(&mut self, pos: Point, button: Button, release: bool) -> Result<(), EngineError> {
        let p = self.snap(pos);
        match self.tool_state.clone() {
            ToolState::Axes { kind, .. } if button != kind_button(kind) => Ok(()),
            ToolState::Axes { kind, mut pts, .. } => {
                // A release counts only as the end of a drag away from the
                // first point.
                if release && (pts.len() != 1 || pts.first().is_some_and(|f| f.dist(p) < 2.0 * self.pick_tol())) {
                    return Ok(());
                }
                if pts.last().is_some_and(|l| l.dist(p) < 1.0) {
                    return Ok(());
                }
                pts.push(p);
                if pts.len() < points_for(kind) {
                    self.tool_state = ToolState::Axes { kind, pts, cursor: p };
                    return Ok(());
                }
                let axes = axes_for(kind, &pts, self.indicator.axes_angle);
                if axes.len() < labels(kind).len() {
                    self.set_status("Every axis needs a length: click farther from the origin.");
                    pts.pop();
                    self.tool_state = ToolState::Axes { kind, pts, cursor: p };
                    return Ok(());
                }
                let list: Vec<[f64; 4]> = axes.iter().map(|(a, b)| [a.x, a.y, b.x, b.y]).collect();
                self.tool_state = ToolState::Idle;
                self.execute(
                    "shape.axes",
                    &json!({"axes": list, "labels": labels(kind), "kind": kind.name()}),
                )?;
                Ok(())
            }
            ToolState::Idle if !release => {
                let kind = match button {
                    Button::Left => AxesKind::Corner,
                    Button::Middle => AxesKind::Middle,
                    Button::Right => AxesKind::ThreeD,
                };
                self.tool_state = ToolState::Axes {
                    kind,
                    pts: vec![p],
                    cursor: p,
                };
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The axes as they would be with the pointer as the next point.
    pub(super) fn axes_overlay(&self, kind: AxesKind, pts: &[Point], cursor: Point, ov: &mut Overlay) {
        let mut all = pts.to_vec();
        all.push(cursor);
        let axes = axes_for(kind, &all, self.indicator.axes_angle);
        let n = axes.len();
        let labels: Vec<String> = labels(kind).into_iter().take(n).collect();
        if let Some(o) = axes_object(
            self,
            self.indicator.style(),
            kind,
            &axes,
            &labels,
            self.indicator.axes_arrows,
            crate::cmd::axes::ticks_of(self, self.indicator.axes_ticks, self.indicator.axes_numbers),
        ) {
            ov.preview.push(o);
        }
        ov.handles = pts.to_vec();
    }
}
