//! The drivers, one module per fig2dev `dev/gen*.c` file, and the table of
//! fig2dev's languages that this crate writes.

use crate::Driver;

pub use help::{help, DriverHelp, OptionHelp};

pub mod asy;
pub mod dxf;
pub mod emf;
pub mod help;
// Shared parts of retired drivers: the LaTeX picture driver's text and size
// helpers (pict2e, tikz, pstricks, pdftex_t; the slopes of xfig's LaTeX line
// mode) and the HP-GL spline tables (dxf).
mod ibmgl;
pub mod latex;
pub mod mp;
pub mod pict2e;
pub mod pstex;
pub mod pstricks;
pub mod scene;
pub mod svg;
pub mod tikz;

/// The driver for fig2dev language `lang` (fig2dev's name, as `-L` takes
/// it), or `None` when this crate doesn't write it (yet). PDF, SVG,
/// pdftex and the bitmaps are drawn from the scene
/// ([`scene`]).
pub fn driver(lang: &str) -> Option<Box<dyn Driver>> {
    // gensvg.c's output object by object; the scene driver still gives the
    // svg language its option help.
    if svg::writes(lang) {
        return svg::new(lang);
    }
    if scene::writes(lang) {
        return scene::new(lang);
    }
    match lang {
        "asy" => asy::new(lang),
        "dxf" => dxf::new(lang),
        "emf" => emf::new(lang),
        "mp" | "mmp" => mp::new(lang),
        "pict2e" => pict2e::new(lang),
        "pdftex_t" => pstex::new(lang),
        "pstricks" => pstricks::new(lang),
        "tikz" => tikz::new(lang),
        _ => None,
    }
}
