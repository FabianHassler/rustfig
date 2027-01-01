//! Attached labels (V16, Text mode's middle button; RustFig's own): an
//! object whose [`Object::label_of`] names a top-level object keeps its
//! place beside that object. After every command that moves or changes the
//! labeled object, the label moves by as much as the middle of the object's
//! box moved, in the same undo step. A label moved by the command itself
//! keeps its new place (that is its new offset). Deleting the labeled object
//! turns the label into a plain object.

use crate::Engine;
use rustfig_model::{Document, Object, ObjectId};
use std::collections::HashSet;
use std::sync::Arc;

/// Longest chain of labels of labels followed in one command.
const MAX_PASSES: usize = 8;

enum Follow {
    Shift(f64, f64),
    Orphan,
}

/// How far the middle of `id`'s box moved from `before` to `doc`; `None`
/// when it did not change or is not in both.
fn moved(before: &Document, doc: &Document, id: ObjectId) -> Option<(f64, f64)> {
    let (a, b) = (before.get(id)?, doc.get(id)?);
    if std::ptr::eq(a, b) || a == b {
        return None;
    }
    let (ra, rb) = (a.geometry_bbox(), b.geometry_bbox());
    if ra.is_empty() || rb.is_empty() {
        return None;
    }
    let (ca, cb) = (ra.center(), rb.center());
    let (dx, dy) = (cb.x - ca.x, cb.y - ca.y);
    (dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0)).then_some((dx, dy))
}

fn same(before: &Document, o: &Arc<Object>) -> bool {
    before.get(o.id).is_some_and(|b| std::ptr::eq(b, &**o))
}

impl Engine {
    /// After a command: move the labels whose objects moved, and turn those
    /// whose object is gone into plain objects (with a message). Part of the
    /// command's undo step.
    pub(crate) fn follow_labels(&mut self, before: &Document) {
        if !self.doc().objects.iter().any(|o| o.label_of().is_some()) {
            return;
        }
        // Labels the command changed itself keep what it did.
        let mut done: HashSet<ObjectId> = self
            .doc()
            .objects
            .iter()
            .filter(|o| o.label_of().is_some() && !same(before, o))
            .map(|o| o.id)
            .collect();
        let mut orphans = 0;
        for _ in 0..MAX_PASSES {
            let mut todo: Vec<(usize, Follow)> = Vec::new();
            let doc = self.doc();
            for (i, o) in doc.objects.iter().enumerate() {
                let Some(to) = o.label_of() else { continue };
                if done.contains(&o.id) {
                    continue;
                }
                if to == o.id || doc.get(to).is_none() {
                    todo.push((i, Follow::Orphan));
                } else if let Some((dx, dy)) = moved(before, doc, to) {
                    todo.push((i, Follow::Shift(dx, dy)));
                }
            }
            if todo.is_empty() {
                break;
            }
            let doc = self.doc_mut();
            for (i, f) in todo {
                let Some(slot) = doc.objects.get_mut(i) else { continue };
                let o = Arc::make_mut(slot);
                done.insert(o.id);
                match f {
                    Follow::Shift(dx, dy) => o.translate(dx, dy),
                    Follow::Orphan => {
                        o.set_label_of(None);
                        orphans += 1;
                    }
                }
            }
        }
        if orphans > 0 {
            self.set_status(if orphans == 1 {
                "A label lost its object: it is a plain object now.".to_string()
            } else {
                format!("{orphans} labels lost their objects: they are plain objects now.")
            });
        }
    }
}
