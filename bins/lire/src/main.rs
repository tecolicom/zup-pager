//! lire: files in panes, paged, as nup shows them, and Markdown
//! formatted, as mdee does.

mod args;
mod geometry;
mod pager;

use ansi_cli::CliError;
use ansi_cli::column_opts::{Action as ColumnAction, parse_column_opts};
use ansi_cli::output::column_output;
use ansi_cli::rc::Rc;
use ansi_cli::{default_rc, term};
use ansi_color::Config;
use args::{Action, parse_lire};
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = include_str!("usage.txt");

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => ExitCode::from(status),
        Err(e) => {
            eprintln!("lire: {}", e.message);
            ExitCode::from(e.status as u8)
        }
    }
}

fn print(s: &str) -> Result<u8, CliError> {
    let mut out = io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(0),
        // the reader does not want any more
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(0),
        Err(e) => Err(CliError::new(e.to_string(), 1)),
    }
}

/// Whether the command is in PATH
fn is_command(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.is_empty() {
        return false;
    }
    if name.contains('/') {
        return executable(Path::new(name));
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| executable(&d.join(name))))
}

/// The words quoted for the shell, as nup prints them
fn quote_args(args: &[String]) -> String {
    let safe = |a: &str| {
        !a.is_empty()
            && a.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./:=,+%@".contains(&b))
    };
    args.iter()
        .map(|a| {
            if safe(a) {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn run() -> Result<u8, CliError> {
    let mut args: Vec<String> = env("LIRE_OPTS")
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    args.extend(
        std::env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned()),
    );
    let args = Rc::load("lire", env).expand(args)?;
    let o = match parse_lire(args.clone())? {
        Action::Help => return print(USAGE),
        Action::Version => return print(concat!("Version: ", env!("CARGO_PKG_VERSION"), "\n")),
        Action::Run(o) => o,
    };
    let why = match o.files.first() {
        None => "no argument: the standard input".to_string(),
        Some(f) if Path::new(f).is_file() => format!("a file: {f}"),
        Some(f) if is_command(f) => {
            return Err(CliError::new(
                format!("{f}: command mode is not supported"),
                2,
            ));
        }
        Some(f) => format!("{f} is not a command"),
    };
    if o.files.is_empty() && io::stdin().is_terminal() {
        return print(USAGE);
    }
    let (size, source) = term::term_size_source(env);
    let skylighting = is_command("skylighting");
    let plan = geometry::plan(&o, size, source, &env, skylighting, pager::less_features)?;
    if o.debug > 0 {
        for a in &args {
            eprintln!("args: '{a}'");
        }
        eprintln!("debug: mode=file view ({why})");
        match &o.highlight {
            Some(h) => eprintln!(
                "debug: highlight={h} command=skylighting {}",
                if skylighting {
                    "found"
                } else {
                    "not found: off"
                }
            ),
            None => eprintln!("debug: highlight=off"),
        }
        for line in &plan.debug {
            eprintln!("debug: {line}");
        }
        for a in &plan.ac_args {
            eprintln!("ac_opts: '{a}'");
        }
    }
    if o.dryrun {
        let mut line = vec!["ac2".to_string()];
        line.extend(plan.ac_args.iter().cloned());
        line.extend(o.files.iter().cloned());
        let mut out = quote_args(&line) + "\n";
        if let Some(p) = &plan.pager {
            out += &format!("{p}\n");
        }
        return print(&out);
    }
    // ansicolumn reads its own rc file
    let rc = Rc::load("ansicolumn", env).with(Rc::parse(default_rc::ANSICOLUMN));
    let mut ac = plan.ac_args.clone();
    ac.push("--".into());
    ac.extend(o.files.iter().cloned());
    let (opts, files) = match parse_column_opts(rc.expand(ac)?, size)? {
        (ColumnAction::Run(opts), files) => (opts, files),
        _ => return Err(CliError::new("unexpected option of ansicolumn", 2)),
    };
    let mut config = Config::from_env(env);
    // the pager (or the file of -o) keeps the colors to the end of a line
    if (plan.pager.is_some() || o.output.is_some()) && env("ANSICOLOR_NO_RESET_EL").is_none() {
        config.no_reset_el = true;
    }
    let (text, status) = column_output(
        "lire",
        &opts,
        &files,
        &config,
        env("TERM_BGCOLOR").as_deref(),
    )?;
    if let Some(file) = &o.output {
        std::fs::write(file, &text).map_err(|e| CliError::new(format!("{file}: {e}"), 1))?;
    } else if let Some(p) = &plan.pager {
        pager::page(p, &text, plan.lesskey.as_deref())
            .map_err(|e| CliError::new(format!("{p}: {e}"), 1))?;
    } else {
        print(&text)?;
    }
    Ok(status)
}
