# RustFig 1.0: the redesign

Status: **accepted by the owner 2026-12-25** (task V0 in [`plan.md`](plan.md), done). Written 2026-12-25 from [`redesign/decisions.md`](redesign/decisions.md) (every decision, with its date) and [`redesign/modes.md`](redesign/modes.md) (the 36 modes and their buttons). Where this document and those two differ, they win and this one is fixed.

## 1. Goal and audience

RustFig 1.0 is "a clear, clean, great drawing program" for the people who use xfig today: physicists, engineers and anyone who draws figures for papers, theses and lectures, mostly with LaTeX. It keeps what makes xfig fast (a mode panel, three mouse buttons, no selection, attributes set before drawing) and changes xfig's habits where a clear logic is better. It has a modern look.

RustFig 0.9 (with fig2dev 0.9) stays the xfig-compatible line: 0.9, 0.99 and 0.999 are the last versions that write Fig 3.2 as their own format; they get bug fixes only, on `0.9` branches.

## 2. The file

- **Fig 4:** a `.fig` file whose first line is `#FIG 4.0  Produced by RustFig X.Y`, followed by KDL. Fonts, colors and styles by name; lengths in Fig units (1200 per inch) as integers, with typed units (`(mm)`, `(cm)`, `(in)`, `(pt)`) accepted on reading; line widths in xfig's 1/80 inch with one decimal; depths any whole number ≥ 0 (default 50, smaller in front).
- **`.figz`:** a zip with the figure and its pictures; a plain `.fig` links pictures by relative path.
- **Fig 3.2:** old files open (sniffed by their first line); Save as Fig 3.2 stays, lossy, with a list of what changed.
- The file never depends on display preferences.
- The format's specification is the next task (V2, `docs/fig4.md`).

## 3. Figure size instead of paper

- `size=auto` by default: the content's bounding box plus a 2 mm margin (settable); every export uses it.
- Width and height each fixed or automatic. Fixed width with automatic height is the usual paper figure. Content sticking out of a fixed side is exported and named in a warning (no clipping).
- Presets: APS 8.6 / 17.8 cm, Springer 8.4 / 17.4 cm, Nature 8.9 / 18.3 cm, beamer 4:3 and 16:9, A4, A5, Letter; own sizes saved by name.
- Paper, orientation, justification, multiple pages and page border leave the file; printing chooses paper, fit or 100 % and tiling when it prints.
- Units are a figure property; **new figures are metric**. The export scale is stored in the figure.
- Old files: size auto; Save as Fig 3.2 writes the nearest paper and the scale as magnification.

## 4. Exports

- Kept: PDF, SVG, PNG, JPEG, TIFF, TikZ, pict2e, pdftex(_t), Asymptote, MetaPost, EMF, DXF, Fig 3.2. The other languages are retired (the 0.9 line keeps them); PostScript and EPS too, with pstex, pspdftex, the EPS previews and the options of kept languages that write a retired format, such as PSTricks `-p` (decided 2026-12-27); PSTricks itself retired the same day (its pictures need EPS under pdflatex). EPS/PS pictures dropped 2026-12-27 too: no PostScript interpreter without ghostscript, so a figure's EPS picture is a box with a message (convert it to PDF); ghostscript is out of the code. PDF is the reference for SVG and PNG.
- fig2dev is retired as a separate program; its code moves into RustFig.
- Vector formats stay vector. Fill opacity is kept where the language supports it (PDF, SVG, PNG, TikZ, pdftex_t); elsewhere the fill is mixed with white and a warning names the fills that overlap something behind them. pstex_t/pdftex_t warn when LaTeX text lies behind a filled object.
- Named styles are resolved to attributes on export.

## 5. The window

One strip per job, as in xfig:

| Strip | What it holds |
|---|---|
| Menu | File, Edit, View, Figure, Help (no Snap menu), with the figure tabs in the same row |
| Tabs | several figures per window, each with its own undo, size and palette; a tab dragged out becomes a window |
| Mode panel (left) | the 36 modes as icons (xfig's pictures at full size on 38 × 30 pt buttons, without the words under them; owner 2026-12-31) in eight titled groups, two columns (owner 2026-12-31: 30-pt buttons so the titles fit a laptop's height), a group following the previous one in the same row; a line above Move separates drawing from editing; name, key and group in the tooltip |
| Mouse and keys strip (above the canvas) | the mode and its key, what Left, Middle and Right do now (a mouse outline with the meant button filled), the keys that work now; hovering a mode button previews it |
| Canvas | the figure frame (or the automatic export area), outside dimmed, unlimited, rulers from the frame's corner |
| Side panel (right) | Figure (size, margin, units, export scale, palette, styles, preamble), Depths with Renumber, Library; folds to an icon rail (key `\`) |
| Bar (bottom; top as a setting) | see below |
| Status line | messages (history on click), snapping, coordinates, zoom |

**The bar** starts with what its values apply to: "New objects", or in Edit mode the object clicked ("Editing Box #12 · Done (Esc)", the bar edited live). Then pen, fill (color + pattern), width, depth (pinned), line (dashes + join + cap), arrows (ends + head + size; owner 2026-12-31), sketch, text, the mode's own fields and the style. When the fields do not fit, the rest slides a field at a time (‹ ›, or the wheel); a dot on › says that a field out of view is not at its default.

Gone from xfig's window: the message strip at the top, the separate mouse box, the 25-button indicator row, the zoom and grid buttons, xfig's Snap Mode box.

Settings: the bar's place and every key.

## 6. Modes and mouse buttons

36 modes ([`redesign/modes.md`](redesign/modes.md), confirmed); four panel slots stay empty.

| Group | Modes |
|---|---|
| Shapes | Circle, Ellipse, Arc, Regular polygon, Box, Rounded box |
| Lines | Polyline, Smooth spline, Through-points spline, Bézier |
| Annotate | Text, Dimension, Mark, Brace |
| Insert | Axes, Plot, Picture, Guide |
| Basics | Move, Edit, Delete, Update |
| Transform | Rotate, Flip, Scale, Array |
| Reshape | Points, Convert, Join/Split, Trim, Derive, Fill region |
| Arrange | Align, Group, Arrow, Connect (moved from Lines 2027-01-02, when Bézier came, so the panel keeps its height) |

Reordered 2026-12-31 (the owner, after three reviews): the editing modes used most first, every group an even number where it can be, each group starting a row; no library button (the side panel's Library tab).

Merged from xfig: Copy into Move, Polygon into Polyline, Label into Text, Chop into Trim, the measure modes into Dimension, tangent/normal into Derive.

**Four rules for the buttons:**
1. Transforms: left does it, middle does it on a copy, right sets the reference point (shown as a marker).
2. Point by point: left adds a point, middle finishes open, right finishes closed.
3. Shapes: left by edge points, middle from the center, right the special form (tilted box, ellipse, circle through three points…).
4. The rest: left the main action, middle and right its two closest variants.

**Everywhere:** Shift only constrains (h/v/45°, square, 15°); a press-drag gives the simplest complete object (a straight segment in Polyline, freehand in Smooth); clicking again on the same spot cycles through stacked objects; Esc cancels; one function per button. RustFig needs a three-button mouse (middle also as a left+right chord and Option/Alt+click). Every key is customizable.

**No selection.** Each mode acts on the object clicked; Edit mode puts one object in the bar (middle: the full dialog); **tags** act on several objects in every mode (Group: left tags, middle glues, right breaks; + / − / ±; "alike" tags every object with the same attributes); Esc or Undo clears them.

**Undo** covers everything that changes the drawing, including the points of an action in progress (Backspace is a synonym there) and the figure's settings.

**Update** stays: left applies the marked attributes, middle takes an object's attributes (and style), right applies to every object alike.

## 7. Shapes and curves

- **Splines:** smooth = quadratic B-spline; through points = a cardinal spline with handles 1.5× Catmull–Rom's; Bézier with handles. Corners per point, closed for every kind; every piece is exactly a cubic Bézier, so exports carry real curves. Splines from old files keep xfig's math, drawn and written back unchanged; Convert turns them into a new kind on request.
- **Tilted boxes** stay boxes (an angle on boxes and rounded boxes); Save as Fig 3.2 writes them as polygons.
- **Sketch** (hand-drawn look) is a per-object attribute with a seed, applied by Update, followed by every export (V13).
- Line decorations (wavy, curly, zigzag, coil, hatched) and the arrow's position are attributes.

## 8. Snapping and typed input

- One snap engine replaces grid rounding, Angle Geom, the per-click Snap menu and smart-link proximity.
- Always visible: a symbol and a short label for each snap; nothing snaps silently. Ranking: typed input > intersections > object points > guides (alignment, extension, ∥, ⊥, angle steps, equal spacing) > nearest on object > grid. Only objects near the pointer; one guide at a time; Tab cycles candidates.
- Hovering ~0.4 s acquires a reference point (`'` acquires at once). `;` toggles snapping; per-source switches and presets in the status line. Grid snap on by default.
- **Kept guides** (Guide mode, dragged from the rulers) are saved in the file, never exported.
- **Typed input:** while drawing or moving, any digit (or `<`, `@`) starts an entry: `2`, `<30`, `3<30`, `x,y`, `@dx,dy`, with unit suffixes; Enter places the point; along a shown guide a length keeps the guide's direction.

## 9. Colors

- Colors are named in the figure. **Default palette: Okabe–Ito** (8 colors). Built in also: Paul Tol's bright, high-contrast, vibrant and muted, and viridis and cividis for series. Own palettes load and save, `\definecolor` lists import. Authors credited; no brand names as palette names.
- **Color pop-up** (click on Pen or Fill in the bar): palette swatches (keys 1–8) with a gray-value bar under each; grays and recent colors in one row; a name-or-hex field with pick-from-screen and "add to figure colors"; a fixed line naming the hovered or current color; xfig's 32 colors in the palette menu. A swatch click applies and closes.
- **Fill:** no fill (distinct from white), a level from white (0 %) to the full color (100 %), opacity (fills only), a short list of patterns drawn in the pen color, one live preview.
- No grayscale or color-blindness check view.

## 10. Text

- **New text is LaTeX text** by default; the other kind is a font text (PostScript 35 or installed fonts, plain text and Unicode).
- **Text pop-up:** LaTeX or Font, with one line saying what changes. LaTeX: family from the preamble (document default, Roman, Sans, Mono), `\tiny`…`\Huge` with the resolved size, or an exact pt size; the document size is editable. Font: recent fonts on top, search, size typed or picked. B and I. A live preview; a warning when text with `$…$` becomes a font text.
- Text uses the Pen color (`\textcolor{name}` for LaTeX text).

## 11. Named styles

- A style is a named set of attributes and holds only what it names ("label": text kind, family, size; "curve": pen, width, dash).
- Objects link to a style and keep their own overrides; editing a style changes every object that uses it, as one undo step; "Reset to style" drops the overrides.
- The Style field ends the bar; fields that differ from the style are marked; "Save as style…".
- Styles are stored in the figure, which opens the same anywhere, and can be linked to a **paper style file** (`paper.figstyle`) next to the figures, with the styles, palette, preamble, document size and size preset of a paper; when it changes, RustFig asks before updating.
- xfig's Manage Styles window goes. Alt+1…9 (Mac: Control+1…9) apply the styles in the Style list's order; shortcut modifiers map Ctrl ↔ Command and Alt ↔ Mac Control.

## 12. What comes after acceptance

The plan's phase V: V1 the two lines, V2 the format's specification, V3–V7 model, reader/writer, `.figz`, Fig 3.2 in and out, renumber depths, V8–V10 fig2dev's code into RustFig and exports from the new model, V11 the release check, V12 documentation, V13 sketch, V14 the 1.0 release. The window, the modes, snapping, styles and the pop-ups become their own tasks in that phase once this document is accepted.
