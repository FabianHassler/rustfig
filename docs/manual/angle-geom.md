# Angle Geom

Angle Geom (the "Angle Geom" button in the indicator panel) limits the directions of the line segments you draw, so that lines come out horizontal, vertical or at LaTeX's allowed slopes without careful aiming. xfig calls this point positioning for lines.

The button is shown in the modes where it applies: Polyline, Polygon, the spline modes, Move point and Add point. The six choices:

| Choice | Directions allowed |
|---|---|
| Unconstrained | any (the default) |
| Latex line | the slopes LaTeX's picture environment can draw for lines |
| Latex arrow | the slopes LaTeX allows for arrows (vectors) |
| Mount-hattan | horizontal, vertical and 45 degree diagonals |
| Manhattan | horizontal or vertical only |
| Mountain | 45 degree diagonals only |

How it works: the point you click, and the rubber band you see while moving, are placed in the nearest allowed direction from the previous point. When you move or add the end point of an open line, the constraint is taken from its neighboring point. Points in the middle of a line, and points of closed shapes, are not constrained when moved.

Shift keeps the next point of a line or spline at a multiple of 45 degrees from the last one (since 1.0; xfig's Shift+left removed the last point, now Backspace's job); Angle Geom constrains every point without a key.

Angle Geom works together with the grid and Point Posn ([Snap and grid](snap-grid.md)).
