//! RustFig engine (layer L4): the document session.
//!
//! The engine owns the document, selection, undo history, current drawing
//! attributes (the "indicator panel"), view state and the active tool.
//! Every user-visible action is a command in [`cmd`]; tools turn pointer
//! events into commands. The UI, the control channel and MCP all drive the
//! engine through [`Engine::execute`] and [`Engine::tool_event`].

mod anglegeom;
pub mod cmd;
pub mod cmdline;
pub mod coords;
pub mod dimline;
pub mod dirs;
mod error;
pub mod export;
pub mod export_panel;
pub mod figures;
pub mod file_panel;
mod globals;
pub mod guard;
mod history;
pub mod import;
mod indicator;
mod labels;
pub mod latex_preview;
pub mod library;
mod links;
pub mod midarrow;
mod packing;
pub mod picture;
pub mod plot;
pub mod prefs;
pub mod print;
#[cfg(not(target_arch = "wasm32"))]
mod proc;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
mod region;
pub mod snap;
mod special_fns;
pub mod styles;
pub mod thumbnail;
pub mod tools;
mod view;

pub use anglegeom::{constrain as constrain_angle, AngleGeom};
pub use cmd::file::{base64, base64_decode, export_job, ExportJob};
pub use error::EngineError;
pub use indicator::GridUnit;
pub use indicator::{
    arrow_choice, arrow_choice_of, arrow_unit, GridMode, Indicator, LinkMode, SnapMode, TextAnchor, UpdateFlag,
};
pub use region::Region;
pub use rustfig_format::Compression;
pub use snap::ObjectSnap;
pub use tools::{Button, CursorKind, Key, MouseHints, Overlay, ToolEvent, ToolKind};
pub use view::{UnitScale, View};

pub use rustfig_format as format;
pub use rustfig_geom as geom;
pub use rustfig_model as model;
pub use rustfig_render as render;
pub use rustfig_text as text;

use history::History;
use rustfig_geom::{Point, Rect};
use rustfig_model::{Document, Object, ObjectId, ObjectKind, Text};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

/// A cached box of a top-level object: the picking box (a superset of the
/// drawn object) and, once asked for, fig2dev's bounds of it.
type BoxEntry = (Arc<Object>, Rect, std::cell::Cell<Option<Rect>>);

/// Objects per depth, by depth.
type DepthCounts = Vec<(i32, usize)>;

/// Something the engine asks the UI to do (open a dialog, pick a file).
#[derive(Debug, Clone, PartialEq)]
pub enum UiRequest {
    /// Choose a picture file to place in `rect` (Fig units).
    PickPicture { rect: Rect, keep_aspect: bool },
    /// Open the attribute editor for an object.
    EditObject { id: ObjectId },
    /// Edit the whole figure's comments (xfig's middle button in Edit mode).
    EditFigureComments,
    /// Edit the shape factor of one control point of a spline (xfig's right
    /// button in Edit mode).
    EditSplinePoint { id: ObjectId, index: usize },
    /// Paste the system clipboard's text into the text being typed (xfig's
    /// Shift+middle "paste text" in Text mode); it comes back as text input.
    PasteText,
    /// Open the library panel (xfig's library mode button, and the middle
    /// button while a library object is in hand).
    OpenLibrary,
    /// Open the Plot dialog (plan E12): for a new plot in `rect` (Fig units;
    /// `None`: at the origin), or to edit the plot compound `edit`.
    PlotDialog { rect: Option<Rect>, edit: Option<ObjectId> },
}

/// The document session.
pub struct Engine {
    doc: Document,
    selection: Vec<ObjectId>,
    history: History,
    /// Current attributes for new objects.
    pub indicator: Indicator,
    pub view: View,
    /// Ruler units and figure scale.
    pub unit_scale: UnitScale,
    /// The Snap menu's mode for the next point (xfig's `snap_mode`).
    object_snap: Option<ObjectSnap>,
    /// Keep the snap mode after it was used (Snap › Hold).
    snap_held: bool,
    /// Intersect: the first object, waiting for the second.
    intersect_first: Option<Object>,
    /// The measure modes' running totals (plan D5).
    measure: cmd::measure::MeasureState,
    /// Points placed by an object snap during the current operation; grid
    /// rounding leaves them alone.
    exact_points: Vec<Point>,
    /// The release that follows a snapped press happens at the snapped
    /// point, so the tool sees a click there.
    release_at: Option<Point>,
    /// Where the user clicked when the press was snapped: tools pick the
    /// object there and measure from the snapped point.
    snap_click: Option<Point>,
    /// Shift+click's "Locate Object" mark (xfig's `do_object_search`).
    locate: Option<tools::Locate>,
    /// Convert: the kind of the last spline made into a line, restored when
    /// a line becomes a spline (xfig's static `flag`).
    convert_kind: rustfig_model::SplineKind,
    /// While a plain click acts on a located object, the one it must pick.
    locate_pick: Option<ObjectId>,
    /// Shift is down on this press: pick the last matching object of a depth
    /// (xfig's `shift` in `u_search.c` searches from the end of each list).
    pick_last: bool,
    tool: ToolKind,
    tool_state: tools::ToolState,
    /// Super/subscript state of the text being typed.
    text_sub: tools::TextSub,
    /// Rotate's center or Flip's anchor set with the right button (xfig's
    /// `setcenter` / `setanchor`).
    set_point: Option<Point>,
    /// Rule 2 (V16): where the left press that started a shape was, while
    /// the button is held (a press-drag draws freehand or one segment).
    points_press: Option<Point>,
    /// The shape being finished closes (the right button in a point by
    /// point mode).
    closing: bool,
    /// The button that picked up the point being placed in Points mode
    /// (placed with the same button).
    point_button: tools::Button,
    /// Edit mode's left button (V16): the object the bar edits live, and
    /// the new objects' attributes to restore when the editing ends.
    bar_edit: Option<(ObjectId, Box<Indicator>)>,
    clipboard: Vec<Object>,
    /// The system clipboard for "Copy as picture" (E14), when the front end has one.
    picture_clipboard: Option<Box<dyn picture::PictureClipboard>>,
    /// Where Print sends its PDF (B5); refuses until the front end attaches one.
    spooler: Box<dyn print::Spooler>,
    /// The Print panel's batch: figures waiting to be printed together.
    pub(crate) print_batch: Vec<print::BatchItem>,
    /// The Fig text this engine last put on the system clipboard (E7): a
    /// clipboard holding the same text is the cut buffer itself.
    pub(crate) last_fig: Option<String>,
    path: Option<String>,
    modified: bool,
    revision: u64,
    /// Counts the documents replaced (new, open, revert): panels tied to
    /// the objects of the previous one close when it changes.
    generation: u64,
    /// Depths hidden in the depth manager.
    pub hidden_depths: BTreeSet<i32>,
    /// Where crash-recovery copies live (`recovery`); `None` is the
    /// platform's folder.
    pub recovery_dir: Option<std::path::PathBuf>,
    /// Preferences (E1): xfig's resources and RustFig's settings.
    pub prefs: prefs::Prefs,
    /// Set when `prefs` changed and should be written.
    pub prefs_dirty: bool,
    /// WYSIWYG LaTeX text (F8): TeX typesets the special texts for the canvas.
    pub latex: latex_preview::LatexPreview,
    /// xfig's `-scale_factor`: open, merge and `-update` scale each file
    /// by this as they read it (1: unchanged).
    pub read_scale: f64,
    /// Edit > Copy as Picture waits for its objects (xfig has no
    /// selection): left an object, middle a region, right the whole figure.
    pub(crate) copy_pick: bool,
    /// Find mode's match set (top-level object ids, in the order added).
    pub(crate) find_set: Vec<ObjectId>,
    /// A transient preview of attribute changes on objects (`preview.set`):
    /// shown through the overlay, never part of the document.
    pub(crate) preview: Option<cmd::Preview>,
    /// A Ctrl press was refused (a tool at work): its release must not finish anything.
    pub(crate) ignore_release: bool,
    /// Draw objects on hidden depths in gray (xfig's "Gray"); otherwise
    /// they aren't drawn ("Blank").
    pub gray_hidden_depths: bool,
    pub show_page_border: bool,
    /// Show Lengths: the dx / dy triangle of the segment being drawn.
    pub show_lengths: bool,
    /// View › Guides › Show: the figure's guides are drawn (V16).
    pub show_guides: bool,
    /// The `crosshair` resource: full-window lines through the pointer while
    /// drawing or editing.
    pub crosshair: bool,
    requests: Vec<UiRequest>,
    status: String,
    /// Set by [`Engine::doc_mut`] while a command runs.
    changed: bool,
    /// Set by File New while it runs: the file name before it, which its
    /// undo step gives back (xfig's `undo_load`).
    renamed: Option<Option<String>>,
    /// Bounding boxes of the top-level objects, each with the object it
    /// belongs to: a changed object is a new `Arc`, so entries stay right
    /// even while a command runs.
    bbox_cache: std::cell::RefCell<Vec<BoxEntry>>,
    /// [`Engine::depth_counts`] for the revision it was counted at.
    depth_cache: std::cell::RefCell<Option<(u64, DepthCounts)>>,
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}

impl Engine {
    pub fn new() -> Engine {
        Engine {
            doc: Document::new(),
            selection: Vec::new(),
            history: History::default(),
            renamed: None,
            indicator: Indicator::default(),
            view: View::default(),
            unit_scale: UnitScale::default(),
            object_snap: None,
            snap_held: false,
            intersect_first: None,
            measure: cmd::measure::MeasureState::default(),
            exact_points: Vec::new(),
            release_at: None,
            snap_click: None,
            locate: None,
            convert_kind: rustfig_model::SplineKind::Interpolated,
            locate_pick: None,
            pick_last: false,
            tool: ToolKind::None,
            tool_state: tools::ToolState::Idle,
            text_sub: tools::TextSub::default(),
            set_point: None,
            points_press: None,
            closing: false,
            point_button: tools::Button::Left,
            bar_edit: None,
            clipboard: Vec::new(),
            picture_clipboard: None,
            spooler: Box::new(print::NoSpooler),
            print_batch: Vec::new(),
            last_fig: None,
            path: None,
            modified: false,
            generation: 0,
            revision: 1,
            hidden_depths: BTreeSet::new(),
            recovery_dir: None,
            prefs: prefs::Prefs::default(),
            prefs_dirty: false,
            latex: latex_preview::LatexPreview::new(),
            read_scale: 1.0,
            copy_pick: false,
            find_set: Vec::new(),
            preview: None,
            ignore_release: false,
            gray_hidden_depths: true,
            show_page_border: true,
            show_lengths: false,
            show_guides: true,
            crosshair: false,
            requests: Vec::new(),
            status: "READY. Select a mode or load a file".to_string(),
            changed: false,
            bbox_cache: std::cell::RefCell::new(Vec::new()),
            depth_cache: std::cell::RefCell::new(None),
        }
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// The whole figure for saving and exporting: with a compound open
    /// (`compound.open`) the drawing waits in the open levels, and this
    /// closes them in a copy (xfig's `close_all_compounds` before saving).
    pub fn whole_doc(&self) -> std::borrow::Cow<'_, Document> {
        if self.doc.open.is_empty() {
            std::borrow::Cow::Borrowed(&self.doc)
        } else {
            std::borrow::Cow::Owned(self.doc.closed_all())
        }
    }

    /// Only the visible part of the figure: the members of the innermost
    /// open compound (xfig's "Save Part"), or the whole figure when none is
    /// open.
    pub fn visible_part(&self) -> std::borrow::Cow<'_, Document> {
        if self.doc.open.is_empty() {
            std::borrow::Cow::Borrowed(&self.doc)
        } else {
            let mut d = self.doc.clone();
            d.open.clear();
            std::borrow::Cow::Owned(d)
        }
    }

    /// How many compounds are open, one inside the other.
    pub fn open_compounds(&self) -> usize {
        self.doc.open.len()
    }

    /// Memory the undo and redo steps hold of their own (an estimate; they
    /// share unchanged objects with the document).
    pub fn undo_bytes(&self) -> usize {
        self.history.bytes()
    }

    /// Mutable document access; marks the document as changed.
    pub fn doc_mut(&mut self) -> &mut Document {
        self.changed = true;
        &mut self.doc
    }

    /// Increases whenever the document or its visibility changes.
    pub fn revision(&self) -> u64 {
        // A finished TeX job changes what the canvas shows.
        self.revision
            .wrapping_add(self.latex.generation().wrapping_mul(0x9E37_79B9))
    }

    /// Shows the errors of finished TeX jobs in the message panel (once each).
    pub fn poll_latex(&mut self) {
        if let Some(m) = self.latex.take_messages().into_iter().next() {
            self.set_status(m);
        }
    }

    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        // Every document change (commands, undo, open) passes here.
        self.latex.set_document_preamble(&self.doc.latex_preamble);
    }

    pub fn selection(&self) -> &[ObjectId] {
        &self.selection
    }

    /// Replace the selection (unknown ids are dropped).
    pub fn set_selection(&mut self, ids: Vec<ObjectId>) {
        let sel = {
            let present = self.id_lookup(ids.len());
            let mut seen = HashSet::new();
            ids.into_iter().filter(|id| present(id) && seen.insert(*id)).collect()
        };
        self.selection = sel;
    }

    /// Whether a top-level object has the id, for `n` ids to test: a direct
    /// search for a few (one pass each), a set for many (selecting everything
    /// stays linear; building the set costs a pass over the whole drawing).
    fn id_lookup(&self, n: usize) -> impl Fn(&ObjectId) -> bool + '_ {
        let set: Option<rustfig_model::IdHashSet> = (n > 16).then(|| self.doc.objects.iter().map(|o| o.id).collect());
        move |id| match &set {
            Some(s) => s.contains(id),
            None => self.doc.get(*id).is_some(),
        }
    }

    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The LaTeX preamble new figures start with: the user's, from the
    /// settings. Opened files keep their own (none when they have none).
    pub fn new_figure_preamble(&self) -> String {
        latex_preview::tidy_preamble(self.prefs.rustfig.latex_preamble.as_deref().unwrap_or_default())
    }

    /// Give the blank figure of a start without a file the preamble new
    /// figures start with (the settings are read after it was made).
    pub fn seed_new_figure_preamble(&mut self) {
        if self.path.is_none() && !self.modified && self.doc.objects.is_empty() && self.doc.latex_preamble.is_empty() {
            self.doc.latex_preamble = self.new_figure_preamble();
            self.bump_revision();
        }
    }

    pub fn set_path(&mut self, p: Option<String>) {
        self.path = p;
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn set_modified(&mut self, m: bool) {
        self.modified = m;
    }

    pub fn tool(&self) -> ToolKind {
        self.tool
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn set_status(&mut self, s: impl Into<String>) {
        self.status = s.into();
    }

    pub fn clipboard(&self) -> &[Object] {
        &self.clipboard
    }

    pub fn set_clipboard(&mut self, objs: Vec<Object>) {
        self.clipboard = objs;
    }

    /// Install where "Copy as picture" puts its pictures (the front end's
    /// system clipboard); without one the command reports "not available".
    pub fn set_picture_clipboard(&mut self, c: Option<Box<dyn picture::PictureClipboard>>) {
        self.picture_clipboard = c;
    }

    /// Install where Print sends its PDF (the system's print system, or a
    /// recorder in tests).
    pub fn set_spooler(&mut self, s: Box<dyn print::Spooler>) {
        self.spooler = s;
    }

    /// How many figures wait in the print batch.
    pub fn print_batch_len(&self) -> usize {
        self.print_batch.len()
    }

    /// Plain text on the system clipboard (Edit > Paste Text), if the
    /// platform clipboard is attached and holds some.
    pub fn clipboard_plain_text(&mut self) -> Option<String> {
        self.picture_clipboard.as_mut()?.get_text()
    }

    /// Requests for the UI, drained by the caller.
    pub fn take_requests(&mut self) -> Vec<UiRequest> {
        std::mem::take(&mut self.requests)
    }

    pub(crate) fn request(&mut self, r: UiRequest) {
        self.requests.push(r);
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Replace the whole document (new/open), clearing history and selection.
    pub fn replace_document(&mut self, mut doc: Document, path: Option<String>) {
        if doc.next_id == 0 {
            doc.assign_ids();
        }
        // A packed figure's fonts draw where the font is not installed (V5).
        use_packed_fonts(&doc);
        self.doc = doc;
        self.fix_all_text();
        self.selection.clear();
        self.history = History::default();
        self.path = path;
        self.modified = false;
        self.tool_state = tools::ToolState::Idle;
        self.hidden_depths.clear();
        self.generation = self.generation.wrapping_add(1);
        self.bump_revision();
    }

    /// Increases whenever the whole document is replaced (new, open,
    /// revert), not when it is edited.
    pub fn document_generation(&self) -> u64 {
        self.generation
    }

    /// Marks the document as another one (File New, which keeps undo).
    pub(crate) fn bump_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// Run a command for a remote client (MCP, control channel): like
    /// [`Engine::execute`], but refuses what would let a client run a program
    /// of its choice (see [`Engine::check_remote`]).
    pub fn execute_remote(&mut self, id: &str, params: &Value) -> Result<Value, EngineError> {
        Self::check_remote(id, params)?;
        self.execute(id, params)
    }

    /// Refuse commands that name a program to run later: a preference that
    /// holds a program or a shell command line (`image_editor`,
    /// `spellcheckcommand`, `browser`, `pdf_viewer`) and the TeX program. Only
    /// the local UI (menus, Global settings) may set those; removing the value
    /// (null, or an empty TeX program) is allowed.
    pub fn check_remote(id: &str, params: &Value) -> Result<(), EngineError> {
        let refuse = |what: &str| {
            Err(EngineError::new(
                "forbidden",
                format!(
                    "{what} names a program to run; it can only be changed in the app's own settings, not remotely"
                ),
            ))
        };
        match id {
            "prefs.set" => {
                let name = params.get("resource").and_then(Value::as_str).unwrap_or("");
                let value_set = !matches!(params.get("value"), None | Some(Value::Null));
                if value_set
                    && prefs::PROGRAM_RESOURCES
                        .iter()
                        .any(|r| r.eq_ignore_ascii_case(name.trim()))
                {
                    return refuse(&format!("preference {name:?}"));
                }
                Ok(())
            }
            "view.set_latex_program" => {
                let program = params.get("program").and_then(Value::as_str).unwrap_or("");
                if program.trim().is_empty() {
                    Ok(())
                } else {
                    refuse("the LaTeX program")
                }
            }
            _ => Ok(()),
        }
    }

    /// Run a command by id. Mutating commands are atomic and undoable; a
    /// failure leaves the document untouched.
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value, EngineError> {
        let Some(command) = cmd::find(id) else {
            return Err(EngineError::unknown_command(id));
        };
        if !(command.enabled)(self) {
            return Err(EngineError::disabled(id));
        }
        let snapshot = if command.mutates {
            Some((self.doc.clone(), self.selection.clone()))
        } else {
            None
        };
        self.changed = false;
        self.renamed = None;
        // Edit mode's bar edits an object: a change of the attributes goes
        // to it too.
        let bar_before = (id == "indicator.set" && self.bar_edit.is_some()).then(|| self.indicator.clone());
        let outer = cmd::begin_reading();
        let result = guard::catch(|| (command.run)(self, params));
        let read = cmd::end_reading(outer);
        let mut result = match result {
            Ok(r) => r,
            Err(panic_msg) => Err(EngineError::internal(panic_msg)),
        };
        // Parameters the command did not use: the result's warnings say so.
        if let Ok(Value::Object(m)) = &mut result {
            let ignored = cmd::ignored_params(command, params, &read);
            if !ignored.is_empty() {
                match m.get_mut("warnings") {
                    Some(Value::Array(w)) => w.extend(ignored.into_iter().map(Value::from)),
                    _ => {
                        m.insert("warnings".into(), Value::from(ignored));
                    }
                }
            }
        }
        match (&result, snapshot) {
            (Err(_), Some((doc, sel))) => {
                self.doc = doc;
                self.selection = sel;
                self.changed = false;
                if let Some(path) = self.renamed.take() {
                    self.path = path;
                }
            }
            (Ok(_), Some((doc, sel))) if self.changed => {
                // Links follow their objects in the same undo step.
                self.reroute_links(&doc);
                self.fix_changed_text(&doc);
                self.follow_labels(&doc);
                let renamed = self.renamed.take();
                // A new figure is unmodified (nothing to save); its undo
                // step keeps the old one, with its name.
                self.modified = renamed.is_none();
                self.history.push(doc, sel, &self.doc, renamed);
                self.bump_revision();
                self.prune_selection();
            }
            _ => {}
        }
        self.changed = false;
        self.renamed = None;
        if let (Ok(_), Some(before)) = (&result, bar_before) {
            if let Err(e) = self.apply_bar_edit(&before) {
                self.set_status(e.message);
            }
        }
        result
    }

    /// The object the bar edits (Edit mode's left button), if any.
    pub fn bar_edit_target(&self) -> Option<ObjectId> {
        self.bar_edit
            .as_ref()
            .map(|(id, _)| *id)
            .filter(|id| self.doc.get(*id).is_some())
    }

    /// The bar edits `id` live: its attributes become the bar's values
    /// until the editing ends.
    pub(crate) fn begin_bar_edit(&mut self, id: ObjectId) {
        self.end_bar_edit();
        let Some(o) = self.doc.get(id).cloned() else { return };
        let saved = Box::new(self.indicator.clone());
        self.indicator.take_from(&o);
        self.bar_edit = Some((id, saved));
    }

    /// Ends the bar's editing: the bar shows the new objects' attributes
    /// again. Whether it was editing.
    pub fn end_bar_edit(&mut self) -> bool {
        match self.bar_edit.take() {
            Some((_, saved)) => {
                self.indicator = *saved;
                true
            }
            None => false,
        }
    }

    /// The attributes changed from `before` go to the object the bar edits,
    /// one undo step; the others stay as the object has them.
    fn apply_bar_edit(&mut self, before: &Indicator) -> Result<(), EngineError> {
        let Some((id, _)) = &self.bar_edit else { return Ok(()) };
        let id = *id;
        let Some(o) = self.doc.get(id).cloned() else {
            self.end_bar_edit();
            return Ok(());
        };
        let only = |ind: &Indicator, f: UpdateFlag| {
            let mut i = ind.clone();
            i.update_off = UpdateFlag::ALL.into_iter().filter(|g| *g != f).collect();
            let mut x = o.clone();
            i.update_object(&mut x);
            x
        };
        let changed: Vec<UpdateFlag> = UpdateFlag::ALL
            .into_iter()
            .filter(|f| only(before, *f) != only(&self.indicator, *f))
            .collect();
        if changed.is_empty() {
            return Ok(());
        }
        let off = std::mem::replace(
            &mut self.indicator.update_off,
            UpdateFlag::ALL.into_iter().filter(|f| !changed.contains(f)).collect(),
        );
        let r = self.execute("object.update", &serde_json::json!({ "ids": [id.0] }));
        self.indicator.update_off = off;
        r.map(|_| ())
    }

    /// Undo the last change.
    pub fn undo(&mut self) -> bool {
        if !self.history.can_undo() {
            return false;
        }
        // Moved into the history, not cloned (P6): O(change), not O(drawing).
        let cur = (std::mem::take(&mut self.doc), std::mem::take(&mut self.selection));
        match self.history.undo(cur, &mut self.path) {
            Some(((doc, sel), renamed)) => {
                if renamed {
                    // Another figure (File New undone or redone).
                    self.bump_generation();
                }
                self.doc = doc;
                self.selection = sel;
                self.modified = true;
                self.tool_state = tools::ToolState::Idle;
                self.bump_revision();
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        if !self.history.can_redo() {
            return false;
        }
        // Moved into the history, not cloned (P6): O(change), not O(drawing).
        let cur = (std::mem::take(&mut self.doc), std::mem::take(&mut self.selection));
        match self.history.redo(cur, &mut self.path) {
            Some(((doc, sel), renamed)) => {
                if renamed {
                    // Another figure (File New undone or redone).
                    self.bump_generation();
                }
                self.doc = doc;
                self.selection = sel;
                self.modified = true;
                self.tool_state = tools::ToolState::Idle;
                self.bump_revision();
                true
            }
            None => false,
        }
    }

    fn prune_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let mut sel = std::mem::take(&mut self.selection);
        {
            let present = self.id_lookup(sel.len());
            sel.retain(|id| present(id));
        }
        self.selection = sel;
    }

    /// [`Engine::target_ids`] as a set, for membership tests in a pass
    /// over the document.
    pub fn target_set(&self, params: &Value) -> Result<rustfig_model::IdHashSet, EngineError> {
        Ok(self.target_ids(params)?.into_iter().collect())
    }

    /// Ids from `"ids"` and `"names"` (the union, in order, without
    /// duplicates), or the selection when neither is given. A name selects
    /// every top-level object carrying it ([`object_name`]).
    pub fn target_ids(&self, params: &Value) -> Result<Vec<ObjectId>, EngineError> {
        let ids = cmd::param(params, "ids");
        let names = cmd::param(params, "names");
        let no_ids = matches!(ids, None | Some(Value::Null));
        let no_names = matches!(names, None | Some(Value::Null));
        if no_ids && no_names {
            return Ok(self.selection.clone());
        }
        let mut out: Vec<ObjectId> = Vec::new();
        match ids {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) => {
                let present = self.id_lookup(a.len());
                for v in a {
                    let id = v
                        .as_u64()
                        .ok_or_else(|| EngineError::bad_params("ids must be an array of object ids"))?;
                    let id = ObjectId(id);
                    if !present(&id) {
                        return Err(EngineError::bad_params(format!("no top-level object with id {}", id.0)));
                    }
                    out.push(id);
                }
            }
            Some(_) => return Err(EngineError::bad_params("ids must be an array of object ids")),
        }
        match names {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) => {
                // One pass over the objects, whatever the number of names.
                let mut by_name: std::collections::HashMap<&str, Vec<ObjectId>> = std::collections::HashMap::new();
                if !a.is_empty() {
                    for o in &self.doc.objects {
                        if let Some(n) = object_name(o) {
                            by_name.entry(n).or_default().push(o.id);
                        }
                    }
                }
                for v in a {
                    let name = v
                        .as_str()
                        .ok_or_else(|| EngineError::bad_params("names must be an array of strings"))?
                        .trim();
                    let Some(found) = by_name.get(name) else {
                        return Err(EngineError::bad_params(format!("no top-level object named {name:?}")));
                    };
                    out.extend(found);
                }
            }
            Some(_) => return Err(EngineError::bad_params("names must be an array of strings")),
        }
        let mut seen = HashSet::new();
        out.retain(|id| seen.insert(*id));
        Ok(out)
    }

    /// Add an object at the top level, assigning a fresh id. Returns the id.
    pub fn add_object(&mut self, mut obj: Object) -> ObjectId {
        if let ObjectKind::Text(t) = &mut obj.kind {
            fix_text_metrics(t);
        }
        self.doc_mut().reassign_ids(&mut obj);
        let id = obj.id;
        self.doc_mut().objects.push(Arc::new(obj));
        id
    }

    /// Recompute the text metrics of the top-level objects that differ from
    /// `before` (the document before a command); the rest are unchanged.
    fn fix_changed_text(&mut self, before: &Document) {
        let (a, b) = (&mut self.doc.objects, &before.objects);
        let positional = a.len() == b.len();
        let others: std::collections::HashSet<*const Object> = if positional {
            Default::default()
        } else {
            b.iter().map(Arc::as_ptr).collect()
        };
        for (i, o) in a.iter_mut().enumerate() {
            let unchanged = if positional {
                b.get(i).is_some_and(|x| Arc::ptr_eq(x, o))
            } else {
                others.contains(&Arc::as_ptr(o))
            };
            if !unchanged && text_stale(o) {
                fix_texts(Arc::make_mut(o));
            }
        }
    }

    /// Recompute text heights/lengths from font metrics. Only objects
    /// whose texts change are copied, so the rest stay shared with the undo
    /// history.
    pub fn fix_all_text(&mut self) {
        for o in &mut self.doc.objects {
            if text_stale(o) {
                fix_texts(Arc::make_mut(o));
            }
        }
    }

    /// Bounding boxes of the top-level objects, recomputed only for objects
    /// that changed since the last call.
    fn object_bboxes(&self) -> std::cell::Ref<'_, Vec<BoxEntry>> {
        let objs = &self.doc.objects;
        let fresh = {
            let c = self.bbox_cache.borrow();
            c.len() == objs.len() && c.iter().zip(objs).all(|((a, ..), b)| Arc::ptr_eq(a, b))
        };
        if !fresh {
            let mut c = self.bbox_cache.borrow_mut();
            let old = std::mem::take(&mut *c);
            // Unchanged runs at the start and the end keep their boxes.
            let prefix = old
                .iter()
                .zip(objs)
                .take_while(|((a, ..), b)| Arc::ptr_eq(a, b))
                .count();
            let suffix = old
                .iter()
                .rev()
                .zip(objs.iter().rev())
                .take(old.len().min(objs.len()) - prefix)
                .take_while(|((a, ..), b)| Arc::ptr_eq(a, b))
                .count();
            let old_tail = old.len() - suffix;
            let mut fresh = Vec::with_capacity(objs.len());
            fresh.extend(old.iter().take(prefix).cloned());
            fresh.extend(
                objs.iter()
                    .take(objs.len() - suffix)
                    .skip(prefix)
                    .map(|o| (Arc::clone(o), o.approx_bbox(), std::cell::Cell::new(None))),
            );
            fresh.extend(old.into_iter().skip(old_tail));
            *c = fresh;
        }
        self.bbox_cache.borrow()
    }

    /// The boxes of the top-level objects with fig2dev's bounds filled in
    /// (`rustfig_export::bound` through the bridge), each computed once per
    /// changed object.
    fn fig_bounds(&self) -> std::cell::Ref<'_, Vec<BoxEntry>> {
        let boxes = self.object_bboxes();
        if boxes.iter().any(|(_, _, b)| b.get().is_none()) {
            let mut ctx = rustfig_format::bridge::from_model::context(&self.doc);
            for (o, _, b) in boxes.iter() {
                if b.get().is_none() {
                    b.set(Some(rustfig_format::bridge::object_bounds(o, &mut ctx)));
                }
            }
        }
        boxes
    }

    /// The bounds of the whole drawing as fig2dev computes them (what its
    /// drivers frame): used to fit the window and to report the size.
    pub fn doc_bounds(&self) -> Rect {
        self.fig_bounds()
            .iter()
            .fold(Rect::EMPTY, |r, (_, _, b)| r.union(&b.get().unwrap_or(Rect::EMPTY)))
    }

    /// The bounds the canvas shows: fig2dev's, except a special text with a
    /// typeset picture counts as the picture's box (zoom to fit, F8).
    pub fn fit_bounds(&self) -> Rect {
        self.fig_bounds()
            .iter()
            .fold(Rect::EMPTY, |r, (o, _, b)| r.union(&self.shown_bounds(o, b.get())))
    }

    /// The drawing's bounds for a box fitted to it (View > Bounding box >
    /// Fit to drawing, `crop`): [`Self::fit_bounds`], except that where TeX
    /// is installed, LaTeX texts count at their typeset size, inside
    /// compounds too (a plot's numbers and labels), as exports with
    /// `typeset_latex` draw them; their source text is wider.
    pub fn content_bounds(&self) -> Rect {
        fn specials<'a>(o: &'a Object, out: &mut Vec<&'a Text>) {
            match &o.kind {
                ObjectKind::Text(t) if t.is_special() && !t.is_hidden() => out.push(t),
                ObjectKind::Compound(c) => c.objects.iter().for_each(|m| specials(m, out)),
                _ => {}
            }
        }
        let boxes = self.fig_bounds();
        let mut texts = Vec::new();
        boxes.iter().for_each(|(o, _, _)| specials(o, &mut texts));
        let ts = match self.latex.export_typesetter() {
            Some(ts) if !texts.is_empty() => ts,
            _ => {
                drop(boxes);
                return self.fit_bounds();
            }
        };
        fn request<'a>(doc: &Document, t: &'a Text) -> render::TypesetRequest<'a> {
            render::TypesetRequest {
                text: &t.text,
                font: t.font,
                postscript: t.is_postscript(),
                size: t.size,
                color: render::Rgba::opaque(doc.rgb(t.color)),
            }
        }
        let requests: Vec<_> = texts.iter().map(|t| request(&self.doc, t)).collect();
        render::Typesetter::prepare(&*ts, &requests);
        let mut ctx = rustfig_format::bridge::from_model::context(&self.doc);
        // One object's bounds with its LaTeX texts typeset (fig2dev's for
        // a text TeX cannot typeset).
        fn walk(
            o: &Object,
            ctx: &mut ::rustfig_export::Ctx,
            typeset: &dyn Fn(&Text) -> Option<Rect>,
            depth: usize,
        ) -> Rect {
            match &o.kind {
                ObjectKind::Text(t) if t.is_special() && !t.is_hidden() => {
                    typeset(t).unwrap_or_else(|| rustfig_format::bridge::object_bounds(o, ctx))
                }
                ObjectKind::Compound(c) if depth < 64 => c
                    .objects
                    .iter()
                    .fold(Rect::EMPTY, |r, m| r.union(&walk(m, ctx, typeset, depth + 1))),
                _ => rustfig_format::bridge::object_bounds(o, ctx),
            }
        }
        let typeset = |t: &Text| -> Option<Rect> {
            let set = render::Typesetter::typeset(&*ts, &request(&self.doc, t))?;
            Some(Rect::from_points(render::typeset_corners(
                t.origin, t.angle, t.justify, &set, 0.0,
            )))
        };
        boxes.iter().fold(Rect::EMPTY, |r, (o, _, b)| {
            let mut inner = Vec::new();
            specials(o, &mut inner);
            let ob = if inner.is_empty() {
                b.get().unwrap_or(Rect::EMPTY)
            } else {
                walk(o, &mut ctx, &typeset, 0)
            };
            r.union(&ob)
        })
    }

    fn shown_bounds(&self, o: &Object, fig: Option<Rect>) -> Rect {
        match self.typeset_box(o) {
            Some((c, _)) => Rect::from_points(c),
            None => fig.unwrap_or(Rect::EMPTY),
        }
    }

    /// The fig2dev bounds of one top-level object (a compound's corners in
    /// xfig's edit panel).
    pub fn object_fig_bounds(&self, id: ObjectId) -> Option<Rect> {
        self.fig_bounds()
            .iter()
            .find(|(o, _, _)| o.id == id)
            .and_then(|(_, _, b)| b.get())
    }

    /// Top-level objects (visible ones) whose fig2dev bounds lie inside `r`.
    pub fn objects_within(&self, r: &Rect) -> Vec<ObjectId> {
        self.objects_within_region(&Region::Rect(*r))
    }

    /// Top-level objects on active depths (a compound counts when any
    /// member is active, xfig's `active_layer`) whose fig2dev bounds lie
    /// completely inside the region.
    pub fn objects_within_region(&self, region: &Region) -> Vec<ObjectId> {
        self.fig_bounds()
            .iter()
            .filter(|(o, _, b)| self.is_visible(o) && region.contains_rect(&self.shown_bounds(o, b.get())))
            .map(|(o, ..)| o.id)
            .collect()
    }

    /// Visible top-level objects completely inside the region that `mask`
    /// lets through (the region of the functions on xfig's free buttons).
    pub fn objects_in_region(&self, region: &Region, mask: tools::ObjMask) -> Vec<ObjectId> {
        self.objects_within_region(region)
            .into_iter()
            .filter(|id| self.doc.get(*id).is_some_and(|o| mask.admits(o)))
            .collect()
    }

    /// The lines of text in the clipboard's text objects, if it holds any.
    pub fn clipboard_text(&self) -> Option<Vec<String>> {
        let lines: Vec<String> = self
            .clipboard
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect();
        (!lines.is_empty()).then_some(lines)
    }

    /// The box a special text has on the canvas while TeX's picture of it is
    /// shown (F8): its four corners (see `render::typeset_corners`) and its
    /// height above the baseline. Only the canvas, picking and markers use it;
    /// the file, the exports and fig2dev's bounds keep the stored size.
    pub fn typeset_box(&self, o: &Object) -> Option<([Point; 4], f64)> {
        self.typeset_box_with(o, false)
    }

    /// [`Engine::typeset_box`], running TeX now when the text is not
    /// typeset yet.
    pub(crate) fn typeset_box_now(&self, o: &Object) -> Option<([Point; 4], f64)> {
        self.typeset_box_with(o, true)
    }

    fn typeset_box_with(&self, o: &Object, wait: bool) -> Option<([Point; 4], f64)> {
        let ObjectKind::Text(t) = &o.kind else { return None };
        if !t.is_special() || t.is_hidden() || !self.latex.active() {
            return None;
        }
        let req = render::TypesetRequest {
            text: &t.text,
            font: t.font,
            postscript: t.is_postscript(),
            size: t.size,
            color: render::Rgba::opaque(self.doc.rgb(t.color)),
        };
        let ts = if wait {
            self.latex.typeset_wait(&req)
        } else {
            self.latex.peek(&req)
        }?;
        let corners = render::typeset_corners(t.origin, t.angle, t.justify, &ts, 0.0);
        Some((corners, (ts.height_pt - ts.depth_pt) * rustfig_geom::FIG_PER_POINT))
    }

    /// Distance used for picking: a text with a typeset picture counts as its
    /// picture's box.
    fn pick_distance(&self, o: &Object, p: Point) -> f64 {
        match self.typeset_box(o) {
            Some((c, _)) => {
                if rustfig_geom::point_in_polygon(p, &c) {
                    0.0
                } else {
                    rustfig_geom::dist_to_polyline(p, &c, true)
                }
            }
            None => o.distance(p),
        }
    }

    /// The prefilter box of an object for picking.
    fn pick_bbox(&self, o: &Object, bb: &Rect) -> Rect {
        match self.typeset_box(o) {
            Some((c, _)) => Rect::from_points(c),
            None => *bb,
        }
    }

    /// Topmost top-level object within `tol` Fig units of `p`.
    pub fn hit_test(&self, p: Point, tol: f64) -> Option<ObjectId> {
        self.hit_test_where(p, tol, &|_| true)
    }

    /// Topmost top-level object within `tol` of `p` that `accept` lets
    /// through (xfig's searches skip what the mode's mask excludes).
    pub fn hit_test_where(&self, p: Point, tol: f64, accept: &dyn Fn(&Object) -> bool) -> Option<ObjectId> {
        // A plain click on a located object (Shift+click) acts on it.
        if let Some(o) = self
            .locate_pick
            .and_then(|id| self.doc.get(id))
            .filter(|o| self.is_visible(o) && accept(o) && self.pick_distance(o, p) <= tol)
        {
            return Some(o.id);
        }
        let boxes = self.object_bboxes();
        // (depth, xfig type rank, index): at equal depth xfig takes the first
        // match (type order, then file order), with Shift the last.
        let mut best: Option<(i32, u8, usize)> = None;
        for (i, o) in self.doc.objects.iter().enumerate() {
            let Some((_, bb, _)) = boxes.get(i) else { break };
            if !self.is_visible(o) || !accept(o) {
                continue;
            }
            let in_box = self.pick_bbox(o, bb).expand(tol).contains(p);
            // Only splines (control points) and arcs (center) have markers
            // outside their box: skip the rest early (big drawings).
            if !in_box && !matches!(o.kind, ObjectKind::Spline(_) | ObjectKind::Arc(_)) {
                continue;
            }
            let mut d = if in_box {
                self.pick_distance(o, p)
            } else {
                f64::INFINITY
            };
            // xfig (`next_compound_found`): a compound is also hit on the
            // outline of its box, where its corner markers sit.
            if matches!(o.kind, ObjectKind::Compound(_)) && !bb.is_empty() {
                let (a, b) = (bb.min, bb.max);
                let outline = [a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)];
                d = d.min(rustfig_geom::dist_to_polyline(p, &outline, true));
            }
            // Every object is also hit on its markers (spline control points
            // off the curve, an ellipse's or arc's markers, text corners).
            if d > tol {
                let mut marks = Vec::new();
                tools::markers::object_markers(o, bb, &mut marks);
                if let Some(m) = marks.iter().map(|m| m.dist(p)).reduce(f64::min) {
                    d = d.min(m);
                }
            }
            if d > tol {
                continue;
            }
            let key = (o.depth(), o.xfig_type_rank(), i);
            let better = match best {
                None => true,
                Some((bd, br, bi)) => {
                    key.0 < bd
                        || (key.0 == bd
                            && if self.pick_last {
                                (key.1, key.2) > (br, bi)
                            } else {
                                (key.1, key.2) < (br, bi)
                            })
                }
            };
            if better {
                best = Some(key);
            }
        }
        best.and_then(|(_, _, i)| self.doc.objects.get(i)).map(|o| o.id)
    }

    /// Every top-level object within `tol` of `p` that `accept` lets
    /// through, front-most first (xfig's `do_object_search` walks them).
    pub fn hits_where(&self, p: Point, tol: f64, accept: &dyn Fn(&Object) -> bool) -> Vec<ObjectId> {
        let boxes = self.object_bboxes();
        let mut found: Vec<(i32, u8, usize, ObjectId)> = Vec::new();
        for (i, o) in self.doc.objects.iter().enumerate() {
            let Some((_, bb, _)) = boxes.get(i) else { break };
            if !self.pick_bbox(o, bb).expand(tol).contains(p)
                || !self.is_visible(o)
                || !accept(o)
                || self.pick_distance(o, p) > tol
            {
                continue;
            }
            found.push((o.depth(), o.xfig_type_rank(), i, o.id));
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then((b.1, b.2).cmp(&(a.1, a.2))));
        found.into_iter().map(|f| f.3).collect()
    }

    /// After depths were switched on or off: objects that became hidden
    /// leave the selection, and work in progress is dropped (it may be on
    /// one of them).
    pub fn depths_changed(&mut self) {
        let sel: Vec<ObjectId> = self
            .selection
            .iter()
            .copied()
            .filter(|id| self.doc.get(*id).is_some_and(|o| self.is_visible(o)))
            .collect();
        self.selection = sel;
        if !self.is_typing() {
            self.tool_state = tools::ToolState::Idle;
        }
        self.bump_revision();
    }

    /// The units box text, as xfig's: "1cm = 1.00cm", or with a figure unit
    /// and scale "1cm = 2.00m".
    pub fn unit_label(&self) -> String {
        let ruler = self.doc().unit_name();
        let fig = if self.unit_scale.unit.is_empty() {
            ruler
        } else {
            self.unit_scale.unit.as_str()
        };
        format!("1{ruler} = {:.2}{fig}", self.unit_scale.factor)
    }

    /// Number of objects (leaves) at each depth in use, front to back.
    pub fn depth_counts(&self) -> Vec<(i32, usize)> {
        // The depth panel asks every frame: count once per revision.
        let rev = self.revision();
        if let Some((r, c)) = &*self.depth_cache.borrow() {
            if *r == rev {
                return c.clone();
            }
        }
        let mut m = std::collections::BTreeMap::new();
        self.doc
            .for_each_leaf(&mut |o| *m.entry(o.depth()).or_insert(0usize) += 1);
        let c: Vec<(i32, usize)> = m.into_iter().collect();
        *self.depth_cache.borrow_mut() = Some((rev, c.clone()));
        c
    }

    /// Whether any leaf of the object is on a visible depth.
    pub fn is_visible(&self, o: &Object) -> bool {
        if self.hidden_depths.is_empty() {
            return true;
        }
        match &o.kind {
            ObjectKind::Compound(c) => c.objects.iter().any(|x| self.is_visible(x)),
            _ => !self.hidden_depths.contains(&o.depth()),
        }
    }

    /// Bounding box of the selection.
    pub fn selection_bbox(&self) -> Rect {
        let sel: rustfig_model::IdHashSet = self.selection.iter().copied().collect();
        self.fig_bounds()
            .iter()
            .filter(|(o, ..)| sel.contains(&o.id))
            .fold(Rect::EMPTY, |r, (_, _, b)| r.union(&b.get().unwrap_or(Rect::EMPTY)))
    }

    /// A point typed exactly (`tool.point`): the next press there is not
    /// snapped or constrained.
    pub(crate) fn add_exact_point(&mut self, p: Point) {
        if self.exact_points.len() < 256 {
            self.exact_points.push(p);
        }
    }

    /// Snap a point according to the positioning mode.
    pub fn snap(&self, p: Point) -> Point {
        if self.exact_points.contains(&p) {
            return p;
        }
        self.limit_point(self.indicator.snap_point(p, self.doc.settings.units, &self.unit_scale))
    }

    /// The Snap menu's mode, if one is armed.
    pub fn object_snap(&self) -> Option<ObjectSnap> {
        self.object_snap
    }

    /// Whether Snap › Hold keeps the mode after use.
    pub fn snap_held(&self) -> bool {
        self.snap_held
    }

    /// Arm a snap mode for the next point (or disarm with `None`).
    pub fn set_object_snap(&mut self, mode: Option<ObjectSnap>) {
        self.object_snap = mode;
        self.intersect_first = None;
    }

    /// Snap › Hold (keep the mode) or Snap › Release (`false`: also disarm).
    pub fn set_snap_held(&mut self, held: bool) {
        self.snap_held = held;
        if !held {
            self.set_object_snap(None);
        }
    }

    /// The Snap Mode indicator's text (xfig's labels).
    pub fn snap_indicator(&self) -> &'static str {
        match self.object_snap {
            None => "None",
            Some(ObjectSnap::Intersect) if self.intersect_first.is_some() => "I'sect 2",
            Some(m) => m.label(),
        }
    }

    /// The leaf object nearest `p` within `tol` on a visible depth.
    fn snap_target(&self, p: Point, tol: f64) -> Option<Object> {
        fn walk<'a, O: AsRef<Object>>(objs: &'a [O], e: &Engine, p: Point, best: &mut Option<(f64, &'a Object)>) {
            for o in objs {
                let o = o.as_ref();
                match &o.kind {
                    ObjectKind::Compound(c) => walk(&c.objects, e, p, best),
                    _ if !e.is_visible(o) => {}
                    _ => {
                        let d = o.distance(p);
                        if d.is_finite() && best.is_none_or(|(bd, _)| d < bd) {
                            *best = Some((d, o));
                        }
                    }
                }
            }
        }
        let mut best = None;
        walk(&self.doc.objects, self, p, &mut best);
        best.filter(|(d, _)| *d <= tol).map(|(_, o)| o.clone())
    }

    /// Apply the armed object snap to a press at `click`: the snapped
    /// point, or `None` when nothing was found (the press is then ignored,
    /// as in xfig, and the message says why).
    pub(crate) fn apply_object_snap(&mut self, click: Point, tol: f64, current: Option<Point>) -> Option<Point> {
        let mode = self.object_snap?;
        let Some(target) = self.snap_target(click, tol) else {
            self.set_status("No point found.");
            return None;
        };
        let result = if mode == ObjectSnap::Intersect {
            match self.intersect_first.take() {
                None => {
                    self.intersect_first = Some(target);
                    self.set_status("Select second object.");
                    return None;
                }
                Some(first) => snap::intersect(&first, &target, click),
            }
        } else {
            snap::snap(mode, &target, click, current)
        };
        match result {
            Ok(p) if p.is_finite() => {
                if !self.snap_held {
                    self.object_snap = None;
                }
                if self.exact_points.len() < 256 {
                    self.exact_points.push(p);
                }
                self.release_at = Some(p);
                Some(p)
            }
            Ok(_) => {
                self.set_status("No point found.");
                None
            }
            Err(msg) => {
                self.set_status(msg);
                None
            }
        }
    }
}

/// Recompute a text's stored height and length from font metrics.
/// Whether a text in `o` has metrics other than its font gives.
fn text_stale(o: &Object) -> bool {
    match &o.kind {
        ObjectKind::Text(t) => {
            let mut fixed = t.clone();
            fix_text_metrics(&mut fixed);
            fixed.length != t.length || fixed.height != t.height
        }
        ObjectKind::Compound(c) => c.objects.iter().any(text_stale),
        _ => false,
    }
}

/// Recompute the metrics of every text in `o`.
fn fix_texts(o: &mut Object) {
    match &mut o.kind {
        ObjectKind::Text(t) => fix_text_metrics(t),
        ObjectKind::Compound(c) => c.objects.iter_mut().for_each(fix_texts),
        _ => {}
    }
}

/// Which system fonts the font chooser offers (the setting
/// `system_fonts`): 0 those that may be embedded in part (default), 1 also
/// those that may only be embedded whole, 2 every font (fonts that forbid
/// embedding are drawn as outlines in PDF).
pub fn system_fonts_level(e: &Engine) -> i64 {
    e.prefs.int("system_fonts").unwrap_or(0).clamp(0, 2)
}

/// Whether the chooser offers a font that allows `embedding` at `level`;
/// `Err` with the reason it is grayed out.
pub fn system_font_offered(level: i64, embedding: rustfig_base::text::Embedding) -> Result<(), &'static str> {
    use rustfig_base::text::Embedding;
    match embedding {
        Embedding::Subset => Ok(()),
        Embedding::Whole if level >= 1 => Ok(()),
        Embedding::Whole => {
            Err("This font may only be embedded whole (bigger PDFs); Global settings > Drawing > System fonts offered")
        }
        Embedding::Never if level >= 2 => Ok(()),
        Embedding::Never => Err(
            "This font does not allow embedding (PDF would draw its text as outlines); Global settings > Drawing > System fonts offered",
        ),
    }
}

/// [`system_font_offered`] for the installed font `name` (a font that
/// can't be loaded is offered: it is drawn as its Fig font).
pub fn system_font_status(level: i64, name: &str) -> Result<(), &'static str> {
    match rustfig_base::text::find_local_font(name) {
        Some(f) => system_font_offered(level, f.embedding),
        None => Ok(()),
    }
}

/// What choosing the installed font `name` means (F7): its canonical name
/// from the font list and the nearest Fig font number (a PostScript font).
pub fn local_font_choice(name: &str) -> Result<(String, i32), EngineError> {
    use rustfig_model::FontKind;
    let face = rustfig_text::find_local_face(name)
        .ok_or_else(|| EngineError::bad_params(format!("the font {:?} is not installed", name.trim())))?;
    let kind = match face.generic {
        rustfig_text::Generic::Serif => FontKind::Serif,
        rustfig_text::Generic::Sans => FontKind::Sans,
        rustfig_text::Generic::Mono => FontKind::Mono,
    };
    Ok((face.name, rustfig_model::nearest_ps_font(kind, face.bold, face.italic)))
}

/// The installed fonts that texts of `doc` use and that are missing on this
/// machine, sorted, without repeats (the message on opening a file).
pub fn missing_local_fonts(doc: &Document) -> Vec<String> {
    fn walk(o: &Object, out: &mut std::collections::BTreeSet<String>) {
        match &o.kind {
            ObjectKind::Text(Text {
                local_font: Some(n), ..
            }) if !rustfig_text::local_font_available(n) => {
                out.insert(n.clone());
            }
            ObjectKind::Compound(c) => c.objects.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut set = std::collections::BTreeSet::new();
    doc.objects.iter().for_each(|o| walk(o, &mut set));
    set.into_iter().collect()
}

/// The extent of `s` set as text `t` is: in its installed font (F7) when it
/// has one that is present, else in its Fig font.
pub fn measure_in_font(t: &Text, s: &str) -> rustfig_text::Metrics {
    if let Some(m) = t
        .local_font
        .as_deref()
        .and_then(|n| rustfig_text::measure_local(n, t.size, s))
    {
        return m;
    }
    let req = rustfig_text::FontRequest::for_fig(t.font, t.is_postscript());
    rustfig_text::measure(&req, t.size, s)
}

pub fn fix_text_metrics(t: &mut Text) {
    let m = measure_in_font(t, &t.text);
    t.length = m.width;
    t.height = m.ascent;
}

/// The comment line that keeps a name in Fig 3.2: `rustfig-name: NAME`
/// (xfig and fig2dev ignore it; the reader moves it into the name).
pub use rustfig_model::NAME_COMMENT;

/// The name of `o`, if it has one.
pub fn object_name(o: &Object) -> Option<&str> {
    o.name()
}

/// Lets the program draw the fonts `doc` packs, where they are not
/// installed (they are never installed on the system).
pub fn use_packed_fonts(doc: &Document) {
    if !doc.packed_fonts.is_empty() {
        let fonts: Vec<(String, std::sync::Arc<Vec<u8>>)> = doc
            .packed_fonts
            .iter()
            .map(|f| (f.name.clone(), f.bytes.clone()))
            .collect();
        rustfig_base::text::use_packed_fonts(&fonts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn execute_and_undo() {
        let mut e = Engine::new();
        let r = e
            .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 100, "height": 50}))
            .unwrap();
        assert!(r.get("id").is_some());
        assert_eq!(e.doc().objects.len(), 1);
        assert!(e.can_undo());
        assert!(e.undo());
        assert_eq!(e.doc().objects.len(), 0);
        assert!(e.redo());
        assert_eq!(e.doc().objects.len(), 1);
    }

    #[test]
    fn failed_command_is_atomic() {
        let mut e = Engine::new();
        let before = e.doc().clone();
        assert!(e.execute("shape.rectangle", &json!({"x": "a"})).is_err());
        assert_eq!(e.doc(), &before);
        assert!(!e.can_undo());
        assert!(e.execute("no.such.command", &json!({})).is_err());
    }

    #[test]
    fn hit_test_prefers_front() {
        let mut e = Engine::new();
        e.execute(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 100, "height": 100, "depth": 60}),
        )
        .unwrap();
        let r = e
            .execute(
                "shape.rectangle",
                &json!({"x": 0, "y": 0, "width": 100, "height": 100, "depth": 10}),
            )
            .unwrap();
        let front = ObjectId(r["id"].as_u64().unwrap());
        assert_eq!(e.hit_test(Point::new(0.0, 50.0), 5.0), Some(front));
        assert_eq!(e.hit_test(Point::new(500.0, 500.0), 5.0), None);
    }

    /// xfig picks a compound on the outline of its box (its corner
    /// markers), also where no member lies.
    #[test]
    fn a_compound_is_hit_on_its_box_outline() {
        let mut e = Engine::new();
        let a = e
            .execute("shape.polyline", &json!({"points": [[0, 0], [1000, 0]]}))
            .unwrap();
        let b = e
            .execute("shape.polyline", &json!({"points": [[0, 2000], [1000, 2000]]}))
            .unwrap();
        let g = e.execute("object.group", &json!({"ids": [a["id"], b["id"]]})).unwrap();
        let id = ObjectId(g["id"].as_u64().unwrap());
        // The middle of the box's left and right sides: no member is there.
        assert_eq!(e.hit_test(Point::new(0.0, 1000.0), 20.0), Some(id));
        assert_eq!(e.hit_test(Point::new(1000.0, 1000.0), 20.0), Some(id));
        // Inside the box, away from members and outline: nothing.
        assert_eq!(e.hit_test(Point::new(500.0, 1000.0), 20.0), None);
    }

    /// Every object is hit on its markers: an approximated spline's control
    /// points lie off the curve.
    #[test]
    fn an_object_is_hit_on_its_markers() {
        let mut e = Engine::new();
        let r = e
            .execute(
                "shape.spline",
                &json!({"points": [[0, 0], [1000, 2000], [2000, 0]], "kind": "approximated"}),
            )
            .unwrap();
        let id = ObjectId(r["id"].as_u64().unwrap());
        let o = e.doc().get(id).unwrap().clone();
        assert!(
            o.distance(Point::new(1000.0, 2000.0)) > 5.0,
            "the control point is off the curve"
        );
        assert_eq!(e.hit_test(Point::new(1000.0, 2000.0), 5.0), Some(id));
    }
}
