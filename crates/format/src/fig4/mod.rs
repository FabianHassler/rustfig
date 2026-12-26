//! The Fig 4 format (RustFig 1.0, `docs/fig4.md`): line 1 the header, then
//! one KDL 2.0 document.

pub mod kdl;
mod names;
mod read;
mod text;
mod write;

pub use read::{read_fig4, KNOWN_MINOR};
pub use write::{write_fig4, VERSION};
