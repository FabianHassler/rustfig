#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Hostile pictures that are small but ask for much: time bombs and huge
//! allocations. Each test builds a tiny input, runs the decoder and
//! asserts a bound on the time or the outcome.

use std::time::{Duration, Instant};

#[cfg(unix)]
use fig2dev::util::readpics::open_stream;
use fig2dev::util::readpics::{eps_preview, load_picture_bytes, read_eps, read_pdf};
use fig2dev::Ctx;

// The workspace forbids `unsafe`, so no counting allocator: a memory bound
// is checked as a time bound (a huge allocation that is filled or read is
// slow), and by running one test under `/usr/bin/time -l`
// (maximum resident set size), as the changelog's numbers were taken.

fn raster(p: fig2dev::util::readpics::LoadedPicture) -> figbase::image::RasterImage {
    let fig2dev::util::readpics::LoadedPicture::Raster(r) = p else {
        panic!("not a raster")
    };
    r
}

/// Runs `f`; returns its value and the time it took.
fn measure<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed())
}

fn le16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn le32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// A PCX header: planar 1 bit, `planes` planes, w x h, line length `byteline`.
fn pcx_header(w: u16, h: u16, planes: u8, byteline: u16) -> Vec<u8> {
    let mut v = vec![0u8; 128];
    v[0] = 10;
    v[1] = 5;
    v[2] = 1;
    v[3] = 1;
    v[8..10].copy_from_slice(&(w - 1).to_le_bytes());
    v[10..12].copy_from_slice(&(h - 1).to_le_bytes());
    v[65] = planes;
    v[66..68].copy_from_slice(&byteline.to_le_bytes());
    v
}

#[test]
fn pcx_header_only_is_not_a_time_bomb() {
    let data = pcx_header(1, 65535, 1, 0xFFFF);
    let (r, d) = measure(|| load_picture_bytes(&mut Ctx::default(), "a.pcx", data));
    assert!(d < Duration::from_secs(5), "PCX of 128 bytes took {d:?}");
    // the picture is still read, as the missing data are 0xff as in C
    let r = raster(r.unwrap());
    assert_eq!((r.width, r.height), (1, 65535));
    assert_eq!(r.rgba.len(), 65535 * 4);
}

#[test]
fn pcx_truncated_still_fills_with_ff() {
    // A short 8 bit file reads 0xff past its end, as C's fgetc (-1) does.
    let mut data = vec![0u8; 128];
    data[0] = 10;
    data[1] = 5;
    data[2] = 1;
    data[3] = 8;
    data[8] = 3;
    data[10] = 1;
    data[65] = 1;
    data[66] = 4;
    data.extend_from_slice(&[7, 8, 9, 10]);
    let r = raster(load_picture_bytes(&mut Ctx::default(), "a.pcx", data).unwrap());
    assert_eq!((r.width, r.height), (4, 2));
    assert_eq!(r.rgba.len(), 4 * 2 * 4);
    // the file has no palette and every pixel is 0xff (white), data or fill
    assert!(r.rgba.iter().all(|&b| b == 255), "{:?}", r.rgba);
}

/// A 2 x 2*`strips` palette TIFF (`image` reads none: `palette_tiff` does), 2 rows a strip, every strip the same LZW data
/// that decodes to `n` zeros.
fn lzw_tiff(n: usize, strips: u32) -> Vec<u8> {
    use std::io::Read;
    let mut lzw = Vec::new();
    weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
        .into_stream(&mut lzw)
        .encode_all(std::io::BufReader::new(std::io::repeat(0).take(n as u64)))
        .status
        .unwrap();
    let entries: [(u16, u16, u32, u32); 10] = [
        (256, 3, 1, 2),
        (257, 3, 1, 2 * strips),
        (258, 3, 1, 8),
        (259, 3, 1, 5),
        (262, 3, 1, 3),
        (273, 4, strips, 0),
        (277, 3, 1, 1),
        (278, 3, 1, 2),
        (279, 4, strips, 0),
        (320, 3, 768, 0),
    ];
    let ifd_len = 2 + entries.len() as u32 * 12 + 4;
    let tables = 8 + ifd_len;
    // the strips' offset and count arrays (when there are several), then
    // the colour map, then the data
    let multi = strips > 1;
    let cmap_at = tables + if multi { 8 * strips } else { 0 };
    let data_at = cmap_at + 1536;
    let mut v = b"II*\0".to_vec();
    le32(&mut v, 8);
    le16(&mut v, entries.len() as u16);
    for (tag, ty, count, val) in entries {
        le16(&mut v, tag);
        le16(&mut v, ty);
        le32(&mut v, count);
        let val = match tag {
            273 if multi => tables,
            279 if multi => tables + 4 * strips,
            273 => data_at,
            279 => lzw.len() as u32,
            320 => cmap_at,
            _ => val,
        };
        if matches!(ty, 3) && count == 1 {
            le16(&mut v, val as u16);
            le16(&mut v, 0);
        } else {
            le32(&mut v, val);
        }
    }
    le32(&mut v, 0);
    if multi {
        for _ in 0..strips {
            le32(&mut v, data_at);
        }
        for _ in 0..strips {
            le32(&mut v, lzw.len() as u32);
        }
    }
    for i in 0..768u32 {
        le16(&mut v, (i % 256 * 257) as u16);
    }
    v.extend_from_slice(&lzw);
    v
}

#[test]
fn tiff_lzw_strip_is_capped() {
    let data = lzw_tiff(40 << 20, 1);
    assert!(data.len() < 1 << 20, "the bomb is small: {}", data.len());
    let r = raster(load_picture_bytes(&mut Ctx::default(), "a.tif", data.clone()).unwrap());
    // the strip is cut at the rows the picture has: 2 x 2, all palette entry 0
    assert_eq!((r.width, r.height), (2, 2));
    assert!(r.rgba.chunks(4).all(|p| p == [0, 0, 0, 255]));
}

#[test]
fn tiff_lzw_many_strips_are_capped() {
    let data = lzw_tiff(8 << 20, 6);
    let r = raster(load_picture_bytes(&mut Ctx::default(), "a.tif", data.clone()).unwrap());
    assert_eq!((r.width, r.height), (2, 12));
    assert!(r.rgba.chunks(4).all(|p| p == [0, 0, 0, 255]));
}

#[test]
fn epsi_preview_checks_before_allocating() {
    let ps = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 65535 65535\n%%BeginPreview: 65535 65535 8 65535\n%FF\n%%EndPreview\n";
    let r = eps_preview(ps, 65535, 65535);
    assert!(r.is_none());
    // a preview that is there reads: 2 x 1 pixels, 8 bits, two hex lines of one row
    let ps = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 2 1\n%%BeginPreview: 2 1 8 1\n%00ff\n%%EndPreview\n";
    let img = eps_preview(ps, 2, 1).unwrap();
    assert_eq!((img.width, img.height), (2, 1));
    assert_eq!(img.rgba.len(), 8);
}

#[test]
fn xpm_ncolors_bounded_by_data() {
    let mut data = b"/* XPM */\nstatic char *a[] = {\n\"1 1 33554432 1\",\n".to_vec();
    for _ in 0..(3 << 20) {
        data.extend_from_slice(b"\"\",\n");
    }
    let r = load_picture_bytes(&mut Ctx::default(), "a.xpm", data);
    assert_eq!(r.err().as_deref(), Some("a.xpm: Bad XPM format"));
}

#[test]
fn xpm_still_reads() {
    let data = b"/* XPM */\nstatic char *a[] = {\n\"2 1 2 1\",\n\". c None\",\n\"# c #ff0000\",\n\".#\"};\n".to_vec();
    let r = raster(load_picture_bytes(&mut Ctx::default(), "a.xpm", data).unwrap());
    assert_eq!((r.width, r.height), (2, 1));
    assert_eq!(&r.rgba[4..8], [255, 0, 0, 255], "the second pixel is red");
}

#[test]
fn ppm_reserves_only_what_the_data_can_fill() {
    let data = b"P3\n5000 5000\n255\n1 2 3\n".to_vec();
    let r = load_picture_bytes(&mut Ctx::default(), "a.ppm", data);
    assert_eq!(r.err().as_deref(), Some("a.ppm: Bad PPM format"));
    let data = b"P6\n5000 5000\n255\n123".to_vec();
    let r = load_picture_bytes(&mut Ctx::default(), "a.ppm", data);
    assert_eq!(r.err().as_deref(), Some("a.ppm: Bad PPM format"));
    // a complete one reads
    let data = b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06".to_vec();
    let r = raster(load_picture_bytes(&mut Ctx::default(), "a.ppm", data).unwrap());
    assert_eq!(r.rgba, [1, 2, 3, 255, 4, 5, 6, 255]);
}

#[cfg(unix)]
#[test]
fn pictures_are_read_from_regular_files_only() {
    let ctx = Ctx::default();
    let (r, d) = measure(|| open_stream(&ctx, "/dev/zero"));
    let e = r.expect_err("/dev/zero is no picture");
    assert!(e.contains("not a regular file"), "{e}");
    assert!(d < Duration::from_secs(2), "{d:?}");

    // a symlink to a regular file is fine
    let dir = std::env::temp_dir().join(format!("fig2dev-pichostile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.ppm");
    std::fs::write(&file, b"P6\n1 1\n255\n\x01\x02\x03").unwrap();
    let link = dir.join("link.ppm");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    let s = open_stream(&ctx, link.to_str().unwrap()).unwrap();
    assert_eq!(s.data.len(), 14);
    // a directory is no picture either
    assert!(open_stream(&ctx, dir.to_str().unwrap()).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn degenerate_bounding_boxes_are_invalid() {
    for bb in ["0 0 0 0", "10 10 10 50", "0 0 50 0", "50 50 10 10"] {
        let mut pic = fig2dev::object::Pic::default();
        let eps = format!("%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: {bb}\n");
        read_eps(eps.as_bytes(), &mut pic).unwrap();
        assert!(pic.bit_size.x > 0 && pic.bit_size.y > 0, "EPS {bb}: {:?}", pic.bit_size);
        let mut pic = fig2dev::object::Pic::default();
        let pdf = format!("%PDF-1.4\n/MediaBox [{bb}]\n");
        assert!(read_pdf(pdf.as_bytes(), &mut pic).is_err(), "PDF {bb}");
    }
    // a good box is unchanged
    let mut pic = fig2dev::object::Pic::default();
    read_eps(b"%!PS\n%%BoundingBox: 1 2 31 52\n", &mut pic).unwrap();
    assert_eq!((pic.bit_size.x, pic.bit_size.y), (30, 50));
}
