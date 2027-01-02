//! --folio: a background in the panes with their margins, and no
//! border but the blank one around them.

mod common;

use common::{Temp, output, zup};

fn files(name: &str) -> Temp {
    let dir = Temp::new(name);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n\nthree\n").unwrap();
    std::fs::write(dir.join("a.md"), "# T\n\n```json\n1\n```\n").unwrap();
    dir
}

fn run(dir: &Temp, args: &[&str]) -> String {
    let mut cmd = zup();
    cmd.env("COLORTERM", "truecolor")
        .args(["--no-pager", "-C2", "-S20", "--page=5"])
        .args(args)
        .current_dir(dir.to_path_buf());
    String::from_utf8(output(&mut cmd, None).stdout).unwrap()
}

/// What is on the background of the folio is in { }
fn shown(text: &str) -> Vec<String> {
    let mut out = String::new();
    let mut on = false;
    let mut rest = text;
    while let Some(i) = rest.find('\x1b') {
        out.push_str(&rest[..i]);
        let end = i + rest[i..].find(['m', 'K']).unwrap();
        let seq = &rest[i + 2..end];
        let now = match rest.as_bytes()[end] {
            b'm' if seq.contains("48;") => true,
            b'm' if seq.is_empty() || seq == "0" => false,
            _ => on,
        };
        if now != on {
            out.push(if now { '{' } else { '}' });
        }
        on = now;
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.lines().map(|l| l.to_string()).collect()
}

/// The margins have the background, and the frame has none
#[test]
fn margins() {
    let dir = files("folio-margins");
    for folio in ["", "=black", "=ivory", "=#fffff0"] {
        let out = run(&dir, &[&format!("--folio{folio}"), "a.txt"]);
        let lines = shown(&out);
        assert!(
            !lines[0].contains('{') && lines[0].contains("1/"),
            "{lines:?}"
        );
        assert!(
            lines[1].starts_with("  {    ") && !lines[1].contains("one"),
            "{lines:?}"
        );
        assert!(
            lines[2].starts_with("  {  one ") && lines[2].contains("  }  {"),
            "{lines:?}"
        );
        assert!(lines[2].ends_with("  }  "), "{lines:?}");
        assert!(!out.contains(['▄', '█', '─', '━']), "{out:?}");
        // the label, an empty line of the folio, the text, and another
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert_eq!(lines[4], lines[1]);
    }
}

/// The colors follow the folio and not the terminal
#[test]
fn mode() {
    let dir = files("folio-mode");
    let light = run(&dir, &["--folio", "a.md"]);
    let dark = run(&dir, &["--folio=black", "a.md"]);
    assert!(light.contains("38;2;64;160;112m1"), "{light:?}");
    assert!(!dark.contains("38;2;64;160;112m1"), "{dark:?}");
}

/// The options of the user win
#[test]
fn options_win() {
    let dir = files("folio-options_win");
    let out = run(&dir, &["--bs=box", "--folio", "a.txt"]);
    assert!(out.contains('┌'), "{out:?}");
    let out = run(&dir, &["--cm=TEXT=000/500", "--folio", "a.txt"]);
    assert!(
        out.contains("48;5;196") && !out.contains("48;5;255"),
        "{out:?}"
    );
}

/// The colors, and the names of the boards
#[test]
fn colors() {
    let dir = files("folio-colors");
    let folio = |a: &str| run(&dir, &[a, "a.txt"]);
    for c in ["white", "black", "green", "slate"] {
        assert_eq!(
            folio(&format!("--{c}-board")),
            folio(&format!("--folio={c}"))
        );
    }
    assert_eq!(folio("--folio"), folio("--folio=white"));
    assert_eq!(folio("--folio=light"), folio("--folio"));
    assert_eq!(folio("--folio=dark"), folio("--folio=black"));
    let ivory = folio("--folio=ivory");
    assert!(ivory.contains("48;2;255;255;240"), "{ivory:?}");
    assert_eq!(ivory, folio("--folio=#fffff0"));
    // the last one wins, as over one in zuprc
    let plain = run(&dir, &["a.txt"]);
    assert_eq!(run(&dir, &["--folio", "--no-folio", "a.txt"]), plain);
    let mut cmd = zup();
    let out = output(
        cmd.args(["--no-pager", "--folio=nosuch", "a.txt"])
            .current_dir(dir.to_path_buf()),
        None,
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--folio: no such color 'nosuch'"));
}

/// The background of the code in Markdown is made from the folio: a
/// little darker on a light one, and lighter on a dark one
#[test]
fn code() {
    let dir = files("folio-code");
    std::fs::write(dir.join("c.md"), "a `b` c\n\n```\nd\n```\n").unwrap();
    for (folio, block, inline) in [
        ("--folio", "226;226;226", "214;214;214"),
        ("--folio=ivory", "242;242;228", "230;230;216"),
        ("--folio=black", "58;58;58", "69;69;69"),
        ("--folio=green", "41;86;54", "53;95;64"),
    ] {
        let out = run(&dir, &[folio, "c.md"]);
        for c in [block, inline] {
            assert!(out.contains(&format!("48;2;{c}m")), "{folio} {c}: {out:?}");
        }
        // not in the file as it is, nor without the folio
        assert!(!run(&dir, &["c.md"]).contains(block));
    }
    // the name of the language was too dark to read on a dark one
    let out = run(&dir, &["--folio=black", "a.md"]);
    assert!(out.contains("38;2;152;152;152mjson"), "{out:?}");
    let out = run(&dir, &["--folio", "--cm=code_block=/500;E", "c.md"]);
    assert!(
        out.contains("48;5;196") && !out.contains("226;226;226"),
        "{out:?}"
    );
}

/// Without a color, the folio is the opposite of the terminal, and light
/// when that is not known
#[test]
fn opposite() {
    let dir = files("folio-opposite");
    let folio = |bg: Option<&str>, args: &[&str]| {
        let mut cmd = zup();
        cmd.args(["--no-pager", "-C2", "-S20", "--page=5", "a.md"])
            .args(args)
            .env("COLORTERM", "truecolor")
            .current_dir(dir.to_path_buf());
        match bg {
            Some(bg) => cmd.env("TERM_BGCOLOR", bg),
            None => cmd.env_remove("TERM_BGCOLOR"),
        };
        String::from_utf8(output(&mut cmd, None).stdout).unwrap()
    };
    let light = folio(None, &["--folio=light"]);
    let dark = folio(None, &["--folio=dark"]);
    assert_ne!(light, dark);
    assert_eq!(folio(None, &["--folio"]), light);
    assert_eq!(folio(Some("#000000"), &["--folio"]), light);
    assert_eq!(folio(Some("#ffffff"), &["--folio"]), dark);
    // --mode tells of the terminal, and the colors are for the folio
    assert_eq!(folio(Some("#ffffff"), &["--folio", "--mode=dark"]), light);
    assert_eq!(folio(None, &["--mode=light", "--folio"]), dark);
    assert_eq!(folio(None, &["--mode=dark", "--folio=dark"]), dark);
    assert_eq!(folio(None, &["--mode=dark", "--folio=light"]), light);
    // the one given stays
    assert_eq!(folio(Some("#ffffff"), &["--folio=light"]), light);
    assert_eq!(folio(Some("#ffffff"), &["--folio", "--folio=light"]), light);
}
