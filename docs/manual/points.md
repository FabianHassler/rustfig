# Points

These modes edit the points of lines, polygons and splines (a box, arc-box or picture has four corner points).

## Points

Key `N` (xfig: `Shift+M`). One mode for the points of lines, polygons and splines (a box, rounded box or picture has four corner points); xfig's Move point, Add point and Delete point modes are its three buttons since 1.0.

- Left, “move point”: press on a point, drag, release (or click, click; “new posn”). The line follows. Shift keeps the point horizontal or vertical from where it was.
- Middle, “add point”: click on a segment; the new point follows the pointer, with the line drawn through it, until you click again with the middle button (“place new point”). On an end point of an open line or spline the new point goes beyond that end. Pressing, dragging and releasing does the same in one move.
- Right, “delete point”: click a point of a line or spline. On empty canvas the right button marks a region (two clicks or a drag: a free lasso), and every point of lines and splines inside is deleted; if the region holds no point, the status line says so.

A point picked up with one button is placed with the same one; Escape (or the right button) cancels. The ends of an open line can be constrained with [Angle Geom](angle-geom.md). Moving a corner of a box stretches the lines attached to its edges ([Smart links](smart-links.md)).
