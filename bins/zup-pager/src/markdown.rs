//! Markdown: the files told by their names, and formatted by
//! ansitext-markdown as mdee does.

use crate::args::{Style, ZupOpts};
use crate::position::Marker;
use ansitext_highlight::Highlighter;
use ansitext_markdown::{
    Document, Highlight, KeepTable, Level, Mode, NoHighlight, ParseOptions, RefillMode, Settings,
    TableStyle, render, render_lines,
};
use ansitext_tools::CliError;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// The names of the files of Markdown, without the case
const EXTENSIONS: &[&str] = &["md", "markdown", "mkd", "mdown"];

/// What joins the lines kept together into one, a part of a source each
const SEPS: [char; 2] = [ansitext_column::intact::SEP, ansitext_column::intact::GROUP];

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

/// The mode: by `--mode`, or else by the background of the terminal.
/// On a folio it is by that of the folio, as `--mode` tells of the
/// terminal.
pub fn mode(o: &ZupOpts, term_bgcolor: Option<&str>) -> Mode {
    let on_folio = o.folio.is_some() && o.style == Style::Nup;
    o.mode.filter(|_| !on_folio).unwrap_or_else(|| {
        if ansitext_highlight::background_is_dark(term_bgcolor) {
            Mode::Dark
        } else {
            Mode::Light
        }
    })
}

/// The labels which `--show` takes, as mdee has them
const SHOW_FIELDS: &[&str] = &[
    "all",
    "bold",
    "strike",
    "italic",
    "code_inline",
    "header",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "horizontal_rule",
    "blockquote",
    "definition_mark",
];

fn invalid(message: String) -> CliError {
    CliError::new(message, 2)
}

fn number(name: &str, v: &str) -> Result<usize, CliError> {
    v.parse()
        .map_err(|_| invalid(format!("--{name}: a number expected, not '{v}'")))
}

/// The settings of mdee for the style and the options.  `width` is the
/// width inside a pane for the style nup, and the width of the output
/// for the others.
pub fn settings(
    o: &ZupOpts,
    width: usize,
    style: Style,
    mode: Mode,
    color: ansitext_color::Config,
) -> Result<Settings, CliError> {
    let m = &o.md;
    let mut s = Settings::mdee(mode, m.base_color.as_deref());
    s.color = color;
    let width = width.max(1);
    match style {
        Style::Filter => {
            s.fold = false;
            s.table_width = 0;
        }
        Style::Raw => {
            s.fold = false;
            s.table = false;
            s.table_width = 0;
        }
        _ => {}
    }
    if let Some(f) = m.fold {
        s.fold = f;
    }
    if let Some(v) = &m.runin {
        s.fold_runin = number("runin", v)?;
    }
    if let Some(v) = &m.runout {
        s.fold_runout = number("runout", v)?;
    }
    if let Some(b) = &m.boundary {
        if !["word", "space", "none"].contains(&b.as_str()) {
            return Err(invalid(format!(
                "--boundary: word, space or none expected, not '{b}'"
            )));
        }
        s.fold_boundary = b.clone();
    }
    if let Some(t) = m.table {
        s.table = t;
    }
    if let Some(t) = m.trim {
        s.table_trim = t;
    }
    if let Some(r) = m.rule {
        s.rule = r;
    }
    if let Some(ts) = &m.table_style {
        s.table_style = match ts.as_str() {
            "lattice" => TableStyle::Lattice,
            "3line" => TableStyle::ThreeLine,
            "simple" => TableStyle::Simple,
            _ => {
                return Err(invalid(format!(
                    "--table-style: lattice, 3line or simple expected, not '{ts}'"
                )));
            }
        }
    }
    // the paragraphs are joined when they are folded, or by -r when not
    let refill = match &m.refill {
        Some(r) => r.clone(),
        None if s.fold != m.reverse_refill => "commonmark".into(),
        None => "none".into(),
    };
    s.refill = RefillMode::from_name(&refill).map_err(|e| invalid(format!("--refill: {}", e.0)))?;
    match m.fold_width {
        Some(w) => {
            s.fold_width = w.max(1);
            s.table_width = s.fold_width;
        }
        None => match style {
            Style::Nup => {
                // as mdee: the run-in width is free for the tables, which
                // are kept intact in a pane
                s.fold_width = width.saturating_sub(s.fold_runin).max(1);
                s.table_width = s.fold_width + s.fold_runin;
            }
            Style::Pager | Style::Cat => {
                s.fold_width = width;
                s.table_width = width;
            }
            Style::Filter | Style::Raw => {}
        },
    }
    if !s.fold && matches!(style, Style::Filter | Style::Raw) {
        s.table_width = 0;
    }
    if style == Style::Nup {
        s.keep.heading_with = 1;
        s.keep.item_with = 1;
        if s.fold && s.table {
            s.intact = "table".into();
        }
    }
    for (k, v) in &m.keep {
        match k.as_str() {
            "table" => {
                s.keep.table = KeepTable::from_name(v).ok_or_else(|| {
                    invalid(format!(
                        "--keep table: none, row, head or all expected, not '{v}'"
                    ))
                })?
            }
            "heading-with" => s.keep.heading_with = number("keep heading-with", v)?,
            "item-with" => s.keep.item_with = number("keep item-with", v)?,
            _ => {
                return Err(invalid(format!(
                    "--keep: table, heading-with or item-with expected, not '{k}'"
                )));
            }
        }
    }
    if let (Some(folio), Style::Nup) = (&o.folio, style) {
        for (label, spec) in folio.code_colors() {
            s.colormap
                .set(label, &spec)
                .map_err(|e| invalid(format!("--folio: {}", e.0)))?;
        }
    }
    for cm in &m.colormap {
        let (label, spec) = cm.split_once('=').unwrap_or((cm, ""));
        s.colormap
            .set(label, spec)
            .map_err(|e| invalid(format!("--colormap: {}", e.0)))?;
    }
    if let Some(hm) = &m.heading_markup {
        s.heading_markup = match hm.as_str() {
            "" | "1" | "all" => true,
            "0" => false,
            _ => {
                return Err(CliError::new(
                    format!("--heading-markup={hm}: not supported"),
                    2,
                ));
            }
        }
    }
    for sh in &m.show {
        let (label, value) = match sh.split_once('=') {
            Some((l, v)) => (l, !(v.is_empty() || v == "0")),
            None => (sh.as_str(), true),
        };
        if !SHOW_FIELDS.contains(&label) {
            return Err(invalid(format!("--show: unknown field: {label}")));
        }
        s.show.insert(label.to_string(), value);
    }
    Ok(s)
}

/// The highlighter of ansitext-highlight for the code blocks, which keeps what
/// it has colored: a block is colored once, not again at another level
pub struct Code {
    hl: Arc<dyn Highlighter>,
    /// The colored code, by the language and the code
    memo: RefCell<HashMap<(String, String), Option<String>>>,
}

impl Code {
    pub fn new(hl: Arc<dyn Highlighter>) -> Code {
        Code {
            hl,
            memo: RefCell::default(),
        }
    }

    /// Whether it knows the language of a file, which it colors then
    pub fn knows(&self, file: &str, content: &str) -> bool {
        ansitext_highlight::file_language(&*self.hl, file, content).is_some()
    }
}

impl Highlight for Code {
    fn highlight(&self, lang: &str, code: &str) -> Option<String> {
        let key = (lang.to_string(), code.to_string());
        if let Some(c) = self.memo.borrow().get(&key) {
            return c.clone();
        }
        let colored = ansitext_highlight::code(&*self.hl, lang, code);
        self.memo.borrow_mut().insert(key, colored.clone());
        colored
    }

    /// The blocks not colored yet, colored at the same time, as many as
    /// the processors, and at least two
    fn prepare(&self, blocks: &[(&str, &str)]) {
        let mut wanted: Vec<(String, String)> = {
            let memo = self.memo.borrow();
            blocks
                .iter()
                .map(|(l, c)| (l.to_string(), c.to_string()))
                .filter(|k| !memo.contains_key(k))
                .collect()
        };
        wanted.sort();
        wanted.dedup();
        if wanted.len() < 2 {
            return;
        }
        let n = std::thread::available_parallelism().map_or(2, |n| n.get().max(2));
        let hl = &*self.hl;
        for chunk in wanted.chunks(n) {
            let colored: Vec<Option<String>> = std::thread::scope(|scope| {
                let threads: Vec<_> = chunk
                    .iter()
                    .map(|(l, c)| scope.spawn(move || ansitext_highlight::code(hl, l, c)))
                    .collect();
                threads
                    .into_iter()
                    .map(|t| t.join().ok().flatten())
                    .collect()
            });
            let mut memo = self.memo.borrow_mut();
            for (key, c) in chunk.iter().cloned().zip(colored) {
                memo.insert(key, c);
            }
        }
    }
}

/// The text of a file of Markdown, formatted in the stage
///
/// With a marker and the number of the file, every line which is not
/// blank has the mark of its source line at the end (see `position`).
/// The lines which come from the same lines of the source (a paragraph
/// folded, a table, whose lines are joined by US and GS) are given the
/// lines of the source in turn.
pub fn format(
    text: &str,
    s: &Settings,
    level: Level,
    code: Option<&Code>,
    marks: Option<(&Marker, usize)>,
) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    let hl: &dyn Highlight = match code {
        Some(h) => h,
        None => &NoHighlight,
    };
    let Some((marker, file)) = marks else {
        return render(&doc, s, level, hl);
    };
    let lines = render_lines(&doc, s, level, hl);
    let mut out = String::with_capacity(text.len() * 2);
    let mut i = 0;
    while i < lines.len() {
        // the lines from the same source, and their parts
        let range = lines[i].1.clone();
        let mut j = i + 1;
        while j < lines.len() && lines[j].1 == range && range.is_some() {
            j += 1;
        }
        let parts: usize = lines[i..j].iter().map(|l| l.0.split(SEPS).count()).sum();
        let mut part = 0;
        for (k, (line, _)) in lines[i..j].iter().enumerate() {
            if i + k > 0 {
                out.push('\n');
            }
            let Some(r) = &range else {
                out.push_str(line);
                continue;
            };
            let len = r.end.saturating_sub(r.start).max(1);
            let mut rest = line.as_str();
            loop {
                let end = rest.find(SEPS).unwrap_or(rest.len());
                let src = r.start + part * len / parts.max(1);
                out.push_str(&marker.mark(&rest[..end], (file, src)));
                part += 1;
                match rest[end..].chars().next() {
                    Some(sep) => {
                        out.push(sep);
                        rest = &rest[end + 1..];
                    }
                    None => break,
                }
            }
        }
        i = j;
    }
    if doc.text().ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Plain text marked as `format` marks Markdown: each line with its own
/// line
pub fn mark_text(text: &str, marker: &Marker, file: usize) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        out.push_str(&marker.mark(body, (file, n)));
        out.push_str(nl);
    }
    out
}
