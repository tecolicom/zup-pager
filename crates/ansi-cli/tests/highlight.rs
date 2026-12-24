//! Tests of the highlighting, by the rules of Text::ANSI::Highlight.

use ansi_cli::highlight::{
    Highlighter, SkyColors, Skylighting, background_is_dark, file_language, highlight_file,
};

fn sky() -> Skylighting {
    Skylighting {
        colors: SkyColors::C256,
        style: None,
        dark: false,
    }
}

fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("\x1b[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let end = after.find('m').unwrap();
        rest = &after[end + 1..];
    }
    out + rest
}

#[test]
fn languages() {
    let h = sky();
    let lang = |f: &str, c: &str| file_language(&h, f, c);
    assert_eq!(lang("a.pl", "").as_deref(), Some("perl"));
    assert_eq!(lang("dir/Makefile.mk", "").as_deref(), Some("makefile"));
    assert_eq!(lang("x.rs", "").as_deref(), Some("rust"));
    assert_eq!(
        lang("script", "#!/usr/bin/env perl\nprint 1;\n").as_deref(),
        Some("perl")
    );
    assert_eq!(lang("run", "#!/bin/sh -e\necho\n").as_deref(), Some("bash"));
    assert_eq!(
        lang("x", "#!/usr/bin/env -S LANG=C python3\n").as_deref(),
        Some("python")
    );
    assert_eq!(lang("Makefile", "").as_deref(), Some("makefile"));
    assert_eq!(lang("README.md", "# x\n"), None);
    assert_eq!(lang("notes.txt", "x\n"), None);
    assert_eq!(h.language("markdown"), None);
}

#[test]
fn skips() {
    let h = sky();
    assert_eq!(highlight_file(&h, "a.pl", ""), None);
    assert_eq!(highlight_file(&h, "a.pl", "print \"\x1b[31mx\";\n"), None);
    let big = "#".repeat(256 * 1024 + 1);
    assert_eq!(highlight_file(&h, "a.pl", &big), None);
    assert_eq!(
        highlight_file(&h, "README.md", "```perl\nprint 1;\n```\n"),
        None
    );
}

fn have_skylighting() -> bool {
    std::process::Command::new("skylighting")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn skylighting_command() {
    if !have_skylighting() {
        eprintln!("skipped: no skylighting");
        return;
    }
    for dark in [false, true] {
        let h = Skylighting { dark, ..sky() };
        let text = "print \"hello\\n\";\n";
        let out = highlight_file(&h, "a.pl", text).expect("colored");
        assert_eq!(strip(&out), text);
        assert!(out.contains("\x1b[38;5;"), "{out:?}");
        assert!(!out.contains("\x1b[22;23;24m"), "{out:?}");
        // no background
        assert!(!out.contains(";48;") && !out.contains("[48;"), "{out:?}");
    }
    // CR LF stays
    let out = highlight_file(&sky(), "a.pl", "my $x;\r\nmy $y;\r\n").unwrap();
    assert_eq!(strip(&out), "my $x;\r\nmy $y;\r\n");
}

#[test]
fn dark_background() {
    assert!(background_is_dark(Some("#000000")));
    assert!(!background_is_dark(Some("#ffffff")));
    assert!(background_is_dark(Some("#767676")));
    assert!(!background_is_dark(Some("#777777")));
    assert!(!background_is_dark(Some("nosuch")));
    assert!(!background_is_dark(None));
}
