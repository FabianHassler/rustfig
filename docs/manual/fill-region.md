# Fill region mode

## Fill region

No key yet (`Shift+U`, planned, is xfig's key for the unit panel). Click inside an area that lines and curves close around, and RustFig fills it: the area between any visible objects, not just the inside of one. The new object has no pen and goes one depth behind the objects that bound it, so their lines stay on top.

- Left, “fill region”: fills the area with the indicator's fill (Fill Color and Fill Style; when the fill style is none, the full fill color).
- Middle, “hatch region”: the same area with a pattern in the pen color: the indicator's pattern, or 45° lines when its fill style is none or a shade.
- Right, “between two curves”: click one curve, then a second (the status line asks for it; the first click stays marked): the area between them is filled over the x range both cover, as the left button fills. Click a curve and then an axis line or a plot's frame for the area under the curve: of a closed object (a frame, a box) the edge nearest the click is used, and inside a group (a plot) the curve nearest the click. Curves that cross give both lobes. The result is a polygon one depth behind both.

What counts: every visible line, polygon, box, circle, ellipse, arc, spline and picture frame, inside groups too; texts do not. Lines that cross are cut at the crossing, loose ends are ignored, and an end that stops short of another line by less than the pick distance (a few pixels on the screen) counts as touching it, so a small gap still closes the area. Curves are followed within a small fraction of a point.

Islands inside the area (a circle inside a box, say) stay empty: the result is a **path**, an area with holes, filled by the even-odd rule. An area without islands becomes an ordinary polygon. Click where nothing closes around the point and the message says so; nothing is added. Each fill is one undo step.

A path is RustFig's own object: Fig 4 files keep it as `path` with a `sub` piece per outline. Save as Fig 3.2, the exports and xfig get one polygon that runs out to each hole and back along a cut of no width, which fills the same area; give such a polygon a pen and the cut shows as a line.
