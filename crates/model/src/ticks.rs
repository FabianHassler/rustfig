//! The tick engine (moved from the engine's plot in V16 so Axes mode and the
//! file reader share it with Plot): where the ticks of an axis stand and how
//! their numbers are written. Pure and capped: the specs come from files,
//! dialogs and MCP.

use serde::{Deserialize, Serialize};

/// The most ticks on one axis.
pub const MAX_TICKS: i64 = 200;
/// The longest own tick label, in characters.
const MAX_TEXT: usize = 300;
/// Larger magnitudes are refused (their arithmetic overflows).
const BIG: f64 = 1e150;

fn finite(v: f64) -> Option<f64> {
    (v.is_finite() && v.abs() <= BIG).then_some(v)
}

/// The axis transform: logarithms of positive values on a log axis.
pub fn tr(v: f64, log: bool) -> Option<f64> {
    if log {
        if v > 0.0 {
            finite(v.log10())
        } else {
            None
        }
    } else {
        finite(v)
    }
}

/// Where the ticks stand relative to the axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickDir {
    In,
    Out,
    Both,
}

/// Which edge of the frame an axis's ticks and numbers stand on (frame
/// axes; origin axes have one place).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickSide {
    /// Bottom (x) or left (y).
    #[default]
    #[serde(alias = "bottom", alias = "left")]
    Normal,
    /// Top (x) or right (y): a color bar's scale, a second axis.
    #[serde(alias = "top", alias = "right")]
    Opposite,
    /// Both edges.
    Both,
}

/// How tick numbers are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumFormat {
    Auto,
    /// A fixed number of decimals (`decimals`).
    Fixed,
    Scientific,
    /// Multiples of pi: 0, pi/2, pi, 3pi/2.
    Pi,
}

/// The ticks of one axis. The default is the automatic ticks of plots made
/// before this setting existed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TickSpec {
    /// Manual ticks: `first`, `step` or `count` apply (else automatic).
    pub manual: bool,
    /// Position of the first major tick (default: the first multiple of the step in range).
    pub first: Option<f64>,
    /// Distance of major ticks (log axes: decades).
    pub step: Option<f64>,
    /// Number of intervals, instead of a step.
    pub count: Option<usize>,
    /// Minor ticks between two majors, 0-9; `None` is automatic (none on a
    /// linear axis, 2-9 on a log axis with a decade step). On a log axis
    /// n gives the minors at 2..n+1 times the decade.
    pub minor: Option<u8>,
    /// Length of a major tick in Fig units (minor ticks are half).
    pub length: f64,
    pub dir: TickDir,
    /// The frame's edge the ticks and numbers stand on.
    pub side: TickSide,
    pub format: NumFormat,
    pub decimals: u8,
    /// Tick marks on this axis.
    pub ticks: bool,
    /// Numbers at the major ticks.
    pub numbers: bool,
    /// Scale factor (Q2): the numbers are divided by 10^scale and a
    /// "x10^scale" stands at the axis's end (linear axes only).
    pub scale: Option<i32>,
    /// A decimal comma instead of the point.
    pub comma: bool,
    /// Own labels `[[value, "text"]]` (also categories): ticks stand at
    /// these values (inside the range) with these texts, instead of the
    /// automatic or manual ones.
    pub labels: Vec<(f64, String)>,
    /// Angle of the numbers in degrees, counterclockwise (-180 to 180).
    pub rotate: f64,
}

impl Default for TickSpec {
    fn default() -> Self {
        TickSpec {
            manual: false,
            first: None,
            step: None,
            count: None,
            minor: None,
            length: 105.0,
            dir: TickDir::In,
            side: TickSide::Normal,
            format: NumFormat::Auto,
            decimals: 2,
            ticks: true,
            numbers: true,
            scale: None,
            comma: false,
            labels: Vec::new(),
            rotate: 0.0,
        }
    }
}

impl TickSpec {
    pub fn check(&self, axis: &str) -> Result<(), String> {
        if let Some(v) = self.first {
            if !v.is_finite() || v.abs() > BIG {
                return Err(format!("{axis} ticks: the first tick must be a finite number"));
            }
        }
        if let Some(v) = self.step {
            if !v.is_finite() || v <= 0.0 || v > BIG {
                return Err(format!("{axis} ticks: the step must be a positive number"));
            }
        }
        if let Some(n) = self.count {
            if !(1..=MAX_TICKS as usize).contains(&n) {
                return Err(format!("{axis} ticks: the count must be between 1 and {MAX_TICKS}"));
            }
        }
        if self.minor.is_some_and(|m| m > 9) {
            return Err(format!("{axis} ticks: minor ticks per major are 0 to 9"));
        }
        if !self.length.is_finite() || !(0.0..=3000.0).contains(&self.length) {
            return Err(format!("{axis} ticks: the length must be between 0 and 3000"));
        }
        if self.decimals > 9 {
            return Err(format!("{axis} ticks: at most 9 decimals"));
        }
        if self.scale.is_some_and(|e| !(-30..=30).contains(&e)) {
            return Err(format!("{axis} ticks: the scale is a power of ten from -30 to 30"));
        }
        if !self.rotate.is_finite() || !(-180.0..=180.0).contains(&self.rotate) {
            return Err(format!("{axis} ticks: the rotation is between -180 and 180 degrees"));
        }
        if self.labels.len() > MAX_TICKS as usize {
            return Err(format!("{axis} ticks: at most {MAX_TICKS} own labels"));
        }
        for (v, t) in &self.labels {
            if !v.is_finite() || v.abs() > BIG {
                return Err(format!(
                    "{axis} ticks: the positions of own labels must be finite numbers"
                ));
            }
            if t.chars().count() > MAX_TEXT {
                return Err(format!("{axis} ticks: an own label is too long"));
            }
        }
        Ok(())
    }
}

/// A step of 1, 2 or 5 times a power of ten that gives about `target` steps.
pub fn nice_step(span: f64, target: f64) -> f64 {
    let raw = span / target;
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    let n = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    n * p
}

// ---- ticks and numbers -----------------------------------------------------

/// A number for a tick label.
pub fn format_tick(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-4..1e6).contains(&a) {
        // Six significant digits, as the fixed notation below: a computed
        // tick (0.1 × 3e-4) printed its float noise, 3.0000000000000004e-5.
        let s = format!("{v:.5e}");
        return match s.split_once('e') {
            Some((m, e)) => {
                let m = if m.contains('.') {
                    m.trim_end_matches('0').trim_end_matches('.')
                } else {
                    m
                };
                format!("{m}e{e}")
            }
            None => s,
        };
    }
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// How far a tick of length `len` reaches outside and inside the frame.
pub fn tick_reach(dir: TickDir, len: f64) -> (f64, f64) {
    match dir {
        TickDir::In => (0.0, len),
        TickDir::Out => (len, 0.0),
        TickDir::Both => (len, len),
    }
}

/// A tick number as LaTeX math: `-2.5` is `$-2.5$`, `1e-5` is `$10^{-5}$`
/// and `2e6` is `$2\\times10^{6}$`.
pub fn latex_number(l: &str) -> String {
    match l.split_once('e') {
        Some(("1", exp)) => format!("$10^{{{exp}}}$"),
        Some(("-1", exp)) => format!("$-10^{{{exp}}}$"),
        Some((m, exp)) => format!("${m}\\times10^{{{exp}}}$"),
        None if l.contains('\u{3c0}') => format!("${}$", l.replace('\u{3c0}', "\\pi{}")),
        None => format!("${l}$"),
    }
}

/// The width of a tick number in ems: as typed (0.55 em a character), or
/// as TeX sets [`latex_number`]'s math (Computer Modern: a minus sign
/// 0.778 em, digits 0.5, a point 0.278, exponents at 70%).
pub fn number_width_em(l: &str, latex: bool) -> f64 {
    if !latex {
        return l.chars().count() as f64 * 0.55;
    }
    let chars = |s: &str| -> f64 {
        s.chars()
            .map(|c| match c {
                '-' | '\u{2212}' => 0.778,
                '.' | ',' => 0.278,
                '\u{3c0}' => 0.57,
                _ => 0.5,
            })
            .sum()
    };
    match l.split_once('e') {
        // 10^n, -10^n
        Some(("1", exp)) => 1.0 + 0.7 * chars(exp),
        Some(("-1", exp)) => 0.778 + 1.0 + 0.7 * chars(exp),
        // m \times 10^n: the sign with its spaces 1.222 em
        Some((m, exp)) => chars(m) + 1.222 + 1.0 + 0.7 * chars(exp),
        None => chars(l),
    }
}

/// A tick: the position in plot coordinates, its number (major ticks only).
pub struct Tick {
    pub at: f64,
    pub major: bool,
    pub label: Option<String>,
    /// The label is the user's own text, not a number.
    pub own: bool,
}

fn pi_label(v: f64) -> String {
    let r = v / std::f64::consts::PI;
    for d in 1..=12i64 {
        let n = (r * d as f64).round();
        if (r * d as f64 - n).abs() < 1e-9 && n.abs() < 1e6 {
            let n = n as i64;
            if n == 0 {
                return "0".into();
            }
            let g = {
                let (mut a, mut b) = (n.abs(), d);
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                a.max(1)
            };
            let (n, d) = (n / g, d / g);
            let coef = match n {
                1 => String::new(),
                -1 => "-".into(),
                n => n.to_string(),
            };
            return if d == 1 {
                format!("{coef}\u{3c0}")
            } else {
                format!("{coef}\u{3c0}/{d}")
            };
        }
    }
    format!("{}\u{3c0}", format_tick(r))
}

/// A tick number as written: scaled (a linear axis), formatted, with the
/// decimal comma when asked.
pub fn format_with(spec: &TickSpec, v: f64) -> String {
    let s = format_plain(spec, v);
    if spec.comma {
        s.replace('.', ",")
    } else {
        s
    }
}

fn format_plain(spec: &TickSpec, v: f64) -> String {
    match spec.format {
        NumFormat::Auto => format_tick(v),
        NumFormat::Fixed => {
            let s = format!("{:.*}", spec.decimals as usize, v);
            if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
                s.trim_start_matches('-').to_string()
            } else {
                s
            }
        }
        NumFormat::Scientific => {
            if v == 0.0 || !v.is_finite() {
                "0".into()
            } else {
                format!("{v:e}")
            }
        }
        NumFormat::Pi => pi_label(v),
    }
}

pub fn ticks(lo: f64, hi: f64, log: bool, spec: &TickSpec) -> Result<Vec<Tick>, String> {
    let mut out = Vec::new();
    // Scaled numbers: 1000 shows as 1 with a scale of 3 (not on a log axis).
    let div = if log { 1.0 } else { 10f64.powi(spec.scale.unwrap_or(0)) };
    let label = |v: f64| spec.numbers.then(|| format_with(spec, v / div));
    if !(lo.is_finite() && hi.is_finite()) {
        return Ok(out);
    }
    if !spec.labels.is_empty() {
        // Own labels: the ticks are exactly these.
        for (v, text) in &spec.labels {
            let Some(at) = tr(*v, log) else { continue };
            let eps = 1e-9 * (hi - lo).abs();
            if at >= lo - eps && at <= hi + eps {
                out.push(Tick {
                    at,
                    major: true,
                    label: spec.numbers.then(|| text.clone()),
                    own: true,
                });
            }
        }
        return Ok(out);
    }
    if log {
        let (a, b) = (lo.floor() as i64, hi.ceil() as i64);
        let step = match (spec.manual, spec.step) {
            (true, Some(s)) => (s.round() as i64).max(1),
            _ => (b.saturating_sub(a) / 10).saturating_add(1).max(1),
        };
        // (`b - a` saturates for huge ranges; a step of 1e19 saturates too.)
        if b.saturating_sub(a) / step > MAX_TICKS {
            return Err("too many ticks on the logarithmic axis: use a larger step".into());
        }
        let minors = match spec.minor {
            Some(n) => i64::from(n.min(8)),
            None if step == 1 => 8,
            None => 0,
        };
        let mut e = a;
        while e <= b {
            let v = e as f64;
            if v >= lo - 1e-9 && v <= hi + 1e-9 {
                out.push(Tick {
                    at: v,
                    major: true,
                    // 10^e parsed, the exact nearest double (powf is off
                    // by an ulp for some exponents, and the label showed it).
                    label: label(format!("1e{e}").parse().unwrap_or(10f64.powf(v))),
                    own: false,
                });
            }
            for m in 2..(2 + minors) {
                let w = v + (m as f64).log10();
                if w >= lo && w <= hi {
                    out.push(Tick {
                        at: w,
                        major: false,
                        label: None,
                        own: false,
                    });
                }
            }
            // A huge step ends the loop instead of overflowing.
            match e.checked_add(step) {
                Some(next) => e = next,
                None => break,
            }
        }
        return Ok(out);
    }
    let span = hi - lo;
    let auto_step = if spec.format == NumFormat::Pi {
        if span <= 4.0 * std::f64::consts::PI {
            std::f64::consts::FRAC_PI_2
        } else {
            std::f64::consts::PI
        }
    } else {
        nice_step(span, 6.0)
    };
    let step = match (spec.manual, spec.step, spec.count) {
        (true, Some(s), _) => s,
        (true, None, Some(n)) => span / n as f64,
        _ => auto_step,
    };
    if !(step.is_finite() && step > 0.0) {
        return Err("the tick step must be positive".into());
    }
    let first = match (spec.manual, spec.first) {
        (true, Some(f)) => f,
        _ => (lo / step - 1e-9).ceil() * step,
    };
    let minor = i64::from(spec.minor.unwrap_or(0));
    // Majors k with first + k*step in range (also one before, for minors).
    let k0 = ((lo - first) / step).floor() - 1.0;
    let k1 = ((hi - first) / step).ceil() + 1.0;
    if !(k0.is_finite() && k1.is_finite()) || k1 - k0 > (MAX_TICKS + 2) as f64 {
        return Err(format!("too many ticks (more than {MAX_TICKS}): use a larger step"));
    }
    let eps = 1e-9 * span.abs().max(1e-300);
    // A manual first tick starts the series.
    let lo = if spec.manual && spec.first.is_some() {
        lo.max(first)
    } else {
        lo
    };
    let mut k = k0 as i64;
    while k <= k1 as i64 {
        let v = first + k as f64 * step;
        if v >= lo - eps && v <= hi + eps {
            out.push(Tick {
                at: v,
                major: true,
                label: label(if v.abs() < eps { 0.0 } else { v }),
                own: false,
            });
        }
        for j in 1..=minor {
            let w = v + j as f64 * step / (minor + 1) as f64;
            if w >= lo - eps && w <= hi + eps {
                out.push(Tick {
                    at: w,
                    major: false,
                    label: None,
                    own: false,
                });
            }
        }
        k += 1;
    }
    Ok(out)
}
