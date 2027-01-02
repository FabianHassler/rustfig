//! Dialog windows: edit object, export, search/replace, document settings,
//! command list, about, unsaved changes.
//
// Ported from xfig src/e_edit.c (edit panel: compound, picture and point
// rows, live apply) (xfig license, see LICENSE-xfig).

use crate::attributes::{arrow_menu, cap_menu, hovered, join_menu, line_menu, number_popup, number_popup_ext, spec};
use crate::panels::{color_combo, font_combo, limit_fill};
use crate::web_io::{WebInbox, WebPick};
use crate::{menus, App};
use rustfig_engine::export::languages::{language, LANGUAGES};
use rustfig_engine::export::settings::{settings_for, Group, Kind, Setting};
use rustfig_engine::export_panel::figure_size;
use rustfig_engine::Engine;
use rustfig_model::{CapStyle, JoinStyle, Justify, LineKind, ObjectId, ObjectKind, PaperSize, PolyKind, SplineKind};
use serde_json::{json, Value};

/// The position rows of xfig's edit panel for one object (`e_edit.c`):
/// what is edited depends on the kind.
#[derive(Debug, Clone, PartialEq)]
pub enum Geo {
    None,
    /// Box, arc-box, picture: first and opposite corner.
    Corners([[f64; 2]; 2]),
    /// Polyline, polygon, spline: every point (their number is fixed).
    Points(Vec<[f64; 2]>),
    /// Arc: three points.
    Arc([[f64; 2]; 3]),
    /// Ellipse or circle: center, radii (a circle has one radius, in `x`)
    /// and, for an ellipse, the angle in degrees.
    Ellipse {
        center: [f64; 2],
        radii: [f64; 2],
        circle: bool,
        angle: f64,
    },
    /// Text: origin.
    Origin([f64; 2]),
    /// Compound: top-left and bottom-right corner of its bounds (xfig's
    /// `nwcorner`, `secorner`).
    Compound {
        nw: [f64; 2],
        se: [f64; 2],
    },
}

/// One arrow's rows: type choice, thickness, width, length (xfig shows
/// width and length in 1/80 inch).
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowRows {
    pub on: bool,
    pub choice: i32,
    pub thick: f64,
    pub width: f64,
    pub length: f64,
}

impl ArrowRows {
    fn of(a: &Option<rustfig_model::Arrow>) -> ArrowRows {
        match a {
            Some(a) => ArrowRows {
                on: true,
                choice: rustfig_engine::arrow_choice_of(a.kind, a.style),
                thick: a.thickness,
                width: a.width / rustfig_geom::FIG_PER_STYLE_UNIT,
                length: a.height / rustfig_geom::FIG_PER_STYLE_UNIT,
            },
            None => ArrowRows {
                on: false,
                choice: 1,
                thick: 1.0,
                width: 4.0,
                length: 8.0,
            },
        }
    }

    fn spec(&self) -> Value {
        let (kind, style) = rustfig_engine::arrow_choice(self.choice);
        json!({"kind": kind, "style": style, "thickness": self.thick,
            "width": self.width * rustfig_geom::FIG_PER_STYLE_UNIT,
            "height": self.length * rustfig_geom::FIG_PER_STYLE_UNIT})
    }
}

/// Attribute editor state for one object.
/// A texture handle that can sit in a `Debug` state.
#[derive(Clone)]
pub struct Thumb(pub egui::TextureHandle);

impl std::fmt::Debug for Thumb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Thumb")
    }
}

#[derive(Debug, Clone)]
pub struct EditState {
    pub id: ObjectId,
    pub kind: String,
    /// xfig's panel title, e.g. "POLYLINE: Box".
    pub title: String,
    pub is_text: bool,
    pub is_picture: bool,
    pub is_compound: bool,
    pub has_style: bool,
    pub has_arrows: bool,
    pub is_arcbox: bool,
    pub is_arc: bool,
    pub pie: bool,
    pub line: LineKind,
    pub thickness: rustfig_model::LineWidth,
    pub pen: rustfig_model::Color,
    pub fill: rustfig_model::Color,
    pub area: i32,
    pub depth: i32,
    pub style_val: f64,
    pub cap: CapStyle,
    pub join: JoinStyle,
    pub fwd: ArrowRows,
    pub back: ArrowRows,
    pub radius: i32,
    pub text: String,
    pub font: i32,
    /// The installed font of the text (F7), and the one it had when the
    /// dialog opened.
    pub local_font: Option<String>,
    pub orig_local_font: Option<String>,
    pub postscript: bool,
    pub size: f64,
    pub justify: Justify,
    pub angle: f64,
    pub rigid: bool,
    pub special: bool,
    pub hidden: bool,
    pub comment: String,
    pub geo: Geo,
    /// Show coordinates in Fig units instead of the figure's units.
    pub fig_units: bool,
    /// Picture rows.
    pub picture_file: String,
    pub flipped: bool,
    /// The file name the object has now (the typed name differs until Reread).
    pub picture_saved_file: String,
    /// The picture's file facts and pixels (W10-16).
    pub picture_info: Option<rustfig_engine::cmd::picture::PictureInfo>,
    pub picture_image: Option<std::sync::Arc<rustfig_model::RasterImage>>,
    /// Thumbnail texture, made on the first frame (and after a reread).
    pub picture_thumb: Option<Thumb>,
    /// "Scale by %" entry.
    pub picture_percent: f64,
    /// G6: "Import as objects" was clicked; done after the panel closes.
    pub import_objects: bool,
    /// Compound rows: member count.
    pub members: usize,
    /// The panel is live (W10-18): every change is applied at once as one
    /// undo step (`live`: that step is on the history, made at engine
    /// revision `rev`); the next change replaces it, Cancel undoes it.
    pub live: bool,
    pub rev: u64,
    /// The parameters last applied (or the object's own at the start).
    pub last: Option<Value>,
    /// The parameters of the object as the panel opened: only what differs
    /// from them is applied ([`changed_params`]).
    pub start: Option<Value>,
    /// The last application succeeded (Done keeps the panel open if not).
    pub valid: bool,
    /// Picture files loaded (Reread, Relink, a typed or dropped name): each
    /// is an undo step of its own below the live one, undone by Cancel.
    pub file_steps: u32,
    /// Compound rows: Collapse Depths was pressed; smallest and largest
    /// depth inside; the texts directly in it.
    pub collapse: bool,
    pub min_depth: i32,
    pub max_depth: i32,
    pub texts: Vec<String>,
    /// Point table: X-spline shape factors (one per point), the fewest
    /// points the object may keep, and the paste box.
    pub xspline: bool,
    pub shapes: Vec<f64>,
    pub min_points: usize,
    pub paste: String,
    pub paste_error: String,
}

/// The figure's comments (xfig's "Whole Figure" panel, middle button in
/// Edit mode).
#[derive(Debug, Clone, Default)]
pub struct FigureComments {
    pub text: String,
    /// The figure's LaTeX preamble (saved in the file).
    pub preamble: String,
}

/// xfig's "Edit the behavior of the control point" panel (right button in
/// Edit mode): the shape factor of one spline point.
#[derive(Debug, Clone)]
pub struct SplinePointEdit {
    pub id: ObjectId,
    pub index: usize,
    pub kind: SplineKind,
    pub shapes: Vec<f64>,
}

/// The picture the Export panel shows of the result (W10-10).
#[derive(Clone, Default)]
pub struct ExportPreview {
    /// What the picture was made from (figure revision, language, options);
    /// it is made again when this changes, not every frame.
    pub key: String,
    pub texture: Option<egui::TextureHandle>,
    pub error: Option<String>,
    /// A changed key and when it was first seen: the picture is made once
    /// the settings stay unchanged for [`PREVIEW_DELAY`] (each keystroke in
    /// a field made a whole export on the UI thread).
    pub pending: Option<(String, f64)>,
}

/// Seconds the settings must stay unchanged before a preview is made again.
pub const PREVIEW_DELAY: f64 = 0.3;

/// Whether a preview for `key` may be made now: at once when nothing is
/// shown yet (`first`), else once `key` has been the same for
/// [`PREVIEW_DELAY`]; until then the panel keeps the old picture and asks
/// for a repaint when the time is up.
pub(crate) fn preview_settled(
    pending: &mut Option<(String, f64)>,
    key: &str,
    first: bool,
    ctx: &egui::Context,
) -> bool {
    if first {
        *pending = None;
        return true;
    }
    let now = ctx.input(|i| i.time);
    let since = match pending {
        Some((k, t)) if k == key => *t,
        _ => {
            *pending = Some((key.to_string(), now));
            now
        }
    };
    let left = PREVIEW_DELAY - (now - since);
    if left <= 0.0 {
        *pending = None;
        return true;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.clamp(0.0, PREVIEW_DELAY)));
    false
}

impl std::fmt::Debug for ExportPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ExportPreview({})", self.key)
    }
}

#[derive(Debug, Clone)]
pub struct ExportState {
    pub open: bool,
    pub format: &'static str,
    /// V26: the named export settings of the language `loaded`
    /// (`rustfig_engine::export::settings`), kept in the settings file per
    /// language; `stored` is what the file has.
    pub settings: serde_json::Map<String, Value>,
    pub stored: serde_json::Map<String, Value>,
    /// Text typed into a field that does not read as its setting yet, by key.
    pub typing: std::collections::BTreeMap<&'static str, String>,
    pub loaded: &'static str,
    /// Keep this export up to date on every save (plan E15).
    pub export_on_save: bool,
    /// Set once from the document when the panel opens, so typing in the
    /// panel is not overwritten.
    pub export_on_save_synced: bool,
    /// The box was unchecked while export on save was on: turn it off now
    /// (without exporting), after the window is drawn.
    pub export_on_save_off: bool,
    pub preview: ExportPreview,
}

impl Default for ExportState {
    fn default() -> Self {
        ExportState {
            open: false,
            format: "pdf",
            settings: serde_json::Map::new(),
            stored: serde_json::Map::new(),
            typing: std::collections::BTreeMap::new(),
            loaded: "",
            export_on_save: false,
            export_on_save_synced: false,
            export_on_save_off: false,
            preview: ExportPreview::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub open: bool,
    pub find: String,
    pub replace: String,
    pub case_sensitive: bool,
    /// Match only whole words (W10-26).
    pub whole_word: bool,
    /// The object of each line in `results`, for clicking (W10-26).
    pub result_ids: Vec<u64>,
    /// xfig's results list ("[x=.. y=..] text" per match) and its message line.
    pub results: Vec<String>,
    pub message: String,
    /// Ids of the texts found (for "Update settings" and "Replace").
    pub found: Vec<u64>,
    /// "Replace" with an empty string was asked once (xfig asks twice).
    pub empty_warned: bool,
}

#[derive(Default)]
pub struct Dialogs {
    /// Which page of a PDF to open or merge (G5).
    pub pdf_page: Option<PdfPageQuery>,
    pub edit: Option<EditState>,
    pub figure_comments: Option<FigureComments>,
    pub spline_point: Option<SplinePointEdit>,
    pub export: ExportState,
    pub print: crate::print_dialog::PrintState,
    pub search: SearchState,
    pub spell: crate::spell_dialog::SpellState,
    pub settings_open: bool,
    pub commands_open: bool,
    pub about_open: bool,
    /// The bundled manual (`help.open`).
    pub help: crate::help::HelpState,
    pub messages_open: bool,
    /// Levels the message history lists (W10-29).
    pub message_levels: crate::messages::LevelFilter,
    /// Text for the clipboard on the next frame (`app.copy_messages`).
    pub messages_copy: Option<String>,
    /// Edit › Global settings (RustFig's preferences).
    pub global_open: bool,
    /// File > Saved versions (W10-14).
    pub versions_open: bool,
    /// The color picker and editor (E4).
    pub color: crate::color_dialog::ColorDialog,
    /// The xfig resources window (E1).
    pub resources_open: bool,
    /// A new file name that another file already has: asking before replacing.
    pub rename_confirm: Option<String>,
    /// xfig's query when saving inside an open compound: the command (Save
    /// or Save As) waiting for "Save All", "Save Part" or "Cancel".
    pub save_scope: Option<&'static str>,
    /// V5: a packed save waiting for "Pack" or "Don't pack" of the system
    /// fonts it would take in (the setting `pack_fonts` is Ask).
    pub pack_fonts: Option<PackFontsAsk>,
    /// V5: the browser's Save As: the download's name and whether it is
    /// packed (`.figz`), waiting for Download or Cancel.
    pub web_save_as: Option<WebSaveAs>,
    resource_filter: String,
    /// Values being typed into the resources window, by resource.
    resource_edits: std::collections::BTreeMap<&'static str, String>,
    /// The user color being added: name and color.
    new_color: (String, [u8; 3]),
    command_filter: String,
    /// [`Engine::document_generation`] the panels below belong to.
    generation: u64,
}

impl EditState {
    /// Take the picture's file facts and pixels from the object.
    pub fn refresh_picture(&mut self, pic: &rustfig_model::Picture) {
        self.picture_saved_file = pic.file.clone();
        self.picture_info = Some(rustfig_engine::cmd::picture::info(pic));
        self.picture_image = pic.image.clone();
        self.picture_thumb = None;
    }
}

impl Dialogs {
    /// Closes the panels tied to the objects of one document.
    pub fn close_document_panels(&mut self) {
        self.edit = None;
        self.figure_comments = None;
        self.spline_point = None;
        // The Export and Print panels may stay open, but show the new
        // figure's magnification and export-on-save (they kept the old
        // one's and set it on the new figure at the next export).
        self.export.export_on_save_synced = false;
        self.print.loaded = false;
        let s = &mut self.search;
        s.result_ids.clear();
        s.results.clear();
        s.found.clear();
        s.message.clear();
    }

    pub fn open_edit(&mut self, engine: &Engine, id: ObjectId) {
        let Some(o) = engine.doc().get(id) else { return };
        let xy = |p: &rustfig_geom::Point| [p.x, p.y];
        let mut st = EditState {
            id,
            kind: o.type_name().to_string(),
            title: String::new(),
            is_text: false,
            is_picture: false,
            is_compound: false,
            has_style: false,
            has_arrows: false,
            is_arcbox: false,
            is_arc: false,
            pie: false,
            line: LineKind::Solid,
            thickness: rustfig_model::LineWidth::ONE,
            pen: rustfig_model::Color::BLACK,
            fill: rustfig_model::Color::WHITE,
            area: -1,
            depth: o.depth(),
            style_val: 4.0,
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
            fwd: ArrowRows::of(&None),
            back: ArrowRows::of(&None),
            radius: 7,
            text: String::new(),
            font: 0,
            local_font: None,
            orig_local_font: None,
            postscript: true,
            size: 12.0,
            justify: Justify::Left,
            angle: 0.0,
            rigid: false,
            special: false,
            hidden: false,
            // (The object's name has a row of its own.)
            comment: o.comments.join("\n"),
            geo: Geo::None,
            fig_units: false,
            picture_file: String::new(),
            flipped: false,
            picture_saved_file: String::new(),
            picture_info: None,
            picture_image: None,
            picture_thumb: None,
            picture_percent: 100.0,
            import_objects: false,
            members: 0,
            live: false,
            rev: 0,
            last: None,
            start: None,
            valid: true,
            file_steps: 0,
            collapse: false,
            min_depth: 0,
            max_depth: 0,
            texts: Vec::new(),
            xspline: false,
            shapes: Vec::new(),
            min_points: 1,
            paste: String::new(),
            paste_error: String::new(),
        };
        if let Some(s) = o.style() {
            st.has_style = true;
            st.line = s.line;
            st.thickness = s.thickness;
            st.pen = s.pen_color;
            st.fill = s.fill_color;
            st.area = s.area_fill;
            st.style_val = s.style_val;
            st.cap = s.cap;
            st.join = s.join;
        }
        let mut o2 = o.clone();
        if let Some((f, b)) = o2.arrows_mut() {
            st.has_arrows = true;
            st.fwd = ArrowRows::of(f);
            st.back = ArrowRows::of(b);
        }
        st.title = match &o.kind {
            ObjectKind::Text(t) => {
                st.is_text = true;
                st.text = t.text.clone();
                st.font = t.font;
                st.local_font = t.local_font.clone();
                st.orig_local_font = t.local_font.clone();
                st.postscript = t.is_postscript();
                st.size = t.size;
                st.justify = t.justify;
                st.angle = t.angle.to_degrees();
                st.pen = t.color;
                st.rigid = t.flags & rustfig_model::text_flags::RIGID != 0;
                st.special = t.is_special();
                st.hidden = t.is_hidden();
                st.geo = Geo::Origin(xy(&t.origin));
                "TEXT".to_string()
            }
            ObjectKind::Polyline(p) => {
                if p.kind.is_rect() && !p.is_tilted_box() {
                    if let (Some(a), Some(b)) = (p.points.first(), p.points.get(2)) {
                        st.geo = Geo::Corners([xy(a), xy(b)]);
                    }
                } else {
                    st.geo = Geo::Points(p.points.iter().map(xy).collect());
                    st.min_points = if p.kind == PolyKind::Polygon { 3 } else { 1 };
                }
                if p.kind == PolyKind::ArcBox {
                    st.is_arcbox = true;
                    st.radius = p.radius;
                }
                if p.kind == PolyKind::Picture {
                    st.is_picture = true;
                    if let Some(pic) = &p.picture {
                        st.picture_file = pic.file.clone();
                        st.flipped = pic.flipped;
                        st.refresh_picture(pic);
                    }
                }
                let sub = match p.kind {
                    PolyKind::Polyline => "Polyline",
                    PolyKind::Box => "Box",
                    PolyKind::Polygon => "Polygon",
                    PolyKind::ArcBox => "ArcBox",
                    PolyKind::Picture => "Picture Object",
                };
                format!("POLYLINE: {sub}")
            }
            ObjectKind::Ellipse(e) => {
                st.geo = Geo::Ellipse {
                    center: xy(&e.center),
                    radii: xy(&e.radii),
                    circle: e.kind.is_circle(),
                    angle: e.angle.to_degrees(),
                };
                use rustfig_model::EllipseKind as K;
                match e.kind {
                    K::EllipseRadii => "ELLIPSE: specified by radii",
                    K::EllipseDiameter => "ELLIPSE: specified by diameters",
                    K::CircleRadius => "CIRCLE: specified by radius",
                    K::CircleDiameter => "CIRCLE: specified by diameter",
                }
                .to_string()
            }
            ObjectKind::Arc(a) => {
                st.is_arc = true;
                st.pie = a.pie;
                st.geo = Geo::Arc([xy(&a.points[0]), xy(&a.points[1]), xy(&a.points[2])]);
                "ARC: Specified by 3 points".to_string()
            }
            ObjectKind::Spline(s) => {
                st.geo = Geo::Points(s.points.iter().map(xy).collect());
                st.min_points = if s.closed { 3 } else { 2 };
                st.xspline = s.kind == SplineKind::X;
                st.shapes = (0..s.points.len())
                    .map(|i| s.shapes.get(i).copied().unwrap_or_else(|| s.kind.default_shape()))
                    .collect();
                let name = match (s.kind, s.closed) {
                    (SplineKind::Approximated, false) => "Open approximated spline",
                    (SplineKind::Approximated, true) => "Closed approximated spline",
                    (SplineKind::Interpolated, false) => "Open interpolated spline",
                    (SplineKind::Interpolated, true) => "Closed interpolated spline",
                    (SplineKind::X, false) => "X-Spline open",
                    (SplineKind::X, true) => "X-Spline closed",
                };
                format!("SPLINE: {name}")
            }
            ObjectKind::Compound(c) => {
                st.is_compound = true;
                st.members = c.objects.len();
                let mut depths = Vec::new();
                leaf_depths(&o.kind, &mut depths);
                st.min_depth = depths.iter().copied().min().unwrap_or(0);
                st.max_depth = depths.iter().copied().max().unwrap_or(0);
                st.texts = c
                    .objects
                    .iter()
                    .filter_map(|m| match &m.kind {
                        ObjectKind::Text(t) => Some(t.text.clone()),
                        _ => None,
                    })
                    .collect();
                // xfig shows the compound's own corners, not its drawn extent
                // with line widths (`nwcorner`/`secorner`, four decimals).
                let b = o.geometry_bbox();
                if !b.is_empty() {
                    st.geo = Geo::Compound {
                        nw: [b.min.x, b.min.y],
                        se: [b.max.x, b.max.y],
                    };
                }
                "COMPOUND".to_string()
            }
            // A path's points are not edited here (Geo::None).
            ObjectKind::Path(p) => format!("PATH: {} subpaths", p.subpaths.len()),
            ObjectKind::Bezier(b) => format!("BÉZIER: {} points", b.nodes.len()),
        };
        // xfig: arrows only on open splines/polylines/arcs, none on a
        // single-point line; closed approximated/interpolated splines and
        // polygons/boxes have none.
        if let ObjectKind::Spline(s) = &o.kind {
            if s.closed && s.kind != SplineKind::X {
                st.has_arrows = false;
            }
        }
        st.last = Some(Self::edit_params(&st));
        st.start = st.last.clone();
        self.edit = Some(st);
    }

    /// The edit panel's parameters for `object.set_attributes`.
    pub fn edit_params(st: &EditState) -> Value {
        let mut p = json!({
            "ids": [st.id.0],
            "comment": st.comment,
        });
        // A compound's depths change only with Collapse Depths.
        if !st.is_compound || st.collapse {
            p["depth"] = json!(st.depth);
        }
        if st.is_compound && !st.texts.is_empty() {
            p["texts"] = json!(st.texts);
        }
        if st.is_text {
            p["text"] = json!(st.text);
            p["font"] = json!(st.font);
            p["postscript"] = json!(st.postscript);
            // A changed installed font goes along; an unchanged one stays
            // as it is, also when this machine lacks it.
            if st.local_font != st.orig_local_font {
                p["local_font"] = json!(st.local_font);
            }
            p["font_size"] = json!(st.size);
            p["justify"] = json!(match st.justify {
                Justify::Left => "left",
                Justify::Center => "center",
                Justify::Right => "right",
            });
            p["angle"] = json!(st.angle);
            p["pen_color"] = json!(st.pen);
            p["rigid"] = json!(st.rigid);
            p["special"] = json!(st.special);
            p["hidden"] = json!(st.hidden);
        }
        if st.has_style && !st.is_picture {
            p["line"] = json!(st.line.name());
            p["thickness"] = json!(st.thickness);
            p["style_val"] = json!(st.style_val);
            p["pen_color"] = json!(st.pen);
            p["fill_color"] = json!(st.fill);
            p["area_fill"] = json!(limit_fill(st.area, st.fill));
            p["cap"] = json!(format!("{:?}", st.cap).to_lowercase());
            p["join"] = json!(format!("{:?}", st.join).to_lowercase());
        }
        if st.is_picture {
            p["flipped"] = json!(st.flipped);
            if st.picture_info.as_ref().is_some_and(|i| i.kind == "XBM") {
                p["pen_color"] = json!(st.pen);
            }
        }
        if st.has_arrows {
            p["forward_arrow"] = json!(st.fwd.on);
            p["backward_arrow"] = json!(st.back.on);
            p["forward_arrow_spec"] = st.fwd.spec();
            p["backward_arrow_spec"] = st.back.spec();
        }
        if st.is_arcbox {
            p["radius"] = json!(st.radius);
        }
        if st.is_arc {
            p["pie"] = json!(st.pie);
        }
        match &st.geo {
            Geo::None => {}
            Geo::Corners(c) => p["geometry"] = json!({"points": c}),
            Geo::Points(v) => {
                let mut g = json!({"points": v, "resize": true});
                if st.xspline {
                    g["shapes"] = json!(st.shapes);
                }
                p["geometry"] = g;
            }
            Geo::Compound { nw, se } => p["geometry"] = json!({"points": [nw, se]}),
            Geo::Arc(a) => p["geometry"] = json!({"points": a}),
            Geo::Ellipse {
                center,
                radii,
                circle,
                angle,
            } => {
                let mut g = json!({"points": [center], "radii": [radii[0], if *circle { radii[0] } else { radii[1] }]});
                if !*circle {
                    g["angle"] = json!(angle);
                }
                p["geometry"] = g;
            }
            Geo::Origin(o) => p["geometry"] = json!({"points": [o]}),
        }
        p
    }
}

/// Depths of the leaves of an object (a compound's depths, recursively).
fn leaf_depths(kind: &ObjectKind, out: &mut Vec<i32>) {
    if let ObjectKind::Compound(c) = kind {
        for m in &c.objects {
            match &m.kind {
                ObjectKind::Compound(_) => leaf_depths(&m.kind, out),
                _ => out.push(m.depth()),
            }
        }
    }
}

/// Points typed or pasted as text: pairs of numbers separated by spaces,
/// commas, semicolons or brackets, one point per pair (W10-19). The values
/// are in the panel's units; `scale` Fig units each.
pub fn parse_points(text: &str, scale: f64) -> Result<Vec<[f64; 2]>, String> {
    let mut nums = Vec::new();
    for tok in text.split(|c: char| c.is_whitespace() || ",;()[]".contains(c)) {
        if tok.is_empty() {
            continue;
        }
        let v: f64 = tok.parse().map_err(|_| format!("\"{tok}\" is not a number"))?;
        if !v.is_finite() || (v * scale).abs() > 1.0e7 {
            return Err(format!("{tok} is out of range"));
        }
        nums.push(v * scale);
        if nums.len() > 2 * MAX_TABLE_POINTS {
            return Err("too many points".to_string());
        }
    }
    if nums.is_empty() {
        return Err("no points".to_string());
    }
    if nums.len() % 2 != 0 {
        return Err("a point needs an x and a y".to_string());
    }
    Ok(nums.as_chunks::<2>().0.to_vec())
}

/// Most points the table takes (a pasted list longer than this is refused).
pub const MAX_TABLE_POINTS: usize = 100_000;

/// What a line's one style value v means (1/80 inch; the Fig format keeps
/// one number per object, fig2dev derives the rest, `genps.c` `set_style`).
pub const LINE_STYLE_VALUE_HELP: &str = "A Fig file keeps one number per line, in 1/80 inch; the rest of the pattern follows from it:\n\
    Dashed: dash v, gap v\n\
    Dotted: dot, gap v\n\
    Dash-dotted: dash v, gap v/2, dot, gap v/2\n\
    Dash-double-dotted: dash v, gaps 0.45v, 0.33v, 0.45v between the dots\n\
    Dash-triple-dotted: dash v, gaps 0.4v, 0.3v, 0.3v, 0.4v between the dots\n\
    The attribute panel's Line Style keeps two defaults: the dash length for the dashed styles, the dot gap for Dotted.";

/// Extensions offered when picking a figure: also PDF, SVG and PNG exports
/// with the figure embedded (E16).
pub const FIGURE_EXTS: &[&str] = &[
    "fig", "figz", "xfig", "gz", "Z", "z", "bz2", "xz", "pdf", "svg", "svgz", "png",
];
/// Extensions offered when picking a picture: xfig's picture types
/// (`f_picobj.c`: PDF, GIF, PCX, PPM, TIFF, XBM, JPEG, PNG, XPM; EPS/PS
/// dropped in 1.0), BMP, and compressed files (`.gz`, `.Z`), which the
/// reader unpacks.
pub const PICTURE_EXTS: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "gif", "pcx", "ppm", "pgm", "pbm", "pnm", "tif", "tiff", "xbm", "xpm", "bmp", "gz",
    "Z",
];

/// What a file dialog is for, which decides the folder it opens in (xfig
/// keeps three: `cur_file_dir`, `cur_export_dir`, `cur_browse_dir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirKind {
    /// Open, Save as, Merge, and files read with the figure (plot data).
    Figure,
    /// Export and other files written from the figure (digitized data).
    Export,
    /// Pictures to import or capture.
    Picture,
}

/// The folders the dialogs open in, as xfig's file, export and picture
/// browser panels keep them (`w_dir.c`, `w_export.c`, `w_browse.c`): Open and
/// Save as in the figure's folder; Export in the folder last exported to,
/// which follows the figure's folder until an export goes elsewhere
/// (`update_file_export_dir`); the picture browser in the folder last
/// picked from, else the figure's. A canceled dialog changes nothing (xfig
/// keeps the folder its panel was left in; the system dialog does not tell).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DialogDirs {
    /// The working folder at start-up (`None`: the dialog's own default).
    pub start: Option<std::path::PathBuf>,
    /// The current figure's folder.
    pub file: Option<std::path::PathBuf>,
    /// Where the last export went, when not the figure's folder.
    pub export: Option<std::path::PathBuf>,
    /// The folder of the last picture picked.
    pub picture: Option<std::path::PathBuf>,
}

impl DialogDirs {
    /// The folder a dialog of `kind` opens in, before the existence check.
    pub fn dir(&self, kind: DirKind) -> Option<std::path::PathBuf> {
        let own = match kind {
            DirKind::Figure => None,
            DirKind::Export => self.export.clone(),
            DirKind::Picture => self.picture.clone(),
        };
        own.or_else(|| self.file.clone()).or_else(|| self.start.clone())
    }

    /// A dialog of `kind` answered `path`.
    pub fn chosen(&mut self, kind: DirKind, path: &str) {
        let Some(parent) = std::path::Path::new(path)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map(std::path::Path::to_path_buf)
        else {
            return;
        };
        match kind {
            // The figure's folder comes from its path (`set_dir`).
            DirKind::Figure => {}
            DirKind::Export => {
                let here = self.file.as_ref().or(self.start.as_ref());
                self.export = (here != Some(&parent)).then_some(parent);
            }
            DirKind::Picture => self.picture = Some(parent),
        }
    }
}

/// File pickers. The app uses [`NativeDialogs`]; tests substitute a script.
///
/// The browser has no paths (C2): `is_web` is true there, Open goes through
/// `pick_web` (the answer arrives later in a [`WebInbox`]) and Save and Export
/// through `download` (see `web_io`).
pub trait FileDialogs {
    /// Choose an existing file (`None` when canceled or unavailable).
    fn pick_file(&self, kind: DirKind, what: &str, exts: &[&str]) -> Option<String>;
    /// Choose where to save.
    fn save_file(&self, kind: DirKind, default_name: &str, what: &str, exts: &[&str]) -> Option<String>;
    /// Files are bytes in and downloads out, not paths (the browser).
    fn is_web(&self) -> bool {
        false
    }
    /// Browser: ask for a file; it arrives in `inbox` (not at all when canceled).
    fn pick_web(&self, _what: &str, _exts: &[&str], _inbox: &WebInbox) {}
    /// Browser: give `bytes` to the user as a download named `name`.
    fn download(&self, _name: &str, _bytes: Vec<u8>) -> Result<(), String> {
        Err("downloads are only available in the browser".to_string())
    }
    /// The folder of the current figure, where the next dialog opens
    /// (`None`: the folder RustFig was started in).
    fn set_dir(&self, _dir: Option<std::path::PathBuf>) {}
}

/// The operating system's file dialogs; in the browser the file picker and downloads.
///
/// They open in the folders [`DialogDirs`] keeps; without a figure in the
/// folder RustFig was started in, as xfig's file panel does (`cur_file_dir`
/// is the working directory at start-up).
#[derive(Default)]
pub struct NativeDialogs {
    /// The folders; the start folder is the working folder at start-up, the
    /// home folder when that is the root (an app started from the Finder or
    /// a desktop menu). Unused on the web.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dirs: std::sync::Mutex<DialogDirs>,
}

impl NativeDialogs {
    /// Dialogs that open in the working folder of this process.
    pub fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let start = std::env::current_dir()
            .ok()
            .filter(|d| d.parent().is_some())
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from));
        #[cfg(target_arch = "wasm32")]
        let start = None;
        Self {
            dirs: std::sync::Mutex::new(DialogDirs {
                start,
                ..DialogDirs::default()
            }),
        }
    }

    /// Where the next dialog of `kind` opens: its folder if it still
    /// exists, else the start folder.
    #[cfg(not(target_arch = "wasm32"))]
    fn dir(&self, kind: DirKind) -> Option<std::path::PathBuf> {
        // A poisoned lock only loses the remembered folders.
        let dirs = self.dirs.lock().ok()?.clone();
        dirs.dir(kind).filter(|d| d.is_dir()).or(dirs.start)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn chosen(&self, kind: DirKind, path: Option<String>) -> Option<String> {
        if let (Some(p), Ok(mut d)) = (&path, self.dirs.lock()) {
            d.chosen(kind, p);
        }
        path
    }
}

impl FileDialogs for NativeDialogs {
    fn pick_file(&self, kind: DirKind, what: &str, exts: &[&str]) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dialog = rfd::FileDialog::new().add_filter(what, exts);
            if let Some(d) = self.dir(kind) {
                dialog = dialog.set_directory(d);
            }
            self.chosen(kind, dialog.pick_file().and_then(|p| p.to_str().map(str::to_string)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (kind, what, exts);
            None
        }
    }

    fn save_file(&self, kind: DirKind, default_name: &str, what: &str, exts: &[&str]) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dialog = rfd::FileDialog::new()
                .set_file_name(default_name)
                .add_filter(what, exts);
            if let Some(d) = self.dir(kind) {
                dialog = dialog.set_directory(d);
            }
            self.chosen(kind, dialog.save_file().and_then(|p| p.to_str().map(str::to_string)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (kind, default_name, what, exts);
            None
        }
    }

    fn is_web(&self) -> bool {
        cfg!(target_arch = "wasm32")
    }

    fn set_dir(&self, dir: Option<std::path::PathBuf>) {
        if let Ok(mut d) = self.dirs.lock() {
            d.file = dir;
        }
    }

    fn pick_web(&self, what: &str, exts: &[&str], inbox: &WebInbox) {
        #[cfg(target_arch = "wasm32")]
        {
            let dialog = rfd::AsyncFileDialog::new().add_filter(what, exts);
            let inbox = inbox.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(handle) = dialog.pick_file().await {
                    let bytes = handle.read().await;
                    inbox.push(WebPick {
                        name: handle.file_name(),
                        bytes,
                    });
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (what, exts, inbox);
    }

    fn download(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            crate::web_io::browser_download(name, &bytes)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (name, bytes);
            Err("downloads are only available in the browser".to_string())
        }
    }
}

/// Dialogs whose next answers come from the control channel (`ui.file_answers`, for scripts
/// such as `cargo xtask movie`): each pick or save takes the next path; once they are used up,
/// the dialogs it wraps answer again.
pub struct AnsweredDialogs {
    answers: std::cell::RefCell<std::collections::VecDeque<String>>,
    inner: Box<dyn FileDialogs>,
}

impl AnsweredDialogs {
    pub fn new(inner: Box<dyn FileDialogs>, answers: impl IntoIterator<Item = String>) -> Self {
        AnsweredDialogs {
            answers: std::cell::RefCell::new(answers.into_iter().collect()),
            inner,
        }
    }

    fn next(&self) -> Option<String> {
        self.answers.borrow_mut().pop_front()
    }
}

impl FileDialogs for AnsweredDialogs {
    fn pick_file(&self, kind: DirKind, what: &str, exts: &[&str]) -> Option<String> {
        self.next().or_else(|| self.inner.pick_file(kind, what, exts))
    }
    fn save_file(&self, kind: DirKind, default_name: &str, what: &str, exts: &[&str]) -> Option<String> {
        self.next()
            .or_else(|| self.inner.save_file(kind, default_name, what, exts))
    }
    fn is_web(&self) -> bool {
        self.inner.is_web()
    }
    fn pick_web(&self, what: &str, exts: &[&str], inbox: &WebInbox) {
        self.inner.pick_web(what, exts, inbox);
    }
    fn download(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        self.inner.download(name, bytes)
    }
    fn set_dir(&self, dir: Option<std::path::PathBuf>) {
        self.inner.set_dir(dir);
    }
}

/// A download: name and bytes.
pub type Download = (String, Vec<u8>);

/// A dialog's kind and the folder it opened in.
pub type AskedDir = (DirKind, Option<std::path::PathBuf>);

/// Dialogs that answer from a script, in order (for tests). Cloning shares the
/// script, so a test keeps a handle to read the downloads.
#[derive(Default, Clone)]
pub struct ScriptedDialogs {
    answers: std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<Option<String>>>>,
    web: bool,
    web_picks: std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<WebPick>>>,
    downloads: std::rc::Rc<std::cell::RefCell<Vec<Download>>>,
    /// The folders, kept by the same rules as the app's dialogs.
    dirs: std::rc::Rc<std::cell::RefCell<DialogDirs>>,
    /// The folder each dialog would have opened in, in order.
    asked: std::rc::Rc<std::cell::RefCell<Vec<AskedDir>>>,
}

impl ScriptedDialogs {
    pub fn new(answers: impl IntoIterator<Item = Option<String>>) -> Self {
        ScriptedDialogs {
            answers: std::rc::Rc::new(std::cell::RefCell::new(answers.into_iter().collect())),
            ..Default::default()
        }
    }

    /// The browser: each `pick_web` delivers the next of `picks`; downloads are recorded.
    pub fn web(picks: impl IntoIterator<Item = WebPick>) -> Self {
        ScriptedDialogs {
            web: true,
            web_picks: std::rc::Rc::new(std::cell::RefCell::new(picks.into_iter().collect())),
            ..Default::default()
        }
    }

    /// What was downloaded so far: name and bytes.
    pub fn downloads(&self) -> Vec<Download> {
        self.downloads.borrow().clone()
    }

    /// The folder each dialog so far would have opened in, and its kind.
    pub fn asked_dirs(&self) -> Vec<AskedDir> {
        self.asked.borrow().clone()
    }

    fn next_for(&self, kind: DirKind) -> Option<String> {
        let dir = self.dirs.borrow().dir(kind);
        self.asked.borrow_mut().push((kind, dir));
        let path = self.answers.borrow_mut().pop_front().flatten();
        if let Some(p) = &path {
            self.dirs.borrow_mut().chosen(kind, p);
        }
        path
    }
}

impl FileDialogs for ScriptedDialogs {
    fn pick_file(&self, kind: DirKind, _what: &str, _exts: &[&str]) -> Option<String> {
        self.next_for(kind)
    }
    fn save_file(&self, kind: DirKind, _default_name: &str, _what: &str, _exts: &[&str]) -> Option<String> {
        self.next_for(kind)
    }
    fn set_dir(&self, dir: Option<std::path::PathBuf>) {
        self.dirs.borrow_mut().file = dir;
    }
    fn is_web(&self) -> bool {
        self.web
    }
    fn pick_web(&self, _what: &str, _exts: &[&str], inbox: &WebInbox) {
        if let Some(p) = self.web_picks.borrow_mut().pop_front() {
            inbox.push(p);
        }
    }
    fn download(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        self.downloads.borrow_mut().push((name.to_string(), bytes));
        Ok(())
    }
}

/// Whether a question waits for an answer (Replace file?, Save All/Part,
/// PDF page, unsaved changes, file changed on disk): it takes the keys,
/// Escape being its Cancel, and no shortcut runs meanwhile.
pub(crate) fn question_open(app: &App) -> bool {
    let d = &app.dialogs;
    d.rename_confirm.is_some()
        || d.save_scope.is_some()
        || d.pack_fonts.is_some()
        || d.web_save_as.is_some()
        || d.pdf_page.is_some()
        || app.pending.is_some()
        || app.reload.asking.is_some()
}

/// xfig's Escape: close the panels (Cancel), when no text field has the
/// keyboard (there Escape just leaves the field). Runs before the shortcuts,
/// so an open panel takes Escape from Edit › Select none.
pub(crate) fn escape_closes_panels(app: &mut App, ctx: &egui::Context) {
    if ctx.wants_keyboard_input() || app.engine.is_typing() || app.engine.tool_busy() {
        return;
    }
    // An open pop-up (a number pop-up, a choice grid) takes Escape itself.
    if egui::Popup::is_any_open(ctx) {
        return;
    }
    let d = &mut app.dialogs;
    let any = d.export.open
        || d.print.open
        || d.search.open
        || d.settings_open
        || d.commands_open
        || d.about_open
        || d.help.open
        || d.global_open
        || d.versions_open
        || d.color.open
        || d.edit.is_some()
        || d.figure_comments.is_some()
        || d.spline_point.is_some()
        || d.messages_open
        || d.resources_open
        || app.styles.open
        || app.find.open
        || app.unit_panel_open;
    if any && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        // The edit popup's Escape is Cancel (`e_edit.c`): the object is
        // restored, also after Apply.
        cancel_edit(app);
        let d = &mut app.dialogs;
        d.figure_comments = None;
        d.spline_point = None;
        d.export.open = false;
        d.print.open = false;
        d.search.open = false;
        d.settings_open = false;
        d.commands_open = false;
        d.about_open = false;
        d.help.open = false;
        d.global_open = false;
        d.versions_open = false;
        d.color.open = false;
        d.messages_open = false;
        d.resources_open = false;
        d.resource_edits.clear();
        app.unit_panel_open = false;
        app.styles.open = false;
        // Escape ends Find mode, and the mode closes its window.
        if app.find.open {
            app.run("tool.escape", serde_json::json!({}));
            app.find.open = false;
        }
    }
}

/// Drawings a stopped RustFig left unsaved (A6): restore or discard each.
fn recovery_dialog(app: &mut App, ctx: &egui::Context) {
    if app.recoverable.is_empty() {
        return;
    }
    let mut open = true;
    let mut action: Option<(usize, bool)> = None;
    egui::Window::new("Recover unsaved drawings")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                ui.label(
                    "RustFig stopped without saving these drawings. Restore one to keep working on it, then save it.",
                );
                ui.add_space(4.0);
                egui::Grid::new("recoverable").num_columns(3).show(ui, |ui| {
                    for (i, (_, original)) in app.recoverable.iter().enumerate() {
                        let name = original
                            .as_deref()
                            .and_then(|o| std::path::Path::new(o).file_name())
                            .and_then(|n| n.to_str())
                            .unwrap_or("Untitled");
                        ui.label(name);
                        if ui.button("Restore").clicked() {
                            action = Some((i, true));
                        }
                        if ui.button("Discard").clicked() {
                            action = Some((i, false));
                        }
                        ui.end_row();
                    }
                });
            })
        });
    if let Some((i, restore)) = action {
        if let Some((id, _)) = app.recoverable.get(i).cloned() {
            // A restored drawing gets a tab of its own unless the current figure is blank.
            if restore && !app.engine.is_blank() {
                crate::tabs::new_tab(app);
            }
            let ok = !restore || app.run("file.recover", json!({ "id": id })).is_some();
            if ok {
                // The restored drawing is this instance's now: its own copy is
                // written at once, then the old files go (no moment without one).
                #[cfg(not(target_arch = "wasm32"))]
                if restore {
                    if let Some(a) = &mut app.autosave {
                        a.save_now(&app.engine);
                    }
                }
                app.run("file.discard_recovery", json!({ "id": id }));
                app.recoverable.remove(i);
            }
        }
    }
    if !open {
        // Later: the files stay and are offered again at the next start.
        app.recoverable.clear();
    }
}

/// The drawing the last browser session left unsaved (C3): restore or discard.
fn web_restore_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(saved) = app.web_restorable.clone() else {
        return;
    };
    let mut restore = None;
    egui::Window::new("Restore unsaved drawing")
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| crate::dialog_body(ui, |ui| {
            let name = saved.name.as_deref().unwrap_or("Untitled");
            ui.label(format!(
                "The browser still holds an unsaved copy of {name} from your last visit. Restore it to keep working, then save it."
            ));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Restore").clicked() {
                    restore = Some(true);
                }
                if ui.button("Discard").clicked() {
                    restore = Some(false);
                }
            });
        }));
    let Some(restore) = restore else { return };
    if restore {
        // Its name as it was (none for an untitled drawing), marked unsaved.
        let ok = app
            .run(
                "file.open_data",
                json!({"base64": rustfig_engine::base64(saved.data.as_bytes()), "name": saved.name, "recovered": true}),
            )
            .is_some();
        if !ok {
            // Unreadable: drop it rather than offering it again.
            app.web_restorable = None;
            web_clear_copy(app);
            return;
        }
        app.info("Restored the unsaved drawing");
    } else {
        web_clear_copy(app);
    }
    app.web_restorable = None;
}

/// Remove the browser copy (wasm only; there is none elsewhere).
fn web_clear_copy(_app: &mut App) {
    #[cfg(target_arch = "wasm32")]
    if let Some(w) = &mut _app.web_autosave {
        w.clear();
    }
}

/// File > Saved versions: the versions of the current file kept at each
/// save (W10-14), each restorable as an unsaved drawing.
fn versions_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.versions_open {
        return;
    }
    let list: Vec<(String, u64, u64)> = app
        .engine
        .execute("file.versions", &json!({}))
        .ok()
        .and_then(|v| v.get("versions").and_then(serde_json::Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            Some((
                v.get("id")?.as_str()?.to_string(),
                v.get("time_ms")?.as_u64()?,
                v.get("size")?.as_u64()?,
            ))
        })
        .collect();
    let mut open = true;
    let mut restore: Option<String> = None;
    egui::Window::new("Saved versions")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                if app.engine.path().is_none() {
                    ui.label("Save the drawing first; its older versions are kept from then on.");
                } else if list.is_empty() {
                    ui.label("No older versions of this file are kept yet.");
                } else {
                    ui.label("Restore one to open it as an unsaved drawing; saving writes it over the file.");
                    egui::Grid::new("saved_versions").num_columns(3).show(ui, |ui| {
                        for (id, ms, size) in &list {
                            ui.label(version_time(*ms));
                            ui.label(format!("{} KB", size.div_ceil(1024)));
                            if ui.button("Restore").clicked() {
                                restore = Some(id.clone());
                            }
                            ui.end_row();
                        }
                    });
                }
            })
        });
    if let Some(id) = restore {
        if app.engine.is_modified() {
            app.error("Save or close the current drawing before restoring another");
        } else if app.run("file.restore_version", json!({ "id": id })).is_some() {
            open = false;
        }
    }
    app.dialogs.versions_open = open;
}

/// "2026-10-23 14:05:09" (UTC) for a time in milliseconds since 1970.
fn version_time(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil-from-days (H. Hinnant).
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// `img` shrunk (nearest pixel) so that neither side exceeds `max`.
fn fit_texture(img: egui::ColorImage, max: usize) -> egui::ColorImage {
    let [w, h] = img.size;
    let max = max.max(1);
    if w <= max && h <= max {
        return img;
    }
    let step = w.max(h).div_ceil(max);
    let (nw, nh) = (w.div_ceil(step).max(1), h.div_ceil(step).max(1));
    let mut pixels = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            pixels.push(img.pixels.get((y * step) * w + x * step).copied().unwrap_or_default());
        }
    }
    egui::ColorImage::new([nw, nh], pixels)
}

/// Whether the window titled `title` (its id is the title's) is in front
/// of every other window, as for the keys xfig's panels take.
fn window_in_front(ctx: &egui::Context, title: &str) -> bool {
    ctx.top_layer_id()
        .is_none_or(|l| l == egui::LayerId::new(egui::Order::Middle, egui::Id::new(title)))
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    // Another document (File New, Open, Revert): the panels that edit objects
    // of the previous one close, and found texts are forgotten. Their changes
    // went with the old document's undo history.
    let generation = app.engine.document_generation();
    if generation != app.dialogs.generation {
        app.dialogs.generation = generation;
        app.dialogs.close_document_panels();
    }
    versions_dialog(app, ctx);
    recovery_dialog(app, ctx);
    web_restore_dialog(app, ctx);
    figure_comments_dialog(app, ctx);
    spline_point_dialog(app, ctx);
    resources_dialog(app, ctx);
    edit_dialog(app, ctx);
    export_dialog(app, ctx);
    crate::print_dialog::dialog(app, ctx);
    search_dialog(app, ctx);
    crate::spell_dialog::dialog(app, ctx);
    settings_dialog(app, ctx);
    commands_dialog(app, ctx);
    about_dialog(app, ctx);
    crate::help::help_dialog(app, ctx);
    crate::messages::flush_copy(app, ctx);
    messages_dialog(app, ctx);
    global_dialog(app, ctx);
    crate::color_dialog::dialog(app, ctx);
    crate::styles::show(app, ctx);
    unsaved_dialog(app, ctx);
    pdf_page_dialog(app, ctx);
    rename_dialog(app, ctx);
    save_scope_dialog(app, ctx);
    pack_fonts_dialog(app, ctx);
    web_save_as_dialog(app, ctx);
}

/// Rename the figure's file (`file.rename`): the saved file moves on disk,
/// an unsaved figure just gets the name the next Save uses; with unsaved
/// changes in a saved figure it is saved under the new name. A name another
/// file has asks before replacing it.
pub fn rename_file(app: &mut App, name: &str, overwrite: bool) {
    let save = app.engine.is_modified() && app.engine.path().is_some();
    let params = json!({"name": name, "overwrite": overwrite, "save": save});
    match app.engine.execute("file.rename", &params) {
        Ok(_) => {
            let s = app.engine.status().to_string();
            if !s.is_empty() {
                app.info(s);
                app.engine.set_status("");
            }
        }
        Err(e) if e.code == "exists" => app.dialogs.rename_confirm = Some(name.to_string()),
        Err(e) => app.error(e.message),
    }
}

fn rename_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(name) = app.dialogs.rename_confirm.clone() else {
        return;
    };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("rename_exists")).show(ctx, |ui| {
        ui.heading("Replace file?");
        ui.label(format!("A file named {name:?} already exists. Replace it?"));
        ui.horizontal(|ui| {
            if ui.button("Replace").clicked() {
                choice = Some(true);
            }
            if ui.button("Cancel").clicked() {
                choice = Some(false);
            }
        });
    });
    // Escape is Cancel, as the panels' Escape.
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(false);
    }
    match choice {
        Some(true) => {
            app.dialogs.rename_confirm = None;
            rename_file(app, &name, true);
        }
        Some(false) => app.dialogs.rename_confirm = None,
        None => {}
    }
}

/// xfig's query when saving with a compound open (`do_save`, `w_file.c`;
/// `popup_query` with QUERY_ALLPARTCAN, `w_util.c`): save only the visible
/// part or all of the figure. "Save All" closes the compounds first.
fn save_scope_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(id) = app.dialogs.save_scope else { return };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("save_scope")).show(ctx, |ui| {
        ui.heading("Xfig: Query");
        ui.label("You have opened a compound. You may save just\nthe visible part or all of the figure.");
        ui.horizontal(|ui| {
            if ui.button("Save All").clicked() {
                choice = Some(Some(false));
            }
            if ui.button("Save Part").clicked() {
                choice = Some(Some(true));
            }
            if ui.button("Cancel").clicked() {
                choice = Some(None);
            }
        });
    });
    // Escape is Cancel, as the panels' Escape.
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(None);
    }
    let Some(choice) = choice else { return };
    app.dialogs.save_scope = None;
    let then = app.after_save.take();
    let Some(part) = choice else { return };
    if !part {
        // xfig: `close_all_compounds` before saving.
        if let Err(e) = app.engine.finish_text() {
            app.error(e.message);
        }
        app.run("compound.close_all", json!({}));
    }
    let written = app
        .run(id, json!({ "part": part }))
        .is_some_and(|r| r.get("path").is_some());
    // As xfig's `query_save`: quit (or open, new) once the figure is saved.
    // Save Part leaves the figure unsaved, but the user chose to keep only
    // the part: the action goes on once that file is written.
    if let Some(action) = then {
        if !app.engine.is_modified() || (part && written) {
            app.do_pending(action);
        }
    }
}

/// A packed save asking whether to take in system fonts (V5): the save
/// command and its parameters, and the fonts.
#[derive(Debug, Clone)]
pub struct PackFontsAsk {
    pub id: &'static str,
    pub params: Value,
    pub fonts: Vec<String>,
    pub remember: bool,
}

/// V5: "Pack system fonts?" before a packed save (`docs/fig4.md` section
/// 11). Pack or Don't pack saves, "Remember" turns the setting to Always
/// or Never; Escape cancels the save.
fn pack_fonts_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(ask) = app.dialogs.pack_fonts.as_mut() else {
        return;
    };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("pack_fonts")).show(ctx, |ui| {
        ui.heading("Pack system fonts?");
        ui.label("The figure uses system fonts that it does not carry yet:");
        for f in &ask.fonts {
            ui.label(format!("    {f}"));
        }
        ui.label("Packed, they draw the same on computers without them.");
        ui.checkbox(&mut ask.remember, "Remember");
        ui.horizontal(|ui| {
            if ui.button("Pack").clicked() {
                choice = Some(Some(true));
            }
            if ui.button("Don't pack").clicked() {
                choice = Some(Some(false));
            }
        });
    });
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(None);
    }
    let Some(choice) = choice else { return };
    let Some(ask) = app.dialogs.pack_fonts.take() else {
        return;
    };
    let then = app.after_save.take();
    let Some(pack) = choice else { return };
    if ask.remember {
        let v = if pack { "always" } else { "never" };
        app.run("prefs.set", json!({ "resource": "pack_fonts", "value": v }));
    }
    let mut params = ask.params;
    params["pack_fonts"] = json!(pack);
    app.run(ask.id, params);
    if let Some(action) = then {
        if !app.engine.is_modified() {
            app.do_pending(action);
        }
    }
}

/// The browser's Save As (V5): a name and the choice of a packed figure.
#[derive(Debug, Clone, Default)]
pub struct WebSaveAs {
    pub name: String,
    pub packed: bool,
}

impl WebSaveAs {
    /// For the figure's download name (`figure.fig` for a new one).
    pub fn new(name: &str) -> Self {
        let packed = name.to_ascii_lowercase().ends_with(".figz");
        WebSaveAs {
            name: name.to_string(),
            packed,
        }
    }

    /// The name to download: `.figz` when packed, `.fig` (or the compressed
    /// `.fig.gz` and the like typed) when not; a name without a stem is
    /// `figure`.
    pub fn file_name(&self) -> String {
        let name = self.name.trim();
        let lower = name.to_ascii_lowercase();
        let stem = if lower.ends_with(".figz") {
            name.get(..name.len() - 5).unwrap_or(name)
        } else if lower.ends_with(".fig") {
            name.get(..name.len() - 4).unwrap_or(name)
        } else if !self.packed && is_compressed_fig(&lower) {
            return name.to_string();
        } else {
            name
        };
        let stem = if stem.is_empty() { "figure" } else { stem };
        format!("{stem}.{}", if self.packed { "figz" } else { "fig" })
    }
}

/// `x.fig.gz`, `.fig.bz2`, `.fig.xz`, `.fig.z`: a compressed plain figure.
fn is_compressed_fig(lower: &str) -> bool {
    [".fig.gz", ".fig.bz2", ".fig.xz", ".fig.z"]
        .iter()
        .any(|e| lower.ends_with(e) && lower.len() > e.len())
}

/// V5: File > Save As in the browser: the download's name and "Packed"
/// (pictures and fonts in the one `.figz` file). Download saves, Escape or
/// Cancel does not.
fn web_save_as_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(ask) = app.dialogs.web_save_as.as_mut() else {
        return;
    };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("web_save_as")).show(ctx, |ui| {
        ui.heading("Save As");
        ui.horizontal(|ui| {
            ui.label("Name:");
            let r = ui.text_edit_singleline(&mut ask.name);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                choice = Some(true);
            }
        });
        let was = ask.packed;
        ui.checkbox(&mut ask.packed, "Packed (.figz): pictures and fonts in the one file");
        if ask.packed != was {
            ask.name = ask.file_name();
        }
        ui.horizontal(|ui| {
            if ui.button("Download").clicked() {
                choice = Some(true);
            }
            if ui.button("Cancel").clicked() {
                choice = Some(false);
            }
        });
    });
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(false);
    }
    let Some(save) = choice else { return };
    let Some(ask) = app.dialogs.web_save_as.take() else {
        return;
    };
    if save {
        crate::web_io::save_as(app, &ask.file_name());
    }
}

/// The values of xfig's Global settings panel while it is open: Ok applies
/// them, Cancel (or closing the window) discards them (`show_global_settings`,
/// `w_cmdpanel.c`).
#[derive(Clone, PartialEq)]
struct GlobalDraft {
    autorefresh: bool,
    track_mouse: bool,
    page_borders: bool,
    depth_manager: bool,
    balloons: bool,
    balloon_delay: i64,
    lengths: bool,
    vertex_numbers: bool,
    crosshair: bool,
    negative_coords: bool,
    axis_lines: bool,
    freehand: i64,
    recent: i64,
    save_versions: i64,
    suggest_pack_kb: i64,
    /// V20: `reopen_figures`, `recovery_delay` (seconds, 0: none), `save_packed`.
    reopen_figures: bool,
    /// V20: `check_updates` (off by default).
    check_updates: bool,
    recovery_delay: i64,
    save_packed: bool,
    /// `pack_fonts`: `ask`, `always` or `never` (V5).
    pack_fonts: String,
    /// `bar_position`: `bottom` or `top` (V15).
    bar_position: String,
    /// `system_fonts`: 0, 1 or 2 ([`rustfig_engine::system_fonts_level`]).
    system_fonts: i64,
    image_editor: String,
    spell: String,
    /// Defaults was pressed: Ok also puts RustFig's look rows (keyboard
    /// shortcuts, button style, theme, UI scale) back to their defaults.
    reset_look: bool,
    /// The section shown (without a search) and the search text.
    section: Section,
    filter: String,
    /// The Advanced tab's texts by resource name (W10-25).
    adv: std::collections::BTreeMap<&'static str, String>,
}

impl GlobalDraft {
    /// Every row back at xfig's default (RustFig's own for its look rows),
    /// in this pending state only: Ok applies it, Cancel discards it.
    fn reset_to_defaults(&mut self) {
        use rustfig_engine::prefs::resource;
        let on = |n: &str| resource(n).is_some_and(|r| r.default == "true");
        let num = |n: &str| resource(n).and_then(|r| r.default.parse::<i64>().ok()).unwrap_or(0);
        let text = |n: &str| resource(n).map_or(String::new(), |r| r.default.to_string());
        self.autorefresh = on("autorefresh");
        self.track_mouse = on("trackCursor");
        self.page_borders = on("showpageborder");
        self.depth_manager = on("showdepthmanager");
        self.balloons = on("showballoons");
        self.balloon_delay = num("balloon_delay");
        self.lengths = on("showlengths");
        self.vertex_numbers = on("shownums");
        self.crosshair = on("crosshair");
        self.negative_coords = on("allownegcoords");
        self.axis_lines = on("showaxislines");
        self.freehand = num("freehand_resolution");
        self.recent = num("max_recent_files");
        self.save_versions = num("save_versions");
        self.suggest_pack_kb = num("suggest_pack_kb");
        self.reopen_figures = on("reopen_figures");
        self.check_updates = on("check_updates");
        self.recovery_delay = num("recovery_delay");
        self.save_packed = on("save_packed");
        self.pack_fonts = text("pack_fonts");
        self.bar_position = text("bar_position");
        self.system_fonts = num("system_fonts");
        self.image_editor = text("image_editor");
        self.spell = text("spellcheckcommand");
        for r in rustfig_engine::prefs::RESOURCES.iter().filter(|r| r.in_ui()) {
            // An empty field means xfig's default.
            let v = if r.kind == rustfig_engine::prefs::Kind::Bool {
                r.default.to_string()
            } else {
                String::new()
            };
            self.adv.insert(r.name, v);
        }
        self.reset_look = true;
    }

    fn of(app: &App) -> GlobalDraft {
        let e = &app.engine;
        let int = |name: &str, default: i64| e.prefs.int(name).unwrap_or(default);
        let text = |name: &str, default: &str| e.prefs.str(name).unwrap_or_else(|| default.to_string());
        GlobalDraft {
            autorefresh: app.reload.on,
            track_mouse: e.track_mouse(),
            page_borders: e.show_page_border,
            depth_manager: app.show_depths,
            balloons: app.show_balloons,
            balloon_delay: int("balloon_delay", 500),
            lengths: e.show_lengths,
            vertex_numbers: e.show_vertex_numbers(),
            crosshair: e.crosshair,
            negative_coords: e.allow_negative_coords(),
            axis_lines: e.show_axis_lines(),
            freehand: int("freehand_resolution", 25),
            recent: i64::try_from(e.prefs.recent_max()).unwrap_or(9),
            save_versions: int("save_versions", 5),
            suggest_pack_kb: int("suggest_pack_kb", 1000),
            reopen_figures: e.prefs.bool("reopen_figures").unwrap_or(true),
            check_updates: e.prefs.bool("check_updates").unwrap_or(false),
            recovery_delay: int("recovery_delay", 3),
            save_packed: e.prefs.bool("save_packed").unwrap_or(false),
            pack_fonts: text("pack_fonts", "ask"),
            bar_position: text("bar_position", "bottom"),
            system_fonts: int("system_fonts", 0),
            image_editor: text("image_editor", rustfig_engine::prefs::SYSTEM_OPEN),
            spell: text("spellcheckcommand", "aspell list < %f"),
            reset_look: false,
            section: Section::General,
            filter: String::new(),
            adv: rustfig_engine::prefs::RESOURCES
                .iter()
                .filter(|r| r.in_ui())
                .map(|r| (r.name, resource_text(e, r)))
                .collect(),
        }
    }
}

/// The sections of the Settings window (V20, decided 2026-12-25), in its
/// order on the left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    General,
    NewFigures,
    Window,
    Drawing,
    Mouse,
    Keys,
    LatexFonts,
    Files,
}

impl Section {
    const ALL: [Section; 8] = [
        Section::General,
        Section::NewFigures,
        Section::Window,
        Section::Drawing,
        Section::Mouse,
        Section::Keys,
        Section::LatexFonts,
        Section::Files,
    ];

    fn name(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::NewFigures => "New figures",
            Section::Window => "Window",
            Section::Drawing => "Drawing",
            Section::Mouse => "Mouse and trackpad",
            Section::Keys => "Keys",
            Section::LatexFonts => "LaTeX and fonts",
            Section::Files => "Files",
        }
    }
}

/// Every row of the Settings window: its section, its label, its one-line
/// explanation and the extra words the search also looks at (xfig's
/// resource names and options, synonyms).
const SETTING_ROWS: &[(Section, &str, &str, &str)] = &[
    (
        Section::General,
        "Theme",
        "Light, dark, or as the system is set",
        "light dark system color",
    ),
    (
        Section::General,
        "UI scale",
        "The size of the whole interface",
        "zoom size scale",
    ),
    (
        Section::General,
        "Recently used files",
        "How many figures File \u{203a} Open recent lists (0 to 9)",
        "max_recent_files recent open",
    ),
    (
        Section::General,
        "Reopen last figures",
        "At start, the saved figures open at the last quit come back as tabs",
        "reopen_figures restore session tabs start",
    ),
    (
        Section::General,
        "Check for updates",
        "At start, ask GitHub whether a newer RustFig is out (nothing about you is sent)",
        "check_updates update version release new network",
    ),
    (
        Section::General,
        "Show info balloons",
        "Tooltips over buttons and fields",
        "showballoons -showballoons tooltips",
    ),
    (
        Section::General,
        "Balloon delay (ms)",
        "How long the pointer rests before a tooltip shows",
        "balloon_delay -balloon_delay",
    ),
    (
        Section::General,
        "Autorefresh figure",
        "Reload the figure when its file changes on disk",
        "autorefresh -autorefresh",
    ),
    (
        Section::NewFigures,
        "Units and page",
        "The units, paper and orientation new figures start with",
        "inches metric paper orientation units page new drawings",
    ),
    (
        Section::NewFigures,
        "Use current attributes as defaults",
        "The bar's values become the values new objects start with",
        "start startfontsize startlinewidth startfillstyle defaults attributes",
    ),
    (
        Section::NewFigures,
        "Your colors",
        "Colors offered in every figure's color pop-up",
        "colors user palette",
    ),
    (
        Section::Window,
        "Attribute bar",
        "Below the canvas or above it",
        "bar_position bottom top attributes indicator",
    ),
    (
        Section::Window,
        "Show page borders",
        "The paper's edge on the canvas",
        "showpageborder -showpageborder",
    ),
    (
        Section::Window,
        "Show depth manager",
        "The Depths tab in the side panel",
        "showdepthmanager -showdepthmanager",
    ),
    (
        Section::Window,
        "Track mouse in rulers",
        "Marks on the rulers follow the pointer",
        "trackCursor -track -notrack",
    ),
    (
        Section::Window,
        "Show line lengths",
        "Lengths and angles while you draw",
        "showlengths -showlengths",
    ),
    (
        Section::Window,
        "Show vertex numbers",
        "Numbers at the points of lines and splines",
        "shownums -shownums",
    ),
    (
        Section::Window,
        "Show crosshair",
        "Lines through the pointer across the canvas",
        "crosshair -crosshair",
    ),
    (
        Section::Window,
        "Draw axis lines",
        "Lines through the figure's origin",
        "showaxislines -showaxislines",
    ),
    (
        Section::Drawing,
        "Freehand drawing resolution",
        "How far apart the points a freehand stroke keeps are (Fig units)",
        "freehand_resolution -freehand_resolution",
    ),
    (
        Section::Drawing,
        "Allow negative coordinates",
        "Points left of and above the origin",
        "allownegcoords -allownegcoords coords",
    ),
    (
        Section::Mouse,
        "Middle button",
        "The modifier whose + click acts as the middle button",
        "mouse trackpad modifier alt option click middle emulate three buttons",
    ),
    (
        Section::Mouse,
        "Right button",
        "The modifier whose + left click acts as the right button",
        "mouse trackpad modifier control ctrl cmd command click right secondary",
    ),
    (
        Section::Keys,
        "Preset",
        "Every key back to RustFig's, or RustFig's with xfig's keys added",
        "keys preset xfig rustfig keymap shortcuts",
    ),
    (
        Section::Keys,
        "xfig keyboard shortcuts in menus",
        "xfig's Meta keys (Alt, macOS Option) and Ctrl mode keys",
        "keys meta ctrl xfig shortcuts",
    ),
    (
        Section::Keys,
        "Keyboard shortcuts",
        "Click a key to press a new one; keys two commands share are marked",
        "keys shortcuts keymap bind rebind accelerator conflict",
    ),
    (
        Section::LatexFonts,
        "LaTeX text",
        "The TeX program and the preamble new figures start with",
        "tex latex preamble typeset program",
    ),
    (
        Section::LatexFonts,
        "System fonts offered",
        "Which installed fonts the font chooser offers",
        "system_fonts installed local embed embedding fsType outlines",
    ),
    (
        Section::Files,
        "Saved versions kept",
        "Older versions of a file kept at each save (0: none)",
        "save_versions -save_versions backup",
    ),
    (
        Section::Files,
        "Save new figures packed (.figz)",
        "Save As offers figure.figz instead of figure.fig",
        "save_packed figz packed zip default format",
    ),
    (
        Section::Files,
        "Recovery copy after (s)",
        "Seconds after a change until an unsaved figure is copied for recovery after a crash; 0: no copies",
        "recovery_delay autosave crash copy backup",
    ),
    (
        Section::Files,
        "Suggest packing past (kB)",
        "A larger plain .fig suggests saving it packed (.figz); 0: never",
        "suggest_pack_kb figz packed zip size",
    ),
    (
        Section::Files,
        "Pack system fonts into packed figures",
        "So a packed figure looks the same without the fonts installed",
        "pack_fonts figz packed fonts embed",
    ),
    (
        Section::Files,
        "Image editor",
        "The program that edits pictures; %f stands for the file",
        "image_editor -image_editor program",
    ),
    (
        Section::Files,
        "Spell checker",
        "The command that lists misspelled words; %f stands for the file",
        "spellcheckcommand -spellcheckcommand program",
    ),
];

/// Does a row with this label and these extra words match the (lower case,
/// trimmed) search? An empty search matches every row.
fn filter_matches(filter: &str, label: &str, keys: &str) -> bool {
    filter.is_empty() || label.to_lowercase().contains(filter) || keys.to_lowercase().contains(filter)
}

/// The rows Settings shows for `filter` (case-insensitive; label, words of
/// the explanation, resource name or command-line option): section name and
/// row label, in the order of the window. An empty filter lists every row.
pub fn global_settings_matches(filter: &str) -> Vec<(&'static str, String)> {
    let f = filter.trim().to_lowercase();
    SETTING_ROWS
        .iter()
        .filter(|r| filter_matches(&f, r.1, &format!("{} {}", r.2, r.3)))
        .map(|r| (r.0.name(), r.1.to_string()))
        .collect()
}

/// The width of a row's label column.
const SETTING_LABEL_W: f32 = 300.0;

/// One row: the label (or a check box carrying it) with its explanation
/// under it, the control, and Reset at the right end while the value is not
/// the default. Returns whether Reset was clicked.
fn pref_row(
    ui: &mut egui::Ui,
    label: &str,
    help: &str,
    changed: bool,
    left: impl FnOnce(&mut egui::Ui),
    control: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut reset = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(SETTING_LABEL_W);
            left(ui);
            ui.label(egui::RichText::new(help).small().weak());
        });
        control(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if changed {
                let r = ui
                    .small_button("Reset")
                    .on_hover_text(format!("{label} back to its default"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Reset {label}")));
                reset = r.clicked();
            }
        });
    });
    ui.add_space(4.0);
    reset
}

/// The default of every row of the window (the look rows are not in the
/// draft: their defaults are in [`reset_look`]).
fn defaults_of(d: &GlobalDraft) -> GlobalDraft {
    let mut x = d.clone();
    x.reset_to_defaults();
    x.reset_look = false;
    x
}

/// RustFig's look back at its defaults: the system's keys (decided
/// 2026-11-01), the system's theme, 100 %.
fn reset_look_row(app: &mut App, label: &str) {
    match label {
        "Theme" => {
            app.run("app.theme", json!({ "theme": "system" }));
        }
        "UI scale" => {
            app.run("app.ui_scale", json!({ "percent": 100 }));
        }
        "Keyboard shortcuts" => {
            app.run("app.bind_key", json!({ "reset_all": true }));
        }
        "Middle button" | "Right button" => {
            let def = crate::input::ClickMap::default();
            let (key, keys) = if label == "Middle button" {
                ("middle", def.middle)
            } else {
                ("right", def.right)
            };
            app.run("app.click_modifiers", json!({ key: keys.names() }));
        }
        "xfig keyboard shortcuts in menus" if app.xfig_keys => {
            app.run("app.toggle_xfig_keys", json!({}));
        }
        _ => {}
    }
}

/// The new-figure rows' resources (Units and page).
const NEW_FIGURE_RESOURCES: [&str; 3] = ["inches", "paper_size", "landscape"];

/// Row `label` back to its default in the draft (or at once, for the look
/// rows).
fn reset_row(app: &mut App, d: &mut GlobalDraft, def: &GlobalDraft, label: &str) {
    match label {
        "Recently used files" => d.recent = def.recent,
        "Show info balloons" => d.balloons = def.balloons,
        "Balloon delay (ms)" => d.balloon_delay = def.balloon_delay,
        "Autorefresh figure" => d.autorefresh = def.autorefresh,
        "Units and page" => {
            for n in NEW_FIGURE_RESOURCES {
                d.adv.insert(n, def.adv.get(n).cloned().unwrap_or_default());
            }
        }
        "Attribute bar" => d.bar_position = def.bar_position.clone(),
        "Show page borders" => d.page_borders = def.page_borders,
        "Show depth manager" => d.depth_manager = def.depth_manager,
        "Track mouse in rulers" => d.track_mouse = def.track_mouse,
        "Show line lengths" => d.lengths = def.lengths,
        "Show vertex numbers" => d.vertex_numbers = def.vertex_numbers,
        "Show crosshair" => d.crosshair = def.crosshair,
        "Draw axis lines" => d.axis_lines = def.axis_lines,
        "Freehand drawing resolution" => d.freehand = def.freehand,
        "Allow negative coordinates" => d.negative_coords = def.negative_coords,
        "System fonts offered" => d.system_fonts = def.system_fonts,
        "Saved versions kept" => d.save_versions = def.save_versions,
        "Suggest packing past (kB)" => d.suggest_pack_kb = def.suggest_pack_kb,
        "Reopen last figures" => d.reopen_figures = def.reopen_figures,
        "Check for updates" => d.check_updates = def.check_updates,
        "Recovery copy after (s)" => d.recovery_delay = def.recovery_delay,
        "Save new figures packed (.figz)" => d.save_packed = def.save_packed,
        "Pack system fonts into packed figures" => d.pack_fonts = def.pack_fonts.clone(),
        "Image editor" => d.image_editor = def.image_editor.clone(),
        "Spell checker" => d.spell = def.spell.clone(),
        other => reset_look_row(app, other),
    }
}

/// Whether row `label` differs from its default.
fn row_changed(app: &App, d: &GlobalDraft, def: &GlobalDraft, label: &str) -> bool {
    match label {
        "Theme" => app.theme != "system",
        "UI scale" => (app.ui_scale - 1.0).abs() > 1e-3,
        "Recently used files" => d.recent != def.recent,
        "Show info balloons" => d.balloons != def.balloons,
        "Balloon delay (ms)" => d.balloon_delay != def.balloon_delay,
        "Autorefresh figure" => d.autorefresh != def.autorefresh,
        "Units and page" => NEW_FIGURE_RESOURCES
            .iter()
            .any(|n| d.adv.get(n).map(|v| v.trim()).unwrap_or("") != def.adv.get(n).map(|v| v.trim()).unwrap_or("")),
        "Attribute bar" => !d.bar_position.eq_ignore_ascii_case(&def.bar_position),
        "Show page borders" => d.page_borders != def.page_borders,
        "Show depth manager" => d.depth_manager != def.depth_manager,
        "Track mouse in rulers" => d.track_mouse != def.track_mouse,
        "Show line lengths" => d.lengths != def.lengths,
        "Show vertex numbers" => d.vertex_numbers != def.vertex_numbers,
        "Show crosshair" => d.crosshair != def.crosshair,
        "Draw axis lines" => d.axis_lines != def.axis_lines,
        "Freehand drawing resolution" => d.freehand != def.freehand,
        "Allow negative coordinates" => d.negative_coords != def.negative_coords,
        "xfig keyboard shortcuts in menus" => app.xfig_keys,
        "Keyboard shortcuts" => !crate::keymap::changes().is_empty(),
        "Middle button" => app.click_map.middle.is_some(),
        "Right button" => app.click_map.right.is_some(),
        "System fonts offered" => d.system_fonts != def.system_fonts,
        "Saved versions kept" => d.save_versions != def.save_versions,
        "Suggest packing past (kB)" => d.suggest_pack_kb != def.suggest_pack_kb,
        "Reopen last figures" => d.reopen_figures != def.reopen_figures,
        "Check for updates" => d.check_updates != def.check_updates,
        "Recovery copy after (s)" => d.recovery_delay != def.recovery_delay,
        "Save new figures packed (.figz)" => d.save_packed != def.save_packed,
        "Pack system fonts into packed figures" => !d.pack_fonts.eq_ignore_ascii_case(&def.pack_fonts),
        "Image editor" => d.image_editor.trim() != def.image_editor.trim(),
        "Spell checker" => d.spell.trim() != def.spell.trim(),
        _ => false,
    }
}

/// A row's check box carrying its label.
fn check_box<'a>(slot: &'a mut bool, label: &'static str) -> impl FnOnce(&mut egui::Ui) + 'a {
    move |ui: &mut egui::Ui| {
        ui.checkbox(slot, label);
    }
}

/// Settings › Keys: every command with its key; a click on the key waits
/// for the next key press (Escape cancels), × takes the key away, Reset
/// gives the command its own key back; a key another command has too is
/// marked with those commands.
fn key_list(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.keys_filter)
                .hint_text("Search commands or keys")
                .desired_width(220.0),
        )
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search keys"));
        ui.checkbox(&mut app.keys_only_conflicts, "Only shared keys");
    });
    let f = app.keys_filter.trim().to_lowercase();
    let label_of = |id: &str| -> &'static str {
        rustfig_engine::cmd::find(id)
            .map(|c| c.label)
            .or_else(|| menus::find_ui(id).map(|c| c.label))
            .unwrap_or("?")
    };
    let rows: Vec<(&'static str, &'static str, Vec<&'static str>)> = crate::keymap::all()
        .into_iter()
        .map(|(id, key)| (id, key, crate::keymap::conflicts_of(id)))
        .filter(|(id, key, shared)| {
            (!app.keys_only_conflicts || !shared.is_empty())
                && (f.is_empty()
                    || id.contains(&f)
                    || label_of(id).to_lowercase().contains(&f)
                    || menus::display_shortcut(key).to_lowercase().contains(&f))
        })
        .collect();
    egui::ScrollArea::vertical()
        .id_salt("key_list_scroll")
        .max_height(320.0)
        .show(ui, |ui| {
            egui::Grid::new("key_list_grid")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    for (id, key, shared) in rows {
                        let name = label_of(id);
                        ui.label(name).on_hover_text(id);
                        let waiting = app.key_capture == Some(id);
                        let text = if waiting {
                            "Press a key\u{2026}".to_string()
                        } else if key.is_empty() {
                            "\u{2014}".to_string()
                        } else {
                            menus::display_shortcut(key)
                        };
                        let r = ui
                            .add(
                                egui::Button::new(text)
                                    .selected(waiting)
                                    .min_size(egui::vec2(110.0, 0.0)),
                            )
                            .on_hover_text("Click, then press the new key (Escape cancels)");
                        r.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Key of {name}"))
                        });
                        if r.clicked() {
                            app.key_capture = Some(id);
                        }
                        ui.horizontal(|ui| {
                            if !key.is_empty() {
                                let x = ui.small_button("\u{00d7}").on_hover_text("No key");
                                x.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("No key for {name}"),
                                    )
                                });
                                if x.clicked() {
                                    app.run("app.bind_key", json!({ "id": id, "key": "" }));
                                }
                            }
                            if crate::keymap::is_changed(id) {
                                let b = ui.small_button("Reset").on_hover_text("Its own key back");
                                b.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("Reset key of {name}"),
                                    )
                                });
                                if b.clicked() {
                                    app.run("app.bind_key", json!({ "id": id, "key": null }));
                                }
                            }
                        });
                        if shared.is_empty() {
                            ui.label("");
                        } else {
                            let others: Vec<&str> = shared.iter().map(|o| label_of(o)).collect();
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                format!("\u{26a0} also {}", others.join(", ")),
                            )
                            .on_hover_text("These commands have the same key; the first in the list runs");
                        }
                        ui.end_row();
                    }
                });
        });
}

/// The check boxes of one button's modifiers (Settings › Mouse and
/// trackpad): the system's names, Cmd on macOS only; a modifier on for both
/// buttons is marked (the middle button gets it).
fn click_modifier_boxes(
    ui: &mut egui::Ui,
    keys: &mut crate::input::ModKeys,
    conflicts: crate::input::ModKeys,
    middle: bool,
) {
    let mac = crate::platform::is_mac();
    let rows: [(&mut bool, bool, &str, bool); 3] = [
        (&mut keys.alt, conflicts.alt, if mac { "Option" } else { "Alt" }, true),
        (
            &mut keys.ctrl,
            conflicts.ctrl,
            if mac { "Control" } else { "Ctrl" },
            true,
        ),
        (&mut keys.cmd, conflicts.cmd, "Command", mac),
    ];
    let mut clash = false;
    for (slot, conflict, name, shown) in rows {
        if !shown {
            continue;
        }
        let button = if middle { "Middle" } else { "Right" };
        let r = ui.checkbox(slot, name);
        r.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                true,
                *slot,
                format!("{button} button: {name}"),
            )
        });
        clash |= conflict;
    }
    if clash {
        let text = if middle {
            "Also on for the right button: the middle one wins"
        } else {
            "Also on for the middle button, which wins"
        };
        ui.colored_label(ui.visuals().warn_fg_color, "\u{26a0}")
            .on_hover_text(text);
    }
}

/// The rows of `section` that match `filter`.
fn settings_rows(app: &mut App, ui: &mut egui::Ui, d: &mut GlobalDraft, section: Section, filter: &str) {
    let def = defaults_of(d);
    for (_, label, help, keys) in SETTING_ROWS.iter().filter(|r| r.0 == section) {
        if !filter_matches(filter, label, &format!("{help} {keys}")) {
            continue;
        }
        let changed = row_changed(app, d, &def, label);
        let check = |slot| check_box(slot, label);
        let text = |label: &'static str| {
            move |ui: &mut egui::Ui| {
                ui.label(label);
            }
        };
        let reset = match *label {
            "Theme" => pref_row(ui, label, help, changed, text(label), |ui| {
                for (t, l) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
                    if ui.radio(app.theme == t, l).clicked() {
                        app.run("app.theme", json!({ "theme": t }));
                    }
                }
            }),
            "UI scale" => pref_row(ui, label, help, changed, text(label), |ui| {
                let mut pct = (app.ui_scale * 100.0).round();
                let r = ui.add(egui::Slider::new(&mut pct, 75.0..=200.0).suffix(" %").step_by(5.0));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, "UI scale"));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    app.run("app.ui_scale", json!({ "percent": pct }));
                }
            }),
            "Recently used files"
            | "Balloon delay (ms)"
            | "Freehand drawing resolution"
            | "Saved versions kept"
            | "Recovery copy after (s)"
            | "Suggest packing past (kB)" => {
                let (slot, range) = match *label {
                    "Recovery copy after (s)" => (&mut d.recovery_delay, 0..=3600),
                    "Recently used files" => (&mut d.recent, 0..=9),
                    "Balloon delay (ms)" => (&mut d.balloon_delay, 0..=100_000),
                    "Freehand drawing resolution" => (&mut d.freehand, 1..=10_000),
                    "Saved versions kept" => (&mut d.save_versions, 0..=50),
                    _ => (&mut d.suggest_pack_kb, 0..=1_000_000),
                };
                pref_row(ui, label, help, changed, text(label), |ui| {
                    ui.add(egui::DragValue::new(slot).range(range))
                        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, *label));
                })
            }
            "Show info balloons" => pref_row(ui, label, help, changed, check(&mut d.balloons), |_| {}),
            "Reopen last figures" => pref_row(ui, label, help, changed, check(&mut d.reopen_figures), |_| {}),
            "Check for updates" => pref_row(ui, label, help, changed, check(&mut d.check_updates), |_| {}),
            "Save new figures packed (.figz)" => pref_row(ui, label, help, changed, check(&mut d.save_packed), |_| {}),
            "Autorefresh figure" => pref_row(ui, label, help, changed, check(&mut d.autorefresh), |_| {}),
            "Show page borders" => pref_row(ui, label, help, changed, check(&mut d.page_borders), |_| {}),
            "Show depth manager" => pref_row(ui, label, help, changed, check(&mut d.depth_manager), |_| {}),
            "Track mouse in rulers" => pref_row(ui, label, help, changed, check(&mut d.track_mouse), |_| {}),
            "Show line lengths" => pref_row(ui, label, help, changed, check(&mut d.lengths), |_| {}),
            "Show vertex numbers" => pref_row(ui, label, help, changed, check(&mut d.vertex_numbers), |_| {}),
            "Show crosshair" => pref_row(ui, label, help, changed, check(&mut d.crosshair), |_| {}),
            "Draw axis lines" => pref_row(ui, label, help, changed, check(&mut d.axis_lines), |_| {}),
            "Allow negative coordinates" => pref_row(ui, label, help, changed, check(&mut d.negative_coords), |_| {}),
            "xfig keyboard shortcuts in menus" => {
                let mut keys = app.xfig_keys;
                let r = pref_row(
                    ui,
                    label,
                    help,
                    changed,
                    |ui| {
                        ui.checkbox(&mut keys, *label);
                    },
                    |_| {},
                );
                if keys != app.xfig_keys {
                    app.run("app.toggle_xfig_keys", json!({}));
                }
                r
            }
            "Preset" => pref_row(ui, label, help, false, text(label), |ui| {
                for (preset, name) in [("rustfig", "RustFig"), ("xfig", "xfig-like")] {
                    if ui
                        .button(name)
                        .on_hover_text(if preset == "xfig" {
                            "Every key back to RustFig's, and xfig's Meta and Ctrl keys on"
                        } else {
                            "Every key back to RustFig's, xfig's keys off"
                        })
                        .clicked()
                    {
                        app.run("app.key_preset", json!({ "preset": preset }));
                    }
                }
            }),
            "Keyboard shortcuts" => {
                let r = pref_row(ui, label, help, changed, text(label), |_| {});
                ui.indent("key_list", |ui| key_list(app, ui));
                ui.add_space(4.0);
                r
            }
            "Middle button" | "Right button" => {
                let middle = *label == "Middle button";
                let map = app.click_map.map();
                let mut keys = if middle { map.middle } else { map.right };
                let conflicts = map.conflicts();
                let r = pref_row(ui, label, help, changed, text(label), |ui| {
                    click_modifier_boxes(ui, &mut keys, conflicts, middle);
                });
                let now = if middle { map.middle } else { map.right };
                if keys != now {
                    let key = if middle { "middle" } else { "right" };
                    app.run("app.click_modifiers", json!({ key: keys.names() }));
                }
                r
            }
            "Attribute bar" => pref_row(ui, label, help, changed, text(label), |ui| {
                for (v, l) in [("bottom", "Bottom"), ("top", "Top")] {
                    let on = d.bar_position.eq_ignore_ascii_case(v)
                        || (v == "bottom" && !d.bar_position.eq_ignore_ascii_case("top"));
                    if ui.radio(on, l).clicked() {
                        d.bar_position = v.to_string();
                    }
                }
            }),
            "Units and page" => {
                let r = pref_row(ui, label, help, changed, text(label), |_| {});
                ui.indent("new_figure_page", |ui| new_drawing_settings(app, ui, d));
                ui.add_space(4.0);
                r
            }
            "Use current attributes as defaults" => pref_row(ui, label, help, false, text(label), |ui| {
                if ui
                    .button("Use now")
                    .on_hover_text("The bar's values become the start values (startfontsize, startlinewidth, …)")
                    .clicked()
                {
                    app.run("prefs.use_current_attributes", json!({}));
                }
            }),
            "Your colors" => {
                let r = pref_row(ui, label, help, false, text(label), |_| {});
                ui.indent("user_colors", |ui| user_colors_editor(app, ui));
                ui.add_space(4.0);
                r
            }
            "LaTeX text" => {
                let r = pref_row(ui, label, help, false, text(label), |_| {});
                ui.indent("latex_settings", |ui| latex_settings(app, ui));
                ui.add_space(4.0);
                r
            }
            "System fonts offered" => pref_row(ui, label, help, changed, text(label), |ui| {
                const CHOICES: [&str; 3] = [
                    "Fonts that can be embedded in part",
                    "\u{2026} and fonts embedded only whole",
                    "All fonts (some drawn as outlines in PDF)",
                ];
                let cur = usize::try_from(d.system_fonts)
                    .ok()
                    .and_then(|i| CHOICES.get(i))
                    .copied()
                    .unwrap_or(CHOICES[0]);
                egui::ComboBox::from_id_salt("system_fonts")
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (i, c) in (0i64..).zip(CHOICES) {
                            ui.selectable_value(&mut d.system_fonts, i, c);
                        }
                    })
                    .response
                    .on_hover_text(
                        "A font's license may forbid a PDF to embed part of it (then the whole font is embedded) or any of it (then PDF draws its text as outlines, which can't be selected); the others are grayed out.",
                    );
            }),
            "Pack system fonts into packed figures" => pref_row(ui, label, help, changed, text(label), |ui| {
                const CHOICES: [(&str, &str); 3] = [("ask", "Ask"), ("always", "Always"), ("never", "Never")];
                let cur = CHOICES
                    .iter()
                    .find(|(v, _)| d.pack_fonts.eq_ignore_ascii_case(v))
                    .map_or("Ask", |(_, l)| l);
                egui::ComboBox::from_id_salt("pack_fonts")
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (v, l) in CHOICES {
                            if ui.selectable_label(d.pack_fonts.eq_ignore_ascii_case(v), l).clicked() {
                                d.pack_fonts = v.to_string();
                            }
                        }
                    });
            }),
            "Image editor" | "Spell checker" => {
                let slot = if *label == "Image editor" {
                    &mut d.image_editor
                } else {
                    &mut d.spell
                };
                pref_row(ui, label, help, changed, text(label), |ui| {
                    ui.add(egui::TextEdit::singleline(slot).desired_width(220.0))
                        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, *label));
                })
            }
            _ => false,
        };
        if reset {
            reset_row(app, d, &def, label);
        }
    }
}

/// Edit › Settings (V20, decided 2026-12-25): a search field, the sections
/// on the left, each setting one row with a one-line explanation and its own
/// Reset; a change applies at once (a typed one when its field is left).
fn global_dialog(app: &mut App, ctx: &egui::Context) {
    let id = egui::Id::new("global_settings_draft");
    if !app.dialogs.global_open {
        flush_latex_drafts(app, ctx);
        ctx.data_mut(|d| d.remove::<(GlobalDraft, GlobalDraft)>(id));
        return;
    }
    // While a field has the keyboard the draft holds its text; otherwise
    // the window shows the settings as they are (a menu may change them).
    let typing = ctx.memory(|m| m.focused()).is_some();
    let stored = ctx.data(|data| data.get_temp::<(GlobalDraft, GlobalDraft)>(id));
    let (base, mut d) = match stored {
        Some(pair) if typing => pair,
        Some((_, old)) => {
            let mut now = GlobalDraft::of(app);
            now.section = old.section;
            now.filter = old.filter;
            (now.clone(), now)
        }
        None => {
            let now = GlobalDraft::of(app);
            (now.clone(), now)
        }
    };
    let mut open = true;
    let mut latex_hidden = false;
    // The rows' height: what the screen leaves after the search, the
    // footer and the title bar.
    let body_h = (crate::dialog_max_height(ctx) - 110.0).clamp(100.0, 470.0);
    // As wide as the rows want, narrower on a small screen.
    let width = (ctx.content_rect().width() - 40.0).clamp(360.0, 760.0);
    egui::Window::new("Settings")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.filter)
                        .hint_text("Search settings")
                        .desired_width(300.0),
                )
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search settings"));
                if !d.filter.is_empty() && ui.small_button("Clear").clicked() {
                    d.filter.clear();
                }
            });
            ui.separator();
            let filter = d.filter.trim().to_lowercase();
            let shows = |s: Section, r: &(Section, &str, &str, &str)| {
                r.0 == s && filter_matches(&filter, r.1, &format!("{} {}", r.2, r.3))
            };
            let latex_shown = if filter.is_empty() {
                d.section == Section::LatexFonts
            } else {
                SETTING_ROWS
                    .iter()
                    .any(|r| r.1 == "LaTeX text" && shows(Section::LatexFonts, r))
            };
            latex_hidden = !latex_shown;
            ui.horizontal_top(|ui| {
                // The sections; while searching, those with a match.
                ui.vertical(|ui| {
                    ui.set_width(140.0);
                    for s in Section::ALL {
                        let any = SETTING_ROWS.iter().any(|r| shows(s, r));
                        let r = ui.add_enabled(
                            any,
                            egui::Button::selectable(filter.is_empty() && d.section == s, s.name()),
                        );
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, any, s.name()));
                        if r.clicked() {
                            d.section = s;
                            d.filter.clear();
                        }
                    }
                });
                // (A separator here would stretch to the screen's height.)
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("global_scroll")
                        .max_height(body_h)
                        .min_scrolled_height(body_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if filter.is_empty() {
                                let s = d.section;
                                ui.label(egui::RichText::new(s.name()).heading());
                                ui.add_space(4.0);
                                settings_rows(app, ui, &mut d, s, "");
                            } else {
                                let mut found = false;
                                for s in Section::ALL {
                                    if SETTING_ROWS.iter().any(|r| shows(s, r)) {
                                        found = true;
                                        ui.label(egui::RichText::new(s.name()).strong());
                                        settings_rows(app, ui, &mut d, s, &filter);
                                        ui.add_space(6.0);
                                    }
                                }
                                if !found {
                                    ui.label(egui::RichText::new("No setting matches the search.").weak());
                                }
                            }
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if filter.is_empty() {
                            let s = d.section;
                            if ui
                                .small_button("Reset section")
                                .on_hover_text(format!("Every row of {} back to its default", s.name()))
                                .clicked()
                            {
                                let def = defaults_of(&d);
                                for (_, label, _, _) in SETTING_ROWS.iter().filter(|r| r.0 == s) {
                                    reset_row(app, &mut d, &def, label);
                                }
                            }
                        }
                        if ui
                            .small_button("Export\u{2026}")
                            .on_hover_text("The settings as a file, to take to another computer")
                            .clicked()
                        {
                            app.run("app.settings_export", json!({}));
                        }
                        if ui
                            .small_button("Import\u{2026}")
                            .on_hover_text("Take the settings of an exported file; they replace these at once")
                            .clicked()
                        {
                            app.run("app.settings_import", json!({}));
                        }
                        let at = app.settings.location();
                        ui.add(
                            egui::Label::new(egui::RichText::new(format!("Saved in {at}")).small().weak()).truncate(),
                        )
                        .on_hover_text(at);
                    });
                });
            });
        });
    if latex_hidden || !open {
        flush_latex_drafts(app, ctx);
    }
    // A change applies at once; a typed one once its field is left.
    let typing = ctx.memory(|m| m.focused()).is_some();
    let mut values = d.clone();
    values.section = base.section;
    values.filter.clone_from(&base.filter);
    let mut base = base;
    if !typing && values != base {
        apply_global(app, &base, &d);
        let invalid = apply_advanced(app, &base, &d, true);
        let kept = base.adv.clone();
        base = d.clone();
        for name in &invalid {
            if let Some(v) = kept.get(name) {
                base.adv.insert(name, v.clone());
            }
        }
    }
    if open {
        ctx.data_mut(|data| data.insert_temp(id, (base, d)));
    } else {
        app.dialogs.global_open = false;
        ctx.data_mut(|data| data.remove::<(GlobalDraft, GlobalDraft)>(id));
    }
}

/// The text of resource `r` in the Advanced tab: its stored value, "" for an
/// unset value (xfig's default applies), "true"/"false" for check boxes.
fn resource_text(e: &Engine, r: &rustfig_engine::prefs::Resource) -> String {
    use rustfig_engine::prefs::Kind;
    match e.prefs.get(r.name) {
        Some(v) => v.as_str().map_or_else(|| v.to_string(), str::to_string),
        None if r.kind == Kind::Bool => r.default.to_string(),
        None => String::new(),
    }
}

/// The value `text` stands for in resource `r`: `Ok(Null)` for an empty
/// field (xfig's default), `Err` when it doesn't parse.
fn resource_value(r: &rustfig_engine::prefs::Resource, text: &str) -> Result<Value, String> {
    use rustfig_engine::prefs::Kind;
    let t = text.trim();
    if t.is_empty() && r.kind != Kind::Bool {
        return Ok(Value::Null);
    }
    match r.kind {
        Kind::Bool => Ok(json!(t.eq_ignore_ascii_case("true"))),
        Kind::Int => t
            .parse::<i64>()
            .map(|i| json!(i))
            .map_err(|_| format!("{} takes a whole number", r.name)),
        Kind::Float => match t.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(json!(f)),
            _ => Err(format!("{} takes a number", r.name)),
        },
        Kind::Str => Ok(json!(t)),
    }
}

/// The Advanced tab's changes (`was` to `now`) go through `prefs.set`. The
/// names of the values that are not valid (reported when `report`).
fn apply_advanced(app: &mut App, was: &GlobalDraft, now: &GlobalDraft, report: bool) -> Vec<&'static str> {
    let mut invalid = Vec::new();
    for r in rustfig_engine::prefs::RESOURCES {
        let (Some(a), Some(b)) = (was.adv.get(r.name), now.adv.get(r.name)) else {
            continue;
        };
        let (Ok(va), vb) = (resource_value(r, a), resource_value(r, b)) else {
            continue;
        };
        match vb {
            Ok(v) if v != va => {
                app.run("prefs.set", json!({ "resource": r.name, "value": v }));
            }
            Ok(_) => {}
            Err(msg) => {
                invalid.push(r.name);
                if report {
                    app.error(msg);
                }
            }
        }
    }
    invalid
}

/// Ok in Global settings: every value that changed goes through its command.
fn apply_global(app: &mut App, was: &GlobalDraft, now: &GlobalDraft) {
    if now.reset_look {
        // The default is the system's keys (decided 2026-11-01).
        if app.xfig_keys {
            app.run("app.toggle_xfig_keys", json!({}));
        }
        app.run("app.button_style", json!({ "style": "3d" }));
        app.run("app.theme", json!({ "theme": "system" }));
        app.run("app.ui_scale", json!({ "percent": 100 }));
    }
    // These commands flip: only when the row was changed here and the
    // switch is not already where the row says.
    let toggles = [
        (
            "app.toggle_autorefresh",
            was.autorefresh,
            now.autorefresh,
            app.reload.on,
        ),
        (
            "view.toggle_page_border",
            was.page_borders,
            now.page_borders,
            app.engine.show_page_border,
        ),
        (
            "app.toggle_depths",
            was.depth_manager,
            now.depth_manager,
            app.show_depths,
        ),
        ("app.toggle_balloons", was.balloons, now.balloons, app.show_balloons),
    ];
    for (id, a, b, actual) in toggles {
        if a != b && actual != b {
            app.run(id, json!({}));
        }
    }
    for (id, a, b) in [
        ("view.toggle_lengths", was.lengths, now.lengths),
        ("view.toggle_vertex_numbers", was.vertex_numbers, now.vertex_numbers),
        ("view.toggle_crosshair", was.crosshair, now.crosshair),
    ] {
        if a != b {
            app.run(id, json!({ "on": b }));
        }
    }
    let ints = [
        ("balloon_delay", was.balloon_delay, now.balloon_delay),
        ("freehand_resolution", was.freehand, now.freehand),
        ("max_recent_files", was.recent, now.recent),
        ("save_versions", was.save_versions, now.save_versions),
        ("suggest_pack_kb", was.suggest_pack_kb, now.suggest_pack_kb),
        ("recovery_delay", was.recovery_delay, now.recovery_delay),
        ("system_fonts", was.system_fonts, now.system_fonts),
    ];
    for (name, a, b) in ints {
        if a != b {
            app.run("prefs.set", json!({ "resource": name, "value": b }));
        }
    }
    let bools = [
        ("trackCursor", was.track_mouse, now.track_mouse),
        ("allownegcoords", was.negative_coords, now.negative_coords),
        ("showaxislines", was.axis_lines, now.axis_lines),
        ("reopen_figures", was.reopen_figures, now.reopen_figures),
        ("check_updates", was.check_updates, now.check_updates),
        ("save_packed", was.save_packed, now.save_packed),
    ];
    for (name, a, b) in bools {
        if a != b {
            app.run("prefs.set", json!({ "resource": name, "value": b }));
        }
    }
    let texts = [
        ("image_editor", &was.image_editor, &now.image_editor),
        ("spellcheckcommand", &was.spell, &now.spell),
        ("pack_fonts", &was.pack_fonts, &now.pack_fonts),
        ("bar_position", &was.bar_position, &now.bar_position),
    ];
    for (name, a, b) in texts {
        if a != b {
            app.run("prefs.set", json!({ "resource": name, "value": b.trim() }));
        }
    }
}

/// Units, paper and orientation of new drawings (xfig's `inches`,
/// `paper_size` and `landscape` resources), kept for the next start; the open
/// drawing's own are in Set units and Page setup. They edit the dialog's
/// draft like the Advanced tab's rows, so Ok applies them and Cancel
/// discards them.
fn new_drawing_settings(app: &mut App, ui: &mut egui::Ui, d: &mut GlobalDraft) {
    let flag = |d: &GlobalDraft, name: &str| d.adv.get(name).is_none_or(|v| v.trim() != "false");
    // Unset: metric (owner 2026-12-31).
    let inches = d.adv.get("inches").is_some_and(|v| v.trim() == "true");
    let landscape = flag(d, "landscape");
    let paper = d
        .adv
        .get("paper_size")
        .and_then(|n| PaperSize::from_name(n.trim()))
        // Unset: A4 (owner 2026-12-31), not the open drawing's paper.
        .unwrap_or(PaperSize::A4);
    let mut set: Option<(&'static str, String)> = None;
    ui.label("New drawings: units and page");
    egui::Grid::new("new_drawing_grid").num_columns(2).show(ui, |ui| {
        ui.label("Units");
        ui.horizontal(|ui| {
            if ui.radio(inches, "Inches").clicked() {
                set = Some(("inches", "true".into()));
            }
            if ui.radio(!inches, "Metric").clicked() {
                set = Some(("inches", "false".into()));
            }
        });
        ui.end_row();
        ui.label("Paper");
        egui::ComboBox::from_id_salt("new_drawing_paper")
            // All of xfig's 29 sizes at once, as its paper menu.
            .height(crate::theme::PAPER_LIST_HEIGHT)
            .selected_text(paper.name())
            .show_ui(ui, |ui| {
                for ps in PaperSize::all() {
                    if ui.selectable_label(ps == paper, ps.name()).clicked() {
                        set = Some(("paper_size", ps.name().to_string()));
                    }
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Paper of new drawings"));
        ui.end_row();
        ui.label("Orientation");
        ui.horizontal(|ui| {
            if ui.radio(landscape, "Landscape").clicked() {
                set = Some(("landscape", "true".into()));
            }
            if ui.radio(!landscape, "Portrait").clicked() {
                set = Some(("landscape", "false".into()));
            }
        });
        ui.end_row();
    });
    ui.horizontal(|ui| {
        ui.label("This drawing:");
        if ui.button("Set units…").clicked() {
            app.run("app.unit_panel", json!({}));
        }
        if ui.button("Page setup…").clicked() {
            app.run("app.document_settings", json!({}));
        }
    });
    if let Some((name, value)) = set {
        d.adv.insert(name, value);
    }
}

/// The colors kept for every drawing (E1): offered in every color menu.
/// RustFig's LaTeX settings (F8): typeset texts with the TeX flag on the canvas, the
/// Where the LaTeX section keeps its drafts: (program, preamble, program
/// edited, preamble edited).
fn latex_draft_id() -> egui::Id {
    egui::Id::new("latex_settings_draft")
}

/// Apply edited LaTeX drafts while their fields are not on screen (another
/// settings tab, a filter that hides them, or the window closing): typing in
/// the preamble and then choosing another tab must not lose the text.
fn flush_latex_drafts(app: &mut App, ctx: &egui::Context) {
    let Some((program, preamble, program_edited, preamble_edited)) =
        ctx.data(|d| d.get_temp::<(String, String, bool, bool)>(latex_draft_id()))
    else {
        return;
    };
    let settings = app.engine.latex.settings();
    if program_edited && program != settings.program {
        app.run("view.set_latex_program", json!({ "program": program.trim() }));
    }
    if preamble_edited && preamble != global_preamble(app) {
        app.run("view.set_latex_preamble", json!({ "preamble": preamble }));
    }
    ctx.data_mut(|d| d.remove::<(String, String, bool, bool)>(latex_draft_id()));
}

/// The preamble new figures start with, as the settings hold it.
fn global_preamble(app: &App) -> String {
    app.engine.prefs.rustfig.latex_preamble.clone().unwrap_or_default()
}

/// TeX program and the preamble new figures start with.
fn latex_settings(app: &mut App, ui: &mut egui::Ui) {
    use rustfig_engine::latex_preview::BASE_PREAMBLE;
    ui.label(egui::RichText::new("LaTeX text").strong());
    let settings = app.engine.latex.settings();
    let mut on = settings.enabled;
    if ui
        .checkbox(&mut on, "Typeset LaTeX text on the canvas")
        .on_hover_text("Texts with the TeX flag are typeset by TeX, as they will appear in the document")
        .changed()
    {
        app.run("view.toggle_latex_preview", serde_json::json!({}));
    }
    let found = app.engine.latex.program();
    let id = latex_draft_id();
    // The drafts and whether each was edited: an edit is applied when the
    // field is left, also when that is only seen later (another settings tab
    // was chosen, so the field was not drawn and lost its focus unseen).
    let (mut program, mut preamble, mut program_edited, mut preamble_edited): (String, String, bool, bool) = ui
        .data(|d| d.get_temp(id))
        .unwrap_or_else(|| (settings.program.clone(), global_preamble(app), false, false));
    // No Apply button: a field takes effect when you leave it (typesetting
    // on every key would run TeX for each letter).
    let program_field = ui
        .horizontal(|ui| {
            ui.label("TeX program:");
            ui.add(
                egui::TextEdit::singleline(&mut program)
                    .hint_text("pdflatex (found on the PATH)")
                    .desired_width(220.0),
            )
        })
        .inner;
    program_edited |= program_field.changed();
    if program_edited && !program_field.has_focus() {
        if program != settings.program {
            app.run(
                "view.set_latex_program",
                serde_json::json!({ "program": program.trim() }),
            );
        }
        program_edited = false;
    }
    ui.label(
        egui::RichText::new(match &found {
            Some(p) => format!("Using {}", p.display()),
            None => "No TeX program found: texts with the TeX flag show their source".to_string(),
        })
        .small(),
    );
    ui.label("Preamble of new figures (saved in a figure's file; besides it, every text gets only the line below):");
    ui.label(egui::RichText::new(BASE_PREAMBLE).monospace().small());
    let preamble_field = ui.add(
        egui::TextEdit::multiline(&mut preamble)
            .code_editor()
            .hint_text("\\usepackage{siunitx}")
            .desired_rows(4)
            .desired_width(f32::INFINITY),
    );
    preamble_field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "LaTeX preamble"));
    preamble_edited |= preamble_field.changed();
    if preamble_edited && !preamble_field.has_focus() {
        if preamble != global_preamble(app) {
            app.run("view.set_latex_preamble", serde_json::json!({ "preamble": preamble }));
        }
        preamble_edited = false;
    }
    // A field not being edited follows the saved value (a command may change it).
    if !program_edited && !program_field.has_focus() {
        program = app.engine.latex.settings().program;
    }
    if !preamble_edited && !preamble_field.has_focus() {
        preamble = global_preamble(app);
    }
    ui.horizontal(|ui| {
        // The field's draft is applied first, so the figure gets what it shows.
        if ui
            .button("Reapply to figure")
            .on_hover_text("Replace this figure's preamble with this one (undoable)")
            .clicked()
        {
            if preamble != global_preamble(app) {
                app.run("view.set_latex_preamble", serde_json::json!({ "preamble": preamble }));
            }
            preamble_edited = false;
            app.run("doc.reapply_latex_preamble", json!({}));
        }
        ui.label("This figure's own preamble is in");
        if ui.button("Page setup…").clicked() {
            app.run("app.document_settings", json!({}));
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (program, preamble, program_edited, preamble_edited)));
}

fn user_colors_editor(app: &mut App, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Your colors").strong());
    let colors = app.engine.prefs.rustfig.user_colors.clone();
    if colors.is_empty() {
        ui.label(egui::RichText::new("None yet: add colors to have them in every drawing.").weak());
    }
    let mut remove = None;
    egui::Grid::new("user_colors").num_columns(3).show(ui, |ui| {
        for c in &colors {
            let rgb = rustfig_model::Rgb::from_hex(&c.rgb).unwrap_or(rustfig_model::Rgb::BLACK);
            let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 14.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(r, 2.0, egui::Color32::from_rgb(rgb.r, rgb.g, rgb.b));
            ui.label(format!("{}  {}", c.name, c.rgb));
            if ui.small_button("Remove").clicked() {
                remove = Some(c.name.clone());
            }
            ui.end_row();
        }
    });
    if let Some(name) = remove {
        app.run("prefs.remove_color", json!({ "name": name }));
    }
    ui.horizontal(|ui| {
        let (name, rgb) = &mut app.dialogs.new_color;
        ui.color_edit_button_srgb(rgb);
        ui.add(
            egui::TextEdit::singleline(name)
                .hint_text("New color name")
                .desired_width(120.0),
        );
        let hex = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
        let ready = !name.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new("Add color")).clicked() {
            let p = json!({ "name": name.trim(), "rgb": hex });
            app.dialogs.new_color.0.clear();
            app.run("prefs.add_color", p);
        }
    });
}

/// Every xfig resource with its value, default, option and what RustFig
/// does with it; values can be edited (E1).
fn resources_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.resources_open {
        return;
    }
    let mut open = true;
    let mut commit: Option<(&'static str, Option<String>)> = None;
    let values = app.engine.prefs.xfig.clone();
    egui::Window::new("xfig resources")
        .open(&mut open)
        .default_size([620.0, 460.0])
        .show(ctx, |ui| {
            ui.label("xfig's settings under xfig's names. A value set here is kept for every start; xfig's command-line options override it for one run. Empty means xfig's default.");
            ui.add(egui::TextEdit::singleline(&mut app.dialogs.resource_filter).hint_text("filter"));
            let filter = app.dialogs.resource_filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("resources").striped(true).num_columns(3).show(ui, |ui| {
                    ui.strong("Resource");
                    ui.strong("Value");
                    ui.strong("Option");
                    ui.end_row();
                    for r in rustfig_engine::prefs::RESOURCES {
                        if !r.in_ui()
                            || (!filter.is_empty()
                                && !r.name.to_lowercase().contains(&filter)
                                && !r.option.to_lowercase().contains(&filter))
                        {
                            continue;
                        }
                        ui.label(r.name);
                        let current = values
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(r.name))
                            .map(|(_, v)| match v {
                                toml_str if toml_str.is_str() => toml_str.as_str().unwrap_or_default().to_string(),
                                other => other.to_string(),
                            })
                            .unwrap_or_default();
                        let text = app.dialogs.resource_edits.entry(r.name).or_insert_with(|| current.clone());
                        let resp = ui.add(
                            egui::TextEdit::singleline(text)
                                .hint_text(r.default)
                                .desired_width(140.0),
                        );
                        if resp.lost_focus() && *text != current {
                            let t = text.trim().to_string();
                            commit = Some((r.name, (!t.is_empty()).then_some(t)));
                        }
                        ui.label(egui::RichText::new(r.option).small());
                        ui.end_row();
                    }
                });
            });
        });
    if let Some((name, value)) = commit {
        let v = match value {
            Some(t) => json!(t),
            None => serde_json::Value::Null,
        };
        // Refused or stored: the field shows the stored value again (it
        // kept the typed text, which may differ from what was stored, and
        // later changes made elsewhere).
        let _ = app.run("prefs.set", json!({ "resource": name, "value": v }));
        app.dialogs.resource_edits.remove(name);
    }
    if !open {
        app.dialogs.resources_open = false;
        app.dialogs.resource_edits.clear();
    }
}

impl Dialogs {
    /// The middle button in Edit mode: the whole figure's comments.
    pub fn open_figure_comments(&mut self, engine: &Engine) {
        self.figure_comments = Some(FigureComments {
            text: engine.doc().comments.join("\n"),
            preamble: engine.doc().latex_preamble.clone(),
        });
    }

    /// The right button in Edit mode on a spline's control point.
    pub fn open_spline_point(&mut self, engine: &Engine, id: ObjectId, index: usize) {
        if let Some(ObjectKind::Spline(s)) = engine.doc().get(id).map(|o| &o.kind) {
            if index < s.points.len() {
                // One factor per point, as `object.set_geometry` wants them.
                let mut shapes = s.shapes.clone();
                shapes.resize(s.points.len(), s.kind.default_shape());
                self.spline_point = Some(SplinePointEdit {
                    id,
                    index,
                    kind: s.kind,
                    shapes,
                });
            }
        }
    }
}

fn figure_comments_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut st) = app.dialogs.figure_comments.take() else {
        return;
    };
    let (mut done, mut cancel) = (false, false);
    let mut open = true;
    // xfig: "Whole Figure", Done and Cancel only (no Apply).
    egui::Window::new("Whole Figure")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                ui.spacing_mut().interact_size.y = crate::attributes::PIC_BTN;
                egui::Grid::new("figure_comments_grid")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        rl(ui, "Comments");
                        ui.add(
                            egui::TextEdit::multiline(&mut st.text)
                                .desired_rows(4)
                                .desired_width(300.0),
                        );
                        ui.end_row();
                        rl(ui, "LaTeX preamble");
                        ui.add(
                            egui::TextEdit::multiline(&mut st.preamble)
                                .code_editor()
                                .hint_text("\\usepackage{siunitx}")
                                .desired_rows(3)
                                .desired_width(300.0),
                        )
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Figure LaTeX preamble")
                        });
                        ui.end_row();
                    });
                ui.label(
                    egui::RichText::new("The preamble is saved in the figure; its LaTeX texts get no other.").small(),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    done = ui.button("Done").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            })
        });
    if done {
        app.run("doc.set_comments", json!({"comments": st.text}));
        if st.preamble.trim_end() != app.engine.doc().latex_preamble {
            app.run("doc.set_latex_preamble", json!({"preamble": st.preamble}));
        }
    } else if open && !cancel {
        app.dialogs.figure_comments = Some(st);
    }
}

fn spline_point_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut st) = app.dialogs.spline_point.take() else {
        return;
    };
    let (mut done, mut cancel) = (false, false);
    let mut open = true;
    egui::Window::new("Edit spline point")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                ui.label("Edit the behavior\nof the control point");
                if let Some(v) = st.shapes.get_mut(st.index) {
                    ui.spacing_mut().interact_size.y = crate::attributes::PIC_BTN;
                    egui::Grid::new("spline_point_grid")
                        .num_columns(2)
                        .spacing([10.0, 4.0])
                        .show(ui, |ui| {
                            rl(ui, "Shape factor");
                            ui.add(egui::Slider::new(v, -1.0..=1.0));
                            ui.end_row();
                        });
                    ui.horizontal(|ui| {
                        // xfig's three buttons: approximated, angular, interpolated.
                        if ui.button("Approximated").clicked() {
                            *v = 1.0;
                        }
                        if ui.button("Angular").clicked() {
                            *v = 0.0;
                        }
                        if ui.button("Interpolated").clicked() {
                            *v = -1.0;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    done = ui.button("Done").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            })
        });
    if done {
        app.run("object.set_geometry", json!({"id": st.id.0, "shapes": st.shapes}));
    } else if open && !cancel {
        app.dialogs.spline_point = Some(st);
    }
}

/// Cancel in xfig's edit panel restores the object as it was, also after
/// Apply (`done_*` with `CANCEL` in `e_edit.c`): undo the Applies.
pub(crate) fn cancel_edit(app: &mut App) {
    if let Some(mut st) = app.dialogs.edit.take() {
        cancel_all(app, &mut st);
    }
}

/// Undo everything the panel did: the live step, then the picture files.
fn cancel_all(app: &mut App, st: &mut EditState) {
    revert_live(app, st);
    for _ in 0..st.file_steps {
        app.run("edit.undo", json!({}));
    }
    st.file_steps = 0;
}

/// The values of `now` that differ from `start` (the object as the panel
/// opened), with the ids. An unchanged value is not sent again: sending it
/// rewrote what the panel only shows (an ellipse's start and end points,
/// an arc's center, a tint fill under black or white, the order of the
/// comment lines). The live step is undone before each apply, so this is
/// always against the object as it was. Values read together go together.
pub fn changed_params(now: &Value, start: Option<&Value>) -> Value {
    const GROUPS: &[&[&str]] = &[
        &["font", "postscript", "special", "local_font"],
        &["forward_arrow", "forward_arrow_spec"],
        &["backward_arrow", "backward_arrow_spec"],
        &["fill_color", "area_fill"],
    ];
    let (Some(n), Some(s)) = (now.as_object(), start.and_then(Value::as_object)) else {
        return now.clone();
    };
    let differs = |k: &str| n.get(k) != s.get(k);
    let out = n
        .iter()
        .filter(|(k, _)| {
            let k = k.as_str();
            k == "ids" || differs(k) || GROUPS.iter().any(|g| g.contains(&k) && g.iter().any(|x| differs(x)))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Value::Object(out)
}

/// Undo the step the live panel made, if it is still the last one.
fn revert_live(app: &mut App, st: &mut EditState) {
    if st.live && app.engine.revision() == st.rev {
        app.run("edit.undo", json!({}));
    }
    st.live = false;
}

/// Apply the panel's parameters as the one step of this edit: the
/// previous step is undone first, so the history gets one entry however
/// many changes were made.
fn live_apply(app: &mut App, st: &mut EditState, params: Value) {
    revert_live(app, st);
    let before = app.engine.revision();
    st.valid = app
        .run("object.set_attributes", changed_params(&params, st.start.as_ref()))
        .is_some();
    st.last = Some(params);
    // A step on the history exists only if the document changed.
    st.live = st.valid && app.engine.revision() != before;
    st.rev = app.engine.revision();
}

/// The point table (W10-19): one row per point with its coordinates (and
/// the X-spline shape factor), insert and delete per row, add at the end,
/// and a box to paste a list of points.
fn point_table(ui: &mut egui::Ui, st: &mut EditState, scale: f64) {
    let EditState {
        geo,
        shapes,
        xspline,
        min_points,
        paste,
        paste_error,
        ..
    } = st;
    let Geo::Points(pts) = geo else { return };
    rl(ui, "Points");
    ui.vertical(|ui| {
        #[derive(Clone, Copy)]
        enum Act {
            Insert(usize),
            Delete(usize),
        }
        let mut act = None;
        let n = pts.len();
        let row_h = ui.spacing().interact_size.y;
        // Up to six rows show at once, the rest scroll.
        let shown = (row_h + ui.spacing().item_spacing.y) * n.min(6) as f32;
        // Column headings, each over its column (same widths as the rows).
        ui.horizontal(|ui| {
            let h = ui.spacing().interact_size.y;
            let head = |ui: &mut egui::Ui, w: f32, t: &str| {
                ui.add_sized([w, h], egui::Label::new(egui::RichText::new(t).strong()));
            };
            head(ui, IDX_W, "#");
            head(ui, COORD_W, "X");
            head(ui, COORD_W, "Y");
            if *xspline {
                head(ui, SHAPE_W, "Shape");
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("edit_points")
            .max_height(shown)
            .min_scrolled_height(shown)
            .auto_shrink([true, true])
            .show_rows(ui, row_h, n, |ui, range| {
                for i in range {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [IDX_W, ui.spacing().interact_size.y],
                            egui::Label::new(egui::RichText::new(format!("{i}")).monospace()),
                        );
                        if let Some(p) = pts.get_mut(i) {
                            coord(ui, &mut p[0], scale);
                            coord(ui, &mut p[1], scale);
                        }
                        if *xspline {
                            if let Some(v) = shapes.get_mut(i) {
                                ui.add_sized(
                                    [SHAPE_W, ui.spacing().interact_size.y],
                                    egui::DragValue::new(v)
                                        .range(-1.0..=1.0)
                                        .speed(0.05)
                                        .min_decimals(2)
                                        .max_decimals(2),
                                )
                                .on_hover_text("X-spline shape factor: -1 interpolated, 0 angular, 1 approximated");
                            }
                        }
                        if ui
                            .small_button("Insert")
                            .on_hover_text("Insert a point before this one")
                            .clicked()
                        {
                            act = Some(Act::Insert(i));
                        }
                        let can_delete = n > *min_points;
                        if ui
                            .add_enabled(can_delete, egui::Button::new("Delete").small())
                            .on_hover_text("Delete this point")
                            .on_disabled_hover_text("The object needs these points")
                            .clicked()
                        {
                            act = Some(Act::Delete(i));
                        }
                    });
                }
            });
        let room = n < MAX_TABLE_POINTS;
        let mut add = false;
        ui.horizontal(|ui| {
            add = ui
                .add_enabled(room, egui::Button::new("Add point"))
                .on_hover_text("Add a point after the last one")
                .clicked();
        });
        let new_shape = 1.0;
        match act {
            Some(Act::Insert(i)) if room => {
                let at = pts.get(i).copied().unwrap_or([0.0, 0.0]);
                let p = match i.checked_sub(1).and_then(|j| pts.get(j)) {
                    Some(q) => [(q[0] + at[0]) / 2.0, (q[1] + at[1]) / 2.0],
                    None => [at[0] - 100.0, at[1] - 100.0],
                };
                pts.insert(i, p);
                shapes.insert(i.min(shapes.len()), new_shape);
            }
            Some(Act::Delete(i)) if i < pts.len() && pts.len() > *min_points => {
                pts.remove(i);
                if i < shapes.len() {
                    shapes.remove(i);
                }
            }
            _ => {}
        }
        if add {
            let last = pts.last().copied().unwrap_or([0.0, 0.0]);
            pts.push([last[0] + 100.0, last[1] + 100.0]);
            shapes.push(new_shape);
        }
        ui.collapsing("Paste points", |ui| {
            ui.label("One point per pair of numbers: x y, x, y or (x, y), in the panel's units.");
            ui.add(
                egui::TextEdit::multiline(paste)
                    .desired_rows(3)
                    .desired_width(260.0)
                    .hint_text("0 0\n600 300\n1200 0"),
            )
            .widget_info(|| egui::WidgetInfo::text_edit(true, "Pasted points", paste.as_str(), ""));
            ui.horizontal(|ui| {
                let replace = ui.button("Replace points").clicked();
                let append = ui.button("Append points").clicked();
                if replace || append {
                    match parse_points(paste, scale) {
                        Ok(v) if replace && v.len() < *min_points => {
                            *paste_error = format!("the object needs at least {} points", min_points);
                        }
                        Ok(v) if pts.len() * usize::from(append) + v.len() > MAX_TABLE_POINTS => {
                            *paste_error = "too many points".to_string();
                        }
                        Ok(v) => {
                            if replace {
                                pts.clear();
                                shapes.clear();
                            }
                            shapes.extend(std::iter::repeat_n(new_shape, v.len()));
                            pts.extend(v);
                            paste_error.clear();
                            paste.clear();
                        }
                        Err(e) => *paste_error = e,
                    }
                }
            });
            if !paste_error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, paste_error.as_str());
            }
        });
    });
    ui.end_row();
}

/// A coordinate field: shown in the panel's units (`scale` Fig units each).
/// A row label of the edit panel: vertically centered in a row of the common
/// height, so it lines up with the controls next to it.
fn rl(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.horizontal(|ui| {
        ui.label(text);
    });
}

/// Width of a coordinate field in the edit panel.
const COORD_W: f32 = 78.0;
/// Widths of the point table's index and shape columns.
const IDX_W: f32 = 30.0;
const SHAPE_W: f32 = 56.0;

fn coord(ui: &mut egui::Ui, v: &mut f64, scale: f64) {
    coord_dec(ui, v, scale, 2);
}

/// `coord` with `min_dec` decimals for inch/cm units (a compound's corners
/// show four, as xfig's).
fn coord_dec(ui: &mut egui::Ui, v: &mut f64, scale: f64, min_dec: usize) {
    let mut d = *v / scale;
    let step = if scale > 100.0 { 0.01 } else { 1.0 };
    if ui
        .add_sized(
            [COORD_W, ui.spacing().interact_size.y],
            egui::DragValue::new(&mut d)
                .speed(step)
                .min_decimals(if scale > 100.0 { min_dec } else { 0 })
                .max_decimals(4),
        )
        .changed()
    {
        if let Some(f) = typed_coord(d, scale) {
            *v = f;
        }
    }
}

/// A typed coordinate in whole Fig units, as xfig rounds its panel's
/// values (a fraction stayed in the object until the file rounded it):
/// finite and within the engine's range of coordinates (egui reads `inf`
/// and `1e300` as numbers; they went into the point, and the edit sent
/// null or a figure nothing could draw).
fn typed_coord(d: f64, scale: f64) -> Option<f64> {
    let f = d * scale;
    f.is_finite().then(|| f.clamp(-MAX_COORD, MAX_COORD).round())
}

/// The largest coordinate the edit panel sets, as the engine's point lists.
const MAX_COORD: f64 = 1.0e7;

fn xy_row(ui: &mut egui::Ui, label: &str, p: &mut [f64; 2], scale: f64) {
    xy_row_dec(ui, label, p, scale, 2);
}

fn xy_row_dec(ui: &mut egui::Ui, label: &str, p: &mut [f64; 2], scale: f64, min_dec: usize) {
    rl(ui, label);
    ui.horizontal(|ui| {
        ui.label("X =");
        coord_dec(ui, &mut p[0], scale, min_dec);
        ui.label("Y =");
        coord_dec(ui, &mut p[1], scale, min_dec);
    });
    ui.end_row();
}

fn arrow_rows(ui: &mut egui::Ui, id: &str, label: &str, a: &mut ArrowRows) -> Option<i32> {
    rl(ui, label);
    let mut hover = None;
    ui.horizontal(|ui| {
        ui.checkbox(&mut a.on, "on");
        if let Some(n) = arrow_menu(ui, id, a.choice) {
            a.choice = n;
        } else {
            hover = hovered(ui.ctx(), id).map(|n| n as i32);
        }
        for (name, v, sp) in [
            ("Thick", &mut a.thick, &spec::ARROW_THICK),
            ("Width", &mut a.width, &spec::ARROW_WIDTH),
            ("Length", &mut a.length, &spec::ARROW_LENGTH),
        ] {
            ui.label(name);
            if let Some(x) = number_popup_ext(
                ui,
                &format!("{id}_{name}"),
                &format!("{label} {name}"),
                *v,
                sp,
                Some(SHAPE_W),
            ) {
                *v = x;
            }
        }
    });
    ui.end_row();
    hover
}

/// xfig's arrow type menu: type 0, then types 1 to 14 hollow and filled.
pub(crate) fn arrow_choice_label(n: i32) -> String {
    let (kind, style) = rustfig_engine::arrow_choice(n);
    if kind == 0 {
        "type 0".to_string()
    } else {
        format!("type {kind} {}", if style == 0 { "hollow" } else { "filled" })
    }
}

fn edit_dialog(app: &mut App, ctx: &egui::Context) {
    let system_fonts = rustfig_engine::system_fonts_level(&app.engine);
    let Some(mut st) = app.dialogs.edit.take() else { return };
    let mut open = true;
    let mut close = false;
    let mut cancel = false;
    let doc_unit = app.engine.doc().unit_name();
    let doc_scale = {
        let u = app.engine.doc().to_units(1.0);
        if u.is_finite() && u > 0.0 {
            1.0 / u
        } else {
            1200.0
        }
    };
    let scale = if st.fig_units { 1.0 } else { doc_scale };
    // What the pointer rests on in a choice pop-up: shown on the object.
    let mut hover: Option<Value> = None;
    if st.is_picture {
        // W10-20: a file dropped on the window becomes the picture's file.
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(path) = dropped.and_then(|p| p.to_str().map(str::to_string)) {
            st.picture_file = path;
            picture_set_file(app, &mut st);
        }
        // The browser gives the bytes, not a path: kept in memory under the
        // file name (C2), as the picker's answer for Browse/Relink is.
        let dropped_bytes = ctx.input(|i| {
            i.raw.dropped_files.iter().find_map(|f| match (&f.path, &f.bytes) {
                (None, Some(b)) => Some(crate::web_io::WebPick {
                    name: f.name.clone(),
                    bytes: b.to_vec(),
                }),
                _ => None,
            })
        });
        if let Some(pick) = dropped_bytes {
            let name = crate::web_io::base_name(&pick.name);
            if crate::web_io::keep_picture(app, &name, &pick) {
                app.web_relink_name = Some(name);
            }
        }
        if let Some(name) = app.web_relink_name.take() {
            st.picture_file = name;
            picture_set_file(app, &mut st);
        }
    }
    egui::Window::new(&st.title)
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                // One row height for labels, fields and pictorial buttons.
                ui.spacing_mut().interact_size.y = crate::attributes::PIC_BTN;
                egui::Grid::new("edit_grid")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        // xfig's edit panels start with Comments (`e_edit.c`).
                        rl(ui, "Comments");
                        ui.add(
                            egui::TextEdit::multiline(&mut st.comment)
                                .desired_rows(2)
                                .desired_width(240.0),
                        );
                        ui.end_row();
                        if st.is_arc {
                            rl(ui, "Arc type");
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut st.pie, false, "Open");
                                ui.radio_value(&mut st.pie, true, "Pie wedge");
                            });
                            ui.end_row();
                        }
                        if st.is_text {
                            rl(ui, "Size");
                            if let Some(v) = number_popup(ui, "edit_size", "Size", st.size, &spec::TEXT_SIZE) {
                                st.size = v;
                            }
                            ui.end_row();
                            rl(ui, "Pen color");
                            if let Some(c) = color_combo(ui, "edit_tcolor", app.engine.doc(), st.pen) {
                                st.pen = c;
                            } else if let Some(c) =
                                crate::panels::hovered_color(ui.ctx(), app.engine.doc(), "edit_tcolor")
                            {
                                hover = Some(json!({"pen_color": c}));
                            }
                            ui.end_row();
                            rl(ui, "Angle");
                            if let Some(v) = number_popup(ui, "edit_text_angle", "Angle", st.angle, &spec::ANGLE) {
                                st.angle = v;
                            }
                            ui.end_row();
                            rl(ui, "Justification");
                            ui.horizontal(|ui| {
                                for (j, n) in [
                                    (Justify::Left, "Left justified"),
                                    (Justify::Center, "Centered"),
                                    (Justify::Right, "Right justified"),
                                ] {
                                    ui.radio_value(&mut st.justify, j, n);
                                }
                            });
                            ui.end_row();
                            rl(ui, "Flags");
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut st.hidden, "Hidden");
                                ui.checkbox(&mut st.rigid, "Rigid");
                                ui.checkbox(&mut st.special, "TeX");
                            });
                            ui.end_row();
                            rl(ui, "Font");
                            if let Some(out) = font_combo(
                                ui,
                                "edit_font",
                                st.font,
                                st.postscript,
                                st.local_font.as_deref(),
                                system_fonts,
                            ) {
                                if let Some((f, ps)) = out.font {
                                    st.font = f;
                                    st.postscript = ps;
                                }
                                if let Some(l) = out.local {
                                    st.local_font = l;
                                }
                            }
                            ui.end_row();
                            rl(ui, "Text");
                            // One line, as xfig's (Return applies, it is no newline): a
                            // text object holds one line.
                            ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(240.0));
                            ui.end_row();
                        }
                        if st.has_style && !st.is_picture {
                            rl(ui, "Width");
                            if let Some(v) =
                                number_popup(ui, "edit_width", "Width", st.thickness.units(), &spec::THICKNESS)
                            {
                                st.thickness = rustfig_model::LineWidth::from_units(crate::attributes::halves(v));
                            }
                            ui.end_row();
                            rl(ui, "Line style");
                            ui.horizontal(|ui| {
                                if let Some(k) = line_menu(ui, "edit_line", st.line) {
                                    st.line = k;
                                } else if let Some(k) =
                                    hovered(ui.ctx(), "edit_line").and_then(|i| LineKind::ALL.get(i as usize))
                                {
                                    hover = Some(json!({"line": k.name()}));
                                }
                                if st.line != LineKind::Solid {
                                    // xfig's edit panel names the one value by the style
                                    // (`e_edit.c`); its meaning follows fig2dev's `set_style`.
                                    let dotted = st.line == LineKind::Dotted;
                                    ui.label(if dotted { "Dot gap" } else { "Dash length" })
                                        .on_hover_text(LINE_STYLE_VALUE_HELP);
                                    let name = if dotted { "Dot gap" } else { "Dash length" };
                                    if let Some(v) = number_popup(ui, "edit_style_val", name, st.style_val, &spec::DASH)
                                    {
                                        st.style_val = v;
                                    }
                                }
                            });
                            ui.end_row();
                            rl(ui, "Pen color");
                            if let Some(c) = color_combo(ui, "edit_pen", app.engine.doc(), st.pen) {
                                st.pen = c;
                            } else if let Some(c) = crate::panels::hovered_color(ui.ctx(), app.engine.doc(), "edit_pen")
                            {
                                hover = Some(json!({"pen_color": c}));
                            }
                            ui.end_row();
                            rl(ui, "Fill color");
                            if let Some(c) = color_combo(ui, "edit_fill", app.engine.doc(), st.fill) {
                                st.fill = c;
                            } else if let Some(c) =
                                crate::panels::hovered_color(ui.ctx(), app.engine.doc(), "edit_fill")
                            {
                                hover = Some(json!({"fill_color": c}));
                            }
                            ui.end_row();
                            rl(ui, "Fill style");
                            // xfig offers no tints for black, white and default.
                            st.area = limit_fill(st.area, st.fill);
                            if let Some(f) =
                                crate::attributes::fill_menu(ui, app.engine.doc(), (st.pen, st.fill), st.area)
                            {
                                st.area = f;
                            } else if let Some(f) = hovered(ui.ctx(), "fill") {
                                hover = Some(json!({"area_fill": f}));
                            }
                            ui.end_row();
                            // xfig: cap style for arcs, open splines and polylines;
                            // join style for polylines, polygons and boxes.
                            let cap_ok = st.is_arc || st.kind == "polyline" || (st.kind == "spline" && st.has_arrows);
                            let join_ok = matches!(st.kind.as_str(), "polyline" | "polygon" | "box");
                            if cap_ok || join_ok {
                                rl(
                                    ui,
                                    match (cap_ok, join_ok) {
                                        (true, true) => "Cap / join style",
                                        (true, false) => "Cap style",
                                        _ => "Join style",
                                    },
                                );
                                ui.horizontal(|ui| {
                                    if cap_ok {
                                        if let Some(c) = cap_menu(ui, "edit_cap", st.cap) {
                                            st.cap = c;
                                        } else if let Some(c) = hovered(ui.ctx(), "edit_cap")
                                            .and_then(|i| crate::attributes::CAPS.get(i as usize))
                                        {
                                            hover = Some(json!({"cap": format!("{c:?}").to_lowercase()}));
                                        }
                                    }
                                    if join_ok {
                                        if let Some(j) = join_menu(ui, "edit_join", st.join) {
                                            st.join = j;
                                        } else if let Some(j) = hovered(ui.ctx(), "edit_join")
                                            .and_then(|i| crate::attributes::JOINS.get(i as usize))
                                        {
                                            hover = Some(json!({"join": format!("{j:?}").to_lowercase()}));
                                        }
                                    }
                                });
                                ui.end_row();
                            }
                        }
                        if st.has_arrows && !(st.is_arc && st.pie) {
                            if let Some(n) = arrow_rows(ui, "edit_farrow", "Forward arrow", &mut st.fwd) {
                                let mut a = st.fwd.clone();
                                a.choice = n;
                                hover = Some(json!({"forward_arrow": true, "forward_arrow_spec": a.spec()}));
                            }
                            if let Some(n) = arrow_rows(ui, "edit_barrow", "Backward arrow", &mut st.back) {
                                let mut a = st.back.clone();
                                a.choice = n;
                                hover = Some(json!({"backward_arrow": true, "backward_arrow_spec": a.spec()}));
                            }
                        }
                        if st.is_arcbox {
                            rl(ui, "Corner radius");
                            if let Some(v) =
                                number_popup(ui, "edit_radius", "Corner radius", f64::from(st.radius), &spec::RADIUS)
                            {
                                st.radius = v.round() as i32;
                            }
                            ui.end_row();
                        }
                        if st.is_picture {
                            picture_rows(ui, ctx, app, &mut st, scale);
                        }
                        if st.is_compound {
                            // xfig: the smallest and largest depth inside, and a
                            // button that gives every object the smallest.
                            rl(ui, "Depths");
                            ui.horizontal(|ui| {
                                ui.label(format!("Minimum: {}", st.min_depth));
                                ui.label(format!("Maximum: {}", st.max_depth));
                                if ui.button("Collapse Depths").clicked() {
                                    st.collapse = true;
                                    st.depth = st.min_depth;
                                    st.max_depth = st.min_depth;
                                }
                            });
                            ui.end_row();
                            rl(ui, "Number of objects");
                            rl(ui, st.members.to_string());
                            ui.end_row();
                            if !st.texts.is_empty() {
                                rl(ui, "Text objects in this compound");
                                ui.end_row();
                            }
                            for (i, t) in st.texts.iter_mut().enumerate() {
                                rl(ui, "Text");
                                ui.add(egui::TextEdit::singleline(t).desired_width(240.0))
                                    .widget_info(|| {
                                        egui::WidgetInfo::text_edit(
                                            true,
                                            format!("Compound text {}", i + 1),
                                            t.as_str(),
                                            "",
                                        )
                                    });
                                ui.end_row();
                            }
                        } else {
                            rl(ui, "Depth");
                            if let Some(v) = number_popup(ui, "edit_depth", "Depth", f64::from(st.depth), &spec::DEPTH)
                            {
                                st.depth = v.round() as i32;
                            }
                            ui.end_row();
                        }
                        if !matches!(st.geo, Geo::None) {
                            rl(ui, "Units");
                            egui::ComboBox::from_id_salt("edit_units")
                                .selected_text(if st.fig_units { "Fig units" } else { doc_unit })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut st.fig_units, false, doc_unit);
                                    ui.selectable_value(&mut st.fig_units, true, "Fig units");
                                });
                            ui.end_row();
                        }
                        if matches!(st.geo, Geo::Points(_)) {
                            point_table(ui, &mut st, scale);
                        }
                        match &mut st.geo {
                            Geo::None => {}
                            Geo::Corners(c) => {
                                let [a, b] = c;
                                xy_row(ui, "First corner", a, scale);
                                xy_row(ui, "Opposite corner", b, scale);
                            }
                            Geo::Points(_) => {}
                            Geo::Arc(a) => {
                                for (i, p) in a.iter_mut().enumerate() {
                                    xy_row(ui, ["First point", "Second point", "Third point"][i], p, scale);
                                }
                            }
                            Geo::Ellipse {
                                center,
                                radii,
                                circle,
                                angle,
                            } => {
                                if !*circle {
                                    rl(ui, "Angle (degrees)");
                                    if let Some(v) = number_popup(ui, "edit_angle", "Angle", *angle, &spec::ANGLE) {
                                        *angle = v;
                                    }
                                    ui.end_row();
                                }
                                xy_row(ui, "Center", center, scale);
                                if *circle {
                                    rl(ui, "Radius");
                                    coord(ui, &mut radii[0], scale);
                                    ui.end_row();
                                } else {
                                    xy_row(ui, "Radii", radii, scale);
                                }
                            }
                            Geo::Origin(o) => xy_row(ui, "Origin", o, scale),
                            Geo::Compound { nw, se } => {
                                // xfig: Return in a corner repositions (the size
                                // stays), in the dimensions it rescales about the
                                // top-left corner; changes apply as they are made.
                                let (nw0, se0) = (*nw, *se);
                                let mut size = [se0[0] - nw0[0], se0[1] - nw0[1]];
                                let size0 = size;
                                xy_row_dec(ui, "Top left corner", nw, scale, 4);
                                xy_row_dec(ui, "Bottom right corner", se, scale, 4);
                                rl(ui, "Dimensions");
                                ui.horizontal(|ui| {
                                    ui.label("Width =");
                                    coord_dec(ui, &mut size[0], scale, 4);
                                    ui.label("Height =");
                                    coord_dec(ui, &mut size[1], scale, 4);
                                });
                                ui.end_row();
                                if *nw != nw0 {
                                    *se = [se0[0] + nw[0] - nw0[0], se0[1] + nw[1] - nw0[1]];
                                } else if *se != se0 {
                                    *nw = [nw0[0] + se[0] - se0[0], nw0[1] + se[1] - se0[1]];
                                } else if size != size0 {
                                    *se = [nw[0] + size[0], nw[1] + size[1]];
                                }
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    // The panel is live, so xfig's Apply has nothing to do and
                    // is left out.
                    if ui
                        .button("Done")
                        .on_hover_text("Changes show as you make them; Done keeps them as one undo step")
                        .clicked()
                    {
                        close = true;
                    }
                    if ui
                        .button("Cancel")
                        .on_hover_text("Undo every change since the panel opened")
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            })
        });
    // xfig's edit popup (`e_edit.c`): Return applies, Ctrl+Return is Done.
    // A single-line field gives up the focus on Return; a multi-line one
    // keeps it, and Return there is a new line. Ctrl+Return is Done in a
    // multi-line field too (egui inserts no line for it; Done did nothing
    // while the Comments or Text field had the focus).
    let (enter, command) = ctx.input(|i| {
        i.events
            .iter()
            .find_map(|e| match e {
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((true, modifiers.command)),
                _ => None,
            })
            .unwrap_or((false, false))
    });
    if enter && command && !app.engine.is_typing() {
        close = true;
    }
    if !open {
        cancel = true;
    }
    if cancel {
        // The window was taken out of the state: restore the object.
        cancel_all(app, &mut st);
        return;
    }
    if let Some(h) = hover {
        app.want_preview(json!({"ids": [st.id.0], "attrs": h}));
    }
    // A typed picture file name is loaded on Done (Reread loads it at once).
    if close && st.is_picture && st.picture_file != st.picture_saved_file {
        picture_set_file(app, &mut st);
    }
    // Live panel (W10-18): a change is applied at once, replacing the
    // step the previous change made, so Done is one undo step.
    let params = Dialogs::edit_params(&st);
    if st.last.as_ref() != Some(&params) {
        live_apply(app, &mut st, params);
    }
    if st.import_objects {
        // The panel's changes become one undo step, then the picture is imported.
        close = true;
    }
    if close && !st.valid {
        close = false;
        st.import_objects = false;
    }
    if close && st.import_objects {
        app.run("picture.import_objects", json!({"id": st.id.0}));
        return;
    }
    if !close && app.engine.doc().get(st.id).is_some() {
        app.dialogs.edit = Some(st);
    }
}

/// xfig's grid menus (`grid_inch_choices`, `grid_cm_choices` of w_util.c).
pub(crate) const GRID_INCH: [&str; 9] = ["None", "1/16", "1/8", "1/4", "1/2", "1", "2", "5", "10"];
pub(crate) const GRID_MM: [&str; 8] = ["None", "1", "2", "5", "10", "20", "50", "100"];

/// What a click in the Export panel asks for, done after the panel is drawn.
#[derive(Default)]
struct ExportActions {
    go: bool,
    reset: bool,
}

/// The export dialog's languages: the common modern ones first, the LaTeX
/// family, then the other formats (fig2dev's own list keeps xfig's order). Each with the section title it starts, if any; a
/// language missing here goes to the end, so a new fig2dev language still shows.
fn export_language_order() -> Vec<(
    Option<&'static str>,
    &'static rustfig_engine::export::languages::Language,
)> {
    const GROUPS: &[(&str, &[&str])] = &[
        ("Common", &["pdf", "png", "svg", "jpeg", "tiff"]),
        ("LaTeX", &["pdftex", "tikz", "pict2e", "asy"]),
        ("Other", &["emf", "mp", "dxf", "fig32"]),
    ];
    let mut out = Vec::new();
    for (head, ids) in GROUPS {
        for (i, id) in ids.iter().enumerate() {
            if let Some(l) = language(id) {
                out.push(((i == 0).then_some(*head), l));
            }
        }
    }
    for l in LANGUAGES {
        if !out.iter().any(|(_, o)| o.id == l.id) {
            out.push((None, l));
        }
    }
    out
}

/// A combo box of text choices that reports its choice.
pub(crate) fn text_combo(ui: &mut egui::Ui, id: &str, current: &str, choices: &[&str]) -> Option<String> {
    let mut chosen = None;
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(70.0)
        .show_ui(ui, |ui| {
            for c in choices {
                if ui.selectable_label(*c == current, *c).clicked() {
                    chosen = Some((*c).to_string());
                }
            }
        });
    combo
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, current));
    chosen
}

fn export_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.export.open {
        app.dialogs.export.export_on_save_synced = false;
        return;
    }
    if !app.dialogs.export.export_on_save_synced {
        app.dialogs.export.export_on_save = app.engine.doc().export_on_save.is_some();
        app.dialogs.export.loaded = "";
        app.dialogs.export.export_on_save_synced = true;
    }
    // The language's values, as kept in the settings file.
    if app.dialogs.export.loaded != app.dialogs.export.format {
        let format = app.dialogs.export.format;
        let s = rustfig_engine::export_panel::named_for(&app.engine, format);
        let st = &mut app.dialogs.export;
        st.settings = s.clone();
        st.stored = s;
        st.typing.clear();
        st.loaded = format;
    }
    let mut open = true;
    let mut act = ExportActions::default();
    let some_hidden = !app.engine.hidden_depths.is_empty();
    let tex = app.engine.latex.program().is_some();
    let units = app.engine.doc().settings.units;
    let magnification = export_scale_percent(&app.dialogs.export.settings, app.engine.doc().settings.magnification);
    let (bw, bh, unit) = figure_size(&app.engine.doc_bounds(), units, magnification);
    let st = &mut app.dialogs.export;
    let doc = app.engine.doc();
    egui::Window::new("Export")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                egui::Grid::new("export_grid")
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Language");
                        let current = language(st.format).map_or(st.format, |l| l.description);
                        let combo = egui::ComboBox::from_id_salt("export_language")
                            .selected_text(current)
                            .width(280.0)
                            // Tall enough for the common and LaTeX groups without scrolling.
                            .height(600.0)
                            .show_ui(ui, |ui| {
                                for (head, l) in export_language_order() {
                                    if let Some(head) = head {
                                        ui.label(egui::RichText::new(head).small().weak());
                                    }
                                    let available = rustfig_engine::export::language_available(l);
                                    let item = ui.add_enabled(
                                        available,
                                        egui::Button::selectable(st.format == l.id, l.description),
                                    );
                                    let item = match l.task() {
                                        Some(_) if !available => item.on_disabled_hover_text("Not available yet"),
                                        _ => item,
                                    };
                                    if item.clicked() {
                                        st.format = l.id;
                                    }
                                }
                            });
                        combo
                            .response
                            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, current));
                        ui.end_row();
                        ui.label("Figure size");
                        ui.label(format!("{bw:.1}{unit} x {bh:.1}{unit}"));
                        ui.end_row();
                        // V26: the language's settings from the one table, by group.
                        let ctx = RowCtx {
                            doc,
                            some_hidden,
                            tex,
                            format: st.format,
                        };
                        let mut group = None;
                        for s in settings_for(st.format).filter(|s| s.group != Group::More) {
                            if group != Some(s.group) {
                                group = Some(s.group);
                                ui.label(egui::RichText::new(s.group.name()).small().weak());
                                ui.end_row();
                            }
                            setting_row(ui, s, &mut st.settings, &mut st.typing, &ctx);
                        }
                        ui.label("On save");
                        ui.vertical(|ui| {
                            let r = ui
                                .checkbox(&mut st.export_on_save, "Also export on every save")
                                .on_hover_text(
                                    "Whenever this figure is saved, write the chosen export file again with these options; unchecking turns it off at once",
                                );
                            // Unchecking turns it off at once, without exporting
                            // (checking takes effect with Export: it needs the file).
                            if r.changed() && !st.export_on_save && doc.export_on_save.is_some() {
                                st.export_on_save_off = true;
                            }
                            if let Some(on) = doc.export_on_save.as_ref().filter(|_| st.export_on_save) {
                                let name = std::path::Path::new(&on.path)
                                    .file_name()
                                    .map_or(on.path.clone(), |n| n.to_string_lossy().into_owned());
                                ui.label(egui::RichText::new(format!("now kept up to date: {name}")).small().weak())
                                    .on_hover_text(&on.path);
                            }
                        });
                        ui.end_row();
                    });
                if settings_for(st.format).any(|s| s.group == Group::More) {
                    egui::CollapsingHeader::new("More")
                        .id_salt(("export_more", st.format))
                        .show(ui, |ui| {
                            egui::Grid::new("export_more_grid")
                                .num_columns(2)
                                .spacing([8.0, 6.0])
                                .show(ui, |ui| {
                                    let ctx = RowCtx {
                                        doc,
                                        some_hidden,
                                        tex,
                                        format: st.format,
                                    };
                                    for s in settings_for(st.format).filter(|s| s.group == Group::More) {
                                        setting_row(ui, s, &mut st.settings, &mut st.typing, &ctx);
                                    }
                                });
                        });
                }
                ui.separator();
                // The result, made again when an option changes (W10-10).
                ui.label("Preview");
                match (&st.preview.texture, &st.preview.error) {
                    (Some(t), _) => {
                        let s = t.size_vec2();
                        let k = (260.0 / s.x.max(1.0)).min(180.0 / s.y.max(1.0)).min(1.0);
                        let r = ui.add(egui::Image::new((t.id(), s * k)));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Export preview"));
                    }
                    (None, Some(e)) => {
                        ui.weak(e.as_str());
                    }
                    (None, None) => {
                        ui.weak("(nothing to show)");
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Export…").clicked() {
                        act.go = true;
                    }
                    if ui
                        .button("Reset to defaults")
                        .on_hover_text("Put this language's settings back to RustFig's defaults")
                        .clicked()
                    {
                        act.reset = true;
                    }
                });
            })
        });
    app.dialogs.export.open = open;
    // xfig's Return in the export panel exports (`ExportFile`): only with
    // the panel in front (Return that ended a field in another panel
    // exported).
    if open
        && window_in_front(ctx, "Export")
        && ctx.input(|i| i.key_pressed(egui::Key::Enter))
        && ctx.memory(|m| m.focused()).is_none()
        && !app.engine.is_typing()
    {
        act.go = true;
    }
    export_apply(app, ctx, act, open);
}

/// What a settings row needs besides its value.
struct RowCtx<'a> {
    doc: &'a rustfig_model::Document,
    some_hidden: bool,
    tex: bool,
    format: &'static str,
}

/// A choice as the panel shows it (`as_written`: "as written").
fn choice_text(c: &str) -> String {
    c.replace('_', " ")
}

/// One setting's row: its label and the widget its kind gives (V26). A
/// text that does not read as the setting stays in `typing`, shown red,
/// until it does.
fn setting_row(
    ui: &mut egui::Ui,
    s: &'static Setting,
    values: &mut serde_json::Map<String, Value>,
    typing: &mut std::collections::BTreeMap<&'static str, String>,
    ctx: &RowCtx<'_>,
) {
    let cur = values.get(s.key).cloned().unwrap_or_else(|| s.default.to_json());
    let text = match &cur {
        Value::String(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    };
    let mut chosen: Option<Value> = None;
    let mut set = |v: Value| chosen = Some(v);
    // Rows that only matter in some cases are grayed otherwise.
    let paper_page = values
        .get("page")
        .and_then(Value::as_str)
        .is_some_and(|p| p != "figure");
    let enabled = match s.key {
        "orientation" | "placement" | "offset" | "fit" | "pages" => paper_page,
        "overlap" => paper_page && values.get("pages").and_then(Value::as_str) == Some("tile"),
        "area" => ctx.some_hidden,
        "bounds" => ctx.some_hidden && values.get("area").and_then(Value::as_str) == Some("visible"),
        "latex_text" => ctx.tex,
        _ => true,
    };
    let disabled_why = match s.key {
        "area" | "bounds" => "Every depth is on",
        "latex_text" => "No TeX found (pdflatex or lualatex): LaTeX texts are written as text",
        _ => "Only on a paper page",
    };
    match s.kind {
        Kind::Flag => {
            ui.label("");
        }
        _ => {
            ui.label(s.label);
        }
    }
    ui.add_enabled_ui(enabled, |ui| {
        let r = match s.kind {
            Kind::Flag => {
                let mut b = cur.as_bool().unwrap_or(false);
                let r = ui.checkbox(&mut b, s.label);
                if r.changed() {
                    set(json!(b));
                }
                r
            }
            Kind::Choice(names) => {
                let shown = choice_text(&text);
                let combo = egui::ComboBox::from_id_salt(("export_setting", s.key))
                    .selected_text(&shown)
                    .show_ui(ui, |ui| {
                        for n in names {
                            if ui.selectable_label(*n == text, choice_text(n)).clicked() {
                                set(json!(n));
                            }
                        }
                    });
                combo
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, s.label));
                combo.response
            }
            Kind::Number(lo, hi) => {
                let mut n = cur.as_f64().unwrap_or(lo);
                let low = lo.min(n);
                let r = ui.add(egui::DragValue::new(&mut n).range(low..=hi));
                if r.changed() {
                    set(json!(n));
                }
                r
            }
            Kind::Color => {
                if let Some(c) =
                    crate::panels::color_menu(ui, &format!("export_{}", s.key), ctx.doc, &text, &[("none", "None")])
                {
                    set(json!(c));
                }
                ui.label("")
            }
            Kind::Text if s.key == "page" => {
                let fig_paper = ctx.doc.settings.paper.name();
                let label = |v: &str| match v {
                    "figure" => "Figure size".to_string(),
                    "paper" => format!("The figure's paper ({fig_paper})"),
                    other => other.to_string(),
                };
                let combo = egui::ComboBox::from_id_salt(("export_setting", s.key))
                    .selected_text(label(&text))
                    // All of xfig's 29 sizes at once, as its paper menu.
                    .height(crate::theme::PAPER_LIST_HEIGHT)
                    .show_ui(ui, |ui| {
                        for v in ["figure", "paper"] {
                            if ui.selectable_label(text == v, label(v)).clicked() {
                                set(json!(v));
                            }
                        }
                        for p in PaperSize::all() {
                            if ui
                                .selectable_label(text.eq_ignore_ascii_case(p.name()), p.name())
                                .clicked()
                            {
                                set(json!(p.name()));
                            }
                        }
                    });
                combo
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, s.label));
                combo.response
            }
            _ => {
                let buf = typing.entry(s.key).or_insert_with(|| text.clone());
                let bad = buf.as_str() != text;
                let mut edit = egui::TextEdit::singleline(buf).desired_width(160.0);
                if bad {
                    edit = edit.text_color(ui.visuals().error_fg_color);
                }
                let r = ui.add(edit);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, s.label));
                if r.changed() {
                    let typed = buf.clone();
                    let mut trial = values.clone();
                    trial.insert(s.key.to_string(), json!(typed.trim()));
                    let ok = rustfig_engine::export::settings::check(s, &json!(typed.trim())).is_ok()
                        && match s.key {
                            // Checked against the page names and depth lists too.
                            "page" | "depths" | "scale" | "arrowheads" => {
                                rustfig_engine::export::settings::export_params(
                                    &rustfig_engine::Engine::new(),
                                    ctx.format,
                                    &trial,
                                )
                                .is_ok()
                            }
                            _ => true,
                        };
                    if ok {
                        set(json!(typed.trim()));
                        typing.insert(s.key, typed.trim().to_string());
                    }
                }
                if !r.has_focus() && bad && !r.changed() {
                    // Leaving a field that does not read: back to the value.
                    if r.lost_focus() {
                        typing.insert(s.key, text.clone());
                    }
                }
                r
            }
        };
        r.on_hover_text(s.help).on_disabled_hover_text(disabled_why);
    });
    if let Some(v) = chosen {
        values.insert(s.key.to_string(), v);
    }
    ui.end_row();
}

/// The magnification (percent) the panel's `scale` gives, for the figure
/// size it shows: the figure's own for "figure" or a width or height.
fn export_scale_percent(settings: &serde_json::Map<String, Value>, figure: f64) -> f64 {
    settings
        .get("scale")
        .and_then(Value::as_str)
        .and_then(|t| t.trim().strip_suffix('%').or(Some(t.trim())))
        .and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|p| p.is_finite() && *p > 0.0)
        .unwrap_or(figure)
}

/// Do what the panel asked for, keep its values, and refresh the preview.
fn export_apply(app: &mut App, ctx: &egui::Context, act: ExportActions, open: bool) {
    let format = app.dialogs.export.format;
    if act.reset {
        app.run("export.settings", json!({ "format": format, "reset": true }));
        let s = rustfig_engine::export_panel::named_for(&app.engine, format);
        let st = &mut app.dialogs.export;
        st.settings = s.clone();
        st.stored = s;
        st.typing.clear();
    }
    if std::mem::take(&mut app.dialogs.export.export_on_save_off) {
        app.run("file.export_on_save", json!({ "off": true }));
        app.engine.set_status("Export on save is off.");
    }
    // Kept across sessions as soon as it changes.
    if app.dialogs.export.settings != app.dialogs.export.stored && app.dialogs.export.loaded == format {
        let v = Value::Object(app.dialogs.export.settings.clone());
        app.run("export.settings", json!({ "format": format, "settings": v }));
        let s = rustfig_engine::export_panel::named_for(&app.engine, format);
        app.dialogs.export.settings = s.clone();
        app.dialogs.export.stored = s;
    }
    if open {
        export_preview(app, ctx);
    }
    if act.go {
        let st = app.dialogs.export.clone();
        let stem = app
            .engine
            .path()
            .and_then(|p| std::path::Path::new(p).file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("figure")
            .to_string();
        let ext = language(st.format).map_or(st.format, |l| l.extension);
        let default_name = format!("{stem}.{ext}");
        let web = app.file_dialogs.is_web();
        let target = if web {
            Some(default_name.clone())
        } else {
            app.file_dialogs.save_file(DirKind::Export, &default_name, ext, &[ext])
        };
        if let Some(path) = target {
            let p = export_params(&st, &path);
            if web {
                // The browser: the files are downloads (C2).
                if crate::web_io::export(app, &p, &path) {
                    app.dialogs.export.open = false;
                }
                #[cfg_attr(target_arch = "wasm32", allow(clippy::needless_return))]
                return;
            }
            // Native: convert on a thread, the UI keeps drawing (W10-13).
            #[cfg(not(target_arch = "wasm32"))]
            {
                let after = if st.export_on_save {
                    crate::export_bg::After::Keep(p.clone())
                } else {
                    crate::export_bg::After::Off
                };
                if let Err(m) = crate::export_bg::start(app, &p, after) {
                    app.error(m);
                }
            }
        }
    }
}

/// `file.export` parameters for the export panel: the path, the language
/// and its named settings (V26). `rustfig-cli convert` sends the same.
fn export_params(st: &ExportState, path: &str) -> serde_json::Value {
    rustfig_engine::export_panel::named_request(st.format, &st.settings, path)
}

/// A small picture of the export (the PNG export at a low resolution),
/// made again only when the figure or a setting changes.
fn export_preview(app: &mut App, ctx: &egui::Context) {
    // Not for huge figures: it would stall the panel.
    if app.engine.doc().leaf_count() > 20_000 {
        app.dialogs.export.preview.error = Some("(figure too large for a preview)".into());
        app.dialogs.export.preview.texture = None;
        return;
    }
    // Nothing to export (the export command is disabled then).
    if app.engine.doc().objects.is_empty() {
        app.dialogs.export.preview.error = Some("(the drawing is empty)".into());
        app.dialogs.export.preview.texture = None;
        app.dialogs.export.preview.key.clear();
        return;
    }
    let key = {
        // Read in place: the panel's state is cloned only when a new
        // picture is made, not every frame.
        let st = &app.dialogs.export;
        format!("{}|{}|{:?}", app.engine.revision(), st.format, st.settings)
    };
    let pv = &mut app.dialogs.export.preview;
    if pv.key == key {
        return;
    }
    let first = pv.texture.is_none() && pv.error.is_none();
    if !preview_settled(&mut pv.pending, &key, first, ctx) {
        return;
    }
    pv.key = key;
    let st = app.dialogs.export.clone();
    let units = app.engine.doc().settings.units;
    let magnification = export_scale_percent(&st.settings, app.engine.doc().settings.magnification);
    let (w, h, unit) = figure_size(&app.engine.doc_bounds(), units, magnification);
    let inches = w.max(h) / if unit == "cm" { 2.54 } else { 1.0 };
    let dpi = if inches > 0.0 {
        (240.0 / inches).clamp(5.0, 300.0)
    } else {
        50.0
    };
    // The language's settings that a PNG takes, at the preview's resolution.
    let mut named: serde_json::Map<String, Value> = st
        .settings
        .iter()
        .filter(|(k, _)| rustfig_engine::export::settings::setting(k).is_some_and(|s| s.applies_to("png")))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    named.insert("resolution".into(), json!(dpi.max(10.0)));
    let p = json!({ "format": "png", "settings": named });
    let result = app
        .engine
        .execute("file.export_data", &p)
        .map_err(|e| e.message)
        .and_then(|v| {
            let b64 = v["base64"].as_str().ok_or("no picture")?.to_string();
            preview_image(&rustfig_engine::base64_decode(&b64)).ok_or_else(|| "no picture".to_string())
        });
    let preview = &mut app.dialogs.export.preview;
    match result {
        Ok(img) => {
            // No larger than the GPU takes (egui panics on a texture over
            // its maximum side; a page-sized preview reached 2589 px).
            let img = fit_texture(img, ctx.input(|i| i.max_texture_side));
            preview.texture = Some(ctx.load_texture("export_preview", img, egui::TextureOptions::LINEAR));
            preview.error = None;
        }
        Err(e) => {
            preview.texture = None;
            preview.error = Some(e);
        }
    }
}

/// The preview's PNG as an image, at most 4096 pixels a side.
fn preview_image(data: &[u8]) -> Option<egui::ColorImage> {
    let img = rustfig_engine::import::decode_picture(data).ok()?;
    let (w, h) = (usize::try_from(img.width).ok()?, usize::try_from(img.height).ok()?);
    if w > 4096 || h > 4096 {
        return None;
    }
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &img.rgba))
}

/// xfig's ExportFile (Shift-Meta-X): export with the panel's current
/// settings to the figure's name with the language's suffix, without the
/// panel; a figure not saved yet opens the panel instead.
pub fn export_now(app: &mut App) {
    let mut st = app.dialogs.export.clone();
    if st.loaded != st.format {
        st.settings = rustfig_engine::export_panel::named_for(&app.engine, st.format);
    }
    let ext = language(st.format).map_or(st.format, |l| l.extension);
    let Some(fig) = app.engine.path().map(str::to_string) else {
        app.dialogs.export.open = true;
        return;
    };
    let target = std::path::Path::new(&fig).with_extension(ext);
    let p = export_params(&st, &target.to_string_lossy());
    app.run("file.export", p);
}

fn search_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.search.open {
        return;
    }
    let mut open = true;
    // Some(false) = search, Some(true) = replace, and the update button.
    let mut action: Option<bool> = None;
    let mut update = false;
    // W10-26: Next / Previous, or a click on a result line.
    let mut step: Option<&'static str> = None;
    let mut clicked: Option<usize> = None;
    let st = &mut app.dialogs.search;
    let found = !st.found.is_empty();
    egui::Window::new("Search and Replace")
        .open(&mut open)
        .collapsible(false)
        .default_size([460.0, 320.0])
        .show(ctx, |ui| crate::dialog_body(ui, |ui| {
            egui::Grid::new("search_grid").num_columns(2).show(ui, |ui| {
                // xfig: Return in the search field searches, in the
                // replace field replaces (`w_srchrepl.c`).
                let enter =
                    |r: &egui::Response, ui: &egui::Ui| r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.label("Search for");
                let r = ui.text_edit_singleline(&mut st.find);
                if enter(&r, ui) {
                    action = Some(false);
                }
                ui.end_row();
                ui.add_enabled(found, egui::Label::new("Replace with"));
                let r = ui.add_enabled(found, egui::TextEdit::singleline(&mut st.replace));
                if enter(&r, ui) && found {
                    action = Some(true);
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut st.case_sensitive, "Case sensitive");
                ui.checkbox(&mut st.whole_word, "Whole word");
            });
            ui.horizontal(|ui| {
                if ui
                    .button("Next")
                    .on_hover_text("Select the next text that matches and show it")
                    .clicked()
                {
                    step = Some("next");
                }
                if ui
                    .button("Previous")
                    .on_hover_text("Select the previous text that matches and show it")
                    .clicked()
                {
                    step = Some("previous");
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Search").clicked() {
                    action = Some(false);
                }
                if ui.add_enabled(found, egui::Button::new("Replace")).clicked() {
                    action = Some(true);
                }
                if ui
                    .add_enabled(found, egui::Button::new("Update settings"))
                    .on_hover_text("Give the found texts the attribute panel's font, size, color and flags (xfig: UPDATE settings)")
                    .clicked()
                {
                    update = true;
                }
            });
            ui.label(if st.message.is_empty() {
                "Enter search string and press \"Search\""
            } else {
                st.message.as_str()
            });
            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                for (i, line) in st.results.iter().enumerate() {
                    let r = ui.selectable_label(false, egui::RichText::new(line).monospace());
                    if r.on_hover_text("Click to select this text and show it").clicked() {
                        clicked = Some(i);
                    }
                }
            });
        }));
    app.dialogs.search.open = open;
    if update {
        let ids = app.dialogs.search.found.clone();
        if app.run("object.update", json!({ "ids": ids })).is_some() {
            let n = ids.len();
            app.dialogs.search.message = format!("{n} object{} updated", if n == 1 { "" } else { "s" });
            app.dialogs.search.found.clear();
        }
    }
    if let Some(i) = clicked {
        if let Some(id) = app.dialogs.search.result_ids.get(i).copied() {
            if app.run("edit.show_object", json!({ "id": id })).is_some() {
                app.dialogs.search.message = format!("Match {} of {}", i + 1, app.dialogs.search.results.len());
            }
        }
    }
    if let Some(dir) = step {
        let st = &app.dialogs.search;
        let p = json!({"find": st.find, "case_sensitive": st.case_sensitive, "whole_word": st.whole_word, "direction": dir});
        if let Some(r) = app.run("edit.search_step", p) {
            let count = r.get("count").and_then(Value::as_u64).unwrap_or(0);
            let d = &mut app.dialogs.search;
            if count == 0 {
                d.message = "No match".to_string();
            } else {
                let index = r.get("index").and_then(Value::as_u64).unwrap_or(0);
                d.message = format!("Match {index} of {count}");
                d.found = r.get("id").and_then(Value::as_u64).map(|i| vec![i]).unwrap_or_default();
            }
        }
    }
    if let Some(replace) = action {
        let st = app.dialogs.search.clone();
        if replace && st.replace.is_empty() && !st.empty_warned {
            // xfig asks for a second click before removing the found string.
            app.dialogs.search.empty_warned = true;
            app.dialogs.search.message = "Click \"Replace\" again if you want remove \"Search for\" string".to_string();
            return;
        }
        // Replace works on what the last search found: search first.
        let mut p = json!({"find": st.find, "case_sensitive": st.case_sensitive, "whole_word": st.whole_word});
        if replace {
            p["replace"] = json!(st.replace);
        }
        if let Some(r) = app.run("edit.search_replace", p) {
            let m = r.get("matches").and_then(Value::as_u64).unwrap_or(0);
            let n = r.get("replaced").and_then(Value::as_u64).unwrap_or(0);
            let d = &mut app.dialogs.search;
            d.empty_warned = false;
            if replace {
                d.message = format!("{n} object{} replaced", if n == 1 { "" } else { "s" });
                d.results.clear();
                d.result_ids.clear();
                d.found.clear();
            } else {
                d.results = r
                    .get("texts")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|t| {
                                let x = t.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                                let y = t.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                                let text = t.get("text").and_then(Value::as_str).unwrap_or("");
                                let (u, per) = if app.engine.doc().settings.units == rustfig_model::Units::Metric {
                                    ("cm", 450.0)
                                } else {
                                    ("in", 1200.0)
                                };
                                format!("[x={:4.1}{u} y={:4.1}{u}] {text}", x / per, y / per)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                d.result_ids = r
                    .get("texts")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|t| t.get("id").and_then(Value::as_u64).unwrap_or(0))
                            .collect()
                    })
                    .unwrap_or_default();
                d.found = r
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default();
                d.message = if m == 0 {
                    "No match".to_string()
                } else {
                    format!(
                        "{m} line{} match{}",
                        if m == 1 { "" } else { "s" },
                        if m == 1 { "es" } else { "" }
                    )
                };
            }
        }
    }
}

/// Page setup closed while its preamble field still had the focus: what
/// was typed is kept, not lost.
fn keep_figure_preamble_draft(app: &mut App, ctx: &egui::Context) {
    let id = egui::Id::new(FIGURE_PREAMBLE_DRAFT);
    if let Some(draft) = ctx.data_mut(|d| d.remove_temp::<String>(id)) {
        if draft != app.engine.doc().latex_preamble {
            app.run("doc.set_latex_preamble", json!({ "preamble": draft }));
        }
    }
}

fn settings_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.settings_open {
        keep_figure_preamble_draft(app, ctx);
        return;
    }
    let mut open = true;
    let mut cmds: Vec<(&str, Value)> = Vec::new();
    egui::Window::new("Page setup")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| page_setup_body(app, ui, &mut cmds))
        });
    for (c, p) in cmds {
        app.run(c, p);
    }
    app.dialogs.settings_open = open;
    if !open {
        keep_figure_preamble_draft(app, ctx);
    }
}

/// Page setup's fields (paper, orientation, magnification, the figure's
/// preamble): in the Page setup dialog and the side panel's Figure tab.
pub(crate) fn page_setup_body(app: &App, ui: &mut egui::Ui, cmds: &mut Vec<(&str, Value)>) {
    let s = app.engine.doc().settings.clone();
    let preamble = app.engine.doc().latex_preamble.clone();
    egui::Grid::new("settings_grid")
        .num_columns(2)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            ui.label("Paper");
            egui::ComboBox::from_id_salt("paper")
                // All of xfig's 29 sizes at once, as its paper menu.
                .height(crate::theme::PAPER_LIST_HEIGHT)
                .selected_text(s.paper.name())
                .show_ui(ui, |ui| {
                    for p in PaperSize::all() {
                        if ui.selectable_label(p == s.paper, p.name()).clicked() {
                            cmds.push(("doc.set_paper", json!({"paper": p.name()})));
                        }
                    }
                });
            ui.end_row();
            ui.label("Orientation");
            if ui.button(format!("{:?} (toggle)", s.orientation)).clicked() {
                cmds.push(("doc.toggle_orientation", json!({})));
            }
            ui.end_row();
            ui.label("Magnification");
            // While a drag lasts the value is a draft; its end is one
            // command (one undo step, as the print dialog's field).
            let draft = egui::Id::new("page_setup_magnification");
            let mut m = ui.data(|d| d.get_temp::<f64>(draft)).unwrap_or(s.magnification);
            let r = ui.add(egui::DragValue::new(&mut m).range(1.0..=10000.0).suffix(" %"));
            if r.dragged() {
                ui.data_mut(|d| d.insert_temp(draft, m));
            } else if r.changed() || r.drag_stopped() {
                ui.data_mut(|d| d.remove_temp::<f64>(draft));
                if (m - s.magnification).abs() > 1e-9 {
                    cmds.push(("doc.set_magnification", json!({"magnification": m})));
                }
            }
            ui.end_row();
        });
    ui.separator();
    figure_preamble_editor(&preamble, ui, cmds);
}

/// Where Page setup keeps the preamble being typed.
const FIGURE_PREAMBLE_DRAFT: &str = "page_setup_figure_preamble";

/// Page setup's field for the figure's own LaTeX preamble (F13), saved in
/// its file and typeset after the global one; set when the field is left.
fn figure_preamble_editor(saved: &str, ui: &mut egui::Ui, cmds: &mut Vec<(&str, Value)>) {
    let id = egui::Id::new(FIGURE_PREAMBLE_DRAFT);
    let mut draft: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| saved.to_string());
    ui.label("LaTeX preamble of this figure (saved in its file; its LaTeX texts get no other):");
    let field = ui.add(
        egui::TextEdit::multiline(&mut draft)
            .code_editor()
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text("\\newcommand{\\vect}[1]{\\mathbf{#1}}"),
    );
    field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Figure LaTeX preamble"));
    if field.lost_focus() && draft != saved {
        cmds.push(("doc.set_latex_preamble", json!({ "preamble": draft })));
    }
    // A field not being edited follows the figure (undo, another file).
    if !field.has_focus() && !field.lost_focus() {
        draft = saved.to_string();
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
}

fn commands_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.commands_open {
        return;
    }
    let mut open = true;
    let filter = &mut app.dialogs.command_filter;
    egui::Window::new("Commands")
        .open(&mut open)
        .default_size([520.0, 420.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Filter");
                ui.text_edit_singleline(filter);
            });
            ui.separator();
            let f = filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("cmd_grid").striped(true).num_columns(3).show(ui, |ui| {
                    for c in rustfig_engine::cmd::all() {
                        if !f.is_empty() && !c.id.contains(&f) && !c.label.to_lowercase().contains(&f) {
                            continue;
                        }
                        ui.monospace(c.id);
                        ui.label(c.label);
                        ui.label(menus::display_shortcut(crate::keymap::shortcut(c.id)));
                        ui.end_row();
                    }
                    for c in menus::UI_COMMANDS {
                        if !f.is_empty() && !c.id.contains(&f) && !c.label.to_lowercase().contains(&f) {
                            continue;
                        }
                        ui.monospace(c.id);
                        ui.label(c.label);
                        ui.label(menus::display_shortcut(crate::keymap::shortcut(c.id)));
                        ui.end_row();
                    }
                });
            });
        });
    app.dialogs.commands_open = open;
}

fn messages_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.messages_open {
        return;
    }
    let mut open = true;
    let tk = crate::theme::Tokens::for_dark(ctx.style().visuals.dark_mode);
    let mut dismiss = false;
    let mut copy = false;
    egui::Window::new("Messages")
        .open(&mut open)
        .default_size([460.0, 260.0])
        .show(ctx, |ui| {
            // xfig's message window has Dismiss and Clear (`w_msgpanel.c`).
            ui.horizontal(|ui| {
                if ui.button("Dismiss").clicked() {
                    dismiss = true;
                }
                if ui.button("Clear").clicked() {
                    app.messages.clear();
                }
                if ui
                    .button("Copy")
                    .on_hover_text("Copy the listed messages to the clipboard")
                    .clicked()
                {
                    copy = true;
                }
                ui.separator();
                for l in crate::messages::Level::ALL {
                    let mut on = app.dialogs.message_levels.shows(l);
                    let label = match l {
                        crate::messages::Level::Info => "Info",
                        crate::messages::Level::Warning => "Warning",
                        crate::messages::Level::Error => "Error",
                    };
                    if ui.checkbox(&mut on, label).changed() {
                        app.dialogs.message_levels.set(l, on);
                    }
                }
            });
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                if app.messages.is_empty() {
                    ui.label("No messages yet.");
                }
                let shown = crate::messages::filtered(&app.messages, &app.dialogs.message_levels);
                if !app.messages.is_empty() && shown.is_empty() {
                    ui.label("No messages at the chosen levels.");
                }
                for m in shown {
                    let c = tk.message_color(m.level, ui.visuals().text_color());
                    ui.label(egui::RichText::new(&m.text).color(c));
                }
            });
        });
    if copy {
        let text = crate::messages::as_text(&crate::messages::filtered(&app.messages, &app.dialogs.message_levels));
        ctx.copy_text(text);
    }
    // xfig's Return dismisses the message panel (`w_msgpanel.c`).
    let enter = window_in_front(ctx, "Messages")
        && ctx.input(|i| i.key_pressed(egui::Key::Enter))
        && ctx.memory(|m| m.focused()).is_none();
    app.dialogs.messages_open = open && !dismiss && !(enter && !app.engine.is_typing());
}

/// Help > About RustFig: the start screen's card with the license and
/// xfig's copyrights (`w_help.c` lists them too).
fn about_dialog(app: &mut App, ctx: &egui::Context) {
    crate::splash::show_about(&mut app.dialogs.about_open, ctx);
}

/// The question asked before a PDF with several pages is opened or merged.
#[derive(Debug, Clone)]
pub struct PdfPageQuery {
    pub path: String,
    pub merge: bool,
    pub pages: usize,
    pub page: usize,
    /// The other parameters of the command (the Figure Offset).
    pub params: serde_json::Value,
}

/// Open or merge `path`; a PDF with more than one page first asks which page
/// (G5). Returns the command's result when it ran now.
pub fn open_or_merge(app: &mut App, path: &str, merge: bool, params: serde_json::Value) -> Option<serde_json::Value> {
    if path.to_ascii_lowercase().ends_with(".pdf") {
        if let Ok(r) = app.engine.execute("file.pdf_pages", &json!({"path": path})) {
            let pages = r["pages"].as_u64().unwrap_or(1) as usize;
            if pages > 1 && r["embedded"] != json!(true) && params.get("page").is_none() {
                app.dialogs.pdf_page = Some(PdfPageQuery {
                    path: path.to_string(),
                    merge,
                    pages,
                    page: 1,
                    params,
                });
                return None;
            }
        }
    }
    let mut p = params;
    p["path"] = json!(path);
    let r = app.run(if merge { "file.merge" } else { "file.open" }, p)?;
    if r["imported"] == json!(true) || merge {
        if let Some(w) = r["warnings"].as_array().filter(|w| !w.is_empty()) {
            let w: Vec<&str> = w.iter().filter_map(|x| x.as_str()).collect();
            app.warn(format!("Import: {}", w.join("; ")));
        }
    }
    Some(r)
}

fn pdf_page_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut q) = app.dialogs.pdf_page.clone() else {
        return;
    };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("pdf_page")).show(ctx, |ui| {
        ui.heading(if q.merge { "Merge PDF page" } else { "Open PDF page" });
        ui.label(format!("The PDF has {} pages. Which one?", q.pages));
        ui.horizontal(|ui| {
            ui.label("Page");
            let r = ui.add(egui::DragValue::new(&mut q.page).range(1..=q.pages).speed(0.2));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "PDF page"));
            ui.weak(format!("of {}", q.pages));
        });
        ui.horizontal(|ui| {
            if ui.button("OK").clicked() {
                choice = Some(true);
            }
            if ui.button("Cancel").clicked() {
                choice = Some(false);
            }
        });
    });
    // Escape is Cancel, as the panels' Escape.
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(false);
    }
    match choice {
        Some(true) => {
            app.dialogs.pdf_page = None;
            let mut p = q.params.clone();
            p["page"] = json!(q.page);
            open_or_merge(app, &q.path, q.merge, p);
            crate::tabs::open_finished(app);
        }
        Some(false) => {
            app.dialogs.pdf_page = None;
            // The tab made for the PDF goes again.
            crate::tabs::open_finished(app);
        }
        None => app.dialogs.pdf_page = Some(q),
    }
}

fn unsaved_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(action) = app.pending.clone() else { return };
    let mut choice = None;
    egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
        ui.heading("Save changes?");
        let name = app
            .engine
            .path()
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .map_or_else(|| "The untitled drawing".to_string(), |n| format!("\"{n}\""));
        ui.label(format!("{name} has unsaved changes."));
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                choice = Some(0);
            }
            if ui.button("Discard").clicked() {
                choice = Some(1);
            }
            if ui.button("Cancel").clicked() {
                choice = Some(2);
            }
        });
    });
    // Escape is Cancel, as the panels' Escape.
    if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(2);
    }
    match choice {
        Some(0) => {
            app.pending = None;
            if matches!(action, crate::Pending::Quit) {
                // Answered: a Save Part leaves it modified, but Quit goes on.
                let uid = crate::tabs::active_uid(app);
                app.tabs.quit_discarded.push(uid);
            }
            app.run("app.save", json!({}));
            if app.dialogs.save_scope.is_some() || app.dialogs.pack_fonts.is_some() {
                // The Save All / Save Part or the fonts query is up: go on after it.
                app.after_save = Some(action);
            } else if !app.engine.is_modified() {
                app.do_pending(action);
            }
        }
        Some(1) => {
            app.pending = None;
            if matches!(action, crate::Pending::Quit) {
                let uid = crate::tabs::active_uid(app);
                app.tabs.quit_discarded.push(uid);
            }
            app.do_pending(action);
        }
        Some(2) => {
            app.pending = None;
            app.tabs.quit_discarded.clear();
        }
        _ => {}
    }
}

// ---- picture panel (W10-16, W10-20) -------------------------------------

/// Load the typed (or dropped, or browsed) file into the picture: undoable
/// by Cancel like the live changes.
fn picture_set_file(app: &mut App, st: &mut EditState) {
    // The live step is taken back first, so the file step lies below it;
    // the next frame applies the panel's values again on top.
    revert_live(app, st);
    st.last = None;
    let p = json!({"id": st.id.0, "path": st.picture_file});
    if app.run("picture.set_file", p).is_some() {
        st.file_steps += 1;
        let pic = match app.engine.doc().get(st.id).map(|o| &o.kind) {
            Some(ObjectKind::Polyline(pl)) => pl.picture.clone(),
            _ => None,
        };
        if let Some(pic) = pic {
            st.refresh_picture(&pic);
        }
    }
}

/// The thumbnail's texture: the image sampled down to at most 128 pixels.
fn picture_thumb(ctx: &egui::Context, st: &mut EditState) -> Option<egui::TextureHandle> {
    if st.picture_thumb.is_none() {
        let img = st.picture_image.as_ref()?;
        let (w, h) = (img.width as usize, img.height as usize);
        if w == 0 || h == 0 || img.rgba.len() < w.checked_mul(h)?.checked_mul(4)? {
            return None;
        }
        let k = (w.max(h) / 128).max(1);
        let (tw, th) = (w / k, h / k);
        let mut px = Vec::with_capacity(tw * th);
        for y in 0..th {
            for x in 0..tw {
                let i = ((y * k) * w + x * k) * 4;
                let c = img.rgba.get(i..i + 4)?;
                px.push(egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
            }
        }
        let ci = egui::ColorImage {
            size: [tw, th],
            source_size: egui::vec2(tw as f32, th as f32),
            pixels: px,
        };
        st.picture_thumb = Some(Thumb(ctx.load_texture(
            "picture_thumb",
            ci,
            egui::TextureOptions::LINEAR,
        )));
    }
    st.picture_thumb.as_ref().map(|t| t.0.clone())
}

/// The picture panel's rows (xfig's `e_edit.c` picture fields).
fn picture_rows(ui: &mut egui::Ui, ctx: &egui::Context, app: &mut App, st: &mut EditState, scale: f64) {
    use rustfig_engine::cmd::picture::{resize_corner, rotation_of, with_rotation, Resize};
    let info = st.picture_info.clone();
    rl(ui, "Picture filename");
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.picture_file).desired_width(220.0))
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Picture filename"));
        if ui.button("Reread").clicked() {
            picture_set_file(app, st);
        }
        let missing = info.as_ref().is_some_and(|i| !i.exists);
        if ui.button(if missing { "Relink" } else { "Browse" }).clicked() {
            if app.file_dialogs.is_web() {
                // The picker answers later; the panel takes the file then.
                app.web_pick(crate::web_io::WebPurpose::PictureRelink, "Pictures", PICTURE_EXTS);
            } else if let Some(f) = app.file_dialogs.pick_file(DirKind::Picture, "Pictures", PICTURE_EXTS) {
                st.picture_file = f;
                picture_set_file(app, st);
            }
        }
    });
    ui.end_row();
    if let Some(i) = &info {
        if !i.exists {
            rl(ui, "");
            let tk = crate::theme::Tokens::for_dark(ui.visuals().dark_mode);
            ui.colored_label(tk.error, "File not found: use Relink, or drop a file here");
            ui.end_row();
        }
        rl(ui, "Type");
        rl(ui, &i.kind);
        ui.end_row();
        rl(ui, "Size (pixels)");
        rl(ui, format!("{} x {}", i.width, i.height));
        ui.end_row();
        rl(ui, "Colors");
        ui.label(if i.colors > 256 {
            "more than 256".to_string()
        } else {
            i.colors.to_string()
        });
        ui.end_row();
        rl(ui, "Transparent color");
        rl(ui, if i.transparent { "yes" } else { "none" });
        ui.end_row();
    }
    if let Some(tex) = picture_thumb(ctx, st) {
        rl(ui, "Preview");
        let s = tex.size_vec2();
        ui.image((tex.id(), s))
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Picture thumbnail"));
        ui.end_row();
    }
    let (w, h) = info.as_ref().map(|i| (i.width, i.height)).unwrap_or((0, 0));
    if let Geo::Corners([a, b]) = &mut st.geo {
        let (pa, pb) = (
            rustfig_geom::Point::new(a[0], a[1]),
            rustfig_geom::Point::new(b[0], b[1]),
        );
        let mut rot = rotation_of(pa, pb);
        ui.label("Width");
        let mut wd = (b[0] - a[0]).abs();
        let wd0 = wd;
        ui.horizontal(|ui| {
            coord(ui, &mut wd, scale);
            ui.label("Length");
            let mut ln = (b[1] - a[1]).abs();
            let before = ln;
            coord(ui, &mut ln, scale);
            if ln != before && ln > 0.0 {
                b[1] = a[1] + if b[1] < a[1] { -ln } else { ln };
            }
        });
        if wd != wd0 && wd > 0.0 {
            b[0] = a[0] + if b[0] < a[0] { -wd } else { wd };
        }
        ui.end_row();
        rl(ui, "Rotation");
        let rot0 = rot;
        egui::ComboBox::from_id_salt("edit_pic_rotation")
            .selected_text(format!("{rot}"))
            .show_ui(ui, |ui| {
                for r in [0, 90, 180, 270] {
                    ui.selectable_value(&mut rot, r, format!("{r}"));
                }
            });
        if rot != rot0 {
            if let Some(q) = with_rotation(pa, rustfig_geom::Point::new(b[0], b[1]), rot) {
                *b = [q.x, q.y];
            }
        }
        ui.end_row();
        let orig = if w > 0 { f64::from(h) / f64::from(w) } else { 0.0 };
        let cur = if (b[0] - a[0]).abs() > 0.0 {
            (b[1] - a[1]).abs() / (b[0] - a[0]).abs()
        } else {
            0.0
        };
        ui.label("h/w ratio");
        rl(ui, format!("{orig:.1} (original), {cur:.1} (now)"));
        ui.end_row();
        // Two grid rows: a wrapping row inside a grid cell spills into the
        // next row's label.
        let mut mode = None;
        ui.label("Size");
        ui.horizontal(|ui| {
            if ui.button("Shrink to orig").clicked() {
                mode = Some(Resize::Shrink);
            }
            if ui.button("Expand to orig").clicked() {
                mode = Some(Resize::Expand);
            }
            if ui.button("Use original size").clicked() {
                mode = Some(Resize::Original);
            }
        });
        ui.end_row();
        rl(ui, "");
        ui.horizontal(|ui| {
            if ui.button("Scale by %").clicked() {
                mode = Some(Resize::Percent(st.picture_percent));
            }
            if let Some(v) = number_popup(
                ui,
                "edit_picture_percent",
                "Scale",
                st.picture_percent,
                &spec::SCALE_PERCENT,
            ) {
                st.picture_percent = v;
            }
        });
        ui.end_row();
        if let Some(m) = mode {
            let (pa, pb) = (
                rustfig_geom::Point::new(a[0], a[1]),
                rustfig_geom::Point::new(b[0], b[1]),
            );
            if let Some(q) = resize_corner(m, pa, pb, st.flipped, w, h) {
                *b = [q.x, q.y];
            }
        }
    }
    ui.label("Orientation");
    ui.checkbox(&mut st.flipped, "Flipped about diagonal");
    ui.end_row();
    if info.as_ref().is_some_and(|i| i.kind == "XBM") {
        rl(ui, "XBM pen color");
        if let Some(c) = color_combo(ui, "edit_xbm_pen", app.engine.doc(), st.pen) {
            st.pen = c;
        }
        ui.end_row();
    }
    ui.label("");
    ui.horizontal(|ui| {
        if ui.button("Edit Image").clicked() {
            app.run("picture.edit_image", json!({"id": st.id.0}));
        }
        // G6: only a PDF picture (by content) can become objects.
        let pdf = info.as_ref().is_some_and(|i| i.exists && i.kind == "PDF");
        if ui
            .add_enabled(pdf, egui::Button::new("Import as objects"))
            .on_hover_text("Replace the picture by the objects of its PDF page (PDF pictures only)")
            .clicked()
        {
            st.import_objects = true;
        }
    });
    ui.end_row();
}

#[cfg(test)]
mod tests {
    /// V5: the browser's Save As name follows the Packed box.
    #[test]
    fn web_save_as_names_follow_packed() {
        let n = |name: &str, packed| {
            super::WebSaveAs {
                name: name.into(),
                packed,
            }
            .file_name()
        };
        assert_eq!(n("a.fig", true), "a.figz");
        assert_eq!(n("a.figz", false), "a.fig");
        assert_eq!(n("a.FIG", true), "a.figz");
        assert_eq!(n("notes", false), "notes.fig");
        assert_eq!(n("  ", true), "figure.figz");
        assert_eq!(n(".figz", false), "figure.fig");
        assert_eq!(n("a.fig.gz", false), "a.fig.gz");
        assert_eq!(n("a.fig.gz", true), "a.fig.gz.figz");
        assert!(super::WebSaveAs::new("x.figz").packed);
        assert!(!super::WebSaveAs::new("x.fig").packed);
    }

    /// The export dialog lists every language once, the common modern ones
    /// first and the legacy ones last.
    #[test]
    fn export_languages_modern_first_each_once() {
        let order = super::export_language_order();
        assert_eq!(order.len(), super::LANGUAGES.len());
        for l in super::LANGUAGES {
            assert_eq!(order.iter().filter(|(_, o)| o.id == l.id).count(), 1, "{}", l.id);
        }
        let ids: Vec<&str> = order.iter().map(|(_, l)| l.id).collect();
        assert_eq!(&ids[..3], ["pdf", "png", "svg"]);
        assert_eq!(order.first().and_then(|(h, _)| *h), Some("Common"));
        let pos = |id: &str| ids.iter().position(|x| *x == id).unwrap();
        assert!(pos("png") < pos("tikz") && pos("tikz") < pos("emf"));
        for retired in ["ps", "eps", "epic", "xbm", "gif", "pstex"] {
            assert!(!ids.contains(&retired), "{retired}");
        }
    }

    #[test]
    fn picture_picker_offers_xfigs_picture_types() {
        for ext in ["pdf", "gif", "pcx", "ppm", "tif", "xbm", "jpg", "png", "xpm", "gz"] {
            assert!(super::PICTURE_EXTS.contains(&ext), "{ext}");
        }
        for ext in ["eps", "ps", "epsi"] {
            assert!(!super::PICTURE_EXTS.contains(&ext), "{ext}");
        }
    }
}

#[cfg(test)]
mod typed_coord_tests {
    use super::typed_coord;

    /// RV34: a coordinate field keeps only finite values in range.
    #[test]
    fn only_finite_coordinates_in_range() {
        assert_eq!(typed_coord(1.5, 1200.0), Some(1800.0));
        assert_eq!(typed_coord(1.2345, 1200.0), Some(1481.0));
        assert_eq!(typed_coord(f64::INFINITY, 1200.0), None);
        assert_eq!(typed_coord(f64::NAN, 1.0), None);
        assert_eq!(typed_coord(1e300, 1200.0), Some(1.0e7));
        assert_eq!(typed_coord(-1e300, 1200.0), Some(-1.0e7));
    }
}

#[cfg(test)]
mod preview_delay_tests {
    use super::preview_settled;

    /// RV20: a preview larger than the GPU's maximum side is shrunk.
    #[test]
    fn previews_fit_the_texture_limit() {
        let img = egui::ColorImage::new([2589, 2000], vec![egui::Color32::RED; 2589 * 2000]);
        let small = super::fit_texture(img, 2048);
        assert!(small.size[0] <= 2048 && small.size[1] <= 2048, "{:?}", small.size);
        assert_eq!(small.pixels.len(), small.size[0] * small.size[1]);
        let img = egui::ColorImage::new([10, 4], vec![egui::Color32::RED; 40]);
        assert_eq!(super::fit_texture(img, 2048).size, [10, 4]);
    }

    /// RV13: a preview is made at once when nothing is shown, then only once
    /// the settings stay unchanged for PREVIEW_DELAY (each keystroke made a
    /// whole export on the UI thread before).
    #[test]
    fn previews_wait_for_the_settings_to_settle() {
        let ctx = egui::Context::default();
        let at = |t: f64| {
            let input = egui::RawInput {
                time: Some(t),
                ..Default::default()
            };
            let _ = ctx.run(input, |_| {});
        };
        let mut pending = None;
        at(0.0);
        assert!(preview_settled(&mut pending, "a", true, &ctx), "the first at once");
        assert!(!preview_settled(&mut pending, "b", false, &ctx));
        at(0.1);
        assert!(!preview_settled(&mut pending, "b", false, &ctx));
        at(0.2);
        assert!(
            !preview_settled(&mut pending, "c", false, &ctx),
            "changed again: the wait starts over"
        );
        at(0.45);
        assert!(!preview_settled(&mut pending, "c", false, &ctx));
        at(0.55);
        assert!(preview_settled(&mut pending, "c", false, &ctx));
        assert!(pending.is_none());
    }
}
