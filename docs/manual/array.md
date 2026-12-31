# Array mode

## Array

Key `Shift+M`. Makes many copies of an object at once: in rows and columns, round a center, or along a path. Click the object first, with the button that chooses the kind of array; that button goes on with it (the others do nothing until it is done, Escape cancels). While the pointer moves, the copies are shown where they would go.

- Left, “row or grid”: then move the pointer. The step from the object to the pointer is the step from one copy to the next: the bar's **Num X Copies** columns go along it horizontally, **Num Y Copies** rows vertically (xfig's array placement: copies at i × the horizontal step, j × the vertical step; 0 and 1 both mean one). A click, or letting go of a drag, places them. Shift keeps the step horizontal, vertical or at 45 degrees. The pointer snaps as everywhere.
- Middle, “around a center”: then click the center. **Num Copies** copies go round it over the **Total Angle** (degrees, counter-clockwise; negative: clockwise). At 360 (the start value) the original and its copies split the circle evenly; at a smaller angle the last copy is turned by the whole angle.
- Right, “along a path”: then click a line, spline, arc, ellipse or box. **Num Copies** copies are spread evenly by length along it, from its first point to its last (a closed path: once round), each placed by the middle of the object's box. The original stays where it is.

**Rotate Copies** (start on) turns the copies with the circle, or to the path's direction (an object drawn pointing right then follows the path); off, they keep the original's orientation and only move. A picture turns only by multiples of 90 degrees, as in Rotate. **Glue Group** (start on) glues the original and its copies (along a path: the copies) into one compound.

The bar shows Num X Copies, Num Y Copies, Num Copies, Total Angle, Rotate Copies and Glue Group (tinted: the mode's own). Num Copies is the same setting as Rotate's copy count. Each array is one undo step; one array makes at most 200,000 objects.

For scripts: `edit.copy_array` (the grid), `edit.array_polar` and `edit.array_path`.

The icon shows a grid of three by two squares, the first one filled.
