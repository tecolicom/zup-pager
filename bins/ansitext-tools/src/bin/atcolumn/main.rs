//! Lay out text in columns and pages, as ansicolumn does.

use ansitext_color::Config;
use ansitext_tools::CliError;
use ansitext_tools::column_opts::{Action, parse_column_opts, tabstyle_list};
use ansitext_tools::output::column_output;
use ansitext_tools::{default_rc, term};
use getopt_ex::rc::Rc;
use std::io::{self, Write};
use std::process::ExitCode;

const USAGE: &str = include_str!("usage.txt");

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => ExitCode::from(status),
        // the reader does not want any more
        Err(Error::Write(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(Error::Write(e)) => {
            eprintln!("atcolumn: {e}");
            ExitCode::from(1)
        }
        Err(Error::Cli(e)) => {
            eprintln!("atcolumn: {}", e.message);
            if e.status == 2 {
                eprintln!("Try \"atcolumn --help\".");
            }
            ExitCode::from(e.status as u8)
        }
    }
}

enum Error {
    Cli(CliError),
    Write(io::Error),
}

impl From<CliError> for Error {
    fn from(e: CliError) -> Error {
        Error::Cli(e)
    }
}

fn print(s: &str) -> Result<u8, Error> {
    let mut out = io::stdout().lock();
    out.write_all(s.as_bytes())
        .and_then(|()| out.flush())
        .map_err(Error::Write)?;
    Ok(0)
}

fn run() -> Result<u8, Error> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let rc = Rc::load("ansicolumn", env).with(Rc::parse(default_rc::ANSICOLUMN));
    let args = rc.expand(args).map_err(CliError::from)?;
    let term = term::term_size(env);
    let (opts, files) = match parse_column_opts(args.clone(), term)? {
        (Action::Help, _) => return print(USAGE),
        (Action::Version, _) => {
            return print(concat!("Version: ", env!("CARGO_PKG_VERSION"), "\n"));
        }
        (Action::TabStyles, _) => return print(&tabstyle_list()),
        (Action::Run(o), files) => (o, files),
    };
    if opts.debug {
        eprintln!("atcolumn: arguments: {args:?}");
        for line in rc.ignored() {
            eprintln!("atcolumn: ignored in the rc file: {line}");
        }
    }
    if opts.table {
        let (text, status) = ansitext_tools::table::table_output("atcolumn", &opts, &files)?;
        print(&text)?;
        return Ok(status);
    }
    let config = Config::from_env(env);
    let bg = env("TERM_BGCOLOR");
    let (text, status) = column_output("atcolumn", &opts, &files, &config, bg.as_deref())?;
    print(&text)?;
    Ok(status)
}
