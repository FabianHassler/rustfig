# RustFig

RustFig is a reimplementation of xfig, the classic vector drawing program
for figures in papers and documents, written in Rust. It reads and writes
xfig's Fig files (Fig 1.3 to 3.2 on reading, Fig 3.2 on writing), so old
figures open unchanged and new ones still work with xfig and fig2dev. It
looks and behaves like xfig, and runs natively on macOS, Windows and Linux.

For TeX users it exports, through drivers ported from fig2dev, to PDF, SVG,
PNG, JPEG and TIFF, the pdftex pair (graphics plus a LaTeX overlay for the
texts), pict2e, TikZ, PSTricks, Asymptote, MetaPost, EMF and DXF. Texts marked with the TeX flag are passed to LaTeX
unchanged, and can be shown typeset on the canvas. PDF and SVG files can be
opened or merged as editable objects.

## Contents

- `doc/rustfig-manual.pdf`: the user manual (built from `docs/manual/*.md`);
  also as HTML at https://fabianhassler.github.io/rustfig/manual/index.html.
- The source code: a Cargo workspace (`Cargo.toml`, `Cargo.lock`,
  `crates/`, `apps/`, `xtask/`, `assets/`); the manual's pages in
  `docs/manual/`. The full repository (plans, packaging, web build) is at
  https://github.com/FabianHassler/rustfig.
- `libraries/`: xfig's figure libraries (electronics, Feynman diagrams,
  flowcharts, UML and many more), opened from the Library mode.

## Installing

Ready-made packages for macOS, Windows and Linux, a Homebrew tap, Scoop and
winget manifests are on the project page:
https://github.com/FabianHassler/rustfig/releases

To build from this source you need Rust 1.92 or later (https://rustup.rs):

    cargo build --release --locked -p rustfig -p rustfig-cli

The programs are `target/release/rustfig` (the drawing program) and
`target/release/rustfig-cli` (conversions on the command line:
`rustfig-cli convert in.fig out.pdf`).

RustFig ships no fonts: texts use the fonts installed on the system (the
TeX Gyre fonts of a TeX installation if present), with built-in fallbacks.

## License

RustFig is free software, licensed under the MIT license or the Apache
license 2.0, at your option (`LICENSE-MIT`, `LICENSE-APACHE`). The parts
ported from xfig and fig2dev, and xfig's figure libraries, keep the xfig
license (`LICENSE-xfig`, a permissive notice). See `NOTICE` and `ASSETS.md`
for details.

## Author

Fabian Hassler. Bugs and suggestions: https://github.com/FabianHassler/rustfig/issues
