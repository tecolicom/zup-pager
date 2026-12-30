//! Tests of lire.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn input_dir() -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR")
        .map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
            PathBuf::from,
        )
        .join("data/column-input")
}

/// lire in the input directory of the conformance data, without the
/// settings of the user, the terminal and the pager
fn lire_with(
    args: &[&str],
    size: (usize, usize),
    env: &[(&str, &str)],
    input: Option<&[u8]>,
) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_lire"));
    cmd.args(args)
        .current_dir(input_dir())
        .env("ANSI_RS_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .env("COLUMNS", size.0.to_string())
        .env("LINES", size.1.to_string())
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
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = input {
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    child.wait_with_output().unwrap()
}

fn lire(args: &[&str], size: (usize, usize)) -> String {
    let mut a = vec!["--no-pager"];
    a.extend(args);
    let out = lire_with(&a, size, &[], None);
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
    assert_eq!(lire(&["--no-highlight", "en.txt"], (170, 24)), want);
}

#[test]
fn columns_by_width() {
    assert_eq!(panes(&lire(&["--no-auto-paginate", "en.txt"], (80, 40))), 1);
    assert_eq!(panes(&lire(&["en.txt"], (170, 40))), 2);
    assert_eq!(panes(&lire(&["-C3", "en.txt"], (170, 40))), 3);
    assert_eq!(panes(&lire(&["-4", "en.txt"], (170, 40))), 4);
    let out = lire(&["-G2x2", "en.txt"], (170, 40));
    assert_eq!(panes(&out), 2);
    // the height of a page is (LINES - 1) / 2
    let lines: Vec<String> = out.lines().map(strip).collect();
    assert!(lines[19].starts_with('┏'), "{:?}", &lines[17..21]);
    assert!(!lines[18].starts_with('┏'));
}

#[test]
fn auto_paginate() {
    let out = strip(&lire(&["-A", "en.txt"], (80, 40)));
    assert!(!out.contains(['┏', '━', '┃', '\x0c']));
    assert!(out.starts_with("# DESCRIPTION"));
    // not with two panes
    assert_eq!(panes(&lire(&["-A", "en.txt"], (170, 40))), 2);
}

#[test]
fn auto_paginate_by_default() {
    // one column: no pages, as -A
    let out = strip(&lire(&["en.txt"], (80, 40)));
    assert!(
        !out.contains(['┏', '━', '┃', '\x0c']),
        "{}",
        out.lines().next().unwrap()
    );
    assert!(out.starts_with("# DESCRIPTION"));
    assert_eq!(panes(&lire(&["en.txt"], (170, 40))), 2);
    // and pages again without it
    assert!(strip(&lire(&["--no-auto-paginate", "en.txt"], (80, 40))).starts_with('┏'));
}

#[test]
fn parallel() {
    let out = lire(&["en.txt", "yamanashi.txt"], (170, 40));
    let first = strip(out.lines().find(|l| l.contains('┏')).unwrap());
    assert!(first.starts_with("┏ 1 ━"), "{first}");
    assert_eq!(first.matches('┏').count(), 2);
}

#[test]
fn options_after_files() {
    assert_eq!(panes(&lire(&["en.txt", "-C3"], (170, 40))), 3);
    assert_eq!(
        lire(&["en.txt", "-C3"], (170, 40)),
        lire(&["-C3", "en.txt"], (170, 40))
    );
}

#[test]
fn ac_passthrough() {
    let out = strip(&lire(&["--ac", "--bs=box", "--", "en.txt"], (170, 40)));
    assert!(out.starts_with('┌'), "{}", out.lines().next().unwrap());
    let out = strip(&lire(&["--ac", "--cm=BORDER=R", "--", "en.txt"], (170, 40)));
    assert!(out.starts_with('┏'));
}

#[test]
fn no_ansicolumn_rc() {
    // the rc file of ansicolumn is not read: that of lire is
    let dir = std::env::temp_dir().join(format!("lire-acrc-{}", std::process::id()));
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
    let file = lire_with(&[&args[..], &["en.txt"]].concat(), (80, 40), &env, None);
    let stdin = lire_with(&args, (80, 40), &env, Some(b"a\nb\n"));
    std::fs::remove_dir_all(&dir).unwrap();
    for out in [file, stdin] {
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!text.is_empty());
        assert!(!text.contains("QQ"), "{text}");
    }
}

#[test]
fn lire_opts_and_rc() {
    let run = |args: &[&str], env: &[(&str, &str)]| {
        let mut a = vec!["--no-pager"];
        a.extend(args);
        strip(&String::from_utf8(lire_with(&a, (80, 40), env, None).stdout).unwrap())
    };
    // -A is the default: the options and the rc can turn it off
    let paged = |out: String| out.starts_with('┏');
    assert!(!paged(run(&["en.txt"], &[])));
    assert!(paged(run(
        &["en.txt"],
        &[("LIRE_OPTS", "--no-auto-paginate")]
    )));
    assert!(!paged(run(
        &["-A", "en.txt"],
        &[("LIRE_OPTS", "--no-auto-paginate")]
    )));
    let dir = std::env::temp_dir().join(format!("lire-rc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("lire")).unwrap();
    std::fs::write(
        dir.join("lire/lirerc"),
        "option default --no-auto-paginate\n",
    )
    .unwrap();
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
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unsupported() {
    for args in [
        &["--textconv", "en.txt"][..],
        &["--geometry", "en.txt"],
        &["-o", "x.pdf", "en.txt"],
        &["-T", "a4", "en.txt"],
    ] {
        let out = lire_with(args, (80, 24), &[], None);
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
    let out = lire_with(
        &["--no-pager", "--no-page-number"],
        (170, 40),
        &[],
        Some(&text),
    );
    assert_eq!(out.status.code(), Some(0));
    let from_stdin = String::from_utf8(out.stdout).unwrap();
    let from_file = lire(&["--no-page-number", "en.txt"], (170, 40));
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
    let dir = std::env::temp_dir().join(format!("lire-pager-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out");
    let pager = format!("--pager=cat >{}", out.display());
    let o = lire_with(&[&pager, "en.txt"], (170, 40), &[], None);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty());
    assert!(
        std::fs::read_to_string(&out)
            .unwrap()
            .contains("DESCRIPTION")
    );
    let env = dir.join("env");
    let pager = format!("--pager=env >{}", env.display());
    lire_with(&[&pager, "en.txt"], (170, 40), &[], None);
    let e = std::fs::read_to_string(&env).unwrap();
    assert!(e.lines().any(|l| l == "LESS=-R"), "{e}");
    assert!(e.lines().any(|l| l == "LESSANSIENDCHARS=mK"));
    lire_with(&[&pager, "en.txt"], (170, 40), &[("LESS", "-X")], None);
    assert!(
        std::fs::read_to_string(&env)
            .unwrap()
            .lines()
            .any(|l| l == "LESS=-X")
    );
    // -o writes the file instead of the pager
    let file = dir.join("o.txt");
    let o = lire_with(
        &["-o", file.to_str().unwrap(), "en.txt"],
        (170, 40),
        &[],
        None,
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        lire(&["en.txt"], (170, 40))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn interrupt_while_paging() {
    // ^C goes to the pager (less stops a search by it): lire waits for it
    let dir = std::env::temp_dir().join(format!("lire-int-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out");
    let started = dir.join("started");
    let mut child = Command::new(env!("CARGO_BIN_EXE_lire"))
        .arg(format!(
            "--pager=touch {}; sleep 1; cat >{}",
            started.display(),
            out.display()
        ))
        .arg("en.txt")
        .current_dir(input_dir())
        .env("ANSI_RS_NO_TTY", "1")
        .env("GETOPTEX_NO_USER_SETTINGS", "1")
        .stdin(Stdio::null())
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
    let kill = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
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
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What lire gives to less: a less in PATH which writes its arguments
/// and LESSKEY_CONTENT, and answers --version as less 716 (or an old
/// one without --align-shift and --align-record, with FAKE_LESS_OLD)
fn to_less(args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let dir = std::env::temp_dir().join(format!(
        "lire-less-{}-{}",
        std::process::id(),
        args.join("_").replace('/', "")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let less = dir.join("less");
    std::fs::write(
        &less,
        r#"#!/bin/sh
case "$*" in
*--version*)
    echo "less 716 (POSIX regular expressions)"
    if [ -n "${FAKE_LESS_OLD:-}" ]; then
        echo "There is no --align-shift option"
        echo "There is no --align-record option"
    fi
    exit 0 ;;
esac
printf '%s\n' "$*" > "$FAKE_LESS_OUT.args"
printf '%s' "${LESSKEY_CONTENT:-}" > "$FAKE_LESS_OUT.keys"
cat > /dev/null
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&less, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = dir.join("out");
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let mut e = vec![
        ("PATH", path.as_str()),
        ("FAKE_LESS_OUT", out.to_str().unwrap()),
    ];
    e.extend(env);
    let o = lire_with(args, (170, 24), &e, None);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let read =
        |ext: &str| std::fs::read_to_string(format!("{}.{ext}", out.display())).unwrap_or_default();
    let got = (read("args").trim_end().to_string(), read("keys"));
    std::fs::remove_dir_all(&dir).unwrap();
    got
}

// the keys and the options of less, as nup (App::optex::up) gives them
const PAGE_KEYS: &str = r"j forw-screen;k back-screen;\kd forw-screen;\ku back-screen;d forw-screen;u back-screen;^D forw-screen;^U back-screen;\r forw-screen;\n forw-screen;J goto-end;K goto-line";
const LATERAL_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;g no-scroll;G noaction 2L;< no-scroll;> noaction 2L;\  noaction 2\e);f noaction 2\e);b noaction 2\e(;j noaction 2\e);k noaction 2\e(;\kd noaction 2\e);\ku noaction 2\e(;d noaction 2\e);u noaction 2\e(;^D noaction 2\e);^U noaction 2\e(;\r noaction 2\e);\n noaction 2\e);J noaction 2L;K no-scroll";
const SIDE_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;< no-scroll;> end-scroll";
const OLD_LATERAL_KEYS: &str = r"h left-scroll;l right-limit-scroll;, left-scroll;. right-limit-scroll;\kl left-scroll;\kr right-limit-scroll;\e( left-scroll;\e) right-limit-scroll;H no-scroll;L end-scroll;g no-scroll;G end-scroll;< no-scroll;> end-scroll;\  noaction \e)\e);f noaction \e)\e);b noaction \e(\e(;j noaction \e)\e);k noaction \e(\e(;\kd noaction \e)\e);\ku noaction \e(\e(;d noaction \e)\e);u noaction \e(\e(;^D noaction \e)\e);^U noaction \e(\e(;\r noaction \e)\e);\n noaction \e)\e);J end-scroll;K no-scroll";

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
        to(&["-L", "en.txt", "yamanashi.txt"], &[]),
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
    // no pages: no keys
    assert_eq!(
        to(&["-F", "en.txt"], &[]),
        ("--file-size".into(), String::new())
    );
    assert_eq!(
        to(&["en.txt", "yamanashi.txt"], &[]),
        ("--file-size".into(), String::new())
    );
    // the keys of the user come first
    assert_eq!(
        to(&["en.txt"], &[("LESSKEY_CONTENT", "x y")]).1,
        format!("x y\n#command\n{PAGE_KEYS}")
    );
    // LIRE_LESSKEY: the keys of -L, and no keys of the pages
    assert_eq!(
        to(&["en.txt"], &[("LIRE_LESSKEY", "z")]),
        ("--file-size --align-record=-1".into(), String::new())
    );
    assert_eq!(to(&["-L", "en.txt"], &[("LIRE_LESSKEY", "z")]).1, "z");
    // --align-record of the user is kept
    assert_eq!(
        to(&["en.txt"], &[("LESS", "--align-record=2")]).0,
        "--file-size"
    );
    assert_eq!(
        to(&["en.txt"], &[("LIRE_PAGER", "less -X")]).0,
        "-X --align-record=-1"
    );
}

#[test]
fn exec_command() {
    let out = lire(&["-e", "printf", "a\\nb\\n"], (80, 24));
    let text = strip(&out);
    assert!(text.contains('a') && text.contains('b'), "{text}");
    assert!(!text.contains("\\n"), "{text}");
}

#[test]
fn no_exec_without_e() {
    let out = lire_with(&["--no-pager", "ls"], (80, 24), &[], None);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("lire: ls:"), "{err}");
    assert!(!err.contains("not supported"), "{err}");
}

#[test]
fn exec_failure() {
    let out = lire_with(
        &["--no-pager", "-e", "no-such-command"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("lire: no-such-command:"));
    let out = lire_with(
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
    assert!(strip(&lire(&["-e", "cat", md], (170, 40))).contains("**bold**"));
    assert!(!strip(&lire(&["--markdown", "-e", "cat", md], (170, 40))).contains("**bold**"));
}

#[test]
fn exec_arguments_as_they_are() {
    // the arguments of the command are not the options of lire, nor
    // expanded by its rc file
    let out = lire_with(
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
    let out = lire_with(
        &["-s", "cat", "-e", "echo", "--ac", "--invalid"],
        (80, 24),
        &[],
        None,
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "--ac --invalid\n");
    let home = std::env::temp_dir().join(format!("lire-exec-rc-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/lire")).unwrap();
    std::fs::write(home.join(".config/lire/lirerc"), "option --xx --yy\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lire"))
        .args(["-s", "cat", "-e", "echo", "--xx"])
        .env("HOME", &home)
        .env_remove("GETOPTEX_NO_USER_SETTINGS")
        .env_remove("LIRE_OPTS")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "--xx\n");
}

#[test]
fn exec_reads_the_input() {
    let out = lire_with(&["-s", "cat", "-e", "cat"], (80, 24), &[], Some(b"foo\n"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "foo\n");
}

#[test]
fn exec_is_one_document() {
    // the arguments of the command are not files side by side
    let dry = |args: &[&str]| {
        let out = lire_with(args, (170, 40), &[], None);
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
        let out = lire_with(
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
    let out = lire_with(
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
    let out = lire_with(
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
    let red = lire(&["-e", "sh", "-c", "echo errline >&2"], (80, 24));
    let blue = lire(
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
    let text = lire(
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
    let out = lire_with(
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
    let out = lire_with(&a, (170, 40), &[], Some(b""));
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn stream_same_as_file() {
    let text: String = (1..=1000).map(|i| format!("{i}\n")).collect();
    let file = std::env::temp_dir().join(format!("lire-stream-{}.txt", std::process::id()));
    std::fs::write(&file, &text).unwrap();
    let from_file = lire(&["--no-page-number", file.to_str().unwrap()], (170, 40));
    // the input goes on after the first second: it is streamed
    let cat = format!("cat {}; sleep 1.5", file.display());
    let out = lire_with(
        &["--no-pager", "--no-page-number", "-e", "sh", "-c", &cat],
        (170, 40),
        &[],
        None,
    );
    std::fs::remove_file(&file).unwrap();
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
        let mark = std::env::temp_dir().join(format!("lire-ran-{}-{n}", std::process::id()));
        let start = std::time::Instant::now();
        let cmd = format!("touch {}; sleep 60", mark.display());
        let mut args = opts.to_vec();
        args.extend(["-e", "sh", "-c", &cmd]);
        let out = lire_with(&args, (170, 40), &[], None);
        let ran = mark.exists();
        let _ = std::fs::remove_file(&mark);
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
    let out = lire_with(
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
    let out = lire_with(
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

/// The lines a less in PATH gets from lire -e with a pause in the
/// output, with the pager given
fn to_less_stream(pager: &str) -> usize {
    let dir = std::env::temp_dir().join(format!(
        "lire-less-stream-{}-{}",
        std::process::id(),
        pager.replace(' ', "_")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let less = dir.join("less");
    std::fs::write(
        &less,
        "#!/bin/sh\ncase \"$*\" in *--version*) echo 'less 716'; exit 0 ;; esac\ncat > \"$FAKE_LESS_OUT\"\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&less, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = dir.join("out");
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_LESS_OUT", out.to_str().unwrap()),
        ("LIRE_PAGER", pager),
    ];
    let o = lire_with(
        &["-C2", "-P8", "-e", "sh", "-c", "seq 3; sleep 2; seq 4 5"],
        (80, 24),
        &env,
        None,
    );
    assert_eq!(o.status.code(), Some(0));
    let n = std::fs::read_to_string(&out).unwrap().lines().count();
    std::fs::remove_dir_all(&dir).unwrap();
    n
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

/// The arguments a less in PATH gets from lire, and the lines given to
/// it, with the standard input
fn less_args(args: &[&str], stdin: Option<&[u8]>) -> (String, String) {
    let dir = std::env::temp_dir().join(format!(
        "lire-less-args-{}-{}",
        std::process::id(),
        args.join("_").replace(['/', ' ', ';'], "_")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let less = dir.join("less");
    std::fs::write(
        &less,
        "#!/bin/sh\ncase \"$*\" in *--version*) echo 'less 716'; exit 0 ;; esac\necho \"$*\" > \"$FAKE_LESS_ARGS\"\ncat > \"$FAKE_LESS_OUT\"\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&less, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (a, out) = (dir.join("args"), dir.join("out"));
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let env = [
        ("PATH", path.as_str()),
        ("FAKE_LESS_ARGS", a.to_str().unwrap()),
        ("FAKE_LESS_OUT", out.to_str().unwrap()),
    ];
    let o = lire_with(args, (170, 40), &env, stdin);
    assert_eq!(o.status.code(), Some(0));
    let got = (
        std::fs::read_to_string(&a).unwrap().trim().to_string(),
        std::fs::read_to_string(&out).unwrap(),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    got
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
        let out = lire_with(args, (170, 40), &[], None);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    assert!(dry(&["-n", "a.txt"]).starts_with("ac2 "));
    for s in ["cat", "filter", "raw"] {
        assert_eq!(dry(&["-n", "-s", s, "a.txt"]), "", "{s}");
    }
    assert_eq!(dry(&["-n", "-s", "pager", "a.txt"]), "less\n");
    assert_eq!(dry(&["-n", "-p", "--pager=more", "a.txt"]), "more\n");
    assert_eq!(dry(&["-n", "-s", "pager", "--no-pager", "a.txt"]), "");
}
