//! The paper sizes of the Fig format, as fig2dev knows them (`paperdef[]`, gendev.c), in points.
//! xfig offers the same 29 sizes (`resources.c` `paper_sizes`), B10 last instead of before B9.
//
// Ported from fig2dev dev/gendev.c (xfig licence, see LICENSE-xfig).

/// Paper sizes in points (`paperdef[]`): name, width, height (portrait).
pub const PAPERDEF: &[(&str, i32, i32)] = &[
    ("Letter", 612, 792),
    ("Legal", 612, 1008),
    ("Tabloid", 792, 1224),
    ("A", 612, 792),
    ("B", 792, 1224),
    ("C", 1224, 1584),
    ("D", 1584, 2448),
    ("E", 2448, 3168),
    ("A9", 105, 148),
    ("A8", 148, 210),
    ("A7", 210, 297),
    ("A6", 297, 420),
    ("A5", 420, 595),
    ("A4", 595, 842),
    ("A3", 842, 1190),
    ("A2", 1190, 1684),
    ("A1", 1684, 2383),
    ("A0", 2383, 3370),
    ("B10", 91, 127),
    ("B9", 127, 181),
    ("B8", 181, 258),
    ("B7", 258, 363),
    ("B6", 363, 516),
    ("B5", 516, 729),
    ("B4", 729, 1032),
    ("B3", 1032, 1460),
    ("B2", 1460, 2064),
    ("B1", 2064, 2920),
    ("B0", 2920, 4127),
];
