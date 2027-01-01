//! The current drawing attributes (xfig's indicator panel) and grid/snap modes.

use rustfig_geom::Point;
use rustfig_model::{Arrow, CapStyle, Color, JoinStyle, Justify, LineKind, Object, ObjectKind, PolyKind, Style, Units};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::view::UnitScale;

/// The attribute buttons that carry an update flag in Update mode (xfig's
/// `I_UPDATEMASK`, `w_indpanel.h`; `cur_updatemask` in `mode.c`). Only the
/// attributes whose flag is on are copied by Update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateFlag {
    TextJust,
    Font,
    FontSize,
    PenColor,
    FillColor,
    FillStyle,
    LineStyle,
    JoinStyle,
    CapStyle,
    LineWidth,
    Depth,
    TextAngle,
    TextFlags,
    ArrowMode,
    ArrowType,
    ArrowSize,
    BoxRadius,
    ArcType,
}

impl UpdateFlag {
    pub const ALL: [UpdateFlag; 18] = [
        UpdateFlag::TextJust,
        UpdateFlag::Font,
        UpdateFlag::FontSize,
        UpdateFlag::PenColor,
        UpdateFlag::FillColor,
        UpdateFlag::FillStyle,
        UpdateFlag::LineStyle,
        UpdateFlag::JoinStyle,
        UpdateFlag::CapStyle,
        UpdateFlag::LineWidth,
        UpdateFlag::Depth,
        UpdateFlag::TextAngle,
        UpdateFlag::TextFlags,
        UpdateFlag::ArrowMode,
        UpdateFlag::ArrowType,
        UpdateFlag::ArrowSize,
        UpdateFlag::BoxRadius,
        UpdateFlag::ArcType,
    ];

    /// The flag's name as commands take it (`"line_width"`).
    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    pub fn from_name(n: &str) -> Option<UpdateFlag> {
        UpdateFlag::ALL.iter().copied().find(|f| f.name() == n)
    }

    /// What the flag covers, in words, for the "Update will change" checklist.
    pub fn label(self) -> &'static str {
        match self {
            UpdateFlag::TextJust => "text justification",
            UpdateFlag::Font => "font",
            UpdateFlag::FontSize => "text size",
            UpdateFlag::PenColor => "pen color",
            UpdateFlag::FillColor => "fill color",
            UpdateFlag::FillStyle => "fill style",
            UpdateFlag::LineStyle => "line style",
            UpdateFlag::JoinStyle => "join style",
            UpdateFlag::CapStyle => "cap style",
            UpdateFlag::LineWidth => "line width",
            UpdateFlag::Depth => "depth",
            UpdateFlag::TextAngle => "text/ellipse angle",
            UpdateFlag::TextFlags => "text flags",
            UpdateFlag::ArrowMode => "arrow mode",
            UpdateFlag::ArrowType => "arrow type",
            UpdateFlag::ArrowSize => "arrow size",
            UpdateFlag::BoxRadius => "box curve",
            UpdateFlag::ArcType => "arc type",
        }
    }
}

/// Grid spacing / point positioning steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SnapMode {
    /// Free positioning.
    Any,
    /// 1/16 inch or 1 mm.
    Fine,
    /// 1/8 inch or 2 mm.
    #[default]
    Small,
    /// 1/4 inch or 5 mm.
    Medium,
    /// 1/2 inch or 1 cm.
    Large,
    /// 1 inch or 2 cm.
    Coarse,
}

impl SnapMode {
    pub const ALL: [SnapMode; 6] = [
        SnapMode::Any,
        SnapMode::Fine,
        SnapMode::Small,
        SnapMode::Medium,
        SnapMode::Large,
        SnapMode::Coarse,
    ];

    /// Step in Fig units (0 for free positioning), before the user scale.
    /// Ported from xfig's `posn_rnd` (mode.c; xfig license, `LICENSE-xfig`);
    /// the visible grid's steps, `grid_spacing`, are the same table's last
    /// four columns.
    pub fn step(self, unit: impl Into<GridUnit>) -> f64 {
        let i = self as usize;
        let row: [f64; 6] = match unit.into() {
            GridUnit::Mm => [0.0, 45.0, 90.0, 225.0, 450.0, 900.0],
            GridUnit::Sixteenth => [0.0, 75.0, 150.0, 300.0, 600.0, 1200.0],
            GridUnit::Tenth => [0.0, 60.0, 120.0, 240.0, 600.0, 1200.0],
        };
        row.get(i).copied().unwrap_or(0.0)
    }

    /// The step as the indicator names it (xfig's `grid_name`, mode.c).
    pub fn label(self, unit: impl Into<GridUnit>) -> &'static str {
        const NAMES: [[&str; 6]; 3] = [
            ["any", "1 mm", "2 mm", "5 mm", "1 cm", "2 cm"],
            ["any", "1/16 in", "1/8 in", "1/4 in", "1/2 in", "1 in"],
            ["any", "0.05 in", "0.1 in", "0.2 in", "0.5 in", "1 in"],
        ];
        let row = match unit.into() {
            GridUnit::Mm => 0,
            GridUnit::Sixteenth => 1,
            GridUnit::Tenth => 2,
        };
        NAMES
            .get(row)
            .and_then(|r| r.get(self as usize))
            .copied()
            .unwrap_or("any")
    }

    /// The grid or positioning step in Fig units with the user scale applied
    /// (xfig's `setup_grid`, w_grid.c: `grid_spacing / userscale`, in tenths
    /// of an inch whenever an inch drawing has a scale other than 1).
    pub fn scaled_step(self, units: Units, scale: &UnitScale) -> f64 {
        self.step(GridUnit::rounding(units, scale)) / user_scale(scale)
    }

    /// xfig's `point_spacing` (w_canvas.c): the positioning step as a whole
    /// number of Fig units. 0 or 1 means points are not rounded (a large
    /// user scale, xfig ticket #144).
    pub fn point_spacing(self, units: Units, scale: &UnitScale) -> f64 {
        let s = self.scaled_step(units, scale).trunc();
        if s.is_finite() && s > 0.0 {
            s
        } else {
            0.0
        }
    }
}

/// xfig's grid units (`cur_gridunit`, mode.h): the rows of the step tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridUnit {
    /// Millimeters (`MM_UNIT`).
    Mm,
    /// Fractions of an inch, down to 1/16 (`FRACT_UNIT`).
    Sixteenth,
    /// Decimal inches, down to 0.05 (`TENTH_UNIT`).
    Tenth,
}

impl From<Units> for GridUnit {
    fn from(u: Units) -> Self {
        match u {
            Units::Inches => GridUnit::Sixteenth,
            Units::Metric => GridUnit::Mm,
        }
    }
}

impl GridUnit {
    /// The unit the rulers show (xfig's `cur_gridunit`, set in w_rulers.c):
    /// metric, or inches as fractions or decimals.
    pub fn named(units: Units, scale: &UnitScale) -> GridUnit {
        match units {
            Units::Inches if scale.decimal_inches => GridUnit::Tenth,
            u => u.into(),
        }
    }

    /// The unit positioning and the grid use (xfig's `point_spacing` and
    /// `setup_grid`): also tenths when an inch drawing's user scale is not 1.
    pub fn rounding(units: Units, scale: &UnitScale) -> GridUnit {
        match units {
            Units::Inches if user_scale(scale) != 1.0 => GridUnit::Tenth,
            u => GridUnit::named(u, scale),
        }
    }
}

/// The user scale (xfig's `appres.userscale`), 1 when not a usable number.
fn user_scale(scale: &UnitScale) -> f64 {
    if scale.factor.is_finite() && scale.factor > 0.0 {
        scale.factor
    } else {
        1.0
    }
}

/// Visible grid (None hides it).
pub type GridMode = Option<SnapMode>;

/// Smart links (xfig's `cur_linkmode`): whether the end points of lines
/// attached to a moved shape follow it, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LinkMode {
    /// Do not adjust links.
    #[default]
    Off,
    /// Move the attached end point with the box.
    Move,
    /// Move the attached end point and slide the point before it so the
    /// last segment stays axis-aligned (xfig's SMART_SLIDE).
    Slide,
}

impl LinkMode {
    pub const ALL: [LinkMode; 3] = [LinkMode::Off, LinkMode::Move, LinkMode::Slide];
}

/// Where a new text's anchor point lies on the text (plan Q8): `Baseline`
/// is xfig's (the point is the baseline at the justification), `Top` and
/// `Middle` take the point as the top or the vertical middle of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAnchor {
    #[default]
    Baseline,
    Middle,
    Top,
}

impl TextAnchor {
    pub const ALL: [TextAnchor; 3] = [TextAnchor::Top, TextAnchor::Middle, TextAnchor::Baseline];

    pub fn name(self) -> &'static str {
        match self {
            TextAnchor::Baseline => "baseline",
            TextAnchor::Middle => "middle",
            TextAnchor::Top => "top",
        }
    }

    pub fn from_name(n: &str) -> Option<TextAnchor> {
        Self::ALL.into_iter().find(|a| a.name() == n)
    }
}

/// Current attributes applied to new objects, and drawing settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Indicator {
    pub line: LineKind,
    pub thickness: rustfig_model::LineWidth,
    pub pen_color: Color,
    pub fill_color: Color,
    /// -1 no fill, 0–40 shade/tint, 41–62 pattern.
    pub area_fill: i32,
    pub depth: i32,
    /// Dash length in 1/80 inch (xfig's `cur_dashlength`).
    pub style_val: f64,
    /// Gap between dots of dotted lines in 1/80 inch (xfig's `cur_dotgap`).
    pub dot_gap: f64,
    pub cap: CapStyle,
    pub join: JoinStyle,
    pub forward_arrow: bool,
    pub backward_arrow: bool,
    /// Arrow mode "middle" (plan Q7): a new polyline, open spline or arc
    /// gets one arrowhead at the middle of the line (cut into pieces glued
    /// into a compound, see [`crate::midarrow`]).
    pub mid_arrow: bool,
    pub arrow: Arrow,
    /// Arrow Size panel: the `arrow` thickness, width and length are used as
    /// they are (xfig's "Absolute Values"); otherwise the multiples below
    /// of the line width ("Multiple of Line Width", xfig's start state).
    pub arrow_absolute: bool,
    /// The multiples of the line width: thickness, width, length
    /// (xfig's `cur_arrow_multthick`, `_multwidth`, `_multheight`: 1, 4,
    /// 8; RustFig 1, 4.8, 8 of [`arrow_unit`]).
    pub arrow_mult: (f64, f64, f64),
    pub font: i32,
    pub font_size: f64,
    /// An installed font (F7) for new texts, `Family Style`; `font` is its
    /// nearest Fig font.
    pub local_font: Option<String>,
    pub postscript: bool,
    pub justify: Justify,
    /// Text angle in degrees.
    pub text_angle: f64,
    pub hidden_text: bool,
    /// Text flag "boxed" (plan Q8): a new text gets a filled box one depth
    /// behind it, glued with it into a compound.
    pub text_boxed: bool,
    /// The margin between the text and its box, in Fig units.
    pub text_box_margin: f64,
    pub text_anchor: TextAnchor,
    pub special_text: bool,
    pub rigid_text: bool,
    /// Arc-box corner radius in 1/80 inch.
    pub box_radius: i32,
    /// Regular polygon sides.
    pub sides: usize,
    /// Rotation step in degrees for the rotate tool.
    pub rotate_angle: f64,
    /// Flip mode flips left/right (about a vertical axis) rather than
    /// up/down (V16: xfig's two Flip modes in one).
    pub flip_left_right: bool,
    /// Dimension mode shows the measured value only and draws nothing,
    /// with a running total until Escape (V16: xfig's Measure modes).
    pub measure_only: bool,
    /// Rotated copies made by one copy & rotate click (xfig `cur_numcopies`, 1..=99).
    pub num_copies: u32,
    /// Dimension line settings (xfig's `cur_dimline_*`).
    pub dimline: crate::dimline::DimlineSettings,
    /// Array copy: columns and rows (xfig `cur_numxcopies`/`cur_numycopies`, 0 = off, 1..=99).
    pub num_x_copies: u32,
    pub num_y_copies: u32,
    pub grid: Option<SnapMode>,
    /// The grid is xfig's isometric one (`cur_gridtype` GRID_ISO): grid lines and
    /// point positioning follow a 30 degree triangular lattice.
    pub grid_iso: bool,
    pub snap: SnapMode,
    /// Align modes for the align command: "none", "left", "center", "right" / "top", "center", "bottom".
    pub align_h: String,
    pub align_v: String,
    /// Arcs are pie wedges rather than open (xfig's "Arc Type").
    pub pie_arc: bool,
    /// Line spacing of the text tool as a multiple of the font's (xfig's
    /// "Text Step").
    pub text_step: f64,
    /// Length of the line the Tangent mode adds, in inches or cm (xfig's
    /// `cur_tangnormlen`, "Tangent/Norm Length": 0 to 20, start 1.0).
    pub tangent_length: f64,
    /// Radius of Trim mode's fillet, in inches or cm (V16: 0 to 100, start
    /// 0.25; 0 makes two lines meet in a corner).
    pub fillet_radius: f64,
    /// Whole width of Mark mode's dots, circles and crosses, in inches or
    /// cm (V16: above 0 to 10, start 0.05).
    pub mark_size: f64,
    /// Where the curly brace's tip lies along its span, in percent (V16:
    /// 0 to 100, start 50).
    pub brace_tip: f64,
    /// Axes mode puts arrowheads at the tips (V16, start on).
    pub axes_arrows: bool,
    /// The direction of Axes mode's oblique x axis in 3D, in degrees
    /// counter-clockwise from the right (V16, start 225: down to the left).
    pub axes_angle: f64,
    /// Axes mode's tick spacing in inches or cm (V16: 0 to 10, start 0: no
    /// ticks).
    pub axes_ticks: f64,
    /// Axes mode numbers its ticks 1, 2, 3 ... (V16, start on).
    pub axes_numbers: bool,
    /// Derive's Offset Distance, in inches or cm (V16 step 7b).
    pub offset_distance: f64,
    /// Derive's Both Sides: the offset on each side of the object.
    pub offset_both: bool,
    /// Array mode's total angle round a center, in degrees counter-clockwise
    /// (V16: -360 to 360, start 360: evenly round).
    pub array_angle: f64,
    /// Array mode's copies turn round the center or to the path's direction
    /// (V16, start on); off they keep their orientation.
    pub array_rotate: bool,
    /// Array mode glues what it made into one compound (V16, start on).
    pub array_group: bool,
    /// Trim mode's left button splits the object at all its intersections
    /// and removes nothing (V16: xfig's Chop) rather than cutting away the
    /// piece clicked.
    pub trim_all: bool,
    /// Update flags that are switched off (xfig's `cur_updatemask`; all on
    /// at the start, so the set is empty).
    pub update_off: BTreeSet<UpdateFlag>,
    /// Smart links: line end points attached to a moved shape follow it
    /// (D14: through every geometric operation).
    pub linkmode: LinkMode,
    /// Angle geometry: constrains the next point of lines and splines
    /// (xfig's `cur_anglegeom`).
    pub angle_geom: crate::AngleGeom,
}

impl Default for Indicator {
    fn default() -> Self {
        Indicator {
            line: LineKind::Solid,
            thickness: rustfig_model::LineWidth::ONE,
            pen_color: Color::BLACK,
            fill_color: Color::WHITE,
            area_fill: -1,
            depth: 50,
            // xfig's start values (mode.c, main.c's resource defaults).
            style_val: 4.0,
            dot_gap: 3.0,
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
            forward_arrow: false,
            backward_arrow: false,
            mid_arrow: false,
            // The filled triangle (owner 2026-12-31; xfig's startarrowtype
            // 0 was the open stick).
            arrow: Arrow {
                kind: 1,
                style: 1,
                ..Arrow::default()
            },
            arrow_absolute: false,
            arrow_mult: (1.0, 4.8, 8.0),
            font: 0,
            font_size: 12.0,
            local_font: None,
            postscript: true,
            justify: Justify::Left,
            text_angle: 0.0,
            hidden_text: false,
            text_boxed: false,
            text_box_margin: 60.0,
            text_anchor: TextAnchor::Baseline,
            special_text: false,
            rigid_text: false,
            box_radius: 7,
            sides: 6,
            rotate_angle: 90.0,
            flip_left_right: false,
            measure_only: false,
            num_copies: 1,
            dimline: crate::dimline::DimlineSettings::default(),
            num_x_copies: 0,
            num_y_copies: 0,
            grid: None,
            grid_iso: false,
            // xfig's startposnmode 1: magnet (1/16 inch, 1 mm).
            snap: SnapMode::Fine,
            align_h: "none".into(),
            align_v: "none".into(),
            pie_arc: false,
            text_step: 1.0,
            tangent_length: 1.0,
            fillet_radius: 0.25,
            mark_size: 0.05,
            brace_tip: 50.0,
            axes_arrows: true,
            axes_angle: 225.0,
            axes_ticks: 0.0,
            axes_numbers: true,
            offset_distance: 0.25,
            offset_both: false,
            array_angle: 360.0,
            array_rotate: true,
            array_group: true,
            trim_all: false,
            update_off: BTreeSet::new(),
            // xfig's `cur_linkmode` starts SMART_OFF (mode.c).
            linkmode: LinkMode::Off,
            // xfig's `cur_anglegeom` starts L_UNCONSTRAINED.
            angle_geom: crate::AngleGeom::Unconstrained,
        }
    }
}

impl Indicator {
    /// The style for a new object.
    pub fn style(&self) -> Style {
        Style {
            line: self.line,
            thickness: self.thickness,
            pen_color: self.pen_color,
            fill_color: self.fill_color,
            depth: self.depth.clamp(0, rustfig_model::MAX_DEPTH),
            pen_style: -1,
            area_fill: self.area_fill.clamp(-1, 62),
            style_val: match self.line {
                LineKind::Solid | LineKind::Default => 0.0,
                LineKind::Dotted => self.dot_gap,
                _ => self.style_val,
            },
            cap: self.cap,
            join: self.join,
        }
    }

    /// The arrow the indicator describes (type, style and size).
    ///
    /// As xfig's `forward_arrow` (`u_create.c`): the absolute values, or
    /// multiples of the line width (`use_abs_arrowvals`).
    pub fn arrow_value(&self) -> Arrow {
        if self.arrow_absolute {
            return self.arrow;
        }
        let line = self.thickness.units().max(1.0);
        let unit = rustfig_geom::FIG_PER_STYLE_UNIT;
        let size = arrow_unit(self.thickness.units());
        // Two decimals, as the Fig writers keep them, so a saved arrow
        // reads back the same.
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        Arrow {
            thickness: self.arrow_mult.0 * line,
            width: r2(self.arrow_mult.1 * size * unit),
            height: r2(self.arrow_mult.2 * size * unit),
            ..self.arrow
        }
    }

    pub fn arrows(&self) -> (Option<Arrow>, Option<Arrow>) {
        let a = self.arrow_value();
        (self.forward_arrow.then_some(a), self.backward_arrow.then_some(a))
    }

    /// Whether Update copies this attribute.
    pub fn updates(&self, f: UpdateFlag) -> bool {
        !self.update_off.contains(&f)
    }

    /// The flags Update applies now, in button order.
    pub fn update_flags_on(&self) -> Vec<UpdateFlag> {
        UpdateFlag::ALL.into_iter().filter(|f| self.updates(*f)).collect()
    }

    /// The "Update will change: …" line (W10-38), derived from the same
    /// flags as the update boxes, so the two cannot disagree.
    pub fn update_summary(&self) -> String {
        let on = self.update_flags_on();
        if on.is_empty() {
            "Update will change: nothing".to_string()
        } else {
            let names: Vec<&str> = on.iter().map(|f| f.label()).collect();
            format!("Update will change: {}", names.join(", "))
        }
    }

    /// Switch one update flag.
    pub fn set_update_flag(&mut self, f: UpdateFlag, on: bool) {
        if on {
            self.update_off.remove(&f);
        } else {
            self.update_off.insert(f);
        }
    }

    /// An arrow slot after Update: the arrow mode decides whether there is
    /// an arrow, the type and size flags which parts of an existing one
    /// change (xfig's `up_arrow`).
    pub fn updated_arrow(&self, old: Option<Arrow>, present: bool) -> Option<Arrow> {
        let new = self.arrow_value();
        let mut a = match old {
            Some(a) => a,
            None if self.updates(UpdateFlag::ArrowMode) && present => return Some(new),
            None => return None,
        };
        if self.updates(UpdateFlag::ArrowMode) && !present {
            return None;
        }
        if self.updates(UpdateFlag::ArrowType) {
            a.kind = new.kind;
            a.style = new.style;
        }
        if self.updates(UpdateFlag::ArrowSize) {
            a.thickness = new.thickness;
            a.width = new.width;
            a.height = new.height;
        }
        Some(a)
    }

    /// Update an object's attributes from the indicator, the flags deciding
    /// which (xfig's `init_update_object`).
    pub fn update_object(&self, o: &mut Object) {
        use rustfig_model::text_flags::POSTSCRIPT;
        use UpdateFlag as F;
        let style = self.style();
        if let ObjectKind::Text(t) = &mut o.kind {
            if self.updates(F::PenColor) {
                t.color = self.pen_color;
            }
            if self.updates(F::Depth) {
                t.depth = style.depth;
            }
            if self.updates(F::Font) {
                t.font = self.font;
                t.local_font = self.local_font.clone();
            }
            if self.updates(F::FontSize) {
                t.size = self.font_size.clamp(1.0, 2000.0);
            }
            if self.updates(F::TextJust) {
                t.justify = self.justify;
            }
            if self.updates(F::TextAngle) && self.text_angle.is_finite() {
                t.angle = self.text_angle.to_radians();
            }
            // The PostScript/LaTeX flag goes with the font, the others with
            // the flags (xfig: "use I_FONT instead of I_TEXTFLAGS").
            let new = self.text_flags();
            let mut f = t.flags;
            if self.updates(F::TextFlags) {
                f = (f & POSTSCRIPT) | (new & !POSTSCRIPT);
            }
            if self.updates(F::Font) {
                f = (f & !POSTSCRIPT) | (new & POSTSCRIPT);
            }
            t.flags = f;
            return;
        }
        if let ObjectKind::Ellipse(el) = &mut o.kind {
            if self.updates(F::TextAngle) && self.text_angle.is_finite() {
                el.angle = self.text_angle.to_radians();
            }
        }
        // xfig's `update_line`: a picture takes only the line width and the
        // depth (W22-24).
        let picture = matches!(&o.kind, ObjectKind::Polyline(pl) if pl.kind == PolyKind::Picture);
        if let Some(s) = o.style_mut() {
            if picture {
                if self.updates(F::LineWidth) {
                    s.thickness = style.thickness;
                }
                if self.updates(F::Depth) {
                    s.depth = style.depth;
                }
                return;
            }
            if self.updates(F::LineStyle) {
                s.line = style.line;
                s.style_val = style.style_val;
            }
            if self.updates(F::LineWidth) {
                s.thickness = style.thickness;
            }
            if self.updates(F::PenColor) {
                s.pen_color = style.pen_color;
            }
            if self.updates(F::FillColor) {
                s.fill_color = style.fill_color;
            }
            if self.updates(F::FillStyle) {
                s.area_fill = style.area_fill;
            }
            if self.updates(F::Depth) {
                s.depth = style.depth;
            }
            if self.updates(F::CapStyle) {
                s.cap = style.cap;
            }
            if self.updates(F::JoinStyle) {
                s.join = style.join;
            }
        }
        if let ObjectKind::Polyline(pl) = &mut o.kind {
            // `update_line` sets the radius of a plain box too, which makes it
            // an arc-box (W22-24).
            if matches!(pl.kind, PolyKind::ArcBox | PolyKind::Box) && self.updates(F::BoxRadius) {
                if pl.kind == PolyKind::Box && self.box_radius > 0 {
                    pl.kind = PolyKind::ArcBox;
                }
                if pl.kind == PolyKind::ArcBox {
                    pl.radius = self.box_radius;
                }
            }
        }
        if let ObjectKind::Arc(a) = &mut o.kind {
            if self.updates(F::ArcType) {
                a.pie = self.pie_arc;
            }
            // xfig's `update_arc`: a pie-wedge arc has no arrowheads.
            if a.pie {
                a.forward_arrow = None;
                a.backward_arrow = None;
            }
        }
        if let Some((f, b)) = o.arrows_mut() {
            *f = self.updated_arrow(*f, self.forward_arrow);
            *b = self.updated_arrow(*b, self.backward_arrow);
        }
    }

    /// Copy an object's attributes into the indicator (xfig's Update mode,
    /// middle button: "update settings"). The reverse of `object.update`.
    pub fn take_from(&mut self, o: &Object) {
        use UpdateFlag as F;
        let on = |f: F| !self.update_off.contains(&f);
        let (j, p, fc, fs, ls, jn, cp, lw, dp, ta, tf, am, at, asz, br, atp, fnt, fsz) = (
            on(F::TextJust),
            on(F::PenColor),
            on(F::FillColor),
            on(F::FillStyle),
            on(F::LineStyle),
            on(F::JoinStyle),
            on(F::CapStyle),
            on(F::LineWidth),
            on(F::Depth),
            on(F::TextAngle),
            on(F::TextFlags),
            on(F::ArrowMode),
            on(F::ArrowType),
            on(F::ArrowSize),
            on(F::BoxRadius),
            on(F::ArcType),
            on(F::Font),
            on(F::FontSize),
        );
        if let ObjectKind::Text(t) = &o.kind {
            use rustfig_model::text_flags::*;
            if p {
                self.pen_color = t.color;
            }
            if dp {
                self.depth = t.depth;
            }
            if fnt {
                self.font = t.font;
                self.local_font = t.local_font.clone();
                self.postscript = t.flags & POSTSCRIPT != 0;
            }
            if fsz {
                self.font_size = t.size;
            }
            if j {
                self.justify = t.justify;
            }
            if ta {
                self.text_angle = t.angle.to_degrees();
            }
            if tf {
                self.rigid_text = t.flags & RIGID != 0;
                self.special_text = t.flags & SPECIAL != 0;
                self.hidden_text = t.flags & HIDDEN != 0;
            }
            return;
        }
        if let (ObjectKind::Ellipse(el), true) = (&o.kind, ta) {
            self.text_angle = el.angle.to_degrees();
        }
        if let Some(s) = o.style() {
            if ls {
                self.line = s.line;
                if s.style_val > 0.0 {
                    if s.line == LineKind::Dotted {
                        self.dot_gap = s.style_val;
                    } else {
                        self.style_val = s.style_val;
                    }
                }
            }
            if lw {
                self.thickness = s.thickness;
            }
            if p {
                self.pen_color = s.pen_color;
            }
            if fc {
                self.fill_color = s.fill_color;
            }
            if dp {
                self.depth = s.depth;
            }
            if fs {
                self.area_fill = s.area_fill;
            }
            if cp {
                self.cap = s.cap;
            }
            if jn {
                self.join = s.join;
            }
        }
        if let Some((f, b)) = o.arrows() {
            if am {
                self.forward_arrow = f.is_some();
                self.backward_arrow = b.is_some();
            }
            if let Some(a) = f.or(b) {
                if at {
                    self.arrow.kind = a.kind;
                    self.arrow.style = a.style;
                }
                if asz {
                    self.arrow = Arrow {
                        kind: self.arrow.kind,
                        style: self.arrow.style,
                        ..a
                    };
                }
            }
        }
        if let (ObjectKind::Polyline(p), true) = (&o.kind, br) {
            if p.kind == PolyKind::ArcBox {
                self.box_radius = p.radius;
            }
        }
        if let (ObjectKind::Arc(a), true) = (&o.kind, atp) {
            self.pie_arc = a.pie;
        }
    }

    pub fn text_flags(&self) -> i32 {
        use rustfig_model::text_flags::*;
        let mut f = 0;
        if self.rigid_text {
            f |= RIGID;
        }
        if self.special_text {
            f |= SPECIAL;
        }
        if self.postscript {
            f |= POSTSCRIPT;
        }
        if self.hidden_text {
            f |= HIDDEN;
        }
        f
    }

    /// The point positioning step as an integer, the "magnet" of the LaTeX
    /// angle modes (xfig: 1 when positioning is free, else
    /// `max(1, point_spacing())`).
    pub fn magnet(&self, units: Units, scale: &UnitScale) -> i64 {
        let step = self.snap.point_spacing(units, scale);
        if step >= 1.0 {
            step as i64
        } else {
            1
        }
    }

    /// Snap a point to the positioning grid (xfig's `round_coords`,
    /// w_canvas.c: no rounding with a step under 2 Fig units).
    pub fn snap_point(&self, p: Point, units: Units, scale: &UnitScale) -> Point {
        let step = self.snap.point_spacing(units, scale);
        if step < 2.0 || !p.is_finite() {
            return p;
        }
        if self.grid_iso && self.grid.is_some() {
            return snap_iso(p, step);
        }
        Point::new((p.x / step).round() * step, (p.y / step).round() * step)
    }
}

/// Point positioning on the isometric grid (xfig `round_coords`, `u_draw`/`w_canvas.c`):
/// columns `step * cos 30` apart, every other column shifted by half a step.
pub fn snap_iso(p: Point, step: f64) -> Point {
    let c30 = 0.75_f64.sqrt();
    let h = (step / 2.0).floor();
    let near = |v: f64, unit: f64, half: f64| {
        let t = v % unit;
        if t.abs() < half {
            v - t
        } else {
            v + if v >= 0.0 { unit } else { -unit } - t
        }
    };
    let x = near(p.x, step * c30, h * c30);
    let odd = ((x / (step * c30)) % 2.0).abs() > 0.5;
    let y = if odd {
        let t = (p.y + h) % step;
        if t.abs() < h {
            p.y - t
        } else {
            p.y + if p.y >= 0.0 { step } else { -step } - t
        }
    } else {
        near(p.y, step, h)
    };
    if x.is_finite() && y.is_finite() {
        Point::new(x.round(), y.round())
    } else {
        p
    }
}

/// xfig's arrow type choices (`arrowtype_choices` in `w_indpanel.c`): 0 is
/// the stick arrow, then each type 1–14 hollow and filled. Returns (kind,
/// style); the `startarrowtype` resource is such a choice.
pub fn arrow_choice(n: i32) -> (i32, i32) {
    if n <= 0 {
        (0, 0)
    } else {
        let n = n.min(28);
        ((n + 1) / 2, if n % 2 == 1 { 0 } else { 1 })
    }
}

/// The choice of arrow `kind` and `style` (the inverse of [`arrow_choice`]).
pub fn arrow_choice_of(kind: i32, style: i32) -> i32 {
    if kind <= 0 {
        0
    } else {
        kind * 2 - 1 + i32::from(style == 1)
    }
}

/// What "Multiple of Line Width" multiplies for an arrowhead's width and
/// length, in 1/80 inch: a base plus a share of the line as drawn, so the
/// default 8 × gives 4 pt + 4.5 × the drawn line (TikZ's and LaTeX's
/// arrowheads grow so). xfig multiplied the width number itself, so heads
/// grew much faster than the drawn line (owner 2026-12-31).
pub fn arrow_unit(thickness: f64) -> f64 {
    let t = if thickness.is_finite() {
        thickness.clamp(0.0, 10_000.0)
    } else {
        1.0
    };
    let drawn_pt = rustfig_base::geom::stroke_width(t) * 72.0 / rustfig_geom::FIG_PER_INCH;
    let pt_per_unit = 72.0 / 80.0;
    (0.5 + 0.5625 * drawn_pt) / pt_per_unit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        // xfig's default: magnet, 1/16 inch.
        let ind = Indicator::default();
        assert_eq!(ind.snap, SnapMode::Fine);
        let p = ind.snap_point(Point::new(160.0, 220.0), Units::Inches, &UnitScale::default());
        assert_eq!(p, Point::new(150.0, 225.0));
        let eighth = Indicator {
            snap: SnapMode::Small,
            ..Indicator::default()
        };
        let p = eighth.snap_point(Point::new(160.0, 220.0), Units::Inches, &UnitScale::default());
        assert_eq!(p, Point::new(150.0, 150.0));
        let any = Indicator {
            snap: SnapMode::Any,
            ..Indicator::default()
        };
        assert_eq!(
            any.snap_point(Point::new(1.5, 2.5), Units::Inches, &UnitScale::default()),
            Point::new(1.5, 2.5)
        );
    }

    /// The start values are xfig's (`mode.c`, `main.c`'s resource defaults,
    /// `object.h`): gap 23.
    #[test]
    fn start_values_are_xfigs() {
        let i = Indicator::default();
        assert_eq!(i.snap, SnapMode::Fine, "startposnmode 1 (magnet)");
        assert_eq!(i.grid, None, "startgridmode 0");
        // RustFig's filled triangle (owner 2026-12-31; xfig's startarrowtype 0).
        assert_eq!((i.arrow.kind, i.arrow.style), (1, 1), "the filled triangle");
        assert_eq!(i.arrow_mult, (1.0, 4.8, 8.0));
        assert_eq!((i.arrow.width, i.arrow.height), (60.0, 120.0), "DEF_ARROW_WID/HT 4, 8");
        assert_eq!((i.style_val, i.dot_gap), (4.0, 3.0), "DEF_DASHLENGTH, DEF_DOTGAP");
        assert_eq!(i.text_step, 1.0, "cur_textstep (the man page's 1.2 is wrong)");
        assert_eq!(
            (i.font_size, i.thickness, i.depth, i.box_radius),
            (12.0, rustfig_model::LineWidth::ONE, 50, 7)
        );
        assert_eq!(
            (i.area_fill, i.pen_color, i.fill_color),
            (-1, Color::BLACK, Color::WHITE)
        );
        assert_eq!((i.align_h.as_str(), i.align_v.as_str()), ("none", "none"));
        assert_eq!((i.sides, i.rotate_angle), (6, 90.0));
        assert_eq!(i.linkmode, LinkMode::Off, "cur_linkmode 0 (SMART_OFF)");
        assert_eq!(
            i.angle_geom,
            crate::AngleGeom::Unconstrained,
            "cur_anglegeom L_UNCONSTRAINED"
        );
    }

    /// Multiple of Line Width (owner 2026-12-31): 8 × the arrow unit is
    /// 4 pt + 4.5 × the line as drawn, so heads grow gently with the line.
    #[test]
    fn arrow_heads_follow_the_drawn_line() {
        let pt = |fig: f64| fig * 72.0 / 1200.0;
        let len = |t: f64| pt(8.0 * arrow_unit(t) * rustfig_geom::FIG_PER_STYLE_UNIT);
        assert!((len(1.0) - (4.0 + 4.5 * 0.45)).abs() < 1e-9);
        assert!((len(3.0) - (4.0 + 4.5 * 1.8)).abs() < 1e-9);
        assert!((len(0.0) - 4.0).abs() < 1e-9);
        assert!(arrow_unit(f64::NAN).is_finite() && arrow_unit(1e300).is_finite())
    }

    #[test]
    fn dotted_lines_use_the_dot_gap() {
        let i = Indicator {
            line: LineKind::Dotted,
            ..Indicator::default()
        };
        assert_eq!(i.style().style_val, 3.0);
        let d = Indicator {
            line: LineKind::Dashed,
            ..Indicator::default()
        };
        assert_eq!(d.style().style_val, 4.0);
    }

    #[test]
    fn json_partial_update() {
        let v = serde_json::json!({"thickness": 3, "line": "dashed"});
        let ind: Indicator = serde_json::from_value(v).unwrap();
        assert_eq!(ind.thickness, rustfig_model::LineWidth::whole(3));
        assert_eq!(ind.line, LineKind::Dashed);
        assert_eq!(ind.font_size, 12.0);
    }
}
