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
| Arc | R | three points on it | center, start, end | elliptical arc | 3 |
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

36 modes; four slots stay empty until something earns them. Draft 3: Measure merged into Dimension (a bar switch "measure only" shows the value and creates nothing; running total, Esc resets), Tangent and normal into Derive (was Offset), Fillet into Trim's right (Chop became Trim's scope option), Mark added; Delete's right copies; Group tags (xfig's tag-and-finish) with + / − / ± and tag-alike. Keys: re-map by "Shift = sibling" pending (decided in principle). Open: press-drag in Polyline (single straight segment or freehand).
