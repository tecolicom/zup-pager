//! Tests of the highlighting inside, by irosashi

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ansitext_highlight::{Highlighter, Irosashi, file_language, highlight_file, language};

fn iro() -> Irosashi {
    Irosashi::new(true, None, false).unwrap()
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

fn grammars() -> Vec<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("grammars");
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect();
    names.sort();
    names
}

#[test]
fn colors_perl() {
    let text = "my $x = \"a\";\n";
    let out = highlight_file(&iro(), "a.pl", text).unwrap();
    assert_eq!(strip(&out), text);
    assert!(out.contains("\x1b[38;2;144;32;0m$x\x1b[0m"), "{out:?}");
    assert!(out.ends_with(";\n"), "{out:?}");
}

#[test]
fn colors_of_256() {
    let h = Irosashi::new(false, None, false).unwrap();
    let out = highlight_file(&h, "a.pl", "my $x = 1;\n").unwrap();
    assert!(out.contains("\x1b[38;5;"), "{out:?}");
    assert!(!out.contains("38;2"), "{out:?}");
}

/// The text without a color of its own has the color of the terminal
#[test]
fn plain_text_has_no_color() {
    let out = highlight_file(&iro(), "a.rs", "fn f() {\n    x\n}\n").unwrap();
    assert!(out.contains("\n    x\n"), "{out:?}");
}

/// Dark backgrounds have light colors, with the same parts in color
#[test]
fn style_of_the_background() {
    let dark = Irosashi::new(true, None, true).unwrap();
    let out = highlight_file(&dark, "a.pl", "my $x = 1;\n").unwrap();
    assert!(out.contains("\x1b[38;2;255;181;156m$x\x1b[0m"), "{out:?}");
    let named = Irosashi::new(true, Some("ajisai".into()), true).unwrap();
    let out = highlight_file(&named, "a.pl", "my $x = 1;\n").unwrap();
    assert!(out.contains("\x1b[38;2;144;32;0m$x\x1b[0m"), "{out:?}");
}

#[test]
fn names() {
    let h = iro();
    let known = grammars();
    for (name, grammar) in Irosashi::names() {
        assert!(known.iter().any(|g| g == grammar), "{name}: {grammar}");
        assert!(!known.iter().any(|g| g == name), "{name}");
    }
    let of = |n: &str| language(&h, n);
    for (name, grammar) in [
        ("sh", "shellscript"),
        ("zsh", "shellscript"),
        ("cs", "csharp"),
        ("dockerfile", "docker"),
        ("mk", "make"),
        ("jsx", "jsx"),
        ("tsx", "tsx"),
        ("lisp", "common-lisp"),
        ("el", "emacs-lisp"),
        ("m", "objective-c"),
        ("proto", "proto"),
        ("ps1", "powershell"),
        ("vim", "viml"),
    ] {
        assert_eq!(of(name).as_deref(), Some(grammar), "{name}");
    }
    assert_eq!(of("m4"), None);
    assert_eq!(of("txt"), None);
    // parts of other grammars
    assert_eq!(of("cpp-macro"), None);
    assert_eq!(of("vue-directives"), None);
    let file = |f: &str| file_language(&h, f, "");
    assert_eq!(file("CMakeLists.txt").as_deref(), Some("cmake"));
    assert_eq!(file("dir/Dockerfile").as_deref(), Some("docker"));
}

/// What is added to the grammar of Perl (patches/perl.patch): the comments in
/// the regexes of many lines, and the numbers
#[test]
fn perl() {
    const COMMENT: &str = "\x1b[38;2;96;160;176;3m";
    const NUMBER: &str = "\x1b[38;2;64;160;112m";
    let h = iro();
    let color = |t: &str| {
        let out = highlight_file(&h, "a.pl", t).unwrap();
        assert_eq!(strip(&out), t);
        out
    };
    for (begin, end) in [
        ("qr{", "}x"),
        ("qr(", ")x"),
        ("$y =~ m{", "}x"),
        ("$y =~ s{", "}{}x"),
        ("qr{ (?<a> b )", "}x"),
    ] {
        let out = color(&format!(
            "my $x = {begin}\n  # one (two)\n  (?: a {{2}} # three\n    [ #b] \\# ) # four's\n{end};\nprint \"a\";\n"
        ));
        for c in ["# one (two)", "# three", "# four's"] {
            assert!(
                out.contains(&format!("{COMMENT}{c}\x1b[0m")),
                "{begin} {c}: {out:?}"
            );
        }
        assert_eq!(out.matches(COMMENT).count(), 3, "{begin}: {out:?}");
        assert!(out.contains("m\"a\"\x1b[0m;"), "{begin}: {out:?}");
    }
    // not a comment in a line: it may be without /x
    assert!(!color("my $x = qr{a # b};\n").contains(COMMENT));
    for n in ["1", "0x1F", "1_000", "3.14", "1e-5", ".5", "0b101"] {
        let out = color(&format!("$a = {n};\n"));
        assert!(out.contains(&format!("{NUMBER}{n}\x1b[0m")), "{out:?}");
    }
    let out = color("for (1..10) { $x1[2] = $1 . \"3\" . a4 }\n");
    for n in ["1", "10", "2"] {
        assert!(out.contains(&format!("{NUMBER}{n}\x1b[0m")), "{out:?}");
    }
    assert_eq!(out.matches(NUMBER).count(), 3, "{out:?}");
}

/// Only the delimiter is counted in a regex of Perl, as Perl does
#[test]
fn perl_regex_ends() {
    const NUMBER: &str = "\x1b[38;2;64;160;112m42\x1b[0m";
    const COMMENT: &str = "\x1b[38;2;96;160;176;3m";
    let h = iro();
    for (regex, comment) in [
        ("qr{\n  \\Q(\\E # note\n}x", true),
        ("qr{\n  \\Q[\\E # note\n}x", true),
        ("qr{\n  \\( [(] [^]a] [a$] # note\n}x", true),
        ("qr(\n  a$) ", false),
        ("qr(\n  (a$) \\{ {1 # note\n)x", true),
        ("qr{\n  a # note }x", true),
        ("qr{\n  a # {1} \\} b\n  c}x", true),
        ("qr{foo\n  bar # note\n}x", true),
        ("qr{ \\p{L} a{2}\n  bar # note\n}x", true),
        ("qr{a{2}}", false),
    ] {
        let text = format!("my $r = {regex};\nmy $z = 42;\n");
        let out = highlight_file(&h, "a.pl", &text).unwrap();
        assert_eq!(strip(&out), text);
        assert!(out.contains(NUMBER), "{regex}: {out:?}");
        assert_eq!(out.contains(COMMENT), comment, "{regex}: {out:?}");
    }
}

const SAMPLE: &str = "# a \"b\" 'c' /* d */ // e\n<a href=\"x\">1 + 2</a>\n\
    def f(x): { return 10; }\nlet $y = `z`;\n\n\tend -- \u{65e5}\u{672c}\u{8a9e}\n";

/// Every grammar works, with those which are not here in its includes
#[test]
fn every_grammar() {
    let h = iro();
    let mut colored = 0;
    for name in grammars() {
        if let Some(out) = h.highlight(&name, SAMPLE) {
            assert_eq!(strip(&out), SAMPLE, "{name}");
            colored += usize::from(out.contains('\x1b'));
        }
    }
    assert!(colored > 80, "{colored}");
}

#[test]
fn odd_input() {
    let h = iro();
    let long = format!("x = \"{}\" + 1\n", "ab 1 ".repeat(40_000));
    let minified = format!("{}\n", "if(a){b(\"c\",1)}".repeat(14_000));
    let crlf = "my $x = 1;\r\nprint $x;\r\n";
    for (file, text) in [
        ("a.pl", "my $x = \"abc;\nprint 1;\n"),
        ("a.c", "/* not closed\nint x;\n"),
        ("a.py", long.as_str()),
        ("a.js", minified.as_str()),
        ("a.css", minified.as_str()),
        ("a.pl", crlf),
        ("a.pl", "\n\n\n"),
        ("a.pl", "my $x = 1;"),
        ("a.pl", "\n\nmy $x = 1;\n\n\n"),
    ] {
        let start = Instant::now();
        if let Some(out) = highlight_file(&h, file, text) {
            assert!(strip(&out) == text, "{file}");
        }
        // a debug build on a busy machine of the CI may take 10 seconds
        let limit = if cfg!(debug_assertions) { 60 } else { 1 };
        let time = start.elapsed();
        assert!(time < Duration::from_secs(limit), "{file}: {time:?}");
    }
    assert!(highlight_file(&h, "a.pl", crlf).unwrap().contains('\x1b'));
}

#[test]
fn styles() {
    let new = |s: &str| Irosashi::new(true, Some(s.into()), false);
    let error = |s: &str| new(s).err().unwrap().message;
    assert!(new("hydrangea").is_ok());
    assert_eq!(error("nosuch"), "nosuch: no such style");
    assert!(error("./nosuch.json").starts_with("./nosuch.json: "));

    let dir = std::env::temp_dir().join(format!("zup-style-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mine.json");
    // a color of three digits, and one with alpha
    fs::write(
        &file,
        r##"{"tokenColors": [
            {"scope": "variable", "settings": {"foreground": "#123", "fontStyle": "underline"}},
            {"scope": "constant", "settings": {"foreground": "#0102037f"}}]}"##,
    )
    .unwrap();
    let h = new(file.to_str().unwrap()).unwrap();
    let out = highlight_file(&h, "a.pl", "my $x = 1;\n").unwrap();
    let number = highlight_file(&h, "a.py", "1\n").unwrap();
    fs::write(&file, "not a theme").unwrap();
    let broken = new(file.to_str().unwrap()).is_err();
    fs::remove_dir_all(&dir).unwrap();
    assert!(out.contains("\x1b[38;2;17;34;51;4m$x\x1b[0m"), "{out:?}");
    assert!(number.contains("\x1b[38;2;1;2;3m1\x1b[0m"), "{number:?}");
    assert!(broken);
}
