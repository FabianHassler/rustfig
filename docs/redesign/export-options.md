# Export settings for 1.0 (V26; proposal 2026-12-27, accepted by the owner the same day)

Accepted. Step 1 is built (2026-12-27): `crates/engine/src/export/settings.rs`; PSTricks, retired with V9, left out of the table.

## The problem

Export options today are fig2dev's option letters, kept for compatibility: `-b` is a border in points for PDF and in pixels for the bitmaps; `-F` means "use correct font sizes" in PDF and "do not set the font family" in pict2e; "Fit to Page", "Page mode" and "Offset" are separate rows that each say something about the page; `-S` is smoothing for bitmaps and the spline style for Asymptote. Four places describe them separately: the export panel (`export_panel.rs` rows, `dialogs.rs`), `rustfig-cli convert`'s flags and usage text, the MCP schema of `file.export`, and the manual. They have drifted before.

## The idea

One table describes every export setting, and everything else is generated from it. A setting is named for **what it changes in the result**, not for the fig2dev letter that happens to implement it.

```rust
pub struct Setting {
    pub key: &'static str,        // "margin": the MCP key and the settings-file key
    pub label: &'static str,      // "Margin": the panel label (and its F1 topic anchor)
    pub kind: Kind,               // Length, Percent, Choice(&[...]), Color, Flag, Depths, Dpi, Text
    pub default: Value,
    pub formats: Formats,         // the formats it applies to (a set, e.g. PDF | BITMAPS | TEX)
    pub group: Group,             // Page, Text, Color, Bitmap, LaTeX, Format-specific
    pub help: &'static str,       // one line: panel tooltip, `--help`, MCP description, manual row
    pub fig2dev: Option<char>,    // the fig2dev letter it came from, for the `fig2dev` command line
    pub apply: fn(&Value, &mut DriverArgs),  // how it reaches the driver
}
pub const EXPORT_SETTINGS: &[Setting] = &[ ... ];
```

Generated from the table:

- **Export panel**: rows in table order, grouped, shown only for formats that use them, with the widget the kind gives (unit-aware length field, color button, choice menu). The panel stops listing rows by hand.
- **`rustfig-cli convert`**: one `--key` flag per setting (`--margin 5mm`, `--background none`, `--page a4`). `convert --help` lists them by group, and `convert --help pdf` lists only PDF's.
- **MCP**: the `file.export` params schema and `file.export_formats`, which lists each format's settings with type, range, default and help instead of fig2dev letters.
- **Manual**: the Export topic's settings table. A test fails when the manual and the table disagree.
- **`fig2dev` command line**: retired (2026-12-27); `rustfig-cli convert` takes the settings by name.

## The settings

Grouped by what they change. Formats are given as **P** (PDF), **S** (SVG), **B** (PNG, JPEG, TIFF), **T** (the TeX languages: PDF/LaTeX, TikZ, PSTricks, pict2e, Asymptote) and **O** (MetaPost, EMF, DXF).

### Page and size
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `page` | **figure** (as big as the figure, the default) · a paper size (A4, Letter, … , 16:9 slide, 4:3 slide, custom W×H) | P, S | `-P`, `-z`, Page mode |
| `orientation` | auto (follows the figure's shape) · portrait · landscape | P, S when `page` is a paper size | `-l`, `-p` |
| `placement` | center · top left, plus `offset` (a length pair) | P, S when `page` is a paper size | `-c`, `-e`, `-x`, `-y` |
| `fit` | **none** (scale as set) · shrink to page · fill page | P, S when `page` is a paper size | Fit to Page |
| `pages` | **one** · tile (with `overlap`) | P when `page` is a paper size | `-M`, `-o`, `-O` |
| `scale` | **100 %**, or a target width or height (`12cm w`, `8cm h`) | all | `-m`, `-Z`, magnification |
| `margin` | a length with its unit: `0`, `5mm`, `0.1in`, `4pt`, `8px` | P, S, B, T | `-b` (points or pixels depending on format) |
| `area` | **whole figure** · visible depths only, plus `bounds`: whole figure or visible depths | all | `-D`, `-K`, the Depths row |

`margin` becomes one setting in every format. A length is converted to pixels at the bitmap's resolution, so `5mm` means the same on paper in PDF and in PNG.

### Text
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `latex_text` | **typeset** by TeX · as written | P, S, B | Typeset with TeX |
| `text_style` | **figure** (font, size) · size only · document's | T | `-F`, `-o`, PSTricks `-z` |
| `tex_fonts_only` | off · on | T | `-T` |
| `escape_tex` | **on** · off (pass special characters through) | T | `-O` |
| `font_size` | default text size in points | all | `-s` (advanced) |

Fonts are always embedded in PDF, so no setting is needed for that.

### Color
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `background` | **none** (transparent in PNG and TIFF, white in JPEG) · a color | P, S, B | `-g` |
| `grayscale` | off · on | P, B, PSTricks | `-N` |
| `grid` | none · minor[:major] with unit | P, B | `-G` |
| `black_from_document` | off · on (black lines take the document's text color) | pict2e, PDF/LaTeX | `-C 0` |

### Bitmaps
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `resolution` | dpi, default **300** | B | dpi (RustFig's own; fig2dev's 80 dpi as a choice) |
| `antialias` | **on** · off | B | `-S 1/2/4` (on is 4) |
| `quality` | 1–100, default 90 | JPEG | `-q` |

### Kept in the file
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `embed_figure` | off · on | P, S, PNG | Embed the figure |
| `title` | the figure's name by default | P, S | `-n` |

### LaTeX languages
| Setting | Values | Formats | Replaces |
|---|---|---|---|
| `standalone` | off · on (a complete LaTeX document) | pict2e, PSTricks | `-P` |
| `graphics_path` | folder prefix for included pictures, plus `strip_extension` | pict2e, TikZ, PDF/LaTeX | `-i`, `-w` |
| `arrowheads` | **figure's** · LaTeX's (for all or one arrow type) | pict2e, PSTricks | `-r`, `-R` |
| `splines` | guide · hobby · exact | Asymptote | Asymptote `-S` |

### Format-specific, under "More" in the panel
- **PSTricks**: line weight (`-l`), hard scale (`-S`), PSTricks version (`-t`), page mode (`-n`).
- **MetaPost**: multipage per depth (`-M`), old mode (`-o`), prologues (`-p`), header and input files (`-d`, `-i`).
- **EMF**: compatibility level (`-l`), arrowheads for rounding viewers (`-r`).
- **DXF**: font, pattern and pen tables (`-f`, `-l`, `-p`), portrait (`-P`).
- **PDF**: version (`-Y`).

These keep their meaning and just get names.

## Presets

No built-in presets such as "screen", "print" or "presentation". Each format already remembers its own settings, so they would add little:
- "screen" is PNG or SVG;
- "print" is PDF at figure size;
- "slides" is a PDF page of 16:9 with `fit`;
- "paper" is PDF/LaTeX.

What helps instead are **saved settings sets** that the user names ("Thesis", "Beamer"), offered at the top of the panel and usable from the CLI (`--settings Thesis`). They come later, and only if the per-format memory proves too little.

## Where the values live

- The **figure** keeps what xfig keeps in it: paper size, orientation, magnification and multiple pages (Fig 4: one `page` node).
- The rest stays where it is now: **per format in the settings file** (`[rustfig.export.<format>]`, new keys). The old keys are read once and converted.
- The CLI reads neither (as now): only the file and the command line count.

## Defaults that change

| | now | proposed |
|---|---|---|
| bitmap resolution | 150 dpi | 300 dpi |
| background in TIFF | white (PNG is already transparent) | transparent (none), as PNG |
| margin | 0 points or pixels | 0, but as a length |
| PDF page | figure-sized | figure-sized (unchanged) |

## Steps (after the decision)

1. Add the table and its types in the engine (`export_settings.rs`), with `apply` per setting to the drivers' `DriverOptions`, and tests that every fig2dev option of a kept format maps to a setting or is marked fig2dev-only.
2. Generate the export panel from the table. The rows written by hand go.
3. Generate `rustfig-cli convert`'s flags and help from the table, keeping the old flags as hidden aliases for one release.
4. Generate the MCP schema and `file.export_formats` from the table.
5. Generate the manual table, with a test that it matches.
6. Convert the old settings-file keys and figure page fields.

About 12 hours; `docs/plan.md` V26.

## Decisions (owner, 2026-12-27)

1. The approach: one table, settings named for the result. fig2dev's letters go with its retired command line.
2. Defaults: bitmaps at 300 dpi; TIFF transparent like PNG.
3. Saved settings sets: later, only if asked for.
4. MCP `file.export`: names only (no fig2dev letters).
