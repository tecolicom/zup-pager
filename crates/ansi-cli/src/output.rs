//! The text of ansicolumn: the files read, colored and laid out.

use crate::CliError;
use crate::column_opts::ColumnOpts;
use crate::highlight;
use ansi_color::Config;
use ansi_column::{Document, layout};
use std::io::Read;

/// The files laid out by the options, and the status: 1 when a file is
/// not read (which is told on the standard error with the name of the
/// program), 0 otherwise.  No file is the standard input, as is `-`.
pub fn column_output(
    prog: &str,
    opts: &ColumnOpts,
    files: &[String],
    config: &Config,
    term_bgcolor: Option<&str>,
) -> Result<(String, u8), CliError> {
    let settings = opts.settings(files.len(), config)?;
    let highlighter = match &opts.highlight {
        Some(name) => Some(highlight::highlighter(name, config.rgb24, term_bgcolor)?),
        None => None,
    };
    // --pages divides the text at form feeds in any case, and makes a
    // file of every part
    let formfeed = opts.pages || (settings.pagebreak && !settings.parallel);
    let stdin = ["-".to_string()];
    let names = if files.is_empty() { &stdin[..] } else { files };
    let mut status = 0;
    let mut docs = vec![];
    for name in names {
        let mut bytes = vec![];
        let read = if name == "-" {
            std::io::stdin().lock().read_to_end(&mut bytes)
        } else {
            std::fs::File::open(name).and_then(|mut f| f.read_to_end(&mut bytes))
        };
        if let Err(e) = read {
            eprintln!("{prog}: {name}: {e}");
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
        let doc = Document::new(name, &text, formfeed);
        if opts.pages {
            docs.extend(doc.pages());
        } else {
            docs.push(doc);
        }
    }
    let l = layout(docs, &settings).map_err(|e| CliError::new(e.to_string(), 255))?;
    Ok((l.render_all(&settings), status))
}
