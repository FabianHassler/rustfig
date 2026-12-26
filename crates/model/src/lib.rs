//! RustFig document model (layer L1).
//!
//! The model mirrors the concepts of the Fig 3.2 format (ellipses,
//! polylines, splines, text, arcs, compounds, user colors) with typed
//! fields, stable object ids and geometry helpers. It knows nothing about
//! files, rendering or the UI.

mod geometry;
mod object;

pub use figbase::color::{area_fill_color, x_color, x_color_names, Rgb, STANDARD_COLORS, STANDARD_COLOR_NAMES};
pub use geometry::{arc_geom, flatten_object, FlatPath};
pub use object::*;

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
            figbase::paper::PAPERDEF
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
        figbase::paper::PAPERDEF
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
    /// Transparent color for GIF export (-3 background, -2 none, -1 default, or a color number).
    pub transparent_color: i32,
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
            transparent_color: -2,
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

/// A user-defined color (Fig color numbers 32–543).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserColor {
    pub number: i32,
    pub rgb: Rgb,
}

/// First user color number.
pub const FIRST_USER_COLOR: i32 = 32;
/// Last user color number.
pub const LAST_USER_COLOR: i32 = 543;

/// A whole drawing.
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
    #[serde(default)]
    pub colors: Vec<UserColor>,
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

    /// RGB value of a color number (default/unknown colors are black).
    pub fn rgb(&self, c: ColorRef) -> Rgb {
        match c.0 {
            n if (0..32).contains(&n) => STANDARD_COLORS.get(n as usize).copied().unwrap_or(Rgb::BLACK),
            n if n >= FIRST_USER_COLOR => self
                .colors
                .iter()
                .find(|u| u.number == n)
                .map(|u| u.rgb)
                .unwrap_or(Rgb::BLACK),
            _ => Rgb::BLACK,
        }
    }

    /// Find a color number for `rgb`, adding a user color if needed.
    /// Returns `None` when all user color slots are taken.
    pub fn color_for_rgb(&mut self, rgb: Rgb) -> Option<ColorRef> {
        if let Some(i) = STANDARD_COLORS.iter().position(|c| *c == rgb) {
            return Some(ColorRef(i as i32));
        }
        if let Some(u) = self.colors.iter().find(|u| u.rgb == rgb) {
            return Some(ColorRef(u.number));
        }
        let number = (FIRST_USER_COLOR..=LAST_USER_COLOR).find(|n| !self.colors.iter().any(|u| u.number == *n))?;
        self.colors.push(UserColor { number, rgb });
        Some(ColorRef(number))
    }

    /// Top-level object with the given id.
    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id).map(|o| &**o)
    }

    /// The top-level objects with the given ids, in the order of `ids`
    /// (unknown ids are skipped): one pass, where `get` per id would be
    /// quadratic for a large selection.
    pub fn get_many(&self, ids: &[ObjectId]) -> Vec<&Object> {
        let by_id: std::collections::HashMap<ObjectId, &Object> = self.objects.iter().map(|o| (o.id, &**o)).collect();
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

    /// Distinct depths used by leaf objects, ascending.
    pub fn depths(&self) -> Vec<i32> {
        let mut v = Vec::new();
        self.for_each_leaf(&mut |o| v.push(o.depth()));
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Drop user colors no object refers to.
    pub fn remove_unused_colors(&mut self) {
        let used = self.used_colors();
        self.colors.retain(|c| used.contains(&c.number));
    }

    /// Color numbers that some object uses (pen, fill, text).
    pub fn used_colors(&self) -> std::collections::BTreeSet<i32> {
        let mut used = std::collections::BTreeSet::new();
        self.for_each_leaf(&mut |o| {
            if let Some(s) = o.style() {
                used.insert(s.pen_color.0);
                used.insert(s.fill_color.0);
            }
            if let ObjectKind::Text(t) = &o.kind {
                used.insert(t.color.0);
            }
        });
        used
    }

    /// Add a user color in the lowest free slot, even when another slot
    /// holds the same RGB (xfig's color editor "Add"). `None` when all
    /// 512 slots are taken.
    pub fn new_user_color(&mut self, rgb: Rgb) -> Option<ColorRef> {
        let number = (FIRST_USER_COLOR..=LAST_USER_COLOR).find(|n| !self.colors.iter().any(|u| u.number == *n))?;
        self.colors.push(UserColor { number, rgb });
        self.colors.sort_by_key(|u| u.number);
        Some(ColorRef(number))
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
    fn user_colors() {
        let mut d = Document::new();
        assert_eq!(d.color_for_rgb(Rgb::new(255, 0, 0)), Some(ColorRef(4)));
        let c = d.color_for_rgb(Rgb::new(1, 2, 3)).unwrap();
        assert_eq!(c, ColorRef(32));
        assert_eq!(d.rgb(c), Rgb::new(1, 2, 3));
        assert_eq!(d.color_for_rgb(Rgb::new(1, 2, 3)), Some(c));
        for i in 0..600u32 {
            let _ = d.color_for_rgb(Rgb::new((i % 256) as u8, (i / 256) as u8, 77));
        }
        assert!(d.colors.len() <= 512);
    }

    #[test]
    fn paper_names_roundtrip() {
        for p in PaperSize::all() {
            assert_eq!(PaperSize::from_name(p.name()), Some(p));
        }
    }
}
