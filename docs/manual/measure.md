# Dimension and measuring

## Dimension

Key `Shift+T`. Draws dimensions: a dimension line, the mark of an angle, the radius of a circle or arc, the area of a closed object or the length of a line. xfig's three Measure modes are its **Measure only** (the switch in the bar, tinted): with it on the mode only measures, reports in the status line and changes nothing. Measure angle, Measure length and Measure area (their keys, or their names in Go to mode) choose Dimension with Measure only on.

- Left, “dimension line”: click the two ends (“final point” for the second; Shift keeps it at a multiple of 45 degrees from the first). The result is a compound of the line with arrows at both ends, a box in the middle with the length in the figure's units and scale, and a tick at each end; the compound's comment reads “Dimension line: 2.0 in”. With Measure only: “Distance: 2 in”.
- Middle, “angle mark”: click a point on the first side, the vertex (“vertex”) and a point on the second side (“second side”). An arc between the two sides (the short way, a third of the shorter side in radius) with the angle written beside it is added, glued into a compound; at 90 degrees (within half a degree) a square right-angle mark instead. With Measure only: “Angle defined by three points: 45.00 Degrees”, between -180 and 180 degrees (the sign says which way it turns). Either way the angle (0 to 180 degrees) becomes the **Rotation Angle** of [Rotate](transform.md), to turn an object by it.
- Right, “radius or area”: on a circle or an arc, a dimension line from its center toward the click, labeled “R 1.5 in”; on a closed object (polygon, box, ellipse) its area as a text at the click; on a line or an arc's outline its length. With Measure only (“measure object”) the status line reports it and keeps a running total: “Length of box is 2.0 in, accumulated 5.0 in”, “Area of polygon is 2.0 square in, accumulated 3.0 square in”. Escape sets the totals to 0.
- Right, while points are being placed: cancels.

The dimension line's settings are edited in the “Dimension line” button's window (shown in Dimension mode; xfig's “Dimension Line Settings”: line thickness, style and color; box thickness and color; the two arrow types, length and width; ticks and their thickness; text font, size and color; actual length or fixed text; decimals; OK stores, Cancel drops). When the line is scaled, or an open dimension line is closed again after its main line was edited, the length, box and ticks are recomputed.

The settings window's **Label along the line** (added) leaves out the box: the length runs along the line, above it, so the line is not interrupted. The length in the dimension line follows xfig: in inches it is a whole number with a fraction (for example 2 1/4), otherwise a decimal. The Dimension line button's settings window shows a live example line ("Dimension line example") that follows the font, arrow types (pictures as in the arrow menu, or "none" per end) and the other settings. The example draws plain triangle arrowheads.

Lengths and areas appear in the drawing's units (inches or centimeters, scaled by the Unit/Scale setting), with one decimal; inches show fractions of 1/64 unless the rulers count in tenths.

### What is measured

- Lengths: for a circle the circumference, for an ellipse an approximation of the perimeter, for an arc the length along the arc. A rounded box gives its exact perimeter, with the corner radius at most half the shorter side as it is drawn (xfig takes off a whole circumference, which comes out too short).
- Areas: a circle or ellipse gives pi times the two radii; an arc counts as a sector for a pie arc and as the segment between arc and chord for an open arc; a rounded box gives its exact area (xfig takes off the area of a whole circle with the corner radius); a picture counts as a box. A polygon whose sides cross itself is not measured correctly (as in xfig). Metric areas are given with three decimals, “square cm”.
- Objects the mode cannot measure (text, splines, compounds) show no markers and are not found by a click. Objects on a hidden depth are not found either. A click on the same point twice is ignored; Escape cancels points being placed.
