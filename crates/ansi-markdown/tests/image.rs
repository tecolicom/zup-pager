//! The images of a text: their files, the color of those not found,
//! and the rows of those shown (md.pm image_blocks, App::Greple::md::Image)

use ansi_markdown::{Document, Level, NoHighlight, ParseOptions, Settings, local_path, render};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory of its own for a test, removed at the end
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let d = std::env::temp_dir().join(format!("ansi-markdown-{name}-{}", std::process::id()));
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
