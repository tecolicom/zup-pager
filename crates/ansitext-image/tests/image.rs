use ansitext_image::*;
use std::path::{Path, PathBuf};

/// A directory of its own for a test, removed at the end
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let d = std::env::temp_dir().join(format!("ansitext-image-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Temp(d)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An image of w x h pixels, of the format of the name
fn make(dir: &Temp, name: &str, w: u32, h: u32) -> PathBuf {
    let path = dir.path(name);
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 128]));
    img.save(&path).unwrap();
    path
}

/// All the types
const ALL: &[Kind] = &[Kind::Png, Kind::Jpeg, Kind::Gif];

fn room(cols: usize, rows: usize, width: usize, max_rows: Option<usize>) -> Room {
    Room {
        term: (cols, rows),
        cell: None,
        width,
        rows: max_rows,
    }
}

#[test]
fn info_reads_headers() {
    let d = Temp::new("info");
    let i = info(&make(&d, "a.png", 640, 400)).unwrap();
    assert_eq!((i.width, i.height, i.kind), (640, 400, Kind::Png));
    let i = info(&make(&d, "b.gif", 96, 96)).unwrap();
    assert_eq!((i.width, i.height, i.kind), (96, 96, Kind::Gif));
    let i = info(&make(&d, "c.jpg", 1600, 1200)).unwrap();
    assert_eq!((i.width, i.height, i.kind), (1600, 1200, Kind::Jpeg));
}

#[test]
fn info_rejects_others() {
    let d = Temp::new("others");
    for (name, data) in [
        ("empty.png", &b""[..]),
        ("short.png", b"\x89PNG"),
        (
            "text.png",
            b"this is not an image, but a text of some length\n",
        ),
    ] {
        std::fs::write(d.path(name), data).unwrap();
        assert!(info(&d.path(name)).is_none(), "{name}");
    }
    assert!(info(Path::new("/nonexistent/a.png")).is_none());
}

#[test]
fn cells_by_width() {
    assert_eq!(cells(640., 400., &room(80, 40, 0, None)), Some((80, 24)));
}

#[test]
fn cells_by_rows() {
    assert_eq!(cells(400., 1600., &room(80, 40, 0, None)), Some((19, 36)));
}

#[test]
fn cells_small_kept() {
    assert_eq!(cells(96., 96., &room(80, 40, 0, None)), Some((12, 6)));
}

#[test]
fn cells_no_room() {
    assert_eq!(cells(96., 96., &room(0, 0, 0, None)), None);
}

// the rows given are taken as they are, and the margin is left only
// from the rows of the terminal
#[test]
fn cells_rows_given() {
    assert_eq!(
        cells(400., 1600., &room(80, 40, 0, Some(40))),
        Some((21, 40))
    );
    assert_eq!(cells(400., 1600., &room(80, 40, 0, Some(1))), Some((1, 1)));
    assert_eq!(cells(400., 1600., &room(80, 40, 0, Some(0))), None);
    assert_eq!(cells(400., 1600., &room(80, 4, 0, None)), None);
}

#[test]
fn placeholders_form() {
    assert_eq!(
        placeholders(0x01abcd, 1, 2),
        "\x1b[38;2;1;171;205m\u{10EEEE}\u{030D}\u{0305}\u{10EEEE}\u{030D}\u{030D}\x1b[39m"
    );
}

#[test]
fn max_cells_is_297() {
    assert_eq!(max_cells(), 297);
}

#[test]
fn apc_chunks() {
    let s = apc("a=T,i=1", &[0u8; 5000]);
    let parts: Vec<&str> = s.split("\x1b\\").filter(|p| !p.is_empty()).collect();
    assert_eq!(parts.len(), 2, "{}", s.len());
    assert!(parts[0].starts_with("\x1b_Ga=T,i=1,m=1;"));
    assert!(parts[1].starts_with("\x1b_Gq=2,m=0;"));
    // 5000 bytes are 6668 of base64: 4096 and the rest
    assert_eq!(parts[0].len() - "\x1b_Ga=T,i=1,m=1;".len(), 4096);
    assert_eq!(parts[1].len() - "\x1b_Gq=2,m=0;".len(), 6668 - 4096);
}

#[test]
fn png_reduced() {
    let d = Temp::new("reduced");
    let f = make(&d, "big.jpg", 1600, 1200);
    let data = png(&f, &info(&f).unwrap(), 160).unwrap();
    assert!(data.starts_with(b"\x89PNG"));
    std::fs::write(d.path("out.png"), &data).unwrap();
    let i = info(&d.path("out.png")).unwrap();
    assert_eq!((i.width, i.height), (160, 120));
}

#[test]
fn png_as_is() {
    let d = Temp::new("asis");
    let f = make(&d, "small.png", 64, 40);
    let data = png(&f, &info(&f).unwrap(), 160).unwrap();
    assert_eq!(data, std::fs::read(&f).unwrap());
}

#[test]
fn rows_shape() {
    let d = Temp::new("rows");
    let f = make(&d, "a.png", 640, 400);
    let img = rows(
        &f,
        &[Kind::Png],
        None,
        &room(80, 40, 0, None),
        None,
        &Way::default(),
    )
    .unwrap();
    assert_eq!(img.send, None);
    let rows = img.rows;
    assert_eq!(rows.len(), 24);
    assert!(rows[0].starts_with("\x1b_Ga=T,U=1,i="));
    assert!(
        rows[0].contains(",f=100,q=2,c=80,r=24,m="),
        "{}",
        &rows[0][..60]
    );
    assert!(rows[1..].iter().all(|r| !r.contains("\x1b_G")));
    let color = |r: &str| {
        let at = r.find("\x1b[38;2;").unwrap();
        r[at..at + r[at..].find('m').unwrap()].to_string()
    };
    for r in &rows {
        assert_eq!(r.matches('\u{10EEEE}').count(), 80);
        assert_eq!(color(r), color(&rows[0]));
    }
}

#[test]
fn rows_type_filtered() {
    let d = Temp::new("filtered");
    let f = make(&d, "a.gif", 96, 96);
    let way = Way::default();
    assert!(rows(&f, &[Kind::Png], None, &room(80, 40, 0, None), None, &way).is_none());
    // no types, no images, as in ansitext-markdown
    assert!(rows(&f, &[], None, &room(80, 40, 0, None), None, &way).is_none());
    assert_eq!(
        rows(&f, &[Kind::Gif], None, &room(80, 40, 0, None), None, &way)
            .unwrap()
            .rows
            .len(),
        6
    );
}

fn unbase64(s: &str) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut n, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes() {
        let Some(v) = T.iter().position(|t| *t == c) else {
            continue;
        };
        n = (n << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    out
}

/// The path of the APC which sends a file (t=f), or none
fn sent_path(row: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let at = row.find("\x1b_Ga=T,")?;
    let apc = &row[at..at + row[at..].find("\x1b\\")?];
    if !apc.contains(",t=f,") {
        return None;
    }
    let b64 = &apc[apc.find(';')? + 1..];
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&unbase64(b64))))
}

fn file_way(cache: Option<PathBuf>) -> Way {
    Way {
        form: Form::File,
        cache,
        ..Way::default()
    }
}

#[test]
fn rows_file_png() {
    let d = Temp::new("file-png");
    let f = make(&d, "a.png", 2000, 1000);
    let img = rows(&f, ALL, None, &room(80, 40, 0, None), None, &file_way(None)).unwrap();
    assert_eq!(sent_path(&img.rows[0]), Some(f.canonicalize().unwrap()));
    assert!(img.rows[0].contains(",c=80,"));
    assert!(img.rows[1..].iter().all(|r| !r.contains("\x1b_G")));
}

#[test]
fn rows_file_utf8_path() {
    let d = Temp::new("file-utf8");
    std::fs::create_dir_all(d.path("画 像 dir")).unwrap();
    let f = d.path("画 像 dir/a.png");
    image::RgbImage::from_fn(64, 32, |x, y| image::Rgb([x as u8, y as u8, 1]))
        .save(&f)
        .unwrap();
    let img = rows(&f, ALL, None, &room(80, 40, 0, None), None, &file_way(None)).unwrap();
    assert_eq!(sent_path(&img.rows[0]), Some(f.canonicalize().unwrap()));
}

#[test]
fn rows_file_jpeg_cache() {
    let d = Temp::new("file-jpeg");
    let f = make(&d, "a.jpg", 2000, 1000);
    let cache = d.path("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let way = file_way(Some(cache.clone()));
    let img = rows(&f, ALL, None, &room(80, 40, 0, None), None, &way).unwrap();
    let png = sent_path(&img.rows[0]).unwrap();
    assert!(png.starts_with(&cache), "{png:?}");
    let made = image::open(&png).unwrap();
    assert!(made.width() <= 80 * 8 * 2, "{}", made.width());
    let time = std::fs::metadata(&png).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let again = rows(&f, ALL, None, &room(80, 40, 0, None), None, &way).unwrap();
    assert_eq!(sent_path(&again.rows[0]), Some(png.clone()));
    assert_eq!(std::fs::metadata(&png).unwrap().modified().unwrap(), time);
}

#[test]
fn rows_file_jpeg_no_cache() {
    let d = Temp::new("file-jpeg-none");
    let f = make(&d, "a.jpg", 200, 100);
    let img = rows(&f, ALL, None, &room(80, 40, 0, None), None, &file_way(None)).unwrap();
    assert!(img.rows[0].starts_with("\x1b_Ga=T,U=1,"));
    assert_eq!(sent_path(&img.rows[0]), None);
}

#[test]
fn rows_once() {
    let d = Temp::new("once");
    let f = make(&d, "a.png", 640, 400);
    let way = Way {
        once: true,
        ..Way::default()
    };
    let img = rows(&f, ALL, None, &room(80, 40, 0, None), None, &way).unwrap();
    assert!(img.rows.iter().all(|r| !r.contains("\x1b_G")));
    assert!(img.send.unwrap().starts_with("\x1b_Ga=T,U=1,"));
}

#[test]
fn cache_dir_checks() {
    use std::os::unix::fs::PermissionsExt;
    let d = Temp::new("cache-dir");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let c = cache_dir(&d.0, "t").unwrap();
    assert!(c.starts_with(&d.0));
    assert_eq!(mode(&c), 0o700);
    std::fs::set_permissions(&c, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(cache_dir(&d.0, "t"), Some(c.clone()));
    assert_eq!(mode(&c), 0o700);
    // a link is not taken
    let other = d.path("other");
    std::fs::create_dir_all(&other).unwrap();
    std::os::unix::fs::symlink(&c, other.join(c.file_name().unwrap())).unwrap();
    assert_eq!(cache_dir(&other, "t"), None);
}

#[test]
fn send_tmux() {
    let a = "\x1b_Ga=T,i=1;AAAA\x1b\\".to_string();
    let b = "\x1b_Ga=T,i=2;AAAA\x1b\\".to_string();
    let mut out = Vec::new();
    send(&mut out, &[a.clone(), b.clone()], true).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.starts_with("\x1bPtmux;"));
    assert_eq!(out.matches("\x1bPtmux;").count(), 1);
    let mut plain = Vec::new();
    send(&mut plain, &[a.clone(), b.clone()], false).unwrap();
    assert_eq!(String::from_utf8(plain).unwrap(), a + &b);
}

#[test]
fn queue_shared() {
    let q = Queue::default();
    let r = q.clone();
    r.push("x".into());
    assert_eq!(q.take(), ["x"]);
    assert!(q.take().is_empty());
}

// the PNG made of an image is kept by the way and its copies, and made
// again only of a file changed: the file cut short, but of the same
// time, is not read again (it would be drawn in part)
#[test]
fn rows_png_kept() {
    let d = Temp::new("kept");
    let f = make(&d, "big.jpg", 1600, 1200);
    let r = room(80, 40, 0, None);
    let way = Way::default();
    let first = rows(&f, ALL, None, &r, None, &way).unwrap();
    // the data of the first chunk, without the id
    let data = |i: &Image| {
        let after = i.rows[0].split_once(';').unwrap().1;
        after.split("\x1b\\").next().unwrap().to_string()
    };
    let time = std::fs::metadata(&f).unwrap().modified().unwrap();
    let bytes = std::fs::read(&f).unwrap();
    std::fs::write(&f, &bytes[..bytes.len() / 2]).unwrap();
    let set = |t| {
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(t)
            .unwrap()
    };
    set(time);
    let made = |way: &Way| rows(&f, ALL, None, &r, None, way).map(|i| data(&i));
    let kept = Some(data(&first));
    assert_eq!(made(&way.clone()), kept);
    // not by another way, nor when the file is changed
    assert_ne!(made(&Way::default()), kept);
    set(time + std::time::Duration::from_secs(1));
    assert_ne!(made(&way), kept);
}
