//! Tests of the command.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn atcolumn(args: &[&str], input: &[u8], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_atcolumn"));
    cmd.args(args)
        .env("ANSITEXT_NO_TTY", "1")
        .env_remove("GETOPTEX_NO_USER_SETTINGS")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", "/nonexistent")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

#[test]
fn invalid_utf8_and_crlf() {
    let out = atcolumn(&["-w20"], b"a\xffb\r\nc\r\n", &[]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    // two short lines side by side, as ansicolumn does
    assert_eq!(lines, ["a\u{fffd}b     c"]);
    assert!(!text.contains('\r'));
}

#[test]
fn unsupported_options() {
    for opt in ["--table-align", "--fillrows", "--pane-osc"] {
        let out = atcolumn(&[opt], b"", &[]);
        assert_eq!(out.status.code(), Some(2), "{opt}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("not supported"),
            "{opt}"
        );
    }
}

#[test]
fn reads_rc() {
    let dir = std::env::temp_dir().join(format!("atcolumn-rc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("ansicolumn")).unwrap();
    std::fs::write(
        dir.join("ansicolumn/ansicolumnrc"),
        "option default --bs=round-box\n",
    )
    .unwrap();
    let xdg = dir.to_str().unwrap();
    let first = |o: Output| {
        String::from_utf8(o.stdout)
            .unwrap()
            .lines()
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let with = first(atcolumn(
        &["-B", "-w20"],
        b"x\n",
        &[("XDG_CONFIG_HOME", xdg)],
    ));
    assert!(with.starts_with('╭'), "{with}");
    let without = first(atcolumn(
        &["-B", "-w20"],
        b"x\n",
        &[("XDG_CONFIG_HOME", xdg), ("GETOPTEX_NO_USER_SETTINGS", "1")],
    ));
    assert!(without.starts_with('┌'), "{without}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn files_and_errors() {
    let out = atcolumn(
        &["-w20", "--no-parallel", "/nonexistent/f", "-"],
        b"x\n",
        &[],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).starts_with("atcolumn: /nonexistent/f: "));
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim_end(), "x");
    let out = atcolumn(&["--version"], b"", &[]);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "Version: 0.1.0\n");
    let out = atcolumn(&["-h"], b"", &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .starts_with("atcolumn [options]")
    );
}

#[test]
fn table() {
    let out = atcolumn(&["-t", "-R2", "-o", " | "], b"a b\n1 22\n  x   yy  \n", &[]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).unwrap();
    // the spaces at the head are not a column, as split ' ' does
    assert_eq!(text, "a |  b\n1 | 22\nx | yy | \n");
    let out = atcolumn(
        &["-t", "-s,", "-w", "9", "--table-wrap-mark=>"],
        b"x,abcdefgh\n",
        &[],
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "x  abcde\n   >fgh\n"
    );
}

#[test]
fn intact_and_pages() {
    // as App-ansicolumn 2.01 lays them out
    let out = atcolumn(
        &["-C2", "-w", "20", "--height", "5", "--intact"],
        b"1\n2\n3\na\x1db\x1dc\n4\n",
        &[],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "1       a       \n2       b       \n3       c       \n        4       \n        \n"
    );
    let out = atcolumn(
        &["-V", "-w", "20", "--pages", "--border=none"],
        b"a\x0cb\n",
        &[],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        " a         b        \n"
    );
}

#[test]
fn no_osc_of_ansicolumn_in_a_table() {
    let input =
        b"\x1b]2674;file=a.md\x1b\\\x1b]2674;need=2\x1b\\a bb\n\x1b]2674;need=2\x1b\\cc d\n";
    let out = atcolumn(&["-t"], input, &[]);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "a   bb\ncc  d\n");
}
