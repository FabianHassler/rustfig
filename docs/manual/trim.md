# Trim mode

## Trim

Key `w` (`x`, xfig's Chop key, chooses it at all intersections). Trim acts on the object you click, using every other object in the drawing as the cutting edges, like a knife along a ruler. It holds xfig's Chop mode. The bar shows Point Posn, Arc Type (a cut arc becomes open or pie pieces), **Trim Scope** and **Fillet Radius** (both tinted: the mode's own).

- Left, “trim piece”: removes the piece you click, the part of the object between its crossings with the other objects. The rest stays as separate pieces. If the object has no piece between two crossings, nothing happens and the message line says so. With Trim Scope **all crossings** (“split at intersections”) the object is cut at every crossing and nothing is removed: xfig's Chop, with every other object an axe.
- Middle, “extend end”: lengthens the end of the line nearest to the click, along its last segment, to the first other object it meets.
- Right, “fillet”: click near a corner of a line, polygon or box to round it with an arc of the Fillet Radius (a box becomes a polygon; the arc is a row of points in the line). Click on a line away from its corners and then on a second line (“second line”; the first is marked in orange) to join the two: both are trimmed or extended to where the clicked segments meet and an arc of the radius is added between them, a separate object with the first line's attributes. With radius 0 the two lines just meet in a corner. A radius too large for the corner, or two parallel lines, are refused and nothing changes. Escape forgets the first line.

Lines, polygons, boxes, rounded boxes, arcs, circles, ellipses, splines and compounds can be clicked (a compound is cut member by member); they show markers while the mode is active. A closed shape needs two crossings to be cut. Circles cut into pie wedges, ellipses into pieces drawn as X-splines, since the Fig format has no elliptical arcs; arrowheads stay only at the original ends. Shift+click locates an object, as in every picking mode ([Mouse](mouse.md)). Each action is one undo step. The Fillet Radius is in inches or centimeters, as the units box shows.

To split a line at a point without any other object use [Join and split](join-split.md).

The icon shows the idea: a solid line that ends at a cutting edge and goes on as a row of dots, the extension.
