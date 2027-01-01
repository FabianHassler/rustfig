# Derive mode

## Derive

Key `O` (xfig: `n`). Derive makes new objects from the one you click: a parallel copy at a distance, or xfig's Tangent mode: a short line touching a curve (a tangent) or crossing it at a right angle (a normal) at the point you click, useful for marking slopes and construction lines.

- Left, “add offset”: the parallel offset of the object clicked, on the side you click (click on the object a little toward that side: inside or outside a circle, box or polygon, above or below a line). The copy keeps the object's own line, fill and depth.
- Middle, “add tangent”: click a point on the curve; a line along the tangent is added, centered on that point.
- Right, “add normal”: the same with the line perpendicular to the curve.

The curve can be a line, polygon, box, spline, arc, circle or ellipse (also a turned ellipse). The new line is an ordinary three-point polyline in the current line attributes, depth and arrows, so you can change or delete it like any line. It is one undo step.

The length is the indicator's **Tangent/Norm Length** (in inches or centimeters as the drawing's units say; the new line is this long in total, centered on the point; start value 1.0; a button between Line Style and Join Style in this mode, steps of 0.1).

When several objects lie under the click, the search order is: ellipses and circles, then lines, then splines, then arcs, the last drawn first. At a corner of a polygon or a line's vertex the tangent is not defined: the status line says "singularity, can't draw tangent/normal". The message "added tangent" or "added normal" confirms success. On splines the tangent is that of the short curve piece found at HIGH_PRECISION, as in xfig, so at the lowest point of a curve it is horizontal. A click that is not on any curve does nothing.

## Parallel offset

The copy lies at the bar's **Offset Distance** from the object (in inches or centimeters as the drawing's units say; start 0.25). With **Both Sides** on, one copy goes on each side. Lines, polygons and boxes are offset exactly: every side moves out by the distance and the corners are mitered, so a box stays a box and a rounded box keeps its rounding (its radius grows or shrinks with the box). A corner sharper than about 30° gets a bevel (two points) instead of a long spike. Circles and arcs keep their center and angles, with the radius larger or smaller by the distance. Ellipses and splines can't be offset yet (they will be once RustFig has Bézier curves): the message line says so. An inward offset larger than a circle or arc fails with a message; one larger than a polygon's inside is drawn as it comes out (crossing itself). The message "added parallel offset" confirms success; it is one undo step.
