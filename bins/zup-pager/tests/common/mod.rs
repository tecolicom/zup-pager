//! What the tests of zup share: zup in an environment of its own, the
//! directories of the tests, the data of the conformance, and a fake
//! less.
#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The variables of the user which change what zup does: those which
/// begin with these
const PREFIXES: &[&str] = &[
    "ZUP",
    "NUP",
    "LESS",
    "ANSICOLOR",
    "TERM",
    "HERDR",
    "TMUX",
    "STY",
    "INSIDE_EMACS",
];

/// and these
const NAMES: &[&str] = &["GETOPTEX_NO_USER_SETTINGS", "COLORTERM", "NO_COLOR"];

/// The variables of the user taken away from the command, and those of
/// the tests given: no settings of the user, no terminal, of 170x40
pub fn clean(cmd: &mut Command) -> &mut Command {
    for (k, _) in std::env::vars() {
        if PREFIXES.iter().any(|p| k.starts_with(p)) || NAMES.contains(&k.as_str()) {
            cmd.env_remove(&k);
        }
    }
    cmd.env("ANSITEXT_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("HOME", std::env::temp_dir())
        .env("COLUMNS", "170")
        .env("LINES", "40")
}

/// zup in an environment of its own (`clean`), its standard input
/// empty, its output kept
pub fn zup() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_zup"));
    clean(&mut cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

/// The output of the command, given the input
pub fn output(cmd: &mut Command, input: Option<&[u8]>) -> Output {
    let Some(input) = input else {
        return cmd.output().unwrap();
    };
    let mut child = cmd.stdin(Stdio::piped()).spawn().unwrap();
    // zup may end before it reads all
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

/// A directory of its own for a test, removed at the end
pub struct Temp(PathBuf);

impl Temp {
    /// The directory zup-NAME-PID, made empty
    pub fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("zup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl std::ops::Deref for Temp {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The file `name` of the directory as a string
pub fn file(dir: &Path, name: &str) -> String {
    dir.join(name).to_str().unwrap().to_string()
}

/// The text of the file `name` of the directory, empty when there is none
pub fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

/// The directory of the conformance data
pub fn conformance() -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    )
}

/// The file `name` of the data `dir` of the conformance
pub fn data(dir: &str, name: &str) -> String {
    conformance()
        .join("data")
        .join(dir)
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

/// An executable `name` of the script in the directory, and its path
pub fn executable(dir: &Path, name: &str, script: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_string()
}

/// PATH with the directory first
pub fn path_with(dir: &Path) -> String {
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap())
}

/// A fake less: it answers --version as less 716 (FAKE_VERSION, and an
/// old one without --align-shift and --align-record with FAKE_LESS_OLD),
/// and keeps what it is given in out.N, its arguments a line each in
/// args.N, LESSKEY_CONTENT in keys.N, LESS_LINES in lines.N and the variables of the images in
/// env.N.  When level.N says a level, it does what the key of the level
/// does: it writes the lines to the bottom of the screen (bottom.N, or
/// 39) in $ZUP_LEVEL_DIR/LEVEL, and ends by SIGTERM (or not, with
/// nokill.N)
const FAKE_LESS: &str = r#"#!/bin/sh
for a; do case $a in --version)
    echo "less ${FAKE_VERSION:-716} (POSIX regular expressions)"
    if [ -n "${FAKE_LESS_OLD:-}" ]; then
        echo "There is no --align-shift option"
        echo "There is no --align-record option"
    fi
    exit 0;; esac; done
T=$(dirname "$0")
n=$(cat "$T/count" 2>/dev/null || echo 0); n=$((n+1)); echo $n > "$T/count"
cat > "$T/out.$n"
printf '%s\n' "$@" > "$T/args.$n"
printf '%s' "${LESSKEY_CONTENT:-}" > "$T/keys.$n"
printf '%s' "${LESS_LINES:-}" > "$T/lines.$n"
printf 'LESSUTFCHARDEF=%s\nLESSANSIOSCCHARS=%s\nLESSANSIOSCALLOW=%s\n' \
    "$LESSUTFCHARDEF" "$LESSANSIOSCCHARS" "$LESSANSIOSCALLOW" > "$T/env.$n"
if [ -f "$T/level.$n" ]; then
    [ -n "$ZUP_LEVEL_DIR" ] || exit 7
    b=$(cat "$T/bottom.$n" 2>/dev/null || echo 39)
    echo "    $b" > "$ZUP_LEVEL_DIR/n" && mv "$ZUP_LEVEL_DIR/n" "$ZUP_LEVEL_DIR/$(cat "$T/level.$n")"
    [ -f "$T/nokill.$n" ] && exit 0
    kill -TERM $$
fi
exit 0
"#;

/// The fake less in the directory, and its path
pub fn fake_less(dir: &Path) -> String {
    executable(dir, "less", FAKE_LESS)
}

/// The arguments the fake less got the N-th time, in a line
pub fn less_args_of(dir: &Path, n: usize) -> String {
    read(dir, &format!("args.{n}"))
        .lines()
        .collect::<Vec<_>>()
        .join(" ")
}
