//! The images of Markdown in zup (--image): shown below a line which is
//! an image, in a terminal of the kitty protocol, to a new less.

mod common;

use common::{Temp, fake_less, file, read, zup};
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// A directory with t.md, which has an image of 640x400, and g.png
fn temp(name: &str) -> Temp {
    let dir = Temp::new(&format!("image-{name}"));
    image::RgbImage::from_fn(640, 400, |x, y| image::Rgb([x as u8, y as u8, 3]))
        .save(dir.join("g.png"))
        .unwrap();
    fs::write(dir.join("t.md"), "# T\n\ntext\n\n![a](g.png)\n\nend\n").unwrap();
    dir
}

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    run_without(args, env, &[])
}

/// zup in a terminal of 256 colors, which herdr runs (so that the
/// images are sent as data), with the variables, without those `remove`
fn run_without(args: &[&str], env: &[(&str, &str)], remove: &[&str]) -> Output {
    let mut cmd = zup();
    cmd.env("TERM", "xterm-256color")
        .env("HERDR_ENV", "1")
        .envs(env.iter().copied())
        .args(args);
    for r in remove {
        cmd.env_remove(r);
    }
    cmd.output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn has_image(s: &str) -> bool {
    s.contains("\x1b_Ga=T,U=1,") && s.contains('\u{10EEEE}')
}

#[test]
fn image_shown() {
    let d = temp("shown");
    let out = run(&["--no-pager", "--image", &file(&d, "t.md")], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(has_image(&stdout(&out)));
    // the style filter, as cat
    let out = run(&["--style=filter", "--image", &file(&d, "t.md")], &[]);
    assert!(has_image(&stdout(&out)));
}

#[test]
fn no_image_in_screen() {
    // the variables of the terminal outside are inherited, but screen
    // does not pass the images on
    let d = temp("screen");
    let sty = [("STY", "1.pts"), ("TERM_PROGRAM", "ghostty")];
    let out = run_without(&["--no-pager", &file(&d, "t.md")], &sty, &["HERDR_ENV"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(!stdout(&out).contains('\u{10EEEE}'));
    let out = run_without(
        &["--no-pager", &file(&d, "t.md")],
        &sty[1..],
        &["HERDR_ENV"],
    );
    assert!(stdout(&out).contains('\u{10EEEE}'));
}

#[test]
fn image_on_by_default() {
    // as mdee: the images are shown without --image, and --no-image
    // turns them off
    let d = temp("on");
    let default = run(&["--no-pager", &file(&d, "t.md")], &[]);
    assert!(has_image(&stdout(&default)));
    // the numbers of the images are by the process: not compared
    let given = run(&["--no-pager", "--image", &file(&d, "t.md")], &[]);
    assert!(has_image(&stdout(&given)));
    let without = run(&["--no-pager", "--no-image", &file(&d, "t.md")], &[]);
    assert!(!stdout(&without).contains('\u{10EEEE}'));
    let other = run(&["--no-pager", &file(&d, "t.md")], &[("HERDR_ENV", "")]);
    assert!(!stdout(&other).contains('\u{10EEEE}'));
}

#[test]
fn image_not_to_a_file() {
    let d = temp("file");
    let out = run(
        &["--image", "-o", &file(&d, "o.txt"), &file(&d, "t.md")],
        &[],
    );
    assert_eq!(out.status.code(), Some(0));
    let text = read(&d, "o.txt");
    assert!(text.contains("g.png") && !text.contains('\u{10EEEE}'));
}

#[test]
fn image_needs_terminal() {
    let d = temp("terminal");
    let t = file(&d, "t.md");
    let shown = |env: &[(&str, &str)]| {
        let mut e = vec![("HERDR_ENV", "")];
        e.extend_from_slice(env);
        has_image(&stdout(&run(&["--no-pager", "--image", &t], &e)))
    };
    assert!(!shown(&[]));
    assert!(shown(&[("TERM_PROGRAM", "ghostty")]));
    assert!(shown(&[("TERM", "xterm-kitty")]));
    assert!(shown(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("TERM_PROGRAM_VERSION", "3.7.3")
    ]));
    assert!(shown(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("TERM_PROGRAM_VERSION", "3.10.1")
    ]));
    assert!(!shown(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("TERM_PROGRAM_VERSION", "3.7.2")
    ]));
    assert!(!shown(&[("TERM_PROGRAM", "Apple_Terminal")]));
}

#[test]
fn image_needs_new_less() {
    for (version, want) in [("600", false), ("714", false), ("715", true), ("716", true)] {
        for paged in [true, false] {
            let d = temp(&format!("less{version}{paged}"));
            let less = fake_less(&d);
            let mut args = vec!["--pager", &less, "--image"];
            if !paged {
                args.push("-F");
            }
            let t = file(&d, "t.md");
            args.push(&t);
            let out = run(&args, &[("FAKE_VERSION", version)]);
            assert_eq!(out.status.code(), Some(0));
            assert_eq!(
                has_image(&read(&d, "out.1")),
                want,
                "less {version}, paged {paged}"
            );
        }
    }
    // a pager which is not less
    let d = temp("cat");
    let t = file(&d, "t.md");
    let out = run(&["--pager", "cat", "--image", &t], &[]);
    assert!(!has_image(&stdout(&out)));
}

#[test]
fn image_level0() {
    let d = temp("level0");
    let out = run(
        &["--no-pager", "--image", "--level=0", &file(&d, "t.md")],
        &[],
    );
    assert!(!stdout(&out).contains('\u{10EEEE}'));
    let out = run(
        &["--no-pager", "--image", "--level=1", &file(&d, "t.md")],
        &[],
    );
    assert!(has_image(&stdout(&out)));
}

#[test]
fn image_options() {
    let d = temp("options");
    let t = file(&d, "t.md");
    let code = |args: &[&str]| {
        let mut a = vec!["--no-pager"];
        a.extend_from_slice(args);
        a.push(&t);
        let out = run(&a, &[]);
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let (c, e) = code(&["--image=mermaid"]);
    assert_eq!(c, Some(2));
    assert!(e.contains("not supported"), "{e}");
    let (c, e) = code(&["--image=bmp"]);
    assert_eq!(c, Some(2));
    assert!(e.contains("--image: unknown type: bmp"), "{e}");
    for how in ["rows", "none"] {
        let (c, e) = code(&["--image", &format!("--image-inline={how}")]);
        assert_eq!(c, Some(2), "{how}");
        assert!(e.contains("not supported"), "{e}");
    }
    let (c, e) = code(&["--image", "--image-inline=all"]);
    assert_eq!(c, Some(2));
    assert!(
        e.contains("--image-inline: file, data, rows or none, not 'all'"),
        "{e}"
    );
    assert_eq!(code(&["--image", "--image-inline=data"]).0, Some(0));
    assert_eq!(code(&["--image", "--image-inline=file"]).0, Some(0));
    // the types given, and --no-image after --image
    let out = run(&["--no-pager", "--image=jpeg,gif", &t], &[]);
    assert!(!has_image(&stdout(&out)));
    let out = run(&["--no-pager", "--image=png", &t], &[]);
    assert!(has_image(&stdout(&out)));
    let out = run(&["--no-pager", "--image", "--no-image", &t], &[]);
    assert!(!has_image(&stdout(&out)));
}

#[test]
fn pager_env() {
    let d = temp("env");
    let less = fake_less(&d);
    let t = file(&d, "t.md");
    run(&["--pager", &less, "--image", &t], &[]);
    let env = read(&d, "env.1");
    assert!(
        env.contains("LESSUTFCHARDEF=E000-F8FF:p,F0000-FFFFD:p,100000-10FFFD:p,10EEEE:p\n"),
        "{env}"
    );
    assert!(env.contains("LESSANSIOSCCHARS=]_*\n"), "{env}");
    assert!(env.contains("LESSANSIOSCALLOW=8,0\n"), "{env}");
    // added to those of the user
    fs::remove_file(d.join("count")).unwrap();
    run(
        &["--pager", &less, "--image", &t],
        &[
            ("LESSUTFCHARDEF", "e000:w"),
            ("LESSANSIOSCCHARS", "]P"),
            ("LESSANSIOSCALLOW", "8,52"),
        ],
    );
    let env = read(&d, "env.1");
    assert!(env.contains("LESSUTFCHARDEF=e000:w,10EEEE:p\n"), "{env}");
    assert!(env.contains("LESSANSIOSCCHARS=]P_*\n"), "{env}");
    assert!(env.contains("LESSANSIOSCALLOW=8,52,0\n"), "{env}");
    // not with --no-image
    fs::remove_file(d.join("count")).unwrap();
    run(&["--pager", &less, "--no-image", &t], &[]);
    assert_eq!(
        read(&d, "env.1"),
        "LESSUTFCHARDEF=E000-F8FF:p,F0000-FFFFD:p,100000-10FFFD:p\nLESSANSIOSCCHARS=\nLESSANSIOSCALLOW=\n"
    );
}

#[test]
fn image_kept_in_a_pane() {
    let d = temp("pane");
    let text: String = (1..=12)
        .map(|i| format!("line {i}\n\n"))
        .collect::<String>()
        + "![a](g.png)\n\nend\n";
    fs::write(d.join("p.md"), text).unwrap();
    let out = run(
        &["--no-pager", "--image", "-C2", &file(&d, "p.md")],
        &[("COLUMNS", "100"), ("LINES", "30")],
    );
    let s = stdout(&out);
    assert!(has_image(&s));
    // the rows are all in the second pane: right of the middle
    for line in s.lines().filter(|l| l.contains('\u{10EEEE}')) {
        let left = &line[..line.find('\u{10EEEE}').unwrap()];
        let w = ansitext::display_width(
            &ansitext::strip_sequences(left),
            ansitext::Ambiguous::Narrow,
            None,
        );
        assert!(w >= 50, "{w}: {:?}", ansitext::strip_sequences(line));
    }
}

/// The empty lines of --inset are not of the room of an image
#[test]
fn image_kept_with_the_inset() {
    let d = temp("inset");
    image::RgbImage::new(200, 2000)
        .save(d.join("tall.png"))
        .unwrap();
    fs::write(d.join("i.md"), "a\n\n![a](tall.png)\n\nb\n").unwrap();
    let f = file(&d, "i.md");
    for (args, page) in [
        (vec![], 19),
        (vec!["--white-board"], 19),
        (vec!["--white-board", "--page=14"], 14),
        (vec!["--ac", "--inset=1,1,3,3", "--"], 19),
    ] {
        let mut a = vec!["--no-pager", "--image", "-C1", "--no-auto-paginate"];
        a.extend(&args);
        a.push(&f);
        let out = stdout(&run(&a, &[("COLUMNS", "100"), ("LINES", "20")]));
        let on = |c: &str| -> Vec<usize> {
            let at = out.lines().enumerate().filter(|(_, l)| l.contains(c));
            at.map(|(i, _)| i / page).collect()
        };
        let (line, rows) = (on("tall.png"), on("\u{10EEEE}"));
        assert!(!rows.is_empty(), "{args:?}");
        assert!(
            rows.iter().all(|p| *p == line[0]),
            "{args:?}: {line:?} {rows:?}"
        );
    }
}

#[test]
fn mixed_text_unchanged() {
    let d = temp("mixed");
    fs::write(
        d.join("a.txt"),
        "plain\ttext\x1fwith a unit separator\n".repeat(30),
    )
    .unwrap();
    fs::write(d.join("b.md"), "# B\n\ntext with no image\n").unwrap();
    let args = |image: bool| {
        let mut a = vec!["--no-pager".to_string()];
        if image {
            a.push("--image".into());
        }
        a.extend([file(&d, "a.txt"), file(&d, "b.md")]);
        a
    };
    let with = run(
        &args(true).iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
    );
    let without = run(
        &args(false).iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
    );
    assert_eq!(stdout(&with), stdout(&without));
}

#[test]
fn mixed_separators_no_image() {
    // a text with US, GS or RS is laid out as it is, and the images
    // are not shown
    for sep in ["\x1f", "\x1d", "\x1e"] {
        let d = temp("mixedsep");
        fs::write(d.join("a.txt"), format!("{sep}plain{sep}us\n").repeat(5)).unwrap();
        let args = |image: bool| {
            let mut a = vec!["--no-pager".to_string()];
            if image {
                a.push("--image".into());
            }
            a.extend([file(&d, "a.txt"), file(&d, "t.md")]);
            a
        };
        let with = run(
            &args(true).iter().map(String::as_str).collect::<Vec<_>>(),
            &[],
        );
        let without = run(
            &args(false).iter().map(String::as_str).collect::<Vec<_>>(),
            &[],
        );
        assert_eq!(stdout(&with), stdout(&without), "{sep:?}");
    }
}

#[test]
fn mixed_images_shown() {
    let d = temp("mixedshown");
    fs::write(d.join("a.txt"), "plain\n".repeat(5)).unwrap();
    let out = run(
        &[
            "--no-pager",
            "--image",
            &file(&d, "a.txt"),
            &file(&d, "t.md"),
        ],
        &[],
    );
    assert!(has_image(&stdout(&out)));
}

#[test]
fn level_switch_with_images() {
    let d = temp("level");
    let less = fake_less(&d);
    fs::write(d.join("level.1"), "1").unwrap();
    let out = run(&["--pager", &less, "--image", &file(&d, "t.md")], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(read(&d, "count").trim(), "2");
    for n in ["out.1", "out.2"] {
        let text = read(&d, n);
        assert!(has_image(&text), "{n}");
        assert!(!text.contains("\x1b]2675;"), "{n}");
    }
}

#[test]
fn image_from_stdin() {
    // the paths of the standard input start at the current directory
    let d = temp("stdin");
    let zup = |cwd: &Path| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_zup"));
        cmd.env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("GETOPTEX_NO_USER_SETTINGS", "1")
            .env("ANSITEXT_NO_TTY", "1")
            .env("HOME", std::env::temp_dir())
            .env("COLUMNS", "170")
            .env("LINES", "40")
            .env("HERDR_ENV", "1")
            .args(["--no-pager", "--markdown", "--image"])
            .current_dir(cwd)
            .stdin(fs::File::open(d.join("t.md")).unwrap())
            .stdout(Stdio::piped());
        String::from_utf8_lossy(&cmd.output().unwrap().stdout).into_owned()
    };
    assert!(has_image(&zup(&d)));
    assert!(!has_image(&zup(&std::env::temp_dir())));
}

#[test]
fn image_rows_not_folded() {
    // not folded, or folded wider than a pane: each row of the image is
    // one line of the pane
    let d = temp("nofold");
    for args in [["-C2", "--no-fold"], ["-C2", "--fold-width=150"]] {
        let mut a = vec!["--no-pager", "--image"];
        a.extend(args);
        let t = file(&d, "t.md");
        a.push(&t);
        let out = stdout(&run(&a, &[]));
        let declared: usize = out
            .split("r=")
            .nth(1)
            .and_then(|r| r.split([',', ';']).next())
            .and_then(|r| r.parse().ok())
            .unwrap_or_else(|| panic!("{args:?}: no image"));
        let lines = out.lines().filter(|l| l.contains('\u{10EEEE}')).count();
        assert_eq!(lines, declared, "{args:?}");
    }
}

#[test]
fn level_switch_keeps_the_image() {
    // the screen from the first row of the image, its line just above:
    // at the other level the screen is from that line
    let d = temp("keep");
    let mut text: String = (1..=60).map(|n| format!("p{n}\n\n")).collect();
    text.push_str("![a](g.png)\n\nafter\n");
    fs::write(d.join("k.md"), text).unwrap();
    let less = fake_less(&d);
    let k = file(&d, "k.md");
    let args = ["--pager", &less, "--image", "-C1", &k];
    let first = |out: &str, what: &str| {
        out.lines()
            .position(|l| l.contains(what))
            .unwrap_or_else(|| panic!("{what:?}"))
    };
    run(&args, &[]);
    let row = first(&read(&d, "out.1"), "\u{10EEEE}");
    fs::remove_file(d.join("count")).unwrap();
    fs::write(d.join("level.1"), "1").unwrap();
    fs::write(d.join("bottom.1"), (row + 39).to_string()).unwrap();
    run(&args, &[]);
    let n: usize = read(&d, "args.2")
        .lines()
        .find_map(|a| a.strip_prefix('+')?.strip_suffix('g')?.parse().ok())
        .unwrap_or_else(|| panic!("{}", read(&d, "args.2")));
    assert_eq!(n - 1, first(&read(&d, "out.2"), "g.png"));
}

#[test]
fn long_image_line_in_a_pane() {
    // a line of an image folded in a pane: the rows are in the same pane
    let d = temp("longline");
    image::RgbImage::from_fn(120, 320, |x, y| image::Rgb([x as u8, y as u8, 3]))
        .save(d.join("tall.png"))
        .unwrap();
    fs::write(
        d.join("l.md"),
        format!("![{}](tall.png)\n", "a".repeat(100)),
    )
    .unwrap();
    let out = stdout(&run(
        &["--no-pager", "--image", "-C2", &file(&d, "l.md")],
        &[("COLUMNS", "60"), ("LINES", "9")],
    ));
    // in the left pane, or the right, of the line
    let at = |l: &str| {
        let (left, right) = l.split_once("┃┃").unwrap_or((l, ""));
        (left.contains('\u{10EEEE}') || right.contains('\u{10EEEE}'))
            .then(|| left.contains('\u{10EEEE}'))
    };
    let sides: Vec<bool> = out.lines().filter_map(at).collect();
    assert!(!sides.is_empty(), "{out}");
    assert!(sides.iter().all(|&s| s == sides[0]), "{out}");
}

/// The rows declared by the APC of the first image, and its columns
fn declared(out: &str) -> Option<(usize, usize)> {
    let head = out.split("\x1b_G").nth(1)?.split(';').next()?;
    let get = |k: &str| {
        head.split(',')
            .find_map(|kv| kv.strip_prefix(k)?.parse().ok())
    };
    Some((get("r=")?, get("c=")?))
}

#[test]
fn rows_whole_through_the_pager() {
    // the rows, marked and laid out, are whole at both levels
    let d = temp("whole");
    let less = fake_less(&d);
    for c in ["-C1", "-C2"] {
        let _ = fs::remove_file(d.join("count"));
        fs::write(d.join("level.1"), "1").unwrap();
        run(&["--pager", &less, "--image", c, &file(&d, "t.md")], &[]);
        for n in ["out.1", "out.2"] {
            let out = read(&d, n);
            let (r, cols) = declared(&out).unwrap_or_else(|| panic!("{c} {n}: no image"));
            let rows: Vec<&str> = out.lines().filter(|l| l.contains('\u{10EEEE}')).collect();
            assert_eq!(rows.len(), r, "{c} {n}");
            for row in rows {
                assert_eq!(row.matches('\u{10EEEE}').count(), cols, "{c} {n}");
            }
        }
    }
}

fn unbase64(s: &str) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut n, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes() {
        let Some(v) = T.iter().position(|t| *t == c) else {
            continue;
        };
        n = (n << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    out
}

/// The path of the first APC which sends a file (t=f), or none
fn sent_path(s: &str) -> Option<String> {
    let at = s.find("\x1b_Ga=T,")?;
    let apc = &s[at..at + s[at..].find("\x1b\\")?];
    if !apc.contains(",t=f,") {
        return None;
    }
    String::from_utf8(unbase64(&apc[apc.find(';')? + 1..])).ok()
}

#[test]
fn probe_file_form() {
    let d = temp("probe-file");
    let t = file(&d, "t.md");
    let out = run_without(
        &["--no-pager", &t],
        &[("ZUP_PROBE", "kitty:0.40:1:1")],
        &["HERDR_ENV"],
    );
    let png = fs::canonicalize(d.join("g.png")).unwrap();
    assert_eq!(sent_path(&stdout(&out)).as_deref(), png.to_str());
}

#[test]
fn probe_herdr_data() {
    let d = temp("probe-herdr");
    let out = run(
        &["--no-pager", &file(&d, "t.md")],
        &[("ZUP_PROBE", "::1:1")],
    );
    let s = stdout(&out);
    assert!(has_image(&s));
    assert_eq!(sent_path(&s), None);
}

#[test]
fn probe_believed() {
    let d = temp("probe-believed");
    let out = run_without(
        &["--no-pager", &file(&d, "t.md")],
        &[("ZUP_PROBE", "kitty:0.40:0:0"), ("TERM", "xterm-kitty")],
        &["HERDR_ENV"],
    );
    assert!(!stdout(&out).contains('\u{10EEEE}'));
}

#[test]
fn image_inline_given() {
    let d = temp("inline-given");
    let t = file(&d, "t.md");
    let out = run_without(
        &["--no-pager", "--image-inline=data", &t],
        &[("ZUP_PROBE", "kitty:0.40:1:1")],
        &["HERDR_ENV"],
    );
    let s = stdout(&out);
    assert!(has_image(&s));
    assert_eq!(sent_path(&s), None);
}

/// zup in tmux, which tells of the terminal outside as `outside`, its
/// sendings in the file tty
fn in_tmux(d: &Path, args: &[&str], outside: &str, more: &[(&str, &str)]) -> Output {
    let tty = file(d, "tty");
    let mut env = vec![
        ("TMUX", "/tmp/tmux-test,1,0"),
        ("TMUX_PANE", "%1"),
        ("ZUP_TMUX", outside),
        ("ZUP_TTY", tty.as_str()),
    ];
    env.extend_from_slice(more);
    run_without(args, &env, &["HERDR_ENV"])
}

#[test]
fn tmux_sends_once() {
    let d = temp("tmux-once");
    let less = fake_less(&d);
    let t = file(&d, "t.md");
    let out = in_tmux(
        &d,
        &["--pager", &less, &t],
        "ghostty:1.2:1:0",
        &[("FAKE_VERSION", "650")],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read(&d, "out.1");
    assert!(text.contains('\u{10EEEE}'), "{text}");
    assert!(!text.contains("\x1b_G"));
    let sent = read(&d, "tty");
    assert!(sent.starts_with("\x1bPtmux;\x1b\x1b_Ga=T,U=1,"), "{sent:?}");
    let env = read(&d, "env.1");
    assert!(env.contains("10EEEE:p\n"), "{env}");
    assert!(env.contains("LESSANSIOSCCHARS=\n"), "{env}");
}

#[test]
fn tmux_file() {
    let d = temp("tmux-file");
    let out = in_tmux(
        &d,
        &["--no-pager", &file(&d, "t.md")],
        "ghostty:1.2:1:1",
        &[],
    );
    assert!(stdout(&out).contains('\u{10EEEE}'));
    let sent = read(&d, "tty");
    assert!(sent.contains(",t=f,"), "{sent:?}");
}

#[test]
fn tmux_refused() {
    let d = temp("tmux-refused");
    let t = file(&d, "t.md");
    for outside in ["kitty:0.4:0:0", "iTerm2:3.6.0:1:1", ""] {
        let out = in_tmux(&d, &["--no-pager", &t], outside, &[]);
        assert!(!stdout(&out).contains('\u{10EEEE}'), "{outside}");
    }
    // not with a pager which is not less
    let more = d.join("more");
    fs::write(&more, "#!/bin/sh\ncat > /dev/null\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&more, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let _ = fs::remove_file(d.join("tty"));
    in_tmux(
        &d,
        &["--pager", more.to_str().unwrap(), &t],
        "ghostty:1.2:1:0",
        &[],
    );
    assert_eq!(read(&d, "tty"), "");
}

#[test]
fn tmux_no_tty() {
    let d = temp("tmux-no-tty");
    let out = run_without(
        &["--no-pager", &file(&d, "t.md")],
        &[
            ("TMUX", "/tmp/x,1,0"),
            ("TMUX_PANE", "%1"),
            ("ZUP_TMUX", "ghostty:1.2:1:0"),
        ],
        &["HERDR_ENV"],
    );
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn tmux_level_switch() {
    let d = temp("tmux-level");
    let less = fake_less(&d);
    let t = file(&d, "t.md");
    fs::write(d.join("level.1"), "1").unwrap();
    in_tmux(&d, &["--pager", &less, "-C1", &t], "ghostty:1.2:1:0", &[]);
    assert_eq!(read(&d, "count").trim(), "2");
    let sent = read(&d, "tty");
    let ids: Vec<&str> = sent
        .split("a=T,U=1,i=")
        .skip(1)
        .map(|s| &s[..s.find(',').unwrap()])
        .collect();
    assert_eq!(ids.len(), 2, "{sent:?}");
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn plain_unchanged() {
    let d = temp("plain");
    fs::write(d.join("p.txt"), "plain text\n").unwrap();
    let less = fake_less(&d);
    let p = file(&d, "p.txt");
    run(&["--pager", &less, &p], &[]);
    run(&["--pager", &less, &p], &[("ZUP_PROBE", "kitty:0.40:0:0")]);
    assert_eq!(read(&d, "out.1"), read(&d, "out.2"));
    assert_eq!(read(&d, "env.1"), read(&d, "env.2"));
}
