# Splines

A spline is a smooth curve through or near a series of control points. Fig files have three kinds, each open or closed; each kind has one mode, and the button that finishes it says open or closed.

- **Smooth splines** (approximated splines) pass near the points (the points pull the curve). Mode **Smooth spline**.
- **Through-points splines** (interpolated splines) pass through every point. Mode **Through-points spline**.
- **X-splines** let you choose per point how sharp or smooth the curve is (see below). Mode **X-spline**. This is the most flexible kind.

Buttons in all three modes (rule 2 of 1.0): left adds a point, “first point” and then “add point”; middle, “finish open”, places the last point and ends an open spline; right, “finish closed”, places the last point and closes the spline. A press-drag of the left button draws freehand, finished on release. A closed spline needs three points and an open one two; with fewer the status line says "Not enough points for spline" and you keep drawing. Shift keeps the new point at a multiple of 45 degrees from the last one; Backspace removes the last point, Escape drops the spline, Enter or a double click finishes it open. [Angle Geom](angle-geom.md) can constrain the points.

## Smooth spline

Key `S`.

- Left, “first point (drag: freehand)”, then “add point”.
- Middle, “finish open”.
- Right, “finish closed”.

## Through-points spline

Key `I`. The curve passes through each point you click.

- Left, “first point (drag: freehand)”, then “add point”.
- Middle, “finish open”.
- Right, “finish closed”.

## X-spline

No key and no button: type its name in **Go to mode** at the top of the mode panel (Edit > Go to mode..., Ctrl+J). The curve's shape at each control point is a number between -1 and 1: 0 makes a sharp corner, 1 a smooth curve that approximates the point, -1 a smooth curve through it. New points are smooth approximations; change them with Ctrl+Shift and a click on a point in an editing mode such as Move point (see *Shape factor on the canvas* below), or set the number in [Edit attributes](attribute-modes.md) (right button on a point of the spline).

- Left, “first point (drag: freehand)”, then “add point”.
- Middle, “finish open”; right, “finish closed”.

A smooth or through-points spline you have already drawn becomes an X-spline the same way, closed ones too: change one of its points with Ctrl+Shift and a click.

## Shape factor on the canvas

This turns an approximated or interpolated spline into an X-spline, and changes the points of an X-spline. In the editing modes (Move point, Edit and the others, not the drawing modes), hold Ctrl and Shift and click a spline point: the left button makes the point more approximating (shape +0.04 up to 1), the right button more interpolating (-0.04 down to -0.5, xfig's `S_SPLINE_INTERP`), the middle button cycles through interpolating (-0.5), angular (0) and approximating (1). The spline becomes an X-spline. The end points of an open spline are refused ("Cannot edit end-points"); a click away from spline points says "Only spline points can be edited". The indicator shows "More approx / Cycle shapes / More interp" while both keys are held. Like xfig, the changed spline goes to the end of the list (it draws on top of its depth). Undo restores the old shape.

Ctrl is the Control key on every system, on macOS too.

## Changing a spline later

Use [Points](points.md) to move, add and delete control points, and [Convert line and spline](attribute-modes.md) to turn a polyline into a spline and back.
