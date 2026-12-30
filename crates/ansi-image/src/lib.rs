//! Images for the terminal, by the Unicode placeholders of the kitty
//! graphics protocol, as Text::ANSI::Image (0.07) and its kitty method
//! draw them.
//!
//! An image is shown by rows of the placeholder character U+10EEEE, one
//! for a cell, with the numbers of the row and the column as combining
//! characters and the id of the image as the foreground color.  Its data
//! is put at the beginning of the first row, as an APC which makes a
//! "virtual placement" of the image (`U=1`), so that a pager which
//! passes it on sends it again whenever the row is shown (the `data`
//! way of `image_inline`).  The rows are plain text with a color, so
//! they are laid out and paged as any text.
//!
//! The rows are made without the terminal or the environment: their
//! sizes are given in a [`Room`].  The modules which ask the terminal
//! keep what they read apart from what they write and send, which
//! touch nothing (see [`probe`]).

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

include!("diacritics.rs");

pub mod probe;
mod send;
pub use send::{Form, Pngs, Queue, Way, cache_dir, cached_png, send};
pub mod terminal;
pub mod tmux;

/// The placeholder of a cell of an image
pub const PLACEHOLDER: char = '\u{10EEEE}';

/// The pixels of an image which a cell takes, unless another size is
/// given (`TERM_CELLSIZE`): about a character of the text of a web page
/// (16 pixels of CSS), so that an image takes as much of the width of
/// the text as in a browser
pub const CELL: (f64, f64) = (8.0, 17.0);

/// Lines of the terminal which an image leaves free
pub const MARGIN: usize = 4;

/// The most columns and rows of an image: a row and a column are each a
/// combining character
pub fn max_cells() -> usize {
    DIACRITICS.len()
}

/// The types of images which are known
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Gif,
}

impl Kind {
    /// The type of a name: png, jpeg or gif
    pub fn from_name(name: &str) -> Option<Kind> {
        match name {
            "png" => Some(Kind::Png),
            "jpeg" => Some(Kind::Jpeg),
            "gif" => Some(Kind::Gif),
            _ => None,
        }
    }
}

/// The width, the height and the type of an image
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub kind: Kind,
}

/// The width, height and type of an image file, read from its header:
/// only what the header says is believed, not the name of the file.
/// None when it is none of the types, or not a regular file (a FIFO
/// would block the open).
pub fn info(path: &Path) -> Option<Info> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(32);
    f.by_ref().take(32).read_to_end(&mut head).ok()?;
    let be16 = |b: &[u8]| u32::from(u16::from_be_bytes([b[0], b[1]]));
    if head.len() >= 24 && head.starts_with(b"\x89PNG\r\n\x1a\n") && &head[12..16] == b"IHDR" {
        let n = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
        return Some(Info {
            width: n(16),
            height: n(20),
            kind: Kind::Png,
        });
    }
    if head.len() >= 10 && (head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a")) {
        let n = |i: usize| u32::from(u16::from_le_bytes([head[i], head[i + 1]]));
        return Some(Info {
            width: n(6),
            height: n(8),
            kind: Kind::Gif,
        });
    }
    if head.starts_with(b"\xff\xd8") {
        // the markers up to a start of frame: SOF0-SOF15 but DHT, JPG
        // and DAC
        let data = std::fs::read(path).ok()?;
        let mut at = 2;
        while at + 4 <= data.len() {
            let (ff, kind, len) = (data[at], data[at + 1], be16(&data[at + 2..]) as usize);
            if ff != 0xff || len < 2 {
                break;
            }
            if (0xc0..=0xcf).contains(&kind) && ![0xc4, 0xc8, 0xcc].contains(&kind) {
                let sof = data.get(at + 4..at + 9)?;
                return Some(Info {
                    width: be16(&sof[3..]),
                    height: be16(&sof[1..]),
                    kind: Kind::Jpeg,
                });
            }
            at += 2 + len;
        }
    }
    None
}

/// The room of an image: the columns and rows of the terminal, the
/// pixels of a cell when they are not [`CELL`], and the most columns
/// and rows which the image may take (`width` 0: the width of the
/// terminal; `rows` none: its height but [`MARGIN`] lines, which is
/// left by the caller when it gives them)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub term: (usize, usize),
    pub cell: Option<(f64, f64)>,
    pub width: usize,
    pub rows: Option<usize>,
}

/// The size of an image of `w` x `h` pixels in cells: as large as its
/// pixels, and not larger than the room and [`max_cells`].  None when
/// there is no room.
pub fn cells(w: f64, h: f64, room: &Room) -> Option<(usize, usize)> {
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    let (tcols, trows) = room.term;
    if tcols == 0 && trows == 0 {
        return None;
    }
    let (cw, ch) = room.cell.unwrap_or(CELL);
    let max = max_cells();
    let max_cols = if room.width > 0 { room.width } else { tcols }.min(max);
    let max_rows = room.rows.unwrap_or(trows.saturating_sub(MARGIN)).min(max);
    if max_cols < 1 || max_rows < 1 {
        return None;
    }
    let mut cols = ((w / cw).ceil() as usize).min(max_cols);
    let mut rows = (cols as f64 * cw * h / w / ch).ceil() as usize;
    if rows > max_rows {
        rows = max_rows;
        cols = ((rows as f64 * ch * w / h / cw).floor() as usize).max(1);
    }
    Some((cols, rows))
}

static SERIAL: AtomicU32 = AtomicU32::new(0);

/// A new id of an image: of the process and of a serial number
pub fn new_id() -> u32 {
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    (((std::process::id() & 0xffff) << 8) | (serial & 0xff)) | 0x010000
}

/// The cells of the row `row` of the image `id`, in its color
pub fn placeholders(id: u32, row: usize, cols: usize) -> String {
    let mut s = format!(
        "\x1b[38;2;{};{};{}m",
        (id >> 16) & 255,
        (id >> 8) & 255,
        id & 255
    );
    for c in DIACRITICS.iter().take(cols) {
        s.push(PLACEHOLDER);
        s.push(DIACRITICS[row]);
        s.push(*c);
    }
    s.push_str("\x1b[39m");
    s
}

/// The APC which sends `data` with `keys`, in chunks of 4096 bytes of
/// base64
pub fn apc(keys: &str, data: &[u8]) -> String {
    let b64 = base64(data);
    let chunks: Vec<&[u8]> = b64.as_bytes().chunks(4096).collect();
    let last = chunks.len().saturating_sub(1);
    let mut s = String::with_capacity(b64.len() + chunks.len() * 20);
    for (i, c) in chunks.iter().enumerate() {
        let more = u8::from(i < last);
        if i == 0 {
            s.push_str(&format!("\x1b_G{keys},m={more};"));
        } else {
            s.push_str(&format!("\x1b_Gq=2,m={more};"));
        }
        // base64 is ASCII
        s.push_str(std::str::from_utf8(c).unwrap_or_default());
        s.push_str("\x1b\\");
    }
    s
}

pub(crate) fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// A PNG of the image, not wider than `max_width` pixels: the file
/// itself when it is such a PNG and is read whole, or one made of it (the first frame of
/// a GIF), reduced keeping its shape.  None when it cannot be read.
pub fn png(path: &Path, info: &Info, max_width: u32) -> Option<Vec<u8>> {
    if info.kind == Kind::Png && info.width <= max_width {
        // a file cut short has a header all the same
        let data = std::fs::read(path).ok()?;
        image::load_from_memory_with_format(&data, image::ImageFormat::Png).ok()?;
        return Some(data);
    }
    let mut img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    if img.width() > max_width.max(1) {
        img = img.resize(
            max_width.max(1),
            u32::MAX,
            image::imageops::FilterType::Triangle,
        );
    }
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// The rows of an image: lines of text without newlines, and what is
/// sent once, or none when it is not shown, because the file is not an
/// image, its type is not in `types` (none when it is empty), it cannot
/// be read, or there is no room.  `size` is the size given (the width
/// and height of an HTML `<img>`, in pixels of CSS), one of them alone
/// keeping the shape, for the cells.
///
/// The image is sent as `way` says: by its data, reduced to the pixels
/// of its cells, of [`CELL`] or of the screen (`screen_cell_width`)
/// when it is finer, as it is sent again whenever it is shown; or by
/// the path of its file, a PNG as it is, which the terminal reduces,
/// or one made of another type in the cache, twice as fine, as the
/// data sent once.  It is at the beginning of the first row, or kept
/// in [`Image::send`] when it is sent once.
pub fn rows(
    path: &Path,
    types: &[Kind],
    size: Option<(Option<f64>, Option<f64>)>,
    room: &Room,
    screen_cell_width: Option<f64>,
    way: &Way,
) -> Option<Image> {
    let info = info(path)?;
    if !types.contains(&info.kind) {
        return None;
    }
    let (w, h) = (f64::from(info.width), f64::from(info.height));
    let (sw, sh) = match size {
        Some((Some(pw), Some(ph))) if pw > 0.0 && ph > 0.0 => (pw, ph),
        Some((Some(pw), _)) if pw > 0.0 => (pw, pw * h / w),
        Some((_, Some(ph))) if ph > 0.0 => (ph * w / h, ph),
        _ => (w, h),
    };
    let (cols, rows) = cells(sw, sh, room)?;
    // not reduced below the pixels of the cells, of the screen when it
    // is finer, so that it is drawn finely
    let mut cw = room.cell.map_or(CELL.0, |c| c.0);
    if let Some(s) = screen_cell_width.filter(|s| *s > cw) {
        cw = s;
    }
    let fine = if !way.once && way.form == Form::Data {
        1.0
    } else {
        2.0
    };
    let max = (cols as f64 * cw * fine) as u32;
    let id = new_id();
    let keys = format!("a=T,U=1,i={id},f=100,q=2,c={cols},r={rows}");
    let file = match (way.form, info.kind, &way.cache) {
        (Form::File, Kind::Png, _) => std::fs::canonicalize(path).ok(),
        (Form::File, _, Some(cache)) => cached_png(cache, path, &info, max),
        _ => None,
    };
    let send = match file {
        Some(file) => {
            use std::os::unix::ffi::OsStrExt;
            format!(
                "\x1b_Ga=T,U=1,i={id},f=100,t=f,q=2,c={cols},r={rows};{}\x1b\\",
                base64(file.as_os_str().as_bytes())
            )
        }
        None => apc(&keys, &way.pngs.get(path, max, || png(path, &info, max))?),
    };
    let mut lines: Vec<String> = (0..rows).map(|r| placeholders(id, r, cols)).collect();
    if way.once {
        return Some(Image {
            rows: lines,
            send: Some(send),
        });
    }
    lines[0] = send + &lines[0];
    Some(Image {
        rows: lines,
        send: None,
    })
}

/// The rows of an image, and what is sent once
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub rows: Vec<String>,
    /// The sequence which sends the image, when it is not in the rows
    pub send: Option<String>,
}
