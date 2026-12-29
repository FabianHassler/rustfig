//! Dimension mode (V16, rule 4): left draws a dimension line (two points),
//! middle an angle mark (a point on the first side, the vertex, a point on
//! the second side; the angle also becomes Rotate's angle), right the radius of the circle or arc clicked, or the
//! area of a closed object, or the length of an open one, placed at the
//! click. With the bar's Measure only the value goes to the status line and
//! nothing is drawn; lengths and areas keep a running total until Escape
//! (xfig's three Measure modes, merged here).

use super::{markers::ObjMask, Button, ToolEvent, ToolState};
use crate::cmd::measure::{angle_3p, area_of, dimension_string, length_of};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::{Object, ObjectKind};
use serde_json::json;

/// Within this many degrees of 90 an angle gets a right-angle mark.
const RIGHT_ANGLE_TOL: f64 = 0.5;

impl Engine {
    pub(super) fn dimension_event(&mut self, ev: ToolEvent) -> Result<(), EngineError> {
        match ev {
            ToolEvent::Move { pos } => {
                let p = self.snap(pos);
                match &mut self.tool_state {
                    ToolState::Angle { cursor, .. } | ToolState::Points { cursor, .. } => *cursor = p,
                    _ => {}
                }
                Ok(())
            }
            ToolEvent::Press { pos, button, shift } if pos.is_finite() => self.dimension_press(pos, button, shift),
            _ => Ok(()),
        }
    }

    fn dimension_press(&mut self, pos: Point, button: Button, shift: bool) -> Result<(), EngineError> {
        let p = self.snap(pos);
        let only = self.indicator.measure_only;
        match self.tool_state.clone() {
            // The dimension line's second point (Shift: at a multiple of 45
            // degrees from the first).
            ToolState::Points { pts, .. } => {
                if button == Button::Right {
                    self.tool_state = ToolState::Idle;
                    return Ok(());
                }
                let Some(a) = pts.first().copied() else {
                    self.tool_state = ToolState::Idle;
                    return Ok(());
                };
                let b = if shift { super::constrain_45(a, p) } else { p };
                if button != Button::Left || a.dist(b) < 1e-6 {
                    return Ok(());
                }
                self.tool_state = ToolState::Idle;
                if only {
                    let s = dimension_string(self, a.dist(b), false);
                    self.set_status(format!("Distance: {s}"));
                    return Ok(());
                }
                self.execute(
                    "shape.dimension_line",
                    &json!({"x1": a.x, "y1": a.y, "x2": b.x, "y2": b.y}),
                )?;
                Ok(())
            }
            // The angle's vertex, then the second side.
            ToolState::Angle { pts, .. } => {
                if button == Button::Right {
                    self.tool_state = ToolState::Idle;
                    return Ok(());
                }
                if button != Button::Middle || pts.last().is_some_and(|l| l.dist(p) < 1e-6) {
                    return Ok(());
                }
                let [a, v] = pts.as_slice() else {
                    self.tool_state = ToolState::Angle {
                        pts: [pts.as_slice(), &[p]].concat(),
                        cursor: p,
                    };
                    return Ok(());
                };
                let (a, v) = (*a, *v);
                self.tool_state = ToolState::Idle;
                let points = json!([[a.x, a.y], [v.x, v.y], [p.x, p.y]]);
                // The angle becomes Rotate's angle too (xfig's "save").
                let measure = json!({ "points": points, "save": true });
                if only {
                    let _ = self.execute("object.measure_angle", &measure);
                    return Ok(());
                }
                // The angle runs from 0 to 360 degrees, either way round.
                let right = angle_3p(a, v, p).is_some_and(|r| {
                    let d = r.to_degrees();
                    (d - 90.0).abs() < RIGHT_ANGLE_TOL || (d - 270.0).abs() < RIGHT_ANGLE_TOL
                });
                let mark = if right { "right" } else { "arc" };
                if let Err(e) = self.execute("object.annotate_angle", &json!({ "points": points, "mark": mark })) {
                    self.set_status(e.message);
                    return Ok(());
                }
                let _ = self.execute("object.measure_angle", &measure);
                Ok(())
            }
            ToolState::Idle => match button {
                Button::Left => {
                    self.tool_state = ToolState::Points {
                        pts: vec![p],
                        cursor: p,
                        freehand: false,
                        center: None,
                        dimension: true,
                    };
                    Ok(())
                }
                Button::Middle => {
                    self.tool_state = ToolState::Angle {
                        pts: vec![p],
                        cursor: p,
                    };
                    Ok(())
                }
                Button::Right => self.dimension_object(pos, p),
            },
            _ => Ok(()),
        }
    }

    /// The right button: radius, area or length of the object under the
    /// pointer.
    fn dimension_object(&mut self, pos: Point, at: Point) -> Result<(), EngineError> {
        let tol = self.pick_tol();
        let mask = dimension_mask();
        let Some(id) = self.hit_test_where(pos, tol, &|o| mask.admits(o)) else {
            self.set_status("Click a circle or arc (radius), a closed object (area) or a line (length).");
            return Ok(());
        };
        let Some(o) = self.doc().get(id).cloned() else {
            return Ok(());
        };
        let only = self.indicator.measure_only;
        if let Some((center, r)) = radius_of(&o) {
            let s = dimension_string(self, r, false);
            if only {
                self.set_status(format!("Radius: {s}"));
                return Ok(());
            }
            // From the center toward the click, as long as the radius.
            let d = at - center;
            let len = d.x.hypot(d.y);
            let dir = if len.is_finite() && len > 1e-9 {
                Point::new(d.x / len, d.y / len)
            } else {
                Point::new(1.0, 0.0)
            };
            let end = Point::new(center.x + dir.x * r, center.y + dir.y * r);
            self.execute(
                "shape.dimension_line",
                &json!({"x1": center.x, "y1": center.y, "x2": end.x, "y2": end.y, "text": format!("R {s}")}),
            )?;
            return Ok(());
        }
        let closed = is_closed(&o);
        if only {
            // The running totals of xfig's Measure modes.
            let cmd = if closed {
                "object.measure_area"
            } else {
                "object.measure_length"
            };
            let _ = self.execute(cmd, &json!({"id": id.0, "add": true}));
            return Ok(());
        }
        let label = if closed {
            area_of(&o).map(|(_, a)| dimension_string(self, a.abs(), true))
        } else {
            length_of(&o).map(|(_, l)| dimension_string(self, l, false))
        };
        let Some(label) = label else {
            self.set_status("This object cannot be measured.");
            return Ok(());
        };
        self.execute("shape.text", &json!({"x": at.x, "y": at.y, "text": label}))?;
        Ok(())
    }

    /// Escape in Dimension mode with Measure only: the running totals go
    /// back to 0.
    pub(super) fn reset_measure_totals(&mut self) {
        for what in ["length", "area"] {
            let _ = self.execute("object.measure_reset", &json!({ "what": what }));
        }
        self.set_status("Running totals reset to 0.");
    }
}

/// What the right button can measure.
pub(super) fn dimension_mask() -> ObjMask {
    ObjMask::LENMEAS_OBJECT.union(ObjMask::AREAMEAS_OBJECT)
}

/// The center and radius of a circle or an arc.
fn radius_of(o: &Object) -> Option<(Point, f64)> {
    let (c, r) = match &o.kind {
        ObjectKind::Ellipse(e) if e.kind.is_circle() => (e.center, e.radii.x.abs()),
        ObjectKind::Arc(a) => (a.center, a.center.dist(a.points[0])),
        _ => return None,
    };
    (r.is_finite() && r > 0.0).then_some((c, r))
}

/// Closed objects have an area; open ones a length.
fn is_closed(o: &Object) -> bool {
    use rustfig_model::PolyKind;
    match &o.kind {
        ObjectKind::Polyline(l) => l.kind != PolyKind::Polyline,
        ObjectKind::Spline(s) => s.closed,
        ObjectKind::Ellipse(_) => true,
        _ => false,
    }
}
