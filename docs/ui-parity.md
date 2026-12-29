# UI parity checklist

2026-11-01 (W10-40: menu sections and a Tools menu; W10-39: Edit > Find Properties; W10-29: message history levels, filter, copy); 2026-10-23 (W10-13: background export; D10: dimension line example preview; W10-14: Saved versions window; W9: cap/join pictures redrawn); 2026-10-23 (E5: character map lists only drawable characters, in the text's font); 2026-10-22 (E4, W10-36: color picker and editor, recent colors, eyedropper); 2026-10-22 (E10: text editing); 2026-10-22 (S4-3, S4-8, S4-9: Digitize, New window, Autorefresh); 2026-10-22 (W10-15, W10-17 to W10-19, W10-21: live edit panel, compound panel, point table, pictorial menus); 2026-10-22 (W10-16, W10-20: picture edit panel); 2026-10-22 (D5: measure modes); 2026-10-22 (W10-28, W10-2: bundled manual); 2026-10-22 (D4: Tangent mode and its length button). ✅ done · 🟡 partial · ❌ missing

## Drawing modes

Export panel (W10-13, 2026-10-23): the export runs in the background with a progress window (Cancel) and a finished notice with Show in folder.
File > Saved versions… (W10-14, 2026-10-23, an extra beyond xfig's `.bak`): window listing the kept versions with Restore.
| xfig mode | RustFig | |
|---|---|---|
| Circle by radius / diameter | `tool.circle_radius`, `tool.circle_diameter` | ✅ |
| Ellipse by radii / diameter | `tool.ellipse_radii`, `tool.ellipse_diameter` | ✅ |
| Closed/open approximated spline | `tool.closed_spline`, `tool.spline` | ✅ |
| Closed/open interpolated spline | `tool.closed_interp_spline`, `tool.interp_spline` | ✅ |
| Closed/open X-spline | `tool.closed_xspline`, `tool.xspline` | ✅ |
| Polygon, polyline | `tool.polygon`, `tool.polyline` | ✅ |
| Box, arc-box | `tool.box`, `tool.arc_box` | ✅ |
| Regular polygon | `tool.regular_polygon` | ✅ |
| Arc | `tool.arc` (three clicks) | ✅ |
| Picture edit panel | Reread, Browse/Relink, drop a file, type, size, colors, transparency, thumbnail, width/length, rotation, h/w ratios, Shrink/Expand/Original/Scale %, Edit Image, XBM pen color (W10-16, W10-20) | ✅ |
| Picture | `tool.picture` (xfig's types: EPS/PS, PDF, GIF, JPEG, PCX, PNG, PPM, TIFF, XBM, XPM, `.gz`/`.Z`; also BMP) | ✅ |
| Text | `tool.text`: caret by click, selection (mouse, Shift+arrows), word jumps, clipboard, IME (E10) | ✅ character map (E5: View > Character map, inserts at the caret; Symbol and Dingbats tables; only characters the font can draw, shown in that font) |
| Library object | — | ❌ |

## Editing modes
| xfig mode | RustFig | |
|---|---|---|
| Glue / break compound | `tool.glue`, `tool.break` | ✅ |
| Open compound | `tool.open_compound`, `compound.open`, `compound.close`, `compound.close_all`, Close Compound popup | ✅ |
| Scale | `tool.scale` | ✅ |
| Align | `tool.align`, `arrange.align` | ✅ |
| Move / copy | `tool.move`, `tool.copy` | ✅ |
| Move / add / delete point | `tool.move_point`, `tool.add_point`, `tool.delete_point` | ✅ |
| Delete | `tool.delete` | ✅ |
| Update | `tool.update` | ✅ |
| Edit | `tool.edit` + edit dialog: live (every change shows at once; Done is one undo step, Cancel undoes all), compound rows (corners, size, depth range, Collapse Depths, texts), point table (insert, delete, add, paste, X-spline shape factors), pictorial menus for line style, cap, join and arrow type, no tints for black/white fills | ✅ |
| Flip up/down, left/right | `tool.flip` (Flip Axis; `tool.flip_vertical`, `tool.flip_horizontal` choose it with the axis) | ✅ |
| Rotate | `tool.rotate` (signed Rotn Angle; `tool.rotate_ccw`, `tool.rotate_cw` choose it with the sign) | ✅ |
| Convert | `tool.convert` | ✅ |
| Open/close | `tool.open_close` | ✅ |
| Add/remove arrows | `tool.arrow` | ✅ |
| Join/split | `tool.join_split`, `object.join`, `object.split` | ✅ |
| Chop | `tool.chop`, `object.chop` | ✅ (D3, D15) |
| Trim, split and extend (RustFig's own, the last editing button so that xfig's buttons keep their positions (W22-12); original vector icon) | `tool.trim` (`w`), commands `object.trim`, `object.split_at`, `object.extend`; left trims, middle splits, right extends; Shift locates | ✅ (D16) |
| Tangent/normal | `tool.tangent` (`n`), `object.tangent_line`; Tangent/Norm Length button | ✅ (D4) |
| Angle / length / area measure | `tool.angle_measure` (Ctrl+G), `tool.length_measure` (Ctrl+N), `tool.area_measure` (Ctrl+M); `object.measure_*` | ✅ (D5) |

The window-by-window comparison with the real xfig (what each window offers and does, rule: same or more functionality) is in [window-parity.md](window-parity.md) (W10).

## Menus and panels
| xfig | RustFig | |
|---|---|---|
| File: New/Open/Merge/Save/Save As/Export/Exit | ✅ | ✅ |
| File: Print | — | ❌ |
| File: Digitize... (Alt+Z): prefix, starting number, suffix, new file or append; RustFig saves the points of the selected lines, optionally calibrated (S4-8) | ✅ | ✅ |
| File: New window... (xfig's New xfig, native only; S4-9) | ✅ | ✅ |
| View: Autorefresh mode (reloads a file changed on disk, asks with unsaved edits; native only; S4-9) | ✅ | ✅ |
| Edit: Undo (multi-level), Paste, Delete All, Search/Replace | ✅ | ✅ |
| Tools > Find Properties (RustFig addition, W10-39; a mode without a mode-panel button: left click adds/removes an object, the panel shows the update boxes): criteria, count, list, canvas outline, actions on all matches | ✅ | ✅ |
| Edit: Spell check, Global settings | Global settings ✅ (W10-23: xfig's rows with Ok/Cancel); Spell check ✅ (F5: Misspelled words window) | ✅ |
| View: zoom, fit, pan to origin, page border, portrait/landscape | ✅ | ✅ |
| View: depth manager | right panel | ✅ |
| View: character map | `app.character_map`, Ctrl+Shift+M | ✅ |
| View: Manage Styles… (Ctrl+Y): style families as in xfig's panel (Family and Style lists, Add, Delete, Set), kept in the settings | ✅ E6 (`crates/ui-egui/src/styles.rs`); xfig's `~/.xfigrcstyle` file is replaced by settings.toml |
| Indicator panel (line, colors, fill, depth, arrows, caps, joins, fonts, justification, angle, radius, sides, rotation, grid, positioning, arc type, text step, text flags, smart links) | xfig's buttons, per mode | ✅ Angle Geom (D7), copy counts (D10: Num Copies in the rotate modes, Num X / Y Copies in Copy) |
| S4 editing functions | Ctrl+click zoom box, pan to origin and unzoom (E3), Ctrl+Shift+click shape factor (S4-6), `Engine::mouse_hints_for(shift, ctrl)`; Shift+click locate object (S4-1), Paste attached to the pointer (S4-2), system clipboard for the cut buffer and images (E7), a cursor per mode (S4-4), Convert box/arc-box (S4-5) | ✅ |
| Object markers in editing modes | per-mode masks as xfig (`u_markers.c`, `w_modepanel.c`) | ✅ |
| Rulers | top and side, xfig's ticks and labels, cursor marker, pan buttons | ✅ |
| Mouse-function panel | top strip, one column per button | ✅ |

## Main window (xfig screen map)
| xfig | RustFig | Plan |
|---|---|---|
| Main menus File, Edit, View, Tools (RustFig's), Snap, Help; entries grouped under section titles (W10-40) | ✅ classic layout: xfig's menus word for word and in order (`w_cmdpanel.c`), missing entries grayed with their task, RustFig preferences under Edit › Global settings; RustFig's extras after xfig's entries in Edit, View and File and an Object menu between Snap and Help (W17); Snap: Hold, Release, Endpoint, Midpoint, Nearest, Focus, Normal, Tangent, Intersection, Diameter, with the Snap Mode box | — |
| Current file name | ✅ next to the menus, marks unsaved changes | — |
| Message panel | ✅ under the menus; click for the history | — |
| Mouse-function indicator | ✅ xfig's layout and wording, each button's current function per tool and state, checked against the tools by a test | — |
| Indicator: Num Copies (rotate), Num X / Num Y Copies (copy), Dimension line (Polyline; settings window as `popup_dimline_panel`); typed-coordinate window (Tools > Enter point…, Ctrl+K); View > Show line lengths; the settings window has a live example-line preview and arrow pictures with "none" per end (2026-10-23; preview draws plain triangles) | ✅ (D10) | D |
| Three-button mouse semantics | ✅ xfig's per-mode functions, the only scheme (W16); Alt+click = middle, Ctrl+click = right. Dimension lines (Shift+left), rotate/flip anchor and center (right button), array copy (middle while placing), align to canvas (middle) work (D10); the indicator buttons and the dimension-line panel too | D |
| Units box | ✅ "1cm = 1.00cm" in the ruler corner; left: pan to origin, right: Unit/Scale panel with Cancel/Set, Show fractions, User defined unit and scale (W10-24) | — |
| Top and side rulers | ✅ ported from `w_rulers.c` | — |
| Depth panel: checkboxes, drag-toggle, All On/Off/Toggle, Gray/Blank | ✅ with object counts; hidden depths can't be picked; export of active layers only | — |
| Update Control: update box on every attribute button in Update mode, Set/Clear/Toggle all buttons, flags honored by Update, update region, lasso and update settings (W10-1) | ✅ | — |
| Attribute panel: graphical buttons, per-mode attributes | ✅ xfig's buttons and order, per-mode masks, choice panels; middle/right buttons step values; W19: xfig's labels and layout, each button narrowed to what its label and value need, wraps to a second row | — |
| xfig accelerators (Meta-key) | ✅ xfig keymap (on by default): Meta = Alt/Option menu keys, physical Ctrl mode keys, xfig's mode letters; menus show "Meta-N"; platform shortcuts stay | — |
| Color picker and editor (xfig's color panel `w_color.c`) | ✅ (E4b adds Pick from screen: macOS NSColorSampler, Windows live pick, Linux portal PickColor, grayed out on the web) Edit › Colors…, the color pop-up's recent colors, More… and Eyedropper (E4, W10-36): hue/saturation square, RGB/HSV, hex and X11 names, user colors (add, change, delete, remove unused, keep under a name); mix memory and lock not built | — |
| Preferences (xfig's resources, recent files, user colors) | ✅ `settings.toml`; Edit › Global settings (tabs, filter; Advanced tab: xfig's resources) | — |
| Icons at HiDPI | ✅ every icon and picture is drawn as a vector at the screen's density (xfig's bitmaps optional); application icon | — |
| Number pop-ups (`popup_nval_panel`): non-modal, field + presets + slider where a range helps (angles: chips; depth and counts: steppers), live, Escape restores; also for the Edit panel's number fields and Arrow Size (W10-34; Zoom keeps Set/Cancel) | ✅ | — |
| Hover preview of choices in the Edit panel (fill, colors, line style, cap, join, arrow type) and in Find mode (W10-35): shown on the object, no undo entry | ✅ | — |
| Font menus (`w_fontpanel.c`): Text Font pop-up and the edit panel's font menu | ✅ font chooser (E11): PostScript/LaTeX switch, every name in its own font, search, size field, sample preview, current font marked | — |
| Theme and scale | ✅ Global settings: Theme System/Light/Dark, UI scale 75 to 200 %, kept in the preferences; the paper stays white (E9) | — |
| 3D (bevelled) buttons, Global setting "Button style: 3D / Flat" | ✅ raised light/dark edges and soft shading, sunken when pressed or selected; mode, depth, snap, attribute and top-strip buttons; `app.button_style`, saved in the preferences (W11) | — |
| Mode panel never clipped | 🟡 since V15 the eight groups (34-pt buttons, today's 42 buttons) scroll at the default window size; the 36 modes of 1.0 need fewer rows (W11 fitted xfig's two panels) | V15–V17 |
| Snap Mode box | ✅ a chooser (None and the Snap menu's modes), HOLD tag while held, Hold checked and Release enabled only when held (additions, W11) | — |
| File-name box | ✅ click to type; Enter renames the file (`file.rename`), asks before replacing; unsaved figure: sets the name for Save (addition, W11) | — |
| Mouse Buttons box | ✅ compact, labels next to the buttons; no keyboard label (decided 2026-10-21) | — |
| Rulers | ✅ left up/left, right down/right on release (Shift x5), middle and Alt+right drag, wheel = buttons 4/5, left-drag added; pan limit at 0 not copied (decided 2026-10-21) | — |
| xfig's other key and mouse bindings (menu letters, panel keys, wheel bindings, compose keys) | ✅ audited in [keys-parity.md](keys-parity.md): each works, is replaced, or waits for a named task | — |

## Command-line options (S3)

`rustfig [options] [file]` takes every option of xfig's `xfig.man.in` (`crates/engine/src/cmdline.rs`, table `OPTIONS`; tests in the same file). Options with an equivalent set an xfig resource for **that run only** (the preferences file is not changed); a value follows the option and is consumed whatever it looks like. Options may be abbreviated to a prefix as in Xt: an exact name wins, otherwise the first option of xfig's table that starts with the argument (`-me` is `-metric`, `-spec` is `-specialtext`). An unknown option, a missing value or a second file name stops with a message, as in xfig. Resources are also read from `~/.Xresources` and `~/.Xdefaults` (`Fig.name: value`, `xfig*name: value`) and fill in what the settings file lacks; `-xrm 'Fig.name: value'` works. On the first start (no settings file yet) the recent files and `max_recent_files` of xfig's `~/.xfigrc` are taken over (`Prefs::import_xfigrc`, as `read_xfigrc` reads it). The Linux `install.sh` and the Homebrew formula's `--with-xfig` option install an `xfig` link to `rustfig` (only where no xfig is installed), so `xfig file.fig` starts RustFig.

| Option | Effect in RustFig |
|---|---|
| `-metric`, `-centimeters`; `-inches`, `-imperial` | `inches` resource: units of a new drawing |
| `-landscape`, `-Landscape`; `-portrait`, `-Portrait` | `landscape`: orientation of a new drawing |
| `-paper_size SIZE`, `-magnification PCT`, `-flushleft`/`-center`, `-multiple`/`-single` | paper, export magnification, justification and page mode of a new drawing |
| `-specialtext`, `-hiddentext`, `-rigidtext`, `-latexfonts`, `-left`/`-right` | start text attributes of the indicator |
| `-startfontsize` (`-startFontSize`), `-startlinewidth`, `-startfillstyle`, `-starttextstep`, `-startpsFont`, `-startlatexFont` | start attributes |
| `-startgridmode N`, `-startposnmode N` | grid and point-positioning mode |
| `-startarrowtype`, `-startarrowthick`, `-startarrowwidth`, `-startarrowlength` | arrow defaults |
| `-zoom`, `-userscale`, `-userunit`, `-showpageborder`/`-dontshowpageborder` | view and unit box |
| `-showballoons`/`-dontshowballoons`, `-balloon_delay`, `-showdepthmanager`/`-dontshowdepthmanager` | UI panels |
| `-exportLanguage`, `-export_margin`, `-correct_font_size` | export panel defaults |
| `-write_bak`/`-nowrite_bak` | applied: Save keeps the old file as NAME.bak |
| `-geometry WxH+X+Y` | window size and position |
| `-update FILE...` | read each file, write it back in the current Fig format, keep `FILE.bak`, quit (no window) |
| `-scale_factor K` | files are scaled by K as they are read (open, merge, `-update`; `read_scale_compound`: coordinates and arrowheads, not font sizes or line widths); 0 or less means 1 |
| `-help`, `-h`, `-v`, `-V` | usage / version, then quit |
| `--control PORT`, `--background` | RustFig's own (control channel; open behind other windows) |
| `-allownegcoords`, `-autorefresh`, `-axislines`, `-but_per_row`, `-cbg`, `-cfg`, `-crosshair`, `-encoding`, `-flipvisualhints`, `-freehand_resolution`, `-grid_color`, `-grid_unit`, `-icon_view`/`-list_view`, `-image_editor`, `-jpeg_quality`, `-keyFile`, `-library_dir`, `-nooverlap`/`-overlap`, `-pageborder`, `-pheight`, `-pwidth`, `-rulerthick`, `-showallbuttons`, `-showaxislines`, `-showlengths`, `-shownums`, `-smallicons`, `-smooth_factor`, `-spellcheckcommand`, `-track`/`-notrack`, `-transparent_color` | accepted and kept as the resource of that name; takes effect when its feature lands (the plan task is in the resource's status) |
| `-library_icon_size`, `-startgridtype`, `-write_v40`, `-inputStyle`, `-gslib` | accepted; note "not supported yet" |
| `-visual`, `-depth`, `-dontswitchcmap`, `-installowncmap`, `-monochrome`, `-buttonFont`, `-normalFont`, `-internalBW`, `-debug`, `-ghostscript`, `-iconGeometry`, `-nosplash`/`-splash`, `-tablet`, `-spinner_delay`, `-spinner_rate`, `-max_image_colors`, `-international`/`-nointernational` | X11 specifics: accepted, ignored with a note on stderr |
| `-display`, `-iconic`, `-name`, `-title`, `-bg`/`-background`, `-fg`/`-foreground`, `-bd`/`-bordercolor`, `-bw`/`-borderwidth`, `-fn`/`-font`, `-rv`/`-reverse`/`+rv`, `-synchronous`/`+synchronous`, `-selectionTimeout`, `-xnllanguage`, `-xtsessionID` | X toolkit options: accepted, ignored with a note |

## Revision history
| Date | Note |
|---|---|
| 2026-10-23 | Indicator row: copy counts (Num Copies, Num X / Y Copies) done. |
| 2026-10-23 | W10-13 background export with progress, cancel, Show in folder. D10 settings window preview and arrow pictures; W10-14 Saved versions window; W9 cap and join pictures redrawn. |
| 2026-10-23 | E5: character map hides characters the font cannot draw and draws each in the text's font. |
| 2026-10-22 | E7 done: the cut buffer on the system clipboard (Fig text + pictures), Paste takes a figure from another window or an image. |
| 2026-10-22 | E4, W10-36 done: color picker and editor (Edit > Colors…), recent colors, eyedropper, `color.*` commands. |
| 2026-10-22 | E4b done: Pick from screen in the Colors window (macOS, Windows, Linux portal; web grayed out). |
| 2026-10-22 | S4-3, S4-8, S4-9: Digitize window, New window, Autorefresh mode; relative picture names follow Save As. |
| 2026-10-22 | S3: every option of `xfig.man.in` accepted (table above): per-run overrides of the preferences, abbreviations as in Xt, X toolkit options mapped or ignored with a note, `-update`, `-geometry`, `~/.Xdefaults` resources. |
| 2026-10-22 | W10-28, W10-2: Help > RustFig Manual opens the bundled manual window (topic list, search, rendered page); Help letter `x` opens it, `c` the command list. |
| 2026-10-22 | D14: the Smart Links button also on Move point, Scale, Flip, Rotate and Align. |
| 2026-10-22 | D8: Smart Links indicator button (off/move/slide). |
| 2026-10-22 | D16: Trim, split and extend mode (`tool.trim`, button next to Chop; moved to the end of the editing buttons on 2026-10-25, W22-12). |
| 2026-10-22 | D15: Chop mode's Shift+left/middle/right (Trim, Split at point, Extend). |
| 2026-10-22 | D3: Chop mode added to the editing-modes table (`tool.chop`, `object.chop`). |
| 2026-11-01 | W10-29: message history with levels (info, warning, error), filter check boxes and Copy next to xfig's Dismiss and Clear. |
| 2026-11-01 | W10-38: the Update Control box gets an "Update will change: …" line listing the attributes whose update flags are on. |
| 2026-11-01 | W10-26: Search and Replace gets Whole word, Next/Previous and clickable results (regular expressions pending). |
| 2026-10-13 | First checklist. |
| 2026-10-13 | Added the main-window section (plan phase W). |
| 2026-10-13 | W1: classic layout, message panel, mouse indicator, units box. |
| 2026-10-14 | W2: three-button mouse semantics and the modern scheme. |
| 2026-10-21 | W19: attribute panel tightened (xfig's layout, buttons narrowed to their content; a short-caption version was tried and reverted). |
| 2026-10-21 | W16, W17: the modern scheme, the layout choice, the attribute-panel switch and the icon choice removed; Object menu; Save All / Save Part query. |
| 2026-10-14 | W3: depth panel. |
| 2026-10-14 | W5: attribute panel. |
| 2026-10-14 | W6: rulers and units box. |
| 2026-10-14 | W4: Snap menu. |
| 2026-10-14 | W7: xfig accelerators. |
| 2026-10-15 | W8 planned: audit of every xfig binding. |
| 2026-10-15 | W9 planned: vector icons. |
| 2026-10-15 | W9: attribute pictures as vectors; arrow types 10–14. |
| 2026-10-15 | W9 done: mode icons traced; application icon. |
| 2026-12-28 | V15 step 3: the mode panel in eight groups; it scrolls at the default size until the 36 modes of 1.0. |
| 2026-10-21 | W11: 3D buttons and button style setting, mode panel fits, snap chooser and hold mark, editable file-name box, compact Mouse Buttons box, rulers follow the button events. |
| 2026-10-14 | Mode panel: xfig's icons and order; modes not yet available shown grayed. |
| 2026-10-14 | Main menus cloned from xfig. |
| 2026-10-21 | W10: link to window-parity.md. |
| 2026-10-21 | W13, W14: the mouse-function box shows the new functions on the free buttons (xfig scheme), rubber bands are drawn for the regions, the three-point circle and the align reference. |
| 2026-10-21 | W15: pressing the middle or right button and dragging in a region function (tag, delete, update, move, delete points) draws a freehand lasso; the mouse-function box says "(drag: lasso)" and "release: close lasso". |
| 2026-11-01 | W10-25: Global settings in tabs (Window, Drawing, Files, Programs, Advanced = xfig's resources table) with a filter field and "Apply changes immediately". |
| 2026-11-01 | W10-40: menus grouped under section titles; new Tools menu after View (Find Properties, Go to mode… (was Find mode), Import Picture, Capture Screen, Enter point, plots). |
| 2026-11-01 | W10-39: Edit > Find Properties… finds objects by kind, colors, fill, depth, width, line style, arrows, font, size and text; lists and outlines the matches; Update, Delete, Glue, Set depth act on all of them. |
