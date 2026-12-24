//! Lay out text in columns and pages, as ansicolumn does.

use ansi_cli::CliError;
use ansi_cli::column_opts::{Action, parse_column_opts, tabstyle_list};
use ansi_cli::rc::Rc;
use ansi_cli::{default_rc, highlight, term};
use ansi_color::Config;
use ansi_column::{Document, layout};
use std::io::{self, Read, Write};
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
            eprintln!("ac2: {e}");
            ExitCode::from(1)
        }
        Err(Error::Cli(e)) => {
            eprintln!("ac2: {}", e.message);
            if e.status == 2 {
                eprintln!("Try \"ac2 --help\".");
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
    let args = rc.expand(args)?;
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
        eprintln!("ac2: arguments: {args:?}");
        for line in rc.ignored() {
            eprintln!("ac2: ignored in the rc file: {line}");
        }
    }
    let config = Config::from_env(env);
    let settings = opts.settings(files.len(), &config)?;
    let highlighter = match &opts.highlight {
        Some(name) => Some(highlight::highlighter(
            name,
            config.rgb24,
            env("TERM_BGCOLOR").as_deref(),
        )?),
        None => None,
    };
    let formfeed = settings.pagebreak && !settings.parallel;
    let names = if files.is_empty() {
        vec!["-".to_string()]
    } else {
        files
    };
    let mut status = 0;
    let mut docs = vec![];
    for name in &names {
        let mut bytes = vec![];
        let read = if name == "-" {
            io::stdin().lock().read_to_end(&mut bytes)
        } else {
            std::fs::File::open(name).and_then(|mut f| f.read_to_end(&mut bytes))
        };
        if let Err(e) = read {
            eprintln!("ac2: {name}: {e}");
            status = 1;
            continue;
        }
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        // not the standard input: Text::ANSI::Highlight reads only files
        if let Some(h) = highlighter.as_ref().filter(|_| name != "-")
            && let Some(colored) = highlight::highlight_file(h, name, &text)
        {
            text = colored;
        }
        docs.push(Document::new(name, &text, formfeed));
    }
    let l = layout(docs, &settings).map_err(|e| CliError::new(e.to_string(), 255))?;
    print(&l.render_all(&settings))?;
    Ok(status)
}
