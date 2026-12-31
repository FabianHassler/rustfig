# RustFig 1.0 modes and mouse buttons (confirmed by the user 2026-12-25, after reviews 1–4)

Goal (the owner): "a clear, clean, great drawing program". Habits change where a clear logic is better.

## The rules

- **Rule 1, transforms** (Move, Rotate, Flip, Scale): left does it, middle does it on a copy, right sets the reference point (base point, center, axis, anchor).
- **Rule 2, point by point** (Polyline, Smooth, Through points, Bézier): left adds the next point, middle finishes open, right finishes closed.
- **Rule 3, shapes** (Circle, Ellipse, Box, Rounded box, Regular polygon, Arc): left by edge points, middle from the center, right the special form.
- **Rule 4, the rest:** left is the main action, middle and right its two closest variants.
- **Everywhere:** Shift constrains (h/v/45°, square, circle, 15°) and means nothing else; a key (rebindable in the settings) toggles snapping, shown in the status bar; RustFig needs a three-button mouse (middle also as left+right chord and Option/Alt+click); a press-drag in a transform acts interactively, a plain click applies the bar's value; the reference point set by a right button shows as a marker and is cleared by Esc or a mode change; clicking again on the same spot cycles through the objects lying there; Esc cancels the action in progress, Undo steps back one step (also points while drawing; Backspace is a synonym there), a drag on empty canvas acts on a region in editing modes. One function per button; a spare button stays free.

## Drawing (18)

| Mode | Key | Left | Middle | Right | Rule |
|---|---|---|---|---|---|
| Circle | C | two points of a diameter | center, radius | through three points | 3 |
| Ellipse | E | bounding box corners | center, radii | tilted: center, axis end (sets the angle), other radius | 3 |
| Arc | R | three points on it | center, start, end | elliptical arc (1.1, Q11) | 3 |
| Regular polygon | ⇧P | by one side | center, corner | center, edge middle | 3 |
| Box | B | corner to corner | from the center | tilted: two corners of one edge (sets the angle), then the height | 3 |
| Rounded box | ⇧B | corner to corner | from the center | tilted, as Box | 3 |
| Polyline | L | next point (press-drag: freehand) | finish open | finish closed (polygon) | 2 |
| Smooth spline | S | next point | finish open | finish closed | 2 |
| Through-points spline | I | next point | finish open | finish closed | 2 |
| Bézier | ⇧S | click: corner point; drag: smooth point with handles | finish open | finish closed | 2 |
| Text | T | new text, or edit the text clicked | label attached to the clicked object | wrapped text: drag its width | 4 |
| Dimension | ⇧L | dimension line: two points, then offset | angle mark: three points | radius or diameter of the circle/arc clicked; area of a closed object | 4 |
| Mark (new) | `.` | vertex dot | open circle | cross | 4 |
| Connect | K | straight link | elbow link | curved link | 4 |
| Brace | ⇧X | curly brace: two points, then depth | square bracket | round bracket | 4 |
| Picture/library | ⇧I | place a picture (drag a size) | stamp the current library symbol | open the library to choose a symbol | 4 |
| Plot | Y | drag a new plot area | edit the plot clicked | add a curve to the plot clicked | 4 |
| Axes | ⇧Y | x/y axes, origin at the first point | axes crossing in the middle | 3D axes (oblique x, y, z) | 4 |

## Editing (18)

| Mode | Key | Left | Middle | Right | Rule |
|---|---|---|---|---|---|
| Move | M | move | copy | set a base point (moves then go by reference) | 1 |
| Rotate | ⇧R | rotate by the bar's angle (its sign is the direction) | copy and rotate | set the center | 1 |
| Flip | F | flip (axis direction from the bar) | copy and flip | set the axis (two points) | 1 |
| Scale | Q | scale | copy and scale | set the anchor | 1 |
| Delete | D | delete | cut to the clipboard | copy to the clipboard (paste: ⌘V) | 4 |
| Edit | ⇧E | edit in the bar, live | full dialog (incl. point coordinates, comment) | edit inside the group under the pointer | 4 |
| Update | U | apply the marked attributes | take the object's attributes | apply to every object that looks alike | 4 |
| Align | A | align (bar options) | distribute evenly | align to the object clicked | 4 |
| Array | ⇧O | row or grid | around a center | along a path | 4 |
| Group | G | tag/untag (click or region; bar: + adds, − removes, ± toggles; "alike" tags every object with the same attributes) | glue the tagged objects | break the group clicked | 4 |
| Join/Split | J | join two ends, or split at the point | join with a bridging segment | (spare) | 4 |
| Trim | W (X too) | cut away (bar: to the next intersections, or at all = xfig's Chop) | extend to the next boundary | fillet: round the corner between two lines (bar's radius; 0 = meet in a corner) | 4 |
| Points | P | move a point (double click: smooth ↔ corner) | add a point | delete a point | 4 |
| Convert | V | line ↔ spline | open ↔ closed | next spline kind | 4 |
| Arrow | ⇧A | add/remove at the end clicked | both ends | reverse | 4 |
| Derive | O | parallel offset (bar's distance; both sides as a bar option) | tangent at the click | normal at the click | 4 |
| Fill region | ⇧U | fill the area around the click | hatch it | fill between two curves (e.g. under a plot) | 4 |
| Guide | H | guide line through two points | guide circle | horizontal or vertical guide through a point | 4 |

36 modes; four slots stay empty until something earns them. Draft 3: Measure merged into Dimension (a bar switch "measure only" shows the value and creates nothing; running total, Esc resets), Tangent and normal into Derive (was Offset), Fillet into Trim's right (Chop became Trim's scope option), Mark added; Delete's right copies; Group tags (xfig's tag-and-finish) with + / − / ± and tag-alike. Keys: re-map by "Shift = sibling" pending (decided in principle). Press-drag in Polyline: one straight segment; in Smooth: freehand (A1 below).

## Details of the modes (accepted by the owner 2026-12-26, proposal E part A)

General: every mode works on the object under the pointer or on the tagged objects; the bar shows the mode's options; typed input and snapping work wherever a point is placed. Everything a mode creates is undoable as one step.

**A1. Polyline / Smooth press-drag.** Polyline: a press-drag draws one straight segment and finishes (quick lines). Smooth spline: a press-drag is freehand, smoothed into a smooth spline (the smoothing in Settings › Drawing). Bézier keeps press-drag for handles.

**A2. Mark.** One click places it at the snapped point (vertex, intersection, point on a curve). Size from the bar (default 0.05 in for a dot). A plain object: it does not follow what it was placed on.

**A3. Connect** (`link from=id to=id`).
- Click (or press) on object A, then click on object B; a click on empty canvas gives a free end (stored as a route point).
- Ends attach to the boundary, aimed at the other object's center, unless the click snapped to a point of the object (a vertex, a box side's middle): then the end stays fixed at that point. Format addition: `from-at=fx,fy` / `to-at=` as fractions of the object's box (fig4 minor addition).
- Straight: a line. Elbow: orthogonal, leaving from the side that faces the other end, one or two bends. Curved: a cubic leaving perpendicular to both boundaries.
- Moving, scaling or editing A or B reroutes the link in the same undo step. Points mode on the link moves the bends (stored as route points; the route is then kept, only its ends follow).
- Deleting A or B turns the link into an ordinary polyline or curve (nothing vanishes), with a message.
- Arrows from the bar (default: one at the end). Text's middle button on a link puts a label at its middle that follows it.

**A4. Brace.** Two clicks give the span (Shift: horizontal or vertical); the pointer then sets the depth and the side it opens to; a third click finishes. Curly: tip in the middle (bar: tip position 0–100 %). Square and round: corners or arcs. Text's middle button on a brace puts the label at the tip. Exports draw cubic Béziers.

**A5. Axes** (schematic axes for diagrams, not data plots).
- Left: origin, then drag to the x and y ends (first quadrant). Middle: drag a box, axes crossing at its center. Right: 3D: origin, then x (oblique, angle from the bar, default 225°), y, z.
- Arrows at the tips (bar, default on); labels `$x$`, `$y$`, `$z$` as attached LaTeX texts at the tips, edited as texts.
- Ticks: off by default (user 2026-12-26: default agreed); bar option ticks at a spacing, numbers optional, drawn by Plot's tick code (one tick engine). Bar: "convert to plot" turns the axes into an empty plot with the same frame.

**A6. Dimension.**
- Left: two points, then the offset. The text is the measured length in the figure's units (bar: decimals, units, a custom text). If both points snapped to points of objects, the dimension follows them (`from`/`to`); otherwise it is free.
- Middle: angle mark: a point on the first ray, the vertex, a point on the second ray; the pointer picks the inner or the outer angle; radius from the bar; exactly 90° shows a right-angle mark (bar option).
- Right: radius (bar: or diameter) of the circle or arc clicked, the leader going toward the click; on a closed object: its area, placed at the click.
- "Measure only" in the bar: shows the value in the status line, creates nothing, running total until Esc.

**A7. Derive.**
- Left: parallel offset of the object clicked, on the side of the click (bar: distance, both sides). Lines, polygons and boxes: exact, mitered corners (bevel past the miter limit); circles, arcs and boxes stay what they are; ellipses and splines become Béziers within 0.1 pt.
- Middle: tangent at the click, as a line of the bar's length centered on the click point. Right: normal, the same. At a corner: a message, nothing drawn.

**A8. Fill region.**
- Left: click inside an area enclosed by any visible lines and curves; RustFig builds the region and adds a closed filled object without a pen (current fill), just behind the objects that bound it. Gaps smaller than the snap distance count as closed. If there's no enclosed area: a message, nothing added.
- Holes (islands inside the area) are kept: this needs a **path with several subpaths and even-odd fill** in the format (fig4 addition `path { sub … }`, Save as Fig 3.2 writes it as polygons as best it can). The same object serves boolean operations (C3).
- Middle: the same region hatched (pattern from the bar, pen color). Right: between two curves: click the first, then the second; the area between them over their common x range (a click on a plot frame or axis line uses that line: "under the curve").

**A9. Array.**
- Left: click the object (or use the tagged ones), then move: the pointer sets the spacing of the first copy, as Move's copy does (typed `@dx,dy` works). Bar: columns, rows, row spacing. Live preview; a click places.
- Middle: around a center: click the object, then the center; bar: count, total angle (360 = evenly round), rotate copies.
- Right: along a path: click the object, then the path; bar: count, rotate to the tangent. Copies are spread evenly by arc length.
- Bar: "glue into a group" (default on).

**A10. Guide.** Left: a line through two points. Middle: a circle (center, radius). Right: horizontal or vertical through the clicked point, chosen by the first movement after the click. Also dragged from the rulers. Removed by dragging back onto a ruler, by Delete mode, or View › Guides › Clear. View › Guides › Show toggles them. Saved in the file, never exported.

**A11. Trim.**
- Left: removes the clicked piece between its nearest intersections (bar scope "at all intersections" = xfig's Chop: splits there, removes nothing).
- Middle: extends the clicked end to the next boundary (lines straight on, arcs along their circle).
- Right: fillet: click near a corner of one polyline (one click), or on two lines (two clicks); the bar's radius rounds it; 0 makes them meet. Two separate lines stay separate, trimmed, with the arc between them.

**A12. Text, right button** (wrapped text): drag the width; LaTeX text is set in a `\parbox` of that width, font text wraps at words.
