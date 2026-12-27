# fig2dev (Rust) and fig2dev 3.2.9a (C)

This program is a Rust port of fig2dev 3.2.9a: the same command line, the same options, the same output on the languages it shares with C. This page lists what it adds or does on purpose differently. The comparison is with the C sources of 3.2.9a (`fig2dev` from [mcj on SourceForge](https://sourceforge.net/projects/mcj/files/)).

Contents: [How close](#how-close) · [Languages beyond C](#languages-beyond-c) · [sld](#sld) · [Options beyond C](#options-beyond-c) · [Behavior on purpose](#behavior-on-purpose) · [Not ported](#not-ported) · [Library API beyond the program](#library-api-beyond-the-program)

## How close

- fig2dev's own test suite (`make check` of 3.2.9a, run with `FIG2DEV_SOURCES=... cargo test -p fig2dev-rs --test fig2dev_suite -- --ignored --nocapture`, see the README): 89 pass, 0 fail, 0 skipped (the install check `input.at` › `japanese.ps must exist` checks the built-in prologue: the program needs no installed i18n files).
- TeX family, plotters, EMF, Tk, pic, map: byte-identical to fig2dev on the test figures and on nearly all of xfig's roughly 2,550 sample figures. The rest differ where C's bugs are fixed (see the CHANGELOG) and where a text starts with blanks (kept, as xfig: see [Behavior on purpose](#behavior-on-purpose)).
- EPS, PDF, SVG and bitmaps: the same geometry as fig2dev. C writes PostScript and has ghostscript turn it into PDF and bitmaps; this program writes PDF itself and rasterizes with tiny-skia, so PNG, GIF, JPEG and the other bitmaps differ from ghostscript's pixels at the edges (antialiasing, font hinting). They are compared visually, not byte for byte. Smoothed bitmaps (`-S 2`, `-S 4`) smooth fill patterns too, where ghostscript draws pattern lines hard-edged at the bitmap's resolution.

## Languages beyond C

| Language | Output |
|---|---|
| `asy` | [Asymptote](https://asymptote.sourceforge.io/): a `.asy` file with the figure's objects as Asymptote paths, fills, arrowheads and labels. Splines are written as vector paths, not as polylines. |

`asy` takes these options (its language is beyond C, so each of them is):

| Language | Option | Meaning |
|---|---|---|
| `asy` | `-b` | width of a blank border around the figure (1/72 inch) |
| `asy` | `-F` | do not set font family, series and shape |
| `asy` | `-f` | default text font |
| `asy` | `-i` | directory name to prepend to included graphics files |
| `asy` | `-O` | do not quote characters special to TeX (set the text flag "TeX" for all text) |
| `asy` | `-o` | do not set the font size |
| `asy` | `-S` | how splines are written: `guide` (default), `hobby` or `exact`, see below |
| `asy` | `-T` | only use TeX fonts, even when PostScript fonts are specified |
| `asy` | `-w` | remove the suffix from included graphics files |

`-S guide|hobby|exact`:

- `guide` (default) keeps the Fig points in the file. An approximated spline is `bspline(new pair[]{...}, closed)`, the uniform cubic B-spline of the points (a helper defined once in the file). An interpolated spline, or one with mixed shape factors, is one cubic `..controls a and b..` per X-spline segment.
- `hobby`: as `guide`, but an interpolated spline is Asymptote's own `..` curve through the points (Hobby's curve, which can look rounder than xfig's; a spline with arrowheads keeps the cubics).
- `exact`: every spline is written as cubics, split until they are within 0.5 Fig units of xfig's curve. Long paths are joined from pieces (`xfigjoin`).

## sld

`-L sld` (AutoCAD slide) is ported. C pipes ghostscript's output into netpbm's `ppmtoacad`. Here the built-in rasterizer's pixels are encoded as `ppmtoacad` does with fig2dev's options (the slide header, each color mapped to the nearest of AutoCAD's 256 colors, one vector per horizontal run of equal color), so neither ghostscript nor netpbm is needed.

## Options beyond C

Apart from `asy` (above), no language takes a letter that C's driver for it does not take.

`-E` (the input encoding) is in C too; it converts with iconv there. Here [`encoding_rs`](https://crates.io/crates/encoding_rs) does it, so the charsets (UTF-8, ISO-8859-N, KOI8, CP125x, Mac, CJK, and iconv's usual spellings of their names) are the same on every platform and need no iconv.

The test `crates/fig2dev/tests/differences_doc.rs` derives the options beyond C from the drivers and the options table, compares them with C's option inventory (`crates/fig2dev/tests/c_options.rs`) and fails when an option is missing from the `asy` table above, or a row there has no option behind it. It prints the rows to paste.

## Behavior on purpose

- **Drawing order.** Objects sharing a depth come in xfig's order (arcs, compounds, ellipses, lines, splines, texts, each in file order), as xfig shows them, in every language and the same on every platform.
- **Comment lines.** All of an object's comment lines are kept (C: the first 100, `MAXCOMMENTS`), so drivers that copy comments write them all.
- **Output cannot be turned into code.** Where C copies a figure's text into a comment, a string or an attribute without care, this port writes what C meant: a carriage return, line feed or form feed in a comment is a blank (a PostScript, TeX or troff comment would end there); an embedded EPS keeps its bytes (no UTF-8 round trip); a picture name cannot end a PostScript comment or string, and is escaped in an SVG attribute; SVG comments never hold `--` and no output holds control characters XML forbids; texts in Tk (`\ $ [ "`), Perl/Tk (a backslash before the closing quote), pic (`\"`, `\e` for a backslash that would swallow the quote) and MetaPost (`& char 34 &`) cannot leave their string. Backslashes elsewhere in pic text stay, they are troff escapes. Output for ordinary figures is the same as C's.
- **Broken output of C's drivers, written as C meant it** (tests in `tests/driver_fixes.rs`; ordinary figures give C's output byte for byte):
  - Tk and Perl/Tk, splines of pre-3.2 files: the control and interpolated splines are the polyline or polygon of their flattened points (C: `;` inside the command, coordinates without a unit, the color numbers written as colors, a stipple on every closed spline, the first and last point of an open one missing, the width not divided by 15, an unclosed Perl statement); picture names: the image's name is the file's base name without the extension reduced to letters, digits and `_` when C's name (up to the first dot) is empty or not a plain word (`./a.gif`), and a file name with blanks, braces, `$`, `[` or a backslash is quoted in the script (Tcl braces or double quotes, Perl single quotes).
  - pstricks: an approximated spline's last curve starts where the one before ends (C does not halve a coordinate), a spline of three points is drawn (C crashes), a spline of two points is a straight curve, an arrowhead of a line whose last two points coincide is left out (C: `nan`), a head of width 0 gets `arrowlength=0` (C: `inf`), the option lists have no limit of 255 bytes (C exits).
  - pict2e and TikZ `-f` with a PostScript font name (`-f Helvetica`) select that font's `\usefont{T1}{phv}{m}{n}` (C: `\usefontHelvetica`); ZapfDingbats is found as well (C stops one font early; Asymptote too).
  - epic `-R`: a rotated text has as many closing braces as opening ones (C: one too many, LaTeX stops with "Too many }'s").
  - The TeX family (latex, pict2e, eepic and the others that color with `\color`): a color number of 544 or more closes the group it opened (C opens `{` and closes it only below 544, so the output did not compile; FX7).
  - A text ends at a NUL byte in the TeX family, as C's string does (the NUL was written, and TeX stopped with "invalid character"; FX7).
  - latex: dark brown (color 24) is `.5,.19,0`, the 128,48,0 of every other driver (C's `genlatex.c` writes `.17`, a typo: 48/255 is 0.188).
  - `-b` with a negative border larger than half the figure is an error in every language, "the border -b N leaves nothing of the figure" (C writes an EPS with a negative `%%BoundingBox`, and ghostscript fails on PDF and the bitmaps; FX8).
  - LaTeX: a dotted line or box with style value 0 has one dot (C: `\multiput` with a count of -2147483648), a dashed line or box with style value 0 is solid (C: a count of 0 and `\dashbox{0}`).
  - epic, tpic, PiCTeX and pic: the output of one flattened spline is limited to 2 MiB (about 100,000 points; C wrote 250 to 350 MB for a spline over 100 million Fig units wide), and epic stops splitting when its threshold is not positive (`-m` negative or NaN).
  - MetaPost: arrowheads are closed (`-- cycle`) as genps.c closes them (types 1 to 5 and 7 to 12), so `fill` works (C: "Not a cycle" from mpost for the hollow heads 9 to 14 and type 6), the half-filled heads 9 to 12 are half filled as in PostScript, and the open heads 6, 13 and 14 are drawn without a fill. The shades of the default color (-1) are shades of black (C: a negative tint). A dash scale of 0 (style value 0) gives a solid line (C: `scaled 0.00`, a dash pattern `[0 0]` that PostScript rejects).
  - Asymptote: a text's size is the Fig size times 72/80 times the magnification, as in PostScript (a 12 point text was set at 12 bp, 11% too large, and `-m` did not scale a rigid text).
  - The scene SVG writer (RustFig's export; `-L svg` is gensvg.c's output): strokes with miter joins carry `stroke-miterlimit="10"`, the limit of the PostScript output (SVG's default of 4 bevels the sharper corners).
- **Smaller bugs of C, written as C meant it** (tests in `tests/fx5.rs`; ordinary figures give C's output byte for byte unless noted):
  - Options: `-m` with 0, a negative number, NaN, infinity or more than 10,000, and `-Z` with no number, 0, a negative number or more than 10,000, are refused with "Unable to parse magnification (-m x)" / "Unable to parse dimension specification (-Z x)" and the figure keeps its size (C takes `atof` as it is: magnification 0 or `inf` and divisions by zero in pic, Tk, tpic, Asymptote and DXF).
  - Reader: an `\ooo` escape with fewer than three octal digits (`\1ab`) skips only its digits (C skips three characters after the backslash). For an editor (`Ctx::editing`) a text's depth is clamped to 0 to 999 as xfig's `fix_depth` does (as for the other objects). A file keeps at most 1,000,000 comment lines (32 MiB) in all and has at most 2,000,000 objects (more is an error); the file cap is 256 MiB (C has none; a file of comment lines took about 12 GB).
  - Arrowheads of width 0: EMF, CGM and pstricks use a head/width ratio of 0 (C divides by zero: the line vanishes or its head lands at (0,0)); ibmgl writes no head for a zero-length line (C: `PAnan,nan`; pstricks was fixed before); epic and PiCTeX arcs of radius 0 have no `acos(0/0)` (NaN).
  - EMF: a text's bytes are UTF-16 as characters, UTF-8 when valid and else ISO-8859-1 (C's non-iconv branch sign-extends each byte: ä is U+FFE4, a UTF-8 file's text is garbage); an old-style spline's comments are not written into the binary stream (C: the file is corrupt).
  - Tk and Perl/Tk: a polyline of thickness 0 draws nothing, as xfig (Tk's width 0 is a hairline); the XPM check of Perl/Tk's `drawBitmap` reads 9 bytes (C compares 9 bytes of a 6 byte buffer: never true).
  - latex and tpic: a turned ellipse is drawn as C's epic and PiCTeX drivers draw it here: a quarter turn swaps the radii, any other angle is a polygon (C ignores the angle, as for all ellipses of these two drivers).
  - tikz `-w` cuts the suffix after the last dot of the file name only (C cut at a dot in a folder name: `my.dir/pic` became `my`).
  - pict2e: a dash of a nearly vertical line, longer than 16383 units, keeps its length (C: zero, an invisible dash). pstricks `-x`, `-y` and every other option after `-t` keep the PSTricks version (C resets it with every option). Asymptote's `unitsize` for a tiny magnification is written in exponent form (it rounded to 0). MetaPost's ellipse of radius 0 has a y scale of 1 (`inf`).
  - SVG: U+FFFE and U+FFFF are left out (not characters in XML).
  - PostScript and EPS: the `/picstr` buffer of an image wider than 21,845 pixels is 65,535 bytes at most and the image procedure reads a row in pieces (C: `limitcheck`); `%%BoundingBox` does not gain a point from float noise (144.00000000000003 pt); `-pllx` and `-plly` of an embedded EPS are negated in 64 bits.
  - Scene outputs (EPS, PDF, SVG, bitmaps): an arc is drawn in its direction flag's direction (from the first to the last point; a middle point on the other side gives the long way round, as fig2dev draws it); a box (`T_BOX`) is drawn starting at its first point, as C does (a dash pattern starts there), not always at the upper left corner. (The reader turns a box that is no rectangle into a polygon, as xfig.)
  - `-K` with `-D` dropping every object gives an empty page of 100 Fig units, not the inverted bounds (a page of negative size).
  - Picture programs: a compressed picture's program (unzip, bunzip2, unxz) is stopped after 60 seconds or 256 MiB of output (C waits for it), and a name starting with `-` is given as `./-name`.
- **American spelling.** Messages are in American English, as xfig's and fig2dev's own: the GBX driver's warning says "line color" (C's `gengbx.c` says "line colour").
- **Texts.** Leading blanks of a text are kept (all but the separating one), as xfig reads them.
- **Installed fonts.** A text whose comment names an installed font (`# rustfig-font: Family Style`, written by RustFig) gets that family first in SVG's `font-family`, before its PostScript font's family (`'Andale Mono', Courier`); the drawn languages use the installed font when it is there. C reads the comment as any other.
- **No external programs.** PDF is written natively (Times, Helvetica, Courier, Symbol and ZapfDingbats as the standard 14 fonts, unembedded; the other PostScript fonts embedded as the face figbase draws them with, where C's ghostscript embeds the URW clones); the bitmaps are drawn by tiny-skia; `sld` needs no `ppmtoacad`; text comes from installed fonts with built-in fallbacks (`FIG2DEV_BUILTIN_FONTS=1` forces those).
- **PDF pictures stay vectors.** PDF output embeds the first page of a PDF picture as a Form XObject (`hayro-write`); PostScript and EPS output get it as EPS written by a PostScript device on `hayro-interpret` (C: `pdftops`), with tiling patterns, shadings of every type and masked images as PostScript's own (Level 3 where needed), as an image only when the page uses partial transparency, soft masks, blend modes or shadings with a background or a transfer function (with a message); the bitmap languages render it with `hayro`; SVG links the file. Known limits: PDFs encrypted with a user password are left out with a message (an empty password is tried); knockout groups; in PostScript output CMYK colors are converted to RGB (PDF output keeps them). JPEG pictures in PDF keep their data (`/DCTDecode`).
- **EPS pictures.** In PostScript and EPS output an EPS picture is copied in, as before. In PDF and bitmap output it is drawn by ghostscript when `gs` is on `PATH` (run without a shell, with `-dSAFER`, a time and a size limit, never on wasm), else from the preview image the file carries (bitmaps), or left out (PDF, with fig2dev's kind of message). This is the only place ghostscript is used, and it is optional.
- **Memory and time stay bounded** (tests in the library's unit tests and `tests/fuzz.rs`; ordinary figures give the same output; C has no limits and runs out of memory or time on these):
  - Bitmaps: one pixel cap (`raster::MAX_PIXELS`, 200 million; 64 million on wasm) for the size, the smoothing factor and every copy; an allocation that fails is an error message, not an abort. PNG, GIF and the others need one copy of the pixels less than before. XPM refuses images with more than 2^20 colors or a file over 256 MiB, SLD images over 65536 pixels wide or high (its coordinates are 16 bits) or a file over 256 MiB (C's `ppmtoxpm` and `ppmtoacad` write files of any size).
  - Strokes with dashes below a hundredth of a pixel along more than 200,000 dashes are drawn solid (tiny-skia drew nothing above a million).
  - PDF output writes a picture placed many times once, as one image XObject, and a JPEG as it is. PDF pictures are rendered for the bitmaps at most 2^25 pixels large, and the caches of pictures, rendered pages, text outlines and ghostscript's PDFs are bounded by bytes.
  - A PDF picture whose page makes more than 5 million drawing calls (forms that call forms hundreds of times over, to the nesting limit) or takes more than 20 seconds to count them is left out, as one the reader can't open; it never hangs (on wasm, where a panic aborts, the count can't stop the reader). PostScript and SVG made from a PDF page share one image cap (2^25 pixels), write no dash array `setdash` rejects, and print no number beyond 1e9.
  - A text of more than 100,000 characters is cut there, line breaks counted; the row scan of xfig's `ellipse_bound` for a large ellipse looks only at the rows that can hold an extreme (same result, tested against the full scan); a spline with more than 100,000 points is not converted to Béziers; a spline precision that is not positive or not a number gets the largest step.

## Not ported

`fig2ps2tex`, `pic2tpic` and `transfig` (shell scripts and a front end around fig2dev). Everything `fig2dev` itself does is ported.

## Library API beyond the program

The crates `rustfig-base` and `rustfig-export` (formerly `figbase` and `fig2dev-rs-lib`) have settings the `fig2dev` program never changes, so its output never depends on them:

- `Ctx::user_bounds`: a fixed export box (llx, lly, urx, ury in Fig units) that replaces the objects' bounds. EPS then clips to its `%%BoundingBox`; PDF, the bitmaps and SVG crop to their page.
- `Ctx::typesetter` (`scene::typeset::TextTypesetter`): typesets special texts (LaTeX) outside fig2dev and gives the page each text's box; without one the bounds are fig2dev's.
- `gendev::latex_preamble` and `gendev::LATEX_PREAMBLE_MARKER`: a figure's LaTeX preamble, saved as whole-figure comment lines `# RustFigLaTeXPreamble <line>`. The complete documents of `tikz`, `pict2e` and `pstricks` (`-P`) and `asy` use it; everywhere else the lines stay comments.
- `Ctx::keep_splines` (`Driver::keeps_splines`): splines are not flattened for a driver that writes them as paths (`asy`).
- `trans_spline::spline_to_bezier`: an X-spline as a path of cubic Béziers.
