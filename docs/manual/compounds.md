# Compounds

A compound groups objects so that they act as one: move, copy, rotate and scale treat it as a single object. Compounds can contain compounds.

## Group

Key `G`. Collects objects into a compound and takes compounds apart; xfig's Glue and Break modes are its buttons since 1.0.

- Left, “tag/untag”: click an object to tag it (it shows as selected); click it again to untag. On empty canvas the left button marks a rectangle (two clicks or a drag), and everything inside is tagged.
- Middle, “group tagged”: with two or more objects tagged, makes the compound. While a region is being marked, the right button cancels.
- Right, “break group”: click a compound; its parts become separate objects and stay tagged, so a middle click groups them again. A compound inside it stays whole: break it with another right click.
- Shift+left, “locate object”: picks an object under another one; the next left click tags the located object ([Mouse](mouse.md)).

## Edit inside a group

[Edit](attribute-modes.md) mode's right button (“edit inside group”) edits the inside of a compound without breaking it; xfig's Open compound mode is that button since 1.0. Right-click the compound: every mode then works on the objects inside, and the rest of the drawing stays visible in gray as a reference and cannot be touched. A right click on empty canvas in Edit mode closes the group again.

A "Close Compound" button appears while one is open; opening several in turn goes deeper. Saving asks whether to save only the visible part or everything. Saving only the part writes it to the file you name and leaves your figure as it was: its name stays, and it still counts as changed (xfig marks the whole figure saved, which loses the rest on quit). Undo steps through opening and closing too.

## Edit a compound

The edit panel of a compound (Edit mode's middle button, or Ctrl+E) has, as in xfig:

- Top left corner and Bottom right corner of the compound's bounds. Changing a corner moves the compound; its size stays.
- Dimensions (width and height). Changing them rescales the compound about its top left corner; the bottom right corner follows.
- Depths: the smallest and largest depth inside, and the Collapse Depths button, which gives every object inside (also in compounds inside it) the smallest depth. Without that button the depths stay as they are.
- Number of objects, and one text field for each text directly inside the compound.

Changes show on the canvas as you make them; Done is one undo step, Cancel restores the compound. The corners are the compound's bounds as the export gives them, so they include the width of the lines and the text.
