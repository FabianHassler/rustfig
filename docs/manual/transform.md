# Scale, align, flip, rotate

All of these act on the object you click; a compound is one object. With [Smart links](smart-links.md) on, attached line ends follow.

## Scale

Key Ctrl+S with the Control key itself (xfig's): always on a Mac (⌃ S); on Windows and Linux only with xfig's keys on, since Ctrl+S is Save there. Resizes an object in proportion.

- Left, “scale”: press on the object, drag, release (or click, click). The click picks the nearest of the eight handles of the bounding box. At a corner the fixed point is the opposite corner and the object grows in proportion: the factor is the larger of the width and height ratios of the drag (xfig's `adjust_box_pos`), so the corner may end up away from the pointer on the shorter side. At the middle of an edge only the size across that edge changes (the width for the left and right edges, the height for the top and bottom edges), about the opposite edge (xfig's one-dimension box scale).
- Middle, “copy & scale”: the same on a copy; the original stays.
- Right, “set anchor”: marks the point the object scales about (snapped, shown as a marker; the center of an object, for example); while it is set, the factor runs from the point you pressed on (a vertex when the press is near one) to the pointer, the larger of the two axis ratios. Right again (“clear anchor”), Esc or another mode clears it.

## Align

Key `A`. Aligns the parts of a compound with each other, or one object with another. The indicator's Vert Align and Horiz Align choose how the edges or centers line up.

The seven choices (each of the two indicators): **none**; **start**, **center**, **end** (left, center, right or top, center, bottom: the edges or centers line up with those of the whole group); **distribute centers** (the centers of the objects are evenly spaced, the outer two stay); **distribute edges** (equal gaps between the objects, the outer two stay); **abut** (the objects are put edge to edge, starting from the first). Horizontal and vertical are independent.

- Left, “align”: click a compound; its members are aligned with each other. Click any other object and it is aligned to the page (the paper size, turned for landscape; xfig's align canvas); distribute and abut do not apply to the page.
- Middle, “distribute evenly”: click a compound; its members get equal gaps along the axes whose Align is not none (horizontally when both are none).
- Right, “align to this”: click the object that stays, then click each object to align to it with the right button; the left button ends it.

## Flip

Key `F`. Mirrors an object about a line through the clicked point: a horizontal line (up/down) or a vertical one (left/right), as the indicator's Flip Axis says. xfig had a mode for each axis; the commands `tool.flip_vertical` and `tool.flip_horizontal` choose Flip with that axis.

- Left, “flip”: flips the object. As in xfig, the points are mirrored in place (the first point stays the first, a box is not renumbered from its top left corner) and the changed object is put last in the file, so it draws on top of the others of its depth. Rotating works the same way.
- Middle, “copy & flip”: leaves the original and adds the flipped copy.
- Right, “set anchor”: marks a point; flips then mirror about the anchor instead of the clicked point. Right again, “unset anchor”, removes it. Choosing a mode also removes it.

## Rotate

Key `Shift+R`. Rotates the clicked object by the indicator's Rotn Angle: a positive angle turns counter-clockwise, a negative one clockwise (xfig had a mode for each way; its Ctrl+R, rotate clockwise, chooses Rotate with the angle made negative).

- Left, “rotate object”.
- Middle, “copy & rotate”: rotates a copy. The indicator's Num Copies (`num_copies`, 1 to 99) makes that many copies, the first turned by the angle, the second by twice the angle and so on, all about the same center. The Num Copies button appears in Rotate mode (xfig's `I_ROTATE`): click it for a number field, right button increases, middle button decreases.
- Right, “set center”: marks the point to rotate about; right again, “unset center”, removes it. Without a center the object turns about the point you clicked, as in xfig.
- Shift+left locates an object ([Mouse](mouse.md)); Shift+right sets the center like the right button, as in xfig.


## Array copies

In Copy mode the indicator shows **Num X Copies** and **Num Y Copies** (0 to 99; right button increases, middle decreases). With the middle button (“copy array”) the copy is placed in that many columns and rows, spaced by the distance between the two clicked points.
