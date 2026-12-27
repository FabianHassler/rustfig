//! The text of fig2dev's `-h` (fig2dev.c `help_msg`), word for word.

// Ported from fig2dev fig2dev.c (xfig license, see LICENSE-xfig).

/// General options after the language list (printed for every language).
pub const GENERAL: &str = r####"  -h          print this message, fig2dev version number and exit
  -V          print fig2dev version number and exit
  -D +/-list  include or exclude depths listed
  -K          adjust bounding box according to selected depths
                      given with '-D +/-list' option
  -E enc      set the character encoding of the input file
  -G minor[:major][unit]    draw light gray grid with thin/thick lines at
                minor/major units (e.g., -G .25:1cm)
  -m mag      set magnification.  This may not be used with the -Z option
  -s size     set default font size in points
  -Z maxdim   scale the figure so that the maximum dimension (width or height)
                is maxdim inches/cm.  This may not be used with the -m option 
  -Z <width>w   append 'w' or a colon (':') to specify the width, append 'h' or
  -Z <height>h  prepend a colon to specify the height

"####;

/// Languages that get the "Vector formats" part.
pub const VECTOR_LANGS: &[&str] = &[
    "asy", "dxf", "emf", "mp", "pdf", "pdftex", "pdftex_t", "pict2e", "pstricks", "svg", "tikz",
];
/// Languages that get the "Bitmap formats" part.
pub const BITMAP_LANGS: &[&str] = &["jpeg", "png", "tiff"];

/// Heading of the vector part (without the rule above it).
pub const VECTOR_HEAD: &str = "Vector formats:\n";

/// Sections of the vector part: languages and text.
pub const VECTOR: &[(&[&str], &str)] = &[
    (
        &["asy"],
        r####"ASY Options:
  -b width    specify width of blank border around figure (1/72 inch)
  -F          do not set font family/series/shape
  -f font     set default text font
  -i dir      prepend the string "dir" to included graphics files
  -O          do not quote characters special to TeX/LaTeX
                (effectively, set the text flag "TeX" for all text)
  -o          do not set the font size
  -S mode     write splines as guide (default: the Fig points kept, B-spline or
                Bezier segments through them), hobby (Hobby's curve through the
                points of interpolated splines) or exact (within 0.5 units of
                xfig's curve)
  -T          only use TeX fonts (even when PS-fonts are specified)
  -w          remove suffix from included graphics-files
"####,
    ),
    (
        &["dxf"],
        r####"DXF Options:
  -f fontfile load text character specs from table in file
  -l pattfile load patterns for pattern fill from file
  -P          rotate figure to portrait (default is landscape)
  -p penfile  load plotter pen specs from file
"####,
    ),
    (
        &["emf"],
        r####"EMF Options:
  -l lang     set compatibility level to win95, win98 or winnt, default winnt
  -r          position arrowheads for EMF viewers that use rounded arrowheads
"####,
    ),
    (
        &["pdf", "pdftex"],
        r####"PDFTEX and PDF (if -P is not given) Options:
  -b width    specify width of blank border around figure (points, 1/72 inch)
  -F          use correct font sizes (points instead of 1/80inch)
  -f font     set default font
  -g color    set background color
  -N          convert all colors to grayscale
  -n name     set the title of the PDF output to name
"####,
    ),
    (
        &["mp"],
        r####"METAPOST Options:
  -d file     add file content as additional header
  -i file     include file content via \input-command
  -M          multipage, make one figure for each depth
  -o          old mode (no latex)
  -p number   add the line "prologues:=number"
"####,
    ),
    (
        &["pict2e"],
        r####"PICT2E Options:
  -b width    specify width of blank border around figure (points, 1/72 inch)
  -C num      do not issue color commands for color num (0 = black,
                1 = blue, etc., see xfig color chooser)
  -F          do not set font family/series/shape
  -f font     set default font
  -i dir      prepend the string "dir" to included graphics files
  -o          do not set the font size
  -O          do not quote characters special to TeX/LaTeX
                (effectively, set the text flag "TeX" for all text)
  -P          pagemode, generate stand-alone LaTeX-file
  -R num      use LaTeX-arrows for arrow-type num
  -r          use LaTeX-arrows for all arrows
  -T          only use TeX fonts (even when PS-fonts are specified)
  -v          verbose mode, include comments in the output
  -w          remove suffix from included graphics-files
"####,
    ),
    (
        &["pdf"],
        r####"PDF (if -P is given) Options:
  -b width    specify width of blank border around figure (1/72 inch)
  -c          center figure on page
  -e          put figure at left edge of page
  -F          use correct font sizes (points instead of 1/80inch)
  -f font     set default font
  -g color    set background color
  -l dummyarg landscape mode (dummy argument required after "-l")
  -M          generate multiple pages for large figure
  -N          convert all colors to grayscale
  -n name     set the title of the PDF output to name
  -O          overlap pages in multiple page mode (-M)
  -o          generate single page output
  -P          honor page size, do not crop to bounding box
  -p dummyarg portrait mode (dummy argument required after "-p")
  -x offset   shift figure left/right by offset units (1/72 inch)
  -y offset   shift figure up/down by offset units (1/72 inch)
  -z papersize    set the papersize (see man pages for available sizes)
"####,
    ),
    (
        &["pstricks"],
        r####"PSTricks Options:
  -f fontname set default font
  -G dummyarg draw pstricks standard grid (sizes ignored)
  -l weight   set line weight factor 0 to 2.0 (default 0.5 matches PS driver)
  -M          generate multiple pages for large figure
  -N          convert all colors to grayscale
  -n mode     page mode (0, 1, 2, or 3)
  -O          overlap pages in multiple page mode (-M)
  -P          generate complete {document}; scale to fit one page
  -R 0|1|2    arrow style (default 0 = Fig, 1 = PST with Fig sizes,
                 2 = PST default, ignore Fig sizes)
  -S scale    hard scale factor, scale must be between 8 and 12 inclusively
  -t version  set PSTricks version
  -v          verbose warnings and comments in output file
  -x marginsize    add margin on left and right (default is tight bounding box)
  -y marginsize    add margin on over and under (default is tight bounding box)
  -z 0|1|2    font handling (default 0=full, 1=size only, 2=none,PST default)
  -S dummyarg generate single page
"####,
    ),
    (
        &["pdftex_t"],
        r####"PDFTEX_T Options:
  -b width    specify width of blank border around figure (1/72 inch)
  -F          do not set font family, series or shape, so you can
                set it from latex
  -f font     set default font
  -p name     name of the PDF file to be overlaid
  -v          verbose mode
"####,
    ),
    (
        &["tikz"],
        r####"TIKZ Options:
  -b width    specify width of blank border around figure (1/72 inch)
  -C num      do not issue color commands for color num (0 = black,
                1 = blue, etc., see xfig color chooser)
  -F          do not set font family/series/shape
  -i dir      prepend the string "dir" to included graphics files
  -O          do not quote characters special to TeX/LaTeX
                (effectively, set the text flag "TeX" for all text)
  -o          do not set the font size
  -P          pagemode, generate stand-alone LaTeX-file
  -T          only use TeX fonts (even when PS-fonts are specified)
  -v          verbose mode, include comments in the output
  -W          disable code that enables scaling of figure from TeX file
  -w          remove suffix from included graphics-files
"####,
    ),
];

/// Sections of the bitmap part: the common options (all bitmap languages), then GIF and JPEG.
pub const BITMAP: &[(&[&str], &str)] = &[
    (
        &["jpeg", "png", "tiff"],
        r####"Options common to all bitmap formats:
  -b width    specify width of blank border around figure (pixels)
  -F          use correct font sizes (points instead of 1/80inch)
  -g color    set background color
  -N          convert all colors to grayscale
  -S smooth   specify smoothing factor (1 = none, 2 = some, 4 = more)
"####,
    ),
    (
        &["jpeg"],
        r####"JPEG Options:
  -q quality  specify image quality factor (0-100)
"####,
    ),
];
