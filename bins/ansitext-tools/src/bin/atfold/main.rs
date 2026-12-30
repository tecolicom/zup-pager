//! Fold text with ANSI sequences and East Asian characters.

mod args;
mod run;
mod widths;

use args::{Action, Config};
use run::{Processor, RunError};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

const USAGE: &str = include_str!("usage.txt");

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let result = match args::parse(args, terminal_size) {
        Ok(Action::Help) => print(USAGE),
        Ok(Action::Version) => print(concat!("Version: ", env!("CARGO_PKG_VERSION"), "\n")),
        Ok(Action::Run(config)) => run(&config),
        Err(e) => {
            eprintln!("atfold: {e}\nTry \"atfold --help\".");
            return ExitCode::from(2);
        }
    };
    let message = match result {
        Ok(()) => return ExitCode::SUCCESS,
        // the reader does not want any more
        Err(RunError::Write(e)) if e.kind() == io::ErrorKind::BrokenPipe => {
            return ExitCode::SUCCESS;
        }
        Err(RunError::Write(e) | RunError::Read(e)) => e.to_string(),
        Err(RunError::Fold(e)) => e.to_string(),
        Err(RunError::Pattern(e)) => e,
    };
    eprintln!("atfold: {message}");
    ExitCode::from(2)
}

fn print(s: &str) -> Result<(), RunError> {
    io::stdout()
        .write_all(s.as_bytes())
        .map_err(RunError::Write)
}

fn run(config: &Config) -> Result<(), RunError> {
    let mut out = BufWriter::with_capacity(1 << 16, io::stdout().lock());
    let mut processor = Processor::new(config)?;
    let result = files(config, &mut processor, &mut out);
    // what is folded before an error is printed too
    let flushed = out.flush().map_err(RunError::Write);
    result.and(flushed)
}

fn files(
    config: &Config,
    processor: &mut Processor<'_>,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    if config.files.is_empty() {
        return processor.process(&mut io::stdin().lock(), out);
    }
    for file in &config.files {
        if file == "-" {
            processor.process(&mut io::stdin().lock(), out)?;
            continue;
        }
        let result = match File::open(file) {
            Ok(f) => processor.process(&mut BufReader::new(f), out),
            Err(e) => Err(RunError::Read(e)),
        };
        match result {
            // go on to the next file
            Err(RunError::Read(e)) => eprintln!("atfold: {file}: {e}"),
            other => other?,
        }
    }
    Ok(())
}

/// The width and the height of the terminal, wherever the output goes:
/// 80x24 without one, as Getopt::EX::RPN takes them (not COLUMNS)
fn terminal_size() -> (usize, usize) {
    File::open("/dev/tty")
        .ok()
        .and_then(terminal_size::terminal_size_of)
        .map_or((80, 24), |(w, h)| {
            (usize::from(w.0).max(1), usize::from(h.0).max(1))
        })
}
