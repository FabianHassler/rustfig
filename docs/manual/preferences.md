# Preferences

Edit > Settings (Ctrl+, on macOS ⌘ ,) holds RustFig's preferences. They are saved as you change them and loaded at every start (the window's last line shows where).

The window has a **search** field at the top, the **sections** on the left (General, New figures, Window, Drawing, Mouse and trackpad, Keys, LaTeX and fonts, Files) and the section's rows on the right. Each row is one setting with a one-line explanation under it. **A change applies at once**: there is no Ok or Cancel. A typed value (a number or a command) applies when you leave its field. A row that is not at its default shows **Reset** at its right end, which puts the default back; **Reset section** does that for every row of the section shown. Your colors, recent files and saved styles are not touched by a reset.

**Export…** at the bottom of the window writes the settings to a file (`rustfig-settings.toml`; the browser downloads it), to take them to another computer; the recent files stay behind. **Import…** takes the settings of such a file: they replace the current ones at once, and your recent files stay. A file that is not a settings file changes nothing.

**Search**: type part of a row's label, a word of its explanation, an xfig resource name (`shownums`) or a command-line option (`-notrack`), in any case. The rows that match are shown from every section, under the section's name. Clear the field, or click a section, to get the sections back.

**General**

- **Theme**: System (follows the system's light or dark setting), Light or Dark. The drawing's paper stays white in every theme.
- **UI scale**: 75 % to 200 % (a slider in steps of 5), for small or large screens.
- **Reopen last figures**: on by default; when RustFig starts without a figure to open, the saved figures that were open at the last quit come back as tabs, the current one current again. Untitled figures and files that are gone are left out (an unsaved figure is offered from its recovery copy instead).
- **Check for updates**: off by default. When on, RustFig asks GitHub once per start whether a newer release is out (with the system's `curl`; nothing about you is sent) and says so in the messages with the release's page. Without a connection it stays quiet. Not in the browser, which always runs the newest version.
- **Recently used files**: 0 to 9 entries in File › Open recent (`max_recent_files`).
- **Show info balloons** and the **balloon delay**: tooltips over buttons and fields, and how long the pointer rests before one shows.
- **Autorefresh figure**: reload the figure when its file changes on disk (View > Autorefresh mode).

**New figures**

- **Units and page**: units (inches or metric), paper and orientation of new figures, kept for the next start; an empty, unchanged figure follows at once. "Set units…" and "Page setup…" change only the open figure (its file keeps them).
- **Use current attributes as defaults** (**Use now**): the bar's values become the start values for new objects (`startfontsize`, `startlinewidth`, …).
- **Your colors**: colors added here appear in every color menu of every figure.

**Window**

- **Attribute bar**: below the canvas (the default) or above it.
- **Show page borders**, **Show depth manager**: the View menu's switches.
- **Track mouse in rulers**: the markers in the rulers follow the pointer (`trackCursor`).
- **Show line lengths**: the length triangle while drawing lines (View > Show line lengths).
- **Show vertex numbers**: numbers the points of lines, polygons and splines on the canvas (in red, from 0) (`shownums`).
- **Show crosshair**: lines through the pointer across the canvas.
- **Draw axis lines**: pink lines through the origin (`showaxislines`).

**Drawing**

- **Freehand drawing resolution**: the least distance, in Fig units (1/1200 inch), between two points of a freehand stroke (`freehand_resolution`, default 25).
- **Allow negative coordinates**: when off, points are kept right of and below the origin and the view moves to the origin (`allownegcoords`).

**Mouse and trackpad**

- **Middle button** and **Right button**: which modifier + click stands for that button, one check box per modifier (Option/Alt, Control/Ctrl, and Command on macOS); none to all may be on. By default Option/Alt + click is the middle button and, on macOS, Control + click and Cmd + click the right one. A modifier on for both buttons is marked ⚠ and gives the middle button; a modifier that is no button keeps its meaning with a click (Ctrl is xfig's zoom box; View > Zoom box, key W, needs no modifier). See [The mouse](mouse.md).

**Keys**

- **Preset**: every key back to RustFig's (**RustFig**), or RustFig's with xfig's keys on (**xfig-like**).
- **xfig keyboard shortcuts in menus**: off by default; xfig's Meta and Ctrl keys ([Keys](keys.md)).
- **Keyboard shortcuts**: every command with its key; click a key and press the new one, × removes it, a key two commands share is marked ⚠ ([Keys](keys.md), "Changing keys").

**LaTeX and fonts**

- **LaTeX text**: the TeX program and the preamble new figures start with (see below).
- **System fonts offered**: which installed fonts the font chooser offers, by what their license lets a PDF embed.

**Files**

- **Save new figures packed (.figz)**: off by default; Save As offers `figure.figz` for a new figure instead of `figure.fig`.
- **Recovery copy after (s)**: how many seconds after a change an unsaved figure is copied, so it can be recovered after a crash (default 3, up to 3600); 0 keeps no copies.
- **Saved versions kept**, **Suggest packing past (kB)** and **Pack system fonts into packed figures**: see [Files](files.md).
- **Image editor**: the program Edit Image starts (`image_editor`); `%f` stands for the picture file, and without `%f` the file is added at the end. The default (`open` on macOS, `start` on Windows, `xdg-open` on Linux) uses the system's own program for the file type.
- **Spell checker**: the command Spell check runs (`spellcheckcommand`). `%f` stands for a file with the figure's texts; the spell checker prints the misspelled words, one per line. The default is `aspell list < %f`; if `aspell` is not installed, `hunspell -l %f` is tried.

xfig's resources stay in the settings file under xfig's names (`startfontsize`, `export_margin`, …): a value set there, or by `prefs.set`, is kept for every start, and xfig's command-line options override it for one run. The window no longer lists them as a table.

Two commands of the old window stay for scripts only: **Apply changes immediately** (`app.apply_immediately`; Settings always applies at once) and **Button style** (`app.button_style`, flat or xfig's 3D buttons; the 3D style is to go).

The color theme follows the system's light or dark setting unless you choose Light or Dark above.

Document-specific settings (units, paper, orientation, comments) are saved in the drawing itself: see Edit > Set units, Edit > Page setup and [Zoom and view](view.md).

## LaTeX text

Under **LaTeX text** in Edit > Settings › LaTeX and fonts: **Typeset LaTeX text on the canvas** (View > Typeset LaTeX text), the **TeX program** (empty: `pdflatex`, then `lualatex`, from the `PATH`; the line below names the one in use; `lualatex` runs with `--safer`, so that a figure's Lua code cannot write files, and its font loader then refuses `fontspec`: for `fontspec` name `xelatex`) and the **Preamble** new figures start with (empty unless you set it; **Reapply to figure** gives it to the open figure). Each field is saved when you leave it. A figure typesets with its own preamble only, saved in its file and edited in Edit > Page setup. See [Text and pictures](draw-text-pictures.md).

## Command-line options

RustFig starts like xfig: `rustfig [options] [file]`, and every option of xfig's manual page is accepted, so `rustfig -metric drawing.fig` does what `xfig -metric drawing.fig` does. An option changes the setting for that run only; your saved preferences stay as they are. Options take their value as the next word (`-startfontsize 16`) and may be shortened as long as the start is unique among xfig's options (`-me` for `-metric`). `-help` lists them all.

- Units and page: `-metric` (or `-centimeters`), `-inches` (or `-imperial`), `-landscape`, `-portrait`, `-paper_size A4`, `-magnification 80`.
- Start attributes: `-startfontsize`, `-startlinewidth`, `-startfillstyle`, `-startgridmode 0-3`, `-startposnmode 0-4`, `-startpsFont`, `-startlatexFont`, `-latexfonts`, `-specialtext`, `-hiddentext`, `-rigidtext`, the `-startarrow...` options.
- View: `-zoom 1.5`, `-showpageborder`, `-userscale`, `-userunit`, `-geometry 1000x700+50+50` (window size and position).
- Export: `-exportLanguage pdf`, `-export_margin` (the margin in points before any is kept), `-correct_font_size`. The export settings are kept per language in the `[rustfig.export_settings.<language>]` tables of the settings file (RustFig 0.9's `[rustfig.export.<language>]` are read once and converted).
- Libraries: `-library_dir FOLDER` (your library folder or a list file naming several folders, default `~/xfiglib`; [Libraries](libraries.md)), `-icon_view` / `-list_view`, `-library_icon_size N` (40 to 120).
- Files: `-write_bak` / `-nowrite_bak` (keep the old file as `NAME.bak` when saving; on by default).
- `-update file.fig ...` rewrites old files in the current Fig format (the original stays as `file.fig.bak`; when that exists already, as `file.fig.bak.1`, `.bak.2`, …; a file that cannot be read is left alone) and quits without opening a window.
- `-scale_factor 2` scales every file by 2 as it is read (opening, merging and `-update`): positions, sizes and arrowheads, not font sizes or line widths. With `-update` it rescales the files for good.

### Coming from xfig

On the first start RustFig takes the recent files of xfig's `~/.xfigrc` into its File menu (and xfig's `max_recent_files`). On Linux, `install.sh` also installs an `xfig` command that starts RustFig, when no xfig is installed; with Homebrew, `brew install rustfig --with-xfig` does the same (it cannot be installed next to Homebrew's `xfig`). Anything that calls `xfig file.fig` then opens RustFig.
- Options that only make sense on X11 (`-display`, `-visual`, `-iconic`, colors and fonts of the toolkit) are accepted and ignored; RustFig prints a note to the terminal. An unknown option stops the start with a message.
- Resources in `~/.Xresources` or `~/.Xdefaults` (`Fig.startfontsize: 14`) are read too, and fill in settings your preferences file does not have.

## Accessibility

Every button, check box, field and ruler has a name that screen readers (VoiceOver, Narrator, Orca) announce through AccessKit; the mode and attribute buttons read as their xfig tooltips, the color swatches by color name. The canvas reads as a summary of the drawing, for example "Canvas: 3 objects: polyline, box, text 'Hello'" (the first eight objects, then "and N more"). A test checks that no interactive widget of the main window has an empty name; the check with a real screen reader is manual.
