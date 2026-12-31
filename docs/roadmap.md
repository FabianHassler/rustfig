# Milestones

2026-12-31 (v0.9.1: exports sized like xfig's, issue #2). 2026-12-24 (v0.9.0 released, the final release of the beta series: phase R, P10 release check green, fig2dev 0.9.24). 2026-12-23 (v0.9.0-beta.12 prepared: RV1–RV6, Q12, Q13, R1, R10, FD0–FD5, XT1, DD4–DD12; fig2dev 0.9.21). 2026-11-13 (v0.9.0-beta.11 prepared: phase Q, F11, F14, F20–F23, R8, R9). 2026-11-10 (v0.9.0-beta.10 prepared: F13, F15–F18, B16 Asymptote splines, fig2dev v0.9.14). 2026-11-03 (v0.9.0-beta.9 prepared: F9, settings fixes, American spelling, G11 help review, G12). 2026-11-03 (F9 LaTeX typeset in exports; settings applied only where changed; American spelling; G12 library figures gzipped). 2026-11-03 (v0.9.0-beta.8 prepared: speed work P6–P8, example drawings EX1; help review G11 moved to before 1.0). 2026-10-23 (D10, W10-13, W10-14 done); 2026-10-22 (W10-28, W10-2: bundled manual); 2026-10-22 (S4 done; D7 Angle Geom; D8 linked move landed; D14 smart links extended). Earlier: 2026-10-18. Current focus: **M4 (exports)**: phase W, phase A, B1, B2, B3, B6, B10, B12 and G1 done; every fig2dev language is ported except `sld` (B9); next the audit's hardening passes (B11, octal-escape text bytes first) page layout and previews (B4a/B4b) done 2026-10-18. Task-level plan: [plan.md](plan.md).

| Milestone | Content | State |
|-----------|---------|-------|
| M0 | Workspace, lints, xtask gates, layering | done |
| M1 | Geometry (X-splines, arcs, arrows), model, Fig 3.x I/O, native format | done |
| M2 | Renderer: screen, PNG, SVG, EPS, PDF; patterns; text | done |
| M3 | Engine (commands, undo, tools), egui app, control channel, MCP, CLI | done |
| M4 | Exports: LaTeX family, PostScript/print, more bitmaps | in progress (every fig2dev language done; page layout, previews, hardening left) |
| M5 | Web build verified and packaged; browser file I/O | planned |
| M6 | Libraries (open compound, join/split, chop, tangent/normal, measure modes done) | planned |
| M7 | Settings, rulers, color editor, character map | planned |
| M8 | Beta: parity ≥ 85 % | planned |

## Revision history

| Date | Note |
|------|------|
| 2026-11-03 | F9, W10-25/W10-24/W10-4 fixes, G7 import warnings, W10-51. |
| 2026-10-23 | D10 (mode options), W10-13 (background export) and W10-14 (saved versions) done. |
| 2026-10-22 | W10-28, W10-2 done: bundled searchable manual (27 topics) and the Help menu's Manual entry; every task now adds its manual topic. |
| 2026-10-22 | D5 done: measure modes (angle, length, area; `e_measure.c`). |
| 2026-10-22 | D4 done: Tangent/normal mode (`e_tangent.c`), Tangent/Norm Length; M6 edit modes now also tangent/normal. |
| 2026-10-22 | D3 done: Chop mode (`e_chop.c`), intersections in `geom/intersect.rs`; M6 edit modes now open compound, join/split and chop. |
| 2026-10-22 | D7 done: Angle Geom (latex, manhattan, mountain constraints, indicator button). |
| 2026-10-22 | D14 done: smart links for every shape kind and operation, copy with links, box-corner resize. |
| 2026-10-22 | D8 done: linked move (smart links) and the Smart Links indicator button. |
| 2026-10-21 | W16, W17 done (one mouse scheme, one layout); D1 save query. |
| 2026-10-21 | S4 done: every xfig function audited (`source-audit.md`); S4-1 to S4-7 added to phase S. |
| 2026-10-21 | DD1–DD10 (dedup with fig2dev) done; docs swept (DD9). |
| 2026-10-13 | M0–M3 landed. |
| 2026-10-14 | Phase W: W1 (layout), W2 (mouse buttons) and W3 (depth panel) landed. |
| 2026-10-14 | Phase W done (W4 Snap menu, W5 attribute panel, W6 rulers, W7 accelerators). |
| 2026-10-15 | B0: fig2dev's languages, bounds and options ported; D12 fill patterns. |
| 2026-10-16 | M4 in progress: B2 pstex/pdftex, G1 old Fig files, ported fig2dev languages exported from the app; B11 hardening added. |
| 2026-10-16 | M4: B12 done, fig2dev a program of its own; every export through it. |
| 2026-10-17 | M4: pict2e ported (B3). |
| 2026-10-18 | M4: TikZ, PSTricks, EMF, Tk/Perl-Tk ported (B1, B3, B9); suite 79 pass. |
| 2026-10-21 | M4: B15 done, PDF and EPS picture objects in exports and on the canvas. |
