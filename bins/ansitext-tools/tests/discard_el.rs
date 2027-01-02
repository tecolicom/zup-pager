//! The erase line, which would go over the other panes, is taken out of
//! the text, after a character brought by run-in, too

use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_atcolumn"))
        .args(args)
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn after_a_runin() {
    // at some of the widths, the last character is brought by run-in
    let text = "\x1b[48;5;251mあいうえおかきくけ。\x1b[K\x1b[m\n";
    for width in 20..32 {
        let w = format!("-w{width}");
        let out = run(&["-D", "-C1", "-P5", &w], text);
        assert!(
            out.contains('。') && !out.contains("\x1b[K"),
            "{w}: {out:?}"
        );
        let out = run(&["-D", "-C1", "-P5", &w, "--no-discard-el"], text);
        assert!(out.contains("\x1b[K"), "{w}: {out:?}");
    }
}
