# Move, copy, delete

xfig has no selection: you choose a mode first (Move, Copy, Delete, …) and then click the object it acts on. RustFig works the same way. To act on an object hidden under another one, Shift+left locates it first ([Mouse](mouse.md)). The cut buffer is filled by Delete mode's middle button (“cut”) and right button (“copy”), and emptied with Edit > Paste objects.

## Move

Key `M`. Moves one object, or a compound as a whole; the middle button moves a copy instead (Copy is part of Move since 1.0; xfig's Copy key chooses Move).

- Left, “move”: press on an object, drag, release; or click it and click again at the new place.
- Middle, “copy”: the same, but a copy moves and the original stays.
- Right, “set base point”: marks a base point (snapped, shown as a marker); while it is set, a move goes from the base point to where you click, so a corner can be placed exactly on another point. Right again (“clear base point”), Esc or another mode clears it.
- On empty canvas, a left press-drag (or two clicks) marks a region: every object completely inside moves, placed with the next click; with the middle button the objects inside are copied (a middle press-drag draws a free lasso).
- Hold Shift on the placing click to keep the move horizontal or vertical, whichever is greater.

With [Smart links](smart-links.md) on, lines attached to a moved shape follow (a copy copies the attached lines). Grid and object snaps apply. Rows and grids of copies are the [Array](array.md) mode's job (xfig's Copy array placement; Edit menu commands for scripts: `edit.copy_array`).

## Delete

Key `D`.

- Left, “delete”: click an object. A click on a kept guide (with no object under it) removes the guide ([Guide mode](guide.md)). Elsewhere on empty canvas the left button marks a region (two clicks or a drag), and everything completely inside is deleted.
- Middle, “cut”: deletes the object and keeps it on the clipboard.
- Right, “copy”: puts the object on the clipboard and leaves it in place (as a figure other RustFig windows can paste, and as a picture for other programs); Edit > Paste objects attaches it to the pointer.

Undo brings objects back.
