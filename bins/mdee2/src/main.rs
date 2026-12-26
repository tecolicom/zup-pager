//! mdee2: a Markdown viewer for the terminal, made on ansi-markdown.
//!
//! This is the version for the development, to compare with mdee: it
//! takes a few options, and the settings are those of
//! `Settings::mdee_default`; no configuration file is read.

use ansi_cli::highlight::{Highlighter, Skylighting, highlighter};
use ansi_cli::{CliError, term};
use ansi_markdown::{Document, Highlight, Level, Mode, ParseOptions, Settings, render};
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "\
Usage: mdee2 [options] [file ...]

    --level=N          0: the source, 1: colored, 2: formatted (default)
    --mode=light|dark  the colors (default: by TERM_BGCOLOR)
    -w, --width=N      the width of the output
    --style=STYLE      nup: in panes by nup2 (default); cat: folded, to
                       the output; filter: not folded nor refilled
    --no-highlight     the code blocks without the colors of skylighting
    -h, --help         this message

The other options of mdee are not supported yet.
";

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Nup,
    Cat,
    Filter,
}

struct Opts {
    level: Level,
    mode: Option<Mode>,
    width: Option<usize>,
    style: Style,
    highlight: bool,
    files: Vec<String>,
}

fn usage_error(msg: String) -> CliError {
    CliError::new(msg, 2)
}

fn number(name: &str, v: &str) -> Result<usize, CliError> {
    v.parse()
        .map_err(|_| usage_error(format!("--{name}: a number expected, not '{v}'")))
}

fn parse(args: Vec<String>) -> Result<Option<Opts>, CliError> {
    let mut o = Opts {
        level: Level::Format,
        mode: None,
        width: None,
        style: Style::Nup,
        highlight: true,
        files: vec![],
    };
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        if a == "--" {
            o.files.extend(args.by_ref());
            break;
        }
        if !a.starts_with('-') || a == "-" {
            o.files.push(a);
            continue;
        }
        let (name, value) = match a.strip_prefix("--") {
            Some(long) => match long.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (long.to_string(), None),
            },
            None => {
                // the first character, and the rest as its value
                let rest = &a[1..];
                let n = rest.chars().next().map_or(0, char::len_utf8);
                let value = (rest.len() > n).then(|| rest[n..].to_string());
                (rest[..n].to_string(), value)
            }
        };
        let mut value = |name: &str| -> Result<String, CliError> {
            match value.clone() {
                Some(v) => Ok(v),
                None => args
                    .next()
                    .ok_or_else(|| usage_error(format!("--{name}: a value expected"))),
            }
        };
        match name.as_str() {
            "h" | "help" => return Ok(None),
            "level" => {
                o.level = match value("level")?.as_str() {
                    "0" => Level::Source,
                    "1" => Level::Color,
                    "2" => Level::Format,
                    v => {
                        return Err(usage_error(format!(
                            "--level: 0, 1 or 2 expected, not '{v}'"
                        )));
                    }
                }
            }
            "mode" => {
                o.mode = Some(match value("mode")?.as_str() {
                    "light" => Mode::Light,
                    "dark" => Mode::Dark,
                    v => {
                        return Err(usage_error(format!(
                            "--mode: light or dark expected, not '{v}'"
                        )));
                    }
                })
            }
            "w" | "width" => o.width = Some(number("width", &value("width")?)?),
            "style" => {
                o.style = match value("style")?.as_str() {
                    "nup" => Style::Nup,
                    "cat" => Style::Cat,
                    "filter" => Style::Filter,
                    v => return Err(usage_error(format!("--style={v}: not supported"))),
                }
            }
            "f" => o.style = Style::Filter,
            "no-highlight" => o.highlight = false,
            "highlight" => o.highlight = true,
            _ => {
                let dashes = if name.len() == 1 { "-" } else { "--" };
                return Err(usage_error(format!("{dashes}{name}: not supported")));
            }
        }
    }
    Ok(Some(o))
}

/// The highlighter of ansi-cli for the code blocks
struct Sky(Skylighting);

impl Highlight for Sky {
    fn highlight(&self, lang: &str, code: &str) -> Option<String> {
        let lang = self.0.language(lang)?;
        self.0.highlight(&lang, code)
    }
}

/// Whether the command is in PATH
fn is_command(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(name).is_file()))
}

/// nup2 next to this command, or in PATH
fn nup2() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("nup2")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("nup2"))
}

fn read(name: &str) -> Result<String, CliError> {
    let mut bytes = vec![];
    let r = if name == "-" {
        io::stdin().lock().read_to_end(&mut bytes)
    } else {
        std::fs::File::open(name).and_then(|mut f| f.read_to_end(&mut bytes))
    };
    r.map_err(|e| CliError::new(format!("{name}: {e}"), 1))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn print(s: &str) -> Result<(), CliError> {
    let mut out = io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(CliError::new(e.to_string(), 1)),
        _ => Ok(()),
    }
}

fn run() -> Result<u8, CliError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(mut o) = parse(args)? else {
        print(USAGE)?;
        return Ok(0);
    };
    if o.files.is_empty() {
        if io::stdin().is_terminal() {
            print(USAGE)?;
            return Ok(0);
        }
        o.files.push("-".into());
    }
    let bg = env("TERM_BGCOLOR");
    let dark = ansi_cli::highlight::background_is_dark(bg.as_deref());
    let mode = o
        .mode
        .unwrap_or(if dark { Mode::Dark } else { Mode::Light });
    let mut s = Settings::mdee_default(mode);
    s.color = ansi_color::Config::from_env(env);
    // the geometry of mdee: in panes of 85 columns at least, each of
    // which has the frame of 2 columns at each side and the run-in
    // width at the right of the text, which a table may take
    let total = o.width.unwrap_or_else(|| term::term_size(env).0).max(1);
    let panes = match o.style {
        Style::Nup => (total / 85).max(1),
        _ => 1,
    };
    match o.style {
        Style::Filter => {
            s.fold = false;
            s.refill = Default::default();
            s.table_width = 0;
        }
        Style::Cat => {
            s.fold_width = total;
            s.table_width = total;
        }
        Style::Nup => {
            let span = (total / panes).saturating_sub(4).max(1);
            s.fold_width = span.saturating_sub(s.fold_runin).max(1);
            s.table_width = s.fold_width + s.fold_runin;
            s.keep.heading_with = 1;
            s.keep.item_with = 1;
            s.intact = "table".into();
        }
    }
    let sky = (o.highlight && is_command("skylighting"))
        .then(|| highlighter("", s.color.rgb24, bg.as_deref()))
        .transpose()?
        .map(Sky);
    let parse = ParseOptions::default();
    let mut text = String::new();
    for (i, name) in o.files.iter().enumerate() {
        let doc = Document::parse(&read(name)?, &parse);
        if i > 0 && o.style == Style::Nup {
            text.push('\x0c');
        }
        text += &match &sky {
            Some(h) => render(&doc, &s, o.level, h),
            None => render(&doc, &s, o.level, &ansi_markdown::NoHighlight),
        };
    }
    if o.style != Style::Nup {
        print(&text)?;
        return Ok(0);
    }
    let mut cmd = Command::new(nup2());
    cmd.args(["--document", "--no-filename", "--no-highlight"])
        .arg("--border-style=frame:cb")
        .args(["--runin=4", "--runout=4", "--boundary=word"])
        .arg(format!("--pane={panes}"))
        .arg(format!("-w{total}"))
        .args(["--column-opts", "--pages", "--inset=0", "--intact", "--"])
        .stdin(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| CliError::new(format!("{}: {e}", Path::new("nup2").display()), 1))?;
    let r = child.stdin.take().unwrap().write_all(text.as_bytes());
    let status = child.wait().map_err(|e| CliError::new(e.to_string(), 1))?;
    if let Err(e) = r
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        return Err(CliError::new(e.to_string(), 1));
    }
    Ok(status.code().unwrap_or(1) as u8)
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => ExitCode::from(status),
        Err(e) => {
            eprintln!("mdee2: {}", e.message);
            ExitCode::from(e.status as u8)
        }
    }
}
