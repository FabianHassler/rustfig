//! xfig's attribute (indicator) panel. Ported from xfig's `w_indpanel.c`
//! and the mode masks in `w_modepanel.c` / `w_indpanel.h` (xfig license,
//! see LICENSE-xfig): one button per attribute, in xfig's order, each with
//! its label and a picture of the current value; only the attributes the
//! current mode uses are shown. Left click opens a choice panel, the middle
//! button decreases and the right button increases the value (xfig's
//! "Menu / Dec/Prev / Inc/Next").

use crate::theme::Tokens;
use crate::App;
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Sense, Stroke, Ui};
use rustfig_engine::{arrow_choice, arrow_choice_of, AngleGeom, Indicator, LinkMode, SnapMode, ToolKind, UpdateFlag};
use rustfig_model::{area_fill_color, CapStyle, Color, Document, JoinStyle, Justify, LineKind, Rgb};
use serde_json::{json, Value};

/// The attribute buttons, in xfig's order (`ind_switches` in `w_indpanel.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attr {
    Zoom,
    Grid,
    PointPosn,
    Depth,
    RotnAngle,
    NumSides,
    NumCopies,
    NumXCopies,
    NumYCopies,
    VAlign,
    HAlign,
    AngleGeom,
    PenColor,
    FillColor,
    FillStyle,
    ArcType,
    FlipAxis,
    MeasureOnly,
    AxesArrows,
    AxesNumbers,
    OffsetBoth,
    ArrayRotate,
    ArrayGroup,
    TrimScope,
    SmartLinks,
    LineWidth,
    LineStyle,
    TangentLength,
    FilletRadius,
    MarkSize,
    BraceTip,
    AxesAngle,
    AxesTicks,
    OffsetDistance,
    ArrayAngle,
    JoinStyle,
    CapStyle,
    ArrowMode,
    ArrowType,
    ArrowSize,
    BoxRadius,
    DimLine,
    TextJust,
    TextAngle,
    TextFlags,
    FontSize,
    TextStep,
    Font,
}

impl Attr {
    /// One reading order in every mode (owner 2026-12-31, from a review):
    /// colors, width and depth; fill; line; arrows; text; shape;
    /// transform; axes; the mode's operation; the drawing aids.
    pub const ORDER: [Attr; 48] = [
        Attr::Zoom,
        Attr::PenColor,
        Attr::FillColor,
        Attr::LineWidth,
        Attr::Depth,
        Attr::FillStyle,
        Attr::LineStyle,
        Attr::JoinStyle,
        Attr::CapStyle,
        Attr::ArrowMode,
        Attr::ArrowType,
        Attr::ArrowSize,
        Attr::Font,
        Attr::FontSize,
        Attr::TextJust,
        Attr::TextAngle,
        Attr::TextFlags,
        Attr::TextStep,
        Attr::BoxRadius,
        Attr::ArcType,
        Attr::NumSides,
        Attr::AngleGeom,
        Attr::FilletRadius,
        Attr::TangentLength,
        Attr::BraceTip,
        Attr::MarkSize,
        Attr::DimLine,
        Attr::RotnAngle,
        Attr::FlipAxis,
        Attr::HAlign,
        Attr::VAlign,
        Attr::NumCopies,
        Attr::NumXCopies,
        Attr::NumYCopies,
        Attr::ArrayAngle,
        Attr::ArrayRotate,
        Attr::ArrayGroup,
        Attr::SmartLinks,
        Attr::AxesAngle,
        Attr::AxesArrows,
        Attr::AxesTicks,
        Attr::AxesNumbers,
        Attr::OffsetDistance,
        Attr::OffsetBoth,
        Attr::TrimScope,
        Attr::MeasureOnly,
        Attr::PointPosn,
        Attr::Grid,
    ];

    /// The button's label, one or two lines, as in xfig.
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Attr::Zoom => ("Zoom", ""),
            Attr::Grid => ("Grid", "Mode"),
            Attr::PointPosn => ("Point", "Posn"),
            Attr::Depth => ("Depth", ""),
            Attr::RotnAngle => ("Rotn", "Angle"),
            Attr::NumSides => ("Num", "Sides"),
            Attr::NumCopies => ("Num", "Copies"),
            Attr::NumXCopies => ("Num X", "Copies"),
            Attr::NumYCopies => ("Num Y", "Copies"),
            Attr::DimLine => ("Dimension line", ""),
            Attr::VAlign => ("Vert", "Align"),
            Attr::HAlign => ("Horiz", "Align"),
            Attr::AngleGeom => ("Angle", "Geom"),
            Attr::PenColor => ("PenColor", ""),
            Attr::FillColor => ("FillColor", ""),
            Attr::FillStyle => ("Fill", "Style"),
            Attr::ArcType => ("Arc", "Type"),
            Attr::FlipAxis => ("Flip", "Axis"),
            Attr::MeasureOnly => ("Measure", "Only"),
            Attr::AxesArrows => ("Axes", "Arrows"),
            Attr::AxesNumbers => ("Axes", "Numbers"),
            Attr::OffsetBoth => ("Both", "Sides"),
            Attr::ArrayRotate => ("Rotate", "Copies"),
            Attr::ArrayGroup => ("Glue", "Group"),
            Attr::TrimScope => ("Trim", "Scope"),
            Attr::SmartLinks => ("Smart", "Links"),
            Attr::LineWidth => ("Line", "Width"),
            Attr::LineStyle => ("Line", "Style"),
            Attr::TangentLength => ("Tangent/Norm", "Length"),
            Attr::FilletRadius => ("Fillet", "Radius"),
            Attr::MarkSize => ("Mark", "Size"),
            Attr::BraceTip => ("Brace", "Tip"),
            Attr::AxesAngle => ("Axes", "Angle"),
            Attr::AxesTicks => ("Axes", "Ticks"),
            Attr::OffsetDistance => ("Offset", "Distance"),
            Attr::ArrayAngle => ("Total", "Angle"),
            Attr::JoinStyle => ("Join", "Style"),
            Attr::CapStyle => ("Cap", "Style"),
            Attr::ArrowMode => ("Arrow", "Mode"),
            Attr::ArrowType => ("Arrow", "Type"),
            Attr::ArrowSize => ("Arrow Size", ""),
            Attr::BoxRadius => ("Box", "Curve"),
            Attr::TextJust => ("Text", "Just"),
            Attr::TextAngle => ("Text/Ellipse", "Angle"),
            Attr::TextFlags => ("Text Flags", ""),
            Attr::FontSize => ("Text Size", ""),
            Attr::TextStep => ("Text", "Step"),
            Attr::Font => ("Text", "Font"),
        }
    }

    /// The update flag this button carries in Update mode (xfig's
    /// `I_UPDATEMASK` buttons).
    pub fn update_flag(self) -> Option<UpdateFlag> {
        Some(match self {
            Attr::Depth => UpdateFlag::Depth,
            Attr::PenColor => UpdateFlag::PenColor,
            Attr::FillColor => UpdateFlag::FillColor,
            Attr::FillStyle => UpdateFlag::FillStyle,
            Attr::ArcType => UpdateFlag::ArcType,
            Attr::LineWidth => UpdateFlag::LineWidth,
            Attr::LineStyle => UpdateFlag::LineStyle,
            Attr::JoinStyle => UpdateFlag::JoinStyle,
            Attr::CapStyle => UpdateFlag::CapStyle,
            Attr::ArrowMode => UpdateFlag::ArrowMode,
            Attr::ArrowType => UpdateFlag::ArrowType,
            Attr::ArrowSize => UpdateFlag::ArrowSize,
            Attr::BoxRadius => UpdateFlag::BoxRadius,
            Attr::TextJust => UpdateFlag::TextJust,
            Attr::TextAngle => UpdateFlag::TextAngle,
            Attr::TextFlags => UpdateFlag::TextFlags,
            Attr::FontSize => UpdateFlag::FontSize,
            Attr::Font => UpdateFlag::Font,
            _ => return None,
        })
    }

    /// The manual topic (file name) that explains this button (F1).
    pub fn help_topic(self) -> &'static str {
        match self {
            Attr::Zoom => "view.md",
            Attr::Grid | Attr::PointPosn => "snap-grid.md",
            Attr::NumSides => "draw-shapes.md",
            Attr::RotnAngle | Attr::NumCopies | Attr::NumXCopies | Attr::NumYCopies => "transform.md",
            Attr::VAlign | Attr::HAlign => "transform.md",
            Attr::AngleGeom => "angle-geom.md",
            Attr::SmartLinks => "smart-links.md",
            Attr::LineStyle => "line-styles.md",
            Attr::TangentLength | Attr::OffsetDistance | Attr::OffsetBoth => "derive.md",
            Attr::TrimScope | Attr::FilletRadius => "trim.md",
            Attr::MarkSize => "mark.md",
            Attr::BraceTip => "brace.md",
            Attr::AxesArrows | Attr::AxesAngle | Attr::AxesTicks | Attr::AxesNumbers => "axes.md",
            Attr::ArrayAngle | Attr::ArrayRotate | Attr::ArrayGroup => "array.md",
            Attr::DimLine | Attr::MeasureOnly => "measure.md",
            _ => "attributes.md",
        }
    }

    /// One-line name for menus, tooltips and accessibility.
    pub fn name(self) -> String {
        match self.label() {
            (a, "") => a.to_string(),
            (a, b) => format!("{a} {b}"),
        }
    }

    /// Button width: room for the short label above and the value below
    /// (owner 2026-12-31: the bar more compact; xfig's NARROW/DEF/WIDE/
    /// XWIDE/FONT widths were 58, 76, 90, 104, 170, with the label beside
    /// the value).
    fn width(self) -> f32 {
        (self.compact_width() * BAR_SCALE).round()
    }

    /// The widths of the compact bar, before [`BAR_SCALE`].
    fn compact_width(self) -> f32 {
        match self {
            Attr::Zoom
            | Attr::Depth
            | Attr::NumSides
            | Attr::NumCopies
            | Attr::NumXCopies
            | Attr::NumYCopies
            | Attr::TextStep => 48.0,
            Attr::DimLine | Attr::TextFlags => 80.0,
            Attr::BoxRadius | Attr::TangentLength => 58.0,
            Attr::ArrowSize => 66.0,
            Attr::LineWidth
            | Attr::RotnAngle
            | Attr::FontSize
            | Attr::TextAngle
            | Attr::FilletRadius
            | Attr::MarkSize
            | Attr::BraceTip
            | Attr::AxesAngle
            | Attr::AxesTicks
            | Attr::OffsetDistance
            | Attr::ArrayAngle => 52.0,
            Attr::PenColor | Attr::FillColor => 68.0,
            Attr::Font => 116.0,
            // A picture under the label.
            Attr::Grid
            | Attr::PointPosn
            | Attr::VAlign
            | Attr::HAlign
            | Attr::AngleGeom
            | Attr::FillStyle
            | Attr::ArcType
            | Attr::FlipAxis
            | Attr::MeasureOnly
            | Attr::AxesArrows
            | Attr::AxesNumbers
            | Attr::OffsetBoth
            | Attr::ArrayRotate
            | Attr::ArrayGroup
            | Attr::TrimScope
            | Attr::SmartLinks
            | Attr::LineStyle
            | Attr::JoinStyle
            | Attr::CapStyle
            | Attr::ArrowMode
            | Attr::ArrowType
            | Attr::TextJust => 54.0,
        }
    }

    /// The short label on the button, above its value (the full name,
    /// [`Attr::name`], is in the tooltip).
    pub fn short(self) -> &'static str {
        match self {
            Attr::Zoom => "Zoom",
            Attr::Grid => "Grid",
            Attr::PointPosn => "Points",
            Attr::Depth => "Depth",
            Attr::RotnAngle => "Rotation",
            Attr::NumSides => "Sides",
            Attr::NumCopies => "Copies",
            Attr::NumXCopies => "Columns",
            Attr::NumYCopies => "Rows",
            Attr::DimLine => "Dimension",
            Attr::VAlign => "Vertical",
            Attr::HAlign => "Horiz.",
            Attr::AngleGeom => "Angles",
            Attr::PenColor => "Pen",
            Attr::FillColor => "Fill",
            Attr::FillStyle => "Pattern",
            Attr::ArcType => "Arc",
            Attr::FlipAxis => "Axis",
            Attr::MeasureOnly => "Measure",
            Attr::AxesArrows => "Arrows",
            Attr::AxesNumbers => "Numbers",
            Attr::OffsetBoth => "Both",
            Attr::ArrayRotate => "Rotate",
            Attr::ArrayGroup => "Group",
            Attr::TrimScope => "Scope",
            Attr::SmartLinks => "Links",
            Attr::LineWidth => "Width",
            Attr::LineStyle => "Line",
            Attr::TangentLength => "Length",
            Attr::FilletRadius => "Fillet",
            Attr::MarkSize => "Mark",
            Attr::BraceTip => "Tip",
            Attr::AxesAngle => "3D angle",
            Attr::AxesTicks => "Ticks",
            Attr::OffsetDistance => "Offset",
            Attr::ArrayAngle => "Sweep",
            Attr::JoinStyle => "Join",
            Attr::CapStyle => "Cap",
            Attr::ArrowMode => "Arrows",
            Attr::ArrowType => "Head",
            Attr::ArrowSize => "Head size",
            Attr::BoxRadius => "Corner",
            Attr::TextJust => "Align",
            Attr::TextAngle => "Angle",
            Attr::TextFlags => "Flags",
            Attr::FontSize => "Size",
            Attr::TextStep => "Spacing",
            Attr::Font => "Font",
        }
    }

    /// Whether the value is picked from a grid (the panel closes on a click)
    /// rather than entered (it stays open until a click outside).
    fn is_choice(self) -> bool {
        !matches!(
            self,
            Attr::Zoom
                | Attr::Depth
                | Attr::RotnAngle
                | Attr::NumSides
                | Attr::NumCopies
                | Attr::NumXCopies
                | Attr::NumYCopies
                | Attr::LineWidth
                | Attr::LineStyle
                | Attr::ArrowSize
                | Attr::BoxRadius
                | Attr::TextAngle
                | Attr::TextFlags
                | Attr::FontSize
                | Attr::Font
                | Attr::TextStep
                | Attr::TangentLength
                | Attr::FilletRadius
                | Attr::MarkSize
                | Attr::BraceTip
                | Attr::AxesAngle
                | Attr::AxesTicks
                | Attr::OffsetDistance
                | Attr::ArrayAngle
        )
    }
}

/// The attributes a mode shows (xfig's per-mode masks: `I_ELLIPSE`,
/// `I_CLOSED`, `I_OPEN`, `I_LINE`, `I_BOX`, … in `w_indpanel.h`). Zoom and
/// Grid Mode are always shown. Attributes whose feature RustFig doesn't
/// have yet (copy counts, dimension lines) are left out until it does.
pub fn attributes_for(tool: ToolKind) -> Vec<Attr> {
    use Attr::*;
    const MIN2: &[Attr] = &[PointPosn];
    // `I_CLOSED` / `I_OPEN` / `I_LINE` / `I_ADDMOVPT` carry Angle Geom.
    const GEOM: &[Attr] = &[AngleGeom];
    const LINE0: &[Attr] = &[FillStyle, LineStyle, LineWidth, PenColor, FillColor, Depth];
    const LINE1: &[Attr] = &[
        FillStyle, LineStyle, JoinStyle, LineWidth, PenColor, FillColor, Depth, CapStyle,
    ];
    const ARROWS: &[Attr] = &[ArrowMode, ArrowType, ArrowSize];
    const TEXT0: &[Attr] = &[TextJust, Font, FontSize, PenColor, Depth, TextAngle, TextFlags];
    let parts: &[&[Attr]] = match tool {
        ToolKind::CircleRadius | ToolKind::CircleDiameter | ToolKind::EllipseRadii | ToolKind::EllipseDiameter => {
            &[MIN2, LINE0, &[TextAngle]]
        }
        ToolKind::SplineApproxClosed | ToolKind::SplineInterpClosed | ToolKind::XSplineClosed | ToolKind::Polygon => {
            &[MIN2, GEOM, LINE1]
        }
        ToolKind::SplineApprox | ToolKind::SplineInterp | ToolKind::XSpline | ToolKind::Bezier => {
            &[MIN2, GEOM, LINE1, ARROWS]
        }
        ToolKind::Polyline => &[MIN2, GEOM, LINE1, ARROWS],
        // The dimension's line, its settings and Measure only (V16).
        ToolKind::Dimension => &[
            MIN2,
            &[LineWidth, PenColor, Depth, Font, FontSize, DimLine, MeasureOnly],
        ],
        // A mark's pen, depth and size (V16): marks are solid and filled.
        ToolKind::Mark => &[MIN2, &[LineWidth, PenColor, Depth, MarkSize]],
        // The axes' line, arrowheads, label size, arrows and 3D angle (V16).
        ToolKind::Axes => &[
            MIN2,
            &[
                LineWidth,
                PenColor,
                Depth,
                ArrowType,
                ArrowSize,
                FontSize,
                AxesArrows,
                AxesAngle,
                AxesTicks,
                AxesNumbers,
            ],
        ],
        // Array (V16): the grid's columns and rows, the copies round a
        // center or along a path, their turn and the glue.
        ToolKind::Array => &[
            MIN2,
            &[NumXCopies, NumYCopies, NumCopies, ArrayAngle, ArrayRotate, ArrayGroup],
        ],
        // A link's line and arrowheads (V16): links are not filled.
        ToolKind::Connect => &[
            MIN2,
            &[LineStyle, JoinStyle, LineWidth, PenColor, Depth, CapStyle],
            ARROWS,
        ],
        // A brace's line and its tip (V16): braces are not filled.
        ToolKind::Brace => &[
            MIN2,
            &[LineStyle, JoinStyle, LineWidth, PenColor, Depth, CapStyle, BraceTip],
        ],
        ToolKind::Box => &[MIN2, LINE1],
        ToolKind::ArcBox => &[MIN2, LINE1, &[BoxRadius]],
        ToolKind::RegularPolygon => &[MIN2, LINE1, &[NumSides]],
        ToolKind::Arc => &[MIN2, LINE1, ARROWS, &[ArcType]],
        ToolKind::Picture => &[MIN2, &[Depth, PenColor]],
        // E12: the curve's line and the font of the numbers and labels.
        ToolKind::Plot => &[MIN2, &[LineStyle, LineWidth, PenColor, Depth, Font, FontSize]],
        ToolKind::Text => &[MIN2, &[TextStep], TEXT0],
        ToolKind::Glue => &[MIN2],
        // D14: smart links follow every geometric operation, so the button is here too.
        ToolKind::Scale => &[MIN2, &[SmartLinks]],
        ToolKind::FlipV | ToolKind::FlipH => &[MIN2, &[FlipAxis, SmartLinks]],
        ToolKind::MovePoint => &[MIN2, GEOM, &[SmartLinks]],
        ToolKind::AddPoint => &[MIN2, GEOM],
        ToolKind::Move | ToolKind::Copy => &[MIN2, &[SmartLinks]],
        ToolKind::Align => &[&[HAlign, VAlign, SmartLinks]],
        // Find mode's Update acts with the same attributes and boxes.
        // Edit (V16) edits the object clicked in the bar, with the same
        // attributes.
        ToolKind::Update | ToolKind::Find | ToolKind::Edit => &[TEXT0, LINE1, ARROWS, &[BoxRadius, ArcType]],
        // RustFig's own Select tool edits with the same attributes as Update.
        ToolKind::RotateCcw | ToolKind::RotateCw => &[MIN2, &[RotnAngle, NumCopies, SmartLinks]],
        ToolKind::Arrow => &[&[LineWidth, ArrowType, ArrowSize]],
        // xfig's `I_TANGENT`: the line attributes, the arrows and the length.
        ToolKind::Derive => &[MIN2, LINE1, ARROWS, &[TangentLength, OffsetDistance, OffsetBoth]],
        // `I_MIN2` only (`w_modepanel.c`).
        ToolKind::AngleMeasure | ToolKind::LengthMeasure | ToolKind::AreaMeasure => &[MIN2, &[MeasureOnly]],
        // Bounding box mode: the box's sides snap (Point Posn).
        ToolKind::BoundingBox => &[MIN2],
        // Guides have no attributes: only the point positioning.
        ToolKind::Guide => &[MIN2],
        // Fill region: the fill (a pattern's lines in the pen color) and
        // the depth, which the region takes only when nothing bounds it.
        ToolKind::FillRegion => &[&[FillStyle, PenColor, FillColor]],
        // xfig's `I_CHOP` is `I_ARCTYPE`: chopped arcs become open or pie
        // pieces.
        // Trim (V16, with xfig's Chop): cut arcs open or pie as xfig's
        // `I_CHOP`, the left button's scope, the fillet's radius.
        ToolKind::Trim | ToolKind::Chop => &[MIN2, &[ArcType, TrimScope, FilletRadius]],
        ToolKind::None
        | ToolKind::Break
        | ToolKind::OpenCompound
        | ToolKind::JoinSplit
        | ToolKind::Delete
        | ToolKind::DeletePoint
        | ToolKind::Convert
        | ToolKind::OpenClose => &[],
    };
    let mut set: Vec<Attr> = parts.concat();
    set.extend([Zoom, Grid]);
    Attr::ORDER.iter().copied().filter(|a| set.contains(a)).collect()
}

/// Mouse hints while the pointer is over an attribute button (xfig's
/// `draw_mousefun_ind`).
pub const BUTTON_HINTS: (&str, &str, &str) = ("Menu", "Dec/Prev", "Inc/Next");

/// The bar's fields, a little wider than the compact bar of 2026-12-31
/// so its 12- and 13-point text reads well (owner 2026-12-31).
const BAR_SCALE: f32 = 1.15;

/// The label (top) and value (below) text sizes of a field.
const LABEL_SIZE: f32 = 12.0;
const VALUE_SIZE: f32 = 13.0;

const BUTTON_HEIGHT: f32 = 42.0;

/// Update mode and Find mode (whose Update button acts by the same flags)
/// show the update boxes, Update Control and the "Update will change" line.
pub fn shows_update_boxes(t: ToolKind) -> bool {
    matches!(t, ToolKind::Update | ToolKind::Find)
}

/// The pinned fields (V15): always in view, in this order, where the mode
/// has them.
const PINNED: [Attr; 4] = [Attr::PenColor, Attr::FillColor, Attr::LineWidth, Attr::Depth];

/// The fields that belong to the mode rather than to new objects' looks:
/// tinted, at the bar's end, never slid out of view.
fn mode_own(a: Attr) -> bool {
    matches!(
        a,
        Attr::RotnAngle
            | Attr::NumSides
            | Attr::NumCopies
            | Attr::NumXCopies
            | Attr::NumYCopies
            | Attr::VAlign
            | Attr::HAlign
            | Attr::AngleGeom
            | Attr::ArcType
            | Attr::FlipAxis
            | Attr::MeasureOnly
            | Attr::TrimScope
            | Attr::SmartLinks
            | Attr::TangentLength
            | Attr::FilletRadius
            | Attr::MarkSize
            | Attr::BraceTip
            | Attr::AxesAngle
            | Attr::AxesArrows
            | Attr::AxesTicks
            | Attr::AxesNumbers
            | Attr::OffsetDistance
            | Attr::OffsetBoth
            | Attr::ArrayAngle
            | Attr::ArrayRotate
            | Attr::ArrayGroup
            | Attr::BoxRadius
            | Attr::DimLine
    )
}

/// The attributes one bar field carries besides its main one (V15, owner
/// 2026-12-31): Fill is the fill color and its pattern, Line the dashes,
/// join and cap, Arrows the ends, head and head size. The field's picture
/// shows them together, its pop-up sets each; stepping changes only the
/// main value. Keys, commands and MCP keep them apart.
pub fn companions(a: Attr) -> &'static [Attr] {
    match a {
        Attr::FillColor => &[Attr::FillStyle],
        Attr::LineStyle => &[Attr::JoinStyle, Attr::CapStyle],
        Attr::ArrowMode => &[Attr::ArrowType, Attr::ArrowSize],
        _ => &[],
    }
}

/// The companions of `a` that `tool` has: a field merges only what the
/// mode sets (Axes has a head without the ends, so Head stays a field).
pub fn merged_with(tool: ToolKind, a: Attr) -> Vec<Attr> {
    let all = attributes_for(tool);
    // No mode shows the pinned four alone (see `bar_fields`).
    if tool == ToolKind::None {
        return Vec::new();
    }
    companions(a)
        .iter()
        .copied()
        .filter(|c| all.contains(c) && all.contains(&a))
        .collect()
}

/// The bar's fields for `tool`: the pinned ones, the sliding ones and the
/// mode's own (V15). Zoom is in the status line.
pub fn bar_fields(tool: ToolKind) -> (Vec<Attr>, Vec<Attr>, Vec<Attr>) {
    // Zoom, Grid and Point Posn are in the status line: drawing aids, not
    // attributes of objects (owner 2026-12-31); a merged field's
    // companions are inside it.
    let listed = attributes_for(tool);
    let inside = |a: &Attr| tool != ToolKind::None && listed.iter().any(|m| companions(*m).contains(a));
    let all: Vec<Attr> = listed
        .iter()
        .copied()
        .filter(|a| !matches!(a, Attr::Zoom | Attr::Grid | Attr::PointPosn) && !inside(a))
        .collect();
    // No mode: the pinned four all the same (review 2026-12-31), so new
    // objects' looks can be set before a mode is chosen.
    let pinned: Vec<Attr> = PINNED
        .iter()
        .copied()
        .filter(|a| tool == ToolKind::None || all.contains(a))
        .collect();
    // Update and Find list every attribute an object carries: none of them
    // is the mode's own (Arc Type and Box Curve stayed fixed there, owner
    // 2026-12-31).
    let own: Vec<Attr> = all
        .iter()
        .copied()
        .filter(|a| mode_own(*a) && !shows_update_boxes(tool))
        .collect();
    let sliding = all
        .into_iter()
        .filter(|a| !pinned.contains(a) && !own.contains(a))
        .collect();
    (pinned, sliding, own)
}

/// What the bar's values apply to: "New objects", or the object Edit mode
/// put in the bar or open in the edit panel ("Editing Box #12").
fn bar_label(app: &App) -> (String, bool) {
    let capital = |mut kind: String| {
        if let Some(c) = kind.get(..1) {
            kind = c.to_uppercase() + kind.get(1..).unwrap_or("");
        }
        kind
    };
    if let Some(id) = app.engine.bar_edit_target() {
        let kind = app.engine.doc().get(id).map_or("object", |o| o.type_name());
        return (
            format!("Editing {} #{} · Done (Esc)", capital(kind.to_string()), id.0),
            true,
        );
    }
    match &app.dialogs.edit {
        Some(st) => (format!("Editing {} #{}", capital(st.kind.clone()), st.id.0), true),
        None => ("New objects".to_string(), false),
    }
}

/// The axes the bar edits, when they can become a plot (V16: corner or
/// crossing axes; the command checks the rest).
fn axes_to_plot(app: &App) -> Option<rustfig_engine::model::ObjectId> {
    use rustfig_engine::model::annotation::{Annotation, AxesKind};
    let id = app.engine.bar_edit_target()?;
    let o = app.engine.doc().get(id)?;
    match o.extras.as_ref()?.annotation.as_ref()? {
        Annotation::Axes { kind, .. } if *kind != AxesKind::ThreeD => Some(id),
        _ => None,
    }
}

/// The bar (V15; the indicator panel of xfig, rearranged): what its values
/// apply to, then pen, fill, width and depth pinned, then the other
/// mode's own fields, tinted, then the other attributes in a strip that
/// slides a field at a time (‹ ›, or the wheel over the bar; a dot on ›
/// while a field out of view is not at its default).
pub fn attribute_panel(app: &mut App, ui: &mut Ui, tk: &Tokens) {
    let tool = app.engine.tool();
    let (pinned, sliding, own) = bar_fields(tool);
    let mut hovered = false;
    let update_mode = shows_update_boxes(tool);
    ui.add_space(2.0);
    let bar = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let (label, editing) = bar_label(app);
        let galley = ui.painter().layout_no_wrap(
            label.clone(),
            egui::TextStyle::Button.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, BUTTON_HEIGHT), Sense::hover());
        if editing {
            ui.painter().rect_filled(r.shrink(2.0), 4.0, tk.accent);
            ui.painter()
                .galley(r.center() - galley.size() / 2.0, galley, Color32::WHITE);
        } else {
            ui.painter()
                .galley(r.center() - galley.size() / 2.0, galley, ui.visuals().text_color());
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        if let Some(id) = axes_to_plot(app) {
            if ui
                .button("To plot")
                .on_hover_text("Turn the axes into an empty plot with the same frame (Edit plot adds curves)")
                .clicked()
            {
                app.run("plot.from_axes", json!({ "id": id.0 }));
            }
        }
        if update_mode {
            update_control(app, ui, tk);
        }
        for a in &pinned {
            hovered |= button(app, ui, tk, *a);
        }
        // The mode's own fields, tinted, next to the pinned ones: every
        // fixed field on the left, the sliding strip at the right end, so
        // nothing after it moves (owner 2026-12-31).
        for a in &own {
            let r = ui.available_rect_before_wrap();
            let tint = egui::Rect::from_min_size(r.min, vec2(field_width(*a, &merged_with(tool, *a)), BUTTON_HEIGHT));
            ui.painter()
                .rect_filled(tint.expand(1.0), 3.0, tk.accent.gamma_multiply(0.18));
            hovered |= button(app, ui, tk, *a);
        }
        // The strip at the right end scrolls smoothly (the wheel, a
        // sideways swipe, ‹ ›); fields at its edges show in part (owner
        // 2026-12-31: it slid a field at a time and the rest jumped).
        let arrows_w = 2.0 * 18.0 + 8.0;
        let room = (ui.available_width() - arrows_w).max(0.0);
        let width = |a: &Attr| field_width(*a, &merged_with(tool, *a)) + 2.0;
        let total: f32 = sliding.iter().map(width).sum();
        let max_scroll = (total - room).max(0.0);
        let scrolls = max_scroll > 0.5;
        app.bar_scroll = app.bar_scroll.clamp(0.0, max_scroll);
        let back = scrolls && app.bar_scroll > 0.5;
        let more = scrolls && app.bar_scroll < max_scroll - 0.5;
        let step = 120.0;
        if scrolls {
            let resp = slide_button(ui, tk, "‹", back);
            if resp.on_hover_text("Slide the bar back").clicked() {
                app.bar_scroll = (app.bar_scroll - step).max(0.0);
            }
        }
        // Eased towards the target, so a click or a notch slides smoothly.
        let shown = ui
            .ctx()
            .animate_value_with_time(egui::Id::new("bar_scroll"), app.bar_scroll, 0.12);
        ui.data_mut(|d| d.insert_temp(egui::Id::new("bar_strip_wheel"), true));
        // A box of the fields' height, so the strip lines up with them.
        let out = ui
            .allocate_ui_with_layout(
                vec2(room, BUTTON_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("bar strip")
                        .max_width(room)
                        .auto_shrink([false, false])
                        .scroll_source(egui::scroll_area::ScrollSource::NONE)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .horizontal_scroll_offset(shown)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                let mut h = false;
                                for a in &sliding {
                                    h |= button(app, ui, tk, *a);
                                }
                                h
                            })
                            .inner
                        })
                },
            )
            .inner;
        ui.data_mut(|d| d.remove::<bool>(egui::Id::new("bar_strip_wheel")));
        hovered |= out.inner;
        let strip_rect = out.inner_rect;
        if scrolls {
            // Fields out of view that are not at their defaults.
            let (from, to) = (shown, shown + room);
            let mut x = 0.0;
            let mut hidden: Vec<String> = Vec::new();
            for a in &sliding {
                let w = width(a);
                if (x < from - 1.0 || x + w > to + 1.0) && !at_default(app, *a) {
                    hidden.push(a.name());
                }
                x += w;
            }
            let resp = slide_button(ui, tk, "›", more);
            if !hidden.is_empty() {
                let c = resp.rect.right_top() + vec2(-4.0, 5.0);
                ui.painter().circle_filled(c, 3.0, tk.accent);
            }
            let tip = if hidden.is_empty() {
                "Slide the bar on (or turn the wheel over it)".to_string()
            } else {
                format!("Slide the bar on. Out of view and changed: {}", hidden.join(", "))
            };
            if resp.on_hover_text(tip).clicked() {
                app.bar_scroll = (app.bar_scroll + step).min(max_scroll);
            }
        }
        (scrolls, strip_rect, max_scroll)
    });
    // The wheel (or a sideways swipe) over the strip slides it smoothly;
    // over the fixed fields it steps the field under the pointer.
    let (scrolls, strip_rect, max_scroll) = bar.inner;
    if scrolls && ui.rect_contains_pointer(strip_rect) {
        let d = ui.input(|i| i.smooth_scroll_delta.y + i.smooth_scroll_delta.x);
        if d != 0.0 {
            app.bar_scroll = (app.bar_scroll - d).clamp(0.0, max_scroll);
        }
    }
    if update_mode {
        // W10-38: the update boxes as a sentence.
        let text = app.engine.indicator.update_summary();
        let resp = ui.add(egui::Label::new(egui::RichText::new(&text).color(tk.muted)).wrap());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
    }
    ui.add_space(2.0);
    crate::dimline_panel::show(app, ui.ctx());
    crate::point_entry::show(app, ui.ctx());
    app.hint_override = hovered.then_some(BUTTON_HINTS);
}

/// The zoom in the status line (V15; xfig's Zoom button): the percentage;
/// a click opens the Zoom pop-up (a typed zoom, Integer zoom), the middle
/// and right buttons and the wheel zoom out and in.
pub fn zoom_field(app: &mut App, ui: &mut Ui, tk: &Tokens) {
    let text = format!("{:.0} %", app.engine.view.zoom * 100.0);
    status_field(
        app,
        ui,
        tk,
        Attr::Zoom,
        text,
        "Click: type a zoom · middle button: zoom out · right button: zoom in",
    );
}

/// Grid Mode and Point Posn in the status line (owner 2026-12-31; xfig's
/// indicator buttons): the value as text; a click opens the choices, the
/// middle and right buttons step.
pub fn aid_fields(app: &mut App, ui: &mut Ui, tk: &Tokens) {
    let shows_points = attributes_for(app.engine.tool()).contains(&Attr::PointPosn);
    if shows_points {
        let text = format!("Points: {}", value_text(app, Attr::PointPosn));
        status_field(
            app,
            ui,
            tk,
            Attr::PointPosn,
            text,
            "Click: choose how points are placed · middle/right button: previous/next",
        );
    }
    let text = format!("Grid: {}", value_text(app, Attr::Grid));
    status_field(
        app,
        ui,
        tk,
        Attr::Grid,
        text,
        "Click: choose the grid · middle/right button: previous/next",
    );
}

fn status_field(app: &mut App, ui: &mut Ui, tk: &Tokens, a: Attr, text: String, tip: &str) {
    let resp = ui.add(egui::Button::new(egui::RichText::new(text).color(tk.muted)).frame(false));
    if resp.secondary_clicked() {
        step(app, a, 1);
    } else if resp.middle_clicked() {
        step(app, a, -1);
    }
    let close = if a.is_choice() {
        egui::PopupCloseBehavior::CloseOnClick
    } else {
        egui::PopupCloseBehavior::CloseOnClickOutside
    };
    egui::Popup::from_toggle_button_response(&resp)
        .align(egui::RectAlign::TOP_END)
        .close_behavior(close)
        .show(|ui| choice_panel(app, ui, tk, a));
    let summary = format!("{}: {}", a.name(), value_text(app, a));
    resp.on_hover_text(tip)
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, summary.clone()));
}

/// ‹ or › at the ends of the sliding strip.
fn slide_button(ui: &mut Ui, tk: &Tokens, text: &str, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(18.0, BUTTON_HEIGHT), Sense::click());
    let color = if enabled { ui.visuals().text_color() } else { tk.muted };
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(r, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(18.0),
        color,
    );
    let label = if text == "‹" { "Slide back" } else { "Slide on" };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    resp
}

/// xfig's "Update Control" box, shown in Update and Find mode: a caption and
/// three small buttons that set, clear and toggle every update flag.
fn update_control(app: &mut App, ui: &mut Ui, tk: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2((76.0 * BAR_SCALE).round(), BUTTON_HEIGHT), Sense::hover());
    crate::bevel::paint(ui.painter(), rect, tk, crate::bevel::State::Normal);
    let text = ui.visuals().text_color();
    ui.painter().text(
        rect.center_top() + vec2(0.0, 2.0),
        egui::Align2::CENTER_TOP,
        "Update Control",
        egui::FontId::proportional(LABEL_SIZE),
        text,
    );
    let buttons = [
        ("Sets all update flags", json!(true), 2),
        ("Clears all update flags", json!(false), 0),
        ("Toggles all update flags", json!("toggle"), 1),
    ];
    for (i, (tip, all, kind)) in buttons.into_iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + 14.0 + 22.0 * i as f32, rect.top() + 20.0),
            vec2(14.0, 14.0),
        );
        let resp = ui.interact(r, ui.id().with(("update_control", i)), Sense::click());
        crate::bevel::paint(ui.painter(), r, tk, crate::bevel::State::of(&resp, false, false));
        let inner = r.shrink(3.0);
        let red = tk.update_mark;
        let p = ui.painter();
        match kind {
            2 => {
                p.rect_filled(inner, 0.0, red);
            }
            1 => {
                p.rect_filled(inner, 0.0, red);
                p.add(egui::Shape::convex_polygon(
                    vec![inner.right_top(), inner.right_bottom(), inner.left_bottom()],
                    ui.visuals().extreme_bg_color,
                    Stroke::NONE,
                ));
            }
            _ => {}
        }
        p.rect_stroke(inner, 0.0, Stroke::new(1.0_f32, text), egui::StrokeKind::Inside);
        if resp.clicked() {
            app.run("indicator.update_flags", json!({ "all": all }));
        }
        resp.on_hover_text(tip)
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    }
}

/// The small update box in the upper-right corner of an attribute button
/// (Update mode): red when the attribute is copied by Update.
fn update_box(app: &mut App, ui: &mut Ui, button: Rect, a: Attr, flag: UpdateFlag) -> bool {
    let r = Rect::from_min_size(pos2(button.right() - 12.0, button.top() + 2.0), vec2(10.0, 10.0));
    let resp = ui.interact(r, ui.id().with(("update_flag", a as u8)), Sense::click());
    let on = app.engine.indicator.updates(flag);
    let ink = ui.visuals().text_color();
    let p = ui.painter();
    p.rect_filled(
        r,
        0.0,
        if on {
            crate::theme::Tokens::for_dark(ui.visuals().dark_mode).update_mark
        } else {
            ui.visuals().extreme_bg_color
        },
    );
    p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, ink), egui::StrokeKind::Inside);
    if resp.clicked() {
        app.run("indicator.set_update_flag", json!({ "attr": flag.name(), "on": !on }));
    }
    let label = format!("Update {}", a.name());
    let clicked = resp.clicked();
    resp.on_hover_text(format!("{label}: {}", if on { "on" } else { "off" }))
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label.clone()));
    clicked
}

/// A field's width: a merged field has room for its companions' pictures.
fn field_width(a: Attr, merged: &[Attr]) -> f32 {
    if merged.is_empty() {
        return a.width();
    }
    match a {
        Attr::LineStyle | Attr::ArrowMode => (86.0 * BAR_SCALE).round(),
        _ => a.width(),
    }
}

/// One attribute button; returns whether the pointer is over it.
fn button(app: &mut App, ui: &mut Ui, tk: &Tokens, a: Attr) -> bool {
    let merged = merged_with(app.engine.tool(), a);
    let (rect, resp) = ui.allocate_exact_size(vec2(field_width(a, &merged), BUTTON_HEIGHT), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() {
        app.context_help.hovered = Some(a.help_topic());
    }
    crate::bevel::paint(ui.painter(), rect, tk, crate::bevel::State::of(&resp, false, open));
    let p = ui.painter();
    let text = ui.visuals().text_color();
    // The short label on top, quieter than the value under it.
    p.text(
        rect.left_top() + vec2(4.0, 2.0),
        egui::Align2::LEFT_TOP,
        a.short(),
        egui::FontId::proportional(LABEL_SIZE),
        tk.muted,
    );
    let _ = text;
    let value_rect = Rect::from_min_max(
        pos2(rect.left() + 4.0, rect.top() + 18.0),
        pos2(rect.right() - 4.0, rect.bottom() - 3.0),
    );
    if merged.is_empty() {
        draw_value(app, ui, p, value_rect, rect, tk, a);
    } else {
        draw_merged(app, ui, p, value_rect, rect, tk, a);
    }
    // In Update mode the small upper-right box toggles the attribute's
    // update flag; when it is clicked it owns the click, so the button's
    // pop-up and wheel/right/middle actions stay closed and unchanged.
    let flag_clicked = if shows_update_boxes(app.engine.tool()) {
        match a.update_flag() {
            Some(flag) => update_box(app, ui, rect, a, flag),
            None => false,
        }
    } else {
        false
    };
    let mut summary = format!("{}: {}", a.name(), value_text(app, a));
    for c in &merged {
        summary.push_str(&format!(", {}: {}", c.name(), value_text(app, *c)));
    }
    // xfig: Alt + right button is the middle button (`sel_ind_but`).
    if !flag_clicked {
        if resp.secondary_clicked() {
            step(app, a, if ui.input(|i| i.modifiers.alt) { -1 } else { 1 });
        } else if resp.middle_clicked() {
            step(app, a, -1);
        } else if resp.hovered() && !ui.data(|d| d.get_temp::<bool>(egui::Id::new("bar_strip_wheel")).unwrap_or(false))
        {
            // (In the sliding strip the wheel slides the strip instead.)
            // xfig's wheel (`Fig*ind_panel*Command.translations`): up is the
            // middle button, down the right one; one step per wheel notch.
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                let id = resp.id.with("wheel");
                let acc = ui.data(|d| d.get_temp::<f32>(id).unwrap_or(0.0)) + dy;
                let notch = 40.0;
                let steps = (acc / notch).trunc();
                ui.data_mut(|d| d.insert_temp(id, acc - steps * notch));
                if steps > 0.0 {
                    step(app, a, -1);
                } else if steps < 0.0 {
                    step(app, a, 1);
                }
            }
        }
        let close = if a.is_choice() && merged.is_empty() {
            egui::PopupCloseBehavior::CloseOnClick
        } else {
            egui::PopupCloseBehavior::CloseOnClickOutside
        };
        if a == Attr::DimLine {
            // xfig's `popup_dimline_panel`: a window of its own.
            if resp.clicked() {
                crate::dimline_panel::open(ui.ctx());
            }
        } else {
            egui::Popup::from_toggle_button_response(&resp)
                .align(egui::RectAlign::TOP_START)
                .close_behavior(close)
                .show(|ui| {
                    choice_panel(app, ui, tk, a);
                    // The companions' sections, each with its own Update
                    // box in Update and Find mode.
                    for c in &merged {
                        ui.separator();
                        if shows_update_boxes(app.engine.tool()) {
                            if let Some(flag) = c.update_flag() {
                                let mut on = app.engine.indicator.updates(flag);
                                if ui.checkbox(&mut on, format!("Update {}", c.name())).changed() {
                                    app.run("indicator.set_update_flag", json!({ "attr": flag.name(), "on": on }));
                                }
                            }
                        }
                        choice_panel(app, ui, tk, *c);
                    }
                });
        }
    }
    let hovered = resp.hovered();
    resp.on_hover_text(format!(
        "{summary}\nClick: choose · middle button or wheel up: previous/decrease · right button or wheel down: next/increase"
    ))
    .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, summary.clone()));
    hovered
}

/// In Find mode, show the matched objects as Update would leave them with
/// this change to the current attributes (nothing changes until Update).
fn find_preview(app: &mut App, change: Value) {
    if let Some(ids) = find_targets(app) {
        app.want_preview(json!({ "ids": ids, "indicator": change }));
    }
}

/// The matched objects of Find mode, if that mode is on and has matches.
fn find_targets(app: &App) -> Option<Vec<u64>> {
    if app.engine.tool() != ToolKind::Find {
        return None;
    }
    Some(app.engine.find_matches()).filter(|m| !m.is_empty())
}

fn set(app: &mut App, v: Value) {
    app.run("indicator.set", v);
}

fn units(app: &App) -> rustfig_model::Units {
    app.engine.doc().settings.units
}

/// The grid unit the indicator names its steps in (xfig's `cur_gridunit`):
/// metric, or inches as fractions or, with decimal rulers, decimals.
fn grid_unit(app: &App) -> rustfig_engine::GridUnit {
    rustfig_engine::GridUnit::named(units(app), &app.engine.unit_scale)
}

/// Colors offered: the built-in ones (xfig's 32 and three grays), then the
/// drawing's own, by name (V3).
pub(crate) fn colors(doc: &Document) -> Vec<Color> {
    let mut v: Vec<Color> = (0..rustfig_model::BUILTIN_COLOR_COUNT)
        .filter_map(|i| u32::try_from(i).ok())
        .map(|i| Color::Named(rustfig_model::ColorId(i)))
        .collect();
    v.extend(doc.colors.iter().map(|c| Color::Named(c.id)));
    v
}

/// A color's name as the panels show it: its name, or `#rrggbb`.
pub(crate) fn color_name(doc: &Document, c: Color) -> String {
    doc.color_name(c)
}

pub(crate) fn color32(doc: &Document, c: Color) -> Color32 {
    let rgb = doc.rgb(c);
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// A favorite color (the preferences' list) for a drawing: the drawing's
/// color of that name when it has the same value, else a new color of the
/// drawing under the name when it is free and a valid name, else the value.
pub(crate) fn favorite_color(app: &mut App, name: &str, hex: &str) -> String {
    let doc = app.engine.doc();
    let rgb = rustfig_model::Rgb::from_hex(hex);
    if let Some(f) = doc.colors.iter().find(|f| f.name == name) {
        return if Some(f.rgb) == rgb {
            name.to_string()
        } else {
            hex.to_string()
        };
    }
    if rustfig_model::valid_color_name(name)
        && Color::builtin(name).is_none()
        && app.run("color.define", json!({ "name": name, "rgb": hex })).is_some()
    {
        return name.to_string();
    }
    hex.to_string()
}

/// xfig's arrow type choices: type 0, then types 1–14 hollow and filled
/// (`arrowtype_choices` in `w_indpanel.c`, built with `ARROWS4TO14`).
const ARROW_CHOICES: i32 = 29;

/// Arrow mode in xfig's order: none, forward, both, backward.
fn arrow_mode(ind: &Indicator) -> usize {
    match (ind.forward_arrow, ind.backward_arrow) {
        (false, false) if ind.mid_arrow => 4,
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }
}

fn set_arrow_mode(app: &mut App, m: usize) {
    let (f, b) = match m % 5 {
        1 => (true, false),
        2 => (true, true),
        3 => (false, true),
        _ => (false, false),
    };
    set(
        app,
        json!({"forward_arrow": f, "backward_arrow": b, "mid_arrow": m % 5 == 4}),
    );
}

/// xfig's seven align choices (`halign_choices`, `valign_choices`).
const H_ALIGN: [&str; 7] = [
    "none",
    "left",
    "center",
    "right",
    "distribute_centers",
    "distribute_edges",
    "abut",
];
const V_ALIGN: [&str; 7] = [
    "none",
    "top",
    "center",
    "bottom",
    "distribute_centers",
    "distribute_edges",
    "abut",
];
const JUSTIFY: [Justify; 3] = [Justify::Left, Justify::Center, Justify::Right];
pub(crate) const JOINS: [JoinStyle; 3] = [JoinStyle::Miter, JoinStyle::Round, JoinStyle::Bevel];
pub(crate) const CAPS: [CapStyle; 3] = [CapStyle::Butt, CapStyle::Round, CapStyle::Projecting];

/// Grid choices (xfig's): none, then grid steps 1–4.
fn grid_choices() -> Vec<(Option<SnapMode>, bool)> {
    std::iter::once((None, false))
        .chain(SnapMode::ALL.iter().skip(2).map(|m| (Some(*m), false)))
        .chain(SnapMode::ALL.iter().skip(2).map(|m| (Some(*m), true)))
        .collect()
}

fn cycle<T: PartialEq + Copy>(list: &[T], cur: T, dir: i32) -> Option<T> {
    let n = list.len() as i32;
    if n == 0 {
        return None;
    }
    let i = list.iter().position(|x| *x == cur).map_or(0, |i| i as i32);
    list.get((i + dir).rem_euclid(n) as usize).copied()
}

/// The value as text (tooltips, accessibility, numeric buttons).
fn value_text(app: &App, a: Attr) -> String {
    value_text_of(&app.engine.indicator, app, a)
}

/// Whether a field shows its default value (a new figure's): the bar's ›
/// marks fields out of view that are not.
fn at_default(app: &App, a: Attr) -> bool {
    let tool = app.engine.tool();
    std::iter::once(a)
        .chain(merged_with(tool, a))
        .all(|a| value_text_of(&Indicator::default(), app, a) == value_text(app, a))
}

fn value_text_of(ind: &Indicator, app: &App, a: Attr) -> String {
    let u = grid_unit(app);
    match a {
        Attr::Zoom => format!("{:.2}", app.engine.view.zoom),
        Attr::Grid => grid_label(ind.grid, ind.grid_iso, u),
        Attr::PointPosn => ind.snap.label(u).to_string(),
        Attr::Depth => ind.depth.to_string(),
        Attr::RotnAngle => format!("{:.1}", ind.rotate_angle),
        Attr::NumSides => ind.sides.to_string(),
        Attr::NumCopies => ind.num_copies.to_string(),
        Attr::NumXCopies => ind.num_x_copies.to_string(),
        Attr::NumYCopies => ind.num_y_copies.to_string(),
        Attr::DimLine => "settings".to_string(),
        Attr::VAlign => ind.align_v.clone(),
        Attr::HAlign => ind.align_h.clone(),
        Attr::PenColor => color_name(app.engine.doc(), ind.pen_color),
        Attr::FillColor => color_name(app.engine.doc(), ind.fill_color),
        Attr::FillStyle => match ind.area_fill {
            -1 => "none".into(),
            f @ 0..=20 => format!("shade {f}"),
            f @ 21..=40 => format!("tint {f}"),
            f => format!("pattern {f}"),
        },
        Attr::ArcType => if ind.pie_arc { "pie wedge" } else { "open" }.into(),
        Attr::FlipAxis => if ind.flip_left_right { "left/right" } else { "up/down" }.into(),
        Attr::MeasureOnly => if ind.measure_only { "on" } else { "off" }.into(),
        Attr::TrimScope => if ind.trim_all { "all crossings" } else { "piece" }.into(),
        Attr::AngleGeom => ind.angle_geom.label().into(),
        Attr::SmartLinks => link_name(ind.linkmode).into(),
        Attr::LineWidth => ind.thickness.to_string(),
        Attr::LineStyle => ind.line.name().into(),
        Attr::JoinStyle => format!("{:?}", ind.join).to_lowercase(),
        Attr::CapStyle => format!("{:?}", ind.cap).to_lowercase(),
        Attr::ArrowMode => ["none", "forward", "both", "backward", "middle"]
            .get(arrow_mode(ind))
            .copied()
            .unwrap_or("none")
            .into(),
        Attr::ArrowType => {
            let a = ind.arrow;
            if a.kind == 0 {
                "type 0".into()
            } else {
                format!("{} type {}", if a.style == 1 { "solid" } else { "hollow" }, a.kind)
            }
        }
        Attr::ArrowSize => {
            // Thickness, width and length: absolute, or as multiples of the line width.
            let (t, w, h) = if ind.arrow_absolute {
                let u = rustfig_geom::FIG_PER_STYLE_UNIT;
                (ind.arrow.thickness, ind.arrow.width / u, ind.arrow.height / u)
            } else {
                ind.arrow_mult
            };
            format!(
                "{} {} {}{}",
                fmt_g(t),
                fmt_g(w),
                fmt_g(h),
                if ind.arrow_absolute { "" } else { " ×" }
            )
        }
        Attr::BoxRadius => ind.box_radius.to_string(),
        Attr::TextJust => format!("{:?}", ind.justify).to_lowercase(),
        Attr::TextAngle => format!("{:.1}", ind.text_angle),
        // The flags that are on, LaTeX first (xfig's `show_flags` showed
        // one flag at a time, "hidden=off"; review 2026-12-31).
        Attr::TextFlags => {
            let on: Vec<&str> = [
                (ind.special_text, "LaTeX"),
                (ind.hidden_text, "hidden"),
                (ind.rigid_text, "rigid"),
                (ind.text_boxed, "boxed"),
            ]
            .into_iter()
            .filter_map(|(b, n)| b.then_some(n))
            .collect();
            if on.is_empty() {
                "plain".into()
            } else {
                on.join(", ")
            }
        }
        Attr::FontSize => format!("{:.2}", ind.font_size),
        Attr::TextStep => format!("{:.1}", ind.text_step),
        Attr::TangentLength => format!("{:.2}", ind.tangent_length),
        Attr::FilletRadius => format!("{:.2}", ind.fillet_radius),
        Attr::MarkSize => format!("{:.2}", ind.mark_size),
        Attr::BraceTip => format!("{:.0} %", ind.brace_tip),
        Attr::AxesAngle => format!("{:.0}°", ind.axes_angle),
        Attr::AxesArrows => if ind.axes_arrows { "on" } else { "off" }.into(),
        Attr::AxesTicks if ind.axes_ticks <= 0.0 => "off".into(),
        Attr::AxesTicks => format!("{:.2}", ind.axes_ticks),
        Attr::AxesNumbers => if ind.axes_numbers { "on" } else { "off" }.into(),
        Attr::OffsetDistance => format!("{:.2}", ind.offset_distance),
        Attr::OffsetBoth => if ind.offset_both { "on" } else { "off" }.into(),
        Attr::ArrayAngle => format!("{:.0}°", ind.array_angle),
        Attr::ArrayRotate => if ind.array_rotate { "on" } else { "off" }.into(),
        Attr::ArrayGroup => if ind.array_group { "on" } else { "off" }.into(),
        Attr::Font => match &ind.local_font {
            Some(n) => n.clone(),
            None => font_name(ind.font, ind.postscript),
        },
    }
}

pub(crate) fn font_name(font: i32, postscript: bool) -> String {
    if postscript {
        rustfig_text::ps_font_display_name(font).to_string()
    } else {
        format!("LaTeX {}", rustfig_text::latex_font_name(font))
    }
}

/// Middle button (dir −1) and right button (dir +1).
/// A line width rounded to a half 1/80 inch, the UI's step (V3).
pub(crate) fn halves(v: f64) -> f64 {
    if v.is_finite() {
        (v * 2.0).round() / 2.0
    } else {
        0.0
    }
}

fn step(app: &mut App, a: Attr, dir: i32) {
    let ind = app.engine.indicator.clone();
    match a {
        Attr::Zoom => {
            app.run(if dir > 0 { "view.zoom_in" } else { "view.zoom_out" }, json!({}));
        }
        Attr::Grid => {
            if let Some((g, iso)) = cycle(&grid_choices(), (ind.grid, ind.grid_iso), dir) {
                set(app, json!({ "grid": g, "grid_iso": iso }));
            }
        }
        Attr::PointPosn => {
            if let Some(m) = cycle(&SnapMode::ALL, ind.snap, dir) {
                set(app, json!({ "snap": m }));
            }
        }
        Attr::Depth => set(
            app,
            json!({"depth": (ind.depth + dir).clamp(0, rustfig_model::MAX_DEPTH)}),
        ),
        Attr::RotnAngle => set(app, json!({"rotate_angle": step_rotn(ind.rotate_angle, dir)})),
        Attr::NumSides => set(app, json!({"sides": (ind.sides as i64 + i64::from(dir)).clamp(3, 200)})),
        Attr::NumCopies => set(
            app,
            json!({"num_copies": (i64::from(ind.num_copies) + i64::from(dir)).clamp(1, 99)}),
        ),
        Attr::NumXCopies => set(
            app,
            json!({"num_x_copies": (i64::from(ind.num_x_copies) + i64::from(dir)).clamp(0, 99)}),
        ),
        Attr::NumYCopies => set(
            app,
            json!({"num_y_copies": (i64::from(ind.num_y_copies) + i64::from(dir)).clamp(0, 99)}),
        ),
        Attr::DimLine => {}
        Attr::VAlign => {
            if let Some(v) = cycle(&V_ALIGN, ind.align_v.as_str(), dir) {
                set(app, json!({ "align_v": v }));
            }
        }
        Attr::HAlign => {
            if let Some(v) = cycle(&H_ALIGN, ind.align_h.as_str(), dir) {
                set(app, json!({ "align_h": v }));
            }
        }
        Attr::PenColor | Attr::FillColor => {
            let field = if a == Attr::PenColor { "pen_color" } else { "fill_color" };
            let cur = if a == Attr::PenColor {
                ind.pen_color
            } else {
                ind.fill_color
            };
            if let Some(c) = cycle(&colors(app.engine.doc()), cur, dir) {
                let mut m = serde_json::Map::new();
                m.insert(field.into(), json!(app.engine.doc().color_name(c)));
                set(app, Value::Object(m));
            }
        }
        // xfig darkens and lightens the fill one step at a time.
        Attr::FillStyle => {
            let plain = ind.fill_color.is_xfig_black() || ind.fill_color.is_xfig_white();
            set(app, json!({"area_fill": step_fill(ind.area_fill, plain, dir)}));
        }
        Attr::ArcType => set(app, json!({"pie_arc": !ind.pie_arc})),
        Attr::FlipAxis => set(app, json!({"flip_left_right": !ind.flip_left_right})),
        Attr::MeasureOnly => set(app, json!({"measure_only": !ind.measure_only})),
        Attr::TrimScope => set(app, json!({"trim_all": !ind.trim_all})),
        Attr::AngleGeom => {
            if let Some(m) = cycle(&AngleGeom::ALL, ind.angle_geom, dir) {
                set(app, json!({ "angle_geom": m }));
            }
        }
        Attr::SmartLinks => {
            if let Some(m) = cycle(&LinkMode::ALL, ind.linkmode, dir) {
                set(app, json!({ "linkmode": m }));
            }
        }
        Attr::LineWidth => set(
            app,
            json!({"thickness": halves(ind.thickness.units() + 0.5 * f64::from(dir)).clamp(0.0, 500.0)}),
        ),
        Attr::LineStyle => {
            if let Some(k) = cycle(&LineKind::ALL, ind.line, dir) {
                set(app, json!({ "line": k }));
            }
        }
        Attr::JoinStyle => {
            if let Some(j) = cycle(&JOINS, ind.join, dir) {
                set(app, json!({ "join": j }));
            }
        }
        Attr::CapStyle => {
            if let Some(c) = cycle(&CAPS, ind.cap, dir) {
                set(app, json!({ "cap": c }));
            }
        }
        Attr::ArrowMode => set_arrow_mode(app, (arrow_mode(&ind) as i32 + dir).rem_euclid(5) as usize),
        Attr::ArrowType => {
            let n = (arrow_choice_of(ind.arrow.kind, ind.arrow.style) + dir).rem_euclid(ARROW_CHOICES);
            set_arrow_type(app, &ind, n);
        }
        Attr::BoxRadius => set(app, json!({"box_radius": (ind.box_radius + dir).clamp(0, 1000)})),
        Attr::TextJust => {
            if let Some(j) = cycle(&JUSTIFY, ind.justify, dir) {
                set(app, json!({ "justify": j }));
            }
        }
        Attr::TextAngle => set(app, json!({"text_angle": step_angle(ind.text_angle, dir)})),
        Attr::FontSize => set(app, json!({"font_size": step_font_size(ind.font_size, dir)})),
        Attr::TextStep => set(app, json!({"text_step": step_text_step(ind.text_step, dir)})),
        // `inc_tangnormlen` / `dec_tangnormlen`: 0.1, within 0..20.
        Attr::TangentLength => {
            let v = ((ind.tangent_length + 0.1 * f64::from(dir)) * 100.0).round() / 100.0;
            set(app, json!({"tangent_length": v.clamp(0.0, 20.0)}));
        }
        Attr::FilletRadius => {
            let v = ((ind.fillet_radius + 0.05 * f64::from(dir)) * 100.0).round() / 100.0;
            set(app, json!({"fillet_radius": v.clamp(0.0, 100.0)}));
        }
        Attr::MarkSize => {
            let v = ((ind.mark_size + 0.01 * f64::from(dir)) * 100.0).round() / 100.0;
            set(app, json!({"mark_size": v.clamp(0.01, 10.0)}));
        }
        Attr::BraceTip => {
            let v = (ind.brace_tip + 5.0 * f64::from(dir)).round();
            set(app, json!({"brace_tip": v.clamp(0.0, 100.0)}));
        }
        Attr::AxesAngle => {
            let v = (ind.axes_angle + 15.0 * f64::from(dir)).round().rem_euclid(360.0);
            set(app, json!({ "axes_angle": v }));
        }
        Attr::AxesArrows => set(app, json!({"axes_arrows": !ind.axes_arrows})),
        Attr::AxesTicks => {
            let v = ((ind.axes_ticks + 0.05 * f64::from(dir)) * 100.0).round() / 100.0;
            set(app, json!({"axes_ticks": v.clamp(0.0, 10.0)}));
        }
        Attr::AxesNumbers => set(app, json!({"axes_numbers": !ind.axes_numbers})),
        Attr::OffsetDistance => {
            let v = ((ind.offset_distance + 0.05 * f64::from(dir)) * 100.0).round() / 100.0;
            set(app, json!({"offset_distance": v.clamp(0.01, 100.0)}));
        }
        Attr::OffsetBoth => set(app, json!({"offset_both": !ind.offset_both})),
        Attr::ArrayAngle => {
            // 15 degree steps, skipping 0 (no turn).
            let mut v = (ind.array_angle + 15.0 * f64::from(dir)).clamp(-360.0, 360.0);
            if v.abs() < 1e-6 {
                v = 15.0 * f64::from(dir);
            }
            set(app, json!({ "array_angle": v }));
        }
        Attr::ArrayRotate => set(app, json!({"array_rotate": !ind.array_rotate})),
        Attr::ArrayGroup => set(app, json!({"array_group": !ind.array_group})),
        Attr::Font => {
            let count = if ind.postscript {
                rustfig_text::PS_FONT_COUNT
            } else {
                rustfig_text::LATEX_FONT_COUNT
            };
            set(app, json!({"font": (ind.font + dir).rem_euclid(count.max(1))}));
        }
        // Middle and right switch LaTeX text, the flag used most (xfig's
        // `inc_flags` / `dec_flags` showed the next / previous flag).
        Attr::TextFlags => set(app, json!({"special_text": !ind.special_text})),
        // Opens a panel only.
        Attr::ArrowSize => {}
    }
}

/// xfig's `inc_rotnangle`/`dec_rotnangle`: the preset angles 15, 30, 45, 60,
/// 90, 120, 180, wrapping.
fn step_rotn(cur: f64, dir: i32) -> f64 {
    const P: [f64; 7] = [15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 180.0];
    if dir > 0 {
        P.iter().copied().find(|p| *p > cur).unwrap_or(15.0)
    } else {
        P.iter().rev().copied().find(|p| *p < cur).unwrap_or(180.0)
    }
}

/// xfig's `inc_elltextangle`/`dec_elltextangle`: the next multiple of 15
/// degrees, within -360..360.
fn step_angle(cur: f64, dir: i32) -> f64 {
    let v = if dir > 0 {
        ((cur + 15.0 + 1e-9) / 15.0).floor() * 15.0
    } else {
        ((cur - 15.0 - 1e-9) / 15.0).ceil() * 15.0
    };
    v.clamp(-360.0, 360.0)
}

/// xfig's `inc_fontsize`/`dec_fontsize`: steps of 1, 2 (from 24), 4 (from
/// 64) and 10 (from 120), kept within 1..500.
fn step_font_size(cur: f64, dir: i32) -> f64 {
    let v = if dir > 0 {
        if cur >= 120.0 {
            (cur / 10.0).floor() * 10.0 + 10.0
        } else if cur >= 64.0 {
            (cur / 4.0).floor() * 4.0 + 4.0
        } else if cur >= 24.0 {
            (cur / 2.0).floor() * 2.0 + 2.0
        } else {
            cur.floor() + 1.0
        }
    } else if cur > 120.0 {
        (cur / 10.0).ceil() * 10.0 - 10.0
    } else if cur > 64.0 {
        (cur / 4.0).ceil() * 4.0 - 4.0
    } else if cur > 24.0 {
        (cur / 2.0).ceil() * 2.0 - 2.0
    } else {
        cur.ceil() - 1.0
    };
    v.clamp(1.0, 500.0)
}

/// xfig's `inc_textstep`/`dec_textstep`: 0.1 below 2, 0.2 up to 5, 0.5 up to
/// 10, then 1; rounded to 0.1, within 0..1000.
fn step_text_step(cur: f64, dir: i32) -> f64 {
    let v = if dir > 0 {
        if cur >= 10.0 {
            cur.trunc() + 1.0
        } else if cur >= 5.0 {
            ((cur * 2.0 + 0.01).trunc()) / 2.0 + 0.5
        } else if cur >= 2.0 {
            ((cur * 5.0 + 0.01).trunc()) / 5.0 + 0.2
        } else {
            cur + 0.1
        }
    } else if cur > 10.0 {
        cur.trunc() - 1.0
    } else if cur > 5.0 {
        ((cur * 2.0 + 0.01).trunc()) / 2.0 - 0.5
    } else if cur > 2.0 {
        ((cur * 5.0 + 0.01).trunc()) / 5.0 - 0.2
    } else if cur > 0.4 {
        cur - 0.1
    } else {
        cur
    };
    ((v * 10.0).round() / 10.0).clamp(0.0, 1000.0)
}

/// xfig's `darken_fill`/`lighten_fill`: -1 (none) to 62, wrapping; the tints
/// 21..=40 are skipped for black, white and default fill colors.
fn step_fill(cur: i32, plain: bool, dir: i32) -> i32 {
    let mut v = cur + dir;
    if v > 62 {
        v = -1;
    } else if v < -1 {
        v = 62;
    }
    if plain && (21..=40).contains(&v) {
        v = if dir > 0 { 41 } else { 20 };
    }
    v
}

fn set_arrow_type(app: &mut App, ind: &Indicator, n: i32) {
    let (kind, style) = arrow_choice(n);
    let mut a = ind.arrow;
    a.kind = kind;
    a.style = style;
    set(app, json!({ "arrow": a }));
}

// ---- xfig's pictures (w_icons.c) -------------------------------------------

use crate::vector_icons::VIcon;
use crate::xfig_icons::{self as xi, Xbm};

fn arrow_type_icon(n: i32) -> &'static Xbm {
    const T: [&Xbm; 29] = [
        &xi::ARROW0,
        &xi::ARROW1O,
        &xi::ARROW1F,
        &xi::ARROW2O,
        &xi::ARROW2F,
        &xi::ARROW3O,
        &xi::ARROW3F,
        &xi::ARROW4O,
        &xi::ARROW4F,
        &xi::ARROW5O,
        &xi::ARROW5F,
        &xi::ARROW6O,
        &xi::ARROW6F,
        &xi::ARROW7O,
        &xi::ARROW7F,
        &xi::ARROW8O,
        &xi::ARROW8F,
        &xi::ARROW9A,
        &xi::ARROW9B,
        &xi::ARROW10O,
        &xi::ARROW10F,
        &xi::ARROW11O,
        &xi::ARROW11F,
        &xi::ARROW12O,
        &xi::ARROW12F,
        &xi::ARROW13A,
        &xi::ARROW13B,
        &xi::ARROW14A,
        &xi::ARROW14B,
    ];
    usize::try_from(n)
        .ok()
        .and_then(|i| T.get(i))
        .copied()
        .unwrap_or(&xi::ARROW0)
}

fn line_icon(k: LineKind) -> &'static Xbm {
    match k {
        LineKind::Dashed => &xi::DASHLINE,
        LineKind::Dotted => &xi::DOTTEDLINE,
        LineKind::DashDotted => &xi::DASHDOTLINE,
        LineKind::DashDoubleDotted => &xi::DASH2DOTSLINE,
        LineKind::DashTripleDotted => &xi::DASH3DOTSLINE,
        LineKind::Solid | LineKind::Default => &xi::SOLIDLINE,
    }
}

/// xfig's Smart Links pictures (`smartoff`, `smartmove`, `smartslide`).
/// xfig's Angle Geom pictures (`unconstrained`, `latexline`, `latexarrow`,
/// `mounthattan`, `manhattan`, `mountain`).
fn geom_icon(m: AngleGeom) -> &'static Xbm {
    match m {
        AngleGeom::Unconstrained => &xi::UNCONSTRAINED,
        AngleGeom::LatexLine => &xi::LATEXLINE,
        AngleGeom::LatexArrow => &xi::LATEXARROW,
        AngleGeom::MountHattan => &xi::MOUNTHATTAN,
        AngleGeom::Manhattan => &xi::MANHATTAN,
        AngleGeom::Mountain => &xi::MOUNTAIN,
    }
}

fn link_icon(m: LinkMode) -> &'static Xbm {
    match m {
        LinkMode::Off => &xi::SMARTOFF,
        LinkMode::Move => &xi::SMARTMOVE,
        LinkMode::Slide => &xi::SMARTSLIDE,
    }
}

fn link_name(m: LinkMode) -> &'static str {
    match m {
        LinkMode::Off => "off",
        LinkMode::Move => "move",
        LinkMode::Slide => "slide",
    }
}

fn join_icon(j: JoinStyle) -> &'static Xbm {
    match j {
        JoinStyle::Miter => &xi::JOINMITER,
        JoinStyle::Round => &xi::JOINROUND,
        JoinStyle::Bevel => &xi::JOINBEVEL,
    }
}

fn cap_icon(c: CapStyle) -> &'static Xbm {
    match c {
        CapStyle::Butt => &xi::CAPBUTT,
        CapStyle::Round => &xi::CAPROUND,
        CapStyle::Projecting => &xi::CAPPROJECT,
    }
}

const ARROW_MODE_ICONS: [&Xbm; 5] = [&xi::NOARROWS, &xi::FARROWS, &xi::FBARROWS, &xi::BARROWS, &xi::FARROWS];

fn just_icon(j: Justify) -> &'static Xbm {
    match j {
        Justify::Left => &xi::TEXTL,
        Justify::Center => &xi::TEXTC,
        Justify::Right => &xi::TEXTR,
    }
}

/// xfig's point positioning pictures: any, magnet, grid 1–4.
fn posn_icon(m: SnapMode) -> &'static Xbm {
    match m {
        SnapMode::Any => &xi::ANY,
        SnapMode::Fine => &xi::FINE_GRID,
        SnapMode::Small => &xi::GRID1,
        SnapMode::Medium => &xi::GRID2,
        SnapMode::Large => &xi::GRID3,
        SnapMode::Coarse => &xi::GRID4,
    }
}

fn grid_icon(g: Option<SnapMode>, iso: bool) -> &'static Xbm {
    let Some(m) = g else { return &xi::NONE };
    if !iso {
        return posn_icon(m);
    }
    match m {
        SnapMode::Small => &xi::GRID_ISO1,
        SnapMode::Medium => &xi::GRID_ISO2,
        SnapMode::Large => &xi::GRID_ISO3,
        _ => &xi::GRID_ISO4,
    }
}

fn grid_label(g: Option<SnapMode>, iso: bool, u: rustfig_engine::GridUnit) -> String {
    match g {
        None => "none".to_string(),
        Some(m) if iso => format!("{} isometric", m.label(u)),
        Some(m) => m.label(u).to_string(),
    }
}

fn align_icon(v: &str, horizontal: bool) -> &'static Xbm {
    match (v, horizontal) {
        ("left", true) => &xi::HALIGNL,
        ("center", true) => &xi::HALIGNC,
        ("distribute_centers", true) => &xi::HALIGNDC,
        ("distribute_edges", true) => &xi::HALIGNDE,
        ("abut", true) => &xi::HALIGNA,
        ("distribute_centers", false) => &xi::VALIGNDC,
        ("distribute_edges", false) => &xi::VALIGNDE,
        ("abut", false) => &xi::VALIGNA,
        ("right", true) => &xi::HALIGNR,
        ("top", false) => &xi::VALIGNT,
        ("center", false) => &xi::VALIGNC,
        ("bottom", false) => &xi::VALIGNB,
        _ => &xi::NONE,
    }
}

/// The picture of arc type `pie`.
/// Flip mode's axis: xfig's two Flip mode icons.
fn flip_pic(left_right: bool) -> Pic {
    Pic::traced(if left_right { &xi::FLIP_X } else { &xi::FLIP_Y })
}

fn arc_pic(pie: bool) -> Pic {
    let b = if pie { &xi::PIE_WEDGE_ARC } else { &xi::OPEN_ARC };
    Pic::of(b, VIcon::Arc { pie })
}

/// The picture of arrow mode `m` (xfig's order: none, forward, both, backward).
fn arrow_mode_pic(m: usize) -> Pic {
    if m == 4 {
        return Pic::of(&xi::FARROWS, VIcon::ArrowMid);
    }
    let (forward, backward) = match m {
        1 => (true, false),
        2 => (true, true),
        3 => (false, true),
        _ => (false, false),
    };
    let b = ARROW_MODE_ICONS.get(m).copied().unwrap_or(&xi::NOARROWS);
    Pic::of(b, VIcon::ArrowMode { backward, forward })
}

/// The picture of arrow choice `n`.
fn arrow_type_pic(n: i32) -> Pic {
    let (kind, style) = arrow_choice(n);
    Pic::of(arrow_type_icon(n), VIcon::Arrow(kind, style))
}

/// The picture xfig shows on an attribute button, if it shows one.
fn value_icon(app: &App, a: Attr) -> Option<Pic> {
    let ind = &app.engine.indicator;
    Some(match a {
        Attr::Grid => Pic::traced(grid_icon(ind.grid, ind.grid_iso)),
        Attr::PointPosn => Pic::traced(posn_icon(ind.snap)),
        Attr::HAlign => Pic::traced(align_icon(&ind.align_h, true)),
        Attr::VAlign => Pic::traced(align_icon(&ind.align_v, false)),
        Attr::ArcType => arc_pic(ind.pie_arc),
        Attr::FlipAxis => flip_pic(ind.flip_left_right),
        Attr::LineStyle => Pic::of(line_icon(ind.line), VIcon::Line(ind.line)),
        Attr::JoinStyle => Pic::of(join_icon(ind.join), VIcon::Join(ind.join)),
        Attr::AngleGeom => Pic::traced(geom_icon(ind.angle_geom)),
        Attr::SmartLinks => Pic::traced(link_icon(ind.linkmode)),
        Attr::CapStyle => Pic::of(cap_icon(ind.cap), VIcon::Cap(ind.cap)),
        Attr::ArrowMode => arrow_mode_pic(arrow_mode(ind)),
        Attr::ArrowType => arrow_type_pic(arrow_choice_of(ind.arrow.kind, ind.arrow.style)),
        Attr::TextJust => Pic::of(just_icon(ind.justify), VIcon::Justify(ind.justify)),
        _ => return None,
    })
}

/// A row (wrapping every `per_row`) of xfig pictures to choose from;
/// returns the index clicked.
/// A picture: xfig's bitmap, or the same drawn as a vector (W9).
#[derive(Clone, Copy)]
enum Pic {
    Bitmap(&'static Xbm),
    Vector(VIcon),
}

impl Pic {
    /// The vector picture (the bitmap stays the reference it was traced from).
    fn of(_bitmap: &'static Xbm, vector: VIcon) -> Pic {
        Pic::Vector(vector)
    }

    /// The traced vector drawing of xfig's bitmap, or the bitmap itself
    /// where it has not been traced.
    fn traced(bitmap: &'static Xbm) -> Pic {
        if crate::mode_icons::traced(bitmap.name) {
            Pic::Vector(VIcon::Traced(bitmap.name))
        } else {
            Pic::Bitmap(bitmap)
        }
    }

    fn paint(self, ui: &Ui, r: Rect, tint: Color32) {
        match self {
            Pic::Bitmap(b) => crate::xfig_icons::paint(ui, b, r, tint),
            Pic::Vector(v) => crate::vector_icons::paint(ui, v, r, tint),
        }
    }
}

/// Remember that choice `value` of the picker `id` is under the pointer in
/// this frame (read back with [`hovered`] right after the picker is drawn).
pub(crate) fn note_hover(ctx: &egui::Context, id: &str, value: i64) {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("hover_choice", id)), (value, frame)));
}

/// The choice of picker `id` under the pointer in this frame, if any.
pub(crate) fn hovered(ctx: &egui::Context, id: &str) -> Option<i64> {
    let frame = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(i64, u64)>(egui::Id::new(("hover_choice", id))))
        .filter(|(_, f)| *f == frame)
        .map(|(v, _)| v)
}

fn icon_choices(ui: &mut Ui, id: &str, items: &[(bool, String, Pic)], per_row: usize) -> Option<usize> {
    let mut chosen = None;
    egui::Grid::new(("icon_choices", id))
        .spacing(vec2(2.0, 2.0))
        .show(ui, |ui| {
            for (i, (selected, name, icon)) in items.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                let v = ui.style().interact_selectable(&resp, *selected);
                ui.painter().rect_filled(r, 2.0, v.weak_bg_fill);
                icon.paint(ui, r, ui.visuals().text_color());
                if *selected {
                    ui.painter().rect_stroke(
                        r,
                        2.0,
                        Stroke::new(2.0_f32, ui.visuals().selection.stroke.color),
                        egui::StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    chosen = Some(i);
                }
                if resp.hovered() {
                    note_hover(ui.ctx(), id, i as i64);
                }
                resp.on_hover_text(name.as_str()).widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, *selected, name)
                });
                if per_row > 0 && i % per_row == per_row - 1 {
                    ui.end_row();
                }
            }
        });
    chosen
}

/// A pictorial menu (W10-21): a button showing the picture of the current
/// value; its pop-up lists every value as a picture (the same pictures and
/// grid as the indicator panel's choice panel). Returns the index chosen.
fn pic_menu(
    ui: &mut Ui,
    id: &str,
    name: &str,
    current: Pic,
    items: &[(bool, String, Pic)],
    per_row: usize,
) -> Option<usize> {
    let mut chosen = None;
    // One framed picture button; its pop-up is the indicator's choice grid.
    let (r, resp) = ui.allocate_exact_size(vec2(PIC_BTN * 1.5, PIC_BTN), Sense::click());
    let v = ui.style().interact(&resp);
    ui.painter()
        .rect(r, 3.0, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
    current.paint(ui, r.shrink(2.0), ui.visuals().text_color());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let resp = resp.on_hover_text(name);
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            chosen = icon_choices(ui, id, items, per_row);
        });
    chosen
}

/// Height of a pictorial button and of every row of the edit panel.
pub(crate) const PIC_BTN: f32 = 28.0;

/// Line style menu with pictures (edit panel).
pub(crate) fn line_menu(ui: &mut Ui, id: &str, cur: LineKind) -> Option<LineKind> {
    let items: Vec<_> = LineKind::ALL
        .iter()
        .map(|k| (cur == *k, k.name().to_string(), Pic::of(line_icon(*k), VIcon::Line(*k))))
        .collect();
    let pic = Pic::of(line_icon(cur), VIcon::Line(cur));
    pic_menu(ui, id, cur.name(), pic, &items, 6).and_then(|i| LineKind::ALL.get(i).copied())
}

/// Cap style menu with pictures (edit panel).
pub(crate) fn cap_menu(ui: &mut Ui, id: &str, cur: CapStyle) -> Option<CapStyle> {
    let items: Vec<_> = CAPS
        .iter()
        .map(|c| {
            (
                cur == *c,
                format!("{c:?}").to_lowercase(),
                Pic::of(cap_icon(*c), VIcon::Cap(*c)),
            )
        })
        .collect();
    let pic = Pic::of(cap_icon(cur), VIcon::Cap(cur));
    pic_menu(ui, id, &format!("{cur:?}").to_lowercase(), pic, &items, 3).and_then(|i| CAPS.get(i).copied())
}

/// Join style menu with pictures (edit panel).
pub(crate) fn join_menu(ui: &mut Ui, id: &str, cur: JoinStyle) -> Option<JoinStyle> {
    let items: Vec<_> = JOINS
        .iter()
        .map(|j| {
            (
                cur == *j,
                format!("{j:?}").to_lowercase(),
                Pic::of(join_icon(*j), VIcon::Join(*j)),
            )
        })
        .collect();
    let pic = Pic::of(join_icon(cur), VIcon::Join(cur));
    pic_menu(ui, id, &format!("{cur:?}").to_lowercase(), pic, &items, 3).and_then(|i| JOINS.get(i).copied())
}

/// Arrow type menu with pictures (edit panel): xfig's 29 choices.
pub(crate) fn arrow_menu(ui: &mut Ui, id: &str, cur: i32) -> Option<i32> {
    let items: Vec<_> = (0..ARROW_CHOICES)
        .map(|n| (n == cur, crate::dialogs::arrow_choice_label(n), arrow_type_pic(n)))
        .collect();
    pic_menu(
        ui,
        id,
        &crate::dialogs::arrow_choice_label(cur),
        arrow_type_pic(cur),
        &items,
        9,
    )
    .map(|i| i as i32)
}

// ---- value pictures ------------------------------------------------------

fn draw_value(app: &App, ui: &Ui, p: &Painter, r: Rect, button: Rect, tk: &Tokens, a: Attr) {
    let ind = &app.engine.indicator;
    let doc = app.engine.doc();
    let ink = ui.visuals().text_color();
    let small = egui::FontId::proportional(VALUE_SIZE);
    let text_right = |s: &str| {
        p.text(r.right_center(), egui::Align2::RIGHT_CENTER, s, small.clone(), ink);
    };
    let _ = button;
    if let Some(icon) = value_icon(app, a) {
        // xfig's 32×32 picture, a little taller than the value line.
        let side = (r.height() + 4.0).min(r.width());
        let sq = Rect::from_center_size(
            r.center() - vec2(0.0, 1.0),
            vec2(side * 1.4, side).min(r.size() + vec2(0.0, 4.0)),
        );
        icon.paint(ui, sq, ink);
        return;
    }
    match a {
        Attr::ArrowSize => {
            // The value box under the one-line label, like Arrow Type's picture.
            arrow_size_face(ui, ind, r, ink);
        }
        Attr::BoxRadius => {
            // The picture right of the label, the radius as a number at the right.
            let num = ind.box_radius.to_string();
            text_right(&num);
            let w = p.layout_no_wrap(num, small.clone(), ink).size().x;
            let pic = Rect::from_min_max(
                pos2(r.left(), r.top() - 1.0),
                pos2((r.right() - w - 3.0).max(r.left() + 8.0), r.bottom() + 1.0),
            );
            box_curve_face(ui, ind, pic, ink);
        }
        Attr::PenColor | Attr::FillColor => {
            let c = if a == Attr::PenColor {
                ind.pen_color
            } else {
                ind.fill_color
            };
            let side = r.height().min(16.0);
            let sw = Rect::from_min_size(pos2(r.right() - side, r.center().y - side / 2.0), vec2(side, side));
            p.rect_filled(sw, 2.0, color32(doc, c));
            p.rect_stroke(sw, 2.0, Stroke::new(1.0_f32, tk.muted), egui::StrokeKind::Inside);
            // The name left of the swatch, cut with "…" when long.
            let mut job = egui::text::LayoutJob::simple_singleline(color_name(doc, c), small, ink);
            job.wrap = egui::text::TextWrapping {
                max_width: (sw.left() - r.left() - 3.0).max(1.0),
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('…'),
            };
            let g = p.layout_job(job);
            p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, ink);
        }
        Attr::FillStyle => {
            let sw = Rect::from_center_size(r.center(), vec2(r.height().min(26.0), r.height().min(26.0)));
            fill_swatch(p, sw, doc, (ind.pen_color, ind.fill_color), ind.area_fill, ink, tk);
        }
        Attr::LineWidth => {
            text_right(&ind.thickness.to_string());
            let y = r.center().y;
            let w = (ind.thickness.units() as f32).clamp(0.5, 8.0);
            p.line_segment([pos2(r.left(), y), pos2(r.right() - 16.0, y)], Stroke::new(w, ink));
        }
        _ => text_right(&value_text(app, a)),
    }
}

/// A merged field's value (see [`companions`]): Fill's swatch shows the
/// pattern in the fill color (struck through when not filled); Line shows
/// the dashes, then join and cap; Arrows the ends, then the head.
fn draw_merged(app: &App, ui: &Ui, p: &Painter, r: Rect, button: Rect, tk: &Tokens, a: Attr) {
    let ind = &app.engine.indicator;
    let doc = app.engine.doc();
    let ink = ui.visuals().text_color();
    let pic = |pic: Option<Pic>, at: Rect| {
        if let Some(icon) = pic {
            icon.paint(ui, at, ink);
        }
    };
    match a {
        Attr::FillColor => {
            let side = r.height().min(16.0);
            let sw = Rect::from_min_size(pos2(r.right() - side, r.center().y - side / 2.0), vec2(side, side));
            if ind.area_fill < 0 {
                // The color, struck through: set, but nothing filled.
                p.rect_filled(sw, 2.0, color32(doc, ind.fill_color));
                p.line_segment([sw.left_bottom(), sw.right_top()], Stroke::new(1.5_f32, tk.muted));
            } else {
                fill_swatch(p, sw, doc, (ind.pen_color, ind.fill_color), ind.area_fill, ink, tk);
            }
            p.rect_stroke(sw, 2.0, Stroke::new(1.0_f32, tk.muted), egui::StrokeKind::Inside);
            let name = if ind.area_fill < 0 {
                "no fill".to_string()
            } else {
                color_name(doc, ind.fill_color)
            };
            let mut job = egui::text::LayoutJob::simple_singleline(name, egui::FontId::proportional(VALUE_SIZE), ink);
            job.wrap = egui::text::TextWrapping {
                max_width: (sw.left() - r.left() - 3.0).max(1.0),
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('…'),
            };
            let g = p.layout_job(job);
            p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, ink);
        }
        Attr::LineStyle | Attr::ArrowMode => {
            // The main picture in the left half, the companions' smaller
            // ones after it.
            let main = Rect::from_min_max(
                r.min - vec2(0.0, 4.0),
                pos2(r.left() + r.width() * 0.5, r.bottom() + 4.0),
            );
            pic(bar_pic(app, a), main);
            let comps: Vec<Attr> = companions(a)
                .iter()
                .copied()
                .filter(|c| *c != Attr::ArrowSize)
                .collect();
            let n = comps.len().max(1) as f32;
            let w = (r.right() - main.right() - 2.0) / n;
            for (i, c) in comps.iter().enumerate() {
                let x = main.right() + 2.0 + w * i as f32;
                let at = Rect::from_center_size(pos2(x + w / 2.0, r.center().y - 1.0), vec2(w, r.height() + 2.0));
                pic(bar_pic(app, *c), at);
            }
        }
        _ => draw_value(app, ui, p, r, button, tk, a),
    }
}

/// A merged field's pictures: the dashes and arrows heavier than in the
/// pop-ups' cells, so they read at the bar's size.
fn bar_pic(app: &App, a: Attr) -> Option<Pic> {
    let ind = &app.engine.indicator;
    match a {
        Attr::LineStyle => Some(Pic::Vector(VIcon::BarLine(ind.line))),
        Attr::ArrowType => {
            let (kind, style) = arrow_choice(arrow_choice_of(ind.arrow.kind, ind.arrow.style));
            Some(Pic::Vector(VIcon::BarArrow(kind, style)))
        }
        Attr::ArrowMode => Some(Pic::Vector(match arrow_mode(ind) {
            4 => VIcon::BarArrowMid,
            m => VIcon::BarArrowMode {
                backward: m == 2 || m == 3,
                forward: m == 1 || m == 2,
            },
        })),
        _ => value_icon(app, a),
    }
}

/// A swatch of an area fill: none, a shade or tint of the fill color, or a
/// pattern drawn in the pen color over the fill color.
/// A fill-style box as xfig's panel draws it: shades and tints in the fill
/// color, patterns in the pen color on the fill color (as fig2dev fills
/// them), at a scale where the lines stay apart.
fn fill_swatch(
    p: &Painter,
    r: Rect,
    doc: &Document,
    (pen_color, fill_color): (Color, Color),
    area_fill: i32,
    ink: Color32,
    tk: &Tokens,
) {
    let stroke = Stroke::new(1.0_f32, tk.muted);
    match area_fill {
        -1 => {
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "NONE",
                egui::FontId::proportional(9.0),
                ink,
            );
        }
        f @ 0..=40 => {
            let base = doc.rgb(fill_color);
            let rgb = area_fill_color(base, fill_color.is_xfig_black(), fill_color.is_xfig_white(), f).unwrap_or(base);
            p.rect_filled(r, 0.0, Color32::from_rgb(rgb.r, rgb.g, rgb.b));
        }
        kind => {
            let bg: Rgb = doc.rgb(fill_color);
            p.rect_filled(r, 0.0, Color32::from_rgb(bg.r, bg.g, bg.b));
            if let Some(t) = rustfig_render::pattern::tile(kind) {
                // Pattern space has y up; 0.7 points per pattern unit keeps
                // the lines of the dense patterns apart.
                let (tw, th) = (t.width.max(1.0), t.height.max(1.0));
                let s = 0.7;
                let pen = doc.rgb(pen_color);
                let pen = Color32::from_rgb(pen.r, pen.g, pen.b);
                let painter = p.with_clip_rect(r);
                let ny = (f64::from(r.height()) / (th * s)).ceil() as i32 + 1;
                let nx = (f64::from(r.width()) / (tw * s)).ceil() as i32 + 1;
                for ty in 0..ny.clamp(1, 64) {
                    for tx in 0..nx.clamp(1, 64) {
                        for l in &t.lines {
                            let pts: Vec<Pos2> = l
                                .iter()
                                .map(|&(x, y)| {
                                    pos2(
                                        r.left() + ((x + f64::from(tx) * tw) * s) as f32,
                                        r.top() + ((th - y + f64::from(ty) * th) * s) as f32,
                                    )
                                })
                                .collect();
                            painter.add(egui::Shape::line(pts, Stroke::new(0.8_f32, pen)));
                        }
                    }
                }
            }
        }
    }
    p.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
}

// ---- choice panels ---------------------------------------------------------

/// A clickable cell with a picture; returns whether it was clicked.
/// Whether the last [`cell`] drawn is under the pointer.
fn last_cell_hovered(ui: &Ui) -> bool {
    ui.ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::new("cell_hovered")).unwrap_or(false))
}

fn cell(ui: &mut Ui, size: egui::Vec2, selected: bool, name: &str, paint: impl FnOnce(&Painter, Rect)) -> bool {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let v = ui.style().interact_selectable(&resp, selected);
    ui.painter().rect_filled(r, 2.0, v.weak_bg_fill);
    paint(ui.painter(), r.shrink(3.0));
    if selected {
        ui.painter().rect_stroke(
            r,
            2.0,
            Stroke::new(2.0_f32, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Inside,
        );
    }
    let clicked = resp.clicked();
    let hot = resp.hovered();
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("cell_hovered"), hot));
    resp.on_hover_text(name)
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, name));
    clicked
}

/// The Fill Style choice panel's swatches (shared by the indicator and the edit
/// panel): NONE, shades and tints of the fill color (no tints for black,
/// white and default), then the patterns in the pen color.
pub(crate) fn fill_choices_grid(
    ui: &mut Ui,
    doc: &Document,
    (pen, fill): (Color, Color),
    current: i32,
    tk: &Tokens,
) -> Option<i32> {
    let mut chosen = None;
    let ink = ui.visuals().text_color();
    ui.label("Fill Style");
    egui::Grid::new("fill_shades").spacing(vec2(2.0, 2.0)).show(ui, |ui| {
        let plain = fill.is_xfig_black() || fill.is_xfig_white();
        for (i, f) in (-1..=40).filter(|f| !(plain && (21..=40).contains(f))).enumerate() {
            let name = if f < 0 { "none".to_string() } else { format!("{f}") };
            if cell(ui, vec2(32.0, 32.0), current == f, &name, |p, r| {
                fill_swatch(p, r, doc, (pen, fill), f, ink, tk)
            }) {
                chosen = Some(f);
            }
            if last_cell_hovered(ui) {
                note_hover(ui.ctx(), "fill", i64::from(f));
            }
            if i % 11 == 10 {
                ui.end_row();
            }
        }
    });
    ui.label("Patterns");
    egui::Grid::new("fill_patterns").spacing(vec2(2.0, 2.0)).show(ui, |ui| {
        for (i, f) in (41..=62).enumerate() {
            let name = rustfig_render::pattern::PATTERN_NAMES
                .get(i)
                .copied()
                .unwrap_or("pattern");
            if cell(ui, vec2(32.0, 32.0), current == f, name, |p, r| {
                fill_swatch(p, r, doc, (pen, fill), f, ink, tk)
            }) {
                chosen = Some(f);
            }
            if last_cell_hovered(ui) {
                note_hover(ui.ctx(), "fill", i64::from(f));
            }
            if i % 11 == 10 {
                ui.end_row();
            }
        }
    });
    chosen
}

/// The edit panel's fill style: a button showing the current fill that opens
/// the indicator's choice panel, and xfig's words for it beside it.
pub(crate) fn fill_menu(ui: &mut Ui, doc: &Document, (pen, fill): (Color, Color), current: i32) -> Option<i32> {
    let tk = Tokens::for_dark(ui.visuals().dark_mode);
    let mut chosen = None;
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(PIC_BTN * 1.5, PIC_BTN), Sense::click());
        fill_swatch(
            ui.painter(),
            r,
            doc,
            (pen, fill),
            current,
            ui.visuals().text_color(),
            &tk,
        );
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Fill style choices"));
        egui::Popup::from_toggle_button_response(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                chosen = fill_choices_grid(ui, doc, (pen, fill), current, &tk);
            });
        ui.label(fill_words(current));
    });
    chosen
}

/// xfig's words for an area fill: "No fill", "Filled 50 %", "Pattern 3".
pub(crate) fn fill_words(area: i32) -> String {
    match area {
        ..=-1 => "No fill".into(),
        f @ 0..=40 => format!("Filled {} %", f * 5),
        f => format!("Pattern {}", f - 41),
    }
}

fn choice_panel(app: &mut App, ui: &mut Ui, tk: &Tokens, a: Attr) {
    // xfig's Fill Style panel names its own sections ("Fill Style",
    // "Patterns").
    if a != Attr::FillStyle {
        ui.label(egui::RichText::new(a.name()).strong());
    }
    let ind = app.engine.indicator.clone();
    match a {
        Attr::Zoom => {
            // xfig's number pop-up with the Integer zoom check box.
            let mut z = nval_draft(ui, a, app.engine.view.zoom);
            if ui
                .add(
                    egui::DragValue::new(&mut z)
                        .range(0.01..=128.0)
                        .speed(0.01)
                        .fixed_decimals(2),
                )
                .changed()
            {
                nval_store(ui, a, z);
            }
            let mut int_zoom = app.engine.view.integer_zoom;
            if ui.checkbox(&mut int_zoom, "Integer zoom").changed() {
                app.run("view.set_integer_zoom", json!({ "on": int_zoom }));
            }
            ui.horizontal(|ui| {
                if ui.button("Fit to canvas").clicked() {
                    app.run("view.zoom_fit", json!({}));
                    nval_forget(ui, a);
                }
                if ui.button("1.00").clicked() {
                    app.run("view.zoom_set", json!({ "zoom": 1.0 }));
                    nval_forget(ui, a);
                }
            });
            let (set_it, cancel) = nval_buttons(ui);
            if set_it {
                app.run("view.zoom_set", json!({ "zoom": z }));
            }
            if set_it || cancel {
                nval_forget(ui, a);
                ui.close();
            }
        }
        Attr::Grid => {
            let u = grid_unit(app);
            let list = grid_choices();
            let items: Vec<_> = list
                .iter()
                .map(|(g, iso)| {
                    (
                        ind.grid == *g && (ind.grid_iso == *iso || g.is_none()),
                        grid_label(*g, *iso, u),
                        Pic::traced(grid_icon(*g, *iso)),
                    )
                })
                .collect();
            if let Some((g, iso)) = icon_choices(ui, "grid", &items, 5).and_then(|i| list.get(i)) {
                set(app, json!({ "grid": g, "grid_iso": iso }));
            }
        }
        Attr::PointPosn => {
            let u = grid_unit(app);
            let items: Vec<_> = SnapMode::ALL
                .iter()
                .map(|m| (ind.snap == *m, m.label(u).to_string(), Pic::traced(posn_icon(*m))))
                .collect();
            if let Some(m) = icon_choices(ui, "posn", &items, 6).and_then(|i| SnapMode::ALL.get(i)) {
                set(app, json!({ "snap": m }));
            }
        }
        Attr::VAlign | Attr::HAlign => {
            let horizontal = a == Attr::HAlign;
            let (list, cur, field) = if horizontal {
                (H_ALIGN, ind.align_h.as_str(), "align_h")
            } else {
                (V_ALIGN, ind.align_v.as_str(), "align_v")
            };
            let items: Vec<_> = list
                .iter()
                .map(|v| (cur == *v, (*v).to_string(), Pic::traced(align_icon(v, horizontal))))
                .collect();
            if let Some(v) = icon_choices(ui, field, &items, 4).and_then(|i| list.get(i)) {
                let mut m = serde_json::Map::new();
                m.insert(field.into(), json!(v));
                set(app, Value::Object(m));
            }
        }
        Attr::PenColor | Attr::FillColor => {
            let field = if a == Attr::PenColor { "pen_color" } else { "fill_color" };
            let cur = if a == Attr::PenColor {
                ind.pen_color
            } else {
                ind.fill_color
            };
            let doc_colors = colors(app.engine.doc());
            let mut chosen: Option<String> = None;
            egui::Grid::new(("colors", field))
                .spacing(vec2(2.0, 2.0))
                .show(ui, |ui| {
                    let muted = crate::theme::Tokens::for_dark(ui.visuals().dark_mode).muted;
                    for (i, c) in doc_colors.iter().enumerate() {
                        let col = color32(app.engine.doc(), *c);
                        let name = color_name(app.engine.doc(), *c);
                        if cell(ui, vec2(34.0, 20.0), *c == cur, &name, |p, r| {
                            p.rect_filled(r, 1.0, col);
                            p.rect_stroke(r, 1.0, Stroke::new(1.0_f32, muted), egui::StrokeKind::Inside);
                        }) {
                            chosen = Some(name);
                        }
                        if i % 7 == 6 {
                            ui.end_row();
                        }
                    }
                });
            // The user's own colors (E1): picking one adds it to the drawing.
            let user = app.engine.prefs.rustfig.user_colors.clone();
            if !user.is_empty() {
                ui.label(egui::RichText::new("Your colors").small());
                egui::Grid::new(("user_colors", field))
                    .spacing(vec2(2.0, 2.0))
                    .show(ui, |ui| {
                        for (i, uc) in user.iter().enumerate() {
                            let rgb = rustfig_model::Rgb::from_hex(&uc.rgb).unwrap_or(rustfig_model::Rgb::BLACK);
                            let col = Color32::from_rgb(rgb.r, rgb.g, rgb.b);
                            if cell(ui, vec2(34.0, 20.0), false, &uc.name, |p, r| {
                                p.rect_filled(r, 1.0, col);
                            }) {
                                chosen = Some(favorite_color(app, &uc.name, &uc.rgb));
                            }
                            if i % 7 == 6 {
                                ui.end_row();
                            }
                        }
                    });
            }
            // Colors used lately (E4, W10-36), kept in the preferences.
            let recent: Vec<rustfig_model::Rgb> = app
                .engine
                .prefs
                .rustfig
                .recent_colors
                .iter()
                .filter_map(|h| rustfig_model::Rgb::from_hex(h))
                .collect();
            if !recent.is_empty() {
                ui.label(egui::RichText::new("Recent").small());
                ui.horizontal(|ui| {
                    for rgb in recent {
                        let hex = rgb.to_hex();
                        let col = Color32::from_rgb(rgb.r, rgb.g, rgb.b);
                        if cell(ui, vec2(22.0, 20.0), false, &format!("Recent {hex}"), |p, r| {
                            p.rect_filled(r, 1.0, col);
                        }) {
                            chosen = Some(hex);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("More…").clicked() {
                    crate::color_dialog::open(app, cur);
                }
            });
            if let Some(c) = chosen {
                app.run("color.use", json!({ "color": c }));
                let mut m = serde_json::Map::new();
                m.insert(field.into(), json!(c));
                set(app, Value::Object(m));
            }
        }
        Attr::FillStyle => {
            let chosen = fill_choices_grid(ui, app.engine.doc(), (ind.pen_color, ind.fill_color), ind.area_fill, tk);
            // xfig's Cancel: any click closes the panel; this one sets nothing.
            let _ = ui.button("Cancel");
            if let Some(f) = chosen {
                set(app, json!({ "area_fill": f }));
            } else if let Some(f) = hovered(ui.ctx(), "fill") {
                find_preview(app, json!({ "area_fill": f }));
            }
        }
        Attr::AxesArrows => {
            for (on, text) in [(true, "on: arrowheads at the tips"), (false, "off: plain lines")] {
                if ui.selectable_label(ind.axes_arrows == on, text).clicked() {
                    set(app, json!({ "axes_arrows": on }));
                }
            }
        }
        Attr::ArrayRotate => {
            for (on, text) in [
                (true, "on: the copies turn"),
                (false, "off: they keep their orientation"),
            ] {
                if ui.selectable_label(ind.array_rotate == on, text).clicked() {
                    set(app, json!({ "array_rotate": on }));
                }
            }
        }
        Attr::ArrayGroup => {
            for (on, text) in [(true, "on: glued into one compound"), (false, "off: separate objects")] {
                if ui.selectable_label(ind.array_group == on, text).clicked() {
                    set(app, json!({ "array_group": on }));
                }
            }
        }
        Attr::OffsetBoth => {
            for (on, text) in [(false, "off: on the side clicked"), (true, "on: a copy on each side")] {
                if ui.selectable_label(ind.offset_both == on, text).clicked() {
                    set(app, json!({ "offset_both": on }));
                }
            }
        }
        Attr::AxesNumbers => {
            for (on, text) in [(true, "on: numbers at the ticks"), (false, "off: ticks only")] {
                if ui.selectable_label(ind.axes_numbers == on, text).clicked() {
                    set(app, json!({ "axes_numbers": on }));
                }
            }
        }
        Attr::MeasureOnly => {
            for (on, text) in [(false, "off: draw the dimension"), (true, "on: show the value only")] {
                if ui.selectable_label(ind.measure_only == on, text).clicked() {
                    set(app, json!({ "measure_only": on }));
                }
            }
        }
        Attr::TrimScope => {
            for (all, text) in [
                (false, "piece: cut away the piece clicked"),
                (true, "all crossings: split there, remove nothing"),
            ] {
                if ui.selectable_label(ind.trim_all == all, text).clicked() {
                    set(app, json!({ "trim_all": all }));
                }
            }
        }
        Attr::FlipAxis => {
            let items = [
                (!ind.flip_left_right, "up/down".to_string(), flip_pic(false)),
                (ind.flip_left_right, "left/right".to_string(), flip_pic(true)),
            ];
            if let Some(i) = icon_choices(ui, "flip_axis", &items, 2) {
                set(app, json!({ "flip_left_right": i == 1 }));
            }
        }
        Attr::ArcType => {
            let items = [
                (!ind.pie_arc, "open".to_string(), arc_pic(false)),
                (ind.pie_arc, "pie wedge".to_string(), arc_pic(true)),
            ];
            if let Some(i) = icon_choices(ui, "arc", &items, 2) {
                set(app, json!({ "pie_arc": i == 1 }));
            }
        }
        Attr::AngleGeom => {
            let items: Vec<_> = AngleGeom::ALL
                .iter()
                .map(|m| (ind.angle_geom == *m, m.label().to_string(), Pic::traced(geom_icon(*m))))
                .collect();
            if let Some(m) = icon_choices(ui, "angle_geom", &items, 3).and_then(|i| AngleGeom::ALL.get(i)) {
                set(app, json!({ "angle_geom": m }));
            }
        }
        Attr::SmartLinks => {
            let modes = [LinkMode::Off, LinkMode::Move, LinkMode::Slide];
            let items: Vec<_> = modes
                .iter()
                .map(|m| {
                    (
                        ind.linkmode == *m,
                        link_name(*m).to_string(),
                        Pic::traced(link_icon(*m)),
                    )
                })
                .collect();
            if let Some(m) = icon_choices(ui, "smart_links", &items, 3).and_then(|i| modes.get(i)) {
                set(app, json!({ "linkmode": m }));
            }
        }
        Attr::LineStyle => {
            let items: Vec<_> = LineKind::ALL
                .iter()
                .map(|k| {
                    (
                        ind.line == *k,
                        k.name().to_string(),
                        Pic::of(line_icon(*k), VIcon::Line(*k)),
                    )
                })
                .collect();
            if let Some(k) = icon_choices(ui, "line", &items, 6).and_then(|i| LineKind::ALL.get(i)) {
                set(app, json!({ "line": k }));
            } else if let Some(k) = hovered(ui.ctx(), "line").and_then(|i| LineKind::ALL.get(i as usize)) {
                find_preview(app, json!({ "line": k }));
            }
            // xfig: "Default dash length" and "Default dot gap" (0..10000,
            // both shown; a value of 0 or less means the default).
            let mut dash = ind.style_val;
            let mut gap = ind.dot_gap;
            let mut changed = false;
            egui::Grid::new("dash_gap").show(ui, |ui| {
                ui.label("Default dash length")
                    .on_hover_text(crate::dialogs::LINE_STYLE_VALUE_HELP);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut dash)
                            .range(0.0..=10000.0)
                            .speed(0.1)
                            .max_decimals(1),
                    )
                    .changed();
                ui.end_row();
                ui.label("Default dot gap")
                    .on_hover_text(crate::dialogs::LINE_STYLE_VALUE_HELP);
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut gap)
                            .range(0.0..=10000.0)
                            .speed(0.1)
                            .max_decimals(1),
                    )
                    .changed();
                ui.end_row();
            });
            if changed {
                set(
                    app,
                    json!({ "style_val": if dash <= 0.0 { 4.0 } else { dash }, "dot_gap": if gap <= 0.0 { 3.0 } else { gap } }),
                );
            }
        }
        Attr::JoinStyle => {
            let items: Vec<_> = JOINS
                .iter()
                .map(|j| {
                    (
                        ind.join == *j,
                        format!("{j:?}").to_lowercase(),
                        Pic::of(join_icon(*j), VIcon::Join(*j)),
                    )
                })
                .collect();
            if let Some(j) = icon_choices(ui, "join", &items, 3).and_then(|i| JOINS.get(i)) {
                set(app, json!({ "join": j }));
            } else if let Some(j) = hovered(ui.ctx(), "join").and_then(|i| JOINS.get(i as usize)) {
                find_preview(app, json!({ "join": j }));
            }
        }
        Attr::CapStyle => {
            let items: Vec<_> = CAPS
                .iter()
                .map(|c| {
                    (
                        ind.cap == *c,
                        format!("{c:?}").to_lowercase(),
                        Pic::of(cap_icon(*c), VIcon::Cap(*c)),
                    )
                })
                .collect();
            if let Some(c) = icon_choices(ui, "cap", &items, 3).and_then(|i| CAPS.get(i)) {
                set(app, json!({ "cap": c }));
            } else if let Some(c) = hovered(ui.ctx(), "cap").and_then(|i| CAPS.get(i as usize)) {
                find_preview(app, json!({ "cap": c }));
            }
        }
        Attr::ArrowMode => {
            let names = ["no arrows", "forward", "both", "backward", "middle"];
            let items: Vec<_> = names
                .iter()
                .enumerate()
                .map(|(m, n)| (arrow_mode(&ind) == m, (*n).to_string(), arrow_mode_pic(m)))
                .collect();
            if let Some(m) = icon_choices(ui, "arrow_mode", &items, 5) {
                set_arrow_mode(app, m);
            }
        }
        Attr::ArrowType => {
            let cur = arrow_choice_of(ind.arrow.kind, ind.arrow.style);
            let items: Vec<_> = (0..ARROW_CHOICES)
                .map(|n| {
                    let (kind, style) = arrow_choice(n);
                    let name = if kind == 0 {
                        "type 0".to_string()
                    } else {
                        format!("{} type {kind}", if style == 1 { "solid" } else { "hollow" })
                    };
                    (n == cur, name, arrow_type_pic(n))
                })
                .collect();
            if let Some(n) = icon_choices(ui, "arrow_type", &items, 9) {
                set_arrow_type(app, &ind, n as i32);
            } else if let Some(n) = hovered(ui.ctx(), "arrow_type") {
                let (kind, style) = arrow_choice(n as i32);
                let mut a = ind.arrow;
                a.kind = kind;
                a.style = style;
                find_preview(app, json!({ "arrow": a, "forward_arrow": true }));
            }
        }
        Attr::ArrowSize => {
            // xfig's `popup_arrowsize_panel`: Absolute Values or Multiple of
            // Line Width, each with Thickness, Width and Length. Live like the
            // other number pop-ups: Return or a click outside keeps, Escape
            // restores what the panel opened with.
            let unit = rustfig_geom::FIG_PER_STYLE_UNIT;
            let id = egui::Id::new("arrow_size_draft");
            let frame = ui.ctx().cumulative_frame_nr();
            type Sz = (bool, [f64; 3], [f64; 3]);
            let now: Sz = (
                ind.arrow_absolute,
                [ind.arrow.thickness, ind.arrow.width / unit, ind.arrow.height / unit],
                [ind.arrow_mult.0, ind.arrow_mult.1, ind.arrow_mult.2],
            );
            let original = ui
                .data(|d| d.get_temp::<(Sz, u64)>(id))
                .filter(|(_, last)| frame <= last + 2)
                .map_or(now, |(v, _)| v);
            ui.data_mut(|d| d.insert_temp(id, (original, frame)));
            let (mut absolute, mut abs, mut mult) = now;
            let mut changed = false;
            let sizes = [
                ("Thickness", spec::ARROW_THICK),
                ("Width", spec::ARROW_WIDTH),
                ("Length", spec::ARROW_LENGTH),
            ];
            changed |= ui.radio_value(&mut absolute, true, "Absolute Values").changed();
            ui.add_enabled_ui(absolute, |ui| {
                for (i, (name, sp)) in sizes.iter().enumerate() {
                    let sp = NumSpec {
                        presets: &[],
                        lo: 0.1,
                        ..*sp
                    };
                    ui.horizontal(|ui| {
                        ui.label(format!("   {name}"));
                        if let Some(v) = abs.get_mut(i) {
                            changed |= number_body(ui, &format!("Absolute {name}"), v, &sp);
                        }
                    });
                }
            });
            changed |= ui.radio_value(&mut absolute, false, "Multiple of Line Width").changed();
            ui.add_enabled_ui(!absolute, |ui| {
                for (i, (name, _)) in sizes.iter().enumerate() {
                    let sp = NumSpec::new(0.1, 10_000.0).slider(0.0, 10.0).speed(0.1);
                    ui.horizontal(|ui| {
                        ui.label(format!("   {name}"));
                        if let Some(v) = mult.get_mut(i) {
                            changed |= number_body(ui, &format!("Multiple {name}"), v, &sp);
                        }
                    });
                }
            });
            let apply = |app: &mut App, (absolute, abs, mult): Sz| {
                let mut arrow = ind.arrow;
                arrow.thickness = abs[0];
                arrow.width = abs[1] * unit;
                arrow.height = abs[2] * unit;
                set(
                    app,
                    json!({ "arrow": arrow, "arrow_absolute": absolute, "arrow_mult": mult }),
                );
            };
            if changed {
                apply(app, (absolute, abs, mult));
            }
            let (keep, cancel) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if cancel {
                apply(app, original);
            }
            if keep || cancel {
                ui.data_mut(|d| d.remove::<(Sz, u64)>(id));
                ui.close();
            }
        }
        Attr::TextJust => {
            let items: Vec<_> = JUSTIFY
                .iter()
                .map(|j| {
                    (
                        ind.justify == *j,
                        format!("{j:?}").to_lowercase(),
                        Pic::of(just_icon(*j), VIcon::Justify(*j)),
                    )
                })
                .collect();
            if let Some(j) = icon_choices(ui, "just", &items, 3).and_then(|i| JUSTIFY.get(i)) {
                set(app, json!({ "justify": j }));
            }
            // Q8: what a new text's point is on the text.
            ui.separator();
            ui.label("Anchor (the point is the text's)");
            ui.horizontal(|ui| {
                for a in rustfig_engine::TextAnchor::ALL {
                    let label = format!("anchor {}", a.name());
                    let r = ui
                        .selectable_label(ind.text_anchor == a, a.name())
                        .on_hover_text(&label);
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            ind.text_anchor == a,
                            label.as_str(),
                        )
                    });
                    if r.clicked() {
                        set(app, json!({ "text_anchor": a.name() }));
                    }
                }
            });
        }
        Attr::TextFlags => {
            // xfig's Text Flags panel: Hidden, Rigid and TeX (the special flag).
            for (field, name, on) in [
                ("hidden_text", "Hidden", ind.hidden_text),
                ("rigid_text", "Rigid", ind.rigid_text),
                ("special_text", "LaTeX (TeX special)", ind.special_text),
            ] {
                let mut v = on;
                if ui.checkbox(&mut v, name).changed() {
                    let mut m = serde_json::Map::new();
                    m.insert(field.into(), json!(v));
                    set(app, Value::Object(m));
                }
            }
            // Q8: a filled box behind the new text, in the fill color.
            let mut boxed = ind.text_boxed;
            if ui
                .checkbox(&mut boxed, "Boxed")
                .on_hover_text("A box in the fill color one depth behind the text, glued with it")
                .changed()
            {
                set(app, json!({ "text_boxed": boxed }));
            }
            if ind.text_boxed {
                let mut margin = ind.text_box_margin;
                ui.horizontal(|ui| {
                    ui.label("Margin");
                    if ui
                        .add(egui::DragValue::new(&mut margin).range(0.0..=10_000.0).speed(5.0))
                        .changed()
                    {
                        set(app, json!({ "text_box_margin": margin }));
                    }
                });
            }
        }
        Attr::Font => {
            // E11: the font chooser (names in their fonts, search, size, preview).
            ui.set_min_width(260.0);
            let system_fonts = rustfig_engine::system_fonts_level(&app.engine);
            let out = crate::font_chooser::show(
                ui,
                "indicator_font",
                ind.font,
                ind.postscript,
                ind.local_font.as_deref(),
                Some(ind.font_size),
                system_fonts,
            );
            if let Some((f, ps)) = out.font {
                set(
                    app,
                    json!({"font": f, "postscript": ps, "local_font": out.local.flatten()}),
                );
                ui.close();
            }
            if let Some(s) = out.size {
                set(app, json!({"font_size": s}));
            }
        }
        Attr::Depth
        | Attr::RotnAngle
        | Attr::NumSides
        | Attr::NumCopies
        | Attr::NumXCopies
        | Attr::NumYCopies
        | Attr::LineWidth
        | Attr::BoxRadius
        | Attr::TextAngle
        | Attr::FontSize
        | Attr::TangentLength
        | Attr::FilletRadius
        | Attr::MarkSize
        | Attr::BraceTip
        | Attr::AxesAngle
        | Attr::AxesTicks
        | Attr::OffsetDistance
        | Attr::ArrayAngle
        | Attr::TextStep => value_entry(app, ui, &ind, a),
        // Opens its own window instead of a pop-up (`dimline_panel`).
        Attr::DimLine => {}
    }
}

/// How a number is offered in a pop-up: the field always, a slider only
/// where a range is really better than typing, preset chips, and the +/-
/// steppers for counts and depths.
#[derive(Clone, Copy)]
pub(crate) struct NumSpec {
    /// The field's range (what is accepted).
    pub lo: f64,
    pub hi: f64,
    /// The slider's range, if it has one.
    pub slider: Option<(f64, f64)>,
    pub presets: &'static [f64],
    pub integer: bool,
    pub speed: f64,
    /// -10, -1, +1, +10 buttons beside the field.
    pub steppers: bool,
    /// Shown after the number on the button ("°", " %").
    pub suffix: &'static str,
}

impl NumSpec {
    const fn new(lo: f64, hi: f64) -> Self {
        NumSpec {
            lo,
            hi,
            slider: None,
            presets: &[],
            integer: false,
            speed: 1.0,
            steppers: false,
            suffix: "",
        }
    }
    /// A small whole number: field, steppers and chips, no slider.
    pub(crate) const fn count(lo: f64, hi: f64, chips: &'static [f64]) -> Self {
        NumSpec::new(lo, hi).int().steppers().chips(chips)
    }
    const fn slider(mut self, lo: f64, hi: f64) -> Self {
        self.slider = Some((lo, hi));
        self
    }
    const fn chips(mut self, p: &'static [f64]) -> Self {
        self.presets = p;
        self
    }
    const fn int(mut self) -> Self {
        self.integer = true;
        self
    }
    const fn speed(mut self, s: f64) -> Self {
        self.speed = s;
        self
    }
    const fn steppers(mut self) -> Self {
        self.steppers = true;
        self
    }
    const fn suffix(mut self, s: &'static str) -> Self {
        self.suffix = s;
        self
    }
}

/// The pop-ups of the Edit panel's number fields and of the indicator.
pub(crate) mod spec {
    use super::NumSpec;
    const ANGLES: &[f64] = &[0.0, 15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 180.0, 270.0];
    // Ranges as xfig's indicator panel (w_indpanel.c, resources.h).
    /// Line widths in 1/80 inch, in halves (V3; tenths come with a preference).
    pub const THICKNESS: NumSpec = NumSpec::new(0.0, 500.0)
        .speed(0.5)
        .slider(0.0, 20.0)
        .chips(&[0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0]);
    pub const DASH: NumSpec = NumSpec::new(0.0, 1000.0)
        .speed(0.1)
        .slider(0.0, 30.0)
        .chips(&[2.0, 3.0, 4.0, 5.0, 8.0, 10.0, 15.0]);
    pub const RADIUS: NumSpec = NumSpec::new(0.0, 1000.0) // MAX_BOX_RADIUS
        .int()
        .slider(0.0, 100.0)
        .chips(&[0.0, 5.0, 10.0, 20.0, 50.0]);
    /// Depths have no upper limit (V3; the model caps at `MAX_DEPTH`).
    pub const DEPTH: NumSpec = NumSpec::new(0.0, rustfig_model::MAX_DEPTH as f64)
        .int()
        .steppers()
        .chips(&[0.0, 10.0, 50.0, 100.0, 500.0, 1000.0]);
    pub const TEXT_SIZE: NumSpec = NumSpec::new(1.0, 500.0)
        .speed(0.5)
        .slider(1.0, 72.0)
        .chips(&[8.0, 10.0, 12.0, 14.0, 18.0, 24.0, 36.0]);
    pub const ANGLE: NumSpec = NumSpec::new(-360.0, 360.0).chips(ANGLES).suffix("°");
    pub const ROTATE_ANGLE: NumSpec = NumSpec::new(-360.0, 360.0)
        .chips(&[-90.0, -45.0, -15.0, 15.0, 30.0, 45.0, 60.0, 90.0, 120.0, 180.0, 270.0])
        .suffix("°");
    // The engine takes 0.1 and up (zero would be 1, as in xfig).
    pub const ARROW_THICK: NumSpec = NumSpec::new(0.1, 10000.0)
        .speed(0.1)
        .slider(0.0, 10.0)
        .chips(&[0.5, 1.0, 2.0, 3.0, 4.0]);
    pub const ARROW_WIDTH: NumSpec = NumSpec::new(0.1, 10000.0)
        .speed(0.1)
        .slider(0.0, 30.0)
        .chips(&[2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
    pub const ARROW_LENGTH: NumSpec = NumSpec::new(0.1, 10000.0)
        .speed(0.1)
        .slider(0.0, 40.0)
        .chips(&[4.0, 6.0, 8.0, 10.0, 12.0, 16.0]);
    pub const SCALE_PERCENT: NumSpec = NumSpec::new(0.1, 10000.0)
        .speed(1.0)
        .chips(&[25.0, 50.0, 100.0, 200.0])
        .suffix(" %");
    pub const SIDES: NumSpec = NumSpec::new(3.0, 200.0)
        .int()
        .steppers()
        .chips(&[3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0]);
    pub const COPIES: NumSpec = NumSpec::new(1.0, 99.0)
        .int()
        .steppers()
        .chips(&[1.0, 2.0, 3.0, 4.0, 5.0, 10.0]);
    pub const COPIES_XY: NumSpec = NumSpec::new(0.0, 99.0)
        .int()
        .steppers()
        .chips(&[0.0, 1.0, 2.0, 3.0, 5.0, 10.0]);
    pub const BOX_RADIUS: NumSpec = RADIUS;
    pub const TEXT_STEP: NumSpec = NumSpec::new(0.0, 1000.0)
        .speed(0.05)
        .slider(0.0, 5.0)
        .chips(&[0.5, 1.0, 1.2, 1.5, 2.0]);
    pub const TANGENT: NumSpec = NumSpec::new(0.0, 20.0)
        .speed(0.05)
        .slider(0.0, 20.0)
        .chips(&[0.0, 0.5, 1.0, 2.0, 5.0]);
    pub const FILLET: NumSpec = NumSpec::new(0.0, 100.0)
        .speed(0.01)
        .slider(0.0, 2.0)
        .chips(&[0.0, 0.1, 0.25, 0.5, 1.0]);
    pub const MARK: NumSpec = NumSpec::new(0.01, 10.0)
        .speed(0.005)
        .slider(0.01, 0.5)
        .chips(&[0.03, 0.05, 0.08, 0.1, 0.2]);
    pub const OFFSET: NumSpec = NumSpec::new(0.01, 100.0)
        .speed(0.01)
        .slider(0.01, 2.0)
        .chips(&[0.1, 0.25, 0.5, 1.0, 2.0]);
    pub const AXES_TICKS: NumSpec = NumSpec::new(0.0, 10.0)
        .speed(0.01)
        .slider(0.0, 2.0)
        .chips(&[0.0, 0.25, 0.5, 1.0, 2.0]);
    pub const BRACE_TIP: NumSpec = NumSpec::new(0.0, 100.0)
        .speed(1.0)
        .slider(0.0, 100.0)
        .chips(&[0.0, 25.0, 50.0, 75.0, 100.0]);
    pub const AXES_ANGLE: NumSpec = NumSpec::new(0.0, 360.0)
        .speed(1.0)
        .slider(0.0, 360.0)
        .chips(&[180.0, 200.0, 210.0, 225.0, 240.0]);
    pub const ARRAY_ANGLE: NumSpec = NumSpec::new(-360.0, 360.0)
        .speed(1.0)
        .slider(-360.0, 360.0)
        .chips(&[360.0, 180.0, 90.0, -90.0, -360.0]);
    pub const FONT_SIZE: NumSpec = TEXT_SIZE;
}

/// The body of a number pop-up: slider (where the spec has one), field,
/// steppers and preset chips. Returns whether the value changed.
pub(crate) fn number_body(ui: &mut Ui, name: &str, v: &mut f64, spec: &NumSpec) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if let Some((slo, shi)) = spec.slider {
            let slider = ui.add(
                egui::Slider::new(v, slo..=shi)
                    .show_value(false)
                    .clamping(egui::SliderClamping::Never)
                    .step_by(if spec.integer { 1.0 } else { 0.0 }),
            );
            slider.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, format!("{name} slider")));
            changed |= slider.changed();
        }
        if spec.steppers {
            for (text, d) in [("-10", -10.0), ("-1", -1.0)] {
                let r = ui.small_button(text);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name} {text}")));
                if r.clicked() {
                    *v = (*v + d).clamp(spec.lo, spec.hi);
                    changed = true;
                }
            }
        }
        let mut dv = egui::DragValue::new(v).range(spec.lo..=spec.hi).speed(spec.speed);
        if spec.integer {
            dv = dv.fixed_decimals(0);
        }
        // Room to type and see the longest valid value ("-360.0", "10000.00").
        let resp = ui.add_sized([72.0, ui.spacing().interact_size.y], dv);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, format!("{name} value")));
        changed |= resp.changed();
        if spec.steppers {
            for (text, d) in [("+1", 1.0), ("+10", 10.0)] {
                let r = ui.small_button(text);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name} {text}")));
                if r.clicked() {
                    *v = (*v + d).clamp(spec.lo, spec.hi);
                    changed = true;
                }
            }
        }
        if resp.hovered() {
            // xfig's spinners (`Fig*spinner_form*Text.translations`): wheel up
            // decreases, wheel down increases, one step per notch.
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                let id = resp.id.with("wheel");
                let acc = ui.data(|d| d.get_temp::<f32>(id).unwrap_or(0.0)) + dy;
                let notches = (acc / 40.0).trunc();
                ui.data_mut(|d| d.insert_temp(id, acc - notches * 40.0));
                if notches != 0.0 {
                    let step = if spec.integer || spec.speed >= 1.0 { 1.0 } else { 0.1 };
                    *v = (*v - f64::from(notches) * step).clamp(spec.lo, spec.hi);
                    changed = true;
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for &p in spec.presets {
            let text = fmt_g(p);
            let r = ui.selectable_label((*v - p).abs() < 1e-9, text.clone());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Set to {text}")));
            if r.clicked() {
                *v = p;
                changed = true;
            }
        }
    });
    if changed {
        *v = v.clamp(spec.lo, spec.hi);
        if !v.is_finite() {
            *v = spec.lo;
        }
    }
    changed
}

/// A number field of the Edit panel: a button showing the value that opens a
/// live pop-up ([`number_body`]). Returns the new value whenever it changes
/// (the panel applies it at once, as one undo step); Return or a click
/// outside keeps it, Escape returns the value the pop-up opened with.
pub(crate) fn number_popup(ui: &mut Ui, id: &str, name: &str, value: f64, spec: &NumSpec) -> Option<f64> {
    number_popup_ext(ui, id, name, value, spec, None)
}

/// [`number_popup`] with a fixed button width (the old field's).
pub(crate) fn number_popup_ext(
    ui: &mut Ui,
    id: &str,
    name: &str,
    value: f64,
    spec: &NumSpec,
    min_w: Option<f32>,
) -> Option<f64> {
    let mut out = None;
    ui.push_id(id, |ui| {
        let text = format!("{}{}", fmt_g(value), spec.suffix);
        // As egui's DragValue: the value text in a frame, at least one
        // interaction-size box.
        let min = ui.spacing().interact_size;
        let resp = match min_w {
            Some(w) => ui.add_sized([w, min.y], egui::Button::new(text.as_str())),
            None => ui.add(egui::Button::new(text.as_str()).min_size(min)),
        };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Edit {name}")));
        let resp = resp.on_hover_text(format!("{name}: click for a slider, presets and the number field"));
        let key = egui::Id::new(("num_popup_open", id));
        egui::Popup::from_toggle_button_response(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let frame = ui.ctx().cumulative_frame_nr();
                let original = ui
                    .data(|d| d.get_temp::<(f64, u64)>(key))
                    .filter(|(_, last)| frame <= last + 2)
                    .map_or(value, |(v, _)| v);
                ui.data_mut(|d| d.insert_temp(key, (original, frame)));
                ui.label(egui::RichText::new(name).strong());
                let mut v = value;
                if number_body(ui, name, &mut v, spec) {
                    out = Some(v);
                }
                let (keep, cancel) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                if cancel {
                    out = Some(original);
                }
                if keep || cancel {
                    ui.data_mut(|d| d.remove::<(f64, u64)>(key));
                    ui.close();
                }
            });
    });
    out
}

/// A button face drawn by the renderer from the current value (so the shape
/// is the real one) and kept as a texture until the value changes.
fn live_face(
    ui: &Ui,
    name: &str,
    key: [i64; 4],
    (w, h): (usize, usize),
    rect: Rect,
    tint: Color32,
    objs: Vec<rustfig_model::Object>,
) {
    let ppp = ui.ctx().pixels_per_point();
    let key = (key, ppp.to_bits());
    let id = egui::Id::new(("live_face", name));
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<(([i64; 4], u32), egui::TextureHandle)>(id));
    let tex = match cached {
        Some((k, t)) if k == key => t,
        _ => {
            let Some(img) = crate::vector_icons::render_objects(objs, w, h, ppp) else {
                return;
            };
            let t = ui
                .ctx()
                .load_texture(format!("live-face-{name}"), img, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, (key, t.clone())));
            t
        }
    };
    let fit = (rect.width() / w as f32).min(rect.height() / h as f32).min(1.0);
    let r = Rect::from_center_size(rect.center(), vec2(w as f32 * fit, h as f32 * fit));
    ui.painter()
        .image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
}

/// Arrow Size's face: the arrow as it will look, at a fixed scale of one
/// pixel per 1/80 inch (the default 4 x 8 head is 4 pixels wide and 8 long),
/// its tip at the right end of the box; larger arrows are clipped at the box.
fn arrow_size_face(ui: &Ui, ind: &Indicator, rect: Rect, tint: Color32) {
    use rustfig_model::{Arrow, Object, ObjectKind, PolyKind, Polyline, Style};
    const W: usize = 44;
    const H: usize = 16;
    let u = rustfig_geom::FIG_PER_STYLE_UNIT;
    let lw = ind.thickness.units().max(1.0);
    let (t, w, l) = if ind.arrow_absolute {
        (ind.arrow.thickness, ind.arrow.width / u, ind.arrow.height / u)
    } else {
        let size = rustfig_engine::arrow_unit(ind.thickness.units());
        (ind.arrow_mult.0 * lw, ind.arrow_mult.1 * size, ind.arrow_mult.2 * size)
    };
    let sane = |v: f64| if v.is_finite() { v.clamp(0.0, 1000.0) } else { 0.0 };
    let (t, w, l) = (sane(t), sane(w), sane(l));
    let mut st = Style::default();
    st.thickness = ind
        .thickness
        .clamp(rustfig_model::LineWidth::ONE, rustfig_model::LineWidth::whole(20));
    let mut p = Polyline::new(
        PolyKind::Polyline,
        st,
        vec![
            rustfig_geom::Point::new(0.0, 8.0 * u),
            rustfig_geom::Point::new((W as f64 - 1.0) * u, 8.0 * u),
        ],
    );
    p.forward_arrow = Some(Arrow {
        kind: ind.arrow.kind,
        style: ind.arrow.style,
        thickness: t,
        width: w * u,
        height: l * u,
    });
    let key = [
        i64::from(ind.arrow.kind) * 2 + i64::from(ind.arrow.style),
        (t * 100.0) as i64 * 1_000_000 + (w * 100.0) as i64,
        (l * 100.0) as i64,
        i64::from(st.thickness.tenths()),
    ];
    // Unscaled, the tip at the right end of the value box.
    let pic = Rect::from_min_size(
        pos2(rect.right() - W as f32, rect.center().y - H as f32 / 2.0),
        vec2(W as f32, H as f32),
    );
    live_face(
        ui,
        "arrow_size",
        key,
        (W, H),
        pic,
        tint,
        vec![Object::new(ObjectKind::Polyline(p))],
    );
}

/// Box Curve's face: one corner of a rounded box with the current corner
/// radius (the rest of the box lies outside the picture), radii up to 60
/// told apart; the number is beside it.
fn box_curve_face(ui: &Ui, ind: &Indicator, rect: Rect, tint: Color32) {
    use rustfig_model::{Object, ObjectKind, PolyKind, Polyline, Style};
    const W: usize = 64;
    const H: usize = 48;
    let u = rustfig_geom::FIG_PER_STYLE_UNIT;
    let pt = |x: f64, y: f64| rustfig_geom::Point::new(x * u, y * u);
    let mut st = Style::default();
    st.thickness = rustfig_model::LineWidth::whole(6);
    // A box far larger than the picture: only its top-left corner shows.
    let mut p = Polyline::new(
        PolyKind::ArcBox,
        st,
        vec![
            pt(6.0, 6.0),
            pt(400.0, 6.0),
            pt(400.0, 400.0),
            pt(6.0, 400.0),
            pt(6.0, 6.0),
        ],
    );
    // 0 to 60 map to a sharp corner to a quarter circle filling the picture's height.
    let shown = (f64::from(ind.box_radius.clamp(0, 60)) * 40.0 / 60.0).round() as i32;
    p.radius = shown;
    let key = [i64::from(shown), 1, 0, 0];
    live_face(
        ui,
        "box_curve",
        key,
        (W, H),
        rect,
        tint,
        vec![Object::new(ObjectKind::Polyline(p))],
    );
}

/// The pop-up of an indicator value (xfig's `popup_nval_panel` entry,
/// without Set/Cancel): the indicator follows the slider, the field and the
/// chips at once; Return or a click outside keeps the value, Escape restores
/// the one it had on opening. The indicator is not part of the document, so
/// there is no undo step.
fn value_entry(app: &mut App, ui: &mut Ui, ind: &Indicator, a: Attr) {
    let (field, mut v, sp) = match a {
        Attr::Depth => ("depth", f64::from(ind.depth), spec::DEPTH),
        Attr::RotnAngle => ("rotate_angle", ind.rotate_angle, spec::ROTATE_ANGLE),
        Attr::NumSides => ("sides", ind.sides as f64, spec::SIDES),
        Attr::NumCopies => ("num_copies", f64::from(ind.num_copies), spec::COPIES),
        Attr::NumXCopies => ("num_x_copies", f64::from(ind.num_x_copies), spec::COPIES_XY),
        Attr::NumYCopies => ("num_y_copies", f64::from(ind.num_y_copies), spec::COPIES_XY),
        Attr::LineWidth => ("thickness", ind.thickness.units(), spec::THICKNESS),
        Attr::BoxRadius => ("box_radius", f64::from(ind.box_radius), spec::BOX_RADIUS),
        Attr::TextAngle => ("text_angle", ind.text_angle, spec::ANGLE),
        Attr::FontSize => ("font_size", ind.font_size, spec::FONT_SIZE),
        Attr::TextStep => ("text_step", ind.text_step, spec::TEXT_STEP),
        Attr::TangentLength => ("tangent_length", ind.tangent_length, spec::TANGENT),
        Attr::FilletRadius => ("fillet_radius", ind.fillet_radius, spec::FILLET),
        Attr::MarkSize => ("mark_size", ind.mark_size, spec::MARK),
        Attr::BraceTip => ("brace_tip", ind.brace_tip, spec::BRACE_TIP),
        Attr::AxesAngle => ("axes_angle", ind.axes_angle, spec::AXES_ANGLE),
        Attr::AxesTicks => ("axes_ticks", ind.axes_ticks, spec::AXES_TICKS),
        Attr::OffsetDistance => ("offset_distance", ind.offset_distance, spec::OFFSET),
        Attr::ArrayAngle => ("array_angle", ind.array_angle, spec::ARRAY_ANGLE),
        _ => return,
    };
    let integer = sp.integer;
    let original = nval_draft(ui, a, v);
    let changed = number_body(ui, &a.name(), &mut v, &sp);
    if changed {
        let value = if integer {
            json!(v.round() as i64)
        } else if field == "thickness" {
            json!(halves(v))
        } else {
            json!(v)
        };
        let mut m = serde_json::Map::new();
        m.insert(field.into(), value);
        set(app, Value::Object(m));
    }
    let (keep, cancel) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if cancel {
        let value = if integer {
            json!(original.round() as i64)
        } else {
            json!(original)
        };
        let mut m = serde_json::Map::new();
        m.insert(field.into(), value);
        set(app, Value::Object(m));
    }
    if keep || cancel {
        nval_forget(ui, a);
        ui.close();
    } else if let Some(ids) = find_targets(app) {
        // Find mode: the matched objects follow the slider as a preview.
        let value = if integer {
            json!(v.round() as i64)
        } else if field == "thickness" {
            json!(halves(v))
        } else {
            json!(v)
        };
        let mut m = serde_json::Map::new();
        m.insert(field.into(), value);
        app.want_preview(json!({ "ids": ids, "indicator": Value::Object(m) }));
    }
}

/// A number without trailing zeros ("4", "0.5").
fn fmt_g(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

fn nval_id(a: Attr) -> egui::Id {
    egui::Id::new(("nval_draft", format!("{a:?}")))
}

/// The value being edited in a number pop-up: `current` when the pop-up has
/// just opened (it was not shown in the last frames), else the draft.
fn nval_draft(ui: &Ui, a: Attr, current: f64) -> f64 {
    let frame = ui.ctx().cumulative_frame_nr();
    let kept = ui
        .data(|d| d.get_temp::<(f64, u64)>(nval_id(a)))
        .filter(|(_, last)| frame <= last + 2);
    let v = kept.map_or(current, |(v, _)| v);
    ui.data_mut(|d| d.insert_temp(nval_id(a), (v, frame)));
    v
}

fn nval_store(ui: &Ui, a: Attr, v: f64) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(nval_id(a), (v, frame)));
}

fn nval_forget(ui: &Ui, a: Attr) {
    ui.data_mut(|d| d.remove::<(f64, u64)>(nval_id(a)));
}

/// Cancel and Set; Return sets too. Returns (set, cancel).
fn nval_buttons(ui: &mut Ui) -> (bool, bool) {
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut out = (enter, false);
    ui.horizontal(|ui| {
        out.1 = ui.button("Cancel").clicked();
        out.0 |= ui.button("Set").clicked();
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_attribute_button_has_an_existing_topic() {
        for a in Attr::ORDER {
            assert!(crate::help::find_topic(a.help_topic()).is_some(), "{}", a.name());
        }
    }

    #[test]
    fn angle_geom_shows_in_xfigs_modes() {
        // I_LINE, I_OPEN, I_CLOSED and I_ADDMOVPT carry I_ANGLEGEOM; boxes
        // and circles do not.
        for t in [
            ToolKind::Polyline,
            ToolKind::SplineApprox,
            ToolKind::SplineInterp,
            ToolKind::XSpline,
            ToolKind::MovePoint,
        ] {
            assert!(attributes_for(t).contains(&Attr::AngleGeom), "{t:?}");
        }
        for t in [ToolKind::Box, ToolKind::CircleRadius, ToolKind::Arc, ToolKind::Move] {
            assert!(!attributes_for(t).contains(&Attr::AngleGeom), "{t:?}");
        }
        // In the shape group, after the arrows (one order everywhere,
        // owner 2026-12-31; xfig had it between Horiz Align and PenColor).
        let a = attributes_for(ToolKind::Polyline);
        let i = a.iter().position(|x| *x == Attr::AngleGeom).unwrap();
        assert_eq!(a.get(i - 1), Some(&Attr::ArrowSize));
    }

    #[test]
    fn rotation_steps_through_xfigs_presets() {
        assert_eq!(step_rotn(90.0, 1), 120.0);
        assert_eq!(step_rotn(180.0, 1), 15.0);
        assert_eq!(step_rotn(90.0, -1), 60.0);
        assert_eq!(step_rotn(15.0, -1), 180.0);
        assert_eq!(step_rotn(0.0, 1), 15.0);
    }

    #[test]
    fn angle_steps_to_multiples_of_fifteen() {
        assert_eq!(step_angle(0.0, 1), 15.0);
        assert_eq!(step_angle(20.0, 1), 30.0);
        assert_eq!(step_angle(20.0, -1), 15.0);
        assert_eq!(step_angle(-20.0, -1), -30.0);
        assert_eq!(step_angle(360.0, 1), 360.0);
    }

    #[test]
    fn font_size_steps_grow_with_size() {
        assert_eq!(step_font_size(12.0, 1), 13.0);
        assert_eq!(step_font_size(24.0, 1), 26.0);
        assert_eq!(step_font_size(64.0, 1), 68.0);
        assert_eq!(step_font_size(120.0, 1), 130.0);
        assert_eq!(step_font_size(130.0, -1), 120.0);
        assert_eq!(step_font_size(1.0, -1), 1.0);
    }

    #[test]
    fn text_step_steps() {
        assert_eq!(step_text_step(1.0, 1), 1.1);
        assert_eq!(step_text_step(2.0, 1), 2.2);
        assert_eq!(step_text_step(5.0, 1), 5.5);
        assert_eq!(step_text_step(10.0, 1), 11.0);
        assert_eq!(step_text_step(0.4, -1), 0.4);
    }

    #[test]
    fn fill_steps_wrap_and_skip_tints_for_black() {
        assert_eq!(step_fill(62, false, 1), -1);
        assert_eq!(step_fill(-1, false, -1), 62);
        assert_eq!(step_fill(20, true, 1), 41);
        assert_eq!(step_fill(41, true, -1), 20);
        assert_eq!(step_fill(20, false, 1), 21);
    }
}
