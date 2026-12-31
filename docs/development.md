# Development

**Status:** 2026-10-26 (Homebrew formulae in the tap).

## Build and run

```sh
cargo run --release -p rustfig -- [--control 7979] [file.fig]
cargo run --release -p rustfig-cli -- convert in.fig out.pdf
cargo xtask ci        # fmt, clippy -D warnings, tests, layers, assets, licenses, wasm
UPDATE_REFERENCE=1 cargo test -p rustfig-engine --test fig2dev_reference -- --nocapture
                      # re-record the fig2dev comparison scores (needs fig2dev;
                      # set RUSTFIG_FIG2DEV if it isn't on PATH; RustFig's own fig2dev, e.g. Homebrew's rustfig --with-fig2dev link, is skipped)
cargo test --release -p rustfig-engine --test fig2dev_corpus -- --ignored --nocapture
                      # compare EPS/PDF/PNG with fig2dev on xfig's sample
                      # figures (needs fig2dev and ghostscript; RUSTFIG_GS)
RUSTFIG_CORPUS_LIST=plan/corpus-sample.txt cargo test --release -p rustfig-engine \
  --test fig2dev_corpus -- --ignored --nocapture
                      # only the figures listed in FILE (repo-relative paths,
                      # one per line, `#` starts a comment); the local sample list
                      # (plan/ is gitignored) is 150 random figures (seed 20261016)
                      # + the 150 largest
```

Every export goes through fig2dev (plan B12): the engine writes the drawing
as Fig text and runs `fig2dev::convert` (`crates/engine/src/export/`),
so a change to an export lives in the fig2dev repository (`crates/fig2dev` there: the scene writers in
`src/scene/`, the drivers in `src/drivers/`), which keeps its crates free of every RustFig crate.

If `cargo` cannot write to `~/.cargo` (sandboxed agents), set
`CARGO_HOME=$PWD/.cargo-home` (it's gitignored).

## Quality gates

`cargo xtask ci` must pass before every commit. `cargo xtask wasm` needs the
`wasm32-unknown-unknown` target. When the target is missing the check is
skipped with a warning; set `RUSTFIG_REQUIRE_WASM=1` (as CI does) to make
it fail instead.

`cargo xtask libraries` writes the libraries RustFig makes itself (`libraries/Feynman/*.fig`, plan D13) from `xtask/src/libraries.rs`: edit the generator, rerun it and commit the files (a test fails when they differ from the generator's output).

`cargo xtask source-audit` (not part of `ci`) lists every function of `old/xfig-3.2.9a/src/*.c` into `docs/source-audit.md`, keeping the status, note and task columns by file and name; run it after porting a function and set the row's status; without `old/` it skips.

GitHub Actions (plans A2, P1): `.github/workflows/ci.yml` runs `cargo xtask ci`
on Linux, Windows and macOS (matrix, fail-fast off, one rust-cache per OS). It
runs on every push to main and every pull request (the repository is public
since 2026-10-24), and by hand (`gh workflow run ci.yml`); `cargo xtask ci`
still runs locally before every commit. Linux alone installs the system packages (with
fig2dev, so the A8 reference tests run; the other runners skip them), runs the
wasm check (`RUSTFIG_REQUIRE_WASM=1`) and the perf budgets (tuned there). The
other runners set `RUSTFIG_SKIP_WASM=1`, which makes `cargo xtask ci|wasm` skip
the wasm check. `.gitattributes` checks text out with LF on every platform. `release.yml` runs on `v*` tags (or
by hand): the gates on Linux, Windows and macOS, then release builds of
`rustfig` and `rustfig-cli` attached to the GitHub release (on macOS and Linux `rustfig-cli` is a link to `rustfig`, which runs the command line when started under that name; Windows ships `rustfig-cli.exe`, as `rustfig.exe` has no console). With rustup: `rustup target add wasm32-unknown-unknown`.

Use rustup rather than Homebrew's `rust` formula: Homebrew's compiler can't
load the official wasm32 standard library, so the target can't be added to
it. On macOS, `brew install rustup` (keg-only; put
`$(brew --prefix rustup)/bin` on your `PATH`), then
`rustup default stable` and `rustup target add wasm32-unknown-unknown`.

xtask runs its cargo commands with the rustc of the toolchain that started
it, so `cargo +toolchain xtask …` stays on that toolchain.

## Packaging (P3)

`cargo xtask package` builds `rustfig` in release mode and writes `target/package/` for the host system, without code signing: macOS `RustFig.app` (icon from the app's own drawing through `rustfig --dump-icon` and `iconutil`, `Info.plist` with the `.fig` document type, a `fig2dev` symlink, the Quick Look thumbnail and preview extensions in `Contents/PlugIns`, built from `apps/quicklook`) and `RustFig-VERSION-macos.dmg` (`hdiutil`; `--app-only` stops after the app, as the Homebrew formula uses it); Linux `rustfig-VERSION-linux-ARCH.tar.gz` (ARCH x86_64 or arm64; `release.yml` builds both) (binary, `.desktop`, MIME XML for `image/x-xfig`, `rustfig.thumbnailer`, icon, `install.sh`) and `rustfig_VERSION_ARCH.deb` (needs `dpkg-deb`); Windows `rustfig-VERSION-windows.zip` (exes, `fig-association.reg`, `INSTALL.txt`). All files are generated in `xtask/src/package.rs`. Every package carries the figure libraries (`libraries/`, 16 MB) where `rustfig_engine::library::beside_program` looks: next to the program (zip, tarball), `Contents/Resources/libraries` (app), `/usr/share/rustfig/libraries` (.deb; `install.sh` copies them to `$PREFIX/share/rustfig/libraries`); the Homebrew formula installs them into `share/rustfig`. `release.yml` runs it on each OS and uploads the artifacts. `iconutil` and `hdiutil` fail inside some sandboxes. Not done: signing and notarization, an AppImage, a Windows installer.

## Web version on GitHub Pages (C5)

`cargo xtask ctan [REF]` writes the CTAN upload `target/ctan/rustfig.zip` for git revision `REF` (default `HEAD`): only what a CTAN user needs: the source that builds (workspace, assets, figure libraries, the manual's pages, licenses; no dot files, which CTAN refuses, and no planning documents), CTAN's README (`packaging/ctan/README.md`) and the manual as `doc/rustfig-manual.pdf` (pandoc and LuaLaTeX; on macOS LuaLaTeX needs to run outside a sandbox to index the system fonts; `RUSTFIG_CTAN_FONTS=main,sans,mono,fallback` picks other fonts). Upload it at https://ctan.org/upload with the licenses `mit`, `apache2` and `other-free` (xfig's notice), CTAN path `/graphics/rustfig`.

`cargo xtask web` builds the browser version with trunk into `dist/` (`--serve` serves it locally, `--public-url /PATH/` sets the address it is served from). `cargo xtask site [--out DIR] [--app DIR]` writes the project's web site (default `target/site/`): a landing page (features, downloads, a FAQ with schema.org data), the manual `docs/manual/*.md` as HTML pages (per-system blocks shown labeled), the screenshot, `sitemap.xml`, and with `--app` the web build under `app/`; static HTML and CSS, deterministic (tests in `xtask/src/site.rs`). `.github/workflows/pages.yml` runs `cargo xtask web --public-url /rustfig/app/` and `cargo xtask site --app dist` on every release tag (or by hand: `gh workflow run pages.yml`) and publishes the site at https://fabianhassler.github.io/rustfig/, the web app at https://fabianhassler.github.io/rustfig/app/ (the repository's Pages source is "GitHub Actions").

## Homebrew

The formulae live in the tap [FabianHassler/homebrew-tap](https://github.com/FabianHassler/homebrew-tap) (decided 2026-10-26; the repository's own `Formula/rustfig.rb` is gone): `rustfig` builds `rustfig` and `rustfig-cli` (stable `url` from v0.9.0-beta.5 on, `--HEAD` for main), `fig2dev-rs` builds fig2dev's `fig2dev` from its tag and conflicts with Homebrew's C `fig2dev`. Bump both when you tag a release, and the `--tag` in the README's `cargo install --git` line. Windows package managers: `packaging/scoop/rustfig.json` (installable straight from its raw URL; `checkver`/`autoupdate` for Scoop's tooling) and `packaging/winget/FabianHassler.RustFig/VERSION/` (three manifests to submit to microsoft/winget-pkgs) name the release's Windows zip and its SHA-256 (`gh release view vVERSION --json assets`); a test fails until they carry the workspace version. Release order: bump the workspace version, the README's `--tag` and both manifests' version (the hash stays the old one), tag `vVERSION` and push; once `release.yml` has published the zip, put its SHA-256 into both manifests and bump the tap's `rustfig` formula (the tag tarball's SHA-256). `.github/workflows/scoop.yml` skips while the named zip is not published and checks the install after the hash commit. RustFig is not on crates.io (decided 2026-10-28: fig2dev's crates `figbase`, `fig2dev-rs-lib` and `fig2dev-rs` are, RustFig follows near 1.0).

## Release lines (plan V1)

Two lines since 2026-12-25. The `0.9` branch is called the xfig branch: it stays compatible with xfig (Fig 3.2); its versions are the tags v0.9.0, v0.9.1, …

| Line | Branch | What goes in | Releases |
|---|---|---|---|
| 0.9, the xfig line | `0.9`, "the xfig branch" (from v0.9.0 with the manifests' hashes, `07e62d8`) | bug fixes only: Fig 3.2 stays its format, no new features | 0.9.1, 0.9.2 …, then 0.99 and 0.999 as its last releases |
| 1.0 | `main` | the redesign ([`redesign.md`](redesign.md)) and the new format ([`fig4.md`](fig4.md)) | 1.0.0 (V14) |

fig2dev has the same two branches: `0.9` from v0.9.24 (the line RustFig 0.9 uses) and `main`, which is maintenance only, as its README says; its code moves into RustFig 1.0 (V8).

**Bug reports** for both lines go to the one issue tracker on GitHub: the issue form (`.github/ISSUE_TEMPLATE/bug_report.yml`, read from `main`) asks which line (0.9 or 1.0) and the version. Triage adds a label `0.9`, `1.0` or both; feature requests are for 1.0 only. fig2dev's issues stay in its own repository.

**A bug fix:**
1. Fix it on `0.9` first (a branch off `0.9`, a test that fails before the fix), with `cargo xtask ci` and `RUSTFIG_REQUIRE_WASM=1` green; the commit names the bug, not a plan task.
2. Carry it to `main` where the code still exists: `git cherry-pick -x <commit>` (the `-x` line records where it came from); where the code changed, the same fix written anew, its message naming the 0.9 commit. Where 1.0 removed the code, nothing is carried; the 0.9 commit says so.
3. A fig2dev fix goes to fig2dev's `0.9` branch and its own patch release (v0.9.25 …); RustFig's `0.9` then moves its `rev` pin in `Cargo.toml` to that commit.
4. Release from `0.9`: bump the version on `0.9`, then the release order above (tag, manifests' hashes, tap). The tap's `rustfig` formula follows the 0.9 releases until 1.0; `--HEAD` builds `main`.

CI runs on pushes to `main` and `0.9` and on every pull request; `release.yml` on any `v*` tag; `pages.yml` builds the site from the newest tag, so a 0.9 tag rebuilds it until 1.0 is out; from 1.0 on it builds from `v1.*` tags only (V14 changes the trigger). Release-check steps 12 (fig2dev against C fig2dev) and 13 (RustFig against xfig's canvas) belong to the `0.9` line; 1.0 replaces them (V11).

## Fonts

Fonts are not committed here (the one exception is the key-symbol subset,
see `ASSETS.md`). Text uses the fonts installed on the system, found by
rustfig-base; TeX Gyre fonts from a TeX installation or from Help > Install TeX
Gyre fonts… are used too; the fallback is Ubuntu Light and Hack from the
`epaint_default_fonts` crate with synthetic bold and italic.
`FIG2DEV_BUILTIN_FONTS=1` (or `rustfig_text::set_builtin_fonts(true)`) forces
the built-in fonts: `cargo xtask ci` sets it for the tests, and the fig2dev
reference and corpus tests and `rustfig-cli perf`/`bench` set it themselves.
Everything builds and tests with no font installed.

## Driving the app

Start with `--control PORT` and send JSON lines to `127.0.0.1:PORT`:

```json
{"id":1,"method":"engine.execute","params":{"command":"shape.rectangle","params":{"x":10,"y":10,"width":1200,"height":600}}}
{"id":2,"method":"ui.screenshot","params":{"path":"/tmp/shot.png"}}
```

Methods: `engine.execute`, `engine.commands`, `ui.run`, `ui.screenshot`,
`ui.state`, `app.ping` (see `crates/ui-egui/src/control.rs`). Drive tools
with `tool.<name>` followed by `tool.event` (`press`, `move`, `release`,
`double_click`, `key`, `text`; coordinates in Fig units).

## Side-by-side check against the real xfig (W22)

`cargo xtask xfig-compare` runs the real xfig (`/opt/homebrew/Cellar/xfig/3.2.9a/bin/xfig`, default options, `HOME` in a scratch folder) headless under `Xvfb :77` and RustFig (control channel, scratch settings and recovery folders, light theme, zoom 1, Fig (0,0) at the canvas corner) through the same steps for every scenario in the table in `xtask/src/xfig_compare.rs`: each mode selected, one object drawn per drawing mode, the editing modes on a small fixture, the five menus open, the indicator panel's pop-ups. xdotool drives xfig, `xwd | xwdtopnm | pnmtopng` captures it. After each scenario both apps save the `.fig` and the object lines are compared (text height/length ignored: they depend on fonts). Output: `target/xfig-compare/index.html` (window and canvas crops side by side with a difference image, RMSE scores, worst first, the object diff, notes); the reviewed result is `docs/xfig-compare.md`.

`cargo xtask features` (R10) writes the one-feature figures `tests/features/<group>.fig` with their cell maps (`<group>.cells`) from the tables in `xtask/src/features.rs`; `cargo xtask features capture` also opens each group in the real xfig 3.2.9a (Cellar binary, headless on Xvfb over TCP, zoom 3) and C fig2dev 3.2.9a (EPS through ghostscript at the same scale), finds the two registration marks and cuts every case's cell into `tests/features/xfig/` and `tests/features/c/` (committed; `XFIG_FEATURES_FILTER=substring` for some groups). The test `crates/engine/tests/feature_figures.rs` draws each group as the canvas does and compares every cell with xfig's (aligned within 2 px, edges up to 2 px apart pass, solid patches fail); a differing cell fails unless `tests/features/accept.txt` gives the cause. Report with xfig, C and RustFig side by side: `target/features/index.html`.

Needs `Xvfb`, `xdotool`, `xwd` (XQuartz: `/opt/X11/bin`), `xwdtopnm`, `pnmtopng` (netpbm) and `magick` (ImageMagick); it skips with a message when one is missing. It is not part of `ci`. Narrow it with `XFIG_COMPARE_FILTER=draw-` or `draw-,hint-` (scenario ids contain one of the comma-separated texts), `XFIG_COMPARE_DISPLAY=:77`, `XFIG_COMPARE_PORT=8031`, `XFIG_COMPARE_OUT=dir` (parallel runs need their own display, port and output directory), `XFIG_BIN`. Run it on a machine with no other X server on that display; the RustFig window opens behind others (`--background`) and is as high as the screen allows (the report notes the clipped height).

## Performance

`rustfig-cli perf` checks budgets on a synthetic 50 000-path document;
`rustfig-cli bench FILE` times one file. Run them before and after renderer,
format or geometry changes, on an idle machine.

## Revision history
| Date | Note |
|---|---|
| 2026-10-13 | First version. |
| 2026-10-16 | B12: exports through fig2dev; `RUSTFIG_CORPUS_LIST`. |
| 2026-10-23 | Homebrew formula. |
| 2026-10-26 | Formulae moved to FabianHassler/homebrew-tap (rustfig, fig2dev-rs). |
| 2026-10-24 | P3: `cargo xtask package`. |
| 2026-10-24 | W22: `cargo xtask xfig-compare`. |
| 2026-10-25 | W22 round 2: `XFIG_COMPARE_FILTER` takes comma-separated substrings; second fixture, `Key`, `Dlg`, `Item`, `Drag` steps. |
| 2026-11-01 | W22 round 3: `Hold`, `Scroll`, `Hint` steps, two more fixtures, `XFIG_COMPARE_OUT`. |
