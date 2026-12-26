//! The Plot dialog (plan E12): what to draw (a function, a parametric curve
//! or data from a file), its ranges and sampling, axes and labels. "Plot"
//! runs `plot.add` (a new plot where the Plot mode's drag placed it) or
//! `plot.update` (a plot being edited); the dialog only collects fields.

use crate::App;
use rustfig_engine::plot::{self, AxesKind, NumFormat, PlotMode, PlotSpec, TickDir, TickSide, TickSpec};
use serde_json::{json, Value};

/// The dialog's fields as text; they stay between uses.
#[derive(Debug, Clone)]
pub struct PlotDialog {
    pub open: bool,
    /// The plot compound being edited (`None`: a new plot).
    pub edit: Option<u64>,
    /// Where a new plot goes: x, y, width, height (Fig units).
    pub frame: Option<[f64; 4]>,
    /// The edited plot's curve list (scripts make it): the fields edit the
    /// first curve, the others stay as they are.
    pub curves: Vec<plot::CurveSpec>,
    pub mode: PlotMode,
    pub expr: String,
    pub xt: String,
    pub yt: String,
    pub file: String,
    pub xcol: String,
    pub ycol: String,
    pub xmin: String,
    pub xmax: String,
    pub ymin: String,
    pub ymax: String,
    pub tmin: String,
    pub tmax: String,
    pub samples: String,
    pub frame_box: bool,
    /// Where the axes stand: the frame's edges, crossing at the origin, none.
    pub axes: AxesKind,
    pub axis_arrows: bool,
    pub grid: bool,
    pub grid_minor: bool,
    /// `dotted`, `dashed` or `solid`.
    pub grid_style: String,
    pub log_x: bool,
    pub log_y: bool,
    pub xlabel: String,
    pub ylabel: String,
    pub latex: bool,
    pub latex_numbers: bool,
    /// Points; empty: the attribute panel's font size.
    pub font_size: String,
    pub xticks: TickFields,
    pub yticks: TickFields,
    /// The curve's filled area (Q3).
    pub fill: FillFields,
    /// Lines, bars or stems, and error bars (Q4).
    pub style: plot::CurveStyle,
    pub bar_width: String,
    pub baseline: String,
    /// The data column with the error values (empty: none).
    pub yerr_col: String,
    pub err_cap: String,
    /// Field lines (Q5): start points `x, y; x, y`, steps each way and the
    /// step length (empty: automatic).
    pub starts: String,
    pub field_steps: String,
    pub field_step: String,
    /// Also draw the derivative and the integral of the first curve.
    pub derivative: bool,
    pub integral: bool,
    /// The last error, shown in the dialog.
    pub error: String,
}

/// What a curve's area is filled up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillMode {
    None,
    /// The horizontal line y = `y`.
    Baseline,
    /// Another curve of the plot.
    Curve,
}

/// The fill settings of the first curve as typed.
#[derive(Debug, Clone)]
pub struct FillFields {
    pub mode: FillMode,
    pub y: String,
    pub curve: String,
    /// A color number (empty: the curve's).
    pub color: String,
    /// 0 black ... 20 full color ... 40 white.
    pub density: String,
}

impl Default for FillFields {
    fn default() -> Self {
        FillFields::from_spec(None)
    }
}

impl FillFields {
    fn from_spec(f: Option<&plot::CurveFill>) -> FillFields {
        let d = plot::CurveFill::default();
        let g = f.unwrap_or(&d);
        FillFields {
            mode: match f {
                None => FillMode::None,
                Some(f) if f.curve.is_some() => FillMode::Curve,
                Some(_) => FillMode::Baseline,
            },
            y: num(Some(g.y)),
            curve: g.curve.map(|c| c.to_string()).unwrap_or_else(|| "2".into()),
            color: g.color.as_ref().map(|c| c.0.clone()).unwrap_or_default(),
            density: g.density.to_string(),
        }
    }

    fn spec(&self) -> Result<Option<plot::CurveFill>, String> {
        if self.mode == FillMode::None {
            return Ok(None);
        }
        let whole = |t: &str, name: &str| -> Result<i32, String> {
            t.trim()
                .parse()
                .map_err(|_| format!("Fill {name} must be a whole number"))
        };
        Ok(Some(plot::CurveFill {
            curve: if self.mode == FillMode::Curve {
                Some(whole(&self.curve, "curve")?.max(0) as usize)
            } else {
                None
            },
            y: PlotDialog::value(&self.y, "Fill y")?.as_f64().unwrap_or(0.0),
            color: if self.color.trim().is_empty() {
                None
            } else {
                Some(plot::PlotColor(self.color.trim().to_string()))
            },
            density: whole(&self.density, "density")?,
        }))
    }
}

/// The tick settings of one axis as typed.
#[derive(Debug, Clone)]
pub struct TickFields {
    pub manual: bool,
    pub first: String,
    pub step: String,
    pub count: String,
    pub minor: String,
    pub length: String,
    pub dir: TickDir,
    /// The frame's edge the ticks and numbers stand on.
    pub side: TickSide,
    pub format: NumFormat,
    pub decimals: String,
    pub ticks: bool,
    pub numbers: bool,
    /// The power of ten the numbers are divided by (empty: none).
    pub scale: String,
    pub comma: bool,
    /// Own labels, one per line: the position, a space, the text.
    pub labels: String,
    /// Angle of the numbers in degrees.
    pub rotate: String,
}

impl TickFields {
    fn from_spec(t: &TickSpec) -> TickFields {
        TickFields {
            manual: t.manual,
            first: num(t.first),
            step: num(t.step),
            count: t.count.map(|c| c.to_string()).unwrap_or_default(),
            minor: t.minor.map(|c| c.to_string()).unwrap_or_default(),
            length: num(Some(t.length)),
            dir: t.dir,
            side: t.side,
            format: t.format,
            decimals: t.decimals.to_string(),
            ticks: t.ticks,
            numbers: t.numbers,
            scale: t.scale.map(|e| e.to_string()).unwrap_or_default(),
            comma: t.comma,
            labels: t
                .labels
                .iter()
                .map(|(v, text)| format!("{} {text}", num(Some(*v))))
                .collect::<Vec<_>>()
                .join("\n"),
            rotate: num(Some(t.rotate)),
        }
    }

    /// The own labels typed: a position (an expression such as `pi/2`
    /// works), a space and the text, one per line.
    fn label_list(&self, axis: &str) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for line in self.labels.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let (pos, text) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let v = PlotDialog::value(pos, &format!("{axis} ticks: own label position {pos:?}"))?;
            if v.is_null() {
                return Err(format!("{axis} ticks: an own label needs a position"));
            }
            out.push(json!([v, text.trim()]));
        }
        Ok(out)
    }

    fn params(&self, axis: &str) -> Result<Value, String> {
        let opt_whole = |t: &str, name: &str| -> Result<Value, String> {
            if t.trim().is_empty() {
                Ok(Value::Null)
            } else {
                PlotDialog::whole(t, &format!("{axis} ticks: {name}")).map(|v| json!(v))
            }
        };
        let opt_int = |t: &str, name: &str| -> Result<Value, String> {
            if t.trim().is_empty() {
                Ok(Value::Null)
            } else {
                t.trim()
                    .parse::<i32>()
                    .map(|v| json!(v))
                    .map_err(|_| format!("{axis} ticks: {name} must be a whole number"))
            }
        };
        Ok(json!({
            "manual": self.manual,
            "first": PlotDialog::value(&self.first, &format!("{axis} ticks: first tick"))?,
            "step": PlotDialog::value(&self.step, &format!("{axis} ticks: step"))?,
            "count": opt_whole(&self.count, "count")?,
            "minor": opt_whole(&self.minor, "minor ticks")?,
            "length": PlotDialog::value(&self.length, &format!("{axis} ticks: length"))?
                .as_f64().unwrap_or(105.0),
            "dir": self.dir,
            "side": self.side,
            "format": self.format,
            "decimals": PlotDialog::whole(&self.decimals, &format!("{axis} ticks: decimals"))?,
            "ticks": self.ticks,
            "numbers": self.numbers,
            "scale": opt_int(&self.scale, "scale")?,
            "comma": self.comma,
            "labels": self.label_list(axis)?,
            "rotate": PlotDialog::value(&self.rotate, &format!("{axis} ticks: rotation"))?
                .as_f64().unwrap_or(0.0),
        }))
    }
}

fn tick_section(ui: &mut egui::Ui, axis: &str, t: &mut TickFields) {
    egui::CollapsingHeader::new(format!("{axis} axis tick settings"))
        .id_salt(format!("plot_ticks_{axis}"))
        .show(ui, |ui| {
            egui::Grid::new(format!("plot_tick_grid_{axis}"))
                .num_columns(2)
                .min_col_width(LABEL_W)
                .show(ui, |ui| {
                    ui.label("Placement:");
                    ui.checkbox(&mut t.manual, "Manual (empty fields are automatic)");
                    ui.end_row();
                    ui.label("");
                    ui.add_enabled_ui(t.manual, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("first");
                            field(ui, &format!("{axis} tick first"), &mut t.first, 55.0);
                            ui.label("step");
                            field(ui, &format!("{axis} tick step"), &mut t.step, 55.0);
                            ui.label("or count");
                            field(ui, &format!("{axis} tick count"), &mut t.count, 35.0);
                        });
                    });
                    ui.end_row();
                    ui.label("Minor per major:");
                    ui.horizontal(|ui| {
                        field(ui, &format!("{axis} tick minor"), &mut t.minor, 30.0);
                        ui.label("(0-9)   Length:");
                        field(ui, &format!("{axis} tick length"), &mut t.length, 50.0);
                    });
                    ui.end_row();
                    ui.label("Direction:");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut t.dir, TickDir::In, "in");
                        ui.radio_value(&mut t.dir, TickDir::Out, "out");
                        ui.radio_value(&mut t.dir, TickDir::Both, "both");
                    });
                    ui.end_row();
                    // Frame axes: which edge carries the ticks and numbers.
                    ui.label("Side:");
                    ui.horizontal(|ui| {
                        let (normal, opposite) = if axis == "x" {
                            ("bottom", "top")
                        } else {
                            ("left", "right")
                        };
                        ui.radio_value(&mut t.side, TickSide::Normal, normal);
                        ui.radio_value(&mut t.side, TickSide::Opposite, opposite);
                        ui.radio_value(&mut t.side, TickSide::Both, "both");
                    });
                    ui.end_row();
                    ui.label("Number format:");
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut t.format, NumFormat::Auto, "automatic");
                        ui.radio_value(&mut t.format, NumFormat::Fixed, "decimals");
                        field(ui, &format!("{axis} tick decimals"), &mut t.decimals, 25.0);
                        ui.radio_value(&mut t.format, NumFormat::Scientific, "scientific");
                        ui.radio_value(&mut t.format, NumFormat::Pi, "multiples of \u{3c0}");
                    });
                    ui.end_row();
                    ui.label("Scale factor:");
                    ui.horizontal(|ui| {
                        ui.label("numbers \u{d7} 10^");
                        field(ui, &format!("{axis} tick scale"), &mut t.scale, 35.0);
                        ui.label("(e.g. 3: 2000 shows as 2, with \u{d7}10^3 at the axis end)");
                    });
                    ui.end_row();
                    ui.label("Written:");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut t.comma, "decimal comma");
                        ui.label("Rotate numbers by");
                        field(ui, &format!("{axis} tick rotate"), &mut t.rotate, 35.0);
                        ui.label("degrees");
                    });
                    ui.end_row();
                    ui.label("Own labels:");
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut t.labels)
                            .desired_rows(2)
                            .desired_width(260.0)
                            .hint_text("1 Mon\n2 Tue   (position, text)"),
                    );
                    r.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, format!("{axis} tick labels"))
                    });
                    ui.end_row();
                });
            ui.weak("Log axis: the step counts decades; minor ticks are at 2 to n+1 times a decade.");
        });
}

/// Width of the label column of every grid in the dialog.
const LABEL_W: f32 = 100.0;

/// A bold group heading.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).strong());
    ui.separator();
}

fn num(v: Option<f64>) -> String {
    v.map(|v| {
        let s = format!("{v:.9}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    })
    .unwrap_or_default()
}

impl Default for PlotDialog {
    fn default() -> Self {
        let mut d = PlotDialog {
            open: false,
            edit: None,
            frame: None,
            mode: PlotMode::Function,
            expr: String::new(),
            xt: String::new(),
            yt: String::new(),
            file: String::new(),
            xcol: String::new(),
            ycol: String::new(),
            xmin: String::new(),
            xmax: String::new(),
            ymin: String::new(),
            ymax: String::new(),
            tmin: String::new(),
            tmax: String::new(),
            samples: String::new(),
            frame_box: true,
            axes: AxesKind::Frame,
            axis_arrows: true,
            grid: false,
            grid_minor: false,
            grid_style: "dotted".into(),
            log_x: false,
            log_y: false,
            xlabel: String::new(),
            ylabel: String::new(),
            latex: false,
            latex_numbers: false,
            font_size: String::new(),
            xticks: TickFields::from_spec(&TickSpec::default()),
            yticks: TickFields::from_spec(&TickSpec::default()),
            fill: FillFields::default(),
            style: plot::CurveStyle::Line,
            bar_width: "0.8".into(),
            baseline: "0".into(),
            yerr_col: String::new(),
            err_cap: "60".into(),
            starts: String::new(),
            field_steps: "400".into(),
            field_step: String::new(),
            derivative: false,
            integral: false,
            error: String::new(),
            curves: Vec::new(),
        };
        d.load(&PlotSpec::default());
        d
    }
}

impl PlotDialog {
    fn load(&mut self, s: &PlotSpec) {
        self.mode = s.mode;
        self.expr = s.expr.clone();
        self.xt = s.xt.clone();
        self.yt = s.yt.clone();
        self.file = s.file.clone();
        self.xcol = s.xcol.to_string();
        self.ycol = s.ycol.to_string();
        self.xmin = num(s.xmin);
        self.xmax = num(s.xmax);
        self.ymin = num(s.ymin);
        self.ymax = num(s.ymax);
        self.tmin = num(s.tmin);
        self.tmax = num(s.tmax);
        self.samples = s.samples.to_string();
        self.frame_box = s.frame;
        self.axes = s.axes_kind();
        self.axis_arrows = s.axis_arrows;
        self.grid = s.grid;
        self.grid_minor = s.grid_minor;
        self.grid_style = s.grid_style.clone().unwrap_or_else(|| "dotted".into());
        self.log_x = s.log_x;
        self.log_y = s.log_y;
        self.xlabel = s.xlabel.clone();
        self.ylabel = s.ylabel.clone();
        self.latex = s.latex;
        self.latex_numbers = s.latex_numbers;
        self.font_size = s.font_size.map(|f| num(Some(f))).unwrap_or_default();
        self.xticks = TickFields::from_spec(&s.xticks);
        self.yticks = TickFields::from_spec(&s.yticks);
        self.error.clear();
        self.curves = s.curves.clone();
        self.fill = FillFields::from_spec(s.curves.first().and_then(|c| c.fill.as_ref()));
        let c = s.curves.first().cloned().unwrap_or_default();
        self.style = c.style;
        self.bar_width = num(Some(c.bar_width));
        self.baseline = num(Some(c.baseline));
        self.yerr_col = if c.yerr_col == 0 {
            String::new()
        } else {
            c.yerr_col.to_string()
        };
        self.err_cap = num(Some(c.err_cap));
        self.starts = c
            .starts
            .iter()
            .map(|p| format!("{}, {}", num(Some(p[0])), num(Some(p[1]))))
            .collect::<Vec<_>>()
            .join("; ");
        self.field_steps = c.field_steps.to_string();
        self.field_step = num(c.field_step);
        let derived = |m: PlotMode| s.curves.iter().skip(1).any(|c| c.mode == Some(m) && c.of == Some(1));
        self.derivative = derived(PlotMode::Derivative);
        self.integral = derived(PlotMode::Integral);
        if let Some(c) = s.curves.first() {
            self.mode = c.mode();
            self.expr = c.expr.clone();
            self.xt = c.xt.clone();
            self.yt = c.yt.clone();
            self.file = c.file.clone();
            self.xcol = c.xcol.to_string();
            self.ycol = c.ycol.to_string();
            self.tmin = num(c.tmin);
            self.tmax = num(c.tmax);
            self.samples = c.samples.unwrap_or(s.samples).to_string();
        }
    }

    /// Open for a new plot in `frame` (x, y, width, height), keeping the
    /// fields of the last use.
    pub fn open_new(&mut self, frame: Option<[f64; 4]>) {
        self.open = true;
        self.edit = None;
        self.frame = frame;
        self.curves.clear();
        self.error.clear();
    }

    /// Open on the plot `id` with its kept parameters.
    pub fn open_edit(&mut self, app_result: &Value, id: u64) {
        if let Some(spec) = app_result.get("spec").and_then(|v| PlotSpec::from_value(v).ok()) {
            self.load(&spec);
            self.open = true;
            self.edit = Some(id);
            self.frame = None;
        }
    }

    /// A range field: empty fits the data; an expression such as `2*pi` works.
    fn value(text: &str, name: &str) -> Result<Value, String> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(Value::Null);
        }
        let f = plot::parse(t, &[]).map_err(|e| format!("{name}: {e}"))?;
        let v = f.eval(&[]);
        if v.is_finite() {
            Ok(json!(v))
        } else {
            Err(format!("{name} is not a number"))
        }
    }

    /// The font size field: empty is the attribute panel's (`null`).
    fn font_size_value(&self) -> Result<Value, String> {
        let t = self.font_size.trim();
        if t.is_empty() {
            return Ok(Value::Null);
        }
        match t.parse::<f64>() {
            Ok(v) if (6.0..=72.0).contains(&v) => Ok(json!(v)),
            _ => Err("Font size: points from 6 to 72, or empty for the attribute panel's".into()),
        }
    }

    fn whole(text: &str, name: &str) -> Result<u64, String> {
        text.trim()
            .parse()
            .map_err(|_| format!("{name} must be a whole number"))
    }

    /// The field lines' start points typed as `x, y; x, y`.
    fn start_list(&self) -> Result<Vec<[f64; 2]>, String> {
        let mut out = Vec::new();
        for pair in self.starts.split(';').map(str::trim).filter(|t| !t.is_empty()) {
            let (a, b) = pair
                .split_once(',')
                .ok_or_else(|| format!("Start point {pair:?}: write x, y"))?;
            let (a, b) = (Self::value(a, "Start x")?, Self::value(b, "Start y")?);
            match (a.as_f64(), b.as_f64()) {
                (Some(a), Some(b)) => out.push([a, b]),
                _ => return Err(format!("Start point {pair:?}: write x, y")),
            }
        }
        Ok(out)
    }

    /// The parameters of `plot.add` or `plot.update`; an error names the
    /// field to fix.
    pub fn params(&self) -> Result<Value, String> {
        let mut p = json!({
            "mode": self.mode,
            "expr": self.expr,
            "xt": self.xt,
            "yt": self.yt,
            "file": self.file,
            "xcol": Self::whole(&self.xcol, "The x column")?,
            "ycol": Self::whole(&self.ycol, "The y column")?,
            "xmin": Self::value(&self.xmin, "x from")?,
            "xmax": Self::value(&self.xmax, "x to")?,
            "ymin": Self::value(&self.ymin, "y from")?,
            "ymax": Self::value(&self.ymax, "y to")?,
            "tmin": Self::value(&self.tmin, "t from")?,
            "tmax": Self::value(&self.tmax, "t to")?,
            "samples": Self::whole(&self.samples, "Samples")?,
            "frame": self.frame_box,
            "axes": self.axes,
            "axis_arrows": self.axis_arrows,
            "grid": self.grid,
            "grid_minor": self.grid_minor,
            "grid_style": self.grid_style,
            "log_x": self.log_x,
            "log_y": self.log_y,
            "xlabel": self.xlabel,
            "ylabel": self.ylabel,
            "latex": self.latex,
            "latex_numbers": self.latex_numbers,
            "font_size": self.font_size_value()?,
            "xticks": self.xticks.params("x")?,
            "yticks": self.yticks.params("y")?,
        });
        // A curve list: the fields are its first curve (also when a setting
        // only a curve has is used).
        let fill = self.fill.spec()?;
        let yerr_col = if self.yerr_col.trim().is_empty() {
            0
        } else {
            Self::whole(&self.yerr_col, "The error column")? as usize
        };
        let list = if self.curves.is_empty()
            && (fill.is_some()
                || self.style != plot::CurveStyle::Line
                || yerr_col > 0
                || self.mode == PlotMode::Field
                || self.derivative
                || self.integral)
        {
            vec![plot::CurveSpec::default()]
        } else {
            self.curves.clone()
        };
        if let Some((first, rest)) = list.split_first() {
            let mut c = first.clone();
            c.fill = fill;
            c.style = self.style;
            c.bar_width = Self::value(&self.bar_width, "Bar width")?.as_f64().unwrap_or(0.8);
            c.baseline = Self::value(&self.baseline, "Baseline")?.as_f64().unwrap_or(0.0);
            c.yerr_col = yerr_col;
            c.err_cap = Self::value(&self.err_cap, "Cap width")?.as_f64().unwrap_or(60.0);
            c.mode = Some(self.mode);
            if c.file != self.file || self.mode != PlotMode::Data {
                c.points.clear();
                c.yerr.clear();
            }
            c.expr = self.expr.clone();
            c.xt = self.xt.clone();
            c.yt = self.yt.clone();
            c.file = self.file.clone();
            c.xcol = p["xcol"].as_u64().unwrap_or(1) as usize;
            c.ycol = p["ycol"].as_u64().unwrap_or(2) as usize;
            c.tmin = p["tmin"].as_f64();
            c.tmax = p["tmax"].as_f64();
            c.samples = p["samples"].as_u64().map(|n| n as usize);
            c.starts = self.start_list()?;
            c.field_steps = Self::whole(&self.field_steps, "Field steps")? as usize;
            c.field_step = Self::value(&self.field_step, "Field step")?.as_f64();
            // The derivative and integral of the first curve are curves after
            // it; the ones made here are replaced.
            let mine = |x: &plot::CurveSpec| {
                x.of == Some(1) && matches!(x.mode, Some(PlotMode::Derivative | PlotMode::Integral))
            };
            let mut list: Vec<plot::CurveSpec> = std::iter::once(c)
                .chain(rest.iter().filter(|x| !mine(x)).cloned())
                .collect();
            for (on, mode, line) in [
                (self.derivative, PlotMode::Derivative, "dashed"),
                (self.integral, PlotMode::Integral, "dotted"),
            ] {
                if on {
                    list.push(plot::CurveSpec {
                        mode: Some(mode),
                        of: Some(1),
                        line: Some(line.into()),
                        ..plot::CurveSpec::default()
                    });
                }
            }
            p["curves"] = serde_json::to_value(list).map_err(|e| e.to_string())?;
        }
        if let (Some(o), Some(id), _) = (p.as_object_mut(), self.edit, ()) {
            o.insert("id".into(), json!(id));
        } else if let (Some(o), Some([x, y, w, h])) = (p.as_object_mut(), self.frame) {
            o.insert("x".into(), json!(x));
            o.insert("y".into(), json!(y));
            o.insert("width".into(), json!(w));
            o.insert("height".into(), json!(h));
        }
        Ok(p)
    }
}

/// A short description of a curve that is not edited in the dialog.
fn curve_summary(c: &plot::CurveSpec) -> String {
    match c.mode() {
        PlotMode::Function => format!("y = {}", c.expr),
        PlotMode::Polar => format!("r = {}", c.expr),
        PlotMode::Implicit => format!("{} (implicit)", c.expr),
        PlotMode::Derivative => format!("derivative of curve {}", c.of.unwrap_or(0)),
        PlotMode::Integral => format!("integral of curve {}", c.of.unwrap_or(0)),
        PlotMode::Field => format!("field lines of ({}, {})", c.xt, c.yt),
        PlotMode::Parametric => format!("x = {}, y = {}", c.xt, c.yt),
        PlotMode::Data if !c.file.is_empty() => format!("data from {}", c.file),
        PlotMode::Data => format!("{} data points", c.points.len()),
    }
}

fn field(ui: &mut egui::Ui, label: &str, text: &mut String, width: f32) {
    let r = ui.add(egui::TextEdit::singleline(text).desired_width(width));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, label));
}

/// A checkbox without text, found by its accessible label.
fn labeled_check(ui: &mut egui::Ui, on: &mut bool, label: &str) {
    let r = ui.checkbox(on, "");
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, label));
}

/// The window, once per frame.
pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.plot_dialog.open {
        return;
    }
    let mut d = app.plot_dialog.clone();
    let mut open = true;
    let mut go = false;
    let mut browse = false;
    let title = if d.edit.is_some() { "Edit plot" } else { "Plot curve" };
    egui::Window::new(title)
        .open(&mut open)
        .resizable(false)
        .default_pos(egui::pos2(240.0, 90.0))
        .show(ctx, |ui| {
            crate::dialog_body(ui, |ui| {
                heading(ui, "Function");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.mode, PlotMode::Function, "y = f(x)");
                    ui.radio_value(&mut d.mode, PlotMode::Parametric, "x(t), y(t)");
                    ui.radio_value(&mut d.mode, PlotMode::Polar, "r(t) polar");
                    ui.radio_value(&mut d.mode, PlotMode::Implicit, "f(x,y) = 0");
                    ui.radio_value(&mut d.mode, PlotMode::Field, "Field lines");
                    // Files are read by path: not on the web.
                    ui.add_enabled_ui(cfg!(not(target_arch = "wasm32")), |ui| {
                        ui.radio_value(&mut d.mode, PlotMode::Data, "Data file");
                    });
                });
                egui::Grid::new("plot_function")
                    .num_columns(2)
                    .min_col_width(LABEL_W)
                    .show(ui, |ui| {
                        match d.mode {
                            PlotMode::Function => {
                                ui.label("y =");
                                field(ui, "Plot expression", &mut d.expr, 260.0);
                                ui.end_row();
                            }
                            PlotMode::Parametric => {
                                ui.label("x(t) =");
                                field(ui, "Plot x(t)", &mut d.xt, 260.0);
                                ui.end_row();
                                ui.label("y(t) =");
                                field(ui, "Plot y(t)", &mut d.yt, 260.0);
                                ui.end_row();
                                ui.label("t from / to:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot t from", &mut d.tmin, 70.0);
                                    field(ui, "Plot t to", &mut d.tmax, 70.0);
                                    ui.weak("(default 0 to 2*pi)");
                                });
                                ui.end_row();
                            }
                            PlotMode::Polar => {
                                ui.label("r(t) =");
                                field(ui, "Plot polar expression", &mut d.expr, 260.0);
                                ui.end_row();
                                ui.label("t from / to:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot t from", &mut d.tmin, 70.0);
                                    field(ui, "Plot t to", &mut d.tmax, 70.0);
                                    ui.weak("(default 0 to 2*pi)");
                                });
                                ui.end_row();
                            }
                            PlotMode::Implicit => {
                                ui.label("Equation:");
                                field(ui, "Plot implicit expression", &mut d.expr, 260.0);
                                ui.end_row();
                                ui.label("");
                                ui.weak("e.g. x^2 + y^2 = 1; give the x and y ranges (default -10 to 10)");
                                ui.end_row();
                            }
                            PlotMode::Field => {
                                ui.label("P(x,y) =");
                                field(ui, "Plot field P", &mut d.xt, 260.0);
                                ui.end_row();
                                ui.label("Q(x,y) =");
                                field(ui, "Plot field Q", &mut d.yt, 260.0);
                                ui.end_row();
                                ui.label("Start points:");
                                field(ui, "Plot field starts", &mut d.starts, 260.0);
                                ui.end_row();
                                ui.label("Steps / length:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot field steps", &mut d.field_steps, 45.0);
                                    field(ui, "Plot field step length", &mut d.field_step, 55.0);
                                    ui.weak("(each way from a start; length empty: 1/100 of the window)");
                                });
                                ui.end_row();
                            }
                            PlotMode::Derivative | PlotMode::Integral => {}
                            PlotMode::Data => {
                                ui.label("File:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot data file", &mut d.file, 190.0);
                                    if ui.button("Browse...").clicked() {
                                        browse = true;
                                    }
                                });
                                ui.end_row();
                                ui.label("Columns x / y:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot x column", &mut d.xcol, 40.0);
                                    field(ui, "Plot y column", &mut d.ycol, 40.0);
                                    ui.weak("(from 1; x 0: row number)");
                                });
                                ui.end_row();
                            }
                        }
                        if d.mode != PlotMode::Data {
                            ui.label("Samples:");
                            field(ui, "Plot samples", &mut d.samples, 70.0);
                            ui.end_row();
                        }
                    });

                egui::CollapsingHeader::new("Curve options")
                    .id_salt("plot_curve_options")
                    .show(ui, |ui| {
                        egui::Grid::new("plot_curve_grid")
                            .num_columns(2)
                            .min_col_width(LABEL_W)
                            .show(ui, |ui| {
                                ui.label("Draw as:");
                                ui.horizontal(|ui| {
                                    ui.radio_value(&mut d.style, plot::CurveStyle::Line, "line");
                                    ui.radio_value(&mut d.style, plot::CurveStyle::Bar, "bars");
                                    ui.radio_value(&mut d.style, plot::CurveStyle::Stem, "stems");
                                });
                                ui.end_row();
                                ui.label("Bars / stems:");
                                ui.horizontal(|ui| {
                                    ui.label("width");
                                    field(ui, "Plot bar width", &mut d.bar_width, 35.0);
                                    ui.label("from y =");
                                    field(ui, "Plot baseline", &mut d.baseline, 45.0);
                                });
                                ui.end_row();
                                ui.label("Error bars:");
                                ui.horizontal(|ui| {
                                    ui.label("column");
                                    field(ui, "Plot error column", &mut d.yerr_col, 35.0);
                                    ui.label("cap width");
                                    field(ui, "Plot error cap", &mut d.err_cap, 40.0);
                                    ui.weak("(data file; the column of the error values)");
                                });
                                ui.end_row();
                                ui.label("Also draw:");
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut d.derivative, "derivative (dashed)");
                                    ui.checkbox(&mut d.integral, "integral (dotted)");
                                });
                                ui.end_row();
                                ui.label("Fill:");
                                ui.horizontal_wrapped(|ui| {
                                    ui.radio_value(&mut d.fill.mode, FillMode::None, "none");
                                    ui.radio_value(&mut d.fill.mode, FillMode::Baseline, "to the line y =");
                                    field(ui, "Plot fill y", &mut d.fill.y, 45.0);
                                    ui.radio_value(&mut d.fill.mode, FillMode::Curve, "up to curve");
                                    field(ui, "Plot fill curve", &mut d.fill.curve, 25.0);
                                });
                                ui.end_row();
                                ui.label("Fill color / density:");
                                ui.horizontal(|ui| {
                                    field(ui, "Plot fill color", &mut d.fill.color, 35.0);
                                    field(ui, "Plot fill density", &mut d.fill.density, 35.0);
                                    ui.weak("(color number, empty: the curve's; 0 black, 20 full, 40 white)");
                                });
                                ui.end_row();
                            });
                        // The curves after the first: functions are edited here.
                        let mut remove = None;
                        for (i, c) in d.curves.iter_mut().enumerate().skip(1) {
                            ui.horizontal(|ui| {
                                ui.label(format!("Curve {}:", i + 1));
                                if c.mode() == PlotMode::Function {
                                    field(ui, &format!("Plot curve {} expression", i + 1), &mut c.expr, 200.0);
                                } else {
                                    ui.weak(curve_summary(c));
                                }
                                if ui.button("Remove").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            d.curves.remove(i);
                        }
                        if ui.button("Add curve y = f(x)").clicked() {
                            if d.curves.is_empty() {
                                d.curves.push(plot::CurveSpec::default());
                            }
                            d.curves.push(plot::CurveSpec {
                                expr: "cos(x)".into(),
                                ..plot::CurveSpec::default()
                            });
                        }
                    });

                heading(ui, "Range");
                egui::Grid::new("plot_range")
                    .num_columns(3)
                    .min_col_width(LABEL_W)
                    .show(ui, |ui| {
                        ui.label("x from / to:");
                        ui.horizontal(|ui| {
                            field(ui, "Plot x from", &mut d.xmin, 70.0);
                            field(ui, "Plot x to", &mut d.xmax, 70.0);
                        });
                        ui.checkbox(&mut d.log_x, "Logarithmic");
                        ui.end_row();
                        ui.label("y from / to:");
                        ui.horizontal(|ui| {
                            field(ui, "Plot y from", &mut d.ymin, 70.0);
                            field(ui, "Plot y to", &mut d.ymax, 70.0);
                        });
                        ui.checkbox(&mut d.log_y, "Logarithmic");
                        ui.end_row();
                    });
                ui.weak("Empty fields fit the data (a function: x from -10 to 10).");

                heading(ui, "Axes");
                egui::Grid::new("plot_axes")
                    .num_columns(3)
                    .min_col_width(LABEL_W)
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label("Ticks");
                        ui.label("Numbers");
                        ui.end_row();
                        ui.label("x axis");
                        labeled_check(ui, &mut d.xticks.ticks, "Plot x ticks");
                        labeled_check(ui, &mut d.xticks.numbers, "Plot x numbers");
                        ui.end_row();
                        ui.label("y axis");
                        labeled_check(ui, &mut d.yticks.ticks, "Plot y ticks");
                        labeled_check(ui, &mut d.yticks.numbers, "Plot y numbers");
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    ui.label("Axes:");
                    ui.radio_value(&mut d.axes, AxesKind::Frame, "On the frame");
                    ui.radio_value(&mut d.axes, AxesKind::Origin, "Crossing at the origin");
                    ui.radio_value(&mut d.axes, AxesKind::None, "None");
                });
                ui.horizontal(|ui| {
                    ui.add_enabled(d.axes == AxesKind::Frame, egui::Checkbox::new(&mut d.frame_box, "Box"));
                    ui.add_enabled(
                        d.axes == AxesKind::Origin,
                        egui::Checkbox::new(&mut d.axis_arrows, "Arrows"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut d.grid, "Grid");
                    ui.add_enabled_ui(d.grid, |ui| {
                        ui.checkbox(&mut d.grid_minor, "Minor lines");
                        ui.label("Lines:");
                        ui.radio_value(&mut d.grid_style, "dotted".into(), "dotted");
                        ui.radio_value(&mut d.grid_style, "dashed".into(), "dashed");
                        ui.radio_value(&mut d.grid_style, "solid".into(), "solid");
                    });
                });
                tick_section(ui, "x", &mut d.xticks);
                tick_section(ui, "y", &mut d.yticks);

                heading(ui, "Labels");
                egui::Grid::new("plot_labels")
                    .num_columns(2)
                    .min_col_width(LABEL_W)
                    .show(ui, |ui| {
                        ui.label("x label:");
                        field(ui, "Plot x label", &mut d.xlabel, 260.0);
                        ui.end_row();
                        ui.label("y label:");
                        field(ui, "Plot y label", &mut d.ylabel, 260.0);
                        ui.end_row();
                        ui.label("LaTeX:");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut d.latex, "labels");
                            ui.checkbox(&mut d.latex_numbers, "numbers");
                        });
                        ui.end_row();
                        ui.label("Font size:");
                        ui.horizontal(|ui| {
                            field(ui, "Plot font size", &mut d.font_size, 50.0);
                            ui.weak("points (numbers 80%); empty: the attribute panel's");
                        });
                        ui.end_row();
                    });
                ui.add_space(4.0);
                ui.weak("Line style, depth and font (and the font size, unless given) are the attribute panel's.");
                if !d.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &d.error);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Draw plot").clicked() {
                        go = true;
                    }
                    if ui.button("Cancel").clicked() {
                        d.open = false;
                    }
                });
            })
        });
    if !open {
        d.open = false;
    }
    if browse {
        if let Some(path) = app.file_dialogs.pick_file(
            crate::dialogs::DirKind::Figure,
            "Data",
            &["csv", "txt", "dat", "xy", "tsv"],
        ) {
            d.file = path;
        }
    }
    if go {
        d.error.clear();
        match d.params() {
            Ok(p) => {
                let cmd = if d.edit.is_some() { "plot.update" } else { "plot.add" };
                match app.try_run(cmd, &p) {
                    Ok(r) => {
                        if let Some(w) = r["warnings"]
                            .as_array()
                            .and_then(|w| w.first())
                            .and_then(|w| w.as_str())
                        {
                            app.warn(format!("Plot: {w}"));
                        }
                        d.open = false;
                    }
                    Err(e) => d.error = e,
                }
            }
            Err(e) => d.error = e,
        }
    }
    app.plot_dialog = d;
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn params_follow_the_fields() {
        let mut d = PlotDialog::default();
        d.xmax = "2*pi".into();
        d.ymin = String::new();
        let p = d.params().unwrap();
        assert!((p["xmax"].as_f64().unwrap() - std::f64::consts::TAU).abs() < 1e-9);
        assert!(p["ymin"].is_null());
        assert_eq!(p["samples"], 400);
        d.samples = "x".into();
        assert!(d.params().is_err());
        d.samples = "10".into();
        d.xmin = "1/0".into();
        assert!(d.params().is_err());
        d.xmin = String::new();
        assert!(d.params().unwrap()["font_size"].is_null());
        d.font_size = "14".into();
        assert_eq!(d.params().unwrap()["font_size"], 14.0);
        d.font_size = "200".into();
        assert!(d.params().is_err());
    }
}
