//! The text of ansicolumn: the files read, colored and laid out.

use crate::CliError;
use crate::column_opts::ColumnOpts;
use ansitext_color::Config;
use ansitext_column::{Document, layout};
use ansitext_highlight::Highlighter;
use std::io::Read;

/// A text to lay out: the name of its file, the text, and whether the
/// highlighter of the options may color it
#[derive(Clone, Debug)]
pub struct Input {
    pub name: String,
    pub text: String,
    pub highlight: bool,
}

/// Read the files (`-` is the standard input, as is no file).  A file
/// which is not read is told on the standard error with the name of
/// the program, and makes the status 1.
pub fn read_inputs(prog: &str, files: &[String]) -> (Vec<Input>, u8) {
    let stdin = ["-".to_string()];
    let names = if files.is_empty() { &stdin[..] } else { files };
    let mut status = 0;
    let mut inputs = vec![];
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
        inputs.push(Input {
            name: name.clone(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
            highlight: true,
        });
    }
    (inputs, status)
}

/// The texts laid out by the options, in the colors of the highlighter
pub fn column_text(
    opts: &ColumnOpts,
    inputs: Vec<Input>,
    config: &Config,
    highlighter: Option<&dyn Highlighter>,
) -> Result<String, CliError> {
    let settings = opts.settings(inputs.len(), config)?;
    // --pages divides the text at form feeds in any case, and makes a
    // file of every part
    let formfeed =
        opts.pages || (settings.pagebreak && (!settings.parallel || settings.parallel_pages));
    let mut docs = vec![];
    for input in inputs {
        let mut text = input.text;
        // not the standard input: Text::ANSI::Highlight reads only files
        if input.highlight
            && let Some(h) = highlighter.filter(|_| input.name != "-")
            && let Some(colored) = ansitext_highlight::highlight_file(h, &input.name, &text)
        {
            text = colored;
        }
        let doc = Document::new(&input.name, &text, formfeed);
        if opts.pages {
            docs.extend(doc.pages());
        } else {
            docs.push(doc);
        }
    }
    let l = layout(docs, &settings).map_err(|e| CliError::new(e.to_string(), 255))?;
    Ok(l.render_all(&settings))
}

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
    // the options are checked before the files are read
    opts.settings(files.len().max(1), config)?;
    let (inputs, status) = read_inputs(prog, files);
    let sky = match &opts.highlight {
        Some(name) => Some(ansitext_highlight::highlighter(
            name,
            config.rgb24,
            term_bgcolor,
        )?),
        None => None,
    };
    let sky = sky.as_ref().map(|h| h as &dyn Highlighter);
    Ok((column_text(opts, inputs, config, sky)?, status))
}
