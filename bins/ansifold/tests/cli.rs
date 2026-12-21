//! The command as a whole.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ansifold"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // the command may end without reading it
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

#[track_caller]
fn ok(args: &[&str], input: &[u8], output: &[u8]) {
    let r = run(args, input);
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    assert_eq!(
        (r.status.code(), text(&r.stdout)),
        (Some(0), text(output)),
        "{}",
        text(&r.stderr)
    );
}

#[track_caller]
fn status(args: &[&str], input: &[u8], code: i32) {
    let r = run(args, input);
    assert_eq!(r.status.code(), Some(code));
    assert!(!r.stderr.is_empty());
}

#[test]
fn crlf_is_kept() {
    ok(&["-w5"], b"abcdefgh\r\n", b"abcde\nfgh\r\n");
}

#[test]
fn invalid_utf8() {
    ok(&["-w3"], b"ab\xffcd\n", "ab\u{fffd}\ncd\n".as_bytes());
}

#[test]
fn no_final_newline() {
    ok(&["-w3"], b"abcd", b"abc\nd");
}

#[test]
fn dash_is_stdin() {
    ok(&["-", "-w3"], b"abcdef\n", b"abc\ndef\n");
}

#[test]
fn too_wide_prefix() {
    status(&["-w2", "--prefix", ">>>"], b"abcdef\n", 2);
}

#[test]
fn colored_prefix() {
    ok(
        &["-w10", "--prefix", "\x1b[32m|\x1b[m "],
        b"abcdefghijklmnopqrst\n",
        b"abcdefghij\n\x1b[32m|\x1b[m klmnopqr\n\x1b[32m|\x1b[m st\n",
    );
}

#[test]
fn never_ends_in_the_perl_version() {
    status(&["-x", "-w8", "--prefix", "\t"], b"abcdefghijkl\n", 2);
    status(&["-w1", "--splitwide=漢字"], "a漢字b\n".as_bytes(), 2);
    status(&["-x", "-w20", "--tabhead", "\t"], b"abc\tdef\n", 2);
}

#[test]
fn bad_option() {
    status(&["--bogus"], b"", 2);
}

#[test]
fn help_and_version() {
    let r = run(&["--help"], b"");
    assert_eq!(r.status.code(), Some(0));
    assert!(
        String::from_utf8(r.stdout)
            .unwrap()
            .contains("--boundary=word|space")
    );
    ok(
        &["--version"],
        b"",
        concat!("Version: ", env!("CARGO_PKG_VERSION"), "\n").as_bytes(),
    );
}

#[test]
fn missing_file() {
    // the others are processed, as the Perl version does
    let r = run(&["/nonexistent", "-"], b"abc\n");
    assert_eq!((r.status.code(), &r.stdout[..]), (Some(0), &b"abc\n"[..]));
    assert!(
        String::from_utf8(r.stderr)
            .unwrap()
            .contains("/nonexistent")
    );
}

#[test]
fn closed_output() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ansifold"))
        .arg("-w10")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&b"0123456789abcdef\n".repeat(300_000));
    });
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "0123456789\n");
    // the output is closed here
    assert_eq!(child.wait().unwrap().code(), Some(0));
    writer.join().unwrap();
    let mut error = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut error)
        .unwrap();
    assert_eq!(error, "");
}

#[test]
fn empty_line_in_the_middle() {
    ok(
        &["-w4", "--trim"],
        b"aaaa bbbb        cccc\n",
        b"aaaa\n bbb\nb\n\n ccc\nc\n",
    );
}
