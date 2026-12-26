# Arrows and line styles in 1.0 (2026-12-26)

The owner: xfig's line styles are limited; RustFig 1.0 should have a nice
set of arrows and line styles and let users add more.

Decided by the owner 2026-12-26: dash patterns and arrowheads **scale with
the line width** by default. Recommended (adopted unless the owner objects):
users make their own arrowheads **by drawing them** in RustFig.

## Line styles

- A line style is a **dash pattern**: on/off lengths, as SVG and TikZ
  (`"6 3"`, `"6 2 1 2"`, `"0 2"` with round caps for dots).
- Lengths are **multiples of the line width** (a thicker dashed line keeps
  its look). `absolute=#true` gives lengths in 1/80 inch: what old figures
  get, so they draw as before.
- Built-in set: `solid`, `dashed`, `long-dashed`, `dense-dashed`, `dotted`,
  `dense-dotted`, `dash-dot`, `dash-dot-dot`, `double` (two parallel
  strokes; `gap=` between them). xfig's six map onto these; their
  `dash-length` stays for old figures.
- Users' own: a `line-styles` block in the figure or the paper style file
  (`line-style long-short pattern="8 2 2 2"`), shown in the line-style
  pop-up under their names after the built-in ones. "New line style…" in
  the pop-up: a pattern field with a live preview.

## Arrows

- Built-in set, grouped in the pop-up:
  - open: `stick`, `open-triangle`, `chevron`
  - filled: `triangle`, `stealth`, `latex`, `concave`, `convex`
  - marks: `dot`, `circle`, `square`, `diamond`, `bar`, `fork`
  - half arrows (harpoons): `harpoon-up`, `harpoon-down`
  
  xfig's 15 types keep their names (`half-triangle`, `wye`, … as
  `crates/engine/src/cmd/shape.rs` names them) for old figures.
- Size **relative to the line width** by default (as TikZ's arrows.meta);
  `width=`/`length=` in Fig units still possible, and what old figures get.
- Placement: `start`, `end`, `at=` a fraction along the line, `reverse`
  (middle arrows of field lines and currents).
- Users' own arrowheads: **drawn in RustFig**. Draw the head at any size,
  select it, right-button choice "Make arrowhead from selection" (a choice
  of the right button, no new menu item). The canvas then shows where the
  line will be: a **gray half-infinite line** ending at the tip (the owner,
  2026-12-26). It starts at the selection's rightmost point, pointing
  right; the user drags the tip and turns the line until head and line fit,
  then names the head. RustFig scales it to a unit box from there. Editing
  a user arrowhead later shows the same gray line.
  Closed parts are filled areas, open parts strokes. Stored as an
  `arrow-shapes` block (paths in the unit box) in the figure; "Add to paper
  style" puts it in the `.figstyle` file. The file stays text, so a shape
  can be edited there too.
- A figure always carries the user shapes and line styles it uses, so it
  is self-contained (as with colors).

## Exports and Fig 3.2

- PDF, SVG, PNG and the other drawn exports draw the exact paths.
- TikZ uses arrows.meta's own tips where one matches, a path otherwise;
  dash patterns as `dash pattern=on … off …`.
- Save as Fig 3.2 picks the nearest xfig arrow type and line style and
  lists each change.

## Tasks

Part of V18 (the pop-ups) and V4/V6 (the format): about 16 h, added when
the owner confirms the recommendation.
