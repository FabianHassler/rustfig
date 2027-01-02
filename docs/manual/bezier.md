# Bézier mode

## Bézier

Key `Shift+S`. Draws a Bézier curve point by point, as the other line modes do (rule 2):

- Left, “corner; drag: smooth point”: adds a point. A click makes a **corner**; press and drag makes a **smooth point**: the handle follows the pointer, and the handle on the other side mirrors it, so the curve passes through the point without a kink. Dragging back onto the point makes it a corner again. Shift keeps the new point at a 45° step from the last one.
- Middle, “finish open”: ends the curve (the pointer's position becomes a last corner if it is away from the last point).
- Right, “finish closed”: ends it and joins the last point back to the first.

Backspace removes the last point, Esc cancels the curve. While drawing, the curve so far and its last piece up to the pointer are shown, with the points and the handles of the last one. The curve takes the indicator's line style, width, color, fill (when closed), depth and, when open, arrowheads.

Each piece from one point to the next is a cubic Bézier curve pulled by the two handles between them. Fig 4 files keep the curve as `bezier`, a `p` child per point (`x y` for a corner, `x y in-x in-y out-x out-y` with handles). Save as Fig 3.2, fig2dev's drivers and xfig get it as a polyline that follows it within a small fraction of a point. The points move in Points mode; the handles are edited with Edit mode's handle support when it comes.
