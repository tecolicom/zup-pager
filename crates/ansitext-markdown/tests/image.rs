//! The images of a text: their files, the color of those not found,
//! and the rows of those shown (md.pm image_blocks, App::Greple::md::Image)

use ansitext_image::Kind;
use ansitext_markdown::{
    Document, Level, NoHighlight, ParseOptions, Settings, local_path, render, render_lines,
};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory of its own for a test, removed at the end
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let d =
            std::env::temp_dir().join(format!("ansitext-markdown-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // the real path, as local_path gives the files of git
        Temp(d.canonicalize().unwrap())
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

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"x").unwrap();
}

#[test]
fn local_relative() {
    let dir = Path::new("/some/dir");
    assert_eq!(
        local_path("img/a.png", dir),
        Some(PathBuf::from("/some/dir/img/a.png"))
    );
    assert_eq!(local_path("/x/a.png", dir), Some(PathBuf::from("/x/a.png")));
}

#[test]
fn local_url_none() {
    let dir = Path::new("/some/dir");
    assert_eq!(local_path("https://example.com/a.png", dir), None);
    assert_eq!(local_path("data:image/png;base64,xx", dir), None);
}

#[test]
fn local_github() {
    let t = Temp::new("github");
    git(&t.0, &["init", "-q"]);
    git(
        &t.0,
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );
    touch(&t.path("docs/a.png"));
    let docs = t.path("docs");
    let want = Some(t.path("docs/a.png"));
    assert_eq!(
        local_path("https://github.com/o/r/blob/main/docs/a.png", &docs),
        want
    );
    assert_eq!(
        local_path("https://github.com/o/r/raw/main/docs/a.png?raw=true", &docs),
        want
    );
    // the owner and the repository without the case, as in Perl
    assert_eq!(
        local_path("https://github.com/O/R/blob/main/docs/a.png", &docs),
        want
    );
    // a branch with a slash
    assert_eq!(
        local_path(
            "https://raw.githubusercontent.com/o/r/feature/x/docs/a.png",
            &docs
        ),
        want
    );
}

#[test]
fn local_github_refused() {
    let t = Temp::new("refused");
    git(&t.0, &["init", "-q"]);
    git(&t.0, &["remote", "add", "origin", "git@github.com:o/r.git"]);
    touch(&t.path("a.png"));
    let outside = Temp::new("outside");
    touch(&outside.path("b.png"));
    std::os::unix::fs::symlink(outside.path("b.png"), t.path("b.png")).unwrap();
    let dir = &t.0;
    // another repository
    assert_eq!(
        local_path("https://github.com/o/other/blob/main/a.png", dir),
        None
    );
    // a part which goes up
    assert_eq!(
        local_path("https://github.com/o/r/blob/main/x/../a.png", dir),
        None
    );
    // out of the work tree
    assert_eq!(
        local_path("https://github.com/o/r/blob/main/b.png", dir),
        None
    );
    // the remote of ssh is the same repository
    assert_eq!(
        local_path("https://github.com/o/r/blob/main/a.png", dir),
        Some(t.path("a.png"))
    );
}

fn level1(text: &str, dir: Option<&Path>) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    let mut s = Settings::default();
    s.image.dir = dir.map(Path::to_path_buf);
    render(&doc, &s, Level::Color, &NoHighlight)
}

#[test]
fn missing_colored() {
    let t = Temp::new("missing");
    touch(&t.path("here.png"));
    // RI: red, italic
    let red = |s: &str| s.contains(";31m") || s.contains("[31m") || s.contains("[31;");
    assert!(
        red(&level1("![a](none.png)\n", Some(&t.0))),
        "{:?}",
        level1("![a](none.png)\n", Some(&t.0))
    );
    assert!(!red(&level1("![a](here.png)\n", Some(&t.0))));
    // not for the standard input, nor for a URL
    assert!(!red(&level1("![a](none.png)\n", None)));
    assert!(!red(&level1(
        "![a](https://example.com/none.png)\n",
        Some(&t.0)
    )));
}

/// An image of w x h pixels in the directory
fn make(dir: &Temp, name: &str, w: u32, h: u32) -> PathBuf {
    let path = dir.path(name);
    image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 9]))
        .save(&path)
        .unwrap();
    path
}

/// The settings of the images: all the types, a terminal of 80x40, and
/// the text folded in 80
fn shown(dir: &Path) -> Settings {
    let mut s = Settings {
        fold: true,
        fold_width: 80,
        ..Default::default()
    };
    s.image.dir = Some(dir.to_path_buf());
    s.image.types = vec![Kind::Png, Kind::Jpeg, Kind::Gif];
    s.image.room.term = (80, 40);
    s
}

fn lines(text: &str, s: &Settings, level: Level) -> Vec<String> {
    let doc = Document::parse(text, &ParseOptions::default());
    render_lines(&doc, s, level, &NoHighlight)
        .into_iter()
        .map(|l| l.0)
        .collect()
}

fn image_rows(lines: &[String]) -> usize {
    lines.iter().filter(|l| l.contains('\u{10EEEE}')).count()
}

#[test]
fn image_rows_below() {
    let t = Temp::new("below");
    make(&t, "grid.png", 640, 400);
    let out = lines(
        "# T\n\n![a](grid.png)\n\ntext\n",
        &shown(&t.0),
        Level::Format,
    );
    let at = out.iter().position(|l| l.contains("grid.png")).unwrap();
    // 72 columns (90% of 80), ceil(72*8*400/640/17) = 22 rows, put in
    // the middle of 80
    let rows = &out[at + 1..at + 23];
    assert_eq!(image_rows(rows), 22, "{out:?}");
    for r in rows {
        assert!(r.starts_with("    \x1b"), "{r:?}");
        assert_eq!(r.matches('\u{10EEEE}').count(), 72);
    }
    assert!(rows[0].starts_with("    \x1b_Ga=T,U=1,"));
    assert_eq!(ansitext::strip_sequences(&out[at + 24]), "text");
}

#[test]
fn image_line_kinds() {
    let t = Temp::new("kinds");
    make(&t, "g.png", 64, 40);
    let s = shown(&t.0);
    for text in [
        "[![a](g.png)](https://example.com/)\n",
        "![](g.png){width=50%}\n",
        "  ![a](<g.png>)  \n",
        "<p align=\"center\"><img src=\"g.png\" width=\"100\"></p>\n",
        "<img src='g.png'>\n",
    ] {
        assert!(image_rows(&lines(text, &s, Level::Format)) > 0, "{text:?}");
    }
    for text in [
        "see ![a](g.png) here\n",
        "```\n![a](g.png)\n```\n",
        "<!--\n![a](g.png)\n-->\n",
        "![a](g.png) ![b](g.png)\n",
    ] {
        assert_eq!(image_rows(&lines(text, &s, Level::Format)), 0, "{text:?}");
    }
}

#[test]
fn img_size_attr() {
    let t = Temp::new("size");
    make(&t, "g.png", 640, 400);
    let s = shown(&t.0);
    // 80 pixels of CSS: 10 columns, and the shape kept
    let out = lines("<img src=\"g.png\" width=\"80\">\n", &s, Level::Format);
    let rows: Vec<&String> = out.iter().filter(|l| l.contains('\u{10EEEE}')).collect();
    assert_eq!(rows[0].matches('\u{10EEEE}').count(), 10);
    assert_eq!(rows.len(), 3); // ceil(10*8*400/640/17) = 3
    // px, and the height alone: 54.4x34, 7 columns and 3 rows (as
    // Text::ANSI::Image cells gives)
    let out = lines("<img src=\"g.png\" height=\"34px\">\n", &s, Level::Format);
    assert_eq!(image_rows(&out), 3);
    let row = out.iter().find(|l| l.contains('\u{10EEEE}')).unwrap();
    assert_eq!(row.matches('\u{10EEEE}').count(), 7);
}

#[test]
fn broken_image_is_a_link() {
    let t = Temp::new("broken");
    std::fs::write(t.path("bad.png"), b"not an image at all, but text").unwrap();
    let s = shown(&t.0);
    for text in ["![a](bad.png)\n", "![a](none.png)\n"] {
        let with = lines(text, &s, Level::Format);
        let mut off = s.clone();
        off.image.types.clear();
        assert_eq!(with, lines(text, &off, Level::Format), "{text:?}");
        assert_eq!(image_rows(&with), 0);
    }
}

#[test]
fn centered() {
    let t = Temp::new("centered");
    make(&t, "g.png", 640, 400);
    let mut s = shown(&t.0);
    s.image.room_right = 4;
    let out = lines("![a](g.png)\n", &s, Level::Format);
    let row = out.iter().find(|l| l.contains('\u{10EEEE}')).unwrap();
    // (80 + 4 - 72) / 2
    assert!(
        row.starts_with("      \x1b") && !row.starts_with("       "),
        "{row:?}"
    );
}

#[test]
fn intact_joins_by_gs() {
    let t = Temp::new("gs");
    make(&t, "g.png", 640, 400);
    let mut s = shown(&t.0);
    s.intact = "table:image".into();
    let out = lines("a\n\n![a](g.png)\n\nb\n", &s, Level::Format);
    let line = out.iter().find(|l| l.contains('\u{10EEEE}')).unwrap();
    assert!(ansitext::strip_sequences(line).starts_with("![a](g.png)\x1d"));
    assert_eq!(line.matches('\x1d').count(), 22);
    assert_eq!(out.len(), 5, "{out:?}");
}

#[test]
fn no_types_no_change() {
    let t = Temp::new("nochange");
    let s = shown(&t.0);
    let mut off = s.clone();
    off.image.types.clear();
    let text = "# T\n\ntext **b**\n\n- a\n- b\n\n|a|b|\n|-|-|\n|1|2|\n";
    for level in [Level::Color, Level::Format] {
        assert_eq!(lines(text, &s, level), lines(text, &off, level));
    }
}

#[test]
fn level_color_too() {
    let t = Temp::new("color");
    make(&t, "g.png", 640, 400);
    let s = shown(&t.0);
    let text = "# T\n\n![a](g.png)\n";
    assert_eq!(image_rows(&lines(text, &s, Level::Color)), 22);
    let doc = Document::parse(text, &ParseOptions::default());
    let joined = render(&doc, &s, Level::Color, &NoHighlight);
    assert_eq!(joined.matches("\x1b_Ga=T").count(), 1);
    assert_eq!(image_rows(&lines(text, &s, Level::Source)), 0);
}

#[test]
fn truncated_png_is_a_link() {
    // the header of a small PNG, which is not resized, and nothing after
    let t = Temp::new("truncated");
    let full = make(&t, "full.png", 8, 8);
    let bytes = std::fs::read(&full).unwrap();
    std::fs::write(t.path("cut.png"), &bytes[..33]).unwrap();
    let s = shown(&t.0);
    assert_eq!(image_rows(&lines("![a](cut.png)\n", &s, Level::Format)), 0);
    assert!(image_rows(&lines("![a](full.png)\n", &s, Level::Format)) > 0);
}

#[test]
fn fifo_is_not_read() {
    // a FIFO with no writer would block the open
    let t = Temp::new("fifo");
    let fifo = t.path("wait.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    std::os::unix::fs::symlink(&fifo, t.path("link.png")).unwrap();
    let s = shown(&t.0);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let n = image_rows(&lines(
            "![a](wait.png)\n\n![b](link.png)\n",
            &s,
            Level::Format,
        ));
        let _ = tx.send(n);
    });
    let n = rx.recv_timeout(std::time::Duration::from_secs(5));
    if n.is_err() {
        // let the thread go on
        let _ = std::fs::OpenOptions::new().write(true).open(&fifo);
        let _ = std::fs::OpenOptions::new().write(true).open(&fifo);
    }
    assert_eq!(n, Ok(0));
}

#[test]
fn long_line_kept_in_the_pane() {
    // a line of an image folded in five lines of 26, in a pane of 8
    // (and its border): the image takes what is left below them
    let t = Temp::new("long");
    make(&t, "tall.png", 120, 320);
    let mut s = shown(&t.0);
    s.fold_width = 26;
    s.intact = "image".into();
    s.image.room.term = (60, 9);
    s.image.pane_height = Some(6);
    let text = format!("![{}](tall.png)\n", "a".repeat(100));
    let out = lines(&text, &s, Level::Format);
    let line = out.iter().find(|l| l.contains('\u{10EEEE}')).unwrap();
    let rows = line.matches('\x1d').count();
    // 6 + 1 - 4 (MARGIN) = 3, less the 4 more lines of the fold: none
    // left, but one row is drawn all the same
    assert_eq!(rows, 1, "{line:?}");
}

#[test]
fn not_wider_than_the_terminal() {
    // not folded, or folded wider than the terminal (the pane, for
    // zup): the rows are not wider than it
    let t = Temp::new("wide");
    make(&t, "g.png", 640, 400);
    for (fold, fold_width) in [(false, 0), (true, 90)] {
        let mut s = shown(&t.0);
        s.fold = fold;
        s.fold_width = fold_width;
        s.image.room.term = (48, 40);
        s.image.room_right = 4;
        let out = lines("![a](g.png)\n", &s, Level::Format);
        let row = out.iter().find(|l| l.contains('\u{10EEEE}')).unwrap();
        let w = ansitext::display_width(row, ansitext::Ambiguous::Narrow, None);
        assert!(w <= 48, "{fold} {fold_width}: {w}");
    }
}

#[test]
fn once_queued() {
    let t = Temp::new("once");
    make(&t, "grid.png", 64, 40);
    let mut s = shown(&t.0);
    s.image.way.once = true;
    // a copy keeps them in the same queue
    let copy = s.clone();
    let out = lines("![a](grid.png)\n\n![b](grid.png)\n", &copy, Level::Format);
    assert_eq!(image_rows(&out), 6, "{out:?}");
    assert!(out.iter().all(|l| !l.contains("\x1b_G")), "{out:?}");
    let sent = s.image.queue.take();
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|a| a.starts_with("\x1b_Ga=T,U=1,")));
}
