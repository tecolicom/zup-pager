//! Markdown: the files told by their names, and formatted by
//! ansi-markdown as mdee does.

use crate::args::{LireOpts, Style};
use ansi_cli::CliError;
use ansi_cli::highlight::{Highlighter, Skylighting, highlighter};
use ansi_markdown::{
    Document, Highlight, Level, Mode, NoHighlight, ParseOptions, Settings, render,
};

/// The names of the files of Markdown, without the case
const EXTENSIONS: &[&str] = &["md", "markdown", "mkd", "mdown"];

/// Whether the file is Markdown: by `--[no-]markdown`, or else by its
/// name (the standard input is not)
pub fn is_markdown(name: &str, force: Option<bool>) -> bool {
    force.unwrap_or_else(|| {
        name != "-"
            && std::path::Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
    })
}

/// The mode: by `--mode`, or else by the background of the terminal
pub fn mode(o: &LireOpts, term_bgcolor: Option<&str>) -> Mode {
    o.mode.unwrap_or_else(|| {
        if ansi_cli::highlight::background_is_dark(term_bgcolor) {
            Mode::Dark
        } else {
            Mode::Light
        }
    })
}

/// The settings of mdee for the style.  `width` is the width inside a
/// pane for the style nup, and the width of the output for the others.
pub fn settings(
    o: &LireOpts,
    width: usize,
    style: Style,
    mode: Mode,
    color: ansi_color::Config,
) -> Result<Settings, CliError> {
    let mut s = Settings::mdee_default(mode);
    s.color = color;
    let width = width.max(1);
    match style {
        Style::Nup => {
            // as mdee: the run-in width is free for the tables, which
            // are kept intact in a pane
            s.fold_width = width.saturating_sub(s.fold_runin).max(1);
            s.table_width = s.fold_width + s.fold_runin;
            s.keep.heading_with = 1;
            s.keep.item_with = 1;
            s.intact = "table".into();
        }
        Style::Pager | Style::Cat => {
            s.fold_width = width;
            s.table_width = width;
        }
        Style::Filter => {
            s.fold = false;
            s.refill = Default::default();
            s.table_width = 0;
        }
        Style::Raw => {
            s.fold = false;
            s.refill = Default::default();
            s.table = false;
            s.table_width = 0;
        }
    }
    let _ = o;
    Ok(s)
}

/// The highlighter of ansi-cli for the code blocks
pub struct Sky(Skylighting);

impl Highlight for Sky {
    fn highlight(&self, lang: &str, code: &str) -> Option<String> {
        let lang = self.0.language(lang)?;
        self.0.highlight(&lang, code)
    }
}

/// The highlighter of the code blocks, when it is wanted and
/// skylighting is there
pub fn sky(want: bool, rgb24: bool, term_bgcolor: Option<&str>) -> Result<Option<Sky>, CliError> {
    if !want || !crate::is_command("skylighting") {
        return Ok(None);
    }
    Ok(Some(Sky(highlighter("", rgb24, term_bgcolor)?)))
}

/// The text of a file of Markdown, formatted in the stage
pub fn format(text: &str, s: &Settings, level: Level, sky: Option<&Sky>) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    match sky {
        Some(h) => render(&doc, s, level, h),
        None => render(&doc, s, level, &NoHighlight),
    }
}
