# Shapes

Drawing modes make new objects with the attributes shown in the [indicator panel](attributes.md) (colors, line width, fill, depth and so on). Change those first, or change the object afterwards with [Update](attribute-modes.md). Coordinates snap to the grid and to object snaps ([Snap and grid](snap-grid.md)).

In every shape mode you can press, drag and release, or click once and click again to finish, with the button that started the shape. The buttons follow one rule (since 1.0): left draws by edge points, middle from the center, right the special form. Shift constrains (a square, a circle); Escape cancels a shape in progress, and so does the right button while another button's shape is drawn. The mouse-and-keys strip reads, for each mode, the words quoted below.

## Circle

Key `C`.

- Left, “diameter”: press at one end of a diameter, drag to the other end.
- Middle, “center, radius”: press at the center, drag out to the radius (while dragging the indicator says “set radius”).
- Right, “through 3 points”: click three points on the circle (“second point”, “final point”).

## Ellipse

Key `E` (xfig's Circle and Ellipse modes by radius and by diameter are this mode's buttons since 1.0).

- Left, “corner to corner”: press at one corner of the ellipse's box and drag to the opposite one.
- Middle, “center, radii”: press at the center; the radii follow the pointer's horizontal and vertical distance.
- Right, “tilted”: click the center, then the end of one axis (“axis end”: it sets the angle and that radius), then a point at the other radius's distance from the axis (“other radius”).

## Polyline

Key `L`. A line of straight segments, open or closed (a polygon: xfig's Polygon mode is this mode's right button since 1.0).

- Left, “first point (drag: a line)”: a press-drag draws one straight line, finished on release; then “add point” for each further point.
- Middle, “finish open”: places the clicked point as the last one and ends the line.
- Right, “finish closed”: places the clicked point and closes the polygon. A polygon needs three points: with fewer the status line says so and you keep drawing.
- Shift keeps the new point at a multiple of 45 degrees from the last one, with every button (“add point at 45°”, …). [Angle Geom](angle-geom.md) can constrain the points too.
- Backspace removes the last point; Escape drops the whole line; Enter or a double click finishes it open. Middle on the first point makes a single dot.
- Shift+left before the first point, “dimension line”: starts a dimension line (xfig's trigger, `d_line.c`). Click its second point (“final point”; Shift+left removes the first). The result is a compound of the line with arrows at both ends, a box in the middle with the length in the figure's units and scale, and a tick at each end; the compound's comment reads “Dimension line: 2.0 in”. The settings are edited in the “Dimension line” button's window (shown in Polyline mode; xfig's “Dimension Line Settings”: line thickness, style and color; box thickness and color; the two arrow types, length and width; ticks and their thickness; text font, size and color; actual length or fixed text; decimals; OK stores, Cancel drops). When the line is scaled, or an open dimension line is closed again after its main line was edited, the length, box and ticks are recomputed.

The settings window's **Label along the line** (added) leaves out the box: the length runs along the line, above it, so the line is not interrupted. The length in the dimension line follows xfig: in inches it is a whole number with a fraction (for example 2 1/4), otherwise a decimal. The Dimension line button's settings window shows a live example line ("Dimension line example") that follows the font, arrow types (pictures as in the arrow menu, or "none" per end) and the other settings. The example draws plain triangle arrowheads.

### Lengths while drawing

While a line, box, circle or ellipse is being drawn, or an object moved or copied, the status line shows the length, dx, dy and angle of the segment from the fixed point, for example “2 points, Length = 1.0 in, dx = 1.0 in, dy = 0.0 in (0.0 deg)”. While a box or rounded box is drawn the message reads “Width = …, Height = …, Factor = …”, and a regular polygon “Length = …, dx = …, dy = … (angle) deg”. With Show Lengths on (resource `showlengths`) the triangle of dx and dy is drawn at the segment and its two sides are labeled in red.

Other messages follow xfig as well. Moving or adding a point of a line or spline shows both neighbor lengths and offsets (“Len 1 = ..., Len 2 = ..., dx1 = ...”); moving the middle point of an arc adds its radius (“Rad = ...”); scaling a box or a compound shows “Width = ..., Length = ..., Factor = ...”. **Show crosshair** (View menu, Edit > Global settings, resource `crosshair`, option `-crosshair`) draws full-window red lines through the pointer while a shape is being drawn or an object moved, scaled or reshaped.

### Typed coordinates

The keyboard point entry (xfig's, Enter point) gives the next point as text instead of a click: `1.5, 2` (ruler units; fractions as `1-1/2`), `r1, r-0.5` or `r1 0.5` (relative to the current point: the last point of the line, or where the operation started), `a` for absolute, or polar `2<30` (length and angle in degrees, `2<0.5p` in multiples of pi, `2<1r` in radians; from the current point). The point is used exactly, without snapping.

In the app, **Figure > Enter point…** (Ctrl+K, on macOS ⌘ K) opens a small window with a text field: type a point and press Enter for the left button (the Left, Middle and Right buttons act as that mouse button), and the point goes to the current mode. A bad entry shows its error and stays in the field; the last ten entries are listed under History, click one to type it again.

## Box

Key `B`. A rectangle.

- Left, “corner to corner”: press at one corner, drag to the opposite corner. Shift (“square”) makes a square.
- Middle, “from the center”: press at the center; the box grows around it. Shift+middle (“square at center”) makes a square.
- Right, “tilted”: click the two ends of one edge (“edge end”), then a point at the box's height (“height”). A Fig box cannot be turned, so a tilted box is a polygon with four corners.

## Rounded box

Key `Shift+B`. A rectangle with rounded corners; the radius is the indicator's Box Curve value. Buttons as for Box, without a tilted form.

- Left, “corner to corner” (Shift: “square”).
- Middle, “from the center” (Shift: “square at center”).

## Regular polygon

Key `Shift+P`. A polygon with equal sides; the number of sides is the indicator's Num Sides.

- Left, “by one side”: press at one end of a side and drag to the other end.
- Middle, “center, corner”: press at the center, drag to a corner.
- Right, “center, edge middle”: press at the center, drag to the middle of an edge.

## Arc

Key `R`. A circular arc. The indicator's Arc Type chooses open or pie-wedge, and Arrow Mode adds arrowheads.

- Left, “first point”: click three points on the arc (first, middle, final).
- Middle, “center point”: first the center, then the start point, a direction point and the end angle ("first point", "direction", "final angle" in the indicator).
- Right: cancels.
