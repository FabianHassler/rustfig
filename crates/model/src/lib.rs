//! RustFig document model (layer L1).
//!
//! The model mirrors the concepts of the Fig 3.2 format (ellipses,
//! polylines, splines, text, arcs, compounds, user colors) with typed
//! fields, stable object ids and geometry helpers. It knows nothing about
//! files, rendering or the UI.

pub mod annotation;
mod color;
mod extras;
mod font;
mod geometry;
mod object;
pub mod ticks;

pub use color::*;
pub use extras::*;
pub use font::*;
pub use geometry::{arc_geom, flatten_object, FlatPath};
pub use object::*;
pub use rustfig_base::color::{area_fill_color, x_color, x_color_names, Rgb, STANDARD_COLORS, STANDARD_COLOR_NAMES};

use rustfig_geom::Point;
use serde::{Deserialize, Serialize};
use std::sync::Arc as Shared;

/// Page orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

/// Measurement units of the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Units {
    #[default]
    Inches,
    Metric,
}

/// A paper size of the Fig format: one of xfig's 29, from figbase's table (`PAPERDEF`, the one
/// fig2dev uses; xfig offers the same sizes, B10 last). Saved by name; a name not in the table
/// reads as Letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaperSize(u8);

impl Default for PaperSize {
    fn default() -> Self {
        PaperSize::LETTER
    }
}

/// Listed last, as xfig's paper menu has it (`resources.c`); fig2dev's table has it before B9.
const LAST: &str = "B10";

impl PaperSize {
    pub const LETTER: PaperSize = PaperSize(0);
    /// ISO A4, the table's 14th size.
    pub const A4: PaperSize = PaperSize(13);

    /// xfig's sizes, in its order.
    pub fn all() -> Vec<PaperSize> {
        let index = |keep: &dyn Fn(&str) -> bool| -> Vec<PaperSize> {
            rustfig_base::paper::PAPERDEF
                .iter()
                .enumerate()
                .filter(|(_, p)| keep(p.0))
                .filter_map(|(i, _)| u8::try_from(i).ok().map(PaperSize))
                .collect()
        };
        let mut v = index(&|n| n != LAST);
        v.extend(index(&|n| n == LAST));
        v
    }

    fn entry(self) -> (&'static str, i32, i32) {
        rustfig_base::paper::PAPERDEF
            .get(usize::from(self.0))
            .copied()
            .unwrap_or(("Letter", 612, 792))
    }

    pub fn name(self) -> &'static str {
        self.entry().0
    }

    pub fn from_name(s: &str) -> Option<PaperSize> {
        PaperSize::all().into_iter().find(|p| p.name().eq_ignore_ascii_case(s))
    }

    /// Portrait size in inches (width, height).
    pub fn inches(self) -> (f64, f64) {
        let (_, w, h) = self.entry();
        (f64::from(w) / 72.0, f64::from(h) / 72.0)
    }
}

impl Serialize for PaperSize {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for PaperSize {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(PaperSize::from_name(&name).unwrap_or_default())
    }
}

/// Figure-wide settings stored in the file header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocSettings {
    pub orientation: Orientation,
    /// "Center" (true) or "Flush Left" (false).
    pub center: bool,
    pub units: Units,
    pub paper: PaperSize,
    /// Export and print magnification in percent.
    pub magnification: f64,
    pub multiple_pages: bool,
    /// The color GIF export makes transparent.
    pub transparent_color: Transparent,
}

impl Default for DocSettings {
    fn default() -> Self {
        DocSettings {
            orientation: Orientation::Landscape,
            center: true,
            units: Units::Inches,
            paper: PaperSize::LETTER,
            magnification: 100.0,
            multiple_pages: false,
            transparent_color: Transparent::None,
        }
    }
}

/// An export that follows every save (plan E15): the file to write and the
/// export parameters (`file.export` without its `path` and `part`; `part`
/// follows the save's scope). Stored per figure, in the recovery copy as JSON and
/// in `.fig` as one whole-figure comment ignored by xfig and fig2dev.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportOnSave {
    pub path: String,
    /// The remaining `file.export` parameters, e.g. `format`, `options`,
    /// `magnification`, `margin`, `dpi`, `background`.
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

/// A figure's export box in Fig units (plan F11): `x1 < x2`, `y1 < y2`
/// ([`BoundingBox::new`] orders the corners).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl BoundingBox {
    /// The box between two corners; `None` when it has no width or height.
    pub fn new(a: (i32, i32), b: (i32, i32)) -> Option<BoundingBox> {
        let (x1, x2) = (a.0.min(b.0), a.0.max(b.0));
        let (y1, y2) = (a.1.min(b.1), a.1.max(b.1));
        (x1 < x2 && y1 < y2).then_some(BoundingBox { x1, y1, x2, y2 })
    }

    /// The box as a rectangle.
    pub fn rect(&self) -> rustfig_geom::Rect {
        rustfig_geom::Rect::new(
            Point::new(f64::from(self.x1), f64::from(self.y1)),
            Point::new(f64::from(self.x2), f64::from(self.y2)),
        )
    }
}

/// A whole drawing.
/// A picture inside a packed `.figz`: its name in the archive and its bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedPicture {
    pub name: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
}

/// A system font inside a packed `.figz`: the name texts use for it
/// (`Family Style`) and the font file's bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedFont {
    pub name: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
}

impl Document {
    /// The bytes of the packed picture `name`.
    pub fn packed_picture(&self, name: &str) -> Option<&std::sync::Arc<Vec<u8>>> {
        self.packed_pictures.iter().find(|p| p.name == name).map(|p| &p.bytes)
    }
}

/// The most guides one figure keeps (hostile files stay bounded).
pub const MAX_GUIDES: usize = 10_000;

/// A kept guide (Guide mode, V16; `docs/fig4.md` `guides`), in Fig units.
/// Lines are endless through their two points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Guide {
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Horizontal { y: f64 },
    Vertical { x: f64 },
}

impl Guide {
    /// Whether every number is finite, a line's points differ and a
    /// circle's radius is positive.
    pub fn is_valid(&self) -> bool {
        match *self {
            Guide::Line { x1, y1, x2, y2 } => [x1, y1, x2, y2].iter().all(|v| v.is_finite()) && (x1 != x2 || y1 != y2),
            Guide::Circle { cx, cy, r } => cx.is_finite() && cy.is_finite() && r.is_finite() && r > 0.0,
            Guide::Horizontal { y } => y.is_finite(),
            Guide::Vertical { x } => x.is_finite(),
        }
    }

    /// The distance from `p` to the guide (a line is endless).
    pub fn distance(&self, p: Point) -> f64 {
        match *self {
            Guide::Line { x1, y1, x2, y2 } => {
                let (dx, dy) = (x2 - x1, y2 - y1);
                let len = dx.hypot(dy);
                if len < 1e-12 {
                    return (p.x - x1).hypot(p.y - y1);
                }
                ((p.x - x1) * dy - (p.y - y1) * dx).abs() / len
            }
            Guide::Circle { cx, cy, r } => ((p.x - cx).hypot(p.y - cy) - r).abs(),
            Guide::Horizontal { y } => (p.y - y).abs(),
            Guide::Vertical { x } => (p.x - x).abs(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Document {
    pub settings: DocSettings,
    /// Whole-figure comments.
    #[serde(default)]
    pub comments: Vec<String>,
    /// Export on every save (E15), when the user asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_on_save: Option<ExportOnSave>,
    /// LaTeX preamble lines this figure's special texts need (after the
    /// packages every text gets and the user's own preamble). Saved in Fig
    /// files as `# RustFigLaTeXPreamble` comment lines.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub latex_preamble: String,
    /// The figure's own export box (plan F11); `None` is the standard box,
    /// the page ([`Document::export_box`]). Saved in Fig files as a
    /// `# RustFigBoundingBox x1 y1 x2 y2` comment line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounding_box: Option<BoundingBox>,
    /// The figure's own colors, by name (objects refer to them).
    #[serde(default)]
    pub colors: Vec<FigureColor>,
    /// Kept guides (Guide mode, V16): drawn on the canvas, saved in Fig 4
    /// files (`guides`), never exported.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Guide>,
    /// Top-level nodes of a Fig 4 file this version does not know, or
    /// objects it could not read (`docs/fig4.md` section 12): each with the
    /// index in `objects` it stood before, written back there unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_nodes: Vec<(usize, RawNode)>,
    /// The pictures a packed `.figz` carries (`docs/fig4.md` section 11),
    /// by the name pictures refer to them with; found before files on disk.
    /// Not saved in the figure text: the zip holds them.
    #[serde(skip)]
    pub packed_pictures: Vec<PackedPicture>,
    /// The system fonts a packed `.figz` carries (`docs/fig4.md` section 11):
    /// drawn only where the font is not installed. Not saved in the figure
    /// text: the zip holds them.
    #[serde(skip)]
    pub packed_fonts: Vec<PackedFont>,
    /// Top-level objects, shared so an undo snapshot copies pointers;
    /// change one through [`std::sync::Arc::make_mut`] (or [`Document::object_mut`]).
    pub objects: Vec<std::sync::Arc<Object>>,
    /// Next id handed out by [`Document::alloc_id`].
    #[serde(default)]
    pub next_id: u64,
    /// Compounds opened for editing in place (xfig's "open compound",
    /// `e_compound.c`), outermost first. While any is open, `objects` holds
    /// the members of the innermost one and the levels hold the rest of the
    /// figure; [`Document::close_all`] puts everything back. Never saved:
    /// files always hold the whole figure.
    #[serde(skip)]
    pub open: Vec<OpenLevel>,
}

/// Most compounds open inside each other (compounds nest no deeper in any
/// real figure; the cap keeps hostile input bounded).
pub const MAX_OPEN_LEVELS: usize = 256;

/// One opened compound: the drawing around it, and the compound itself
/// without its members (they are `Document::objects` while it is open).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenLevel {
    /// The drawing one level up, without the opened compound.
    pub parent: Shared<Vec<Shared<Object>>>,
    /// Where the compound sat in `parent`.
    pub index: usize,
    /// The compound with no members (its id and comments).
    pub shell: Object,
    /// xfig's `draw_parent` ("open, keep visible"): the rest of the figure
    /// is drawn gray behind the open compound.
    pub keep_visible: bool,
}

impl Document {
    pub fn new() -> Self {
        Document::default()
    }

    /// Hand out a fresh object id.
    pub fn alloc_id(&mut self) -> ObjectId {
        self.next_id = self.next_id.max(1);
        let id = ObjectId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Give every object (recursively) a fresh, unique id. Call after loading.
    pub fn assign_ids(&mut self) {
        let mut next = 1u64;
        fn walk(objs: &mut [Object], next: &mut u64) {
            for o in objs {
                o.id = ObjectId(*next);
                *next += 1;
                if let ObjectKind::Compound(c) = &mut o.kind {
                    walk(&mut c.objects, next);
                }
            }
        }
        for o in &mut self.objects {
            walk(std::slice::from_mut(std::sync::Arc::make_mut(o)), &mut next);
        }
        self.next_id = next;
    }

    /// Give `obj` and its children fresh ids from this document.
    pub fn reassign_ids(&mut self, obj: &mut Object) {
        obj.id = self.alloc_id();
        if let ObjectKind::Compound(c) = &mut obj.kind {
            for child in &mut c.objects {
                self.reassign_ids(child);
            }
        }
    }

    /// Top-level object with the given id.
    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id).map(|o| &**o)
    }

    /// The top-level objects with the given ids, in the order of `ids`
    /// (unknown ids are skipped): one pass, where `get` per id would be
    /// quadratic for a large selection.
    pub fn get_many(&self, ids: &[ObjectId]) -> Vec<&Object> {
        let wanted = IdSet::new(ids);
        let mut by_id: IdHashMap<&Object> = IdHashMap::with_capacity_and_hasher(wanted.len(), BuildIdHasher::default());
        for o in &self.objects {
            if wanted.contains(o.id) {
                by_id.insert(o.id, &**o);
                // A large figure is not walked to its end for a few objects.
                if by_id.len() == wanted.len() {
                    break;
                }
            }
        }
        ids.iter().filter_map(|id| by_id.get(id).copied()).collect()
    }

    /// The shared handle of the top-level object with the given id.
    pub fn get_arc(&self, id: ObjectId) -> Option<&std::sync::Arc<Object>> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// Top-level object with the given id, unshared from undo snapshots.
    pub fn get_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects
            .iter_mut()
            .find(|o| o.id == id)
            .map(std::sync::Arc::make_mut)
    }

    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    /// Open the top-level compound `id` for editing in place (xfig's
    /// `open_this_compound`): its members become `objects`, the rest of the
    /// drawing waits in [`Document::open`]. `keep_visible` is the middle
    /// button's "open, keep visible". Returns false (nothing changed) when
    /// `id` is not a top-level compound or the nesting cap is reached.
    pub fn open_compound(&mut self, id: ObjectId, keep_visible: bool) -> bool {
        if self.open.len() >= MAX_OPEN_LEVELS {
            return false;
        }
        let Some(index) = self.index_of(id) else {
            return false;
        };
        let mut parent = std::mem::take(&mut self.objects);
        let obj = Shared::unwrap_or_clone(parent.remove(index));
        match obj.kind {
            ObjectKind::Compound(c) => {
                let shell = Object {
                    id: obj.id,
                    comments: obj.comments,
                    kind: ObjectKind::Compound(Compound::default()),
                    extras: obj.extras,
                };
                self.objects = c.objects.into_iter().map(Shared::new).collect();
                self.open.push(OpenLevel {
                    parent: Shared::new(parent),
                    index,
                    shell,
                    keep_visible,
                });
                true
            }
            kind => {
                parent.insert(
                    index,
                    Shared::new(Object {
                        id: obj.id,
                        comments: obj.comments,
                        kind,
                        extras: obj.extras,
                    }),
                );
                self.objects = parent;
                false
            }
        }
    }

    /// Close the innermost open compound (xfig's `close_compound`): the
    /// members go back into the compound, which returns to its place; a
    /// compound left without members is dropped. Returns the compound's id,
    /// or `None` when nothing was open.
    pub fn close_compound(&mut self) -> Option<ObjectId> {
        let level = self.open.pop()?;
        let members: Vec<Object> = std::mem::take(&mut self.objects)
            .into_iter()
            .map(Shared::unwrap_or_clone)
            .collect();
        let mut parent = Shared::unwrap_or_clone(level.parent);
        let id = level.shell.id;
        if !members.is_empty() {
            let mut compound = level.shell;
            compound.kind = ObjectKind::Compound(Compound { objects: members });
            let at = level.index.min(parent.len());
            parent.insert(at, Shared::new(compound));
        }
        self.objects = parent;
        Some(id)
    }

    /// Close every open compound (xfig's `close_all_compounds`).
    pub fn close_all(&mut self) {
        while self.close_compound().is_some() {}
    }

    /// The whole figure with every compound closed (a copy).
    pub fn closed_all(&self) -> Document {
        let mut d = self.clone();
        d.close_all();
        d
    }

    /// Distinct depths of the whole figure, also outside the open compounds.
    pub fn all_depths(&self) -> Vec<i32> {
        let mut v = self.depths();
        for level in &self.open {
            let mut d = Document::new();
            d.objects = level.parent.as_ref().clone();
            v.extend(d.depths());
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Number of leaf objects, counting into compounds.
    pub fn leaf_count(&self) -> usize {
        fn count<O: AsRef<Object>>(objs: &[O]) -> usize {
            objs.iter()
                .map(|o| match &o.as_ref().kind {
                    ObjectKind::Compound(c) => count(&c.objects),
                    _ => 1,
                })
                .sum()
        }
        count(&self.objects)
    }

    /// Visit every leaf object (depth-first, file order).
    /// Leaves in xfig's list order: at every level, objects by type
    /// ([`Object::xfig_type_rank`]), keeping their order within a type.
    /// A stable sort of these by depth gives xfig's drawing order.
    pub fn for_each_leaf_xfig_order<'a>(&'a self, f: &mut dyn FnMut(&'a Object)) {
        fn walk<'a, O: AsRef<Object>>(objs: &'a [O], f: &mut dyn FnMut(&'a Object)) {
            for o in xfig_order(objs) {
                match &o.kind {
                    ObjectKind::Compound(c) => walk(&c.objects, f),
                    _ => f(o),
                }
            }
        }
        walk(&self.objects, f);
    }

    pub fn for_each_leaf<'a>(&'a self, f: &mut dyn FnMut(&'a Object)) {
        fn walk<'a, O: AsRef<Object>>(objs: &'a [O], f: &mut dyn FnMut(&'a Object)) {
            for o in objs {
                let o = o.as_ref();
                match &o.kind {
                    ObjectKind::Compound(c) => walk(&c.objects, f),
                    _ => f(o),
                }
            }
        }
        walk(&self.objects, f);
    }

    /// Renumber depths (V7): the distinct depths in use become `start`,
    /// `start + step`, … in the same order, so equal depths stay equal and
    /// the drawing order is kept. With `only`, just the depths of those
    /// top-level objects (their members) are renumbered among themselves.
    /// Returns the map (old depth to new) applied.
    pub fn renumber_depths(
        &mut self,
        start: i32,
        step: i32,
        only: Option<&IdHashSet>,
    ) -> std::collections::BTreeMap<i32, i32> {
        let chosen = |o: &Object| only.is_none_or(|ids| ids.contains(&o.id));
        let mut used = Vec::new();
        for o in self.objects.iter().filter(|o| chosen(o)) {
            o.for_each_leaf_depth(&mut |d| used.push(d));
        }
        used.sort_unstable();
        used.dedup();
        let map = depth_renumbering(&used, start, step);
        for o in self.objects.iter_mut() {
            if !chosen(o) {
                continue;
            }
            let mut changed = false;
            o.for_each_leaf_depth(&mut |d| changed |= map.get(&d).is_some_and(|&n| n != d));
            if changed {
                Shared::make_mut(o).map_leaf_depths(&|d| map.get(&d).copied().unwrap_or(d));
            }
        }
        map
    }

    /// Distinct depths used by leaf objects, ascending.
    pub fn depths(&self) -> Vec<i32> {
        // Objects come in runs of one depth: a repeat of the last is not kept,
        // so a large figure sorts a handful of depths, not every object's.
        let mut v: Vec<i32> = Vec::new();
        self.for_each_leaf(&mut |o| {
            let d = o.depth();
            if v.last() != Some(&d) {
                v.push(d);
            }
        });
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The page's width and height in Fig units, landscape swapped. Metric
    /// drawings count 450 units per cm, so a page is 2.54 × 450 units per
    /// inch there (xfig's `redraw_pageborder`, and `e_align.c` aligning to the page).
    pub fn page_size(&self) -> (f64, f64) {
        let (w, h) = self.settings.paper.inches();
        let per_inch = match self.settings.units {
            Units::Inches => rustfig_geom::FIG_PER_INCH,
            Units::Metric => 2.54 * rustfig_geom::FIG_PER_CM,
        };
        match self.settings.orientation {
            Orientation::Landscape => (h * per_inch, w * per_inch),
            Orientation::Portrait => (w * per_inch, h * per_inch),
        }
    }

    /// The box exports cover (plan F11): the figure's own
    /// [`Document::bounding_box`], else the page (the paper at the origin,
    /// as the canvas draws it).
    pub fn export_box(&self) -> BoundingBox {
        self.bounding_box.unwrap_or_else(|| {
            let (w, h) = self.page_size();
            let px = |v: f64| {
                if v.is_finite() {
                    v.round().clamp(1.0, 1.0e9) as i32
                } else {
                    1
                }
            };
            BoundingBox {
                x1: 0,
                y1: 0,
                x2: px(w),
                y2: px(h),
            }
        })
    }

    /// The box exports use as their page: [`Document::export_box`], except
    /// for a figure printed on multiple pages without a box of its own,
    /// which keeps fig2dev's bounds of its objects (`None`).
    pub fn export_bounds(&self) -> Option<BoundingBox> {
        match self.bounding_box {
            None if self.settings.multiple_pages => None,
            _ => Some(self.export_box()),
        }
    }

    /// Translate a point from Fig units to the given units (inches or cm).
    pub fn to_units(&self, v: f64) -> f64 {
        match self.settings.units {
            Units::Inches => v / rustfig_geom::FIG_PER_INCH,
            Units::Metric => v / rustfig_geom::FIG_PER_CM,
        }
    }

    pub fn unit_name(&self) -> &'static str {
        match self.settings.units {
            Units::Inches => "in",
            Units::Metric => "cm",
        }
    }
}

/// Convenience to build a point.
pub fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// Objects in xfig's list order: by type, keeping the order within a type.
pub fn xfig_order<O: AsRef<Object>>(objs: &[O]) -> Vec<&Object> {
    let mut v: Vec<&Object> = objs.iter().map(AsRef::as_ref).collect();
    v.sort_by_key(|o| o.xfig_type_rank());
    v
}

/// The depths `used` (ascending, distinct) renumbered as `start`,
/// `start + step`, … (V7; Save as Fig 3.2 uses it with start 0 and the
/// widest step that fits 0–999). `start` is at least 0, `step` at least 1;
/// depths past [`MAX_DEPTH`] stay at it.
pub fn depth_renumbering(used: &[i32], start: i32, step: i32) -> std::collections::BTreeMap<i32, i32> {
    let (start, step) = (i64::from(start.max(0)), i64::from(step.max(1)));
    used.iter()
        .enumerate()
        .map(|(k, &d)| {
            let k = i64::try_from(k).unwrap_or(i64::MAX);
            let to = start.saturating_add(k.saturating_mul(step)).min(i64::from(MAX_DEPTH));
            (d, i32::try_from(to).unwrap_or(MAX_DEPTH))
        })
        .collect()
}

/// A set of object ids to test every object of a figure against: a few ids
/// are compared one by one (hashing each of hundreds of thousands of objects
/// cost milliseconds per command), many go into a hash set.
pub struct IdSet {
    few: Vec<ObjectId>,
    many: Option<IdHashSet>,
}

impl IdSet {
    /// Up to this many distinct ids are compared one by one.
    const FEW: usize = 16;

    pub fn new(ids: &[ObjectId]) -> IdSet {
        let mut few: Vec<ObjectId> = ids.to_vec();
        few.sort_unstable_by_key(|i| i.0);
        few.dedup();
        if few.len() <= Self::FEW {
            IdSet { few, many: None }
        } else {
            IdSet {
                many: Some(few.drain(..).collect()),
                few,
            }
        }
    }

    pub fn contains(&self, id: ObjectId) -> bool {
        match &self.many {
            Some(set) => set.contains(&id),
            None => self.few.contains(&id),
        }
    }

    /// The number of distinct ids.
    pub fn len(&self) -> usize {
        self.many.as_ref().map_or(self.few.len(), IdHashSet::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A hasher for object ids and colors, the small keys a figure has many of:
/// one multiply per word instead of SipHash, which made commands on large
/// figures cost milliseconds of hashing. Ids are given out by the document,
/// never read from input; colors come from files, but a figure has at most
/// 2^24 values, so input steering the hash costs no more than that.
#[derive(Default, Clone, Copy)]
pub struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// [`IdHasher`] for hash sets and maps.
pub type BuildIdHasher = std::hash::BuildHasherDefault<IdHasher>;
/// A set of object ids hashed with [`IdHasher`].
pub type IdHashSet = std::collections::HashSet<ObjectId, BuildIdHasher>;
/// A map from object ids hashed with [`IdHasher`].
pub type IdHashMap<V> = std::collections::HashMap<ObjectId, V, BuildIdHasher>;

#[cfg(test)]
mod tests {
    #[test]
    fn paper_sizes_are_xfigs() {
        let all = PaperSize::all();
        assert_eq!(all.len(), 29);
        assert_eq!(PaperSize::A4.name(), "A4");
        assert_eq!(PaperSize::LETTER.name(), "Letter");
        assert!(PaperSize::from_name("Ledger").is_none());
        assert_eq!(all.last().map(|p| p.name()), Some("B10"));
        // xfig's B5 is JIS B5, 182 x 257 mm.
        let (w, h) = PaperSize::from_name("b5").unwrap().inches();
        assert!(
            ((w * 25.4) - 182.0).abs() < 0.5 && ((h * 25.4) - 257.0).abs() < 0.5,
            "{w} {h}"
        );
        let names: Vec<&str> = all.iter().map(|p| p.name()).collect();
        assert_eq!(&names[..8], ["Letter", "Legal", "Tabloid", "A", "B", "C", "D", "E"]);
        assert_eq!(names[names.len() - 2], "B0");
    }

    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut d = Document::new();
        let a = d.alloc_id();
        let b = d.alloc_id();
        assert_ne!(a, b);
    }

    #[test]
    fn paper_names_roundtrip() {
        for p in PaperSize::all() {
            assert_eq!(PaperSize::from_name(p.name()), Some(p));
        }
    }
}
