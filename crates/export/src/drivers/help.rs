//! The help text of the drivers in this crate (`fig2dev -L lang -h`):
//! for each language, the options its driver here really acts on, with
//! fig2dev's argument names and help lines.
//
// Ported from fig2dev fig2dev.c (`help_msg`) and the drivers' sources
// (xfig license, see LICENSE-xfig).

/// One option of a driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionHelp {
    /// fig2dev's option letter.
    pub letter: char,
    /// The argument's name, empty for a flag.
    pub arg: &'static str,
    /// The help line; `\n` starts a continuation line.
    pub text: &'static str,
}

/// A driver's help section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverHelp {
    /// The section title, as fig2dev's help names the driver.
    pub title: &'static str,
    /// Whether the driver draws the grid of `-G`.
    pub grid: bool,
    pub options: &'static [OptionHelp],
}

const fn o(letter: char, arg: &'static str, text: &'static str) -> OptionHelp {
    OptionHelp { letter, arg, text }
}

const fn d(title: &'static str, options: &'static [OptionHelp]) -> DriverHelp {
    DriverHelp {
        title,
        grid: false,
        options,
    }
}

// -a (binary CGM through ralcgm) is accepted, but RustFig runs no external
// programs and always writes ASCII CGM.
const DXF: DriverHelp = d(
    "DXF",
    &[o('f', "fontfile", "load text character specs from table in file")],
);

const PDFTEX_T: DriverHelp = d(
    "PDFTEX_T",
    &[
        o('b', "width", "specify width of blank border around figure (1/72 inch)"),
        o('F', "", "do not set font family/series/shape"),
        o('f', "font", "set default font"),
        o('p', "file", "specify name of the graphics file to include"),
    ],
);

const MP: DriverHelp = d(
    "METAPOST",
    &[
        o('d', "file", "add file content as additional header"),
        o('i', "file", "include file content via \\input-command"),
        o('M', "", "multipage, make one figure for each depth"),
        o('o', "", "old mode (no latex)"),
        o('p', "number", "add the line \"prologues:=number\""),
    ],
);

const EMF: DriverHelp = d(
    "EMF",
    &[
        o(
            'l',
            "lang",
            "set compatibility level to win95, win98 or winnt, default winnt",
        ),
        o(
            'r',
            "",
            "position arrowheads for EMF viewers that use rounded arrowheads",
        ),
    ],
);

// -O is accepted, but genpict2e.c doesn't act on it.
const PICT2E: DriverHelp = d(
    "PICT2E",
    &[
        o(
            'b',
            "width",
            "specify width of blank border around figure (points, 1/72 inch)",
        ),
        o(
            'C',
            "num",
            "do not issue color commands for color num (0 = black,\n1 = blue, etc., see xfig color chooser)",
        ),
        o('F', "", "do not set font family/series/shape"),
        o('f', "font", "set default font"),
        o('i', "dir", "prepend the string \"dir\" to included graphics files"),
        o('o', "", "do not set the font size"),
        o('P', "", "pagemode, generate stand-alone LaTeX-file"),
        o('R', "num", "use LaTeX-arrows for arrow-type num"),
        o('r', "", "use LaTeX-arrows for all arrows"),
        o('T', "", "only use TeX fonts (even when PS-fonts are specified)"),
        o('v', "", "verbose mode, include comments in the output"),
        o('w', "", "remove suffix from included graphics-files"),
    ],
);

const ASY: DriverHelp = DriverHelp {
    title: "ASY",
    grid: true,
    options: &[
        o('b', "width", "specify width of blank border around figure (1/72 inch)"),
        o('F', "", "do not set font family/series/shape"),
        o('f', "font", "set default text font"),
        o('i', "dir", "prepend the string \"dir\" to included graphics files"),
        o(
            'O',
            "",
            "do not quote characters special to TeX/LaTeX\n(effectively, set the text flag \"TeX\" for all text)",
        ),
        o('o', "", "do not set the font size"),
        o(
            'S',
            "mode",
            "write splines as guide (default: the Fig points kept, B-spline or\nBezier segments through them), hobby (Hobby's curve through the points\nof interpolated splines) or exact (within 0.5 units of xfig's curve)",
        ),
        o('T', "", "only use TeX fonts (even when PS-fonts are specified)"),
        o('w', "", "remove suffix from included graphics-files"),
    ],
};

// -f is accepted, but fig2dev's help doesn't list it.
const TIKZ: DriverHelp = DriverHelp {
    title: "TIKZ",
    grid: true,
    options: &[
        o('b', "width", "specify width of blank border around figure (1/72 inch)"),
        o(
            'C',
            "num",
            "do not issue color commands for color num (0 = black,\n1 = blue, etc., see xfig color chooser)",
        ),
        o('F', "", "do not set font family/series/shape"),
        o('i', "dir", "prepend the string \"dir\" to included graphics files"),
        o(
            'O',
            "",
            "do not quote characters special to TeX/LaTeX\n(effectively, set the text flag \"TeX\" for all text)",
        ),
        o('o', "", "do not set the font size"),
        o('P', "", "pagemode, generate stand-alone LaTeX-file"),
        o('T', "", "only use TeX fonts (even when PS-fonts are specified)"),
        o('v', "", "verbose mode, include comments in the output"),
        o('W', "", "disable code that enables scaling of figure from TeX file"),
        o('w', "", "remove suffix from included graphics-files"),
    ],
};

// -M, -N and -O are listed by fig2dev's help but the driver rejects them,
// so they are left out here.
const PSTRICKS: DriverHelp = d(
    "PSTricks",
    &[
        o('f', "fontname", "set default font"),
        o('G', "dummyarg", "draw pstricks standard grid (sizes ignored)"),
        o(
            'l',
            "weight",
            "set line weight factor 0 to 2.0 (default 0.5 matches PS driver)",
        ),
        o('n', "mode", "page mode (0, 1, 2, or 3)"),
        o('P', "", "generate complete {document}; scale to fit one page"),
        o(
            'R',
            "0|1|2",
            "arrow style (default 0 = Fig, 1 = PST with Fig sizes,\n 2 = PST default, ignore Fig sizes)",
        ),
        o(
            'S',
            "scale",
            "hard scale factor, scale must be between 8 and 12 inclusively",
        ),
        o('t', "version", "set PSTricks version"),
        o('v', "", "verbose warnings and comments in output file"),
        o(
            'x',
            "marginsize",
            "add margin on left and right (default is tight bounding box)",
        ),
        o(
            'y',
            "marginsize",
            "add margin on over and under (default is tight bounding box)",
        ),
        o(
            'z',
            "0|1|2",
            "font handling (default 0=full, 1=size only, 2=none,PST default)",
        ),
    ],
);

/// The help of language `lang`'s driver in this crate, or `None` when
/// this crate doesn't write `lang` (yet). Lists only the options the
/// driver acts on; options it accepts and ignores are left out.
pub fn help(lang: &str) -> Option<&'static DriverHelp> {
    Some(match lang {
        "dxf" => &DXF,
        "emf" => &EMF,
        "mp" | "mmp" => &MP,
        "pict2e" => &PICT2E,
        "pstricks" => &PSTRICKS,
        "pdftex_t" => &PDFTEX_T,
        "asy" => &ASY,
        "tikz" => &TIKZ,
        _ => return None,
    })
}

/// One option as fig2dev's help prints it: `  -x arg      text`, the
/// continuation lines indented.
pub fn format_option(letter: char, arg: &str, text: &str) -> String {
    let head = if arg.is_empty() {
        format!("-{letter}")
    } else {
        format!("-{letter} {arg}")
    };
    let sep = if head.len() < 12 {
        " ".repeat(12 - head.len())
    } else {
        "    ".to_string()
    };
    format!("  {head}{sep}{}", text.replace('\n', "\n                "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::driver;
    use crate::Ctx;

    const LANGS: &[&str] = &[
        "asy", "dxf", "emf", "jpeg", "mmp", "mp", "pdf", "pdftex", "pdftex_t", "pict2e", "png", "pstricks", "svg",
        "tiff", "tikz",
    ];

    #[test]
    fn every_ported_driver_has_help() {
        // The scene languages' help comes from `crate::options`.
        for l in LANGS {
            let listed = driver(l).is_some() && !crate::drivers::scene::writes(l);
            assert_eq!(help(l).is_some(), listed, "{l}");
        }
    }

    #[test]
    fn the_drivers_take_the_options_they_list() {
        for l in LANGS {
            let (Some(h), Some(mut dev)) = (help(l), driver(l)) else {
                continue;
            };
            for opt in h.options {
                let arg = match (*l, opt.letter) {
                    ("asy", 'S') => "guide",
                    ("pstricks", 'S') => "10",
                    (_, 'f' | 'l' | 'p') if *l == "dxf" => "/nonexistent",
                    _ => "1",
                };
                let arg = (!opt.arg.is_empty()).then_some(arg);
                let mut ctx = Ctx::default();
                assert!(dev.option(&mut ctx, opt.letter, arg).is_ok(), "{l} -{}", opt.letter);
            }
            let mut letters: Vec<char> = h.options.iter().map(|o| o.letter).collect();
            letters.sort_unstable();
            letters.dedup();
            assert_eq!(letters.len(), h.options.len(), "{l}: duplicate letters");
        }
    }

    #[test]
    fn options_look_like_fig2devs() {
        assert_eq!(
            format_option('d', "file", "add file content"),
            "  -d file     add file content"
        );
        assert_eq!(format_option('M', "", "multipage"), "  -M          multipage");
        assert_eq!(
            format_option('g', "<x scale>x<y scale>", "a\nb"),
            "  -g <x scale>x<y scale>    a\n                b"
        );
    }
}
