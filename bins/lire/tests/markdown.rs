//! Markdown in lire: the files told by their names, formatted as mdee
//! does, and laid out in the panes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn data(dir: &str, name: &str) -> String {
    std::env::var_os("ANSI_CONFORMANCE_DIR")
        .map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
            PathBuf::from,
        )
        .join("data")
        .join(dir)
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

fn md(name: &str) -> String {
    data("mdee-input", name)
}

fn txt(name: &str) -> String {
    data("column-input", name)
}

/// lire without the settings of the user, the terminal and the pager
fn run(args: &[&str], input: Option<&[u8]>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lire"));
    cmd.args(args)
        .env("ANSI_RS_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("COLUMNS", "170")
        .env("LINES", "40")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, _) in std::env::vars() {
        if ["LIRE", "NUP", "LESS", "ANSICOLOR"]
            .iter()
            .any(|p| k.starts_with(p))
            || ["COLORTERM", "TERM_BGCOLOR", "NO_COLOR"].contains(&k.as_str())
        {
            cmd.env_remove(k);
        }
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = input {
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    child.wait_with_output().unwrap()
}

/// The text without the ANSI sequences (CSI and OSC)
fn uncolor(s: &[u8]) -> String {
    let s = String::from_utf8_lossy(s);
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {},
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next() == Some('\\')) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn ok(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    uncolor(&out.stdout)
}

fn width(s: &str) -> usize {
    ansi_text::display_width(s, ansi_text::Ambiguous::Narrow, None)
}

const BOLD: &str = "**bold**";

#[test]
fn markdown_by_extension() {
    let f = md("test.md");
    assert!(!ok(&run(&["--no-pager", "-w", "170", &f], None)).contains(BOLD));
    assert!(ok(&run(&["--no-pager", "--level=0", &f], None)).contains(BOLD));
    let text = ok(&run(&["--no-pager", "--level=1", &f], None));
    assert!(text.contains(BOLD));
}

#[test]
fn no_markdown() {
    let f = md("test.md");
    assert!(ok(&run(&["--no-pager", "--no-markdown", &f], None)).contains(BOLD));
    let input = std::fs::read(&f).unwrap();
    assert!(!ok(&run(&["--no-pager", "--markdown"], Some(&input))).contains(BOLD));
}

#[test]
fn stdin_is_text() {
    let input = std::fs::read(md("test.md")).unwrap();
    assert!(ok(&run(&["--no-pager"], Some(&input))).contains(BOLD));
}

#[test]
fn mixed_files() {
    let text = ok(&run(
        &[
            "--no-pager",
            "-V",
            "-w",
            "170",
            &md("test.md"),
            &txt("en.txt"),
        ],
        None,
    ));
    assert!(!text.contains(BOLD), "{text}");
    assert!(text.contains("**ansicolumn**"), "{text}");
}

#[test]
fn missing_markdown_file() {
    let out = run(&["--no-pager", "none.md", &md("test.md")], None);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("lire: none.md:"));
    assert!(uncolor(&out.stdout).contains("Normal text with bold"));
}

#[test]
fn narrow_markdown() {
    let text = ok(&run(&["--no-pager", "-w", "10", &md("test.md")], None));
    for line in text.lines() {
        assert!(width(line) <= 10, "{line:?}");
    }
}

#[test]
fn nup_style_panes() {
    let text = ok(&run(&["--no-pager", "-w", "170", &md("test.md")], None));
    assert!(
        text.lines().next().unwrap().matches('┏').count() == 2,
        "{text}"
    );
    for line in text.lines() {
        assert!(width(line) <= 170, "{line:?}");
    }
}

#[test]
fn cat_and_filter() {
    let f = md("test.md");
    let text = ok(&run(&["--style=cat", "-w", "80", &f], None));
    assert!(!text.contains('┏'));
    for line in text.lines() {
        assert!(width(line) <= 80, "{line:?}");
    }
    let text = ok(&run(&["--style=filter", "-w", "80", &f], None));
    assert!(text.lines().any(|l| width(l) > 80));
    assert!(!text.contains(BOLD));
    // the source, as mdee2 gave it
    let out = run(&["--style=filter", "--level=0", &f], None);
    assert_eq!(out.stdout, std::fs::read(&f).unwrap());
    // the marks of emphasis are hidden; those in code stay
    let text = ok(&run(&["--style=filter", "-w", "60", &f], None));
    assert!(text.contains("Normal text with bold and italic and strikethrough."));
    assert!(text.contains("inline code with **not bold**"), "{text}");
}

#[test]
fn bad_values() {
    for args in [&["--level=5"][..], &["--style=x"], &["--mode=x"]] {
        let out = run(args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}
