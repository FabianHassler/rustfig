# Axes mode

## Axes

Key `Shift+P`. Draws schematic axes for a diagram: a sketch of a function, a phase diagram, a coordinate system. They are lines, not a plot: for axes with ticks and numbers scaled to data use [Plot](plot.md). The button you start with chooses the kind and goes on with it:

- Left, “x/y axes”: click the origin, then the point that sets the tips (“axes' tips”): the x axis runs from the origin horizontally to the pointer's x, the y axis vertically to the pointer's y. Click again, or press at the origin and drag.
- Middle, “crossing axes”: two corners of a box (“box corner”, or a drag): the axes cross at its center, each spanning the box.
- Right, “3D axes”: click the origin, then the x tip (along the **Axes Angle**, oblique), the y tip (horizontal) and the z tip (vertical).

Each axis gets an arrowhead at its tip (the bar's **Axes Arrows**, on to start with; the arrow type and size as for lines) and a LaTeX label beyond it, `$x$`, `$y$` and `$z$`, in the bar's Text Size. The axes and their labels are glued into one compound: Edit inside the group (Edit mode's right button) to change a label's text, or break the group. Escape cancels; each set of axes is one undo step.

The bar shows Line Width, Pen Color, Depth, Arrow Type, Arrow Size, Text Size, Axes Arrows, **Axes Angle**, **Axes Ticks** and **Axes Numbers** (the last four tinted: the mode's own). Axes Angle is the direction of the oblique x axis in 3D, in degrees counter-clockwise from the right (start value 225: down to the left).

Axes Ticks puts a short stroke across each axis every so many inches or cm (the figure's units), counted from the origin (crossing axes: from the crossing, both ways), never at the origin and never under an arrowhead; 0, the start value, draws none. Axes Numbers (on to start with) numbers the ticks 1, 2, 3 … (−1, −2 … behind the crossing) as LaTeX texts in the Text Size, below an axis or to its left; a number that would overlap one already placed is left out. The ticks are placed by the same code as Plot's.

## Axes to plot

Axes can become a plot when the data come: in Edit mode, click the axes with the left button and press **To plot** in the bar. They turn into an empty [plot](plot.md) with the same frame: axes through the origin with the same arrowheads, labels, line, depth and text size, one plot unit per tick spacing (axes without ticks: one unit per inch or cm, without ticks). Edit plot then adds curves. 3D axes, and axes turned away from horizontal and vertical, cannot become a plot. Undo brings the axes back.

Axes are saved as axes, with their tips, labels and arrowheads; turned, the labels stay upright (Save as Fig 3.2 writes the lines and texts). Change the drawing inside (recolor one stroke, say) and it is saved as drawn, no longer as a set of axes.

The icon shows three axes with arrowheads.
