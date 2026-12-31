# The bar (indicator panel)

The bar at the bottom of the window (on top if you choose so in Global settings › Window › Attribute bar) holds the attributes that new objects get and that the current mode needs. It starts with what its values apply to: **New objects**, or, while an object is open in the edit panel, that object (for example **Editing Box #12**, on the accent color). As in xfig, which fields appear depends on the mode: a drawing mode shows what that shape has; editing modes such as Update show all of them.

Each field has a short label on top (Pen, Fill, Width, Line, Arrows, …) and its value below; the full name is in its tooltip. Three fields carry related attributes together: **Fill** is the fill color and its fill style (the swatch shows the pattern; struck through and "no fill" when nothing is filled), **Line** the dashes, the join and the cap, **Arrows** the ends, the head and its size. A click opens one pop-up with a section for each; the middle and right buttons and the wheel step only the first (the fill color, the dashes, the ends). In Update and Find mode the pop-up has an Update box for each section. Where a mode has a head without ends (Axes, Arrow), Head and Head size stay fields of their own. **PenColor**, **FillColor**, **Line Width** and **Depth** come first and always stay in view, then the mode's own fields (Num Sides, Box Curve, Arc Type, Rotn Angle, the copy counts, the align fields, Angle Geom, Smart Links and the like) on a tinted background. The other attributes follow at the right end in a strip that slides smoothly when the window is too narrow for all of them: **‹** and **›** at its ends, the mouse wheel or a sideways swipe over it; fields at its edges show in part. Over the strip the wheel slides it; over the fixed fields the wheel steps the field under the pointer (as in xfig). A dot on **›** says that a field out of view is not at its default (hover **›** to see which). In Update and Find mode every field but the four pinned ones is in the strip.

Every field works with the mouse like xfig's buttons: the left button opens a menu of choices, the middle button steps to the previous value and the right button to the next (the mouse-and-keys strip shows "Menu", "Dec/Prev" and "Inc/Next" while the pointer is on a field).

Buttons that exist (names as in xfig; the button shows a short label). The bar keeps one order in every mode: colors, width and depth; fill pattern; line; arrows; text; the shape fields; transform; axes; the mode's operation.

| Button | What it sets |
|---|---|
| Zoom (in the status line) | the zoom factor: click the percentage for the Zoom panel (a typed zoom, Integer zoom); middle and right button zoom out and in |
| Grid Mode (in the status line, "Grid: …") | grid style and spacing ([Snap and grid](snap-grid.md)) |
| Point Posn (in the status line, "Points: …", in modes that place points) | how points snap while drawing ([Snap and grid](snap-grid.md)) |
| Depth | the depth (stacking order): lower is in front; 0 or more, without an upper limit (a Fig 3.2 file holds 0 to 999: saving spreads deeper depths over that range in the same order) |
| Rotn Angle | the angle of the rotate modes |
| Num Sides | sides of a regular polygon |
| Num Copies, Num X Copies, Num Y Copies | copy counts of Rotate ([Transform](transform.md)) and of Array: columns and rows of a grid, copies round a center or along a path ([Array](array.md)) |
| Total Angle, Rotate Copies, Glue Group | Array's angle round a center, whether the copies turn, whether they are glued into a compound ([Array](array.md)) |
| Vert Align, Horiz Align | alignment of the align mode |
| Angle Geom | constrains line directions ([Angle Geom](angle-geom.md)) |
| Smart Links | attached lines follow ([Smart links](smart-links.md)) |
| PenColor, FillColor | line (or text) color and fill color; the menu has xfig's standard colors, your own colors, the colors used lately, and **More…** (see Colors below) |
| Fill Style | none, solid, tints and the pattern fills |
| Arc Type | open or pie-wedge arcs |
| Line Width | in 1/80 inch; thickness 0 draws no line |
| Line Style | solid and the dash styles ([Line styles](line-styles.md)) |
| Tangent/Norm Length | [Derive](derive.md) |
| Fillet Radius, Trim Scope | [Trim](trim.md) |
| Mark Size | the whole width of a mark ([Mark](mark.md)) |
| Brace Tip | where the curly brace's tip lies along its span ([Brace](brace.md)) |
| Axes Arrows, Axes Angle | arrowheads at the axes' tips, the oblique x axis in 3D ([Axes](axes.md)) |
| Join Style, Cap Style | corners and line ends (miter, round, bevel; butt, round, projecting) |
| Arrow Mode, Arrow Type, Arrow Size | arrowheads (Arrow Mode: none, forward, both, backward, or middle, see below) |
| Box Curve | corner radius of rounded boxes |
| Dimension line | in Polyline mode: opens xfig's Dimension Line Settings panel for new dimension lines ([Draw shapes](draw-shapes.md)) |
| Text Just, Text/Ellipse Angle, Text Flags, Text Size, Text Step, Text Font | text settings |

**Text Flags** shows the flags that are on (`LaTeX`, `hidden`, `rigid`, `boxed`, or `plain` when none is; xfig showed one at a time, `hidden=off`); the right or middle button switches LaTeX text, a click opens the panel that sets them all. **Text Size** shows two decimals (`12.00`). The number pop-ups (Depth, Rotation Angle, …) are live (see below).

**Text Font** opens the font chooser (also in the edit panel's Font row). The switch **LaTeX fonts / Standard fonts / System fonts** picks the six LaTeX fonts (Default, Roman, Bold, Italic, Sans Serif, Typewriter), the 14 PDF standard fonts (Times, Helvetica and Courier in four styles each, Symbol and Zapf Dingbats), or the fonts installed on your computer ([System fonts](draw-text-pictures.md)). xfig's 21 other PostScript fonts (AvantGarde, Bookman, Helvetica Narrow, New Century Schoolbook, Palatino, Zapf Chancery) are no longer offered; a text that already uses one keeps it, and it is listed while that text is edited. **System fonts** lists the fonts whose license lets a PDF embed part of them (the glyphs used); the others are grayed out, with the reason under the pointer. Global settings > Drawing > **System fonts offered** also offers the fonts that may only be embedded whole (PDF embeds the whole font, a bigger file) or every font (a font that forbids embedding is drawn as outlines in PDF: it looks the same, but its text can't be selected or searched). Every name is drawn in its own font (with only the built-in fonts, every name is drawn in the fallback and tagged "(substitute)"); the current font is marked with a dot and highlighted. Type in **Search fonts** to narrow the list (every word must occur in the name). **Size** sets the Text Size, and the preview line shows sample text in the font under the pointer (or the current font) at that size. Click a name to choose it.

**Which fonts are used.** Text is drawn with the fonts installed on your system: for each of xfig's 35 standard fonts (the PostScript fonts of xfig's manual) RustFig looks for Times, Helvetica, Courier, Symbol, Zapf Dingbats, Palatino, Bookman, Century Schoolbook and so on (or their URW and TeX Gyre clones), then for the nearest serif, sans-serif or monospaced face, and last for its built-in fonts. The TeX Gyre fonts (metric clones of the standard fonts) are used when a TeX installation or system package provides them. If you have none, **Help > Install TeX Gyre fonts...** downloads them from CTAN (about 21 MB), checks the download's SHA-256 checksum, and keeps only the OpenType files and their license in RustFig's user data folder; a failed or canceled download leaves nothing behind, and the fonts are used from then on. Setting `FIG2DEV_BUILTIN_FONTS=1` makes RustFig use only its built-in fonts (the same drawing on every machine). PDF export names Times, Helvetica, Courier, Symbol and Zapf Dingbats as the PDF standard fonts (every viewer has them); the other standard fonts (AvantGarde, Bookman, Helvetica Narrow, New Century Schoolbook, Palatino, Zapf Chancery) are embedded as the face the canvas draws them with, a subset of the glyphs used, with a bold or slant the face lacks added as on the canvas.

The **Arrow Size** button shows the arrow as it will look (current type, thickness, width and length, at a fixed scale, so a larger arrow looks larger; very large ones are cut at the button's edge) and **Box Curve** shows one corner of a box with the current radius, the number beside it; both follow the pop-up's slider. **Arrow Size** opens xfig's panel: **Absolute Values** or **Multiple of Line Width**, each with Thickness, Width and Length (0.1 to 10000; absolute values are in 1/80 inch). Only the set you chose is used for new arrows; with the multiples (the start state: 1, 4.8 and 8) an arrow grows with the line as drawn: the default arrowhead is 4 pt + 4.5 × the drawn line long and 0.6 of that wide (6 × 3.6 pt at line width 1, 12 × 7.3 pt at width 3), as TikZ's and LaTeX's arrowheads grow. Thickness stays a multiple of the line width. xfig multiplied the width number itself (1, 4 and 8), so its heads grew much faster than the line. New arrows are filled triangles (xfig's start: the open stick). The panel is live like the number pop-ups below, with a slider and number field per row: Return or a click outside keeps, Escape restores. "Use current attributes as defaults" keeps the choice for the next start.

Number pop-ups (Line Width, Text Size, Text Angle, Depth, Rotn Angle, Num Sides, copies, Box Curve, Text Step, Tangent Length) are small and stay out of the way. Each has a number field (xfig's ranges; the mouse wheel steps it) and a row of preset values, and where it helps a slider: Line Width, Box Curve, Text Size, Text Step and Tangent Length have one over the useful range. Angles have no slider but chips for 0, 15, 30, 45, 60, 90, 120, 180 and 270 degrees; Depth, Num Sides and the copy counts have -10/-1/+1/+10 buttons and chips instead. The value applies at once, so the indicator and the next object you draw follow while you drag or type. **Return** or a click outside keeps the value; **Escape** puts back the value the button had when you opened it. Nothing is added to the undo list, since the indicator is not part of the drawing. The Zoom pop-up keeps xfig's **Set** and **Cancel**. The Zoom pop-up also has **Integer zoom**: zoom values of 2 and more become whole numbers when you set them there (rounded), and values above 1 when you use Fit (truncated).

**Grid Mode** has nine choices: none, four square grids and four **isometric** grids (vertical lines and lines at plus and minus 30 degrees; points snap to the crossings, [Snap and grid](snap-grid.md)). **Vert Align** and **Horiz Align** have xfig's seven choices: none, start (left or top), center, end (right or bottom), distribute centers, distribute edges and abut ([Transform](transform.md)).

The Update Control box (in Update mode) says which attributes Update applies, and a line below the buttons, "Update will change: …", spells them out. Edit > Global settings has "Use current attributes as defaults" to keep the panel's values as the start values for new drawings ([Preferences](preferences.md)).

## Colors

Colors have names. The built-in ones are xfig's 32 standard colors (`black`, `blue`, `green4`, …) and `gray25`, `gray50`, `gray75`; a drawing adds its own under names you choose (`signal`, `axis-blue`), with no limit on how many. An object that uses a drawing's color follows it: change the color and every object using it changes. A color can also be a plain value (`#rrggbb`, or an X11 name such as `salmon`), which no other object shares. xfig's Default color is black.

Click PenColor or FillColor for the color menu: the built-in colors, the colors of the drawing and your own colors. Under them are the **recent colors** (the last twelve you used, kept in your settings, not in the drawing) and **More…**.

- **More…** (also Figure > User colors…) opens the Colors window:
  - Pick in the hue/saturation square and the hue strip, or type Red, Green, Blue and Hue, Saturation, Value.
  - Type a hex value (`#rrggbb` or `#rgb`) or an X11 color name such as `Dark Orange` (case and blanks do not matter; matching names are offered while you type) into **Hex or name**.
  - **Use as pen color** and **Use as fill color** make the color current: the drawing's color you clicked (while the window shows its value), otherwise the value itself.
  - **Colors of this drawing** lists the drawing's own colors by name, saved in the file. Type a name and click **Add to this drawing** to add the color shown. Click a color to edit it: **Change** gives it the value shown (every object that uses it changes), **Rename** gives it the name typed, **Delete** removes it (objects that used it keep its value). **Remove unused colors** drops those no object uses.
  - **Pick from screen** takes the color of any pixel on the screen, also in other programs' windows, and shows it in the window; apply it with **Use as pen color** or **Use as fill color**. It is an addition: xfig has nothing like it.
<!-- os: mac -->
    On macOS the system's color sampler (a magnifier) opens: click a pixel to take it, Escape cancels. It needs no permission.
<!-- os: windows -->
    On Windows the color under the pointer is shown live next to the button; click to take it (the click also reaches the window you click on), Escape cancels.
<!-- os: linux -->
    On Linux the desktop's color picker opens through xdg-desktop-portal (Wayland and X11, GNOME and KDE provide it); where no portal runs, the message line says so.
<!-- os: end -->
    In the web app the button is grayed out: the browser's EyeDropper needs JavaScript.
  - **Keep for all drawings** makes the color a favorite: it is stored in your settings (under the name you type, or its hex code), offered in every drawing's color menus and listed in Global settings > Drawing > Your colors. **Keep all for all drawings** does this for every color of the open drawing that is not a favorite yet.

Saved as Fig 3.2, the drawing's colors become xfig's user colors 32 to 543 and their names go into comment lines that xfig keeps, so RustFig reads the names back; past 512 different colors the rest take the nearest one (a message says so). The commands are `color.define`, `color.set`, `color.rename`, `color.delete`, `color.list` and `color.remove_unused`; every command that takes a color takes a name, `#rrggbb` or an X11 name.


## Styles

**Figure › Manage Styles…** (Ctrl+Y with xfig's keys on) keeps named sets of attributes in families, as xfig's style manager does, so a look you use again and again is one click away.

  - The window shows two lists side by side: **Family** and **Style**, each with what is saved; under each list, after a gap, a field for a new name and the buttons (**Add**, **Delete**; for styles also **Set**). Pick a family to see its styles.
  - A style holds the indicator's drawing attributes: depth, line width, style, join, cap, dash length and dot gap, pen and fill color, fill style, box radius, arrows, the text font, size, angle, justification and flags, and the arc type.
  - The name fields are for new entries only. Type a family name and press **Add** (or Return): the family appears in the list, selected, and the field empties. To add a style, set the indicator panel as you want it, pick a family, type a name and press **Add** under Style (a style of the same name is replaced). Clicking a name in a list selects it; it does not copy it into the field.
  - **Set** sets the indicator, so what you draw next looks like the style; objects already drawn are not changed (as in xfig). **Delete** removes the selected family or style. **Close** (or Escape) closes the window.
  - Limits: 32 families, 64 styles per family (xfig: 16 and 16), names of 1 to 64 characters.
  - Styles are kept in your settings file, for all drawings. They are never written to the .fig file, which stays as xfig reads it.


## Hover preview

In Find mode, pointing at a choice in a pictorial panel (Line Style, Join, Cap, Arrow Type, Fill Style) or moving a number pop-up shows what **Update** would do to the matched objects, on the canvas, at once. Moving the pointer away, or closing the pop-up, puts the objects back; nothing is added to the undo list and nothing in the drawing changes until you press Update. With no matched objects (and in the other modes) there is nothing to preview.

## Arrowhead in the middle of a line

Arrow Mode has a fifth choice, **middle** (added; xfig draws arrowheads only at the ends of a line). A polyline, open spline or arc drawn in this mode gets one arrowhead, of the indicator's Arrow Type and Size, centered on the middle of the line. Fig has no arrowheads in the middle of a line, so the line is stored as two pieces glued into a compound: the first ends in a real Fig arrowhead and the second starts under it, so the line runs through the head without a seam. xfig and fig2dev draw the same, and Arrow mode and the edit panel work on the pieces (open the compound to reach them). A spline becomes two polylines along its curve. If the line is too short for the head, the plain line is drawn and the message line says so.
