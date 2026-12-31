//! Array mode (V16, rule 4; RustFig's own, after xfig's array placement in
//! Copy): click an object, then left places a grid of copies (the pointer
//! sets the step from one copy to the next, the bar's Num X and Num Y
//! Copies the columns and rows), middle copies round the center clicked
//! next (the bar's Num Copies, Total Angle, Rotate Copies), right copies
//! along the path clicked next (Num Copies, Rotate Copies). The starting
//! button goes on with it; the bar's Glue Group glues the result.

use super::{Button, Highlight, Overlay, ToolEvent, ToolState};
use crate::cmd::array::{self, ArrayKind};
use crate::{Engine, EngineError};
use rustfig_geom::{Affine, Point};
use rustfig_model::{Object, ObjectId, ObjectKind};
use serde_json::json;

/// The most objects a preview draws (a large grid of a large drawing).
const MAX_PREVIEW: usize = 2000;

fn kind_button(kind: ArrayKind) -> Button {
    match kind {
        ArrayKind::Grid => Button::Left,
        ArrayKind::Polar => Button::Middle,
        ArrayKind::Path => Button::Right,
    }
}

impl Engine {
    pub(super) fn array_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        match ev {
            ToolEvent::Move { pos } if pos.is_finite() => {
                if let ToolState::Array { cursor, .. } = &mut self.tool_state {
                    *cursor = pos;
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, shift } if pos.is_finite() => self.array_click(pos, button, shift, false),
            ToolEvent::Release { pos, button } if pos.is_finite() => self.array_click(pos, button, false, true),
            _ => Ok(()),
        }
    }

    /// The path under `pos` for the right button: not one of `ids`.
    fn array_path_at(&self, pos: Point, ids: &[ObjectId]) -> Option<ObjectId> {
        let tol = self.pick_tol();
        let ok = |o: &Object| {
            !ids.contains(&o.id)
                && !matches!(o.kind, ObjectKind::Text(_) | ObjectKind::Compound(_))
                && array::path_points(o).is_some()
        };
        self.hits_where(pos, tol, &ok).into_iter().next()
    }

    /// The grid's step from the press to `pos` (Shift: horizontal,
    /// vertical or 45 degrees, as Move's).
    fn array_step(&self, start: Point, pos: Point, shift: bool) -> Point {
        let d = self.snap(pos) - start;
        if shift {
            super::constrain_delta(d)
        } else {
            d
        }
    }

    fn array_click(&mut self, pos: Point, button: Button, shift: bool, release: bool) -> Result<(), EngineError> {
        match self.tool_state.clone() {
            ToolState::Array { kind, .. } if button != kind_button(kind) => Ok(()),
            ToolState::Array { kind, ids, start, .. } => {
                let ids_v = crate::cmd::ids_value(&ids);
                let r = match kind {
                    ArrayKind::Grid => {
                        // A release ends only a drag away from the press.
                        if release && start.dist(pos) < 2.0 * self.pick_tol() {
                            return Ok(());
                        }
                        let d = self.array_step(start, pos, shift);
                        if d.len() < 1e-9 {
                            self.set_status("Move the pointer to set the step from one copy to the next.");
                            return Ok(());
                        }
                        self.tool_state = ToolState::Idle;
                        self.execute(
                            "edit.copy_array",
                            &json!({"ids": ids_v, "dx": d.x, "dy": d.y, "group": self.indicator.array_group}),
                        )
                    }
                    _ if release => return Ok(()),
                    ArrayKind::Polar => {
                        let c = self.snap(pos);
                        self.tool_state = ToolState::Idle;
                        self.execute("edit.array_polar", &json!({"ids": ids_v, "cx": c.x, "cy": c.y}))
                    }
                    ArrayKind::Path => {
                        let Some(path) = self.array_path_at(pos, &ids) else {
                            self.set_status("Click a line, spline, arc, ellipse or box to copy along.");
                            return Ok(());
                        };
                        self.tool_state = ToolState::Idle;
                        self.execute("edit.array_path", &json!({"ids": ids_v, "path": path.0}))
                    }
                };
                if let Err(err) = r {
                    self.set_status(format!("No copies: {}", err.message));
                }
                Ok(())
            }
            ToolState::Idle if !release => {
                let kind = match button {
                    Button::Left => ArrayKind::Grid,
                    Button::Middle => ArrayKind::Polar,
                    Button::Right => ArrayKind::Path,
                };
                let tol = self.pick_tol();
                let Some(id) = self.hits_where(pos, tol, &|_| true).into_iter().next() else {
                    self.set_status("Click the object to copy.");
                    return Ok(());
                };
                self.tool_state = ToolState::Array {
                    kind,
                    ids: vec![id],
                    start: self.snap(pos),
                    cursor: pos,
                };
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// The copies as they would be placed with the pointer here.
    pub(super) fn array_overlay(
        &self,
        kind: ArrayKind,
        ids: &[ObjectId],
        start: Point,
        cursor: Point,
        ov: &mut Overlay,
    ) {
        let objs: Vec<&Object> = ids.iter().filter_map(|id| self.doc().get(*id)).collect();
        for o in &objs {
            let bb = o.geometry_bbox();
            let mut markers = Vec::new();
            super::object_markers(o, &bb, &mut markers);
            let mut outline = bb.corners().to_vec();
            if let Some(f) = outline.first().copied() {
                outline.push(f);
            }
            ov.picked.push(Highlight { markers, outline });
        }
        let Some(refp) = array::reference(&objs) else {
            return;
        };
        let ind = &self.indicator;
        let ts: Vec<Affine> = match kind {
            ArrayKind::Grid => {
                let d = self.array_step(start, cursor, false);
                array::array_offsets(ind.num_x_copies, ind.num_y_copies, d.x, d.y)
                    .into_iter()
                    .map(|(x, y)| Affine::translate(x, y))
                    .collect()
            }
            ArrayKind::Polar => {
                let c = self.snap(cursor);
                ov.handles.push(c);
                array::polar_transforms(c, ind.num_copies, ind.array_angle, ind.array_rotate, refp)
            }
            ArrayKind::Path => match self.array_path_at(cursor, ids).and_then(|id| self.doc().get(id)) {
                Some(path) => match array::path_points(path) {
                    Some((pts, closed)) => array::path_transforms(&pts, closed, ind.num_copies, ind.array_rotate, refp),
                    None => Vec::new(),
                },
                None => Vec::new(),
            },
        };
        'out: for t in ts {
            for o in &objs {
                if ov.preview.len() >= MAX_PREVIEW {
                    break 'out;
                }
                let mut c = (*o).clone();
                c.transform(&t, false);
                ov.preview.push(c);
            }
        }
    }
}
