//! Markdown in lire: the files told by their names, formatted as mdee
//! does, and laid out in the panes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn data(dir: &str, name: &str) -> String {
    std::env::var_os("ANSI_CONFORMANCE_DIR")
        .map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
            PathBuf::from,
        )
        .join("data")
        .join(dir)
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

fn md(name: &str) -> String {
    data("mdee-input", name)
}

fn txt(name: &str) -> String {
    data("column-input", name)
}

/// lire without the settings of the user, the terminal and the pager
fn run(args: &[&str], input: Option<&[u8]>) -> Output {
    run_with(args, input, &[])
}

fn run_with(args: &[&str], input: Option<&[u8]>, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lire"));
    cmd.args(args)
        .env("ANSI_RS_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("COLUMNS", "170")
        .env("LINES", "40")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
            || ["COLORTERM", "TERM_BGCOLOR", "NO_COLOR"].contains(&k.as_str())
        {
            cmd.env_remove(k);
        }
    }
    cmd.envs(env.iter().copied());
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = input {
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    child.wait_with_output().unwrap()
}

/// The text without the ANSI sequences (CSI and OSC)
fn uncolor(s: &[u8]) -> String {
    let s = String::from_utf8_lossy(s);
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {},
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next() == Some('\\')) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn ok(out: &Output) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    uncolor(&out.stdout)
}

fn width(s: &str) -> usize {
    ansi_text::display_width(s, ansi_text::Ambiguous::Narrow, None)
}

const BOLD: &str = "**bold**";

#[test]
fn markdown_by_extension() {
    let f = md("test.md");
    assert!(!ok(&run(&["--no-pager", "-w", "170", &f], None)).contains(BOLD));
    assert!(ok(&run(&["--no-pager", "--level=0", &f], None)).contains(BOLD));
    let text = ok(&run(&["--no-pager", "--level=1", &f], None));
    assert!(text.contains(BOLD));
}

#[test]
fn no_markdown() {
    let f = md("test.md");
    assert!(ok(&run(&["--no-pager", "--no-markdown", &f], None)).contains(BOLD));
    let input = std::fs::read(&f).unwrap();
    assert!(!ok(&run(&["--no-pager", "--markdown"], Some(&input))).contains(BOLD));
}

#[test]
fn stdin_is_text() {
    let input = std::fs::read(md("test.md")).unwrap();
    assert!(ok(&run(&["--no-pager"], Some(&input))).contains(BOLD));
}

#[test]
fn mixed_files() {
    let text = ok(&run(
        &[
            "--no-pager",
            "-V",
            "-w",
            "170",
            &md("test.md"),
            &txt("en.txt"),
        ],
        None,
    ));
    assert!(!text.contains(BOLD), "{text}");
    assert!(text.contains("**ansicolumn**"), "{text}");
}

#[test]
fn missing_markdown_file() {
    let out = run(&["--no-pager", "none.md", &md("test.md")], None);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("lire: none.md:"));
    assert!(uncolor(&out.stdout).contains("Normal text with bold"));
}

#[test]
fn narrow_markdown() {
    let text = ok(&run(&["--no-pager", "-w", "10", &md("test.md")], None));
    for line in text.lines() {
        assert!(width(line) <= 10, "{line:?}");
    }
}

#[test]
fn nup_style_panes() {
    let text = ok(&run(&["--no-pager", "-w", "170", &md("test.md")], None));
    assert!(
        text.lines().next().unwrap().matches('┏').count() == 2,
        "{text}"
    );
    for line in text.lines() {
        assert!(width(line) <= 170, "{line:?}");
    }
}

#[test]
fn cat_and_filter() {
    let f = md("test.md");
    let text = ok(&run(&["--style=cat", "-w", "80", &f], None));
    assert!(!text.contains('┏'));
    for line in text.lines() {
        assert!(width(line) <= 80, "{line:?}");
    }
    let text = ok(&run(&["--style=filter", "-w", "80", &f], None));
    assert!(text.lines().any(|l| width(l) > 80));
    assert!(!text.contains(BOLD));
    // the source, as mdee2 gave it
    let out = run(&["--style=filter", "--level=0", &f], None);
    assert_eq!(out.stdout, std::fs::read(&f).unwrap());
    // the marks of emphasis are hidden; those in code stay
    let text = ok(&run(&["--style=filter", "-w", "60", &f], None));
    assert!(text.contains("Normal text with bold and italic and strikethrough."));
    assert!(text.contains("inline code with **not bold**"), "{text}");
}

#[test]
fn bad_values() {
    for args in [&["--level=5"][..], &["--style=x"], &["--mode=x"]] {
        let out = run(args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn mdee_options() {
    let f = md("test.md");
    let cat = |opts: &[&str]| {
        let mut a = vec!["--style=cat", "-w", "60"];
        a.extend(opts);
        a.push(&f);
        let out = run(&a, None);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{opts:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(cat(&[]).contains('│'));
    assert!(!uncolor(cat(&["--no-table"]).as_bytes()).contains('│'));
    assert!(!uncolor(cat(&["--ts=simple"]).as_bytes()).contains('│'));
    assert!(
        uncolor(cat(&["--no-fold"]).as_bytes())
            .lines()
            .any(|l| width(l) > 60)
    );
    // the lines of a paragraph are not joined
    let joined = uncolor(cat(&[]).as_bytes());
    let kept = uncolor(cat(&["--no-refill"]).as_bytes());
    assert!(kept.lines().count() > joined.lines().count());
    assert_eq!(kept, uncolor(cat(&["--refill=none"]).as_bytes()));
    let h1 = |out: String| out.lines().next().unwrap().to_string();
    assert!(
        h1(cat(&["--cm=h1=R"])).contains("\x1b[31m"),
        "{:?}",
        h1(cat(&["--cm=h1=R"]))
    );
    assert_ne!(h1(cat(&["-m", "dark"])), h1(cat(&["-m", "light"])));
    assert_ne!(h1(cat(&["-B", "Red"])), h1(cat(&[])));
    assert!(uncolor(cat(&["--show", "bold=0"]).as_bytes()).contains(BOLD));
    cat(&[
        "--keep=table=none",
        "--hm",
        "--fold-width=40",
        "--runin=2",
        "--boundary=space",
        "-r",
        "--trim",
        "--rule",
    ]);
    // narrower than -w (a line may run out by a punctuation, as in mdee)
    assert!(cat(&["--fold-width=40"]).lines().count() > cat(&[]).lines().count());
    // the colors of the border are for the panes
    let out = run(&["--no-pager", "-w", "170", "--cm=BORDER=R", &f], None);
    assert!(String::from_utf8_lossy(&out.stdout).contains("\x1b[31m┏"));
}

#[test]
fn bad_mdee_values() {
    for args in [
        &["--boundary=x"][..],
        &["--refill=x"],
        &["--ts=x"],
        &["--keep=x=y"],
        &["--hm=bold"],
        &["--show", "nothing=0"],
    ] {
        let mut a = args.to_vec();
        a.push("x.md");
        let out = run(&a, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn unsupported_mdee_options() {
    for args in [
        &["-t", "x"][..],
        &["--theme=x"],
        &["--config", "h1=R"],
        &["--adjust", "x=1"],
        &["--cat-v"],
        &["-x"],
        &["--expand"],
        &["--image=mermaid"],
        &["--bundle"],
        &["--upgrade"],
        &["--docker"],
        &["--docker-image=x"],
        &["--nup"],
    ] {
        let mut a = args.to_vec();
        a.push("x.md");
        let out = run(&a, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("not supported"),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn heading_markup_takes_no_file() {
    // --hm alone is on, and the file after it is a file
    let f = md("test.md");
    let out = run(&["--style=cat", "--hm", &f], None);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(uncolor(&out.stdout).contains("Heading 1"));
    let out = run(&["--style=cat", "--hm=0", &f], None);
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn style_pager_without_pager() {
    // an empty --pager is no pager: the text is printed
    let f = md("test.md");
    for args in [
        &["-s", "pager", "--pager=", &f][..],
        &["-s", "pager", "--no-pager", &f],
    ] {
        let out = run(args, None);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        assert!(uncolor(&out.stdout).contains("Heading 1"), "{args:?}");
    }
}

/// A file of its own, removed at the end
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str, text: &str) -> TempFile {
        let dir = std::env::temp_dir().join(format!("lire-md-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        TempFile(path)
    }
    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[test]
fn level0_and_text_as_nup() {
    // level 0, and plain text with Markdown, are laid out as nup does:
    // the run-in of Markdown and its marks of tables are not for them
    let text = "abcdefghijklmnop qrstuvwxyz\n123\x1f456\n";
    let md_file = TempFile::new("a.md", text);
    let txt_file = TempFile::new("a.txt", text);
    let opts = ["--no-pager", "--no-highlight", "-F", "-w", "20"];
    let out = |args: &[&str]| {
        let mut a = opts.to_vec();
        a.extend(args);
        let o = run(&a, None);
        assert_eq!(o.status.code(), Some(0), "{args:?}");
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let plain = out(&[txt_file.path()]);
    assert_eq!(
        out(&["--level=0", md_file.path()]).replace("a.md", "a.txt"),
        plain
    );
    // the text beside Markdown: its line with US is not divided
    let mixed = out(&[&md("test.md"), txt_file.path()]);
    assert!(mixed.contains("123\x1f456"), "{mixed:?}");
}

/// A skylighting which colors bash in 33, and keeps its arguments
const FAKE_SKYLIGHTING: &str = r#"#!/bin/sh
printf '%s\n' "$@" >> "$(dirname "$0")/args"
for a; do last=$a; done
[ "$last" = bash ] || exit 1
while IFS= read -r l; do printf '\033[33m%s\033[0m\n' "$l"; done
"#;

// the code of a fence by the other names of its language, and in the
// style of --highlight=NAME:STYLE
#[test]
fn fence_by_other_name_and_style() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("lire-sky-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sky = dir.join("skylighting");
    std::fs::write(&sky, FAKE_SKYLIGHTING).unwrap();
    std::fs::set_permissions(&sky, std::fs::Permissions::from_mode(0o755)).unwrap();
    let f = dir.join("a.md");
    std::fs::write(&f, "```sh\necho hi\n```\n").unwrap();
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let out = run_with(
        &[
            "--highlight=pandoc:breezedark",
            "--no-pager",
            f.to_str().unwrap(),
        ],
        None,
        &[("PATH", &path)],
    );
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let args = std::fs::read_to_string(dir.join("args")).unwrap_or_default();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(text.contains("\x1b[33mecho hi"), "{text:?}");
    assert!(args.contains("-S\nbreezedark\n"), "{args}");
}
