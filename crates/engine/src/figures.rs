//! Several figures in one window (V15 step 5, `docs/redesign.md` §5): the
//! engine works on one figure at a time; the others wait as [`Figure`]s,
//! each with its own document, undo, view and file name. What belongs to
//! the window stays with the engine when figures are swapped: the mode, the
//! attributes for new objects, the cut buffer, the preferences, the units.

use crate::history::History;
use crate::{tools, Engine, View};
use rustfig_model::{Document, ObjectId};
use std::collections::BTreeSet;

/// A figure waiting in the background (a tab that is not the current one).
pub struct Figure {
    doc: Document,
    selection: Vec<ObjectId>,
    history: History,
    view: View,
    path: Option<String>,
    modified: bool,
    hidden_depths: BTreeSet<i32>,
}

impl Figure {
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// The figure for saving (open compounds closed in a copy).
    pub fn whole_doc(&self) -> std::borrow::Cow<'_, Document> {
        if self.doc.open.is_empty() {
            std::borrow::Cow::Borrowed(&self.doc)
        } else {
            std::borrow::Cow::Owned(self.doc.closed_all())
        }
    }
}

impl Engine {
    /// A new, empty figure as File New makes it: the current figure's page
    /// and units, the preamble new figures start with, no file name.
    pub fn blank_figure(&self) -> Figure {
        let doc = Document {
            settings: self.doc().settings.clone(),
            latex_preamble: self.new_figure_preamble(),
            ..Document::new()
        };
        Figure {
            doc,
            selection: Vec::new(),
            history: History::default(),
            view: View {
                integer_zoom: self.view.integer_zoom,
                size: self.view.size,
                ..View::default()
            },
            path: None,
            modified: false,
            hidden_depths: BTreeSet::new(),
        }
    }

    /// Nothing in the current figure yet: no file name, no change, no
    /// object, nothing to undo (a fresh window's figure, which Open fills
    /// instead of opening a second tab).
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && !self.modified && self.doc.objects.is_empty() && !self.history.can_undo()
    }

    /// Make `other` the current figure and put the current one into
    /// `other`. Text being typed is finished first; whatever else a mode
    /// was in the middle of (a shape being drawn, a located object, a
    /// center) is dropped, as Escape drops it.
    pub fn swap_figure(&mut self, other: &mut Figure) {
        self.end_bar_edit();
        if let Err(e) = self.finish_text() {
            self.set_status(e.message);
        }
        std::mem::swap(&mut self.doc, &mut other.doc);
        std::mem::swap(&mut self.selection, &mut other.selection);
        std::mem::swap(&mut self.history, &mut other.history);
        // The canvas size is the window's.
        other.view.size = self.view.size;
        std::mem::swap(&mut self.view, &mut other.view);
        std::mem::swap(&mut self.path, &mut other.path);
        std::mem::swap(&mut self.modified, &mut other.modified);
        std::mem::swap(&mut self.hidden_depths, &mut other.hidden_depths);
        self.tool_state = tools::ToolState::Idle;
        self.ignore_release = false;
        self.locate = None;
        self.locate_pick = None;
        self.set_point = None;
        self.intersect_first = None;
        self.exact_points.clear();
        self.release_at = None;
        self.snap_click = None;
        self.measure = Default::default();
        self.find_set.clear();
        self.preview = None;
        self.copy_pick = false;
        self.renamed = None;
        self.bbox_cache.borrow_mut().clear();
        *self.depth_cache.borrow_mut() = None;
        crate::use_packed_fonts(&self.doc);
        // Panels tied to the other figure's objects close; the canvas
        // draws anew (the revision only grows, so no cache confuses the two).
        self.bump_generation();
        self.bump_revision();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_figure_keeps_its_document_undo_and_name() {
        let mut e = Engine::new();
        e.execute("shape.circle", &json!({"cx": 0, "cy": 0, "r": 100})).unwrap();
        e.set_path(Some("a.fig".into()));
        e.set_tool(crate::ToolKind::CircleRadius);
        let mut other = e.blank_figure();
        assert!(other.path().is_none() && !other.is_modified());
        let generation = e.document_generation();
        let rev = e.revision();
        e.swap_figure(&mut other);
        assert!(e.is_blank());
        assert!(e.document_generation() != generation && e.revision() != rev);
        // The mode is the window's.
        assert_eq!(e.tool(), crate::ToolKind::CircleRadius);
        assert_eq!(other.path(), Some("a.fig"));
        assert!(other.is_modified());
        assert_eq!(other.doc().objects.len(), 1);
        e.execute("shape.circle", &json!({"cx": 0, "cy": 0, "r": 300})).unwrap();
        e.swap_figure(&mut other);
        assert_eq!(e.path(), Some("a.fig"));
        assert_eq!(e.doc().objects.len(), 1);
        e.execute("edit.undo", &json!({})).unwrap();
        assert!(e.doc().objects.is_empty());
        assert_eq!(other.doc().objects.len(), 1);
        assert!(other
            .doc()
            .objects
            .first()
            .is_some_and(|o| matches!(o.kind, rustfig_model::ObjectKind::Ellipse(_))));
    }
}
