# Fig 4: the RustFig 1.0 file format

Status: **accepted by the owner 2026-12-25** (task V2 in [`plan.md`](plan.md), done). It stores what [`redesign.md`](redesign.md) needs. The choices in section 14 were decided as recommended.

## 1. The file

- Extension `.fig`, UTF-8 without a byte-order mark, lines end with LF (CRLF accepted on reading).
- **Line 1** is the header, not KDL: `#FIG 4.0  Produced by RustFig 1.0.0`. A reader checks `#FIG 4.` and the minor number (section 12); the rest of the line is free text.
- **Lines 2 to the end** are one [KDL 2.0](https://kdl.dev) document (read by RustFig's own lenient parser, V4).
- The first node is `figure` (the figure's settings); the drawing's objects follow as top-level nodes, in drawing order.
- A writer indents children by two spaces (decided by the owner 2026-12-26: smaller files for nested groups).
- A writer emits no KDL comments (`//`, `/* */`, `/-`); a reader skips them, and they are lost on the next save. xfig's comments are `comment` nodes (section 10).
- Old files: `#FIG 3.x` and older open through the Fig 3.2 reader; a zip opens as `.figz` (section 11).
- **Compression is `.figz`** (decided by the owner 2026-12-26): a `.fig` is always plain text; the one compressed form is the packed `.figz` (section 11, entries deflated), which also carries pictures. Save never changes a file's name by itself: when a plain figure's text passes a setting ("Suggest packing figures larger than", default 1 MB, 0 = never), the message line suggests File > Save As packed. A `.fig.gz` opens (Fig 3.2 and older files); Save as Fig 3.2 may still write `.fig.gz` when asked.

## 2. Values

| Value | Written as | Notes |
|---|---|---|
| Length, coordinate | integer in **Fig units**, 1200 per inch | y grows downwards; metric figures use the same unit (1 mm = 47.244… Fig units). |
| Typed length | `(mm)12.5`, `(cm)8.6`, `(in)1`, `(pt)10` | accepted on reading everywhere a length is; converted and rounded to Fig units (half away from zero). Written only where the user entered a length in units: the figure size, margin, document size, style values. |
| Line width | number in 1/80 inch, at most one decimal (`1`, `1.5`) | xfig's unit; 0 = hairline as in xfig. Drawn as fig2dev draws whole widths (1 at half its width, 2 and more one unit thinner); between 1 and 2 at half the width, so a wider tenth never draws thinner. |
| Angle | degrees, counter-clockwise, up to two decimals | |
| Percent | integer 0–100 | level (0–200, section 6), opacity |
| Depth | integer ≥ 0, default 50 | smaller is in front; equal depths draw in file order (later on top, as xfig). |
| Color | a name (`blue`, `skyblue`) or `"#rrggbb"` | names resolve in section 5. |
| Boolean | `#true`, `#false` | |
| Text | KDL string; multi-line strings for text with line breaks; raw strings (`#"…"#`) when the text holds backslashes, as LaTeX does | a writer picks the form that needs no escapes |

Limits a reader enforces (never crash, rules.md): file size, node count, nesting depth (256), points per object, string length; values that are not finite or out of range are errors with a line number; the file is refused, nothing half-read is shown.

## 3. The figure node

```kdl
figure units=metric {
    size width=(cm)8.6 margin=(mm)2
    export scale=100
    palette "Okabe–Ito"
    colors {
        color black "#000000"
        color blue "#0072B2"
        color signal "#C1121F"
    }
    document-size (pt)10
    preamble #"""
        \usepackage{amsmath}
        """#
    style-file "paper.figstyle"
    styles {
        style curve pen=blue width=1.5
        style label family=sans size=small
    }
    guides {
        line 0 0 2400 1200
        circle 1200 1200 600
    }
    export-on-save "fig1.pdf" format=pdf
    comment "drawn for chapter 3"
}
```

| Node or property | Meaning | Default when left out |
|---|---|---|
| `units=metric\|inches` | the figure's units (rulers, typed input without a suffix) | `metric` |
| `size width= height= margin=` | each side fixed (a typed length) or automatic (left out); the margin applies to automatic sides | the node left out: both sides automatic, margin 2 mm |
| `size preset="APS single"` | the preset's name, for the UI only; width and height are still written | — |
| `export scale=` | percent, used by every export | 100 |
| `palette` | which palette the figure's colors came from, for the UI only | — |
| `colors` | the figure's named colors, in palette order (keys 1–9 follow it) | none |
| `document-size` | LaTeX document font size, for `\small` and the other relative sizes | `(pt)10` |
| `preamble` | the figure's LaTeX preamble | empty |
| `style-file` | path of a linked paper style file, relative to the figure | none |
| `styles` | the figure's styles (section 8), always the full copy | none |
| `guides` | kept guides: `line x1 y1 x2 y2`, `circle cx cy r`, `horizontal y`, `vertical x`; never exported | none |
| `export-on-save` | the export that follows every save: path, then the export's parameters (scalars as properties, objects as child nodes, lists as a child node's arguments; an empty list as `name list=#true`) | none |
| `comment` | figure comments (xfig's whole-figure comments) | none |
| `bounding-box x1 y1 x2 y2` | a fixed export box in Fig units (Fig 3.2's bounding-box comment); kept until `size` replaces it (V4 note, 2026-12-26) | none |

Gone compared with Fig 3.2: orientation, justification, paper size, magnification (now `export scale`), multiple pages, transparent color, the resolution line (the bounding-box comment became `bounding-box`).

## 4. Objects: common properties

Every drawn object is a node: geometry as positional values, attributes as properties, detail as child nodes. Properties left out take their default; a writer leaves out every property at its default (or, for an object with a style, every property that equals its style, section 8).

| Property | Values | Default |
|---|---|---|
| `pen` | color | `black` |
| `width` | line width in 1/80 inch | 1 |
| `pen-opacity` | 0–100 (added 2026-12-26) | 100 |
| `dash` | `solid`, `dashed`, `dotted`, `dash-dot`, `dash-dot-dot`, `dash-triple-dot` | `solid` |
| `dash-length` | 1/80 inch (dash length or dot gap, xfig's style value) | xfig's default for the dash kind |
| `cap` | `butt`, `round`, `square` | `butt` |
| `join` | `miter`, `round`, `bevel` | `miter` |
| `fill`, `level`, `opacity`, `pattern` | section 6 | no fill |
| `depth` | integer ≥ 0 | 50 |
| `style` | a style's name (section 8) | none |
| `sketch` | roughness 1–10; `seed=` an integer | off |
| `decoration` | `wavy`, `curly`, `zigzag`, `coil`, `hatched`; `amplitude=`, `wavelength=` lengths | none |
| `id` | integer, unique in the file; written only when something refers to the object (links, attached labels, dimensions) | none |
| `name` | the object's name (today's `rustfig-name:` comment) | none |

Arrows are child nodes of lines, open splines and arcs:

```kdl
arrow end kind=triangle filled=#true width=60 length=120 line=1
arrow start kind=stick
arrow at=0.5 kind=triangle        // an arrow along the line (0 = start, 1 = end)
```

`kind`: `stick`, `triangle`, `indented`, `pointed` and xfig's further shapes by name (`circle`, `half-circle`, `square`, `diamond`, `wye`, `bar`, `two-prong`, `crow-foot` …, the list checked against xfig's arrow table before acceptance). `width`, `length` in Fig units; `line` in 1/80 inch; defaults as xfig's.

## 5. Colors

- A name resolves in this order: the figure's `colors`, then the built-in names. A hex value `"#rrggbb"` is used as it is (a typed color the user did not name).
- **Built-in names:** xfig's 32 standard colors under their xfig names in lower case (`black`, `blue`, `green`, `cyan`, `red`, `magenta`, `yellow`, `white`, `blue4`, `blue3`, `blue2`, `ltblue`, `green4` … `pink`, `gold`, as in xfig's FORMAT3.2), and `gray25`, `gray50`, `gray75`. A figure color may reuse a built-in name; the figure's wins.
- Old files: standard colors become their names; user colors (32–543) become figure colors named `color32` … unless a comment or the user names them.
- LaTeX outputs define every used color by its name (`\definecolor{signal}{HTML}{C1121F}`); an unnamed hex gets a generated name in the export only.

## 6. Fill

| Property | Meaning |
|---|---|
| `fill` | the fill color; left out = no fill |
| `level` | 0 = white, 100 = the full color (default), 101–200 = the color mixed with black (200 = black; only from old files' shades) |
| `opacity` | 0–100, default 100; fills only |
| `pattern` | `left30`, `right30`, `crosshatch30`, `left45`, `right45`, `crosshatch45`, `bricks`, `vertical-bricks`, `horizontal`, `vertical`, `crosshatch`, `shingles-right`, `shingles-left`, `vertical-shingles-1`, `vertical-shingles-2`, `fish-scales`, `small-fish-scales`, `circles`, `hexagons`, `octagons`, `treads`, `vertical-treads` (xfig's patterns 41–62); drawn in the pen color over the fill at its level |

The pop-up offers a short list of the patterns; all 22 stay valid so old figures keep theirs. Old files: xfig's area fill becomes `level` (tints 21–40 → 95…0, shades 0–19 → 200…105; for white and black/default fills xfig's grays become `fill=black` with a level).

## 7. Object kinds

```kdl
circle 2400 1800 600                         // cx cy r
ellipse 2400 1800 900 450 angle=30           // cx cy rx ry
arc 0 0 600 -600 1200 0                      // three points on the arc, first to last
arc 0 0 600 -600 1200 0 pie=#true            // closed as a wedge
elliptic-arc 2400 1800 900 450 from=0 to=135 angle=30
box 0 0 2400 1200                            // two corners
box 0 0 2400 1200 radius=120 angle=15        // rounded, tilted about its center
polygon 1200 1200 1200 600 sides=6           // regular polygon: center, a corner; sides
polyline 0 0 1200 0 1200 600                 // x y pairs
polyline 0 0 1200 0 1200 600 closed=#true    // a polygon
spline 0 0 600 -600 1200 0 kind=smooth       // kind: smooth | through
spline 0 0 600 -600 1200 0 1800 0 kind=through closed=#true corners="1 3"
bezier {                                     // per point: x y, or x y in-x in-y out-x out-y
    p 0 0 0 0 400 -600
    p 1200 0 800 -600 1600 600
}
text 600 300 "$E_1 \\to E_2$"
picture 0 0 2400 1800 file="pictures/setup.png"
mark 600 600 kind=dot                        // dot | circle | cross; size=
group name="detector" { ... }
```

| Kind | Positional | Properties beyond section 4 |
|---|---|---|
| `circle` | cx cy r | — |
| `ellipse` | cx cy rx ry | `angle` |
| `arc` | x1 y1 x2 y2 x3 y3 | `pie`; the center and direction are computed |
| `elliptic-arc` | cx cy rx ry | `from`, `to` (parameter angles, degrees), `angle`, `pie`; see below the table (1.1, Q11) |
| `box` | x1 y1 x2 y2 | `radius` (Fig units; rounded box), `angle` (about the center) |
| `polygon` | cx cy x y | `sides` (regular polygon; stays regular when edited) |
| `polyline` | x y … (≥ 2 points) | `closed` |
| `spline` | x y … | `kind=smooth\|through`, `closed`, `corners` (indices of corner points) |
| `xfig-spline` | x y … | from old files only: `kind=approximated\|interpolated\|x`, `closed`, `shape` (one shape factor per point); drawn with xfig's math, written back unchanged to Fig 3.2 |
| `bezier` | — (child `p` nodes) | `closed` |
| `text` | x y "string" | section 9 |
| `picture` | x1 y1 x2 y2 | `file`, `flipped` |
| `mark` | x y | `kind=dot\|circle\|cross` (default dot), `size` (the whole width, Fig units), `angle` (degrees; a cross shows it); `pen`, `width`, `depth` as section 4 (a dot is filled in the pen color, a circle white) |
| `group` | — (children are the members) | `name`; `clip=#true`: the first member (a closed object) clips the others (added 2026-12-26); groups nest |
| `path` | — (child `sub` nodes, each `x y …` with `closed=` and `corners`/Bézier points as in `bezier`) | `fill-rule=even-odd\|nonzero` (default even-odd): an area with holes, made by Fill region and the boolean operations (added 2026-12-26); Save as Fig 3.2 writes its subpaths as one polygon joined to each hole by a cut of no width. A `sub` is closed unless it says `closed=#false` |

**`elliptic-arc`** (1.1, plan Q11; decided 2026-12-31). The arc is part of the ellipse with center `cx cy`, semi-axes `rx` (along the ellipse's own x axis) and `ry`, turned by `angle` (degrees, counter-clockwise on screen, as for `ellipse`). `from` and `to` are **parameter angles** in degrees, not angles measured from the center: the point at parameter p is center + R(angle)·(rx·cos p, −ry·sin p) in Fig units (y grows downwards, so a growing p turns counter-clockwise on screen, as every angle in this format). The arc runs from `from` to `to` counter-clockwise on screen; to run the other way, swap them (the arrows follow: forward at `to`). Values are taken modulo 360; `from` equal to `to` (modulo 360) is an error, as are `rx` or `ry` of 0 or less. A point clicked on the canvas gives its parameter in the ellipse's own frame (x along `angle`, y up): p = atan2(y/ry, x/rx). `pie=#true` closes the arc through the center (a wedge); arrows as for `arc`. When the radii change, the arc keeps its parameters, so it keeps the same part of the ellipse. Fig 3.2 has no elliptical arc: written for xfig it becomes an X-spline along the arc (a true Fig arc when `rx` equals `ry`); circular arcs stay `arc` (three points, as Fig 3.2 stores them).

Annotation objects keep what defines them, so they stay editable and follow what they are attached to; exports draw them from that:

| Kind | Positional | Properties | Children |
|---|---|---|---|
| `dimension` | x1 y1 x2 y2 | `offset`, `text` (`auto` = the measured length, or a string), `units`, `decimals`, `from=id`, `to=id` | arrows |
| `angle-mark` | x1 y1 x0 y0 x2 y2 (vertex in the middle) | `radius`, `text` | arrows |
| `radius-mark` | — | `of=id`, `diameter=#true`, `text` | — |
| `link` | x1 y1 … xn yn (the line as drawn, at least two points; RustFig 1.0 writes them so that a reader that ignores links can draw it) | `kind=straight\|elbow\|curved` (default straight), `from=id`, `to=id` (a top-level object; left out = a free end, the first or last point), `from-at="fx,fy"` / `to-at=` (a string: a fixed point as fractions of the object's box, 0,0 its top left corner; left out = on the outline toward the other end; added 2026-12-26), line style as section 4 | arrows. Route points kept by hand: planned |
| `brace` | x1 y1 x2 y2 (the span) | `height` (Fig units; positive: the tip or back lies to the right of the way from the first point to the second on the page; written `depth` here before 2026-12-30, which is the layer), `kind=curly\|square\|round` (default curly), `tip` (the curly tip along the span in percent, default 50) | — |
| `axes` | — | `kind=corner\|middle\|3d` (default corner: what made them), `label-size` (points, default 12), `arrows=#false` (no arrowheads), `ticks` (the tick spacing in Fig units, at least 20; left out: no ticks), `numbers=#false` (ticks without numbers) | `arrow end` (the arrowhead at every tip; left out = xfig's default), one `axis x1 y1 x2 y2 label="$x$"` per axis (start, tip; 1 to 3) |
| `plot` | x1 y1 x2 y2 | the plot's settings (today's plot comment fields, one property each) | `data` (embedded data), `curve` nodes |

RustFig 1.0 keeps a mark's, brace's or axes' definition with the object that draws it (decided 2026-12-30) and writes the node above as long as rebuilding it gives what is drawn; a drawing changed away from it (a stroke recolored inside the group, an unequal scale) is written as its circles, lines, arcs, texts and groups. The reader rebuilds the drawing: the axes' labels are LaTeX texts in the pen color. Save as Fig 3.2 always writes the drawing.

Text labels attached to an object carry `to=id` (a boxed label's group carries it too); the label keeps its offset from the middle of the labeled object's box. A `to` naming no object of the figure is read as a plain object, with a warning. Array, Fill region and Derive create ordinary objects; nothing links them afterwards.

## 8. Styles

```kdl
styles {
    style curve pen=blue width=1.5
    style curve-dashed base=curve dash=dashed
    style label family=sans size=small
}
polyline 0 0 1200 600 style=curve            // blue, 1.5
polyline 0 600 1200 0 style=curve width=2    // an override
```

- A style holds only the properties it names; `base=` takes another style's properties first (no cycles; a cycle is an error).
- An object's attribute: its own property if written, else its style's, else the default. A writer writes the properties that differ from the style; "Reset to style" removes them.
- `style-file` links a paper style file (`.figstyle`, the same KDL: a `colors`, `styles`, `preamble`, `document-size` and `size` node at the top level, with the header `#FIGSTYLE 4.0`). The figure always holds a full copy; when the file differs from the copy on opening, RustFig asks before updating.
- An object naming a style that is missing keeps the name and draws with its own properties and the defaults, with a warning.

## 9. Text

| Property | Meaning | Default |
|---|---|---|
| (positional) | x y of the anchor on the baseline, then the string | — |
| `align` | `left`, `center`, `right` | `left` |
| `angle` | degrees | 0 |
| `font` | a font text: one of the 14 PDF standard fonts by name (`"Times"`, `"Helvetica-Bold"`, …) or an installed family; xfig's 21 other PostScript fonts are read by name and kept, not offered (2026-12-27) | left out = LaTeX text |
| `fallback` | font text with a system font: the standard font (or `serif`, `sans-serif`, `monospace`, styled after the font's name; an unknown name counts as `serif`) used where that font is missing; written by the writer, left out for Times Roman | `"Times-Roman"` |
| `family` | LaTeX text: `document`, `roman`, `sans`, `mono` | `document` |
| `size` | LaTeX: `tiny` … `Huge`, or a typed size `(pt)9.5`; font text: `(pt)10` | `normalsize` / `(pt)12` |
| `bold`, `italic` | booleans | `#false` |
| `wrap` | width of wrapped text (a length) | none |
| `rigid` | the size stays when the figure is scaled | `#false` |
| `hidden` | drawn as a placeholder on the canvas, exported normally (xfig's hidden) | `#false` |
| `to` | the id of the object it labels | none |

Text color is `pen`. The text's box is not stored; it is measured when needed. A font text writes the string as it is shown; a LaTeX text writes LaTeX source. Old files: special texts become LaTeX texts; other texts become font texts with their PostScript or LaTeX font by name.

## 10. Names, ids and comments

- `name="…"` names an object (shown in the Edit dialog, searchable).
- `id=` is written only for objects something refers to, and renumbered from 1 on every save. A link whose `from` or `to` names no object of the figure is read as a plain line (with a warning).
- `comment "…"` child nodes hold xfig's object comments, one per node, in order; on the figure node they are the figure's comments.

## 11. `.figz`

- A zip file (deflated; stored entries are read; no encryption) with `figure.fig` at the root and the pictures under `pictures/`.
- `picture file=` names a path in the archive; in a plain `.fig` it is a path relative to the figure's folder (absolute paths are read but never written). Packing keeps a plain relative name (`img/a.png`) as the archive path and gives others `pictures/` and the file name, so unpacking writes each picture where the plain figure's name finds it (V5, 2026-12-26).
- Writers deflate `figure.fig` and the pictures, except PNG, JPEG and GIF, which are stored as they are; every entry has the date 1980-01-01, so the same figure packs to the same bytes. Entries no picture names are left out.
- Reader limits: 10,000 entries, a picture 256 MB unpacked, all entries 1 GB, `figure.fig` the file limit; no `..`, absolute paths or backslashes (such entries are left out with a warning), no encryption; `figure.fig` required, and `figure.fig` may hold Fig 4 or Fig 3.2.
- Save and Save As choose plain or packed; packing copies linked pictures in, unpacking writes them next to the figure.
- Fonts (decided 2026-12-27): system fonts whose license allows embedding may be packed under `fonts/` (the font file as installed, stored by its family and style name); the 14 standard fonts and the LaTeX fonts are never packed. A packed font is used only where that font is not installed, from a font list private to the figure (never installed on the system). The setting "Pack system fonts into packed figures" is **Ask** (default), **Always** or **Never**; Ask lists the fonts not yet packed when a `.figz` is saved (Pack / Don't pack, with "Remember"). Fonts that may not be embedded (OS/2 `fsType` restricted 0x0002 or bitmap-only 0x0200; "no subsetting" 0x0100 does not stop packing, which stores the whole file) are referenced only, and the save says which. A plain `.fig` never holds fonts: when it uses system fonts, the message line suggests Save As packed (Save never renames a file).
- Reader limits for fonts: 64 entries, 32 MB a font, within the totals above; a font that does not parse is left out with a warning.

## 12. Versions and unknown content

- The header's version is `4.minor`. A minor version only adds (new properties, nodes, values); it never changes a meaning.
- A reader opens any `4.x`. Properties, child nodes and top-level nodes it does not know are **kept** with their object (unknown top-level nodes as they are, in place) and written back unchanged; a newer minor version than the reader knows gives a warning naming the unknown things.
- An unknown value of a known property (`dash=wiggly`) is an error for that object: the object keeps its raw node and is not drawn; the figure opens with a warning.
- A writer writes the lowest minor version that holds what the figure uses.
- `#FIG 5` and later are refused with a message naming the version.

## 13. A complete example

```kdl
#FIG 4.0  Produced by RustFig 1.0.0
figure {
    size width=(cm)8.6
    colors {
        color blue "#0072B2"
        color vermillion "#D55E00"
    }
    styles {
        style level width=2
        style transition pen=vermillion width=1.5
    }
}
polyline 0 0 1800 0 style=level
polyline 0 -1500 1800 -1500 style=level
polyline 900 0 900 -1500 style=transition {
    arrow end kind=triangle filled=#true
}
text 2000 50 "$\\ket{g}$"
text 2000 -1450 "$\\ket{e}$"
text 1000 -750 "$\\hbar\\omega$" size=small
box -300 -1800 2600 300 radius=150 fill=blue level=10 depth=90
```

## 14. Choices (decided by the owner 2026-12-25, all as recommended)

1. **KDL 2.0** (the current KDL, `#true`, typed values `(cm)8.6`) rather than KDL 1. Decided: 2.0.
2. **Coordinates as integers in Fig units** (as decided), with typed units only where the user typed them. Decided: as written.
3. **Annotation objects stored by what defines them** (`dimension`, `link`, `brace`, `axes`, `plot`) rather than as groups of plain lines and texts. Decided: as written; Save as Fig 3.2 writes them as groups.
4. **Level beyond 100 for old shades** (101–200 = towards black) instead of converting old shades to a darker figure color. Decided: as written; the UI shows 0–100 and keeps the rest.
5. **Ids only when referenced, renumbered on save**, so files diff cleanly. Decided: as written.
6. **`.figz` inner name `figure.fig`** rather than the archive's own name. Decided: `figure.fig`.
7. **The paper style file's header `#FIGSTYLE 4.0`** and extension `.figstyle`. Decided: as written.
