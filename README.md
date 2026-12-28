# RustFig

**xfig for today's computers.** The classic vector drawing program, rebuilt
in Rust for macOS, Windows, Linux and the web, with its exports built in: a
modern xfig that runs natively on Windows and macOS, with no X server,
XQuartz or WSL.

**Website: <https://fabianhassler.github.io/rustfig/>** (overview, downloads,
the manual, a comparison with xfig and other programs, and the web app).

[![CI](https://github.com/FabianHassler/rustfig/actions/workflows/ci.yml/badge.svg)](https://github.com/FabianHassler/rustfig/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![Status: beta](https://img.shields.io/badge/status-beta%2C%20%E2%89%8895%25%20xfig%20parity-yellow)

![RustFig's window: a plot with LaTeX labels, LaTeX formulas typeset on the canvas, and a block diagram, in xfig's layout](docs/images/rustfig-window.png)

- **It is xfig.** The same modes, mouse buttons, panels and keys, and the
  same `.fig` files: RustFig opens every Fig version and saves Fig 3.2 that
  xfig and fig2dev read unchanged.
- **It runs everywhere.** Native on macOS, Windows and Linux, no X11, X
  server or XQuartz needed; a web build for the browser is in testing.
- **Lightning fast.** RustFig opens drawings 4 to 6 times faster than xfig
  and zooms, pans, moves and saves faster on most drawings, with smooth
  lines and text. Its fig2dev writes PDF about 9 times and PNG about 5 times
  faster than the C fig2dev ([the measurements](docs/speed-compare.md)).
- **LaTeX on the canvas.** Text with the TeX flag is typeset by your TeX installation
  and shown as it will print, formulas included; plots of functions and
  data with LaTeX labels.
- **The exports that matter today, built in.** PDF, SVG, PNG, JPEG, TIFF,
  PDF/LaTeX, TikZ, pict2e, Asymptote, MetaPost, EMF and DXF,
  through fig2dev's drivers ported to Rust. (RustFig 0.9 also writes
  PostScript, EPS and fig2dev's older languages, and has fig2dev's command line.)
- **Modern where it helps.** Native printing, undo, command search
  (⌘⇧K / Ctrl+Shift+K), F1 help everywhere, the system's keys next to
  xfig's, and automation through a JSON control channel and MCP.

**[Download RustFig](https://github.com/FabianHassler/rustfig/releases)**
for macOS, Windows or Linux, or install it with Homebrew; see
[Installation](#installation). Or **[try it in your browser](https://fabianhassler.github.io/rustfig/app/)**,
nothing to install (a preview: drawings stay in your browser until you save
them as a download, and a few exports need the desktop app). The drawing above is
[`docs/images/rustfig-window.fig`](docs/images/rustfig-window.fig).

## Installation

### Download the app

Each release on the [Releases page](https://github.com/FabianHassler/rustfig/releases)
has ready-made apps (not yet signed by Apple or Microsoft):

| System | File | How |
|--------|------|-----|
| macOS (Apple silicon) | `RustFig-VERSION-macos.dmg` | Drag RustFig to Applications. The app is not notarized by Apple yet, so the first start is refused: open System Settings > Privacy & Security and click **Open Anyway** (or run `xattr -dr com.apple.quarantine /Applications/RustFig.app` once). `.fig` files then open with a double-click. |
| Windows | `rustfig-VERSION-windows.zip` | Unpack anywhere and start `rustfig.exe`. `fig-association.reg` makes `.fig` files open in RustFig. Or with [Scoop](https://scoop.sh): `scoop install https://raw.githubusercontent.com/FabianHassler/rustfig/main/packaging/scoop/rustfig.json` |
| Linux (x86-64 and ARM64) | `.deb` or `.tar.gz` | `sudo apt install ./rustfig_VERSION_amd64.deb` (`_arm64.deb` on ARM, e.g. a Linux VM on an Apple-silicon Mac), or unpack the `.tar.gz` and run `install.sh`; both register the `.fig` file type. The `.deb` leaves the name `fig2dev` to Debian's fig2dev package: run RustFig's as `rustfig fig2dev …`. |

### Homebrew (macOS, Linux)

The tap [FabianHassler/homebrew-tap](https://github.com/FabianHassler/homebrew-tap)
builds `rustfig` and `rustfig-cli` from source; `fig2dev-rs` (fig2dev 0.9's
Rust port, maintained for bug fixes) adds a plain `fig2dev` command.

```sh
brew install fabianhassler/tap/rustfig
brew install fabianhassler/tap/fig2dev-rs    # optional: `fig2dev`
```

Update with `brew upgrade rustfig`, remove with
`brew uninstall rustfig`. Homebrew's own `fig2dev` formula (the C program)
installs the same command name as `fig2dev-rs`: keep one of them linked.

### From source (Cargo)

1. **Rust 1.92 or newer** from [rustup](https://rustup.rs) (`rustup update`
   brings an older one up to date).
2. **Linux only:** the libraries the window system needs, e.g. on
   Debian/Ubuntu:

   ```sh
   sudo apt install pkg-config libgtk-3-dev libxkbcommon-dev libwayland-dev \
     libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
   ```

   macOS and Windows need nothing extra.
3. **Install** both programs (`rustfig`, the drawing program, and
   `rustfig-cli`, the command line) straight from GitHub, the latest release:

   ```sh
   cargo install --locked --git https://github.com/FabianHassler/rustfig --tag v0.9.0 rustfig rustfig-cli
   ```

   Leave out `--tag …` for the latest `main`. RustFig is not on crates.io
   (a plain `cargo install rustfig` does not work); the `--git` line builds
   the same program.

   Or from a clone:

   ```sh
   git clone https://github.com/FabianHassler/rustfig
   cd rustfig
   cargo install --locked --path apps/rustfig
   cargo install --locked --path apps/cli
   ```

The programs go into `~/.cargo/bin` (Windows: `%USERPROFILE%\.cargo\bin`),
which rustup puts on your `PATH`. Update later by rerunning the `--git` line
with a newer `--tag` (or `--force` for `main`), or with `git pull` and the two
`--path` lines; remove with `cargo uninstall rustfig rustfig-cli`.

## Getting started

```sh
rustfig drawing.fig                         # draw
rustfig-cli convert drawing.fig drawing.pdf # convert without opening a window
rustfig-cli formats                         # list the export languages
rustfig-cli mcp                             # MCP server for AI assistants
```

**With an AI assistant:** `claude mcp add --scope user rustfig -- rustfig-cli mcp`
(Claude Code) or `codex mcp add rustfig -- rustfig-cli mcp` (Codex), then copy
[`skills/rustfig`](skills/rustfig/SKILL.md) to `~/.claude/skills/` or
`~/.codex/skills/`. Setup for Claude Desktop and Cursor, and examples (prompt → figure):
[AI assistants](https://fabianhassler.github.io/rustfig/manual/ai-assistants.html).

Tool shortcuts follow xfig: `C` circle, `E` ellipse, `L` polyline,
`P` polygon, `B` box, `I` spline, `R` arc, `T` text, `M` move, `D` delete,
`S` select. Left click adds points; double click, right click or Enter
finishes; Esc cancels. Without a three-button mouse: Option/Alt + click is the
middle button, and on macOS Ctrl + click the right one (on Linux and Windows,
left and right pressed together also give the middle button). The full manual
is in the program (Help > RustFig Manual, F1) and
[on the web](https://fabianhassler.github.io/rustfig/manual/index.html).

Fonts: RustFig draws text with the fonts installed on your system (Times,
Helvetica, Courier, Symbol, Palatino, … or their URW/TeX Gyre clones) and
falls back to built-in fonts. Help > Install TeX Gyre fonts… downloads the
metric-compatible TeX Gyre fonts from CTAN (checked by SHA-256, nothing is
bundled). `FIG2DEV_BUILTIN_FONTS=1` forces the built-in fonts.

## What RustFig can do

**0.9: the xfig-compatible line (Fig 3.2; then 0.99 and 0.999); 1.0 will bring a new file format. Overall xfig parity ≈95 %** (see [ROADMAP.md](ROADMAP.md) and the
[parity assessment](docs/target-app-parity.md)).

- Draw: circles, ellipses, approximated/interpolated/X-splines, polylines,
  polygons, boxes, rounded boxes, regular polygons, arcs, text, pictures.
- Edit (xfig's modes, no selection layer): move, copy, delete, scale, rotate,
  flip, edit attributes with live panels, update, add/move/delete points,
  glue/break/open compounds, join/split, chop, trim/split/extend, align,
  convert, open/close, arrows, tangent/normal, measure, multi-level undo.
- Settings: preferences, xfig's command line, styles with families, colors
  (picker, user colors, pick from screen).
- Files: reads Fig 1.3–3.2, writes Fig 3.2 and a native JSON format.
- Export (through fig2dev's drivers, ported to Rust): PDF, SVG, PNG, JPEG, TIFF (all 22 xfig fill patterns, arrowheads and dashes as fig2dev draws them), PDF/LaTeX, TikZ, pict2e, Asymptote, MetaPost, EMF and DXF. RustFig 1.0 retired PostScript, EPS and fig2dev's older languages; RustFig 0.9 keeps them.
- Automation: every action is a command, reachable from a JSON control
  channel, an MCP server and the command line.

## Command line

`rustfig-cli convert` writes what File > Export writes with the panel's
defaults, whatever your own settings are:

```sh
rustfig-cli convert drawing.fig drawing.pdf               # the format from the extension
rustfig-cli convert drawing.fig drawing.png --resolution 600 --margin 2mm   # export settings as flags
rustfig-cli convert drawing.fig drawing.pdf --format pdftex   # graphics and its LaTeX part (drawing.pdf_t)
rustfig-cli convert drawing.fig drawing.tikz --text-style document
rustfig-cli convert --help pdf                            # the settings a format takes
```

Formats: PDF, SVG, PNG, JPEG, TIFF, pdftex (PDF and its LaTeX part), pict2e,
TikZ, Asymptote (`asy`), MetaPost (`mp`, `mmp`), EMF and DXF.
RustFig 1.0 has no `fig2dev` command line any more, and PostScript, EPS and
fig2dev's older languages are retired: scripts and Makefiles that call
`fig2dev` keep using RustFig 0.9's or the C fig2dev.

**Pictures inside figures:** PDF pictures stay vectors in PDF output. EPS
and PostScript pictures are no longer read (no PostScript interpreter, no
ghostscript): convert them to PDF.

## Aim: xfig, kept as it is

RustFig keeps what makes xfig good: its **simplicity** and its **full
functionality**. Every xfig mode, button and option stays, and works the way
xfig users expect.

Additions must respect xfig. They fit into xfig's way of working (its modes,
its three mouse buttons, its panels) and don't change what an existing xfig
action does. Departing from xfig needs a good reason, for example printing,
which no longer works the old way on today's systems. A modern look is fine;
a different program is not.

The Fig file format stays **fully backward compatible**. RustFig reads every
Fig version xfig reads and saves Fig 3.2 that xfig and fig2dev open
unchanged. A feature RustFig adds must fit inside the format (for example in
an object's comment, with a plain Fig fallback), never extend or break it.

## Development

From the source tree without installing:
`cargo run --release -p rustfig -- drawing.fig`. `cargo xtask ci` runs the
quality gates (format, lints, tests, layering, asset and license checks, the
web build); `cargo xtask package` builds the app bundle for your system;
`cargo xtask web` builds the web version. See [Development](docs/development.md)
and [Architecture](docs/architecture.md).

## Documentation

[Architecture](docs/architecture.md) · [Development](docs/development.md) ·
[MCP](docs/mcp.md) · [Gaps](docs/gaps.md) · [Milestones](docs/roadmap.md)

## License

Code is licensed under MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`). Parts ported from xfig and fig2dev also carry the xfig license notice (`LICENSE-xfig`).
See `NOTICE` and `ASSETS.md`.
