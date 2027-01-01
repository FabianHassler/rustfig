# Guide mode

## Guide

Key `Shift+G`. Guides are help lines and circles you draw along: they are kept with the figure (saved in the file and in the recovery copy), drawn in thin cyan across the canvas, and never exported or printed. The button you start with chooses the kind, and the same button finishes it. A drag works like two clicks.

- Left, “guide line”: click two points; the guide is the endless straight line through them.
- Middle, “guide circle”: click the center, then a point on the circle.
- Right, “horizontal/vertical”: click a point, then move the pointer: moving sideways keeps a horizontal guide through the point, moving up or down a vertical one.

The points snap as everywhere (to the grid, or to points of objects with object snapping on), so a guide can run exactly through a vertex or a crossing. Each guide is one undo step. The message "added guide" confirms it.

## Showing and removing guides

**View › Guides › Show** (`view.toggle_guides`, show guides) hides or shows them (they stay in the figure either way; a new guide shows them again). **View › Guides › Clear** (`guide.clear`, clear guides) removes every guide of the figure, one undo step. Delete mode's left click on a guide (where no object is under the click) removes that one guide.

## From the rulers

In any mode, press the left button on a ruler and drag out into the canvas: from the top ruler you pull a horizontal guide, from the side ruler a vertical one, shown as you drag and kept where you let go (snapped like any point). Let go back on the ruler and no guide is made. A drag along the ruler pans the view, as before.

Guides are saved in Fig 4 files (`guides` in the figure node); Save as Fig 3.2 leaves them out. Snapping to guides, and removing one by dragging it back onto a ruler, come with the new snapping (V17).
