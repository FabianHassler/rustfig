# Join and split

## Join/split lines and splines

Key `J`. Joins two lines (or two splines) into one, or splits one in two.

- Left, “join or split”: click the end point of the first line; the indicator then reads “next line end” (“next spline end”); click the end of the second with the left button. The two become one, and the two end points become a single point halfway between them. The lines may be joined in any of the four ways their ends can meet. Clicking both ends of one object closes it into a polygon or closed spline, with one corner where the ends were (it needs enough points left: three for a polygon). Clicked anywhere else on a line or spline, the left button cuts it there into two pieces; a polygon, box or closed spline is opened at the cut instead.
- Middle, “join with a segment”: the same join, started and finished with the middle button, but the end points stay where they are and a straight segment joins them (xfig's join).
- Right: cancels a join in progress.

Arrowheads at the join or cut are removed. The first end picked is marked with a magenta marker. Only lines (or only splines) can be picked in the first step; to cut a line at an arbitrary point without a second object use this mode or [Chop](chop.md).
