//! Syntax highlighting: by irosashi inside, and by skylighting for the
//! languages which have no grammar inside.

mod common;

use common::{Temp, executable, output, zup};
use std::process::Output;

/// A skylighting which colors any language in 33, and keeps the
/// language of each call
const SKYLIGHTING: &str = r#"#!/bin/sh
for a; do last=$a; done
echo "$last" >> "$(dirname "$0")/calls"
while IFS= read -r l; do printf '\033[33m%s\033[0m\n' "$l"; done
"#;

const PERL: &str = "my $x = \"a\";\n";
const M4: &str = "define(`x', `y')dnl\n";

/// The directory with the files, and with a skylighting or not
fn files(name: &str, skylighting: bool) -> Temp {
    let dir = Temp::new(name);
    for (f, text) in [
        ("a.pl", PERL),
        ("x.m4", M4),
        ("a.md", "```bash\necho \"$x\"\n```\n"),
    ] {
        std::fs::write(dir.join(f), text).unwrap();
    }
    if skylighting {
        executable(&dir, "skylighting", SKYLIGHTING);
    }
    dir
}

/// zup in the directory, with no command in PATH but those of the
/// system and the directory
fn run(dir: &Temp, args: &[&str]) -> Output {
    let mut cmd = zup();
    cmd.env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
        .current_dir(&**dir)
        .args(["--no-pager", "-F"])
        .args(args);
    output(&mut cmd, None)
}

fn text(o: &Output) -> String {
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn calls(dir: &Temp) -> String {
    std::fs::read_to_string(dir.join("calls")).unwrap_or_default()
}

#[test]
fn colored_without_skylighting() {
    let dir = files("hl-inside", false);
    let perl = text(&run(&dir, &["a.pl"]));
    assert!(perl.contains("m\"a\"\x1b[0m"), "{perl:?}");
    let md = text(&run(&dir, &["a.md"]));
    assert!(md.contains("$x\x1b[") || md.contains("x\x1b["), "{md:?}");
    let cat = text(&run(&dir, &["-s", "cat", "a.md"]));
    let plain = text(&run(&dir, &["-s", "cat", "--no-highlight", "a.md"]));
    assert_ne!(cat, plain);
}

#[test]
fn unknown_goes_to_skylighting() {
    let dir = files("hl-both", true);
    let out = text(&run(&dir, &["a.pl", "x.m4"]));
    assert!(out.contains("\x1b[33mdefine"), "{out:?}");
    assert!(!out.contains("\x1b[33mmy"), "{out:?}");
    assert_eq!(calls(&dir), "m4\n");
}

#[test]
fn unknown_without_skylighting() {
    let dir = files("hl-neither", false);
    let out = text(&run(&dir, &["x.m4"]));
    assert!(out.contains(M4.trim_end()), "{out:?}");
}

#[test]
fn sky_only() {
    let dir = files("hl-sky", true);
    for (i, name) in ["sky", "skylighting", "pandoc"].iter().enumerate() {
        let out = text(&run(&dir, &[&format!("--highlight={name}"), "a.pl"]));
        assert!(out.contains("\x1b[33mmy"), "{name}: {out:?}");
        assert_eq!(calls(&dir), "perl\n".repeat(i + 1), "{name}");
    }
    let none = files("hl-sky-none", false);
    let out = text(&run(&none, &["--highlight=sky", "a.pl"]));
    assert!(out.contains(PERL.trim_end()), "{out:?}");
}

#[test]
fn iro_only() {
    let dir = files("hl-iro", true);
    for name in ["iro", "irosashi"] {
        let out = text(&run(
            &dir,
            &[&format!("--highlight={name}"), "a.pl", "x.m4"],
        ));
        assert!(out.contains("m\"a\"\x1b[0m"), "{out:?}");
        assert!(out.contains(M4.trim_end()), "{out:?}");
    }
    assert_eq!(calls(&dir), "");
}

#[test]
fn styles() {
    let dir = files("hl-style", false);
    let light = text(&run(&dir, &["a.pl"]));
    let dark = text(&run(&dir, &["--highlight=:hydrangea", "a.pl"]));
    assert_ne!(light, dark);
    assert_eq!(
        dark,
        text(&run(&dir, &["--highlight=iro:hydrangea", "a.pl"]))
    );
    for name in [":nosuch", "iro:nosuch", "nosuch"] {
        let out = run(&dir, &[&format!("--highlight={name}"), "a.pl"]);
        assert_eq!(out.status.code(), Some(2), "{name}");
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(err.contains("nosuch: no such"), "{name}: {err}");
    }
}

#[test]
fn told_by_debug() {
    for (have, word) in [(true, "found"), (false, "not found")] {
        let dir = files(&format!("hl-debug-{have}"), have);
        let out = run(&dir, &["-d", "a.pl"]);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        let want = format!("debug: highlight=irosashi skylighting={word}\n");
        assert!(err.contains(&want), "{err}");
    }
}
