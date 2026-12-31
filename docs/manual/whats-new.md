# What's new: RustFig beyond xfig

RustFig is xfig: the same modes, mouse buttons, panels, keys and `.fig` files. This page lists what it adds. None of it changes the files you exchange with xfig users: RustFig saves Fig 3.2, and what it stores beyond xfig's format (a plot's settings, the LaTeX preamble, the bounding box, names) are comment lines that xfig keeps and ignores.

## Everywhere, without an X server

- **Windows, macOS and Linux**, native, with no X11, XQuartz or WSL; **in the browser** too, opening and saving files through the browser ([Getting started](getting-started.md)).
- **The system's keys next to xfig's**: Copy, Paste, Undo and Save under the usual keys, xfig's keys as well ([Keys](keys.md)). A **two-button mouse or a trackpad** gets the middle and right buttons from modifier clicks ([The mouse](mouse.md)).
- **File manager previews**: Quick Look on macOS and a thumbnailer on Linux show `.fig` files as pictures ([Files](files.md)).
- **Native printing** through the system's print dialog, with a preview ([Print](print.md)).

## Drawing and editing

- **Multi-level undo and redo** (xfig: one level) ([Menus](menus.md)).
- **Plots** of functions, parametric curves, data files and data you type in, as vector objects with axes, grid, ticks, log axes, error bars, bars, filled areas, polar and implicit curves and LaTeX labels; a plot stays editable ([Plotting a curve](plot.md)).
- **Trim, Split and Extend**: cut lines at their crossings, split them, extend them to the next object ([Trim, split and extend](trim.md)).
- **Arrowheads partway along a line** (Arrow Mode "middle"), **boxed text** with a vertical anchor, and **angle annotation**: the measured angle drawn as an arc with its label or a right-angle mark ([The indicator panel](attributes.md), [Text and pictures](draw-text-pictures.md), [Measuring](measure.md)).
- **Find Properties** and **Search/Replace**: find objects by color, depth, line style, font and more, and change texts across the figure ([Menus](menus.md)).
- **Go to mode** and **command search** (Ctrl+Shift+K, ⌘⇧K on macOS): every mode and command by name, also those without a button ([Finding help](help-tools.md)).
- **Favorites** strip of mode buttons, **styles** with families, **recent colors**, a color picker with an **eyedropper** ([The window](window.md), [The indicator panel](attributes.md)).
- **Object names** that survive the file, for scripts ([Automation](automation.md)).

## Text and LaTeX

- **LaTeX typeset on the canvas**: a text with the TeX flag shows as your TeX installation typesets it, formulas included ([Text and pictures](draw-text-pictures.md)).
- **The figure's own LaTeX preamble**, saved in its file, so it typesets the same on any computer ([Text and pictures](draw-text-pictures.md)).
- **Installed fonts** for a text besides xfig's 35 PostScript fonts, a **character map** and a **spell checker** ([Text and pictures](draw-text-pictures.md)).

## Files and export

- **Every fig2dev export built in**, without fig2dev installed, with a **preview** and settings kept per language, **typeset LaTeX in PDF, SVG, EPS and PNG**, and **Asymptote** (`asy`) beyond fig2dev's languages ([Export](export.md)).
- **Export on save**: a figure keeps its export up to date every time you save it ([Export](export.md)).
- **The figure's bounding box**: the area every export covers: as in xfig the drawing's bounds, or the page or a box you draw ([Zoom and view](view.md)).
- **PDF and SVG import**: open them as editable objects, or a PDF picture's content as objects ([Files](files.md)).
- **Recovery and saved versions**: autosave copies after a crash, and older versions of a file to go back to ([Files](files.md)).
- **Copy as Picture**: the selection on the clipboard as a vector picture for other programs ([Menus](menus.md)).
- **Libraries** bundled (xfig's and more: Feynman diagrams, quantum circuits, optics), with search and favorite figures ([Libraries](libraries.md)).

## Help

- **This manual inside the program**, searchable, offline; **F1** opens the page for what is under the pointer; a **mouse cheat sheet** ([Finding help](help-tools.md)).

## Scripts and AI assistants

- **Everything is a command**, and programs can run them: a **control channel** (JSON lines), an **MCP server** for AI assistants such as Claude Code, Claude Desktop, Codex and Cursor, and a **command-line converter** (`rustfig-cli convert`) that writes what File > Export writes ([Automation](automation.md), [AI assistants](ai-assistants.md)).
- **The `fig2dev` command line** comes along, ported to Rust ([Automation](automation.md)).
