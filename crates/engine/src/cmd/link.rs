//! Links (V16, Connect mode; RustFig's own): a line from one object (or a
//! free point) to another that is rerouted whenever they change, in the
//! same undo step (`Engine::reroute_links`). Deleting an end's object turns
//! the link into a plain line.

use super::{opt_str, param, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::Point;
use rustfig_model::annotation::{route_link, Annotation, LinkEnd, LinkKind};
use rustfig_model::{Document, Object, ObjectId, ObjectKind, PolyKind, Polyline};
use serde_json::Value;

pub(super) fn commands() -> Vec<Command> {
    vec![Command {
        id: "shape.link",
        label: "Add link",
        menu: "",
        shortcut: "",
        params: "{\"from\", \"to\": a top-level object's id, or [x, y] for a free end, \"from_at\"?, \"to_at\"?: [fx, fy] (the end fixed at that point of the object's box, as fractions: [0, 0] its top left corner, [1, 1] its bottom right; left out: on the object's outline toward the other end), \"kind\"?: straight|elbow|curved (default straight)} + style and the arrow parameters of shape.polyline (default the indicator's)  — a line from one object to another that follows them when they move, scale or change (rerouted in the same undo step); Connect mode's left, middle and right buttons. Deleting an end's object turns it into a plain line. Returns {\"id\"}",
        mutates: true,
        enabled: super::always,
        run: link,
    }]
}

/// An end from its parameters.
fn end(e: &Engine, p: &Value, key: &str, at_key: &str) -> Result<LinkEnd, EngineError> {
    let bad = |m: String| EngineError::bad_params(m);
    let at = match param(p, at_key).filter(|v| !v.is_null()) {
        None => None,
        Some(v) => {
            let n: Vec<f64> = v
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            match n.as_slice() {
                [x, y] if (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y) => Some(Point::new(*x, *y)),
                _ => return Err(bad(format!("{at_key} is [fx, fy], each 0 to 1"))),
            }
        }
    };
    match param(p, key) {
        Some(Value::Number(n)) => {
            let id = n
                .as_u64()
                .map(ObjectId)
                .ok_or_else(|| bad(format!("{key} must be an object id")))?;
            if e.doc().get(id).is_none() {
                return Err(bad(format!("{key}: no top-level object {}", id.0)));
            }
            Ok(LinkEnd::Object { id, at })
        }
        Some(Value::Array(a)) => {
            let n: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
            match n.as_slice() {
                [x, y] if x.is_finite() && y.is_finite() && x.abs() < 1e7 && y.abs() < 1e7 => {
                    if at.is_some() {
                        return Err(bad(format!("{at_key} needs an object at {key}")));
                    }
                    Ok(LinkEnd::Free(Point::new(x.round(), y.round())))
                }
                _ => Err(bad(format!("{key} as a point is [x, y]"))),
            }
        }
        _ => Err(bad(format!("{key} is an object id or [x, y]"))),
    }
}

fn link(e: &mut Engine, p: &Value) -> CmdResult {
    let from = end(e, p, "from", "from_at")?;
    let to = end(e, p, "to", "to_at")?;
    if from.object().is_some() && from.object() == to.object() {
        return Err(EngineError::bad_params("a link joins two different objects"));
    }
    let kind = match opt_str(p, "kind")? {
        None => LinkKind::Straight,
        Some(k) => LinkKind::from_name(k).ok_or_else(|| EngineError::bad_params(format!("unknown link kind {k:?}")))?,
    };
    let pts = route_link(e.doc(), &from, &to, kind)
        .ok_or_else(|| EngineError::bad_params("the two ends are at the same place"))?;
    let mut style = super::shape::style_from(e, p)?;
    style.area_fill = -1;
    let mut line = Polyline::new(PolyKind::Polyline, style, pts);
    let (fwd, back) = super::shape::arrows_from(e, p)?;
    line.forward_arrow = fwd;
    line.backward_arrow = back;
    let mut o = Object::new(ObjectKind::Polyline(line));
    o.extras_mut().annotation = Some(Annotation::Link { from, to, kind });
    super::shape::added(e, o)
}

/// What a reroute did to one link.
enum Reroute {
    /// The new points.
    Points(Vec<Point>),
    /// An end's object is gone: a plain line now.
    Orphan,
}

/// The links whose ends (or themselves) changed between `before` and
/// `doc`, and what to do with each.
fn reroutes(before: &Document, doc: &Document) -> Vec<(usize, Reroute)> {
    let changed = |id: ObjectId| -> bool {
        match (before.get(id), doc.get(id)) {
            (Some(a), Some(b)) => !std::ptr::eq(a, b) && a != b,
            _ => true,
        }
    };
    let mut out = Vec::new();
    for (i, o) in doc.objects.iter().enumerate() {
        let Some(Annotation::Link { from, to, kind }) = o.extras.as_ref().and_then(|x| x.annotation.as_ref()) else {
            continue;
        };
        let ends: Vec<ObjectId> = [from.object(), to.object()].into_iter().flatten().collect();
        let own = before.get(o.id).is_none_or(|b| !std::ptr::eq(b, &**o));
        if !own && !ends.iter().any(|id| changed(*id)) {
            continue;
        }
        if ends.iter().any(|id| doc.get(*id).is_none()) {
            out.push((i, Reroute::Orphan));
            continue;
        }
        if let Some(pts) = route_link(doc, from, to, *kind) {
            let same = matches!(&o.kind, ObjectKind::Polyline(l) if l.points == pts);
            if !same {
                out.push((i, Reroute::Points(pts)));
            }
        }
    }
    out
}

impl Engine {
    /// After a command: reroute the links whose objects changed, and turn
    /// those that lost an object into plain lines (with a message). Part of
    /// the command's undo step.
    pub(crate) fn reroute_links(&mut self, before: &Document) {
        if !self.doc().objects.iter().any(|o| {
            matches!(
                o.extras.as_ref().and_then(|x| x.annotation.as_ref()),
                Some(Annotation::Link { .. })
            )
        }) {
            return;
        }
        let todo = reroutes(before, self.doc());
        if todo.is_empty() {
            return;
        }
        let mut orphans = 0;
        let doc = self.doc_mut();
        for (i, r) in todo {
            let Some(slot) = doc.objects.get_mut(i) else { continue };
            let o = std::sync::Arc::make_mut(slot);
            match r {
                Reroute::Points(pts) => {
                    if let ObjectKind::Polyline(l) = &mut o.kind {
                        l.points = pts;
                    }
                }
                Reroute::Orphan => {
                    if let Some(x) = o.extras.as_mut() {
                        x.annotation = None;
                    }
                    o.drop_empty_extras();
                    orphans += 1;
                }
            }
        }
        if orphans > 0 {
            self.set_status(if orphans == 1 {
                "A link lost an end's object: it is a plain line now.".to_string()
            } else {
                format!("{orphans} links lost an end's object: they are plain lines now.")
            });
        }
    }
}
