# The window

RustFig keeps xfig's arrangement of the main window, one strip per job: the menus with the figure tabs at the top, the modes on the left, the canvas in the middle with the mouse-and-keys strip right above it, the side panel on the right, the attributes and the status line at the bottom.

![RustFig's window with its areas numbered](../images/window/window-light.png)

| Area | What it is for |
|---|---|
| Menus | File, Edit, View, Figure, Help |
| Figure tabs | one tab per open figure; an orange dot while a figure has unsaved changes; click the current one to rename it |
| Mouse and keys | the mode and its key, what each mouse button does right now, the keys that work now |
| Mode panel | the modes in eight groups: drawing first, then editing |
| Canvas and rulers | the drawing area; the units box in the rulers' corner |
| Bar | what its values apply to, the attributes of new objects and the current mode's own fields |
| Side panel | the figure's settings, the depths, the library; folds to a rail of icons |
| Status line | the last message, how points are placed and the grid, what the next point snaps to, the pointer's position, the zoom |

Each area is described below.

## Menus and the figure tabs

- **Menus**: File, Edit, View, Figure and Help. The entries of each menu are grouped under small section titles. **Figure** holds what belongs to this figure: its settings (Document settings, User colors, units, styles, portrait or landscape, the bounding box, Renumber depths) and what adds to it (a picture, a screen capture, a typed point, plots). See [Menus](menus.md).
- **Figure tabs**: one tab per figure open in the window, each with its own undo, view and file. The current figure's tab has the accent line under it; an orange dot says a figure has unsaved changes. Click the current tab to rename its file, another tab to show that figure (Go to Figure; Next Figure is Ctrl+PageDown, Previous Figure Ctrl+PageUp, ⌘ on macOS). **×** closes a tab (File > Close, Ctrl+W), asking first when it has unsaved changes; the last tab becomes a blank figure. **+** (File > New, Ctrl+N) opens a new figure; File > Open opens the file in a tab of its own, in the current tab while it is still blank, or shows the tab that already holds it. Drag a tab along the row to move it, or below the row to give a saved figure a window of its own (Move Figure to New Window; an unsaved figure stays, save it first). The mode, the attributes for new objects, the cut buffer and the settings belong to the window, so they stay the same from tab to tab; Exit asks about each figure with unsaved changes in turn.

## Mouse and keys

The highlighted strip right above the canvas says what the mouse does now, so nobody has to remember it: the mode's icon, name and key, then three cells for Left, Middle and Right, each with a small picture of a mouse (the button meant filled) and what that button does in the current mode and step. The cells always sit in the same place, close together, so one glance takes in all three; a button with nothing to do shows only an outline. With no mode the strip shows "Pick a mode on the left or press its key" in place of the cells; it keeps the same height in every mode. When a button's meaning changes (after the first click of a line, say), its cell lights up briefly. Hold Shift to see the Shift meanings. Pointing at a mode button shows that mode here before you pick it. At the right end are the keys that work now: Shift and what it constrains, Esc to cancel, ⌫ (Backspace) to remove the last point while drawing, F1 for help. Hovering the strip shows the same as text. See [The mouse](mouse.md) for examples.

## Status line

- **Message**: what to do next, errors and information. Information goes after eight seconds; warnings and errors stay until the next message. Click it to see the history of messages (also Help > Message history...).
  - Each message has a level: information, warning (for example the notes after opening a file) or error (red). The window's **Info**, **Warning** and **Error** check boxes choose which levels are listed, **Copy** puts the listed messages on the clipboard one per line (warnings and errors start with their level), **Clear** empties the history and **Dismiss** (or Return) closes the window, as in xfig.
- **Points** and **Grid**: how points are placed and the grid (xfig's Point Posn and Grid Mode buttons); click for the choices, see [Snapping and the grid](snap-grid.md).
- **Snap**: what the next point snaps to (None, or the armed object snap, with HOLD while it is held). Click it for the snap choices; see [Snapping and the grid](snap-grid.md).
- **Position**: the pointer's coordinates in the figure's units.
- **Zoom**: the zoom in percent; **Fit** fits the figure in the window, **100 %** shows it at its actual size.

The **units box** in the rulers' corner shows the units (inches or centimeters, a scale); a left click pans to the origin, a right click opens the Unit/Scale panel (Figure > Set units).

## Mode panel (left)

One button per mode, in two columns, in eight groups, each under its small title and starting a row and a faint plate behind every other one: **Shapes** (circles and ellipses, arcs, regular polygons, boxes), **Lines** (polylines, polygons, splines, links), **Annotate** (text, dimensions, marks, braces), **Insert** (axes, plots, pictures); a line, then **Basics** (move and copy, edit, delete, update), **Transform** (rotate, flip, scale, arrays), **Reshape** (points, convert, join/split, trim, derive) and **Arrange** (align, compounds, arrows). The groups above the line make objects, those below change them. Hover for the name, key and group. The same modes are available as keys, see [Keys](keys.md). The mode is highlighted while it is active. On a small screen the panel scrolls vertically (mouse wheel over it); the buttons keep their size.

Menus, the bar, the panels and dialogs are set in the system's UI font: San Francisco on macOS, Segoe UI on Windows, Noto Sans, Cantarell, Ubuntu or DejaVu Sans on Linux, whichever is installed; in the browser, the built-in font. On screen the paper is a light gray rather than white, so the canvas is not brighter than the window around it; exports and prints are not affected.

At the top of the panel, which stays in place while the buttons scroll, is the **Go to mode** field. Type part of a mode's name (upper or lower case; the name and xfig's long text are searched, so `arr` finds Arrow) and a short list shows the matches with each mode's icon at the left and its key at the right, to learn them. Up and Down move in the list (pointing at a row with the mouse moves there too), Return or a click picks the mode exactly as its button does, Escape clears the field. Ctrl+J (⌘ J on macOS; Edit › Go to mode…) puts the caret in the field from anywhere.

Below it, the **Favorites** strip holds up to eight small mode buttons of your own choice; it is hidden while empty. Right-click a mode button and choose Add to favorites (or Remove from favorites); a click on a favorite selects the mode like the panel button, and the same button shows as active. The favorites are kept in the settings file (`[rustfig] mode_favorites`).

## Start screen

Help › About RustFig shows a card with RustFig's name, version, copyright, license and xfig's copyrights, until you click or press a key. RustFig starts straight into the window; to see the card for three seconds at every start, as xfig shows its splash graphic, start with `-splash` or set `splash = true` in the settings file (`prefs.set`) (the first key or click fades it out and still does its job).

## Canvas

The drawing area with the page (page borders can be shown or hidden, View menu) and optional grid. Rulers at the top and left show the position; the scale follows the zoom. Scroll or use the rulers' arrows to pan (a left drag along a ruler pans too); a left drag from a ruler out into the canvas places a guide where you let go ([Guide mode](guide.md)); Z and Shift+Z zoom (see [Zoom and view](view.md)).

## The bar (bottom, or on top)

What its values apply to (“New objects”, or the object being edited), then the attributes that new objects get and that the current mode needs: pen and fill color, line width and depth always in view (with no mode too, so they can be set first), then the mode's own fields, then line style, arrows, font and so on in a strip at the right end that slides when the window is narrow. Which fields show depends on the mode, as in xfig. Settings › Window › Attribute bar puts it on top. See [The bar](attributes.md).

## Side panel (right)

Three tabs at its top: **Figure**, **Depths** and **Library**. The panel icon at the right of the tabs, or the `\` key, folds the panel to a narrow rail with one icon per tab; a click on an icon unfolds the panel at that tab, the top icon unfolds it as it was. Each tab keeps its own width (drag the panel's left edge).

- **Figure**: the figure's paper, orientation, magnification and LaTeX preamble (as Figure › Page setup), its units, and buttons for Set units, User colors and Manage Styles.
- **Depths**: the depths in use, see below. View › Show depth manager shows this tab, or folds the panel when it is already showing.
- **Library**: the library, see [Libraries](libraries.md). `Shift+L` opens this tab; once an object is selected (or on Cancel) the panel goes back to the tab it showed before.

### Depths

Lists the depths in use with check boxes to show or hide them, and how many objects each holds. The depth new objects get is marked "new objects"; the right button on a depth makes it that depth (as in xfig).

**Renumber…** gives the depths in use new numbers in the same order: the first gets **Start**, each next one **Step** more (0, 10, 20, … by default). Objects that shared a depth keep sharing one, so the drawing looks the same; depths that were off stay off. Edit > Undo takes it back. Saving as Fig 3.2 renumbers a figure with depths past 999 the same way (start 0, the widest step that fits).

After opening a file the message reads `Current figure "name" (N objects)`.

## Dialogs

A dialog taller than the window (Settings on a small screen, for example) gets a vertical scroll bar: scroll with the mouse wheel or drag the bar to reach the rows and buttons below.
