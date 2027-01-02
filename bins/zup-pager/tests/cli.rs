//! Tests of zup.

mod common;

use common::{Temp, fake_less, less_args_of, output, path_with, read, zup as zup_cmd};
use std::path::PathBuf;
use std::process::{Output, Stdio};

fn input_dir() -> PathBuf {
    common::conformance().join("data/column-input")
}

/// zup in the input directory of the conformance data, in a terminal
/// of the size, with the variables and the input
fn zup_with(
    args: &[&str],
    size: (usize, usize),
    env: &[(&str, &str)],
    input: Option<&[u8]>,
) -> Output {
    let mut cmd = zup_cmd();
    cmd.args(args)
        .current_dir(input_dir())
        .env("COLUMNS", size.0.to_string())
        .env("LINES", size.1.to_string())
        .envs(env.iter().copied());
    output(&mut cmd, input)
}

/// The output of zup without the pager, which ends well
fn zup(args: &[&str], size: (usize, usize)) -> String {
    let mut a = vec!["--no-pager"];
    a.extend(args);
    let out = zup_with(&a, size, &[], None);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('\x1b') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after.find(|c: char| c.is_ascii_alphabetic()).unwrap();
        rest = &after[end + 1..];
    }
    out + rest
}

/// The number of panes: the corners on the first line
fn panes(out: &str) -> usize {
    strip(out.lines().next().unwrap()).matches('┏').count()
}

#[test]
fn default_layout() {
    let want = std::fs::read_to_string(input_dir().join("../nup-default.out")).unwrap();
    assert_eq!(zup(&["--no-highlight", "en.txt"], (170, 24)), want);
}

#[test]
fn columns_by_width() {
    assert_eq!(panes(&zup(&["--no-auto-paginate", "en.txt"], (80, 40))), 1);
    assert_eq!(panes(&zup(&["en.txt"], (170, 40))), 2);
    assert_eq!(panes(&zup(&["-C3", "en.txt"], (170, 40))), 3);
    assert_eq!(panes(&zup(&["-4", "en.txt"], (170, 40))), 4);
    let out = zup(&["-G2x2", "en.txt"], (170, 40));
    assert_eq!(panes(&out), 2);
    // the height of a page is (LINES - 1) / 2
    let lines: Vec<String> = out.lines().map(strip).collect();
    assert!(lines[19].starts_with('┏'), "{:?}", &lines[17..21]);
    assert!(!lines[18].starts_with('┏'));
}

#[test]
fn auto_paginate() {
    let out = strip(&zup(&["-A", "en.txt"], (80, 40)));
    assert!(!out.contains(['┏', '━', '┃', '\x0c']));
    assert!(out.starts_with("# DESCRIPTION"));
    // not with two panes
    assert_eq!(panes(&zup(&["-A", "en.txt"], (170, 40))), 2);
}

#[test]
fn auto_paginate_by_default() {
    // one column: no pages, as -A
    let out = strip(&zup(&["en.txt"], (80, 40)));
    assert!(
        !out.contains(['┏', '━', '┃', '\x0c']),
        "{}",
        out.lines().next().unwrap()
    );
    assert!(out.starts_with("# DESCRIPTION"));
    assert_eq!(panes(&zup(&["en.txt"], (170, 40))), 2);
    // and pages again without it
    assert!(strip(&zup(&["--no-auto-paginate", "en.txt"], (80, 40))).starts_with('┏'));
}

// files one after another in one column: a border around each whole file,
// without the number of the page
#[test]
fn one_column_of_files() {
    let count = |args: &[&str]| tops(&zup(args, (80, 24)));
    let out = strip(&zup(&["en.txt", "code.pl"], (80, 24)));
    let t = tops(&out);
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t[0].starts_with("┏ ▵ en.txt ▾ ━"), "{}", t[0]);
    assert!(t[1].starts_with("┏ ▴ code.pl ▿ ━"), "{}", t[1]);
    assert!(t.iter().all(|t| t.ends_with("━┓")), "{t:?}");
    // one file with a border has no number either
    let t = count(&["--bs=heavy-box", "en.txt"]);
    assert_eq!(t.len(), 1);
    assert!(t[0].ends_with("━┓"), "{t:?}");
    // in pages: by the height of a page, the rows and -L
    for args in [
        &["-P20", "en.txt"][..],
        &["-C1,2", "en.txt"],
        &["--no-auto-paginate", "en.txt"],
        &["-P20", "en.txt", "code.pl"],
        &["-L", "en.txt", "code.pl"],
    ] {
        let t = count(args);
        assert!(t[0].contains(" 1/"), "{args:?}: {t:?}");
    }
    // -L of one file stays in pages with -P
    assert!(count(&["-L", "-P20", "en.txt"])[0].contains("◃ 1/"));
}

/// The first line of the output, without the colors
fn top(args: &[&str]) -> String {
    strip(zup(args, (170, 24)).lines().next().unwrap())
}

/// The lines of the top of the border
fn tops(out: &str) -> Vec<String> {
    let out = strip(out);
    let top = out.lines().filter(|l| l.starts_with('┏'));
    top.map(str::to_string).collect()
}

#[test]
fn files_one_after_another() {
    let t = tops(&zup(&["en.txt", "code.pl"], (170, 24)));
    assert!(t[0].starts_with("┏ ▵ en.txt ▾ ━"), "{}", t[0]);
    assert!(t[0].contains(" 1/") && t[0].contains(" 2/"), "{}", t[0]);
    let second = t.iter().position(|l| l.contains("code.pl")).unwrap();
    assert!(t[second].starts_with("┏ ▴ code.pl ▾ ━"), "{}", t[second]);
    assert!(t[second].contains(" 1/"), "a new row: {}", t[second]);
    assert!(t[second - 1].starts_with("┏ ▴ en.txt ▾ ━"));
    let last = t.last().unwrap();
    assert!(last.starts_with("┏ ▴ code.pl ▿ ━"), "{last}");
}

#[test]
fn files_side_by_side() {
    let out = top(&["-V", "en.txt", "yamanashi.txt"]);
    assert!(out.starts_with("┏ en.txt ━"), "{out}");
    assert!(out.contains("┏ yamanashi.txt ━"), "{out}");
    assert!(
        out.contains(" 1/2 ▸ ┓") && out.contains(" 2/2 ▹ ┓"),
        "{out}"
    );
    // turned off
    let args = ["-V", "--no-parallel", "en.txt", "yamanashi.txt"];
    assert!(top(&args).starts_with("┏ ▵ en.txt ▾ "));
}

// -V: one file, too, is a column, as long as the file
#[test]
fn parallel_of_one_file() {
    let size = (170, 24);
    let column = zup(&["-V", "en.txt"], size);
    assert_eq!(column, zup(&["-C1", "-F", "en.txt"], size));
    let text = std::fs::read(input_dir().join("en.txt")).unwrap();
    let stdin = zup_with(&["--no-pager", "-V"], size, &[], Some(&text)).stdout;
    assert_eq!(String::from_utf8(stdin).unwrap(), column);
    assert_eq!(zup(&["-V", "-e", "cat", "en.txt"], size), column);
    // with the border, it is the only one
    let t = tops(&zup(&["-V", "--no-auto-paginate", "en.txt"], size));
    assert_eq!(t.len(), 1);
    assert!(
        t[0].ends_with(" 1/1 ┓") && !t[0].contains("en.txt"),
        "{t:?}"
    );
    let t = tops(&zup(
        &["-V", "--no-auto-paginate", "--paginate", "en.txt"],
        size,
    ));
    assert!(t.len() > 1 && t[0].contains(" 1/") && t[1].contains(" 2/"));
}

#[test]
fn parallel_goes_to_the_right() {
    let files = ["en.txt", "code.pl", "color.txt"];
    let of = |o: &[&str]| tops(&zup(&[&["-V"], o, &files[..]].concat(), (170, 24)));
    // as many as the screen shows are the width, and all in one row
    let t = of(&[]);
    assert_eq!((t.len(), t[0].chars().count()), (1, 85 * 3));
    assert!(t[0].starts_with("┏ en.txt ━") && t[0].contains(" ◃ 1/3 ▸ ┓"));
    assert!(t[0].ends_with(" ◂ 3/3 ▹ ┓"));
    assert_eq!(of(&["-L"]), t);
    // the marks go with the number
    assert!(!of(&["--no-page-number"])[0].contains(['◃', '▸']));
    // no more columns than the files
    let two = tops(&zup(&["-V", "en.txt", "code.pl"], (300, 24)));
    assert_eq!(two[0].chars().count(), 300);
    // in pages, each of its own number, with the marks of the names
    let t = of(&["--paginate"]);
    assert!(t.len() > 2);
    assert!(t[0].starts_with("┏ ▵ en.txt ▾ ") && t[0].contains(" ◃ 1/"));
    assert!(t[1].starts_with("┏ ▴ en.txt ▾ ") && t[1].contains(" ◃ 2/"));
    // -P alone does not make pages
    assert_eq!(of(&["-P10"]).len(), 1);
    assert!(of(&["-P10", "--paginate"]).len() > t.len());
    // the default -A does not take the border of files in one column
    let t = tops(&zup(&["-V", "en.txt", "code.pl"], (80, 24)));
    assert!(t[0].starts_with("┏ en.txt ━") && t[0].contains("┏ code.pl ━"));
    // a file is not scrolled: the others are below
    let dir = Temp::new("parallel");
    let out = dir.join("out").to_str().unwrap().to_string();
    let args = [&["-V", "-o", &out], &files[..]].concat();
    assert_eq!(zup_with(&args, (170, 24), &[], None).status.code(), Some(0));
    assert_eq!(tops(&read(&dir, "out")).len(), 2);
}

// mdee tells that there is one file by --no-lateral
#[test]
fn parallel_of_one_page() {
    let run = |o: &[&str]| {
        let args = [&["--no-pager", "-V", "-C2"], o, &["--ac", "--pages", "--"]].concat();
        let out = zup_with(&args, (170, 24), &[], Some(b"a\n"));
        strip(&String::from_utf8(out.stdout).unwrap())
    };
    assert!(run(&[]).contains(" ◃ 1/1 ▹ "));
    assert!(run(&["--no-lateral"]).contains(" 1/1 ┓"));
}

#[test]
fn lateral_with_rows() {
    let files = ["en.txt", "code.pl"];
    let t = tops(&zup(&[&["-L", "-C2,2"], &files[..]].concat(), (170, 25)));
    assert_eq!(t.len(), 2);
    assert!(t[0].starts_with("┏ ▵ en.txt ▾ ") && t[1].starts_with("┏ ▴ code.pl ▿ "));
    let lines = strip(&zup(&["-L", "-C2,2", "en.txt"], (170, 25)));
    assert_eq!(lines.lines().count(), 12);
    // the rows are for the pages: -A does not take them away
    let t = tops(&zup(&["-L", "-C1,2", "en.txt"], (80, 25)));
    assert!(t[0].contains(" ◃ 1/"), "{t:?}");
}

#[test]
fn no_columns_or_rows() {
    for (arg, name) in [
        ("-C0", "columns"),
        ("-C2,0", "rows"),
        ("-R0", "rows"),
        ("-G0x2", "columns"),
    ] {
        let out = zup_with(&[arg, "en.txt"], (170, 24), &[], None);
        assert_eq!(out.status.code(), Some(2), "{arg}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("Invalid number of {name}: 0")),
            "{err}"
        );
    }
}

// the row of -L is not filled to its end
#[test]
fn lateral_with_fillup() {
    let args = ["-L", "--ac", "--fillup=page", "--", "en.txt"];
    assert_eq!(zup(&args, (170, 24)), zup(&["-L", "en.txt"], (170, 24)));
}

#[test]
fn file_names() {
    let files = ["./en.txt", "./code.pl"];
    let with = |o: &[&str]| top(&[o, &files[..]].concat());
    assert!(with(&["--filename=path"]).starts_with("┏ ▵ ./en.txt ▾ "));
    assert!(with(&["-V", "--filename=path"]).starts_with("┏ ./en.txt "));
    for o in [&["-H"][..], &["--filename=name"], &["--no-filename", "-H"]] {
        assert!(with(o).starts_with("┏ ▵ en.txt ▾ "), "{o:?}");
    }
    for o in [&["--no-filename"][..], &["--no-filename", "-V"]] {
        let t = with(o);
        assert!(!t.contains("en.txt") && t.contains(" 1/"), "{t}");
    }
    // not for one file
    assert!(!top(&["-H", "en.txt"]).contains("en.txt"));
    let out = zup_with(&["--filename=foo", "en.txt"], (170, 24), &[], None);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("--filename: name or path expected, not 'foo'"),
        "{err}"
    );
}

// a label of the user in the place of the name is not hidden by it
#[test]
fn label_of_the_user() {
    for label in [
        &["--label", "NW=USER"][..],
        &["--label=NW=USER"],
        &["--label", "nw=USER"],
        &["--page-label", "NW=USER"],
    ] {
        let args = [&["-C1", "--ac"], label, &["--", "en.txt", "code.pl"]].concat();
        let t = top(&args);
        assert!(t.contains("USER") && !t.contains("en.txt"), "{t}");
    }
    let t = top(&["--ac", "--label", "SW=USER", "--", "en.txt", "code.pl"]);
    assert!(t.contains("en.txt"), "{t}");
}

#[test]
fn page_number_place() {
    let edges = |args: &[&str]| {
        let out = strip(&zup(args, (170, 24)));
        let lines: Vec<&str> = out.lines().take(23).collect();
        (lines[0].to_string(), lines[22].to_string())
    };
    let (t, b) = edges(&["en.txt"]);
    assert!(t.contains("━ 1/") && t.ends_with(" ┓"), "{t}");
    assert!(!b.contains('/'), "{b}");
    for style in [&["--bs=frame:bc"][..], &["--ac", "--bs=frame:bc", "--"]] {
        let (t, b) = edges(&[style, &["en.txt"]].concat());
        assert!(!t.contains(" 1/"), "{t}");
        assert!(b.contains("─ 1/") && !b.trim_end().ends_with('/'), "{b}");
    }
    let (t, b) = edges(&["--no-page-number", "en.txt"]);
    assert!(!t.contains('/') && !b.contains('/'), "{t} {b}");
}

#[test]
fn names_without_the_top_line() {
    let t = top(&["-V", "--bs=frame:bc", "en.txt", "code.pl"]);
    assert!(t.starts_with(": en.txt ") && t.contains(": code.pl"), "{t}");
    let out = strip(&zup(&["--bs=frame:bc", "en.txt", "code.pl"], (170, 24)));
    assert!(!out.contains("en.txt"));
}

#[test]
fn no_marks_with_output() {
    let dir = Temp::new("marks");
    let file = dir.join("out");
    let args = ["-o", file.to_str().unwrap(), "en.txt", "code.pl"];
    assert_eq!(zup_with(&args, (170, 24), &[], None).status.code(), Some(0));
    let t = tops(&read(&dir, "out"));
    assert!(t[0].starts_with("┏ en.txt ━"), "{}", t[0]);
    assert!(!t.iter().any(|l| l.contains(['▵', '▴', '▾', '▿'])));
}

// mdee gives the files by one input, with their names in it
#[test]
fn pages_of_one_input() {
    let text = b"\x1b]2674;file=a.md\x1b\\a\n\x0c\x1b]2674;file=b.md\x1b\\b\n";
    let run = |o: &[&str]| {
        let args = [&["--no-pager"], o, &["--ac", "--pages", "--"]].concat();
        let out = zup_with(&args, (170, 24), &[], Some(text));
        assert_eq!(out.status.code(), Some(0));
        String::from_utf8(out.stdout).unwrap()
    };
    let t = tops(&run(&[]));
    assert_eq!(t.len(), 2);
    assert!(t[0].starts_with("┏ ▵ a.md ▾ ") && t[1].starts_with("┏ ▴ b.md ▿ "));
    let t = tops(&run(&["-V"]));
    assert_eq!(t.len(), 1);
    assert!(t[0].starts_with("┏ a.md ") && t[0].contains("┏ b.md "));
}

// the default -A does not take away what tells the files
#[test]
fn files_in_one_column() {
    let t = tops(&zup(&["en.txt", "code.pl"], (80, 24)));
    assert!(t[0].starts_with("┏ ▵ en.txt ▾ "), "{}", t[0]);
    assert!(t.last().unwrap().starts_with("┏ ▴ code.pl ▿ "));
}

#[test]
fn options_after_files() {
    assert_eq!(panes(&zup(&["en.txt", "-C3"], (170, 40))), 3);
    assert_eq!(
        zup(&["en.txt", "-C3"], (170, 40)),
        zup(&["-C3", "en.txt"], (170, 40))
    );
}

#[test]
fn ac_passthrough() {
    let out = strip(&zup(&["--ac", "--bs=box", "--", "en.txt"], (170, 40)));
    assert!(out.starts_with('┌'), "{}", out.lines().next().unwrap());
    let out = strip(&zup(&["--ac", "--cm=BORDER=R", "--", "en.txt"], (170, 40)));
    assert!(out.starts_with('┏'));
}

#[test]
fn no_ansicolumn_rc() {
    // the rc file of ansicolumn is not read: that of zup is
    let dir = Temp::new("acrc");
    std::fs::create_dir_all(dir.join("ansicolumn")).unwrap();
    std::fs::write(
        dir.join("ansicolumn/ansicolumnrc"),
        "option default --fillup-str=QQ\n",
    )
    .unwrap();
    let env = [
        ("XDG_CONFIG_HOME", dir.to_str().unwrap()),
        ("GETOPTEX_NO_USER_SETTINGS", ""),
    ];
    let args = ["--no-pager", "--no-auto-paginate", "-C2"];
    let file = zup_with(&[&args[..], &["en.txt"]].concat(), (80, 40), &env, None);
    let stdin = zup_with(&args, (80, 40), &env, Some(b"a\nb\n"));
    for out in [file, stdin] {
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!text.is_empty());
        assert!(!text.contains("QQ"), "{text}");
    }
}

#[test]
fn zup_opts_and_rc() {
    let run = |args: &[&str], env: &[(&str, &str)]| {
        let mut a = vec!["--no-pager"];
        a.extend(args);
        strip(&String::from_utf8(zup_with(&a, (80, 40), env, None).stdout).unwrap())
    };
    // -A is the default: the options and the rc can turn it off
    let paged = |out: String| out.starts_with('┏');
    assert!(!paged(run(&["en.txt"], &[])));
    assert!(paged(run(
        &["en.txt"],
        &[("ZUP_OPTS", "--no-auto-paginate")]
    )));
    assert!(!paged(run(
        &["-A", "en.txt"],
        &[("ZUP_OPTS", "--no-auto-paginate")]
    )));
    let dir = Temp::new("rc");
    std::fs::create_dir_all(dir.join("zup")).unwrap();
    std::fs::write(dir.join("zup/zuprc"), "option default --no-auto-paginate\n").unwrap();
    let xdg = dir.to_str().unwrap();
    assert!(paged(run(
        &["en.txt"],
        &[("XDG_CONFIG_HOME", xdg), ("GETOPTEX_NO_USER_SETTINGS", "")]
    )));
    assert!(!paged(run(&["en.txt"], &[("XDG_CONFIG_HOME", xdg)])));
    // the names of nup are not read
    assert!(!paged(run(
        &["en.txt"],
        &[("NUP_OPTS", "--no-auto-paginate")]
    )));
}

/// The answer of --geometry
fn geometry(args: &[&str], size: (usize, usize)) -> String {
    let out = zup_with(&[&["--geometry"], args].concat(), size, &[], None);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    String::from_utf8(out.stdout).unwrap()
}

// what nup answers, but for the height, which it also tells without pages
#[test]
fn geometry_line() {
    let head = "device=tty width=170 lines=24 ";
    let two = "panes=2 top=1 bottom=1 left=1 center=2 right=1 inset=1,1 span=81 ";
    let one = "panes=1 top=1 bottom=1 left=1 center=2 right=1 inset=1,1 span=166 ";
    let cases: [(&[&str], String); 10] = [
        // the number of the files is not known: -A may not take the border
        (&["-A", "-C1"], format!("{head}{}\n", one.trim_end())),
        (&["-A", "-C1", "-P10"], format!("{head}{one}height=10\n")),
        (&["-V", "--paginate"], format!("{head}{two}height=23\n")),
        (&["-V", "en.txt"], format!("{head}{}\n", one.trim_end())),
        (&[], format!("{head}{two}height=23\n")),
        (&["-L"], format!("{head}{two}height=23\n")),
        (&["-C2,2"], format!("{head}{two}height=11\n")),
        (&["-P10"], format!("{head}{two}height=10\n")),
        (
            &["--bs=box:1", "-L"],
            format!("{head}{two}height=23\n")
                .replace("center=2", "center=3")
                .replace("span=81", "span=80"),
        ),
        (
            &["-A", "-C1", "en.txt"],
            format!("{head}panes=1 top=0 bottom=0 left=0 center=0 right=0 inset=0,0 span=170\n"),
        ),
    ];
    for (args, want) in cases {
        let no_auto: &[&str] = if args.contains(&"-A") {
            &[]
        } else {
            &["--no-auto-paginate"]
        };
        let got = geometry(&[no_auto, args].concat(), (170, 24));
        assert_eq!(got, want, "{args:?}");
    }
}

// the options for ansicolumn come last, and count, but for the row of -L,
// which is one of many panes there
#[test]
fn geometry_with_ac() {
    for (args, width, panes, span) in [
        (&["-C1", "--ac", "-C2"][..], 80, 2, 36),
        (&["-C2", "--ac", "-w60"], 60, 2, 26),
        (&["-C2", "--ac", "-S20"], 80, 2, 16),
        (&["-L", "-C2", "--ac", "--runin=0"], 80, 2, 36),
    ] {
        let args = [&["--no-auto-paginate"], args, &["--"]].concat();
        let line = geometry(&args, (80, 24));
        let has = |s: String| line.split_whitespace().any(|w| w == s);
        assert!(
            has(format!("width={width}"))
                && has(format!("panes={panes}"))
                && has(format!("span={span}")),
            "{args:?}: {line}"
        );
    }
}

#[test]
fn geometry_reads_nothing() {
    let dir = Temp::new("geometry");
    let mark = dir.join("mark").to_str().unwrap().to_string();
    let touch = format!("touch {mark}");
    let line = geometry(&[], (170, 24));
    for args in [
        &["no-such-file"][..],
        &["-o", &mark],
        &["-e", "sh", "-c", &touch],
    ] {
        assert_eq!(geometry(args, (170, 24)), line, "{args:?}");
        assert!(!dir.join("mark").exists(), "{args:?}");
    }
    assert_eq!(geometry(&["-n"], (170, 24)), "");
    // the pager is not asked its version
    fake_less(&dir);
    std::fs::write(dir.join("less"), format!("#!/bin/sh\n{touch}\n")).unwrap();
    let path = path_with(&dir);
    let out = zup_with(&["--geometry"], (170, 24), &[("PATH", &path)], None);
    assert_eq!(out.status.code(), Some(0));
    assert!(!dir.join("mark").exists());
    // the standard input is left open
    let mut cmd = zup_cmd();
    let start = std::time::Instant::now();
    let mut child = cmd.arg("--geometry").stdin(Stdio::piped()).spawn().unwrap();
    let input = child.stdin.take();
    assert!(child.wait().unwrap().success());
    assert!(start.elapsed() < std::time::Duration::from_secs(1));
    drop(input);
}

// a line of the span is in one line of the pane, and a longer one is not
#[test]
fn geometry_is_that_of_the_panes() {
    let dir = Temp::new("span");
    for width in ["-w60", "-w100", "-w171"] {
        for style in ["heavy-box", "frame", "none", "box:4"] {
            let bs = format!("--bs={style}");
            let args = [width, &bs, "--runin=0", "--runout=0", "--boundary=none"];
            let line = geometry(&args, (80, 24));
            let span = line.split("span=").nth(1).unwrap();
            let span: usize = span.split_whitespace().next().unwrap().parse().unwrap();
            for (more, lines) in [(0, 1), (1, 2)] {
                let file = dir.join("in.txt");
                std::fs::write(&file, "x".repeat(span + more) + "\n").unwrap();
                let file = file.to_str().unwrap();
                let out = strip(&zup(&[&args[..], &["--no-hi", file]].concat(), (80, 24)));
                let n = out.lines().filter(|l| l.contains('x')).count();
                assert_eq!(n, lines, "{width} {style} {span}+{more}");
            }
        }
    }
}

#[test]
fn unsupported() {
    for args in [
        &["--textconv", "en.txt"][..],
        &["-o", "x.pdf", "en.txt"],
        &["-T", "a4", "en.txt"],
    ] {
        let out = zup_with(args, (80, 24), &[], None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("not supported"),
            "{args:?}"
        );
    }
}

#[test]
fn stdin() {
    let text = std::fs::read(input_dir().join("en.txt")).unwrap();
    // the total of the pages is not known as the input comes
    let out = zup_with(
        &["--no-pager", "--no-page-number"],
        (170, 40),
        &[],
        Some(&text),
    );
    assert_eq!(out.status.code(), Some(0));
    let from_stdin = String::from_utf8(out.stdout).unwrap();
    let from_file = zup(&["--no-page-number", "en.txt"], (170, 40));
    assert!(from_stdin.contains("DESCRIPTION"));
    let (a, b): (Vec<&str>, Vec<&str>) =
        (from_stdin.lines().collect(), from_file.lines().collect());
    assert_eq!(a.len(), b.len());
    let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    assert!(
        differ.iter().all(|&i| strip(b[i]).contains("en.txt")),
        "{differ:?}"
    );
}

#[test]
fn pager_env() {
    let dir = Temp::new("pager");
    let out = dir.join("out");
    let pager = format!("--pager=cat >{}", out.display());
    let o = zup_with(&[&pager, "en.txt"], (170, 40), &[], None);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty());
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("DESCRIPTION")
    );
    let env = dir.join("env");
    let pager = format!("--pager=env >{}", env.display());
    zup_with(&[&pager, "en.txt"], (170, 40), &[], None);
    let e = std::fs::read_to_string(&env).unwrap();
    assert!(e.lines().any(|l| l == "LESS=-R"), "{e}");
    assert!(e.lines().any(|l| l == "LESSANSIENDCHARS=mK"));
    zup_with(&[&pager, "en.txt"], (170, 40), &[("LESS", "-X")], None);
    assert!(
        std::fs::read_to_string(&env)
            .unwrap()
            .lines()
            .any(|l| l == "LESS=-X")
    );
    // -o writes the file instead of the pager
    let file = dir.join("o.txt");
    let o = zup_with(
        &["-o", file.to_str().unwrap(), "en.txt"],
        (170, 40),
        &[],
        None,
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        zup(&["en.txt"], (170, 40))
    );
}

#[test]
fn interrupt_while_paging() {
    // ^C goes to the pager (less stops a search by it): zup waits for it
    let dir = Temp::new("int");
    let out = dir.join("out");
    let started = dir.join("started");
    let mut child = zup_cmd()
        .arg(format!(
            "--pager=touch {}; sleep 1; cat >{}",
            started.display(),
            out.display()
        ))
        .arg("en.txt")
        .current_dir(input_dir())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    // after the pager starts, however busy the machine is
    for _ in 0..500 {
        if started.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(started.exists());
    std::thread::sleep(std::time::Duration::from_millis(100));
    // kill of the shell: the command is not on every system
    let kill = std::process::Command::new("sh")
        .args(["-c", &format!("kill -INT {}", child.id())])
        .status()
        .unwrap();
    assert!(kill.success());
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(0), "{status:?}");
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("DESCRIPTION")
    );
}

/// What zup gives to less: the arguments and LESSKEY_CONTENT which the
/// fake less in PATH gets (less 716, or an old one without
/// --align-shift and --align-record with FAKE_LESS_OLD)
fn to_less(args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let dir = Temp::new(&format!("less-{}", args.join("_").replace(['/', ':'], "")));
    fake_less(&dir);
    let path = path_with(&dir);
    let mut e = vec![("PATH", path.as_str())];
    e.extend(env);
    let o = zup_with(args, (170, 24), &e, None);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    (less_args_of(&dir, 1), read(&dir, "keys.1"))
}

// the keys and the options of less, as nup (App::optex::up) gives them
const PAGE_KEYS: &str = r"j forw-screen;k back-screen;\kd forw-screen;\ku back-screen;d forw-screen;u back-screen;^D forw-screen;^U back-screen;\r forw-screen;\n forw-screen;J goto-end;K goto-line";
const LATERAL_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;g no-scroll;G noaction 2L;< no-scroll;> noaction 2L;\  noaction 2\e);f noaction 2\e);b noaction 2\e(;j forw-screen;k back-screen;\kd forw-screen;\ku back-screen;d forw-screen;u back-screen;^D forw-screen;^U back-screen;\r no-scroll j;\n no-scroll j;J goto-end;K goto-line";
const SIDE_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;< no-scroll;> end-scroll";
const OLD_LATERAL_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;g no-scroll;G end-scroll;< no-scroll;> end-scroll;\  noaction \e)\e);f noaction \e)\e);b noaction \e(\e(;j forw-screen;k back-screen;\kd forw-screen;\ku back-screen;d forw-screen;u back-screen;^D forw-screen;^U back-screen;\r no-scroll j;\n no-scroll j;J goto-end;K goto-line";

#[test]
fn less_keys_and_options() {
    let to = |args: &[&str], env: &[(&str, &str)]| to_less(args, env);
    assert_eq!(
        to(&["en.txt"], &[]),
        ("--file-size --align-record=-1".into(), PAGE_KEYS.into())
    );
    assert_eq!(
        to(&["-L", "en.txt"], &[]),
        (
            "--file-size --align-record=-1 -S --shift=85 --rscroll=- --align-shift".into(),
            LATERAL_KEYS.into()
        )
    );
    assert_eq!(
        to(&["-V", "en.txt", "yamanashi.txt"], &[]),
        (
            "--file-size -S --shift=85 --rscroll=- --align-shift".into(),
            SIDE_KEYS.into()
        )
    );
    assert_eq!(
        to(&["-L", "en.txt"], &[("FAKE_LESS_OLD", "1")]),
        (
            "--file-size -S --shift=85 --rscroll=-".into(),
            OLD_LATERAL_KEYS.into()
        )
    );
    assert_eq!(
        to(&["en.txt"], &[("FAKE_LESS_OLD", "1")]),
        ("--file-size".into(), PAGE_KEYS.into())
    );
    // files one after another have the keys of the pages
    assert_eq!(to(&["en.txt", "code.pl"], &[]).1, PAGE_KEYS);
    assert_eq!(to(&["-L", "en.txt", "code.pl"], &[]).1, LATERAL_KEYS);
    // the width of a pane is that without -L, for any border: 170
    // columns for two panes, of which the edges are not alike
    for (style, shift) in [
        ("heavy-box", 85),
        ("frame", 84),
        ("box:1", 85),
        ("box:4", 87),
    ] {
        let shift = format!(" --shift={shift} ");
        let bs = format!("--bs={style}");
        assert!(to(&["-L", &bs, "en.txt"], &[]).0.contains(&shift), "{bs}");
        let args = ["-L", "--ac", &bs, "--", "en.txt"];
        assert!(to(&args, &[]).0.contains(&shift), "--ac {bs}");
    }
    // +Gg would leave less at the right end
    let gg = ["-L", "--pager=less +Gg", "en.txt"];
    assert!(to(&gg, &[]).0.starts_with("--file-size -"));
    // less before 590 has no --file-size
    let old = [("FAKE_LESS_OLD", "1"), ("FAKE_VERSION", "581")];
    assert!(to(&gg, &old).0.starts_with("-S --shift=85 "));
    // no pages: no keys
    assert_eq!(
        to(&["-F", "en.txt"], &[]),
        ("--file-size".into(), String::new())
    );
    assert_eq!(
        to(&["-V", "en.txt"], &[]),
        ("--file-size".into(), String::new())
    );
    // the columns in pages: also down and up
    let paged = to(&["-V", "--paginate", "en.txt", "yamanashi.txt"], &[]);
    assert_eq!(
        paged.0,
        "--file-size --align-record=-1 -S --shift=85 --rscroll=- --align-shift"
    );
    assert_eq!(paged.1, format!("{SIDE_KEYS};{PAGE_KEYS}"));
    // the keys of the user come first
    assert_eq!(
        to(&["en.txt"], &[("LESSKEY_CONTENT", "x y")]).1,
        format!("x y\n#command\n{PAGE_KEYS}")
    );
    // ZUP_LESSKEY: the keys of -L, and no keys of the pages
    assert_eq!(
        to(&["en.txt"], &[("ZUP_LESSKEY", "z")]),
        ("--file-size --align-record=-1".into(), String::new())
    );
    assert_eq!(to(&["-L", "en.txt"], &[("ZUP_LESSKEY", "z")]).1, "z");
    // --align-record of the user is kept
    assert_eq!(
        to(&["en.txt"], &[("LESS", "--align-record=2")]).0,
        "--file-size"
    );
    assert_eq!(
        to(&["en.txt"], &[("ZUP_PAGER", "less -X")]).0,
        "-X --align-record=-1"
    );
}

/// LESS_LINES as the fake less got it, and its keys
fn less_lines(args: &[&str], env: &[(&str, &str)], input: Option<&[u8]>) -> (String, String) {
    let dir = Temp::new(&format!("lines-{}-{}", args.join("_"), env.len()));
    fake_less(&dir);
    let path = path_with(&dir);
    let mut e = vec![("PATH", path.as_str())];
    e.extend(env);
    let o = zup_with(args, (170, 24), &e, input);
    assert_eq!(o.status.code(), Some(0), "{args:?}");
    (read(&dir, "lines.1"), read(&dir, "keys.1"))
}

// the keys go down and up by the height of a pane, and less takes the
// screen as lower by the lines the rows leave
#[test]
fn less_with_rows() {
    let run = |args: &[&str], env: &[(&str, &str)]| less_lines(args, env, None);
    let rows = PAGE_KEYS
        .replace("forw-screen", "noaction 11e")
        .replace("back-screen", "noaction 11y");
    assert_eq!(run(&["-C2,2", "en.txt"], &[]), ("-1".into(), rows.clone()));
    assert_eq!(run(&["-G2x2", "en.txt"], &[]).0, "-1");
    assert_eq!(run(&["-C2,3", "en.txt"], &[]).0, "-2");
    let (rest, keys) = run(&["-L", "-C2,2", "en.txt", "code.pl"], &[]);
    assert_eq!(rest, "-1");
    // Return goes to the left end as well
    let file_rows = rows
        .replace(r"\r noaction 11e", r"\r no-scroll j")
        .replace(r"\n noaction 11e", r"\n no-scroll j");
    assert!(keys.ends_with(&file_rows), "{keys}");
    let (rest, keys) = run(&["-V", "--paginate", "-C2,2", "en.txt", "code.pl"], &[]);
    assert_eq!(rest, "-1");
    assert!(keys.ends_with(&rows), "{keys}");
    // the input shown at the end of the first second, or as it comes
    let text = b"a\nb\n";
    let stdin = less_lines(&["-C2,2"], &[], Some(text));
    assert_eq!(stdin, ("-1".into(), rows));
    let cmd = "cat en.txt; sleep 1.5";
    let going = run(&["-C2,2", "-e", "sh", "-c", cmd], &[]);
    assert_eq!(going.0, "-1");
    // nothing is left, or there are no rows
    for args in [
        &["-C2,1", "en.txt"][..],
        &["-V", "-C2,2", "en.txt", "code.pl"],
        &["en.txt"],
        &["-C2,2", "-F", "en.txt"],
    ] {
        assert_eq!(run(args, &[]).0, "", "{args:?}");
    }
    assert_eq!(run(&["-C2,1", "en.txt"], &[]).1, PAGE_KEYS);
    // that of the user is kept
    let user = [("LESS_LINES", "20")];
    assert_eq!(run(&["-C2,2", "en.txt"], &user).0, "20");
}

#[test]
fn rows_in_one_column() {
    // the pages are kept with -A, which is the default
    let t = tops(&zup(&["-C1,2", "en.txt"], (80, 24)));
    assert!(t[0].contains(" 1/"), "{}", t[0]);
}

#[test]
fn exec_command() {
    let out = zup(&["-e", "printf", "a\\nb\\n"], (80, 24));
    let text = strip(&out);
    assert!(text.contains('a') && text.contains('b'), "{text}");
    assert!(!text.contains("\\n"), "{text}");
}

#[test]
fn no_exec_without_e() {
    let out = zup_with(&["--no-pager", "ls"], (80, 24), &[], None);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("zup: ls:"), "{err}");
    assert!(!err.contains("not supported"), "{err}");
}

#[test]
fn exec_failure() {
    let out = zup_with(
        &["--no-pager", "-e", "no-such-command"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("zup: no-such-command:"));
    let out = zup_with(
        &[
            "--no-pager",
            "-e",
            "sh",
            "-c",
            "echo x; echo err >&2; exit 3",
        ],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(3));
    assert!(strip(&String::from_utf8_lossy(&out.stdout)).contains('x'));
    // the standard error is in the output, as with nup
    assert!(strip(&String::from_utf8_lossy(&out.stdout)).contains("err"));
}

#[test]
fn exec_markdown() {
    let md = input_dir().join("../mdee-input/test.md");
    let md = md.to_str().unwrap();
    assert!(strip(&zup(&["-e", "cat", md], (170, 40))).contains("**bold**"));
    assert!(!strip(&zup(&["--markdown", "-e", "cat", md], (170, 40))).contains("**bold**"));
}

#[test]
fn exec_arguments_as_they_are() {
    // the arguments of the command are not the options of zup, nor
    // expanded by its rc file
    let out = zup_with(
        &["-s", "cat", "-e", "echo", "abc", "--ac", "xyz", "--"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "abc --ac xyz --\n");
    let out = zup_with(
        &["-s", "cat", "-e", "echo", "--ac", "--invalid"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "--ac --invalid\n");
    let home = Temp::new("exec-rc");
    std::fs::create_dir_all(home.join(".config/zup")).unwrap();
    std::fs::write(home.join(".config/zup/zuprc"), "option --xx --yy\n").unwrap();
    let out = zup_cmd()
        .args(["-s", "cat", "-e", "echo", "--xx"])
        .env("HOME", &*home)
        .env_remove("GETOPTEX_NO_USER_SETTINGS")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "--xx\n");
}

#[test]
fn exec_after_the_options_for_the_layout() {
    // the "--" of --ac ends them, and not the options of zup
    // (x, as echo of GNU takes a -e at first)
    for args in [
        &[
            "--ac",
            "--tabstop",
            "4",
            "--",
            "-e",
            "echo",
            "x",
            "-e",
            "--ac",
        ][..],
        &[
            "--column-opts",
            "-e",
            "--",
            "--exec",
            "echo",
            "x",
            "-e",
            "--ac",
        ],
    ] {
        let args = [&["-s", "cat"], args].concat();
        let out = zup_with(&args, (80, 24), &[], None);
        assert_eq!(String::from_utf8_lossy(&out.stdout), "x -e --ac\n");
    }
    // the "--" of zup does
    let out = zup_with(&["-s", "cat", "--", "-e"], (80, 24), &[], None);
    assert!(String::from_utf8_lossy(&out.stderr).contains("zup: -e:"));
}

#[test]
fn the_last_pager_option_wins() {
    let pager = |env: &str, args: &[&str]| {
        let args = [&["-n"], args, &["en.txt"]].concat();
        let out = zup_with(&args, (80, 24), &[("ZUP_OPTS", env)], None);
        let out = String::from_utf8_lossy(&out.stdout).into_owned();
        out.lines().nth(1).map(String::from)
    };
    assert_eq!(
        pager("--no-pager", &["--pager=cat"]).as_deref(),
        Some("cat")
    );
    assert_eq!(pager("--pager=", &["--pager=cat"]).as_deref(), Some("cat"));
    assert_eq!(pager("--pager=cat", &["--no-pager"]), None);
    assert_eq!(pager("--no-pager", &["--pager="]), None);
}

#[test]
fn exec_reads_the_input() {
    let out = zup_with(&["-s", "cat", "-e", "cat"], (80, 24), &[], Some(b"foo\n"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "foo\n");
}

#[test]
fn exec_is_one_document() {
    // the arguments of the command are not files side by side
    let dry = |args: &[&str]| {
        let out = zup_with(args, (170, 40), &[], None);
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert_eq!(
        dry(&["-n", "-e", "echo", "a", "b"]),
        dry(&["-n", "-e", "echo"]).replace("echo", "echo a b")
    );
    assert!(!dry(&["-n", "-e", "echo", "a", "b"]).contains("NW="));
}

#[test]
fn exec_after_the_options_are_checked() {
    for bad in ["--hm=bogus", "--ts=bogus", "--show=nothing=0", "--keep=x=y"] {
        let out = zup_with(
            &[
                "--no-pager",
                bad,
                "--markdown",
                "-e",
                "sh",
                "-c",
                "echo WAS_RUN >&2",
            ],
            (80, 24),
            &[],
            None,
        );
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("WAS_RUN"),
            "{bad}"
        );
    }
}

#[test]
fn exec_killed_by_a_signal() {
    let out = zup_with(
        &["--no-pager", "-e", "sh", "-c", "kill -TERM $$"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(143));
}

/// The SGR sequence just before the word in the output, if any
fn color_before(out: &str, word: &str) -> Option<String> {
    let at = out.find(word)?;
    let before = &out[..at];
    let start = before.rfind('\x1b')?;
    let seq = &before[start..];
    (seq.ends_with('m') && !seq[1..].contains(|c: char| c.is_whitespace())).then(|| seq.to_string())
}

#[test]
fn exec_merges_stderr() {
    let out = zup_with(
        &[
            "--no-pager",
            "-e",
            "sh",
            "-c",
            "echo outline; echo errline >&2",
        ],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("outline") && text.contains("errline"),
        "{text}"
    );
    assert!(color_before(&text, "errline").is_some(), "{text:?}");
    assert!(color_before(&text, "outline").is_none(), "{text:?}");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("errline"));
}

#[test]
fn exec_stderr_color() {
    let red = zup(&["-e", "sh", "-c", "echo errline >&2"], (80, 24));
    let blue = zup(
        &["--cm", "STDERR=B", "-e", "sh", "-c", "echo errline >&2"],
        (80, 24),
    );
    let (r, b) = (
        color_before(&red, "errline"),
        color_before(&blue, "errline"),
    );
    assert!(r.is_some() && b.is_some() && r != b, "{r:?} {b:?}");
}

#[test]
fn exec_many_lines_both() {
    let text = zup(
        &["-e", "sh", "-c", "seq 1 20000; seq 20001 40000 >&2"],
        (80, 24),
    );
    let mut numbers: Vec<u32> = strip(&text)
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse().ok())
        .filter(|&n| n > 0)
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 40000);
}

#[test]
fn exec_status_kept() {
    let out = zup_with(
        &["--no-pager", "-e", "sh", "-c", "echo a; exit 3"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(3));
}

/// The output of a dry run, and its debug lines, with the input given
fn dry_stream(args: &[&str]) -> (String, String) {
    let mut a = vec!["-n", "-d"];
    a.extend(args);
    let out = zup_with(&a, (170, 40), &[], Some(b""));
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn stream_same_as_file() {
    let text: String = (1..=1000).map(|i| format!("{i}\n")).collect();
    let dir = Temp::new("stream");
    let file = dir.join("in.txt");
    std::fs::write(&file, &text).unwrap();
    let from_file = zup(&["--no-page-number", file.to_str().unwrap()], (170, 40));
    // the input goes on after the first second: it is streamed
    let cat = format!("cat {}; sleep 1.5", file.display());
    let out = zup_with(
        &["--no-pager", "--no-page-number", "-e", "sh", "-c", &cat],
        (170, 40),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8(out.stdout).unwrap(), from_file);
}

#[test]
fn exec_not_run_on_error() {
    // the options are all checked before the command of -e runs: in the
    // stream, and in the styles which read it all
    let cases: [(&[&str], &str); 5] = [
        (&["--heading-markup=zz"], "--heading-markup"),
        (&["--cm", "STDERR=NoSuchColor"], "NoSuchColor"),
        (&["--cm", "STDERR=NoSuchColor", "-s", "cat"], "NoSuchColor"),
        (&["--highlight=nosuch", "--markdown"], "nosuch"),
        (&["--highlight=nosuch", "--markdown", "-s", "cat"], "nosuch"),
    ];
    for (n, (opts, want)) in cases.iter().enumerate() {
        let dir = Temp::new(&format!("ran-{n}"));
        let mark = dir.join("ran");
        let start = std::time::Instant::now();
        let cmd = format!("touch {}; sleep 60", mark.display());
        let mut args = opts.to_vec();
        args.extend(["-e", "sh", "-c", &cmd]);
        let out = zup_with(&args, (170, 40), &[], None);
        let ran = mark.exists();
        assert_eq!(out.status.code(), Some(2), "{opts:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(want), "{opts:?} {err}");
        assert!(
            start.elapsed() < std::time::Duration::from_secs(1),
            "{opts:?}"
        );
        assert!(!ran, "{opts:?}");
    }
}

#[test]
fn stream_dryrun_pager() {
    let (out, debug) = dry_stream(&[]);
    let pager = out.lines().last().unwrap();
    assert!(
        pager.split(' ').next() == Some("less")
            && !pager
                .split(' ')
                .any(|w| ["-F", "+Gg", "--file-size"].contains(&w)),
        "{out}"
    );
    assert!(debug.contains("stream=1"), "{debug}");
}

#[test]
fn file_dryrun_pager() {
    let (out, debug) = dry_stream(&["en.txt"]);
    assert!(
        out.lines().last().unwrap().starts_with("less --file-size"),
        "{out}"
    );
    assert!(debug.contains("stream=0"), "{debug}");
}

#[test]
fn stream_user_pager_kept() {
    let (out, _) = dry_stream(&["--pager=less -F +Gg"]);
    assert!(
        out.lines().last().unwrap().starts_with("less -F +Gg"),
        "{out}"
    );
}

#[test]
fn stream_label_n() {
    let (out, _) = dry_stream(&["--page-number"]);
    assert!(out.contains("%n") && !out.contains("%N"), "{out}");
    let (out, _) = dry_stream(&["--page-number", "en.txt"]);
    assert!(out.contains("%n/%N"), "{out}");
}

#[test]
fn no_stream_with_markdown() {
    let (_, debug) = dry_stream(&["--markdown"]);
    assert!(debug.contains("stream=0"), "{debug}");
}

#[test]
fn no_stream_with_user_total() {
    let (_, debug) = dry_stream(&["--ac", "--label", "S=%N", "--"]);
    assert!(debug.contains("stream=0"), "{debug}");
}

#[test]
fn exec_pager_gone_stops() {
    let start = std::time::Instant::now();
    let out = zup_with(
        &["--pager=true", "-e", "sh", "-c", "echo a; sleep 60"],
        (80, 24),
        &[],
        None,
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(out.status.code(), Some(143));
}

#[test]
fn exec_pager_gone_kills() {
    // a command which ignores SIGTERM gets SIGKILL after a grace
    let start = std::time::Instant::now();
    let out = zup_with(
        &[
            "--pager=true",
            "-e",
            "sh",
            "-c",
            "trap '' TERM; echo a; exec sleep 60",
        ],
        (80, 24),
        &[],
        None,
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(out.status.code(), Some(137));
}

/// The lines a less in PATH gets from zup -e with a pause in the
/// output, with the pager given
fn to_less_stream(pager: &str) -> usize {
    let dir = Temp::new(&format!("less-stream-{}", pager.replace(' ', "_")));
    fake_less(&dir);
    let path = path_with(&dir);
    let env = [("PATH", path.as_str()), ("ZUP_PAGER", pager)];
    let o = zup_with(
        &["-C2", "-P8", "-e", "sh", "-c", "seq 3; sleep 2; seq 4 5"],
        (80, 24),
        &env,
        None,
    );
    assert_eq!(o.status.code(), Some(0));
    read(&dir, "out.1").lines().count()
}

#[test]
fn stream_fills_screen_only_for_f() {
    // less -F shows nothing before a screen of lines: the page not full
    // is followed by empty pages for it, and not for less without -F
    let with_f = to_less_stream("less -F");
    let without = to_less_stream("less");
    assert!(without < with_f, "{without} {with_f}");
}

#[test]
fn no_stream_with_layout_of_all() {
    // the layouts which need all the text: the pager and the labels are
    // those of a file
    for args in [&["--ac", "--pages", "--"][..], &["--ac", "-V", "--"][..]] {
        let (out, debug) = dry_stream(args);
        assert!(debug.contains("stream=0"), "{args:?}: {debug}");
        assert!(
            out.lines().last().unwrap().starts_with("less --file-size"),
            "{args:?}: {out}"
        );
        assert!(out.contains("%n/%N"), "{args:?}: {out}");
    }
}

/// The arguments a less in PATH gets from zup, and the lines given to
/// it, with the standard input
fn less_args(args: &[&str], stdin: Option<&[u8]>) -> (String, String) {
    let dir = Temp::new(&format!(
        "less-args-{}",
        args.join("_").replace(['/', ' ', ';'], "_")
    ));
    fake_less(&dir);
    let path = path_with(&dir);
    let o = zup_with(args, (170, 40), &[("PATH", path.as_str())], stdin);
    assert_eq!(o.status.code(), Some(0));
    (
        less_args_of(&dir, 1).trim().to_string(),
        read(&dir, "out.1"),
    )
}

#[test]
fn stream_ended_as_file() {
    // the input which ends at once is shown as a file: less reads it all
    // (no empty page at the end) and the labels tell the total
    let text: String = (1..=100).map(|i| format!("{i}\n")).collect();
    let (args, out) = less_args(&["--page-number"], Some(text.as_bytes()));
    assert!(args.starts_with("--file-size"), "{args}");
    assert!(out.contains("1/"), "{out}");
    let (args, out) = less_args(&["--page-number", "-e", "seq", "100"], None);
    assert!(args.starts_with("--file-size"), "{args}");
    assert!(out.contains("1/"), "{out}");
}

#[test]
fn stream_going_on_streamed() {
    let (args, out) = less_args(
        &["--page-number", "-e", "sh", "-c", "seq 3; sleep 2; seq 4 5"],
        None,
    );
    assert!(!args.contains("--file-size"), "{args}");
    assert!(out.contains('5') && !out.contains("1/"), "{out}");
}

// -n tells what runs: no ansicolumn but in the style of nup, and the
// pager of the style
#[test]
fn dryrun_of_the_styles() {
    let dry = |args: &[&str]| {
        let out = zup_with(args, (170, 40), &[], None);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    assert!(dry(&["-n", "a.txt"]).starts_with("atcolumn "));
    for s in ["cat", "filter", "raw"] {
        assert_eq!(dry(&["-n", "-s", s, "a.txt"]), "", "{s}");
    }
    assert_eq!(dry(&["-n", "-s", "pager", "a.txt"]), "less\n");
    assert_eq!(dry(&["-n", "-p", "--pager=more", "a.txt"]), "more\n");
    assert_eq!(dry(&["-n", "-s", "pager", "--no-pager", "a.txt"]), "");
}

/// What `-n` prints of the options, or the error
fn dry(args: &[&str]) -> (Option<i32>, String) {
    let o = zup_with(&[&["-n"], args].concat(), (170, 40), &[], None);
    let text = [o.stdout, o.stderr].concat();
    (o.status.code(), String::from_utf8_lossy(&text).into_owned())
}

#[test]
fn one_option_of_ansicolumn() {
    // --ac=X is one option, without the -- after it, as nup takes it
    let long = dry(&["--ac", "--tabstop=4", "--", "-C3", "en.txt"]);
    assert!(long.1.contains("--tabstop=4"), "{long:?}");
    for name in ["--ac", "--column-opts"] {
        let one = format!("{name}=--tabstop=4");
        assert_eq!(dry(&[&one, "-C3", "en.txt"]), long, "{name}");
    }
    // in order with the others
    let (_, two) = dry(&["--ac=--tabstop=4", "--ac", "-w60", "--", "en.txt"]);
    assert!(two.contains("--tabstop=4 -w60"), "{two}");
    // after the end of the options, it is a file
    let (_, file) = dry(&["--", "--ac=--tabstop=4"]);
    assert!(file.contains(" --ac=--tabstop=4\n"), "{file}");
}

#[test]
fn keep_with_commas() {
    let cat = |keep: &[&str]| {
        let args = [&["--no-pager", "--markdown", "-C2", "-P12"], keep, &["-"]].concat();
        let text = format!("{}# H\n\na\nb\nc\nd\ne\n", "x\n\n".repeat(3));
        let o = zup_with(&args, (100, 40), &[], Some(text.as_bytes()));
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    let two = cat(&["--refill=none", "--keep=heading-with=5", "--keep=table=all"]);
    assert_eq!(two.0, Some(0));
    assert_ne!(two, cat(&["--refill=none"]));
    assert_eq!(
        cat(&["--refill=none", "--keep=table=all,heading-with=5"]),
        two
    );
    let (status, e) = dry(&["--keep=table=all,bogus=1", "en.txt"]);
    assert_eq!(status, Some(2));
    assert!(e.contains("not 'bogus'"), "{e}");
}
