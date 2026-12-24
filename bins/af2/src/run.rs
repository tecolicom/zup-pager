//! Reading lines, folding and printing them.

use crate::args::Config;
use crate::indent::Indent;
use crate::widths::Widths;
use ansi_text::{FoldError, Folder, LineEnd, UnfoldOptions, Width, unfold};
use std::io::{self, BufRead, Write};

#[derive(Debug)]
pub enum RunError {
    Read(io::Error),
    Write(io::Error),
    Fold(FoldError),
    Pattern(String),
}

impl From<FoldError> for RunError {
    fn from(e: FoldError) -> Self {
        RunError::Fold(e)
    }
}

/// What ends a line
fn is_newline(c: char) -> bool {
    matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Read up to a newline, or an empty line when paragraphs are refilled.
fn read_record(input: &mut dyn BufRead, paragraph: bool) -> io::Result<Vec<u8>> {
    let mut buf = vec![];
    while input.read_until(b'\n', &mut buf)? > 0 && paragraph && !buf.ends_with(b"\n\n") {}
    Ok(buf)
}

/// Folds lines by the configuration.  It goes on over the files.
pub struct Processor<'a> {
    config: &'a Config,
    folder: Folder,
    indent: Option<Indent>,
    /// The narrowest width
    min_width: Width,
}

impl<'a> Processor<'a> {
    pub fn new(config: &'a Config) -> Result<Self, RunError> {
        let indent = match &config.autoindent {
            None => None,
            Some(pattern) => Some(
                Indent::new(pattern, config.keepindent, &config.indentchar)
                    .map_err(RunError::Pattern)?,
            ),
        };
        let min_width = match &config.widths {
            Widths::Single(width) => *width,
            // unlimited is less than any number, being negative in Perl
            Widths::List { widths, .. } => widths
                .iter()
                .map(|w| match w {
                    Width::Columns(n) => Some(*n),
                    Width::Unlimited => None,
                })
                .min()
                .flatten()
                .map_or(Width::Unlimited, Width::Columns),
        };
        Ok(Processor {
            config,
            folder: Folder::new(config.fold.clone())?,
            indent,
            min_width,
        })
    }

    pub fn process(
        &mut self,
        input: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), RunError> {
        loop {
            let record = read_record(input, self.config.refill).map_err(RunError::Read)?;
            if record.is_empty() {
                return Ok(());
            }
            let text = self.line(&String::from_utf8_lossy(&record))?;
            out.write_all(text.as_bytes()).map_err(RunError::Write)?;
        }
    }

    /// The output for a line or a paragraph.
    fn line(&mut self, record: &str) -> Result<String, RunError> {
        let config = self.config;
        let mut out = String::with_capacity(record.len() * 2);
        let mut text = record;
        if !config.fold.padding {
            text = record.trim_start_matches('\n');
            out.push_str(&record[..record.len() - text.len()]);
            if text.is_empty() {
                return Ok(out);
            }
        }
        let body = text.trim_end_matches(is_newline);
        let newline = &text[body.len()..];

        let mut text = std::borrow::Cow::Borrowed(body);
        if config.refill {
            text = unfold(&text, &UnfoldOptions::default()).into();
        }
        if config.crmode {
            let options = UnfoldOptions {
                line_end: LineEnd::CarriageReturn,
                ..Default::default()
            };
            text = unfold(&text, &options).into();
        }

        // the prefix of the line before is used if the pattern does not match
        if let Some(indent) = &self.indent
            && let Some(prefix) = indent
                .prefix(&text, self.min_width)
                .map_err(RunError::Pattern)?
            && prefix != self.folder.options().prefix
        {
            let mut options = self.folder.options().clone();
            options.prefix = prefix;
            self.folder = Folder::new(options)?;
        }

        let fields = self.fields(&text)?;
        for (i, field) in fields.iter().enumerate() {
            out.push_str(field);
            // the text has newlines if it has paragraphs divided by spaces
            if i + 1 < fields.len() && !field.ends_with(is_newline) {
                out.push_str(&config.separate);
            }
        }
        out.push_str(newline);
        let eol = if newline.contains('\r') { "\r\n" } else { "\n" };
        out.push_str(&eol.repeat(config.paragraph));
        Ok(out)
    }

    fn fields(&self, text: &str) -> Result<Vec<String>, FoldError> {
        let mut chops = self.folder.chops(text);
        let Widths::List { widths, shown } = &self.config.widths else {
            return chops.map(|line| Ok(line?.text)).collect();
        };
        let mut fields = vec![];
        for &width in widths {
            match chops.next_with(width) {
                Some(line) => fields.push(line?.text),
                None => break,
            }
        }
        for &width in &widths[fields.len()..] {
            fields.push(match width {
                Width::Columns(n) if self.config.fold.padding => " ".repeat(n),
                _ => String::new(),
            });
        }
        if shown.is_empty() {
            return Ok(fields);
        }
        Ok(shown
            .iter()
            .map(|&i| std::mem::take(&mut fields[i]))
            .collect())
    }
}
