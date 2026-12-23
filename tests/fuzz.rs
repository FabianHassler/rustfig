#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Hostile input never panics: every picture decoder (GIF, PCX, XPM, XBM,
//! PPM, TIFF, PNG, JPEG, EPS, PDF, and the gzip and `.Z` layers), every
//! driver on mutated figures, the `-E` encodings and the option parser.
//! Deterministic (a fixed xorshift seed); `FIG2DEV_FUZZ_SCALE=n` runs n
//! times as many rounds with other seeds (the long run), and
//! `FIG2DEV_FUZZ_SEED` picks the seed. The Fig reader on its own is
//! fuzzed in `read.rs`.
//!
//! ghostscript and the uncompress programs are kept out (`PATH` is
//! emptied): what they make of hostile input is theirs.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Once;

use fig2dev::util::readpics::{gunzip, load_picture_bytes, uncompress_lzw};
use fig2dev::Ctx;

#[path = "c_common/mod.rs"]
mod c_common;
use c_common::C_OPTIONS;

fn setup() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::env::set_var("PATH", "");
        std::env::set_var("FIG2DEV_BUILTIN_FONTS", "1");
        // Output files a random command line may name land here.
        std::env::set_current_dir(temp_dir("cwd")).unwrap();
    });
}

fn scale() -> usize {
    std::env::var("FIG2DEV_FUZZ_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1usize)
        .max(1)
}

/// A deterministic xorshift generator (no external crates).
struct Rng(u64);
impl Rng {
    fn new(salt: u64) -> Rng {
        let seed = std::env::var("FIG2DEV_FUZZ_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0x9e37_79b9_7f4a_7c15u64);
        Rng((seed ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d)) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

const INTERESTING: &[u32] = &[
    0,
    1,
    2,
    0x7f,
    0x80,
    0xff,
    0x100,
    0x7fff,
    0x8000,
    0xffff,
    0x1_0000,
    0x7fff_ffff,
    0x8000_0000,
    0xffff_ffff,
];

/// Mutates `s` in place: byte flips, inserts, deletions, duplicated
/// chunks, truncation, and size-like fields overwritten with extremes.
fn mutate(rng: &mut Rng, s: &mut Vec<u8>, text: &[u8]) {
    for _ in 0..1 + rng.below(6) {
        let pos = rng.below(s.len() + 1);
        match rng.below(8) {
            0 if pos < s.len() => {
                s.remove(pos);
            }
            1 => s.insert(pos, rng.next() as u8),
            2 if pos < s.len() => s[pos] ^= 1 << rng.below(8),
            3 => {
                let n = rng.below(40);
                let end = (pos + n).min(s.len());
                let chunk = s[pos..end].to_vec();
                s.splice(pos..pos, chunk);
            }
            4 if rng.below(4) == 0 => s.truncate(pos),
            5 => {
                let v = *rng.pick(INTERESTING);
                let bytes = match rng.below(4) {
                    0 => v.to_le_bytes().to_vec(),
                    1 => v.to_be_bytes().to_vec(),
                    2 => (v as u16).to_le_bytes().to_vec(),
                    _ => (v as u16).to_be_bytes().to_vec(),
                };
                for (i, b) in bytes.into_iter().enumerate() {
                    if let Some(x) = s.get_mut(pos + i) {
                        *x = b;
                    }
                }
            }
            6 if !text.is_empty() => {
                let t = text[rng.below(text.len())];
                if pos < s.len() {
                    s[pos] = t;
                } else {
                    s.push(t);
                }
            }
            _ if pos < s.len() => s[pos] = rng.next() as u8,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- seeds

fn encode(img: image::DynamicImage, f: image::ImageFormat) -> Vec<u8> {
    let mut c = Cursor::new(Vec::new());
    img.write_to(&mut c, f).unwrap();
    c.into_inner()
}

fn rgb(w: u32, h: u32) -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([(x * 40) as u8, (y * 50) as u8, ((x + y) * 20) as u8])
    }))
}

fn rgba(w: u32, h: u32) -> image::DynamicImage {
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([(x * 40) as u8, (y * 50) as u8, 90, ((x + y) * 30) as u8])
    }))
}

fn gray16(w: u32, h: u32) -> image::DynamicImage {
    image::DynamicImage::ImageLuma16(image::ImageBuffer::from_fn(w, h, |x, y| {
        image::Luma([(x * 9000 + y * 300) as u16])
    }))
}

fn pcx() -> Vec<u8> {
    let (w, h) = (4u16, 3u16);
    let mut v = vec![0u8; 128];
    v[0] = 10; // manufacturer
    v[1] = 5; // version
    v[2] = 1; // RLE
    v[3] = 8; // bits per pixel
    v[8..10].copy_from_slice(&(w - 1).to_le_bytes());
    v[10..12].copy_from_slice(&(h - 1).to_le_bytes());
    v[12..14].copy_from_slice(&72u16.to_le_bytes());
    v[14..16].copy_from_slice(&72u16.to_le_bytes());
    v[65] = 1; // planes
    v[66..68].copy_from_slice(&w.to_le_bytes());
    v[68] = 1;
    for y in 0..h {
        v.extend_from_slice(&[0xc2, y as u8, 3, 0xc1, 0xc5]);
    }
    v.push(0x0c);
    v.extend((0..768).map(|i| (i * 7) as u8));
    v
}

/// A 16-colour, 4-bit, three-plane PCX too (the planar path).
fn pcx_planar() -> Vec<u8> {
    let mut v = pcx();
    v.truncate(128);
    v[3] = 1;
    v[65] = 4;
    v[66..68].copy_from_slice(&1u16.to_le_bytes());
    for i in 0..48 {
        v[16 + i] = (i * 5) as u8;
    }
    v.extend([0xa5; 12]);
    v
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// `data` as a gzip file with one stored deflate block.
fn gzip(data: &[u8]) -> Vec<u8> {
    let mut v = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
    let n = data.len() as u16;
    v.push(1);
    v.extend_from_slice(&n.to_le_bytes());
    v.extend_from_slice(&(!n).to_le_bytes());
    v.extend_from_slice(data);
    v.extend_from_slice(&crc32(data).to_le_bytes());
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v
}

const EPS: &[u8] = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 50 40\n%%HiResBoundingBox: 0 0 50.5 40.25\n0 0 50 40 rectfill\n%%EOF\n";

fn epsi() -> Vec<u8> {
    b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 8 2\n%%BeginPreview: 8 2 1 2\n% ff\n% 0f\n%%EndPreview\n0 0 8 2 rectfill\n"
        .to_vec()
}

/// A DOS EPS: the 30-byte binary header, the PostScript, a TIFF preview.
fn dos_eps() -> Vec<u8> {
    let tiff = encode(rgb(3, 2), image::ImageFormat::Tiff);
    let ps = EPS;
    let mut v = vec![0xc5, 0xd0, 0xd3, 0xc6];
    let ps_off = 30u32;
    let tiff_off = ps_off + ps.len() as u32;
    for x in [ps_off, ps.len() as u32, 0, 0, tiff_off, tiff.len() as u32] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.extend_from_slice(&0xffffu16.to_le_bytes());
    v.extend_from_slice(ps);
    v.extend_from_slice(&tiff);
    v
}

/// One seed per decoder path (name, bytes).
fn picture_seeds() -> Vec<(&'static str, Vec<u8>)> {
    use image::ImageFormat as F;
    let pal = {
        // a palette PNG with tRNS, written with the png crate
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, 3, 2);
        e.set_color(png::ColorType::Indexed);
        e.set_depth(png::BitDepth::Four);
        e.set_palette(vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 9, 9, 200]);
        e.set_trns(vec![0, 128]);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&[0x01, 0x20, 0x31, 0x30]).unwrap();
        drop(w);
        out
    };
    let pdf_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pdf_pictures");
    let mut seeds = vec![
        ("gif", encode(rgb(5, 3), F::Gif)),
        ("png", encode(rgb(5, 3), F::Png)),
        ("png-rgba", encode(rgba(4, 4), F::Png)),
        ("png-16", encode(gray16(3, 3), F::Png)),
        ("png-pal", pal),
        ("jpeg", encode(rgb(9, 7), F::Jpeg)),
        ("tiff", encode(rgb(4, 3), F::Tiff)),
        ("tiff-rgba", encode(rgba(3, 3), F::Tiff)),
        ("ppm-p6", b"P6\n# c\n3 2\n255\n\x00\x10\x20\x30\x40\x50\x60\x70\x80\x90\xa0\xb0\xc0\xd0\xe0\xf0\xff\x01".to_vec()),
        ("ppm-p3", b"P3\n2 2\n65535\n0 0 0 65535 1 2\n3 4 5 6 7 8\n".to_vec()),
        ("pcx", pcx()),
        ("pcx-planar", pcx_planar()),
        // 128 bytes, a line far longer than the width, the rest read as 0xff
        ("pcx-eof", {
            let mut v = vec![0u8; 128];
            v[..4].copy_from_slice(&[10, 5, 1, 1]);
            v[10..12].copy_from_slice(&299u16.to_le_bytes());
            v[65] = 1;
            v[66..68].copy_from_slice(&0xffffu16.to_le_bytes());
            v
        }),
        ("xbm", b"#define a_width 9\n#define a_height 2\n#define a_x_hot 1\nstatic unsigned char a_bits[] = {\n 0x01, 0xff, 0x80, 0x0f };\n".to_vec()),
        ("xpm", b"/* XPM */\nstatic char *a[] = {\n\"3 2 3 1\",\n\". c None\",\n\"# c #ff0000\",\n\"+ c gray50\",\n\".#+\",\n\"+#.\"};\n".to_vec()),
        ("xpm-2", b"/* XPM */\nstatic char *b[] = {\"2 1 2 2\", \"aa c red\", \"bb s x c #0000FFFF0000\", \"aabb\"};".to_vec()),
        ("eps", EPS.to_vec()),
        ("epsi", epsi()),
        ("dos-eps", dos_eps()),
        ("gzip-png", gzip(&encode(rgb(2, 2), F::Png))),
    ];
    for f in ["alpha.pdf", "cmyk.pdf", "func.pdf", "mesh.pdf", "radial.pdf", "enc.pdf"] {
        if let Ok(b) = std::fs::read(pdf_dir.join(f)) {
            seeds.push(("pdf", b));
        }
    }
    seeds
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fig2dev-fuzz-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Runs fig2dev's command line on `fig` (stdin), the output to a file in
/// the scratch working directory (EMF needs a seekable output); output and
/// messages are discarded.
fn run(args: &[&str], fig: &[u8]) -> u8 {
    run_err(args, fig).0
}

/// fig2dev's command line exactly as given, stdout discarded.
fn run_args(args: Vec<String>, fig: &[u8]) -> u8 {
    let mut stdin = Cursor::new(fig.to_vec());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    fig2dev::cli::run(args, &mut stdin, &mut out, &mut err)
}

fn run_err(args: &[&str], fig: &[u8]) -> (u8, String) {
    let mut args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    args.extend(["-".to_string(), format!("out-{:?}", std::thread::current().id())]);
    let mut stdin = Cursor::new(fig.to_vec());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = fig2dev::cli::run(args, &mut stdin, &mut out, &mut err);
    (code, String::from_utf8_lossy(&err).into_owned())
}

fn languages() -> Vec<&'static str> {
    C_OPTIONS.iter().map(|&(l, _)| l).collect()
}

const HEAD: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";

fn picture_fig(path: &std::path::Path, flipped: bool) -> Vec<u8> {
    format!(
        "{HEAD}2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t {} {}\n\t 0 0 1200 0 1200 900 0 900 0 0\n",
        flipped as i32,
        path.display()
    )
    .into_bytes()
}

// ---------------------------------------------------------------- tests

/// Each decoder on mutated seeds, through `load_picture_bytes` (decode and
/// the raster fig2dev draws); every 16th one also in a figure, converted
/// to a language in turn (the drivers' picture paths).
#[test]
fn picture_decoders_never_panic() {
    setup();
    let dir = temp_dir("pics");
    let langs = languages();
    let mut rng = Rng::new(1);
    let rounds = 120 * scale();
    let mut n = 0usize;
    for (name, seed) in picture_seeds() {
        // The seed itself must load (else the mutations test nothing).
        let mut ctx = Ctx::default();
        if !name.starts_with("eps") && name != "dos-eps" && name != "pdf" {
            assert!(
                load_picture_bytes(&mut ctx, name, seed.clone()).is_ok(),
                "{name}: the seed does not load"
            );
        }
        for _ in 0..rounds {
            let mut s = seed.clone();
            mutate(&mut rng, &mut s, b"0123456789 #,\"\n\t");
            let mut ctx = Ctx::default();
            let _ = load_picture_bytes(&mut ctx, name, s.clone());
            n += 1;
            if n.is_multiple_of(16) {
                let file = dir.join(format!("p{n}"));
                std::fs::write(&file, &s).unwrap();
                let lang = *rng.pick(&langs);
                let _ = run(&["-L", lang], &picture_fig(&file, n.is_multiple_of(32)));
                std::fs::remove_file(&file).ok();
            }
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The gzip and `.Z` layers on their own, random and mutated.
#[test]
fn decompressors_never_panic() {
    setup();
    let mut rng = Rng::new(2);
    let gz = gzip(b"P5 2 1 255 \x00\xff");
    // "ab" compressed by compress(1): magic, 16 bits, block mode.
    let z: &[u8] = &[0x1f, 0x9d, 0x90, 0x61, 0xc4, 0x00];
    for _ in 0..2000 * scale() {
        let mut s = if rng.below(2) == 0 { gz.clone() } else { z.to_vec() };
        mutate(&mut rng, &mut s, b"");
        let _ = gunzip(&s);
        let _ = uncompress_lzw(&s);
        let n = rng.below(64);
        let mut junk: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
        junk.splice(0..0, [0x1f, 0x9d]);
        let _ = uncompress_lzw(&junk);
        junk[1] = 0x8b;
        let _ = gunzip(&junk);
    }
}

/// A figure with every kind of object, arrows, user colours, a compound,
/// texts with special characters and a picture.
fn rich_fig(pic: &std::path::Path) -> Vec<u8> {
    let mut s = HEAD.to_string();
    s.push_str("0 32 #ff8000\n0 33 #102030\n");
    s.push_str("6 0 0 4800 3600\n");
    s.push_str("1 3 0 2 32 7 50 -1 20 0.000 1 0.0000 600 600 300 200 600 600 900 800\n");
    s.push_str("2 1 1 3 0 7 40 -1 -1 4.000 0 0 -1 1 1 3\n\t1 1 1.00 60.00 120.00\n\t2 0 2.00 90.00 90.00\n\t 0 0 1200 300 2400 0\n");
    s.push_str("2 4 0 1 33 2 45 -1 43 0.000 0 0 7 0 0 5\n\t 100 100 1100 100 1100 700 100 700 100 100\n");
    s.push_str("# +shape\n2 3 2 1 0 4 46 -1 62 3.000 1 1 -1 0 0 4\n\t 0 0 600 0 300 500 0 0\n");
    s.push_str("5 1 0 1 0 7 50 -1 -1 0.000 0 1 1 1 1500.000 1500.000 1200 1500 1500 1200 1800 1500\n\t7 1 1.00 60.00 120.00\n\t3 2 1.00 60.00 120.00\n");
    s.push_str("3 5 0 1 0 0 50 0 0 0.000 0 1 0 4\n\t 1 1 2.00 60.00 120.00\n\t 0 0 600 0 600 600 0 600\n\t 0.000 1.000 -1.000 0.500\n");
    s.push_str("3 2 0 1 0 0 50 0 -1 0.000 0 0 0 3\n\t 0 0 600 900 1200 0\n\t 0.000 -1.000 0.000\n");
    s.push_str("4 0 0 50 -1 0 12 0.0000 4 150 405 300 2000 a\\\\b\\344 {}$%&_#~^ \\001\n");
    s.push_str("4 1 32 50 -1 2 14 0.5236 2 150 405 900 2400 $x^2$ \\\\textbf{y}\\001\n");
    s.push_str("4 2 0 50 -1 -1 10 1.5708 6 150 405 2400 2400 \u{e4}\u{f6}\u{df}\u{20ac} <&>\\001\n");
    s.push_str("4 0 0 50 -1 32 12 0.0000 4 150 405 300 2800 abc\\001\n");
    // quotes, brackets, backslashes and a carriage return in a comment: the
    // characters that end a string or a comment in the output languages
    s.push_str("#  a\rb %%x \\input{y} -- --> ]]>\n");
    s.push_str("4 0 0 50 -1 4 12 0.0000 4 150 405 300 3200 say \"hi\" [exec x] $y 'q' \\\\' \\\\\\001\n");
    s.push_str("-6\n");
    s.push_str(&format!(
        "2 5 0 1 0 -1 60 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 {}\n\t 3000 0 4200 0 4200 900 3000 900 3000 0\n",
        pic.display()
    ));
    s.into_bytes()
}

/// Mutated figures through every driver.
#[test]
fn drivers_never_panic_on_mutated_figures() {
    setup();
    let dir = temp_dir("drv");
    let pic = dir.join("p.ppm");
    std::fs::write(&pic, b"P6\n2 2\n255\n\x00\x10\x20\x30\x40\x50\x60\x70\x80\x90\xa0\xb0").unwrap();
    let seed = rich_fig(&pic);
    // The figure converts as it is, in every language.
    for &lang in &languages() {
        let (code, err) = run_err(&["-L", lang], &seed);
        assert_eq!(code, 0, "{lang}: the seed fails: {err}");
    }
    let alphabet = b"0123456789 -+.\n\t#\\\x01eE9999-6\r\xff";
    let langs = languages();
    let mut rng = Rng::new(3);
    for _ in 0..40 * scale() {
        let mut s = seed.clone();
        mutate(&mut rng, &mut s, alphabet);
        for &lang in &langs {
            let _ = run(&["-L", lang], &s);
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

const ENCODINGS: &[&str] = &[
    "0",
    "1",
    "2",
    "utf8",
    "UTF-8",
    "ISO-8859-1",
    "latin2",
    "iso-8859-15",
    "KOI8-R",
    "windows-1252",
    "CP437",
    "UTF-16",
    "UTF-16LE",
    "Shift_JIS",
    "EUC-JP",
    "gb18030",
    "big5",
    "x-user-defined",
    "replacement",
    "",
    "nonsense",
    "\u{e4}",
    "ISO-8859-1//TRANSLIT",
];

/// Random text bytes in every input encoding, in every language.
#[test]
fn encodings_never_panic() {
    setup();
    let langs = languages();
    let mut rng = Rng::new(4);
    for round in 0..60 * scale() {
        let n = 1 + rng.below(24);
        let mut text: Vec<u8> = (0..n)
            .map(|_| rng.next() as u8)
            .filter(|&b| b != b'\n' && b != 0)
            .collect();
        if round % 3 == 0 {
            text.extend_from_slice(b"\\\\\\344\\377\\");
        }
        let mut fig = format!(
            "{HEAD}4 {} 0 50 -1 {} 12 0.3 {} 150 405 300 600 ",
            rng.below(3),
            rng.below(35),
            rng.below(8)
        )
        .into_bytes();
        fig.extend_from_slice(&text);
        fig.extend_from_slice(b"\\001\n");
        fig.extend_from_slice(b"2 5 0 1 0 -1 60 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 ");
        fig.extend_from_slice(&text);
        fig.extend_from_slice(b".png\n\t 0 0 1200 0 1200 900 0 900 0 0\n");
        let enc = *rng.pick(ENCODINGS);
        for &lang in &langs {
            let _ = run(&["-L", lang, "-E", enc], &fig);
        }
    }
}

const VALUES: &[&str] = &[
    "0",
    "1",
    "-1",
    "2",
    "10",
    "99999999999",
    "-99999999999",
    "1e308",
    "-1e308",
    "1e-320",
    "nan",
    "inf",
    "-inf",
    "",
    " ",
    "a",
    "1:2",
    "-1:-2",
    "0,0",
    "1x1",
    "0x0",
    "99999x99999",
    "-0.5",
    "0.0001",
    "Letter",
    "A4",
    "a0",
    "B10",
    "10:20:30",
    "+-5",
    "+5",
    "-5,7",
    "+1,3:5,9",
    "1:",
    ":",
    ",",
    "-",
    "#ff0000",
    "#fff",
    "red",
    "Times-Roman",
    "pdftex",
    "x.tex",
    "\u{e4}\u{20ac}",
    "\\",
    "%s%n",
    "1.5:2.5:3.5:4.5",
];

/// Option values at the ends of `int` (found by the fuzz run, with
/// overflow checks).
#[test]
fn extreme_option_values() {
    setup();
    let fig = HEAD.to_string() + "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t1 1 1.00 60.00 120.00\n\t 0 0 1200 600\n";
    for v in ["-99999999999", "99999999999", "-2147483648", "2147483647"] {
        for (lang, letter) in [
            ("pict2e", "R"),
            ("pict2e", "b"),
            ("tikz", "b"),
            ("pict2e", "C"),
            ("mp", "p"),
        ] {
            let args = vec!["-L".to_string(), lang.to_string(), format!("-{letter}"), v.to_string()];
            let _ = run_args(args, fig.as_bytes());
        }
    }
}

/// Random command lines: options with and without values, in any order,
/// for every language. A value taken as an operand names an input file
/// (missing) or an output file (in the scratch working directory).
#[test]
fn option_parser_never_panics() {
    setup();
    let mut langs = languages();
    langs.extend(["", "nolang", "PS", "ps2", "xfig"]);
    let letters: Vec<char> = ('a'..='z').chain('A'..='Z').chain("0123456789?-#+=".chars()).collect();
    let fig = HEAD.to_string() + "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t1 1 1.00 60.00 120.00\n\t 0 0 1200 600\n4 0 0 50 -1 0 12 0.0 4 150 405 300 600 hi\\001\n";
    let mut rng = Rng::new(5);
    for _ in 0..1500 * scale() {
        let mut args: Vec<String> = vec!["-L".into(), rng.pick(&langs).to_string()];
        for _ in 0..rng.below(7) {
            let c = *rng.pick(&letters);
            match rng.below(4) {
                0 => args.push(format!("-{c}")),
                1 => args.push(format!("-{c}{}", rng.pick(VALUES))),
                _ => {
                    args.push(format!("-{c}"));
                    args.push(rng.pick(VALUES).to_string());
                }
            }
        }
        if rng.below(8) == 0 {
            args.push("-".into());
        }
        let n = args.len();
        if rng.below(2) == 0 && n > 2 {
            let i = 2 + rng.below(n - 2);
            let j = 2 + rng.below(n - 2);
            args.swap(i, j);
        }
        let _ = run_args(args, fig.as_bytes());
    }
}

/// Hostile sizes (FX4): millions of line breaks in one text, many huge ellipses, a long line with
/// hairline dashes and a huge dotted polygon with a pattern fill; each ends in a bounded time,
/// without a panic or an abort, in the drawn and the written languages.
#[test]
fn hostile_sizes_end_quickly() {
    setup();
    let mut fig = String::from(HEAD);
    // text of 300,000 line breaks
    fig.push_str("4 0 0 50 -1 0 12 0.0 4 100 100 100 100 a");
    fig.push_str(&"\\012".repeat(300_000));
    fig.push_str("b\\001\n");
    for i in 0..2000 {
        fig.push_str(&format!(
            "1 3 0 1 0 7 50 -1 -1 0.000 1 0.3 {i} {i} 900000 700000 0 0 900000 700000\n"
        ));
    }
    // 0.001-inch dashes along 30,000 inches, and a patterned arrowed polygon as large
    fig.push_str("2 1 1 1 0 7 50 -1 -1 0.001 0 0 -1 1 0 2\n\t1 1 1.00 60.00 120.00\n\t 0 0 36000000 600\n");
    fig.push_str("2 3 0 1 0 7 50 -1 45 0.000 0 0 -1 0 0 4\n\t 0 0 36000000 0 36000000 36000000 0 36000000\n");
    let t = std::time::Instant::now();
    for lang in ["eps", "pdf", "svg", "png", "pstex", "tikz"] {
        let _ = run(&["-L", lang, "-m", "0.0001"], fig.as_bytes());
    }
    assert!(t.elapsed().as_secs() < 120, "{:?}", t.elapsed());
}

/// Figures of the older formats (1.4, 2.0, 2.1, 3.0, 3.1), mutated, through
/// every driver: the readers of the old formats feed the same drivers.
#[test]
fn drivers_never_panic_on_old_format_figures() {
    setup();
    let seeds: Vec<Vec<u8>> = vec![
        b"#FIG 1.4\n80 2\n2 1 0 1 -1 0 0 2 0.0 0 0\n10 10 50 10 50 50 9999 9999\n1 3 0 1 -1 0 0 1 0.0 1 0.0 100 100 30 30\n".to_vec(),
        b"#FIG 2.0\n80 2\n4 0 0 12 0 -1 0 0.0 0 10 30 5 5 hi\x01\n2 1 0 1 -1 0 0 0 0.0 7 1 0\n0 0 100 100 9999 9999\n".to_vec(),
        b"#FIG 2.1\n80 2\n2 4 0 1 -1 0 0 0 0.0 7 0 0\n0 0 50 0 50 50 0 50 0 0 9999 9999\n3 1 0 1 -1 0 0 0 0.0 0 0\n0 0 50 50 100 0 9999 9999\n0 1 0\n".to_vec(),
        b"#FIG 3.0\nPortrait\nCenter\nMetric\n1200 2\n# c1\n2 1 0 1 -1 7 0 0 -1 0.000 0 0 -1 0 0 2\n\t 0 0 600 600\n1 3 0 1 0 7 50 0 -1 0.000 1 0.0000 600 600 300 200 600 600 900 800\n4 0 0 50 0 0 12 0.0000 4 150 405 300 2000 abc\\001\n".to_vec(),
        b"#FIG 3.1\nLandscape\nCenter\nInches\n1200 2\n3 3 0 1 0 7 50 -1 -1 0.0 0 0 0 3\n 0 0 1200 0 0 600\n 1 2 3 4\n".to_vec(),
    ];
    let langs = languages();
    for s in &seeds {
        for &lang in &langs {
            let _ = run(&["-L", lang], s);
        }
    }
    let alphabet = b"0123456789 -+.\n\t#\\\x01eE9999-6\r\xff";
    let mut rng = Rng::new(11);
    for round in 0..30 * scale() {
        let mut s = seeds[round % seeds.len()].clone();
        mutate(&mut rng, &mut s, alphabet);
        for &lang in &langs {
            let _ = run(&["-L", lang], &s);
        }
    }
}

/// The reader as an editor uses it (`Ctx::editing`: values fixed up as xfig
/// does, NULs in lines tolerated) and with the splines a driver keeps
/// (`keep_splines`), then converted by a few drivers.
#[test]
fn editing_reader_and_kept_splines_never_panic() {
    use fig2dev::{convert, drivers, read::readfp_fig};
    setup();
    let dir = temp_dir("edit");
    let pic = dir.join("p.ppm");
    std::fs::write(&pic, b"P6\n2 2\n255\n\x00\x10\x20\x30\x40\x50\x60\x70\x80\x90\xa0\xb0").unwrap();
    let seed = rich_fig(&pic);
    let alphabet = b"0123456789 -+.\n\t#\\\x01eE9999-6\r\0\xff";
    let mut rng = Rng::new(13);
    for round in 0..60 * scale() {
        let mut s = seed.clone();
        mutate(&mut rng, &mut s, alphabet);
        for editing in [true, false] {
            for keep in [true, false] {
                let mut ctx = Ctx {
                    editing,
                    keep_splines: keep,
                    ..Ctx::default()
                };
                let Ok(objects) = readfp_fig(&mut ctx, &s) else {
                    continue;
                };
                let lang = ["eps", "svg", "tikz", "pic"][round % 4];
                let mut c = Ctx {
                    lang: lang.into(),
                    editing,
                    keep_splines: keep,
                    ..Ctx::default()
                };
                let mut dev = drivers::driver(lang).unwrap();
                c.keep_splines = dev.keeps_splines();
                let _ = convert(&mut c, dev.as_mut(), &objects);
            }
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Figures that are big in one way or another, through every driver: many
/// points, coordinates and sizes at the ends of `int`.
#[test]
fn stress_sizes_never_panic() {
    setup();
    let mut many = HEAD.to_string();
    many.push_str("2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 20000\n\t");
    for i in 0..20000 {
        many.push_str(&format!(" {} {}", (i * 7) % 9000, (i * 13) % 7000));
    }
    many.push('\n');
    many.push_str("3 4 0 1 0 7 50 -1 -1 0.000 0 0 0 3000\n\t");
    for i in 0..3000 {
        many.push_str(&format!(" {} {}", (i * 17) % 9000, (i * 5) % 7000));
    }
    many.push_str("\n\t");
    for i in 0..3000 {
        many.push_str(if i % 2 == 0 { " 1.000" } else { " -1.000" });
    }
    many.push('\n');
    let big = HEAD.to_string()
        + "1 1 0 2147483647 0 7 50 -1 20 0.000 1 0.0000 2147483647 -2147483648 2147483647 2147483647 0 0 1 1\n\
           2 2 0 1 0 7 50 -1 20 0.000 0 0 -1 0 0 5\n\t -2147483648 -2147483648 2147483647 -2147483648 2147483647 2147483647 -2147483648 2147483647 -2147483648 -2147483648\n\
           5 1 0 1 0 7 50 -1 -1 0.000 0 1 0 0 0.000 0.000 -2147483648 0 0 2147483647 2147483647 0\n\
           4 0 0 50 -1 0 100000000 0.0000 4 2147483647 2147483647 -2147483648 2147483647 big\\001\n";
    for (name, fig) in [("many points", many), ("int limits", big)] {
        for &lang in &languages() {
            let t = std::time::Instant::now();
            let _ = run(&["-L", lang], fig.as_bytes());
            assert!(t.elapsed().as_secs() < 120, "{name} in {lang}: {:?}", t.elapsed());
        }
    }
}
