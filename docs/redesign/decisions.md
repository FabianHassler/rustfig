# RustFig 1.0 redesign: decisions so far (2026-12-25)

The working index of the 1.0 redesign (phase V, task V0 in [`../plan.md`](../plan.md)). The mode list is [`modes.md`](modes.md). The proposals, reviews and snapping reports named below (proposal-A…D, review-1…4, snap-1…3) are kept outside the repository; this file records what was decided from them.

Audience: the old xfig audience, not people coming from Inkscape; a modern look is a goal.

## File format
- `.fig`, first line `#FIG 4.0  Produced by RustFig X.Y`, then KDL (`kdl` crate). "Fig 4" in prose.
- `.figz`: zip with the text file and `pictures/`; plain `.fig` links pictures by relative path.
- Lengths: integers in Fig units (1200/inch); typed `(mm)`, `(cm)`, `(in)`, `(pt)` with decimals accepted on reading.
- Line width in xfig's unit (1/80 inch), one decimal in the file; the UI steps in halves (tenths as an option).
- Depth: whole number >= 0, no upper limit, default 50, smaller in front; Renumber depths tool (0,10,20… / 0,50,100…) in the Depths panel.
- Fonts and colors by name. Save as Fig 3.2 kept (lossy, list of changes).
- Display/step options are preferences; the file never depends on them.

## Lines and tools
- RustFig 0.9 and fig2dev 0.9 frozen on `0.9` branches (bug fixes only). fig2dev retired; its code moves into RustFig.
- Export languages kept: PDF, SVG, PNG, JPEG, TIFF, TikZ, pict2e, pdftex(_t), Asymptote, MetaPost, EMF, DXF, Fig 3.2. The rest retired, PostScript and EPS included (2026-12-27: with pstex, pspdftex, EPS previews and options of kept languages that write retired formats, e.g. PSTricks `-p`; PSTricks itself too, 2026-12-27); PDF is the reference for SVG and PNG.
- EPS/PS pictures dropped 2026-12-27: no PostScript interpreter without ghostscript (none exists in Rust; poppler and cairo read no PostScript). A figure's EPS picture keeps its reference and shows a box with a message; ghostscript is out of the code.
- Fonts (2026-12-27): the font chooser offers LaTeX fonts, the 14 PDF standard fonts ("standard fonts", the UI's name for xfig's PostScript fonts) and system fonts. xfig's 21 other PostScript fonts are still read and kept, not offered. System fonts: only fonts that allow subset embedding are offered; the setting "System fonts offered" adds fonts embeddable only whole (PDF embeds them whole) or all fonts (no-embedding fonts drawn as outlines in PDF); fonts not offered are grayed out with the reason. Font embedding (decided the same day, [`fig4.md`](../fig4.md) §9, §11): a system font is stored by name with a standard `fallback`; embeddable system fonts may be packed into `.figz`, by the setting Ask (default) / Always / Never; a plain `.fig` never holds fonts.

## UI
- Goal (2026-12-25): "a clear, clean, great drawing program"; habits change where a clear logic is better. The four button rules and the list of 36 modes: modes.md (draft 3).
- Mode panel stays (refactored, not shrunk): 36 modes in modes.md (draft 3; Copy merged into Move, Polygon into Polyline, Label into Text, Chop into Trim; Brace and Axes added; elliptical arcs in Arc). Reviews 1–4 in this folder.
- Hand-drawn (issue #1, H1/V13): a per-object attribute "Sketch" in the bar (off or roughness), stored with a seed; Update applies it; hachure/scribble fills as an option; every export follows, vectors stay vectors; no figure-wide switch.
- No mode on a Ctrl key; xfig's keys kept where the mode survives.
- Update mode stays: left apply, middle pick up, right apply to all alike; update marks shown in the bottom bar.

## Splines
- New kinds (decided after the comparison sheet and lo1.fig, 2026-12-25): **smooth = quadratic B-spline** (closest to xfig's approximated spline; ends on the first and last point), **through points = cardinal spline with handles 1.5× Catmull–Rom's** (B1 = P1 + (P2−P0)/4; closest to xfig's interpolated spline, no overshoot at usual point counts), **Bézier** (its own mode, handles edited). Drawn and edited by their points like xfig's; every piece is exactly a cubic Bézier, so exports carry real curves.
- lo1.fig check: candidates within 0.44–0.58 mm of xfig's curves at the worst (3-point curves), 0.05–0.09 mm typical; comparison files in the scratchpad `splines/`.
- Corners per point and closed for every kind.
- Splines from old files (approximated, interpolated, X-splines) keep xfig's math: drawn exactly as in xfig, editable, written back unchanged to Fig 3.2; no mode draws new ones; Convert turns them into a new kind on request.
- Corpus: splines in 10 % of xfig's 2,554 sample figures; X-splines in 57; in-between shape factors in only 6.

## Figure size (replaces paper; decided 2026-12-25)
- `size=auto` is the default: content bounding box plus a margin of 2 mm (settable per figure); every export uses it.
- Width and height each fixed or automatic (`figure width=(cm)8.6` with height left out = automatic height; both left out = auto). Fixed sides are exact; the margin applies only to automatic sides. Fixed width + automatic height is the usual paper figure. Content sticking out of a fixed side is exported and a warning names it (no clipping).
- Presets: APS 8.6 / 17.8 cm, Springer 8.4 / 17.4 cm, Nature 8.9 / 18.3 cm, beamer 4:3 and 16:9, A4, A5, Letter; own sizes saved by name in the preferences.
- Canvas: frame (or the auto export area) shown, outside dimmed, canvas unlimited, rulers from the frame's corner.
- Out of the file: paper, orientation (swap W/H), justification, multiple pages, page border. Printing chooses paper, fit/100 %, tiling at print time.
- Units: a figure property (`units=metric|inches`); **new figures are metric by default** (a deliberate change from xfig's inches).
- Old Fig 3.2: size auto, paper/orientation dropped; Save as Fig 3.2 writes the nearest paper and orientation.
- `export scale=` (default 100 %) is stored in the figure (decided 2026-12-25): the export dialog and `rustfig-cli convert` use it; an old file's magnification other than 100 % becomes it; Save as Fig 3.2 writes it back as the magnification.

## Colors (proposed 2026-12-25, owner's request: great palettes, distinguishable for colorblind readers and in grayscale)
- Built-in qualitative palettes: Okabe–Ito (8), Paul Tol bright (7), high contrast (3, grayscale-safe), vibrant (7), muted (9), Tableau colorblind 10, IBM (5). Sequential: viridis, cividis (even lightness; series of curves, heat maps).
- Palette menu shows each color's lightness; plots cycle color and line style together.
- Choosing a palette makes its colors the figure's named colors (saved by name); own palettes saved/loaded (incl. `\definecolor` lists).
- No check view (grayscale / color-blindness simulation): declined by the user 2026-12-25.
- Hex values to verify against the sources (Tol's note, Okabe–Ito, matplotlib) before shipping; ASSETS.md rows.
- Default palette for new figures: Okabe–Ito (decided 2026-12-25). Licenses: color values are facts, not copyrightable; Okabe–Ito, Tol, viridis/cividis (CC0) fine under MIT/Apache; credit the authors in ASSETS.md and the manual; brand names (Tableau, IBM) not used as palette names.

## After reviews 1–4 (decided 2026-12-25)
- Snapping on/off by a key (rebindable in settings), not a held Ctrl. RustFig needs a three-button mouse (middle: chord left+right, Option/Alt+click); no on-screen button selector.
- Group tags as xfig did (left tag, middle glue, right break), with tag modes + adds / − removes / ± toggles, and tagging by attribute ("alike").
- Mark mode (dots, open circles, crosses) added. Measure merged into Dimension. Tangent/normal and Fillet become buttons of other modes (Derive, Trim). Keys re-mapped by "Shift = sibling".
- Adopted from the reviews: Shift only constrains (smooth/corner = double click in Points); click-again cycles stacked objects; Delete right = copy to clipboard; Edit dialog with point coordinates and comment; zoom box and fit on keys; rule 1 drag-vs-click and visible reference point; rule 3 right = general form; line decorations (wavy, curly, zigzag, coil, hatched) and arrow position as attributes; library with categories, snap points, rotation, own items; plots with legend, fits, error bars, embedded data, refresh; grouped panel; F1 over a mode, "what changed since xfig".
- Press-drag in Polyline draws a single straight segment; press-drag in Smooth spline draws freehand, fitted into a smooth spline (decided): rule 2 press-drag = the simplest complete object of the mode.
- Tags work in every mode (decided): shown as markers, Esc or Undo clears them; Align, Move, Rotate, Delete, Update… act on the tagged objects; grouping stays optional (e.g. to re-align later).
- Snapping today "is not good": redesign around inferred guides (object points, alignment, extensions, parallel/perpendicular, angles, equal spacing; near the pointer; acquire by hovering; snap key; Guide mode for kept ones). Nothing fails today (user 2026-12-26): the aim is friendlier snapping, chiefly the visible snaps, `;` (toggle) and `'` (acquire).

## Snapping (accepted by the user 2026-12-25, from snap-1-survey, snap-2-rustfig-today, snap-3-spec)
- One snap engine (`Engine::place`) replaces today's four mechanisms (grid rounding, Angle Geom, per-click Snap menu, smart-link proximity).
- Always available, always visible: a symbol per snap type plus a short label; nothing snaps silently.
- Ranking: typed input > intersections > object points (end, mid, center, quadrant, tangent, perpendicular foot) > guides (alignment, extension, ∥, ⊥, angle steps, equal spacing/size) > nearest on object > grid. Nearest wins within a rank; ~10 px aperture with hysteresis; Tab cycles candidates.
- Only objects near the pointer (~120 px); one guide at a time, two only where they cross (the crossing counts as an intersection).
- Acquire a reference by hovering ~0.4 s (small +, at most 3, dropped by Esc/finish/mode change); the action's start and last point count as acquired.
- Shift limits the direction, snapping finds the position along it; Shift wins on conflict.
- Typed input: `2`, `<30`, `3<30`, `x,y`, `@dx,dy`, units as suffixes; along a showing guide it locks the direction ("2 cm along ∥").
- Snap key toggles all; a magnet icon in the status bar with per-source switches and presets (Sketch, Technical, Minimal).
- Colors: guide colors color-blind safe, with dash/shape as a second channel.
- Kept guides (Guide mode, also dragged from the rulers, or the current guide promoted by a key) are saved in the file, never exported.
- Engineering: hash-grid spatial index (no new crate), per-object candidate cache, local intersections; budget ≤ 1–2 ms per pointer move at 190k objects. ~118 h; first slice (point snaps with symbols + key) ~36 h.
- Keys (decided): `;` toggles snapping, `'` acquires a point, a key locks the current guide. Every key in RustFig (modes, snapping, commands) is customizable in the settings.
- Grid snap on by default (the default can be changed in the settings); plot data points never snap; library items are compounds and snap through their members (no extra anchor points; a Mark can serve where needed) — decided 2026-12-25.

## Window (decided 2026-12-25 with the user, mock-up and two design reviews)
- xfig's arrangement, one strip per job: menu (File, Edit, View, Figure, Help, decided 2026-12-25; Snap menu gone), figure tabs, the attribute bar, modes left, canvas, side panel right, status line.
- Tabs (decided 2026-12-25): several figures per window, each with its own undo, size and palette; a tab dragged out becomes a window.
- Bar: pen, fill, width, dash, arrows, depth, sketch | font, size, LaTeX | the mode's own fields (tinted) | named styles; dots mark what Update copies; Edit mode stays a mode (decided 2026-12-25): the bar always starts with what its values apply to, "New objects" or the object clicked in Edit mode ("Box #12", framed in the accent color, edited live); the strip above the canvas names only the mode and the mouse; Esc returns to new-object attributes. At the bottom (decided by the user 2026-12-25).
- Modes: 36 in eight named groups (Shapes, Lines, Annotate, Insert, Transform, Object, Arrange, Construct), two columns with a title per group (2026-12-31: buttons 38 × 30 so the titles fit), key on each button.
- Mouse and keys (user, 2026-12-25: must be easy to see, nobody remembers them): a highlighted strip right above the canvas, in both bar positions: the mode and its key, what Left, Middle and Right do (changing with the step of an action), the keys that work now (Shift, Esc, Backspace, snap, F1). No hint at the pointer (declined 2026-12-25).
- Status line: messages (history on click), snap label and toggle, coordinates, zoom.
- Side panel (decided 2026-12-25; hidden by a key): Figure (size, margin, units, export scale, palette, preamble), Depths with Renumber, Library.
- After review 6 (applied 2026-12-25 at the user's word): icons that looked alike redrawn (Update a pipette, Points with filled handles, Smooth with its control polygon, Plot a framed curve with data, Axes only arrows, Mark a crosshair, Trim a cut line; the final set is its own design task); hovering a mode shows its name and key in the strip; groups separated by space, and a line above Move (Transform) separates the drawing modes from the editing modes, as xfig's two panels (user 2026-12-25); pen, fill, width and depth pinned, only the rest of the bar slides, a whole field at a time, the › tooltip names out-of-view fields not at their default; all bar fields alike; Edit badge "Editing Box #12 · Done (Esc)"; the side panel folds by a panel icon; active tab with an accent line; zoom Fit/100 % clickable. Mouse hint: the top of a mouse (rounded outline split into three buttons), the button meant filled; the rest of the mouse left out (user 2026-12-25).
- Settings (user 2026-12-25): the bar's place (bottom by default, or on top) and every key; the strip shows the keys as bound.
- Gone: top message strip, separate mouse box, Snap Mode box, the 25-button indicator row, zoom/grid buttons.
- After review 5 (decided 2026-12-25): clean line icons in xfig's style (xfig's pictures redrawn where it had one, new ones for new modes), icons only, 22 px on 34 px buttons (name, key and group in the tooltip; the current mode's key in the strip above the canvas; user 2026-12-25), groups as thin dividers; mouse strip neutral with three mouse pictures, the button lit; the bar slides (user 2026-12-25, replaces a More pop-up): label and the mode's own fields stay put, the rest is one strip that slides left when it does not fit (› at the right end or the wheel over the bar; ‹ back; a dot on › when a field out of view is not at its default); Edit state = filled badge "Editing Box #12" + accent edge on the bar + xfig's markers on the object; menus and tabs in one row; side panel folds into an icon rail (key \); page frame solid with shadow, centered; one accent color, orange only for unsaved.

## Color and font pop-ups (decided 2026-12-25)
- Opened by a click on Pen, Fill or Text in the bar, above the field; a choice applies at once; Esc or a click outside closes.
- Color: Pen/Fill tabs; the figure's palette as named colors first (keys 1–8, hover: name, hex, lightness), palette switch at the top; six grays; recent colors; a name-or-hex field; "Add to figure colors…" (names it); pick from screen; xfig's 32 colors folded away (old files map them to names). Fill adds none, a level from white (0 %) to the full color (100 %), opacity beside it, and a short list of patterns that print well.
- Text: LaTeX or Font. LaTeX: family from the preamble (document default, Roman, Sans, Mono), size relative to the document (\tiny…\Large), B/I. Font: PostScript 35 and installed, searchable, each in its own face, size in pt, B/I. Live preview as printed; a missing font is replaced and named.
- Decided by the user: a short list of fill patterns (old files keep theirs); a level white→color; fill opacity in 1.0 (PDF, SVG, PNG, TikZ carry it; EPS/PS cannot: the fill is mixed with white there and the export warns; Save as Fig 3.2 drops it, listed); new text is LaTeX by default; a typed hex color stays as #rrggbb, "Add to figure colors" names it.
- After review 7 (applied 2026-12-25): a fixed readout line (hovered or current color: name, hex, lightness) and a gray-value bar under each palette color; the palette name opens a menu (built-in palettes, xfig's 32 colors, load/save, import \\definecolor from the preamble); Grays | Recent in one row (white, black first; recent never repeats palette colors); pipette and "add to figure colors" (only for an unnamed hex) as icons in the name/hex field; Fill: "No fill" first, level and opacity on one row with typed values, patterns (in the pen color) beside one live preview; opacity for fills only (pen later if needed); a swatch click applies and closes, sliders and typing keep it open. Text: a line saying what LaTeX/Font mean; LaTeX sizes \\tiny…\\Huge with the resolved pt, or an exact pt; the document size editable; no symbol buttons (removed by the user); Font: recent fonts on top, size typed or picked; a warning when text with $…$ becomes a font text; text color is the Pen color (\\textcolor{name}). Exports: opacity where supported (PDF, SVG, PNG, TikZ, pdftex_t); elsewhere mixed with white with a warning only when the fill overlaps something behind it; LaTeX text deeper than a filled object warns in pstex_t/pdftex_t. Review: review-7-popovers.md.

## Named styles and the paper style file (decided 2026-12-25: linked styles, figure copy + paper style file, partial styles)
- A style is a named set of attributes; it holds only what it names (e.g. "label": text mode, family, size; "curve": pen, width, dash). Typical: axis, curve, curve-dashed, level, transition, label, annotation, highlight.
- An object has an optional style plus its own overrides; the file stores `style="curve"` and the overrides only. Editing a style changes every object that uses it, live, one undo step. "Reset to style" drops the overrides.
- Bar: the Style field (end of the bar) sets the style for new objects, or in Edit mode the object's style; fields that differ from the style are marked. "Save as style…" from the bar or from an object.
- Update mode: middle takes the object's style and overrides; left applies the style (linked) and the marked fields; right: every object alike.
- Where: always embedded in the figure (it opens the same anywhere); optionally linked to a paper style file (`paper.figstyle`, KDL) next to the figures, holding styles, palette, LaTeX preamble, document size and figure-size preset. On open, if the file differs: "Update styles from paper.figstyle?". Side panel, Figure tab: a Styles section (list, edit, link file).
- xfig's Manage Styles (families in the settings) goes; its saved styles become user styles. Exports resolve styles to attributes (TikZ may later write `\\tikzset` styles).
- Keys for styles (user 2026-12-26): yes, the style in slot 1…9 of the Style list goes to the object under the pointer or the tagged objects, in any mode: Alt+1…9 on Windows and Linux, Control+1…9 on the Mac; rebindable; "Reset to style" stays a bar button.
- Modifier mapping for keyboard shortcuts (user 2026-12-26): Windows/Linux Ctrl = Mac Command (zoom keeps Ctrl+0/1, Cmd+0/1); Windows/Linux Alt = Mac Control (Option types characters on many Mac layouts). Mouse modifiers are separate (decided 2026-12-26 for 1.0): on the Mac, Option+click is the middle button and both Control+click (the macOS convention) and Cmd+click (XQuartz's) the right; on Windows and Linux Alt+click is the middle button. Ctrl+click has no other meaning in 1.0.

## Two lines on GitHub and the website (user 2026-12-25; details proposed)
- The website and the repository's front page present only RustFig 1.0 (user).
- People who need Fig 3.2 are sent to RustFig 0.9 or to xfig-qt (https://github.com/FabianHassler/xfig-qt) (user): a short "Need xfig's Fig 3.2 format?" box on the landing page, in the README and in the manual's "Moving from 0.9 and xfig" topic; the same note when 1.0 opens a Fig 3.2 file the first time.
- Proposed: the 0.9 manual stays online under `/rustfig/0.9/` (built from the `0.9` branch), the web app of 0.9 under `/rustfig/0.9/app/`; 0.9 releases stay on the Releases page, labeled "0.9 line (Fig 3.2)"; the `0.9` branch README says at its top that it is the Fig 3.2 line and links to 1.0; Homebrew keeps a `rustfig@0.9` formula, Scoop and winget a 0.9 manifest.

## Website: coming from other programs (user 2026-12-25)
- A short page (landing-page section and manual topic) for people who know Inkscape, Illustrator, TikZ, PowerPoint or CAD programs: the general idea (pick a mode, set attributes first, then click; no selection, the mode acts on what you click), the three-button mouse (left, middle, right per mode, shown in the strip above the canvas; middle as left+right or Option/Alt+click), tags for several objects, snapping and typed input, LaTeX text by default, styles and the paper style file; a short table "you would do X, in RustFig you do Y".

## Settings (decided 2026-12-25: not xfig's settings, new ones the user changes at will; the eight sections accepted)
- One Settings window (Cmd/Ctrl+,): a search field, sections on the left, each setting one row with a one-line explanation and its own Reset; changes apply at once (no Ok/Cancel); Reset section; import/export of the settings file; nothing about a figure is a setting (that is the Figure tab).
- General: theme (system, light, dark), UI scale, reopen the last figures as tabs, recent files count, check for updates.
- New figures: units (metric), size preset and margin, palette (Okabe–Ito), document font size, new text LaTeX or Font, a paper style file to link, "use the current attributes as defaults".
- Window: bar at the bottom or on top, side panel shown, mouse and keys strip, rulers, grid shown, crosshair, vertex numbers, line lengths while drawing.
- Drawing: snapping preset (Sketch, Technical, Minimal) and its sources, grid snap on at start, snap distance, hover time to acquire, Shift angle step (15°), line-width steps (halves or tenths), freehand smoothing.
- Mouse and trackpad: which modifier + left click gives the middle and the right button, on every system (decided 2026-12-26): one check box per modifier and button (Alt/Option, Ctrl/Control, Cmd), none to all on, a modifier on for both buttons shown as a conflict; defaults as above (Mac: Option → middle, Control and Cmd → right; Windows/Linux: Alt → middle); the middle button as left+right chord, wheel zooms or scrolls, pinch to zoom, two-finger pan.
- Keys: every key rebindable, conflicts shown, presets (RustFig; xfig-like), printable cheat sheet.
- LaTeX and fonts: TeX program, typeset texts on the canvas, the global preamble, TeX Gyre fonts, font folders.
- Files: autosave interval and recovery, save as .fig or .figz by default, default export language and its options, image editor.
- Gone: the xfig resources table (Advanced tab), xfig resource and command-line names, Ok/Cancel and "apply immediately", the 3D button style.

## Language tools (decided 2026-12-25: drop most)
- Dropped in 1.0: the spell checker (Edit › Spell check, its external aspell/hunspell command and setting), xfig's i18n input methods and Latin-1 writing; LaTeX texts are checked by LaTeX when typeset.
- Kept (decided): Find and replace in texts (renaming a label in every figure is common), the character map only as the system's own picker (no RustFig window), reading Latin-1 Fig 3.2 files.

## Open
- (decided) Right button: a real third action in every mode; Esc cancels, Backspace removes the last point. Buttons per mode: modes.md (draft).
- (decided 2026-12-25) One generic Undo/Redo over everything that changes the drawing, including the points of an action in progress (Undo while drawing removes the last point; Backspace is a synonym there) and the figure's settings (size, margin, units, export scale, colors, styles, preamble). Esc discards the action in progress. Not undoable (decided 2026-12-26): zoom and pan, the mode, preferences, the bar's attributes for new objects, tags (Undo clears them); kept guides are undoable.
- (decided 2026-12-25) No selection: each mode acts on the object clicked, Edit mode puts one object in the bar, tags act on several (user).
- (decided 2026-12-25) Editing an object: Edit mode, the bar edits it live; middle button opens the full dialog.
- (decided 2026-12-25) All 36 modes in modes.md confirmed by the user, Connect, Dimension, Guide, Derive, Fill region and Array included.
- (decided 2026-12-25) Named styles and the paper style file: see that section.
- (decided 2026-12-25) Typed input in 1.0: while drawing or moving, any digit starts the entry (also `<` and `@`); `2`, `<30`, `3<30`, `x,y`, `@dx,dy`, unit suffixes (cm, mm, in, pt; none = the figure's units); Enter places the point; along a shown guide a length locks its direction.
- (decided 2026-12-25) Bottom bar, color and font pop-ups: see Window and Color and font pop-ups.
- (decided 2026-12-25) Boxes and rounded boxes store an angle (tilted boxes stay boxes: resizable, rounded corners); Rotate turns boxes by any angle; Save as Fig 3.2 writes a tilted box as a polygon. Drawing a tilted box (decided): right button, three clicks — two corners of one edge (its direction is the angle, Shift snaps to 15°), then the height.
- (decided 2026-12-25) No check of the buttons against xfig's set_mousefun: the buttons in modes.md are agreed (user).

## Proposal E (2026-12-26)
- Settings (user): new options become user settings with a default the project chooses; no approval per option.
- MCP and features (accepted): `rustfig mcp --dir`; the new modes as commands, objects addressed by id; boolean operations (union, subtract, intersect, exclude) on Join/Split's right button into a `path` with even-odd fill; clipping groups (`clip=#true`, Group mode and the Edit panel); pen opacity (color pop-up, Pen tab). Gradients after 1.0 (1.1).
- Plotting (accepted; long-term goal: an excellent 2D plotting program): legend, heat map with color maps, color bar, contours, second x/y axes, histogram, scatter colored or sized by a column, linked data files reloaded on change, annotations at data coordinates, panels with shared axes and (a)/(b) labels, x error bars and bands. After 1.0: date axes, broken axes, fits, quiver from data, NumPy/HDF5.
- The mode details (proposal E, part A) accepted (owner 2026-12-26), A5 with optional ticks (off by default); written into [`modes.md`](modes.md).
- xfig's Meta+letter menu keys follow the modifier mapping: Alt on Windows and Linux, Control on the Mac (owner 2026-12-26).

## Colors and fonts in the model (2026-12-26; the owner: xfig's color handling is awkward and old-fashioned, make it modern; palettes as decided)
- A color is a value: a figure color by name, or a plain `#rrggbb`. xfig's color numbers, the 512 user-color slots and the "default" color (old files: black) leave the model.
- Figure colors are linked by name: changing `signal`'s value recolors every object using it (one undo step); renaming keeps the objects. Unnamed colors are fixed values. Palettes (Okabe–Ito default, Tol, viridis…, xfig's 32 as one palette) add their colors to the figure by name.
- Managed in a Colors list in the side panel's Figure tab (rename, change, add, delete unused, import `\definecolor`); picking in the bar's color pop-up (V18). xfig's color editor and the User colors window go.
- Color numbers only at the edges: reading Fig 3.2 (standard colors → their names, user colors → `color32`…), Save as Fig 3.2 and today's exports (a number table built when writing; past 512 colors the nearest, with a message).
- Commands take names or `#rrggbb`; `color.define`, `color.rename`, `color.set`, `color.delete`, `palette.list`, `palette.apply`.
- Fonts by name: a text's font is a name; the PostScript 35 and the LaTeX fonts are built-in font sets offered like palettes in the text pop-up (owner 2026-12-26), next to installed fonts.
- No 512-color limit (owner 2026-12-26): only Save as Fig 3.2 keeps it (nearest beyond, with a message); exports build a number table until V8, then take colors directly.
- Palettes stay small, at most 16 colors (owner 2026-12-26: larger ones are not useful); sequential maps (viridis, cividis) are color maps for heat maps and offer a few evenly spaced samples as a palette; a loaded palette shows its first 16 colors with a note.
- A LaTeX palette: xcolor's 19 base colors under their xcolor names (owner 2026-12-26; the 16 limit is a guide, not strict). PostScript and PDF have no named colors; xcolor's 68 `dvipsnames` and the X11/CSS names are accepted when a color is typed, not offered as palettes.

## Per-object extras (2026-12-26, [`extras.md`](extras.md))

- Sketch and decoration are attributes (in `Style`: the indicator sets them, Update copies them, styles hold them).
- Sketch: the figure's switch turns it on for everything; an object's own value overrides it.
- Extras that belong to one object (name, style link, unknown 4.x content) sit in a boxed `Object::extras`; comments stop carrying data.

## Arrows and line styles (2026-12-26, [`arrows-lines.md`](arrows-lines.md))

- Dash patterns and arrowheads scale with the line width by default (decided by the owner); old figures keep absolute sizes.
- A nicer built-in set of line styles (dash patterns, double line) and arrows (stealth, LaTeX, harpoons, …); users add their own: line styles as patterns, arrowheads drawn and made with "Make arrowhead from selection" (recommended).
