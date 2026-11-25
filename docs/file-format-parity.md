# File format parity checklist

**Status:** 2026-11-01 (G10: compressed figures); 2026-10-31 (G5, G7: PDF and SVG import); 2026-10-21 (B15: PDF/EPS pictures); 2026-10-21 (DD9 sweep); 2026-10-20 (DD3: one reader, fig2dev's, for Fig 1.3–3.2); 2026-10-18 (B9: EMF, Tk; G1: Fig 1.3–2.1; B2: pstex/pdftex; B3: pict2e; B1: tikz; B3: PSTricks; ported languages exported from the app; B12: every export through fig2dev).

| Format | Read | Write | Notes |
|---|---|---|---|
| 2026-10-21 | DD9: sweep after the dedup series (reader, bounds and exports all through fig2dev). |
| 2026-10-18 | EMF, Tk/Perl-Tk ported (B9); TikZ, PSTricks rows updated. |
| Fig 3.2 | ✅ | ✅ | read by fig2dev's reader in editing mode (`Ctx::editing`, DD3), which reads as xfig's `f_read.c` does and keeps the figure as written: no arc re-fitting, open polygons, distorted boxes, fill of 2-point polylines and radius-0 ellipses stay. Where xfig changes things too: a figure comment before the resolution line is kept (`f_read.c` 531), objects come in xfig's list order (arcs, compounds, ellipses, lines, splines, texts), consecutive duplicate points are dropped (`f_read.c` 1099), boxes of fewer than 5 points and polygons of fewer than 3 are deleted with a message (1114), ellipse and text angles become 0 to 2π (`fix_angle`, 913/1418), depth is clamped and black/default fills lose their tints (`fix_depth`, `fix_fillstyle`), an invalid font or justification becomes the default (1430, 1520), a lone backslash in a text is dropped (1510), a NUL ends its line (`fgets`); header without the centering line (centered, as xfig); all object types, user colors, comments, pictures, resolution scaling, UTF-8 and Latin-1 text, octal escapes. E15's export-on-save setting is kept as a `# RustFigExportOnSave` whole-figure comment (ignored by xfig/fig2dev) and restored as `Document::export_on_save` |
| Fig 3.1, 3.0 | ✅ | — | old splines converted to X-splines (shape ±1, interpolated splines' Bézier controls dropped), as xfig converts them (decided 2026-11-01: xfig's way, not fig2dev's exact B-splines); fig2dev's reader (DD3) |
| Fig 2.1 and older | ✅ | — | Fig 1.3–2.1 through fig2dev's reader like every other version (G1, DD3); the reader's repairs shown as warnings |
| Compressed Fig (`.fig.gz`, `.fig.Z`, `.fig.z`, `.fig.bz2`, `.fig.xz`) | ✅ | ✅ | G10: xfig reads these through `gunzip`, `uncompress`, `bunzip2`, `unxz` (`f_picobj.c` `open_stream`) and finds `name.fig.gz` for a missing `name.fig`; it never saves them. RustFig decodes by magic bytes in `rustfig-format` (`compress.rs`, pure Rust: flate2, `bzip2` with libbz2-rs-sys, lzma-rust2, own LZW for `compress`), capped at 256 MB, and saves by the file name's suffix (`.z` writes `compress` format); recovery files stay plain |
| RustFig native (`.rustfig`, JSON) | ✅ | ✅ | versioned envelope |
| PDF | — | ✅ | vector with true curves (ellipses, arcs, rounded boxes), standard-14 fonts for Times, Helvetica, Courier, Symbol and ZapfDingbats, the other PostScript fonts embedded as the face drawn (subset), images with alpha; `-P`/`-z` page mode (paper, orientation, centering, multi-page), `-Y` version |
| PostScript (`ps`) | — | ✅ | DSC pages as genps: `-z` paper table, `-l`/`-p`, `-c`/`-e`, `-x`/`-y`, `-M`/`-o`/`-O`; geometry equals fig2dev's under ghostscript |
| SVG | — | ✅ | vector with true curves, patterns via clip paths, embedded PNG images; Symbol/ZapfDingbats text as Unicode, special-text `tspan`s and `-z` paper size as gensvg (pass 17) |
| EPS | — | ✅ | Level 2, true curves, ISO-Latin-1 fonts |
| PNG | — | ✅ | any resolution up to 20 000 px edge |
| EPS and PDF together (xfig's pspdf) | — | ✅ | two files, NAME.eps and NAME.pdf |
| LaTeX box (fig2dev `box`) | — | ✅ | ported from `genbox.c`; fig2dev's bounds |
| fig2dev options (`file.export` `options`, CLI `--option`) | — | 🟡 | ported: depths `-D`/`-K`, `-m`, `-Z`, `-s`, border `-b`, background `-g` (X11 names), grayscale `-N`, title `-n`, font `-f`, `-F`; page layout (B4a), previews `-A`/`-T`/`-C` and bounding box `-B`/`-R` (B4b); bitmap options as fig2dev (B6); grid `-G` for PostScript, PDF, pstex and the bitmaps (audit pass 13) |
| PostScript (print) | — | ❌ | gap #3 |
| standalone `fig2dev` (`fig2dev:apps/fig2dev`) | — | 🟡 | fig2dev 3.2.9a's command line, messages and exit codes, input from files or stdin with `-E` encodings (UTF-8, ISO-8859-1/-2 and, through `encoding_rs`, KOI8, CP125x, ISO-8859-N, Mac, CJK; as iconv for the TeX family); writes the ported languages, the others fail naming their task (B10); one reader for every language; fig2dev's suite: 82 pass, 6 fail (`epsi` and two embedded-PostScript bitmap tests that need a PostScript interpreter, the `/MediaBox` helper program, a version-2 font size, the KOI8-R case whose `iconv KOI8R` macOS lacks), 6 need unported languages |
| ported fig2dev languages from the app | — | ✅ | every language a ported driver provides exports from the engine, the export dialog and `rustfig-cli` (availability checked at run time) |
| pstex/pdftex (and xfig's pspdftex pair) | — | ✅ | ported from `genpstex.c` (B2): the `_t` file byte-identical to fig2dev on a test figure; EPS/PDF without special texts, fig2dev's bounding box; the app writes xfig's file pairs |
| pict2e | — | ✅ | ported from `genpict2e.c` (B3): byte-identical to fig2dev 3.2.9a on the fixtures, the suite's figures and 285 of 300 sample figures (the rest: `\ooo`-escaped bytes in texts come out as UTF-8); `-p` converts PNG/JPEG/PNM/TIFF pictures to EPS in-process (no `bmeps`; stderr differs from fig2dev, which warns without bmeps) |
| TikZ | — | ✅ | ported from `gentikz.c` (B1): byte-identical to fig2dev 3.2.9a on the fixtures, the suite's figures and 285 of 300 sample figures (the rest: `\ooo`-escaped bytes in text) |
| PSTricks | — | ✅ | ported from `genpstricks.c` (B3): byte-identical to fig2dev 3.2.9a on the fixtures, the suite's figures and 285 of 300 sample figures (the rest: `\ooo`-escaped bytes in texts come out as UTF-8); `-p` converts PNG/JPEG/PNM/TIFF pictures to EPS in-process (no `bmeps`; stderr differs from fig2dev, which warns without bmeps) |
| GIF/JPEG/TIFF/PPM/PCX/XBM/XPM | — | ✅ | from RustFig's renderer (B6): sizes and options `-S`, `-q`, `-t`, `-b`, `-g`, `-N` as fig2dev (messages and exit codes too); checked against RustFig's PNG; PNG opaque white, XBM dithered as `pgmtopbm`, PCX laid out as `ppmtopcx` (palette order differs) |
| Gerber, shape | — | ✅ | ported from fig2dev (B9): byte-identical to fig2dev 3.2.9a on 2,549/2,552 (Gerber) and 2,551/2,552 (shape) of xfig's samples, with fig2dev's depth order |
| EPS/PS/PDF text beyond Latin-1 | — | ✅ | EPS/PS: Xfig-UTF8-H CMap and `composefont` as genps (2026-10-18); PDF: Type 3 fonts from RustFig's outlines with ToUnicode; `-j` composite fonts (Japanese, Korean; PS/EPS) since fig2dev v0.9.6; the PostScript fonts outside the standard 14 embedded as the face the canvas draws (FD1, 2026-11-25) |
| LaTeX picture (`latex`), PiCTeX, TeXtyl | — | ✅ | ported from fig2dev (B9): identical to fig2dev 3.2.9a on ≈7,590 of 7,701 runs (2,552 samples × 3 option sets); the rest differ in Latin-1 text (written as UTF-8) and one ellipse bound |
| CGM, HPGL (`ibmgl`), DXF | — | ✅ | ported from fig2dev (B9): identical to fig2dev 3.2.9a on 1,231 of 1,254 runs (tests/data, every 25th library figure, several option sets); the rest differ in escaped high bytes in text and fig2dev's out-of-bounds reads; `-a` (ralcgm) not run |
| MetaPost (`mp`, `mmp`), METAFONT, ge, image map | — | ✅ | ported from fig2dev (B9): mf and map identical to fig2dev 3.2.9a on all 342 runs each, mp on 672/684, pictex and gbx on all runs (with `SOURCE_DATE_EPOCH`; without it their dates are UTC, fig2dev's local time), ge on all runs without user colors; the rest are escaped high bytes in text and pre-3.2 interpolated splines. ge's user colors are written as black, where fig2dev reads past its `GE_COLORS` table and prints whatever follows it |
| EMF | — | ✅ | ported from fig2dev (B9, 2026-10-18): texts, PNG pictures, all shapes; byte-identical to fig2dev (texts as the input's bytes) except CJK-locale iconv fonts |
| Tk, Perl-Tk | — | ✅ | ported from fig2dev (B9), byte-identical on the sample (texts as the input's bytes; one figure differs by stack garbage in C) |
| Pictures in exports | ✅ | — | `fig2dev/util/readpics`: .gz/.Z, XBM, XPM, PCX with fig2dev's messages; EPS pictures embedded in EPS as genps does; no frame around pictures and transparent pixels stay transparent in EPS (pass 9); PDF pictures: vector in PDF (Form XObject, CMYK kept) and EPS/PS (`pdfps`: tiling patterns, every shading type and binary masks too, FD2), rendered in bitmaps and on the canvas, linked in SVG; EPS pictures in PDF/bitmaps/canvas through optional ghostscript (preview or left out without it); JPEG keeps its data in PDF (B15) |
| epic, eepic, eepicemu, tpic, pic | — | ✅ | ported from fig2dev (B9): identical to fig2dev 3.2.9a on ≈99% of runs (every sample, several option sets); the rest differ in Latin-1 text, one ellipse bound, ±1 point in some closed X-splines |
| Picture import PNG/JPEG/GIF/BMP/TIFF/PNM | ✅ | — | |
| Picture import EPS/PDF/XPM/XBM/PCX | ❌ | — | gap #14 |
| PDF page as editable Fig objects (Open/Merge, RustFig addition) | ✅ 2026-10-31 | `import::pdf`, `crates/engine/tests/pdf_import.rs` | G5 |
| SVG / SVGZ as editable Fig objects (Open/Merge, RustFig addition) | ✅ 2026-10-31 | `import::svg` (usvg), `crates/engine/tests/svg_import.rs` | G7 |

Fuzzing: `crates/format/tests/prop_format.rs`, `crates/engine/tests/import_fuzz.rs`.

## Revision history
| Date | Note |
|---|---|
| 2026-10-13 | First checklist. |
| 2026-10-14 | xfig's language list; LaTeX box and pspdf. |
| 2026-10-15 | Bitmap languages (B6). |
| 2026-10-15 | Standalone fig2dev (B10). |
| 2026-10-15 | fig2dev's options. |
| 2026-10-16 | Fig 1.3–2.1 read (G1); pstex/pdftex (B2); ported languages exported from the app; pictures in exports. |
| 2026-10-16 | B12: every export through fig2dev's `convert`; suite 62 pass. |
| 2026-10-17 | pict2e (B3), byte-identical to fig2dev on 285 of 300 sample figures; suite 73 pass. |
| 2026-10-17 | tikz (B1), byte-identical to fig2dev on 285 of 300 sample figures. |
| 2026-10-17 | PSTricks (B3), byte-identical to fig2dev on 285 of 300 sample figures. |
| 2026-10-20 | DD3: one reader, fig2dev's, for Fig 1.3–3.2; its repairs listed. |
| 2026-10-21 | B15: PDF and EPS picture objects (row "Pictures in exports"). |
| 2026-10-23 | E16: PDF, SVG and PNG exports can carry the Fig text (PDF embedded file, SVG metadata, PNG iTXt); File > Open reads it back. |
| 2026-10-21 | E15: export-on-save setting round-trips through Fig comments and native JSON. |
| 2026-10-31 | G5: PDF pages open and merge as editable Fig objects (row "PDF page as editable Fig objects"). |
| 2026-10-31 | G7: SVG and SVGZ files open and merge as editable Fig objects (row "SVG / SVGZ as editable Fig objects"). |
| 2026-11-01 | G10: compressed Fig files (.gz, .Z, .z, .bz2, .xz) open, merge and save. |
