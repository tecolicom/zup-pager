//! The stage of formatting changed by the keys of less: a fake less
//! which does what the keys do.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn data(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../conformance/data/mdee-input")
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

/// A directory of its own for a test, removed at the end
struct Temp(PathBuf);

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

fn temp(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("lire-level-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    Temp(dir)
}

/// A fake less in the directory: it answers --version, keeps what it is
/// given in out.N, args.N and keys.N, and, when level.N says a level,
/// does what the key of the level does: it writes the lines to the
/// bottom of the screen (bottom.N, or 39) in $LIRE_LEVEL_DIR/LEVEL, and
/// ends by SIGTERM
const FAKE_LESS: &str = r#"#!/bin/sh
for a; do case $a in --version) echo "less 716"; exit 0;; esac; done
T=$(dirname "$0")
n=$(cat "$T/count" 2>/dev/null || echo 0); n=$((n+1)); echo $n > "$T/count"
cat > "$T/out.$n"
printf '%s\n' "$@" > "$T/args.$n"
printf '%s' "$LESSKEY_CONTENT" > "$T/keys.$n"
if [ -f "$T/level.$n" ]; then
    [ -n "$LIRE_LEVEL_DIR" ] || exit 7
    b=$(cat "$T/bottom.$n" 2>/dev/null || echo 39)
    echo "    $b" > "$LIRE_LEVEL_DIR/$(cat "$T/level.$n")"
    [ -f "$T/nokill.$n" ] && exit 0
    kill -TERM $$
fi
exit 0
"#;

fn fake_less(dir: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let less = dir.join("less");
    fs::write(&less, FAKE_LESS).unwrap();
    fs::set_permissions(&less, fs::Permissions::from_mode(0o755)).unwrap();
    less.to_str().unwrap().to_string()
}

fn run(args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lire"));
    for (k, _) in std::env::vars() {
        if [
            "LIRE",
            "NUP",
            "LESS",
            "ANSICOLOR",
            "TMUX",
            "STY",
            "INSIDE_EMACS",
        ]
        .iter()
        .any(|p| k.starts_with(p))
            || k == "GETOPTEX_NO_USER_SETTINGS"
            || k == "TERM_BGCOLOR"
        {
            cmd.env_remove(&k);
        }
    }
    cmd.env("ANSI_RS_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("HOME", std::env::temp_dir())
        .env("COLUMNS", "170")
        .env("LINES", "40")
        .envs(env.iter().copied())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    if let Some(s) = stdin {
        input.write_all(s.as_bytes()).unwrap();
    }
    drop(input);
    child.wait_with_output().unwrap()
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_default()
}

fn uncolor(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('\x1b') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = if let Some(osc) = after.strip_prefix(']') {
            1 + osc.find("\x1b\\").map_or(osc.len(), |i| i + 2)
        } else {
            after
                .find(|c: char| c.is_ascii_alphabetic())
                .map_or(after.len(), |i| i + 1)
        };
        rest = &after[end..];
    }
    out + rest
}

/// The line of +Ng or +GNg in the arguments of less
fn goto(args: &str) -> Option<usize> {
    args.lines().find_map(|a| {
        let n = a.strip_prefix('+')?.strip_suffix('g')?;
        n.strip_prefix('G').unwrap_or(n).parse().ok()
    })
}

#[test]
fn level_key_rerenders() {
    let dir = temp("rerender");
    let less = fake_less(&dir);
    fs::write(dir.join("level.1"), "1").unwrap();
    let f = data("test.md");
    let out = run(&["--pager", &less, &f], None, &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(read(&dir, "count").trim(), "2");
    // the first at level 2, the second at level 1
    assert!(!uncolor(&read(&dir, "out.1")).contains("**bold**"));
    assert!(uncolor(&read(&dir, "out.2")).contains("**bold**"));
    // no mark of the source lines is left for less, and the marks do
    // not change the layout: the same as without them, in a file
    for n in ["out.1", "out.2"] {
        assert!(!read(&dir, n).contains("\x1b]2675;"), "{n}");
    }
    for (n, level) in [("out.1", "2"), ("out.2", "1")] {
        let file = dir.join(format!("file.{level}"));
        let out = run(
            &["--level", level, "-o", file.to_str().unwrap(), &f],
            None,
            &[],
        );
        assert_eq!(out.status.code(), Some(0));
        assert!(read(&dir, n) == read(&dir, &format!("file.{level}")), "{n}");
    }
    // the second goes back to where the first was, not to the start
    assert!(
        goto(&read(&dir, "args.2")).is_some(),
        "{}",
        read(&dir, "args.2")
    );
    // Markdown from the standard input, kept for the second
    let dir = temp("stdin");
    let less = fake_less(&dir);
    fs::write(dir.join("level.1"), "0").unwrap();
    let text = fs::read_to_string(&f).unwrap();
    let out = run(&["--pager", &less, "--markdown"], Some(&text), &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(uncolor(&read(&dir, "out.2")).contains("**bold**"));
}

#[test]
fn level_position_round_trip() {
    // the screen at the top of the second page: the lines to its bottom
    // are 78 (pages of 39 lines); at level 1 the page shown has what
    // the first lines of that page have
    let dir = temp("position");
    let less = fake_less(&dir);
    fs::write(dir.join("level.1"), "1").unwrap();
    fs::write(dir.join("bottom.1"), "78").unwrap();
    let f = data("test.md");
    let out = run(&["--pager", &less, &f], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    let first: Vec<String> = uncolor(&read(&dir, "out.1"))
        .lines()
        .map(String::from)
        .collect();
    let second: Vec<String> = uncolor(&read(&dir, "out.2"))
        .lines()
        .map(String::from)
        .collect();
    let args = read(&dir, "args.2");
    let n = goto(&args).unwrap_or_else(|| panic!("{args}"));
    let arg = format!("+{n}g");
    assert!(n > 1, "{arg}");
    assert_eq!((n - 1) % 39, 0, "the top of a page: {arg}");
    // a word of the first heading on the second page of level 2 is on
    // the page of level 1, or on the page before it at most
    let heading = first[39..78]
        .iter()
        .flat_map(|l| l.split('┃'))
        .map(str::trim)
        .find(|t| t.starts_with('#') || t.chars().next().is_some_and(char::is_alphabetic))
        .unwrap()
        .to_string();
    let word = heading
        .split_whitespace()
        .find(|w| w.chars().all(char::is_alphanumeric) && w.len() > 2)
        .unwrap_or(&heading)
        .to_string();
    let page = second[(n - 1).saturating_sub(39)..(n - 1 + 39).min(second.len())].join("\n");
    assert!(page.contains(&word), "{word:?} not near line {n}");
}

#[test]
fn level_keys_in_lesskey() {
    let dir = temp("keys");
    let less = fake_less(&dir);
    let f = data("test.md");
    let out = run(
        &["--pager", &less, &f],
        None,
        &[("LESSKEY_CONTENT", "#command\nX quit")],
    );
    assert_eq!(out.status.code(), Some(0));
    let keys = read(&dir, "keys.1");
    assert!(keys.starts_with("#command\nX quit"), "{keys}");
    for n in 0..=2 {
        assert!(keys.contains(&format!("\\e{n} noaction |")), "{n}: {keys}");
    }
    // the keys of the pages are there too
    assert!(keys.contains("j forw-screen"), "{keys}");
}

#[test]
fn no_level_keys_without_less() {
    let f = data("test.md");
    // another pager, a file, no pager: no keys and no marks
    let out = run(&["--pager=cat", &f], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("\x1b]2675;"));
    let dir = temp("nokeys");
    let file = dir.join("out.txt");
    let out = run(&["-o", file.to_str().unwrap(), &f], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(!read(&dir, "out.txt").is_empty());
    assert!(!read(&dir, "out.txt").contains("\x1b]2675;"));
    let out = run(&["--no-pager", &f], None, &[]);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("\x1b]2675;"));
    // plain text only: less without the keys of the levels
    let less = fake_less(&dir);
    let txt = dir.join("a.txt");
    fs::write(&txt, "a\nb\n").unwrap();
    let out = run(&["--pager", &less, txt.to_str().unwrap()], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        !read(&dir, "keys.1").contains("noaction |"),
        "{}",
        read(&dir, "keys.1")
    );
    assert_eq!(read(&dir, "count").trim(), "1");
}

/// The text given to less, and the file of -o, at a level: the same
fn same_as_file(dir: &Path, f: &str) {
    let less = fake_less(dir);
    fs::write(dir.join("level.1"), "1").unwrap();
    let out = run(&["--pager", &less, f], None, &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (n, level) in [("out.1", "2"), ("out.2", "1")] {
        let file = dir.join(format!("file.{level}"));
        run(
            &["--level", level, "-o", file.to_str().unwrap(), f],
            None,
            &[],
        );
        assert!(
            read(dir, n) == read(dir, &format!("file.{level}")),
            "{f} {n}"
        );
    }
}

#[test]
fn marks_keep_the_text() {
    // lines ending with CR LF, and an OSC like the marks in the text
    let dir = temp("crlf");
    let f = dir.join("crlf.md");
    fs::write(&f, "# Title\r\n\r\nsome text\r\nmore\r\n\r\n- item\r\n").unwrap();
    same_as_file(&dir, f.to_str().unwrap());
    let dir = temp("osc");
    let f = dir.join("osc.md");
    fs::write(
        &f,
        "# A\n\ntext \x1b]2675;0:3\x1b\\ and \x1b]2675;x\x07 b\n\nc \x1b]2675;\n\nd\n",
    )
    .unwrap();
    same_as_file(&dir, f.to_str().unwrap());
    assert!(read(&dir, "out.1").contains("\x1b]2675;0:3\x1b\\"));
}

#[test]
fn level_position_in_a_table() {
    // the screen in the middle of a long table goes back to the same
    // rows, not to the start of the table
    let dir = temp("table");
    let less = fake_less(&dir);
    let f = dir.join("table.md");
    let mut text = String::from("# T\n\n| row | text |\n|-----|------|\n");
    for i in 0..300 {
        text += &format!("| r{i:03} | x |\n");
    }
    fs::write(&f, text).unwrap();
    fs::write(dir.join("level.1"), "1").unwrap();
    // the screen of the fourth page
    fs::write(dir.join("bottom.1"), "156").unwrap();
    let out = run(&["--pager", &less, "-C1", f.to_str().unwrap()], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    let first: Vec<String> = uncolor(&read(&dir, "out.1"))
        .lines()
        .map(String::from)
        .collect();
    let second: Vec<String> = uncolor(&read(&dir, "out.2"))
        .lines()
        .map(String::from)
        .collect();
    let row = |l: &str| {
        l.find(" r")
            .and_then(|i| l[i + 2..i + 5].parse::<usize>().ok())
    };
    let shown = first[117..156].iter().find_map(|l| row(l)).unwrap();
    let n = goto(&read(&dir, "args.2")).unwrap();
    let page: Vec<usize> = second[n - 1..(n - 1 + 39).min(second.len())]
        .iter()
        .filter_map(|l| row(l))
        .collect();
    assert!(
        page.first().is_some_and(|&a| a <= shown) && page.last().is_some_and(|&b| b >= shown),
        "row {shown} not in the page at {n}: {page:?}"
    );
}

#[test]
fn level_position_not_in_pages() {
    // -F: the text is not in pages, though its 78 lines are two screens
    let dir = temp("nopage");
    let less = fake_less(&dir);
    let f = dir.join("p.md");
    let text: String = (1..=76).map(|i| format!("p{i}\n\n")).collect();
    fs::write(&f, text).unwrap();
    fs::write(dir.join("level.1"), "1").unwrap();
    fs::write(dir.join("bottom.1"), "60").unwrap();
    let out = run(&["--pager", &less, "-F", f.to_str().unwrap()], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    let first: Vec<String> = uncolor(&read(&dir, "out.1"))
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(first.len(), 78);
    let second: Vec<String> = uncolor(&read(&dir, "out.2"))
        .lines()
        .map(String::from)
        .collect();
    let n = goto(&read(&dir, "args.2")).unwrap();
    let word = |l: &str| {
        l.split_whitespace()
            .find(|w| w.starts_with('p'))
            .map(String::from)
    };
    let top = first[21..].iter().find_map(|l| word(l)).unwrap();
    assert_eq!(
        second[n - 1..].iter().find_map(|l| word(l)),
        Some(top.clone()),
        "{top} at {n}"
    );
}

#[test]
fn no_level_keys_lateral() {
    // -L: the place sideways is not known
    let dir = temp("lateral");
    let less = fake_less(&dir);
    let out = run(&["--pager", &less, "-L", &data("test.md")], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(read(&dir, "count").trim() == "1");
    assert!(
        !read(&dir, "keys.1").contains("noaction |"),
        "{}",
        read(&dir, "keys.1")
    );
}

#[test]
fn level_only_when_less_is_ended() {
    // the count of a key is left, but less ends by q: no drawing again
    let dir = temp("nokill");
    let less = fake_less(&dir);
    fs::write(dir.join("level.1"), "1").unwrap();
    fs::write(dir.join("nokill.1"), "").unwrap();
    let out = run(&["--pager", &less, &data("test.md")], None, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(read(&dir, "count").trim(), "1");
}

#[test]
fn level_keys_for_sh() {
    // the command of a key is run by sh, whatever SHELL is, and SHELL
    // is not changed for less
    let dir = temp("sh");
    let less = fake_less(&dir);
    let out = run(
        &["--pager", &less, &data("test.md")],
        None,
        &[("SHELL", "/bin/zsh")],
    );
    assert_eq!(out.status.code(), Some(0));
    let keys = read(&dir, "keys.1");
    assert!(keys.contains("|\\^exec /bin/sh -c '"), "{keys}");
    // a count is given a name only when it is all written
    assert!(keys.contains("mv "), "{keys}");
}

/// lire with the real less in a pseudo terminal: the keys typed, and
/// the screen and the status
#[cfg(target_os = "macos")]
fn real_less(file: &str, keys: &[&str]) -> Option<(String, Option<i32>)> {
    if !Path::new("/usr/bin/script").exists()
        || Command::new("less").arg("--version").output().is_err()
    {
        return None;
    }
    let dir = temp(&format!("pty{}", keys.len()));
    let feed = keys
        .iter()
        .map(|k| format!("sleep 1; printf '{k}'"))
        .collect::<Vec<_>>()
        .join("; ");
    let script = format!(
        "({feed}; sleep 2) | script -q /dev/null sh -c '{} {}; echo $? > {}/status' > {}/screen 2>&1",
        env!("CARGO_BIN_EXE_lire"),
        file,
        dir.display(),
        dir.display()
    );
    let mut cmd = Command::new("sh");
    for (k, _) in std::env::vars() {
        if [
            "LIRE",
            "NUP",
            "LESS",
            "ANSICOLOR",
            "TMUX",
            "STY",
            "INSIDE_EMACS",
        ]
        .iter()
        .any(|p| k.starts_with(p))
        {
            cmd.env_remove(&k);
        }
    }
    // the terminal of script, which does not answer, is not asked: the
    // keys would be read meanwhile
    cmd.env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("HOME", std::env::temp_dir())
        .env("COLUMNS", "170")
        .env("LINES", "40")
        .env("LIRE_PROBE", "")
        .args(["-c", &script])
        .status()
        .ok()?;
    let status = read(&dir, "status").trim().parse().ok();
    Some((uncolor(&read(&dir, "screen")), status))
}

#[cfg(target_os = "macos")]
#[test]
fn level_keys_with_real_less() {
    let f = data("test.md");
    // a page down, ESC 1, and q: the same page at level 1
    let Some((screen, status)) = real_less(&f, &[" ", "\\0331", "q"]) else {
        return;
    };
    assert_eq!(status, Some(0), "{screen}");
    assert!(screen.contains("Escaped: *not"), "level 2 first");
    assert!(
        screen.contains("Escaped: \\**not"),
        "then level 1: {screen}"
    );
    // q alone: once
    let (screen, status) = real_less(&f, &["q"]).unwrap();
    assert_eq!(status, Some(0));
    assert!(!screen.contains("Escaped: \\**not"));
}

// the place in a text which is not highlighted is found again: without
// skylighting, and in a language it does not know
#[test]
fn level_position_in_a_text() {
    for (name, path) in [("a.txt", None), ("a.pl", Some("/usr/bin:/bin"))] {
        let dir = temp("text");
        let less = fake_less(&dir);
        let md = dir.join("a.md");
        fs::write(&md, "# a\n").unwrap();
        let f = dir.join(name);
        let text: String = (1..=300).map(|i| format!("t{i}\n")).collect();
        fs::write(&f, text).unwrap();
        fs::write(dir.join("level.1"), "1").unwrap();
        fs::write(dir.join("bottom.1"), "78").unwrap();
        let env: Vec<(&str, &str)> = path.iter().map(|p| ("PATH", *p)).collect();
        let out = run(
            &["--pager", &less, md.to_str().unwrap(), f.to_str().unwrap()],
            None,
            &env,
        );
        assert_eq!(out.status.code(), Some(0), "{name}");
        let args = read(&dir, "args.2");
        assert_eq!(goto(&args), Some(40), "{name}: {args}");
    }
}

/// A skylighting which colors bash in 33, and counts its calls
const COUNTING_SKYLIGHTING: &str = r#"#!/bin/sh
echo call >> "$(dirname "$0")/calls"
for a; do last=$a; done
[ "$last" = bash ] || exit 1
while IFS= read -r l; do printf '\033[33m%s\033[0m\n' "$l"; done
"#;

// the code is colored once, at the first level: not again at another
// level, nor for a block of the same code
#[test]
fn code_colored_once() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("colored-once");
    let less = fake_less(&dir);
    let sky = dir.join("skylighting");
    fs::write(&sky, COUNTING_SKYLIGHTING).unwrap();
    fs::set_permissions(&sky, fs::Permissions::from_mode(0o755)).unwrap();
    let md = dir.join("a.md");
    fs::write(
        &md,
        "```bash\necho a\n```\n\n```bash\necho b\n```\n\n```bash\necho a\n```\n",
    )
    .unwrap();
    fs::write(dir.join("level.1"), "1").unwrap();
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let out = run(
        &["--pager", &less, md.to_str().unwrap()],
        None,
        &[("PATH", &path)],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(read(&dir, "count").trim(), "2");
    for n in ["out.1", "out.2"] {
        assert_eq!(read(&dir, n).matches("\x1b[33m").count(), 3, "{n}");
    }
    assert_eq!(read(&dir, "calls").lines().count(), 2);
}

/// A skylighting which takes a second to color bash in 33
const SLOW_SKYLIGHTING: &str = r#"#!/bin/sh
sleep 1
for a; do last=$a; done
[ "$last" = bash ] || exit 1
while IFS= read -r l; do printf '\033[33m%s\033[0m\n' "$l"; done
"#;

// the blocks are colored at the same time, not one after another
#[test]
fn code_colored_together() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("colored-together");
    let sky = dir.join("skylighting");
    fs::write(&sky, SLOW_SKYLIGHTING).unwrap();
    fs::set_permissions(&sky, fs::Permissions::from_mode(0o755)).unwrap();
    let md = dir.join("a.md");
    let text: String = (1..=4)
        .map(|i| format!("```bash\necho {i}\n```\n\n"))
        .collect();
    fs::write(&md, text).unwrap();
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let start = std::time::Instant::now();
    let out = run(
        &["--no-pager", md.to_str().unwrap()],
        None,
        &[("PATH", &path)],
    );
    let took = start.elapsed();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .matches("\x1b[33m")
            .count(),
        4
    );
    assert!(took.as_secs_f64() < 3.0, "{took:?}");
}
