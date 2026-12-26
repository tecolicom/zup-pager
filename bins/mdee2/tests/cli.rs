//! Tests of mdee2.

use std::path::PathBuf;
use std::process::{Command, Output};

fn input(name: &str) -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR")
        .map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
            PathBuf::from,
        )
        .join("data/mdee-input")
        .join(name)
}

fn mdee2(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mdee2"))
        .args(args)
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env_remove("TERM_BGCOLOR")
        .output()
        .unwrap()
}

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

#[test]
fn filter_level0() {
    let f = input("test.md");
    let out = mdee2(&["--style=filter", "--level=0", f.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, std::fs::read(&f).unwrap());
}

#[test]
fn filter_level2() {
    let f = input("test.md");
    let out = mdee2(&[
        "--style=filter",
        "--level=2",
        "-w",
        "60",
        f.to_str().unwrap(),
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = uncolor(&out.stdout);
    // the marks of emphasis are hidden; those in code stay
    assert!(
        text.contains("Normal text with bold and italic and strikethrough."),
        "{text}"
    );
    assert!(!text.contains("**bold**"), "{text}");
    assert!(text.contains("inline code with **not bold**"), "{text}");
}

#[test]
fn unknown_option() {
    let out = mdee2(&["--image", "x.md"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not supported"));
    // a short option of a character which is not ASCII
    for opt in ["-あ", "-wあ"] {
        let out = mdee2(&[opt]);
        assert_eq!(out.status.code(), Some(2), "{opt}");
    }
}
