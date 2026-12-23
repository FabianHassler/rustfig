#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Output that a figure could turn into code: a carriage return in a
//! comment, a quote or bracket in a text, a picture name with markup, an
//! embedded EPS that is not UTF-8. C copies all of these as they are; here
//! each is written so the output keeps its meaning.

use fig2dev::{convert, drivers, read::readfp_fig, Ctx};
use std::path::PathBuf;

const HEAD: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";
/// The header with figure comments (before the resolution line).
const HEAD_BEGIN: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n";

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("inject-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn conv(lang: &str, dir: &std::path::Path, fig: &[u8], opts: &[(char, Option<&str>)]) -> Vec<u8> {
    let mut ctx = Ctx {
        lang: lang.into(),
        dir: Some(dir.to_path_buf()),
        ..Ctx::default()
    };
    let mut dev = drivers::driver(lang).unwrap();
    for &(c, a) in opts {
        if !ctx.general_option(c, a).unwrap() {
            dev.option(&mut ctx, c, a).unwrap();
        }
    }
    ctx.font_size *= ctx.fontmag;
    ctx.keep_splines = dev.keeps_splines();
    let objects = readfp_fig(&mut ctx, fig).map_err(|_| "read").unwrap();
    convert(&mut ctx, dev.as_mut(), &objects).unwrap().output
}

fn text_fig(flags: u8, text: &str) -> Vec<u8> {
    format!("{HEAD}4 0 0 50 -1 0 12 0.0000 {flags} 135 600 600 4800 {text}\\001\n").into_bytes()
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// A figure whose first comment lines are the figure's, with a carriage
/// return in the middle of one.
fn comment_fig() -> Vec<u8> {
    format!(
        "{HEAD_BEGIN}# harmless\rINJECTED \\input{{evil}}\n1200 2\n# harmless\rINJECTED \\write18\n2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 600 600\n"
    )
    .into_bytes()
}

/// A carriage return ends a PostScript, TeX or troff comment; in the output
/// it is a blank, and the comment stays one line.
#[test]
fn carriage_return_in_a_comment_is_a_blank() {
    let d = dir("cr");
    for lang in ["eps", "ps", "box", "latex", "pstricks", "tikz", "pic", "mp", "pict2e"] {
        let out = conv(lang, &d, &comment_fig(), &[]);
        // no carriage return left except one at the end of a line
        let s = String::from_utf8_lossy(&out).into_owned();
        assert!(
            !s.contains("harmless\rINJECTED"),
            "{lang}: a carriage return inside the comment: {:?}",
            s.lines().find(|l| l.contains("harmless"))
        );
        assert!(s.contains("harmless INJECTED"), "{lang}: the comment is gone");
    }
    std::fs::remove_dir_all(&d).ok();
}

/// A figure from DOS (CR LF line ends) comes out as before.
#[test]
fn dos_line_ends_in_comments_are_unchanged() {
    let d = dir("crlf");
    let fig = format!("{HEAD}# note\r\n2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 600 600\n");
    let out = conv("latex", &d, fig.as_bytes(), &[]);
    assert!(find(&out, b"%  note \n"), "{:?}", String::from_utf8_lossy(&out));
    std::fs::remove_dir_all(&d).ok();
}

/// An embedded EPS keeps its bytes (a Latin-1 comment, binary data).
#[test]
fn embedded_eps_is_inserted_unchanged() {
    let d = dir("eps");
    let mut eps =
        b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 10 10\n% caf\xe9 \xff\x80\xfe\n0 0 10 10 rectfill\n".to_vec();
    eps.extend_from_slice(b"%%EOF");
    std::fs::write(d.join("p.eps"), &eps).unwrap();
    let fig = format!("{HEAD}2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 p.eps\n\t 0 0 1200 0 1200 900 0 900 0 0\n");
    for lang in ["eps", "ps"] {
        let out = conv(lang, &d, fig.as_bytes(), &[]);
        assert!(
            find(&out, b"% caf\xe9 \xff\x80\xfe\n0 0 10 10 rectfill\n%%EOF\n"),
            "{lang}: the EPS bytes changed"
        );
    }
    std::fs::remove_dir_all(&d).ok();
}

/// A picture's name goes into comments: a line end in it ends the comment.
// Windows refuses such file names.
#[cfg(unix)]
#[test]
fn picture_name_with_a_carriage_return_stays_in_its_comment() {
    let d = dir("name");
    let name = "q\rINJECTED.eps";
    std::fs::write(d.join(name), b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 10 10\n").unwrap();
    let fig =
        format!("{HEAD}2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 {name}\n\t 0 0 1200 0 1200 900 0 900 0 0\n");
    let out = conv("eps", &d, fig.as_bytes(), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    for line in s.split(['\n', '\r']) {
        assert!(!line.starts_with("INJECTED"), "a line of its own: {line:?}");
    }
    std::fs::remove_dir_all(&d).ok();
}

/// The JPEG's name in the PostScript string and its comment.
#[test]
fn jpeg_name_cannot_leave_its_string() {
    use fig2dev::util::readjpg::{jpeg_to_ps, JpegInfo};
    let info = JpegInfo {
        width: 1,
        height: 1,
        components: 3,
        bits_per_component: 8,
        adobe: false,
    };
    let ps = jpeg_to_ps(&info, "a)b\\c(d\rINJECTED.jpg", None, &[0, 0]);
    assert!(ps.contains("(JPEG file 'a\\)b\\\\c\\(d INJECTED.jpg' needs"), "{ps}");
    assert!(ps.contains("%%Title: a)b\\c(d INJECTED.jpg\n"));
    assert!(!ps.contains('\r'));
}

/// The SVG link: `& < > "` in the name are escaped, so the file stays XML.
// Windows refuses such file names.
#[cfg(unix)]
#[test]
fn svg_picture_name_is_escaped() {
    let d = dir("svg");
    let name = "a&b'c<d>.ppm";
    std::fs::write(d.join(name), b"P6\n1 1\n255\n\x00\x00\x00").unwrap();
    let fig =
        format!("{HEAD}2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 {name}\n\t 0 0 1200 0 1200 900 0 900 0 0\n");
    let out = conv("svg", &d, fig.as_bytes(), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(s.contains("xlink:href=\"file:a&amp;b&apos;c&lt;d&gt;.ppm\""), "{s}");
    std::fs::remove_dir_all(&d).ok();
}

/// XML: `--` may not occur in a comment, and control characters are not
/// allowed anywhere.
#[test]
fn svg_comments_and_text_are_well_formed() {
    let d = dir("svgc");
    let fig = format!("{HEAD}# a--b ---- c-\n4 0 0 50 -1 0 12 0.0000 4 135 600 600 4800 t\x01x\\001\n");
    let out = conv("svg", &d, fig.as_bytes(), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    let c = s.lines().find(|l| l.contains("a- -b")).unwrap_or_else(|| panic!("{s}"));
    assert!(!c.replace("<!--", "").replace("-->", "").contains("--"), "{c}");
    assert!(
        !out.iter().any(|&b| b < 0x20 && !matches!(b, b'\n' | b'\t' | b'\r')),
        "control character"
    );
    std::fs::remove_dir_all(&d).ok();
}

/// Tcl: `[exec ...]`, `$x` and backslashes in a text are not run when the
/// script is sourced.
#[test]
fn tk_text_is_a_literal_tcl_string() {
    let d = dir("tk");
    let out = conv("tk", &d, &text_fig(4, "[exec touch x] $HOME \"q\" a\\\\nb"), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(
        s.contains("-text \"\\[exec touch x] \\$HOME \\\"q\\\" a\\\\nb\""),
        "{s}"
    );
    std::fs::remove_dir_all(&d).ok();
}

/// Perl/Tk: a backslash before the closing quote or another backslash does
/// not swallow the quote; a quote is escaped.
#[test]
fn ptk_text_is_a_literal_perl_string() {
    let d = dir("ptk");
    let out = conv("ptk", &d, &text_fig(4, "it's \\\\' x\\\\\\\\y z\\\\"), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    // it's \' x\\y z\  ->  'it\'s \\\' x\\\\y z\\'   (backslashes before ' or \ or the end double)
    assert!(s.contains("-text/, 'it\\'s \\\\\\' x\\\\\\y z\\\\'"), "{s}");
    std::fs::remove_dir_all(&d).ok();
}

/// pic: a quote in a text does not end the string.
#[test]
fn pic_text_quote_is_escaped() {
    let d = dir("pic");
    let out = conv("pic", &d, &text_fig(4, "say \"hi\" \\\\fB ok \\\\"), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(s.contains("say \\\"hi\\\" \\fB ok \\e\\fP\""), "{s}");
    std::fs::remove_dir_all(&d).ok();
}

/// MetaPost: a quote in a text ends the string; it is `char 34` instead.
#[test]
fn mp_text_quote_is_split() {
    let d = dir("mp");
    let out = conv("mp", &d, &text_fig(4, "say \"hi\" x"), &[]);
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(
        s.contains("thelabel.urt((\"say \" & char 34 & \"hi\" & char 34 & \" x\") infont"),
        "{s}"
    );
    std::fs::remove_dir_all(&d).ok();
}
