# Export

File > Export (Meta+X, Ctrl+E) writes the drawing in another format. To print, use File > Print ([Print](print.md)).

## The Export panel

- **Language** (format), in three groups: Common (PDF, PNG, SVG, JPEG, TIFF), LaTeX (PDF/LaTeX, TikZ, pict2e, Asymptote) and Other (EMF, MetaPost, DXF, Fig 3.2 for xfig: [Files](files.md)). Vector formats keep vectors: PDF, SVG, the LaTeX languages, MetaPost, DXF and EMF. Bitmap formats: PNG, JPEG, TIFF.
- **Retired languages**: RustFig 1.0 no longer writes PostScript and EPS (with the combined PS/LaTeX and PS/PDF/LaTeX exports and the EPS previews), the LaTeX picture, epic, eepic, PiCTeX, textyl, tpic, the LaTeX box, CGM, Gerber, HPGL/IBM-GL, the HTML image map, PIC, METAFONT, Tk and Perl/Tk, ShapePar, GE, PSTricks, and the GIF, PCX, PPM, AutoCAD slide, XBM and XPM bitmaps. RustFig 0.9 (and fig2dev 0.9) keep writing them.
- **Asymptote** (`asy`, a RustFig addition, not in xfig's fig2dev): the figure as an Asymptote program; `asy -f pdf figure.asy` (or `-f svg`) turns it into a picture, with texts set by LaTeX as in the other TeX languages, so the TeX fonts of the Fig fonts must be installed (TeX Live's `collection-fontsrecommended`). Every object kind, arrowheads, line styles, colors, shades, tints and fill patterns are kept; the options are those of the TeX languages (border, magnification, fonts). Circles, ellipses, arcs, boxes and polygons are Asymptote's own shapes, and splines are curves; **Splines** chooses how: **guide** (the default) keeps your points in the file, an approximated spline as `bspline(new pair[]{...})` (the B-spline of its points, like xfig's it does not pass through them) and an interpolated one as one Bézier segment per point step through the points, both within about 1 % of xfig's curve; **hobby** draws interpolated splines with Asymptote's own `..` through the points (short and editable, but Hobby's curve can swing far from xfig's when the points are few or the turns sharp; a spline with arrowheads keeps the Bézier segments); **exact** follows xfig's curve within half a Fig unit with more segments.
- **Figure size** shows the size of the result in the figure's unit (inches or cm), following **Scale**.
- Below it, the panel shows the language's **export settings**, grouped by what they change (Page and size, Text, Color, Bitmaps, Kept in the file, LaTeX languages; settings of one format only under **More**). Each is named for what it changes in the result; the table below lists them all. Rows that only matter on a paper page are grayed while **Page** is **Figure size**; **Area** and **Size by** are grayed while every depth is on.
  - **Lengths** take their unit: `0`, `5mm`, `0.1in`, `4pt`, `8px` (a pixel at the bitmap's resolution; a bare number is points). **Margin** means the same on paper in PDF and in PNG.
  - **Page**: **Figure size** (the default: the PDF or SVG is as big as the figure), **The figure's paper** (its paper size, File > Page Setup), or any paper size. On a paper page, **Fit** shrinks the figure to the page if it is larger, or fills the page; **Pages** tiles a large figure over several pages.
  - **Scale**: **figure** (the figure's own magnification, the default), a percentage (`150%`), or a target width or height (`12cm w`, `8cm h`).
  - A text that does not read as its setting stays red and is not used until it does.
- **Preview** shows a small picture of the result, made again when you change the figure or a setting (not for very large figures).
- The settings are kept for each language in the settings file (`[rustfig.export_settings.<language>]`, only those that differ from the defaults; see [Preferences](preferences.md)), never in the drawing, and the language last chosen is where the panel opens next time (xfig's `exportLanguage`); **Reset to defaults** puts the language's settings back. RustFig 0.9's panel values (`[rustfig.export.<language>]`) are read once and converted.
- **Export...** asks for the file name (the figure's name with the language's extension is suggested), then writes the file. **Export with current settings** (Shift+Meta+X) repeats the last export without the panel.
- **Also export on every save** (row **On save**): when checked, every Save also rewrites the exported file, so the PDF in your document is always current. It takes effect with Export (which names the file); below the box the dialog shows the file kept up to date. Unchecking the box turns it off at once, without exporting. The setting is saved with the figure. When a figure you open names a file outside its own folder (or a name that does not fit the export language), the setting is ignored with a message, so a figure from elsewhere cannot make Save overwrite your files; check the box again to keep it. A relative name in the figure means its own folder. An export never writes over the figure itself or one of its pictures.

- **LaTeX text: typeset** (PDF, SVG and the bitmaps; the default, grayed without a TeX; **as written** draws the source): texts with the TeX flag are typeset by the installed `pdflatex` (or `lualatex`, Settings > LaTeX and fonts > LaTeX text, with its preamble), as on the canvas, and go into the file as vectors: a PDF page in PDF, paths in SVG, pixels in the bitmaps. Without a TeX the box is grayed out and the texts are written as text. The LaTeX languages (PDF+LaTeX, TikZ, …) leave the texts to your document's LaTeX and have no such box; the CAD languages write them as text. The texts are typeset together in one TeX run, so a PDF has their fonts once, and the page is as large as the typeset texts need (fig2dev's own size counts a LaTeX text with the width of its source, or not at all when it has `$` or `\`, which cut labels at the edge). A text TeX cannot typeset (an undefined macro, say) is written as its source, and the export warns with TeX's error. Each typeset text keeps its source, font, size, color, position and angle in the file (PDF: a list on the page; SVG: `data-rustfig-*` attributes on its group), so opening the PDF or SVG in RustFig gives back the LaTeX texts instead of glyph outlines, also without **Embed the figure**.
- **Embed the figure** (PDF, SVG and PNG; off at start, kept per language like the other settings): stores the figure's Fig text inside the file, so you can edit the picture you sent around. In a PDF it is an attached file `figure.fig` (PDF readers list it among the attachments); in an SVG it is a `<metadata>` element; in a PNG a compressed text chunk (`rustfig-fig`). Other programs show the file as usual and ignore the payload. **File > Open** (or dropping the file on the window) opens the embedded figure under a `.fig` name, so Save never overwrites the export. The embedded figure includes depths that are switched off and the figure's comments, so leave the option off for files you publish. Export on save keeps it.

## Exporting in the background

Export from the panel runs on a background thread, so the window stays responsive. A progress window shows a spinner and the seconds elapsed, with **Cancel**. Cancel is checked between steps: a driver that is already running finishes, but its result is discarded and no file is written. When the export is done an "Export finished" notice names the file and offers **Show in folder**. **Export with current settings** (Shift+Alt+X; xfig's ExportFile) exports again without opening the panel: next to the figure, with the panel's language and settings. The web app downloads the file at once.

## Notes

- Text uses fig2dev's font metrics; LaTeX text (the TeX flag) is typeset by TeX in the TeX languages and shown as written on the canvas.
- Pictures in the figure are embedded, linked or converted as the format allows. EPS and PostScript pictures are left out with a message (convert them to PDF).
- The same exports are available from the command line: `rustfig-cli convert in.fig out.pdf` writes the same file as this panel with its defaults, whatever you saved here; each setting is a flag (`--margin 5mm`, `--page A4`, `--resolution 600`, `--grayscale`, `--no-antialias`; TeX's errors print as warnings), and `rustfig-cli convert --help pdf` lists PDF's ([Automation](automation.md)).

Objects that share a depth are drawn in xfig's order in every export, as on the canvas: arcs, compounds, ellipses, lines, splines, then texts, each in the order of the file. (The C fig2dev leaves that order to its system's sort routine, so where objects of one depth overlap, its output can differ.)

## The export settings

<!-- settings-table: generated from crates/engine/src/export/settings.rs -->
| Setting | Flag | Values | Formats | What it does |
|---|---|---|---|---|
| Page (Page and size) | `--page` | text; default figure | pdf, svg | figure (as big as the figure), paper (the figure's paper size) or a paper size such as A4 or Letter |
| Orientation (Page and size) | `--orientation` | auto, portrait, landscape; default auto | pdf | on a paper page: auto follows the figure's setting |
| Placement (Page and size) | `--placement` | figure, center, left; default figure | pdf | on a paper page: as the figure says, centered, or at the left edge |
| Offset (Page and size) | `--offset` | two lengths x,y; default 0,0 | pdf | on a paper page: shift the figure by x,y (lengths with units) |
| Fit (Page and size) | `--fit` | none, shrink, fill; default none | pdf | on a paper page: scale as set, shrink to the page if larger, or fill the page |
| Pages (Page and size) | `--pages` | figure, one, tile; default figure | pdf | on a paper page: as the figure says, one page, or tiles over several pages |
| Overlap tiles (Page and size) | `--overlap` | on, off; default on | pdf | tiled pages overlap |
| Scale (Page and size) | `--scale` | figure, a percentage, a width or height; default figure | pdf, svg, png, jpeg, tiff, pdftex, tikz, pict2e, asy, mp, emf, dxf | figure (the figure's magnification), a percentage, or a target width or height such as 12cm w or 8cm h |
| Margin (Page and size) | `--margin` | a length; default 0 | pdf, png, jpeg, tiff, pdftex, tikz, pict2e, asy | blank margin around the figure: 0, 5mm, 0.1in, 4pt, 8px |
| Area (Page and size) | `--area` | whole, visible; default whole | pdf, svg, png, jpeg, tiff, pdftex, tikz, pict2e, asy, mp, emf, dxf | the whole figure, or only the depths that are shown |
| Size by (Page and size) | `--bounds` | area, whole; default area | pdf, svg, png, jpeg, tiff, pdftex, tikz, pict2e, asy, mp, emf, dxf | with area visible: size the result by what is exported, or by the whole figure |
| Depths (More) | `--depths` | +list or -list; default empty | pdf, svg, png, jpeg, tiff, pdftex, tikz, pict2e, asy, mp, emf, dxf | keep (+list) or drop (-list) depths, such as +10,40:50 |
| LaTeX text (Text) | `--latex-text` | typeset, as written; default typeset | pdf, svg, png, jpeg, tiff | LaTeX texts typeset by TeX, or drawn as written |
| Text style (Text) | `--text-style` | figure, size only, document; default figure | tikz, pict2e, asy | the figure's font and size, only its size, or the document's font and size |
| TeX fonts only (Text) | `--tex-fonts-only` | on, off; default off | tikz, pict2e, asy | only TeX fonts, even where the figure names standard fonts |
| Escape TeX characters (Text) | `--escape-tex` | on, off; default on | tikz, asy | quote characters special to TeX; off passes them through |
| Font size (More) | `--font-size` | 0.1 to 1000; default 0 | pdf, svg, png, jpeg, tiff, pdftex, tikz, pict2e, asy, mp, emf, dxf | every text at this size in points (0: as the figure says) |
| Default font (More) | `--default-font` | text; default empty | pdf, pdftex, pict2e, asy | the font replacing the default font |
| Background (Color) | `--background` | a color or none; default none | pdf, png, jpeg, tiff | none (transparent in PNG and TIFF, white in JPEG) or a color |
| Grayscale (Color) | `--grayscale` | on, off; default off | pdf, png, jpeg, tiff | convert all colors to gray |
| Grid (Color) | `--grid` | text; default none | pdf, png, jpeg, tiff | a light gray grid: minor[:major] with a unit, such as 0.25:1in or 5:10mm |
| Black from the document (Color) | `--black-from-document` | on, off; default off | pict2e, tikz | black lines and texts take the document's text color |
| Resolution (dpi) (Bitmaps) | `--resolution` | 10 to 2400; default 300 | png, jpeg, tiff | dots per inch |
| Antialias (Bitmaps) | `--antialias` | on, off; default on | png, jpeg, tiff | smooth edges |
| Quality (Bitmaps) | `--quality` | 1 to 100; default 90 | jpeg | JPEG quality, 1 to 100 |
| Embed the figure (Kept in the file) | `--embed-figure` | on, off; default off | pdf, svg, png | store the figure in the file, so File > Open reads it back |
| Title (Kept in the file) | `--title` | text; default empty | pdf | the document title (the figure's name when empty) |
| Standalone document (LaTeX languages) | `--standalone` | on, off; default off | pict2e, tikz | a complete LaTeX document |
| Graphics path (LaTeX languages) | `--graphics-path` | text; default empty | tikz, pict2e, asy | folder prefix for included pictures |
| Strip picture extensions (LaTeX languages) | `--strip-extension` | on, off; default off | tikz, pict2e, asy | include pictures without their file extension |
| Arrowheads (LaTeX languages) | `--arrowheads` | text; default figure | pict2e | figure (as drawn), latex (LaTeX's for all), or an arrow type number for LaTeX's on that type |
| Splines (LaTeX languages) | `--splines` | guide, hobby, exact; default guide | asy | guide (the figure's points), hobby (Hobby's curve), exact (within 0.5 units) |
| PDF version (More) | `--pdf-version` | 1 to 7; default 0 | pdf | the PDF minor version, 1 to 7 (0: the default) |
| Scalable from TeX (More) | `--tex-scaling` | on, off; default on | tikz | code that lets the TeX file scale the figure |
| Comments (More) | `--comments` | on, off; default off | pict2e, tikz | comments in the output |
| One figure per depth (More) | `--mp-multipage` | on, off; default off | mp | MetaPost: one figure for each depth |
| Without LaTeX (More) | `--mp-old-mode` | on, off; default off | mp | MetaPost: old mode, no LaTeX |
| Prologues (More) | `--mp-prologues` | 0 to 3; default -1 | mp | MetaPost: add prologues:=number (-1: none) |
| Header file (More) | `--mp-header` | text; default empty | mp | MetaPost: a file whose content becomes an additional header |
| Input file (More) | `--mp-input` | text; default empty | mp | MetaPost: a file included with \input |
| Compatibility (More) | `--emf-level` | winnt, win98, win95; default winnt | emf | EMF: the Windows version to be compatible with |
| Arrowheads for rounding viewers (More) | `--emf-round-arrows` | on, off; default off | emf | EMF: place arrowheads for viewers that draw them rounded |
| Font table (More) | `--dxf-font-table` | text; default empty | dxf | DXF: a file with text character specifications |
<!-- /settings-table -->

