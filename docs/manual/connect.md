# Connect mode

## Connect

Key `K`. Draws a link: a line from one object to another that follows them. Move, scale, turn or edit either object and the link is drawn again to it, in the same undo step. Use it for flow charts, block diagrams and graphs. The button you start with chooses the kind:

- Left, “straight link”: a straight line.
- Middle, “elbow link”: horizontal and vertical segments, leaving each object from the side that faces the other one.
- Right, “curved link”: a curve leaving each object away from it.

Press on the first object, then click on the second with the same button (“other end”), or drag from one to the other and let go there. While you move, the link shows where it would run. Escape cancels.

An end meets the object's outline on the way to the other end (the box's edge for a text or a group), and slides along it when the objects move. Click near a corner of the object's box, or near the middle of one of its sides, and the end stays fixed at that point instead. Click on empty canvas for a free end (one end must be on an object): the free end stays where it was placed, and moves with the link when you move the link itself.

The bar shows the line attributes and the arrowheads (the Arrow Mode field: none, at the end, at the start, or both). A link is an ordinary line otherwise: you can recolor it, change its arrows, or delete it. Delete one of its objects and the link stays as a plain line, with a message in the status line.

Links are saved in Fig 4 files as links, with an `id=` on the objects they join (Save as Fig 3.2 writes plain lines). Moving points of a link by hand, and a label that follows it, come later.

The icon shows two boxes joined by an elbow link.
