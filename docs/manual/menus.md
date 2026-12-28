# Menus

Entries xfig has are named as in xfig; RustFig's own entries follow them. An entry grayed out is not available in the current situation (nothing to undo, no text objects to check). Group, align, rotate and the other editing commands have no menu entry: they are modes in the mode panel, and every command can be found with Help > Command search.

## File

Sections Open (New, Open, Merge, Open with preview, Merge with preview, Digitize), Save (Save, Save As, Saved versions), Output (Export, Print), then New window and Exit, and the recent files (numbered; pick with the number key). See [Files](files.md) and [Export](export.md).

## Edit

Sections Undo (Undo, Redo), Paste (Paste objects, Paste text, Copy as picture), Find (Find Properties, see [Text](draw-text-pictures.md); Go to mode, Ctrl+J, which puts the caret in the Go to mode field of the mode panel), Text (Search/Replace, Spell check, native app only), then Delete all and Settings (Global settings). The figure's own settings are in the Figure menu. xfig has no selection, so there is no Cut, Copy or Select all: the modes act on the object you click, and the cut buffer is filled by Copy mode or Delete mode (right button).

- Undo and Redo have many levels.
- Paste objects attaches the cut buffer to the pointer as an outline, its top-left corner at the pointer. Left places the objects there (“place object”), middle at the position they were cut or copied from (“place at orig posn”), right or Escape cancels (“cancel paste”). One placement is one undo step. If the system clipboard holds a figure copied in another RustFig window, that is pasted instead of the cut buffer; if it holds an image (PNG, for example from a browser or a screenshot), it is pasted as a picture object, saved as `clipboard-<number>.png` next to the figure (in the temporary folder while the figure has no file name) and referenced by that path like any picture in a .fig file. The web version has only the cut buffer.
- Search/Replace finds text objects by their text and can replace it.
- Copy as picture (RustFig's addition) puts a picture on the system clipboard, for pasting into other programs: after choosing it, click what to copy — left an object, middle a region (two corners or a loop), right the whole figure; Escape cancels. The mouse-and-keys strip shows the three buttons meanwhile.

## View

Sections Drawing (Redraw), Zoom (Zoom in, Zoom out, Zoom to fit canvas, Unzoom, Pan to origin), Character map, and Show (the switches: page borders, grid, LaTeX text, depth manager, all depths on, info balloons, line lengths, vertex numbers, crosshair, autorefresh). See [Zoom and view](view.md).

## Figure

What belongs to this figure rather than to RustFig's settings. This figure: Document settings, User colors, Set units, Manage Styles, Portrait/Landscape, Bounding box (Standard (page), Fit to drawing, Edit bounding box) and Renumber depths. Add to the figure: Import picture, Capture Screen (native app only), Enter point, Plot curve and Edit plot (see [Plot](plot.md)).

The snap choices (Hold, Release and the object snaps for the next clicked point) open from the **Snap** label in the status line; see [Snap and grid](snap-grid.md).

## Help

Sections Learn (RustFig Manual, Keys, Mouse buttons, What's new) and Look up (RustFig Reference, Command search, Message history, Report a Bug), then Install TeX Gyre fonts and About RustFig.

- RustFig Manual: this manual (xfig's "Xfig Reference").
- RustFig Reference (commands): every command with its id and shortcut, filterable. The ids are what [Automation](automation.md) uses.
- Keys...: every command with its keys in both sets ([Keys](keys.md)). Mouse buttons..., What's new... and Command search... are in [Finding help](help-tools.md); Message history... is the status line's list ([The window](window.md)).
- Report a Bug... opens the bug report form on GitHub in your browser, with this version of RustFig filled in; the form asks whether the bug is in the 0.9 line or in 1.0.
- Install TeX Gyre fonts... downloads the TeX Gyre fonts from CTAN into RustFig's user data folder (native app; see [the font chooser](attributes.md)).
- About RustFig: version and license; the xfig copyright holders.
