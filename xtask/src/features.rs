//! `cargo xtask features [capture]` (plan R10): one-feature figures checked against xfig.
//!
//! Every feature group is one figure, `tests/features/<group>.fig`, with each case in a cell of
//! its own and a registration mark (a small black square) outside the top-left and the
//! bottom-right corner of the grid; `<group>.cells` lists each case's cell (`name x0 y0 x1 y1`,
//! Fig units). `cargo xtask features` writes both from the tables here.
//!
//! `cargo xtask features capture` opens each group in the real xfig 3.2.9a (Homebrew's Cellar,
//! not `/opt/homebrew/bin/xfig`, which may be RustFig's; `XFIG_BIN` overrides it) with its default
//! options at zoom [`ZOOM`] on a hidden Xvfb display, takes the canvas from a screenshot, finds the
//! two marks and cuts every cell into `tests/features/xfig/<group>/<case>.png`. These are
//! the references: the test `crates/engine/tests/feature_figures.rs` draws each group as RustFig's
//! canvas does and compares the cells. C fig2dev 3.2.9a (Cellar; `FIG2DEV_C` overrides it) gives a
//! second opinion: its EPS of each group, as PDF drawn by poppler at the same scale and cut the same
//! way, in `tests/features/c/<group>/<case>.png`. `XFIG_FEATURES_FILTER=substring` captures some
//! groups only.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// xfig's zoom for the captures: 80 px per inch times this.
pub const ZOOM: u32 = 3;
const DISPLAY: &str = "localhost:93";
/// Side of a registration mark and its gap to the grid (Fig units).
const MARK: i32 = 150;
const ORIGIN: i32 = 600;

const HEADER: &str =
    "#FIG 3.2  Produced by cargo xtask features\nPortrait\nFlush left\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";

/// One case: its name and its Fig objects, drawn in a cell with the given top-left corner.
struct Case {
    name: String,
    objects: String,
}

struct Group {
    name: &'static str,
    /// Cell size (Fig units) and cells per row.
    cell: (i32, i32),
    cols: usize,
    /// The part of each cell compared, from this x on (Fig units from the cell's left): the
    /// arrow groups look at the head end only, not at how xfig starts a thick arc.
    from_x: i32,
    cases: Vec<Case>,
}

/// xfig's arrow types and the styles each has (type 0, the stick, only hollow in xfig's menu; the
/// filled one is kept as a case: xfig draws it without a head).
fn arrow_kinds() -> Vec<(i32, i32)> {
    (0..15).flat_map(|t| [(t, 0), (t, 1)]).collect()
}

/// Thin and thick lines: the thick one is wider than the heads (120 wide), where fig2dev and xfig
/// cut the line to the head.
const LINES: [(&str, i32); 2] = [("thin", 1), ("thick", 12)];

fn arrow(t: i32, s: i32) -> String {
    format!("\t{t} {s} 1.00 120.00 240.00\n")
}

fn polyline_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let ym = y + h / 2;
    format!(
        "2 1 0 {th} 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n{}\t {} {ym} {} {ym}\n",
        arrow(t, s),
        x + 150,
        x + w - 300
    )
}

/// An open arc over the cell, from left to right through the top (clockwise on screen), the
/// arrowhead at the right end.
fn arc_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let (cx, top) = (x + w / 2 - 75, y + h / 2 - 100);
    let half = w / 2 - 300;
    let base = top + 200;
    // The circle through (cx ± half, base) and (cx, top).
    let r = (f64::from(half).powi(2) + 200f64.powi(2)) / 400.0;
    let cy = f64::from(top) + r;
    format!(
        "5 1 0 {th} 0 7 50 -1 -1 0.000 0 0 1 0 {cx}.000 {cy:.3} {} {base} {cx} {top} {} {base}\n{}",
        cx - half,
        cx + half,
        arrow(t, s)
    )
}

/// An open approximated spline through a wave, the arrowhead at the right end.
fn spline_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let ym = y + h / 2;
    let step = (w - 450) / 4;
    let pts: Vec<String> = (0..5)
        .map(|i| {
            let dy = if i % 2 == 1 { -120 } else { 120 };
            let dy = if i == 0 || i == 4 { 0 } else { dy };
            format!("{} {}", x + 150 + i * step, ym + dy)
        })
        .collect();
    format!(
        "3 0 0 {th} 0 7 50 -1 -1 0.000 0 1 0 5\n{}\t {}\n\t 0.000 1.000 1.000 1.000 0.000\n",
        arrow(t, s),
        pts.join(" ")
    )
}

type Draw = fn(i32, i32, (i32, i32), i32, i32, i32) -> String;

fn arrow_group(name: &'static str, draw: Draw) -> Group {
    let (cell, cols) = ((1800, 450), LINES.len());
    let mut cases = Vec::new();
    for (t, s) in arrow_kinds() {
        for (line, th) in LINES {
            let (x, y) = corner(cases.len(), cols, cell);
            cases.push(Case {
                name: format!("t{t:02}s{s}-{line}"),
                objects: draw(x, y, cell, th, t, s),
            });
        }
    }
    Group {
        name,
        cell,
        cols,
        from_x: cell.0 / 2,
        cases,
    }
}

impl Group {
    fn rows(&self) -> usize {
        self.cases.len().div_ceil(self.cols.max(1))
    }

    /// The grid's bottom-right corner.
    fn end(&self) -> (i32, i32) {
        (
            ORIGIN + self.cell.0 * self.cols as i32,
            ORIGIN + self.cell.1 * self.rows() as i32,
        )
    }

    fn fig(&self) -> String {
        let mut s = String::from(HEADER);
        let (ex, ey) = self.end();
        s.push_str(&mark(ORIGIN - MARK * 2, ORIGIN - MARK * 2));
        s.push_str(&mark(ex + MARK, ey + MARK));
        for c in &self.cases {
            s.push_str(&format!("# {}\n", c.name));
            s.push_str(&c.objects);
        }
        s
    }

    fn cells(&self) -> String {
        let mut s = format!(
            "# {}: case x0 y0 x1 y1 (Fig units); marks {} {} and {} {}, {MARK} square\n",
            self.name,
            ORIGIN - MARK * 2,
            ORIGIN - MARK * 2,
            self.end().0 + MARK,
            self.end().1 + MARK
        );
        for (i, c) in self.cases.iter().enumerate() {
            let (x, y) = corner(i, self.cols, self.cell);
            s.push_str(&format!(
                "{} {} {y} {} {}\n",
                c.name,
                x + self.from_x,
                x + self.cell.0,
                y + self.cell.1
            ));
        }
        s
    }
}

fn corner(i: usize, cols: usize, (w, h): (i32, i32)) -> (i32, i32) {
    let cols = cols.max(1);
    (ORIGIN + (i % cols) as i32 * w, ORIGIN + (i / cols) as i32 * h)
}

/// A filled black square with no outline, top-left at (x, y).
fn mark(x: i32, y: i32) -> String {
    let (a, b) = (x + MARK, y + MARK);
    format!("2 2 0 0 0 0 50 -1 20 0.000 0 0 -1 0 0 5\n\t {x} {y} {a} {y} {a} {b} {x} {b} {x} {y}\n")
}

/// A group whose cases each draw themselves at a cell corner.
type Draws = Vec<(String, Box<dyn Fn(i32, i32) -> String>)>;

fn group(name: &'static str, cell: (i32, i32), cols: usize, draws: Draws) -> Group {
    let cases = draws
        .into_iter()
        .enumerate()
        .map(|(i, (name, draw))| {
            let (x, y) = corner(i, cols, cell);
            Case {
                name,
                objects: draw(x, y),
            }
        })
        .collect();
    Group {
        name,
        cell,
        cols,
        from_x: 0,
        cases,
    }
}

/// A Fig line object (`sub`: 1 polyline, 2 box, 3 polygon, 4 arc-box).
#[derive(Clone, Copy)]
struct Line {
    sub: i32,
    style: i32,
    thickness: i32,
    pen: i32,
    fill: i32,
    depth: i32,
    area: i32,
    style_val: f64,
    join: i32,
    cap: i32,
    radius: i32,
}

const LINE: Line = Line {
    sub: 1,
    style: 0,
    thickness: 1,
    pen: 0,
    fill: 7,
    depth: 50,
    area: -1,
    style_val: 0.0,
    join: 0,
    cap: 0,
    radius: -1,
};

impl Line {
    fn draw(self, pts: &[(i32, i32)]) -> String {
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x} {y}")).collect();
        format!(
            "2 {} {} {} {} {} {} -1 {} {:.3} {} {} {} 0 0 {}\n\t {}\n",
            self.sub,
            self.style,
            self.thickness,
            self.pen,
            self.fill,
            self.depth,
            self.area,
            self.style_val,
            self.join,
            self.cap,
            self.radius,
            pts.len(),
            p.join(" ")
        )
    }

    /// A rectangle (closed: the first point again) inset `m` in a cell at (x, y) of size (w, h).
    fn rect(self, x: i32, y: i32, (w, h): (i32, i32), m: i32) -> String {
        let (a, b, c, d) = (x + m, y + m, x + w - m, y + h - m);
        self.draw(&[(a, b), (c, b), (c, d), (a, d), (a, b)])
    }
}

/// Line thickness, 0 to 15 (1/80 inch).
fn thickness_group() -> Group {
    let cell = (1800, 300);
    let draws: Draws = [0, 1, 2, 3, 4, 5, 6, 8, 10, 15]
        .into_iter()
        .map(|t| {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                let ym = y + cell.1 / 2;
                Line { thickness: t, ..LINE }.draw(&[(x + 150, ym), (x + cell.0 - 150, ym)])
            });
            (format!("th{t:02}"), f)
        })
        .collect();
    group("line-thickness", cell, 2, draws)
}

/// Line styles 0 to 5 (solid, dashed, dotted, dash-dotted, dash-double-dotted,
/// dash-triple-dotted), thin and thick, with a short and a long dash length.
fn style_group() -> Group {
    let cell = (1800, 300);
    let mut draws: Draws = Vec::new();
    for style in 0..=5 {
        for th in [1, 4] {
            let vals: &[f64] = if style == 0 { &[0.0] } else { &[4.0, 10.0] };
            for &sv in vals {
                let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                    let ym = y + cell.1 / 2;
                    Line {
                        style,
                        thickness: th,
                        style_val: sv,
                        ..LINE
                    }
                    .draw(&[(x + 150, ym), (x + cell.0 - 150, ym)])
                });
                draws.push((format!("ls{style}-th{th}-sv{sv:02.0}"), f));
            }
        }
    }
    group("line-styles", cell, 2, draws)
}

/// Cap styles (butt, round, projecting) times join styles (miter, round, bevel) on a thick
/// open zigzag.
fn caps_joins_group() -> Group {
    let cell = (1500, 900);
    let mut draws: Draws = Vec::new();
    for cap in 0..=2 {
        for join in 0..=2 {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                Line {
                    thickness: 10,
                    cap,
                    join,
                    ..LINE
                }
                .draw(&[(x + 300, y + 700), (x + 750, y + 200), (x + 1200, y + 700)])
            });
            draws.push((format!("cap{cap}-join{join}"), f));
        }
    }
    group("caps-joins", cell, 3, draws)
}

/// xfig's 32 standard colors as the pen of a thick line.
fn pen_colors_group() -> Group {
    let cell = (900, 300);
    let draws: Draws = (0..32)
        .map(|c| {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                let ym = y + cell.1 / 2;
                Line {
                    thickness: 8,
                    pen: c,
                    ..LINE
                }
                .draw(&[(x + 150, ym), (x + cell.0 - 150, ym)])
            });
            (format!("pen{c:02}"), f)
        })
        .collect();
    group("colors-pen", cell, 4, draws)
}

/// The 32 standard colors as the full fill of a box.
fn fill_colors_group() -> Group {
    let cell = (900, 600);
    let draws: Draws = (0..32)
        .map(|c| {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                Line {
                    sub: 2,
                    fill: c,
                    area: 20,
                    ..LINE
                }
                .rect(x, y, cell, 120)
            });
            (format!("fill{c:02}"), f)
        })
        .collect();
    group("colors-fill", cell, 4, draws)
}

/// Shades (0-20) and tints (21-40) of the default color, black, white, blue and red.
fn shades_group() -> Group {
    let cell = (750, 600);
    let mut draws: Draws = Vec::new();
    for (cname, color) in [("default", -1), ("black", 0), ("white", 7), ("blue", 1), ("red", 4)] {
        for area in [0, 5, 10, 15, 19, 20, 21, 25, 30, 35, 39, 40] {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                Line {
                    sub: 2,
                    fill: color,
                    area,
                    ..LINE
                }
                .rect(x, y, cell, 120)
            });
            draws.push((format!("{cname}-a{area:02}"), f));
        }
    }
    group("fills-shades", cell, 6, draws)
}

/// The 22 patterns (41-62), black on white and blue on yellow.
fn patterns_group() -> Group {
    let cell = (900, 750);
    let mut draws: Draws = Vec::new();
    for (cname, pen, fill) in [("black", 0, 7), ("blue", 1, 6)] {
        for area in 41..=62 {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                Line {
                    sub: 2,
                    pen,
                    fill,
                    area,
                    ..LINE
                }
                .rect(x, y, cell, 120)
            });
            draws.push((format!("{cname}-p{area}"), f));
        }
    }
    group("fills-patterns", cell, 4, draws)
}

/// Open arcs and pie wedges, both directions, thin and thick, pie wedges also filled.
fn arcs_group() -> Group {
    let cell = (1500, 1200);
    let mut draws: Draws = Vec::new();
    for (kind, sub) in [("open", 1), ("pie", 2)] {
        for dir in [0, 1] {
            for th in [1, 4] {
                let fills: &[i32] = if sub == 2 { &[-1, 20] } else { &[-1] };
                for &area in fills {
                    let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                        let (cx, cy, r) = (x + 750, y + 700, 450);
                        // Three points on the circle: left, top-ish, right (counterclockwise on
                        // screen through the bottom when dir is 1).
                        let (x1, y1) = (cx - r, cy);
                        let (x3, y3) = (cx + r, cy);
                        let (x2, y2) = if dir == 1 { (cx, cy + r) } else { (cx, cy - r) };
                        format!(
                            "5 {sub} 0 {th} 0 1 50 -1 {area} 0.000 0 {dir} 0 0 {cx}.000 {cy}.000 {x1} {y1} {x2} {y2} {x3} {y3}\n"
                        )
                    });
                    let fill = if area >= 0 { "-filled" } else { "" };
                    draws.push((format!("{kind}-dir{dir}-th{th}{fill}"), f));
                }
            }
        }
    }
    group("arcs", cell, 3, draws)
}

/// Circles and ellipses, turned, thin and thick, empty and filled.
fn ellipses_group() -> Group {
    let cell = (1500, 1200);
    let mut draws: Draws = Vec::new();
    let shapes: [(&str, i32, f64, i32, i32); 6] = [
        ("circle", 3, 0.0, 400, 400),
        ("ellipse", 1, 0.0, 600, 300),
        ("ellipse30", 1, 30.0, 600, 300),
        ("ellipse60", 1, 60.0, 600, 300),
        ("ellipse90", 1, 90.0, 600, 300),
        ("flat", 1, 0.0, 600, 60),
    ];
    for (name, sub, deg, rx, ry) in shapes {
        for (th, area) in [(1, -1), (4, -1), (1, 20)] {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                let (cx, cy) = (x + 750, y + 600);
                let a = deg.to_radians();
                format!(
                    "1 {sub} 0 {th} 0 2 50 -1 {area} 0.000 1 {a:.4} {cx} {cy} {rx} {ry} {cx} {cy} {} {cy}\n",
                    cx + rx
                )
            });
            let fill = if area >= 0 { "-filled" } else { "" };
            draws.push((format!("{name}-th{th}{fill}"), f));
        }
    }
    group("ellipses", cell, 3, draws)
}

/// Boxes, rounded boxes and polygons.
fn boxes_group() -> Group {
    let cell = (1500, 1050);
    let mut draws: Draws = Vec::new();
    for (th, area) in [(1, -1), (4, -1), (1, 20)] {
        let fill = if area >= 0 { "-filled" } else { "" };
        let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
            Line {
                sub: 2,
                thickness: th,
                fill: 3,
                area,
                ..LINE
            }
            .rect(x, y, cell, 150)
        });
        draws.push((format!("box-th{th}{fill}"), f));
        for r in [3, 8, 20] {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                Line {
                    sub: 4,
                    thickness: th,
                    fill: 3,
                    area,
                    radius: r,
                    ..LINE
                }
                .rect(x, y, cell, 150)
            });
            draws.push((format!("arcbox-r{r:02}-th{th}{fill}"), f));
        }
        let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
            // A five-pointed star: a polygon that crosses itself.
            let (cx, cy, r) = (f64::from(x + 750), f64::from(y + 525), 400.0);
            let mut pts: Vec<(i32, i32)> = (0..5)
                .map(|i| {
                    let a = std::f64::consts::FRAC_PI_2 + f64::from(i * 2) * std::f64::consts::TAU / 5.0;
                    ((cx + r * a.cos()).round() as i32, (cy - r * a.sin()).round() as i32)
                })
                .collect();
            pts.push(pts[0]);
            Line {
                sub: 3,
                thickness: th,
                fill: 3,
                area,
                ..LINE
            }
            .draw(&pts)
        });
        draws.push((format!("star-th{th}{fill}"), f));
    }
    group("boxes", cell, 5, draws)
}

/// The six spline kinds, thin and thick, the closed ones also filled.
fn splines_group() -> Group {
    let cell = (1800, 1050);
    let mut draws: Draws = Vec::new();
    // (name, sub type, closed, shape factor)
    let kinds: [(&str, i32, bool, f64); 6] = [
        ("open-approx", 0, false, 1.0),
        ("closed-approx", 1, true, 1.0),
        ("open-interp", 2, false, -1.0),
        ("closed-interp", 3, true, -1.0),
        ("open-x", 4, false, 0.5),
        ("closed-x", 5, true, -0.5),
    ];
    for (name, sub, closed, sf) in kinds {
        let fills: &[(i32, i32)] = if closed {
            &[(1, -1), (4, -1), (1, 20)]
        } else {
            &[(1, -1), (4, -1)]
        };
        for &(th, area) in fills {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                let pts = [
                    (x + 200, y + 800),
                    (x + 500, y + 200),
                    (x + 900, y + 750),
                    (x + 1300, y + 250),
                    (x + 1600, y + 700),
                ];
                let p: Vec<String> = pts.iter().map(|(a, b)| format!("{a} {b}")).collect();
                let n = pts.len();
                let shapes: Vec<String> = (0..n)
                    .map(|i| {
                        let end = !closed && (i == 0 || i == n - 1);
                        format!("{:.3}", if end { 0.0 } else { sf })
                    })
                    .collect();
                format!(
                    "3 {sub} 0 {th} 0 5 50 -1 {area} 0.000 0 0 0 {n}\n\t {}\n\t {}\n",
                    p.join(" "),
                    shapes.join(" ")
                )
            });
            let fill = if area >= 0 { "-filled" } else { "" };
            draws.push((format!("{name}-th{th}{fill}"), f));
        }
    }
    group("splines", cell, 3, draws)
}

/// Depth order: overlapping filled boxes at different depths, at equal depths (xfig's order:
/// file order within a kind, arcs, compounds, ellipses, lines, splines, texts), and a circle
/// tied with a box.
fn depths_group() -> Group {
    let cell = (1800, 1200);
    let square = |x: i32, y: i32, color: i32, depth: i32| {
        Line {
            sub: 2,
            fill: color,
            area: 20,
            depth,
            ..LINE
        }
        .draw(&[(x, y), (x + 700, y), (x + 700, y + 700), (x, y + 700), (x, y)])
    };
    let mut draws: Draws = Vec::new();
    for (name, d1, d2) in [("front-first", 40, 60), ("back-first", 60, 40), ("tie", 50, 50)] {
        let f: Box<dyn Fn(i32, i32) -> String> =
            Box::new(move |x, y| format!("{}{}", square(x + 200, y + 150, 4, d1), square(x + 600, y + 400, 1, d2)));
        draws.push((name.to_string(), f));
    }
    let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
        // An ellipse after a box in the file, at the same depth: xfig draws ellipses first.
        format!(
            "{}1 3 0 1 0 2 50 -1 20 0.000 1 0.0000 {} {} 400 400 {} {} {} {}\n",
            square(x + 200, y + 150, 4, 50),
            x + 1000,
            y + 750,
            x + 1000,
            y + 750,
            x + 1400,
            y + 750
        )
    });
    draws.push(("tie-ellipse-after-box".to_string(), f));
    group("depths", cell, 2, draws)
}

/// Text: justification, angle and size in two PostScript fonts.
fn text_group() -> Group {
    // Tall enough that text turned by 30° stays in its cell (right-justified text reaches down).
    let cell = (2700, 2100);
    let mut draws: Draws = Vec::new();
    for (fname, font) in [("times", 0), ("helvetica", 16)] {
        for (jname, just) in [("left", 0), ("center", 1), ("right", 2)] {
            for deg in [0, 30] {
                let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                    let a = f64::from(deg).to_radians();
                    let tx = x + [300, 1350, 2400][just as usize];
                    format!(
                        "4 {just} 0 50 -1 {font} 20 {a:.4} 4 240 1500 {tx} {} Fig text 123\\001\n",
                        y + 1000
                    )
                });
                draws.push((format!("{fname}-{jname}-a{deg:02}"), f));
            }
        }
    }
    group("text", cell, 2, draws)
}

/// LaTeX text (the special flag): xfig shows the source in the text's font, as RustFig does with
/// typesetting off; justification and angle as for any text.
fn latex_text_group() -> Group {
    let cell = (2700, 1500);
    let mut draws: Draws = Vec::new();
    for (name, src) in [
        ("math", "$x^2+y_1$"),
        ("command", "\\\\alpha\\\\cdot\\\\beta"),
        ("braces", "\\\\frac{a}{b}"),
    ] {
        for (jname, just) in [("left", 0), ("center", 1), ("right", 2)] {
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| {
                let tx = x + [300, 1350, 2400][just as usize];
                format!("4 {just} 0 50 -1 0 20 0.0000 6 240 1500 {tx} {} {src}\\001\n", y + 800)
            });
            draws.push((format!("{name}-{jname}"), f));
        }
    }
    group("latex-text", cell, 3, draws)
}

/// The picture every case of [`pictures_group`] shows: 8 × 6 pixels, four colored quadrants
/// (red top left, green top right, blue bottom left, yellow bottom right) and a black diagonal
/// from the top-left corner, so that a flip or a mirror shows.
fn picture_pixel(x: u32, y: u32) -> [u8; 3] {
    if x == y {
        return [0, 0, 0];
    }
    match (x < 4, y < 3) {
        (true, true) => [255, 0, 0],
        (false, true) => [0, 160, 0],
        (true, false) => [0, 0, 255],
        (false, false) => [255, 200, 0],
    }
}

const PICTURE_SIZE: (u32, u32) = (8, 6);

/// The picture files of [`pictures_group`], in `dir/pictures/`: PNG, GIF, PPM, XPM and XBM (black
/// where the color picture is dark: the diagonal and the blue quadrant).
fn write_pictures(dir: &Path) -> Result<(), String> {
    let dir = dir.join("pictures");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (w, h) = PICTURE_SIZE;
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb(picture_pixel(x, y)));
    for (name, format) in [
        ("quadrants.png", image::ImageFormat::Png),
        ("quadrants.gif", image::ImageFormat::Gif),
    ] {
        img.save_with_format(dir.join(name), format)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    ppm.extend_from_slice(img.as_raw());
    std::fs::write(dir.join("quadrants.ppm"), ppm).map_err(|e| format!("quadrants.ppm: {e}"))?;
    let colors = [
        ([0u8, 0, 0], '#'),
        ([255, 0, 0], 'r'),
        ([0, 160, 0], 'g'),
        ([0, 0, 255], 'b'),
        ([255, 200, 0], 'y'),
    ];
    let mut xpm = format!(
        "/* XPM */\nstatic char *quadrants[] = {{\n\"{w} {h} {} 1\",\n",
        colors.len()
    );
    for (c, k) in colors {
        xpm.push_str(&format!("\"{k} c #{:02x}{:02x}{:02x}\",\n", c[0], c[1], c[2]));
    }
    for y in 0..h {
        let row: String = (0..w)
            .map(|x| {
                colors
                    .iter()
                    .find(|(c, _)| *c == picture_pixel(x, y))
                    .map_or('#', |(_, k)| *k)
            })
            .collect();
        xpm.push_str(&format!("\"{row}\"{}\n", if y + 1 < h { "," } else { "};" }));
    }
    write(&dir.join("quadrants.xpm"), &xpm)?;
    // XBM: rows of bytes, least significant bit first; a set bit is drawn in the pen color.
    let mut bytes = Vec::new();
    for y in 0..h {
        let mut b = 0u8;
        for x in 0..w {
            let p = picture_pixel(x, y);
            if p == [0, 0, 0] || p == [0, 0, 255] {
                b |= 1 << x;
            }
        }
        bytes.push(format!("0x{b:02x}"));
    }
    let xbm = format!(
        "#define quadrants_width {w}\n#define quadrants_height {h}\nstatic unsigned char quadrants_bits[] = {{\n   {}}};\n",
        bytes.join(", ")
    );
    write(&dir.join("quadrants.xbm"), &xbm)
}

/// Pictures: each format as it is and flipped (xfig's flip flag: turned about the diagonal from
/// the first corner), and the PNG with its corners given in other orders (mirrored, turned).
fn pictures_group() -> Group {
    let cell = (2100, 1800);
    fn picture(x: i32, y: i32, file: &str, flipped: i32, order: usize) -> String {
        let (w, h) = (1600, 1200);
        let (a, b, c, d) = (x + 250, y + 300, x + 250 + w, y + 300 + h);
        let corners = [(a, b), (c, b), (c, d), (a, d)];
        let mut pts: Vec<(i32, i32)> = (0..4).map(|k| corners[(k + order) % 4]).collect();
        if order >= 4 {
            // Mirrored: the corners the other way round.
            pts = vec![(c, b), (a, b), (a, d), (c, d)];
        }
        pts.push(pts[0]);
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x} {y}")).collect();
        format!(
            "2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t{flipped} pictures/{file}\n\t {}\n",
            p.join(" ")
        )
    }
    let mut draws: Draws = Vec::new();
    for ext in ["png", "gif", "ppm", "xpm", "xbm"] {
        for flipped in [0, 1] {
            let file = format!("quadrants.{ext}");
            let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| picture(x, y, &file, flipped, 0));
            draws.push((format!("{ext}{}", if flipped == 1 { "-flipped" } else { "" }), f));
        }
    }
    for (name, order) in [("png-turned", 1usize), ("png-upside-down", 2), ("png-mirrored", 4)] {
        let f: Box<dyn Fn(i32, i32) -> String> = Box::new(move |x, y| picture(x, y, "quadrants.png", 0, order));
        draws.push((name.to_string(), f));
    }
    group("pictures", cell, 3, draws)
}

fn groups() -> Vec<Group> {
    vec![
        arrow_group("arrows-polyline", polyline_arrow),
        arrow_group("arrows-arc", arc_arrow),
        arrow_group("arrows-spline", spline_arrow),
        thickness_group(),
        style_group(),
        caps_joins_group(),
        pen_colors_group(),
        fill_colors_group(),
        shades_group(),
        patterns_group(),
        arcs_group(),
        ellipses_group(),
        boxes_group(),
        splines_group(),
        depths_group(),
        text_group(),
        pictures_group(),
        latex_text_group(),
    ]
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let dir = root.join("tests/features");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let filter = std::env::var("XFIG_FEATURES_FILTER").unwrap_or_default();
    let groups: Vec<Group> = groups().into_iter().filter(|g| g.name.contains(&filter)).collect();
    write_pictures(&dir)?;
    for g in &groups {
        write(&dir.join(format!("{}.fig", g.name)), &g.fig())?;
        write(&dir.join(format!("{}.cells", g.name)), &g.cells())?;
    }
    println!("features: {} groups written to {}", groups.len(), dir.display());
    if args.first().map(String::as_str) == Some("capture") {
        capture(&dir, &groups)?;
        capture_c(&dir, &groups)?;
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

// ---- capture ----

struct Xvfb(std::process::Child);

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn capture(dir: &Path, groups: &[Group]) -> Result<(), String> {
    let xfig = std::env::var_os("XFIG_BIN").map_or_else(
        || PathBuf::from("/opt/homebrew/Cellar/xfig/3.2.9a/bin/xfig"),
        PathBuf::from,
    );
    if !xfig.is_file() {
        return Err(format!("xfig not found at {}", xfig.display()));
    }
    let px = |fig: i32| (f64::from(fig) * f64::from(ZOOM) * 80.0 / 1200.0).ceil() as u32;
    let (w, h) = groups
        .iter()
        .map(|g| g.end())
        .fold((0, 0), |a, e| (a.0.max(e.0), a.1.max(e.1)));
    // The canvas plus xfig's panels around it.
    let (sw, sh) = (px(w + 2 * ORIGIN) + 300, px(h + 2 * ORIGIN) + 300);
    let x11 = "/opt/X11/bin";
    let path = format!("{x11}:{}", std::env::var("PATH").unwrap_or_default());
    let number = DISPLAY.rsplit(':').next().unwrap_or("93");
    // TCP: Xvfb cannot make /tmp/.X11-unix without root on macOS.
    let _xvfb = Xvfb(
        Command::new("Xvfb")
            .args([
                &format!(":{number}"),
                "-listen",
                "tcp",
                "-nolisten",
                "unix",
                "-screen",
                "0",
            ])
            .arg(format!("{sw}x{sh}x24"))
            .env("PATH", &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Xvfb: {e}"))?,
    );
    let home = std::env::temp_dir().join("rustfig-features-home");
    let _ = std::fs::create_dir_all(&home);
    for _ in 0..50 {
        if shot(&path).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    for g in groups {
        let fig = dir.join(format!("{}.fig", g.name));
        let mut child = Command::new(&xfig)
            .args(["-geometry", &format!("{sw}x{sh}+0+0"), "-zoom", &ZOOM.to_string()])
            .arg(&fig)
            .env("DISPLAY", DISPLAY)
            .env("HOME", &home)
            .env("PATH", &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("xfig: {e}"))?;
        // Wait until two screenshots in a row show both marks in the same place.
        let mut last: Option<(Marks, image::RgbImage)> = None;
        let mut found = None;
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let Ok(img) = shot(&path) else { continue };
            let Some(m) = find_marks(&image::DynamicImage::ImageRgb8(img.clone()).to_luma8()) else {
                continue;
            };
            if last.as_ref().is_some_and(|(l, _)| *l == m) {
                found = Some((m, img));
                break;
            }
            last = Some((m, img));
        }
        let _ = child.kill();
        let _ = child.wait();
        let (marks, img) = found.ok_or_else(|| format!("{}: xfig did not show both marks", g.name))?;
        cut(&dir.join("xfig").join(g.name), g, marks, &img)?;
        println!("features: {}: {} cells from xfig", g.name, g.cases.len());
    }
    Ok(())
}

/// Every case's cell of `img` (where `marks` are) as `<out>/<case>.png`.
fn cut(out: &Path, g: &Group, marks: Marks, img: &image::RgbImage) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let map = marks.mapping(g);
    for (i, c) in g.cases.iter().enumerate() {
        let (x, y) = corner(i, g.cols, g.cell);
        let (x0, y0) = map(x + g.from_x, y);
        let (x1, y1) = map(x + g.cell.0, y + g.cell.1);
        let cell = image::imageops::crop_imm(img, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)).to_image();
        let p = out.join(format!("{}.png", c.name));
        cell.save(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

/// The second opinion: C fig2dev 3.2.9a's EPS of each group, turned into PDF and drawn by poppler
/// at the captures' scale, cut the same way into `tests/features/c/<group>/<case>.png`.
fn capture_c(dir: &Path, groups: &[Group]) -> Result<(), String> {
    let c = std::env::var_os("FIG2DEV_C").map_or_else(
        || PathBuf::from("/opt/homebrew/Cellar/fig2dev/3.2.9a/bin/fig2dev"),
        PathBuf::from,
    );
    if !c.is_file() {
        return Err(format!("C fig2dev not found at {}", c.display()));
    }
    let tmp = std::env::temp_dir().join("rustfig-features-c");
    let _ = std::fs::create_dir_all(&tmp);
    for g in groups {
        let eps = tmp.join(format!("{}.eps", g.name));
        let pgm = tmp.join(format!("{}.ppm", g.name));
        let ok = Command::new(&c)
            .args(["-L", "eps"])
            .arg(dir.join(format!("{}.fig", g.name)))
            .arg(&eps)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err(format!("{}: C fig2dev failed", g.name));
        }
        // EPS to PDF (ghostscript keeps patterns as patterns there), drawn by poppler: it draws
        // what the PostScript defines, where ghostscript's own bitmaps widen pattern lines.
        let pdf = tmp.join(format!("{}.pdf", g.name));
        let ok = Command::new("gs")
            .args([
                "-q",
                "-dSAFER",
                "-dBATCH",
                "-dNOPAUSE",
                "-sDEVICE=pdfwrite",
                "-dPDFSETTINGS=/prepress",
                "-dAutoRotatePages=/None",
                "-dEPSCrop",
            ])
            .arg(format!("-sOutputFile={}", pdf.display()))
            .arg(&eps)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err(format!("{}: ghostscript failed", g.name));
        }
        let dpi = ZOOM * 80;
        let root = pgm.with_extension("");
        let ok = Command::new("pdftoppm")
            .args(["-r", &dpi.to_string(), "-singlefile"])
            .arg(&pdf)
            .arg(&root)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err(format!("{}: pdftoppm failed", g.name));
        }
        let img = image::open(&pgm)
            .map_err(|e| format!("{}: {e}", pgm.display()))?
            .to_rgb8();
        let gray = image::DynamicImage::ImageRgb8(img.clone()).to_luma8();
        let marks = find_marks_in(&gray, false).ok_or_else(|| format!("{}: no marks in C's drawing", g.name))?;
        cut(&dir.join("c").join(g.name), g, marks, &img)?;
        println!("features: {}: {} cells from C fig2dev", g.name, g.cases.len());
    }
    Ok(())
}

/// The whole screen.
fn shot(path: &str) -> Result<image::RgbImage, String> {
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!("xwd -root -display {DISPLAY} | xwdtopnm 2>/dev/null"))
        .env("PATH", path)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("no screenshot".into());
    }
    image::load_from_memory(&out.stdout)
        .map(|i| i.to_rgb8())
        .map_err(|e| e.to_string())
}

/// The two registration marks: their bounding boxes in pixels.
#[derive(Debug, PartialEq, Clone, Copy)]
struct Marks {
    first: (u32, u32, u32, u32),
    last: (u32, u32, u32, u32),
}

impl Marks {
    /// Fig units to pixels, from the marks' known places.
    fn mapping(self, g: &Group) -> impl Fn(i32, i32) -> (u32, u32) {
        let (ex, ey) = g.end();
        let (fx0, fy0) = (f64::from(ORIGIN - MARK * 2), f64::from(ORIGIN - MARK * 2));
        let (fx1, fy1) = (f64::from(ex + MARK * 2), f64::from(ey + MARK * 2));
        let (px0, py0) = (f64::from(self.first.0), f64::from(self.first.1));
        let (px1, py1) = (f64::from(self.last.2 + 1), f64::from(self.last.3 + 1));
        let sx = (px1 - px0) / (fx1 - fx0);
        let sy = (py1 - py0) / (fy1 - fy0);
        move |x, y| {
            let x = px0 + (f64::from(x) - fx0) * sx;
            let y = py0 + (f64::from(y) - fy0) * sy;
            (x.round().max(0.0) as u32, y.round().max(0.0) as u32)
        }
    }
}

/// Solid black squares at least `min` pixels on a side: the first and the last one in reading
/// order (xfig's panels have no such squares; its buttons are gray and outlined).
fn find_marks(img: &image::GrayImage) -> Option<Marks> {
    find_marks_in(img, true)
}

fn find_marks_in(img: &image::GrayImage, skip_panel: bool) -> Option<Marks> {
    let min = (f64::from(MARK) * f64::from(ZOOM) * 80.0 / 1200.0 * 0.8) as u32;
    let (w, h) = img.dimensions();
    let black = |x: u32, y: u32| x < w && y < h && img.get_pixel(x, y).0[0] < 60;
    let mut found = Vec::new();
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            if black(x, y) && !black(x.wrapping_sub(1), y) && !black(x, y.wrapping_sub(1)) {
                let mut x1 = x;
                while black(x1 + 1, y) {
                    x1 += 1;
                }
                let mut y1 = y;
                while black(x, y1 + 1) {
                    y1 += 1;
                }
                let solid = x1 - x + 1 >= min
                    && y1 - y + 1 >= min
                    && (x1 - x).abs_diff(y1 - y) <= 2
                    && (y..=y1).all(|yy| (x..=x1).all(|xx| black(xx, yy)));
                // Left of the canvas, xfig's mode panel has a black color button (C's drawings
                // start with the first mark at the corner: `skip_panel` is false there).
                if solid && (!skip_panel || (x > 80 && y > 80)) {
                    found.push((x, y, x1, y1));
                }
                x = x1 + 1;
                continue;
            }
            x += 1;
        }
        y += 1;
    }
    Some(Marks {
        first: *found.first()?,
        last: *found.last().filter(|l| Some(*l) != found.first())?,
    })
}
