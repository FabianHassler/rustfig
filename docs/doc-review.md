# Documentation review before 1.0 (R4)

2026-12-24. Every task that landed after G11 (2026-11-03, commit b23c0bb; listed from `git log b23c0bb..`) checked against its manual topic, the F1 help (the same topics), `docs/mcp.md`, the bundled skill (`skills/rustfig/SKILL.md`), the README, the website (`cargo xtask site`), the ROADMAP numbers and the fig2dev README and CHANGELOG. The program checks are release-check steps 6, 7 and 9 (`xtask/src/release_docs.rs`); all three pass.

## Fixes made

- ROADMAP: status date, commands (280 engine + 49 UI), modes (48), tests (1,436), perf (50k paths: 53 ms / 0.4 ms / 16 ms / 1.0 ms), "PostScript without page layout yet" removed, the parity table taken over from `docs/target-app-parity.md` (it still showed the scores of October: Text 55 %, Printing 10 %, "zoom box missing").
- README and website: "PDF up to 18 times faster" had no measurement behind it; measured again on the 300 figures of the corpus sample (PDF 8.9×, PNG 5.5×, SVG 1.0×, in `docs/speed-compare.md`), now "about 9 times and PNG about 5 times". fig2dev README: PNG 4 → 5 times.
- Automation topic: names the four MCP tools; the commands only scripts use are listed by area (`edit.select`, `edit.select_none`, `edit.duplicate`, `object.get`, `object.add`, the four `arrange.*` depth steps, `color.use`, `file.save_data`, `file.export_data`, `file.export_formats`, `edit.copy_picture`, `indicator.get`, `preview.set`, `preview.clear`); "misspelt" → "misspelled".
- `file.export_formats`: its description no longer says languages are "still being ported".
- `docs/mcp.md`: status and history up to RV33.
- fig2dev `docs/differences.md`: installed fonts (R3).
- Already fixed before this review (named in the plan): the fig2dev README gives 89 pass, 0 fail, and says `sld` is ported, as the ROADMAP does.

## Tasks

| Task | Change for users | Documented in | Checked |
|------|------------------|---------------|---------|
| P3 (beta.9–beta.12) | releases | README install lines, What's new, Scoop/winget manifests | current (beta.12); What's new for 1.0 is R5 |
| P11 | large drawings redraw only the changed region | nothing to document (speed) | ✓ |
| C5 | web build passes again | nothing to document | ✓ |
| F10 | LaTeX texts typeset in one TeX run | draw-text-pictures.md, export.md | ✓ |
| F9 | TeX's boxes fit the export page; TeX errors as warnings; `latex_numbers` | export.md, automation.md, docs/mcp.md, skill | ✓ |
| G13 | AI assistants: setup, skill, examples | ai-assistants.md, docs/mcp.md, README, skill, website | ✓; the manual now names the four MCP tools (automation.md) |
| G8 | start screen off by default, copyright | window.md (Start screen), About card | ✓ |
| F13 | the figure's own LaTeX preamble in the .fig, edited in Page setup and Whole Figure | draw-text-pictures.md, preferences.md, automation.md | ✓ |
| F15 | ignored parameters as warnings; `pen_color`/`size` aliases; LaTeX sizes in object.list | automation.md, docs/mcp.md, skill | ✓; "misspelt" → "misspelled" (step 7) |
| F18 | object names (`rustfig-name:`), `names` for `ids` | automation.md (Names), docs/mcp.md, skill | ✓ |
| F17 | special functions in plot expressions | plot.md | ✓ |
| F16 | plots with several curves and markers | automation.md (Plots), plot.md, docs/mcp.md, skill | ✓ |
| B16 | Asymptote splines: guide, hobby, exact | export.md, automation.md | ✓ |
| F14, F21 | `rustfig-cli convert` writes what File > Export writes; flags per panel row; no settings file | automation.md, export.md, `rustfig-cli --help` | ✓ (the examples run in step 9) |
| F19, H1 | planned only (Edit plot of every curve; sketch option after 1.0) | docs/plan.md | nothing to document |
| F20 | a figure typesets with its own preamble; Reapply to figure | draw-text-pictures.md, preferences.md | ✓ |
| F22 | the preamble in TikZ/pict2e/PSTricks `-P` and Asymptote | draw-text-pictures.md, fig2dev docs/differences.md | ✓ |
| F11 | the figure's bounding box: View > Bounding box, Edit bounding box mode | view.md, menus.md, keys.md, automation.md | ✓ |
| F23 | MCP: cap, join and arrow specs, arrow_style, fixed dimension labels | docs/mcp.md, skill | ✓ |
| Q1–Q5 | plot axes, tick labels, fills, bars/stems/error bars, curve kinds | plot.md, automation.md, docs/mcp.md, skill | ✓ |
| Q7 | arrowheads partway along a line (Arrow Mode middle, `mid_arrows`) | attributes.md, automation.md | ✓ |
| Q8 | boxed text, vertical anchor | draw-text-pictures.md, automation.md | ✓ |
| Q9 | angle annotation (Shift+middle/right in Angle measure), dimension label along the line | measure.md, draw-shapes.md, automation.md | ✓ |
| Q10 | colors as text, arrow types by name, `shape.text` lines, render `crop` | docs/mcp.md, skill, automation.md | ✓ |
| Q12, Q13 | MCP feedback: plot.update merges, opposite tick side, a list of commands, plot font size | automation.md, docs/mcp.md, skill | ✓ |
| R8, R9 | window pictures and the inclined-plane movie | window.md, getting-started.md, mouse.md, website | ✓ (help tests check the pictures) |
| Keys | xfig's keys of commands without a system key always work | keys.md | ✓ |
| Mouse (two commits) | Control is xfig's Ctrl on every system; Cmd+click right, Option+click middle on macOS | mouse.md, view.md, getting-started.md | ✓ |
| Modes (Go to mode) | Go to mode finds the modes without a button | window.md, draw-shapes.md, draw-splines.md, keys.md | ✓ |
| Help, Manual, Website manual | icons beside headings, per-system key tables, scripting details moved to Automation | help tests, site tests | ✓ |
| R6, FD0–FD5, FX1–FX9 | fig2dev releases 0.9.18–0.9.23 | fig2dev README, CHANGELOG, docs/differences.md | ✓; README's PNG speed corrected (5×); "Installed fonts" added to differences.md (R3) |
| R1, R2a, R2b, R3, P10, P12, A8, XT1 | release checks (xtask) | xtask module docs, docs/plan.md | nothing for users to read |
| DD4/DD6, DD12 | canvas through fig2dev's scene builder; dedup | nothing to document | ✓ |
| RV1 | no program chosen remotely; control channel and MCP survive bad input | docs/mcp.md history | ✓ |
| RV2 | file writes stay where the user put them | nothing to document | ✓ |
| RV3 | round trips: pasted lines become texts, quarter turns for pictures | draw-text-pictures.md (pasted text), docs/mcp.md history | ✓ |
| RV4 | hostile input ends quickly; transforms off the coordinates refused | docs/mcp.md history | ✓ |
| RV5 | recovery copies and saved versions kept safely | files.md (Recovery, Saved versions) | ✓ |
| RV6 | canvas input does not get stuck | nothing to document | ✓ |
| RV7 | xtask checks fail instead of passing unchecked | nothing for users | ✓ |
| RV8 | Chop and Measure exact on corners and arc boxes | nothing to document (results as described in chop.md, measure.md) | ✓ |
| RV9 | LuaTeX with --safer; fontspec users pointed to XeLaTeX | preferences.md (LaTeX program) | ✓ |
| RV10 | undo of New; Bring to front/Send to back make room; preamble always saved | draw-text-pictures.md (preamble stored whenever not empty), automation.md, docs/mcp.md | ✓; `arrange.to_front` and the other script-only commands now named in automation.md |
| RV11 | caps on plots, Copy array, magnification | automation.md (Plots: hostile input refused) | ✓ |
| RV12 | a refused Ctrl+click; arcs from three points on a line | nothing to document (xfig's message) | ✓ |
| RV13 | previews made once settings stay unchanged | nothing to document | ✓ |
| RV14, RV40 | fuzz tests | nothing for users | ✓ |
| RV15 | byte-order mark skipped; caps | nothing to document | ✓ |
| RV16 | Find with unknown criteria finds nothing; find.toggle whole ids | docs/mcp.md history (added) | fixed |
| RV17, RV18, RV21 | plot tick labels, ranges, filled areas | plot.md | ✓ |
| RV19, RV31 | TeX and the spell checker stopped with what they started; Windows command line | nothing to document | ✓ |
| RV20 | Export and Print panels follow an opened figure | export.md | ✓ |
| RV22 | the indicator takes xfig's ranges | attributes.md | ✓ |
| RV23 | Apply changes immediately waits for a field to be left; Escape is Cancel | preferences.md | ✓ |
| RV24 | an ellipse corner onto its center refused; Reset to defaults | nothing to document | ✓ |
| RV25 | picture store drops its oldest pictures one at a time | nothing to document | ✓ |
| RV26 | tests for untested commands | nothing for users | ✓ |
| RV27, RV28, RV29 | xtask movie, site and libraries clean up only their own output | nothing for users | ✓ |
| RV30 | Quick Look thumbnails | files.md (thumbnails) | ✓ |
| RV32 | FIFO pictures refused; pie drops arrowheads; six commands' params | docs/mcp.md history (added) | fixed |
| RV33 | American spelling in ids, keys and values; old ones still work | automation.md, libraries.md, docs/mcp.md history (added) | fixed |
| RV34, RV35, RV36, RV41 | edit panel: finite values, only what changed, Ctrl+Return is Done, whole Fig units | attribute-modes.md (Ctrl+Return) | ✓ |
| RV37 | object.cut_all faster | nothing to document | ✓ |
| RV38 | library thumbnails in the theme's colors | nothing to document | ✓ |
| RV39 | .rustfig documents capped at 2,000,000 objects | nothing to document | ✓ |
| Docs, Tests, Deps, Merge | agent docs, test fixes, fig2dev pins | nothing for users | ✓ |

## Found, not documentation

- The four `arrange.*` depth commands (Bring to Front, Bring Forward, Send Backward, Send to Back) have no menu entry or button: only scripts reach them (the Edit panel sets a depth by number). A UI home would need a new menu entry: decided 2026-12-24 to leave them out (they stay script-only, as xfig has no such entries).
