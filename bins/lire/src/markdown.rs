//! Markdown: the files told by their names, and formatted by
//! ansi-markdown as mdee does.

use crate::args::{LireOpts, Style};
use crate::position;
use ansi_cli::CliError;
use ansi_cli::highlight::{Highlighter, Skylighting, highlighter};
use ansi_markdown::{
    Document, Highlight, KeepTable, Level, Mode, NoHighlight, ParseOptions, RefillMode, Settings,
    TableStyle, render, render_lines,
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
    o: &LireOpts,
    width: usize,
    style: Style,
    mode: Mode,
    color: ansi_color::Config,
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
///
/// With the number of the file, every line which is not blank has the
/// mark of its source line at the end (see `position`).
pub fn format(
    text: &str,
    s: &Settings,
    level: Level,
    sky: Option<&Sky>,
    file: Option<usize>,
) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    let hl: &dyn Highlight = match sky {
        Some(h) => h,
        None => &NoHighlight,
    };
    let Some(file) = file else {
        return render(&doc, s, level, hl);
    };
    let mut out = String::with_capacity(text.len() * 2);
    for (i, (line, src)) in render_lines(&doc, s, level, hl).into_iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match src {
            Some(src) => out.push_str(&position::mark(&line, (file, src))),
            None => out.push_str(&line),
        }
    }
    if doc.text().ends_with('\n') {
        out.push('\n');
    }
    out
}
