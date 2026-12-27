#![allow(dead_code)]
//! The options C fig2dev 3.2.9a accepts for each language, transcribed from its sources. Shared by `c_options.rs` and `differences_doc.rs` (`#[path]`).

/// `-G` and `-L` reach every driver (fig2dev.c passes them on) and each
/// driver takes both.
pub const EVERY: &str = "GL";

/// genpdf_option (genpdf.c): -P, -z and -Y itself, then gen_ps_eps_option
/// (genps.c), without the letters retired with EPS and PostScript: -A, -B,
/// -C, -R, -T (previews and the EPS box) and -j (composite fonts).
pub const PDF: &str = "bceFfglMnNOopPxYyz";
/// genbitmaps_option (genbitmaps.c): bitmaps; -F goes to gen_ps_eps_option.
/// (-t, the GIF transparent color, is retired with GIF.)
pub const BITMAPS: &str = "bFgNqS";
/// genlatex_option (genlatex.c), which pdftex_t also uses
/// (genpstex_t_option adds -p).
pub const LATEX: &str = "abdFflv";

/// (language, letters), each kept language of `drivers[]` in drivers.h and
/// the option function of its driver. Letters C only passes to `default:`
/// (a message) are not listed; nor are the retired languages, or letters
/// retired with them (pstricks -p, pict2e -e).
pub const C_OPTIONS: &[(&str, &str)] = &[
    ("dxf", "acdflpPv"),          // gendxf_option
    ("emf", "rl"),                // genemf_option
    ("jpeg", BITMAPS),            // genbitmaps_option
    ("mp", "Modip"),              // genmp_option (others silently ignored)
    ("pdf", PDF),                 // genpdf_option
    ("pdftex", PDF),              // genpdf_option
    ("pdftex_t", "pabdFflv"),     // genpstex_t_option, genlatex_option
    ("pict2e", "bCFifoTOPRrvw"),  // genpict2e_option
    ("png", BITMAPS),             // genbitmaps_option
    ("pstricks", "fLlnPRStvxyz"), // genpstrx_option
    ("svg", "z"),                 // gensvg_option
    ("tiff", BITMAPS),            // genbitmaps_option
    ("tikz", "bCFifoTOPvWw"),     // gentikz_option
];
