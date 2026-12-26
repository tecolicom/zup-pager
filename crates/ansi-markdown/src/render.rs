//! The drawing of a document at a level.

use crate::inline::Inline;
use crate::parse::{BlockKind, Document};
use crate::role::Role;
use crate::settings::{Level, Settings};
use crate::table;
use std::collections::HashMap;

/// The highlighter of the code of a fenced block.
pub trait Highlight {
    /// The code colored, with as many lines, or None when the language
    /// is not known.
    fn highlight(&self, lang: &str, code: &str) -> Option<String>;
}

/// A highlighter which knows no language.
pub struct NoHighlight;

impl Highlight for NoHighlight {
    fn highlight(&self, _lang: &str, _code: &str) -> Option<String> {
        None
    }
}

/// The document drawn at a level.
pub fn render(
    doc: &Document,
    settings: &Settings,
    level: Level,
    highlight: &dyn Highlight,
) -> String {
    if level == Level::Source {
        return doc.text().to_string();
    }
    let tables: Vec<_> = if level >= Level::Format && settings.table {
        doc.blocks()
            .iter()
            .filter(|b| b.kind == BlockKind::Table)
            .map(|b| (b, table::cells(doc, b, settings.table_trim)))
            .collect()
    } else {
        Vec::new()
    };
    let inline = Inline {
        doc,
        settings,
        level,
        replaced: highlighted(doc, highlight),
        breaks: tables
            .iter()
            .flat_map(|(_, c)| table::breaks(doc, c))
            .collect(),
    };
    let text = doc.text();
    let mut out = String::new();
    let mut at = 0;
    for (block, cells) in &tables {
        let start = doc.line_range(block.lines.start).start;
        let end = doc.line_range(block.lines.end - 1).end;
        // the newline of the last line goes with the table
        let end = (end + 1).min(text.len());
        if start < at {
            continue;
        }
        out.push_str(&inline.paint(at..start));
        out.push_str(&table::format_table(&inline, cells));
        at = end;
    }
    out.push_str(&inline.paint(at..text.len()));
    out
}

/// The lines of the code of the blocks with a language, highlighted, by
/// the start of each line.  The lines are colored with `code_block`
/// after it, as md.pm does.
fn highlighted(doc: &Document, highlight: &dyn Highlight) -> HashMap<usize, String> {
    let mut replaced = HashMap::new();
    for block in doc.blocks() {
        let BlockKind::CodeBlock { info } = &block.kind else {
            continue;
        };
        let Some(lang) = info.split_whitespace().next() else {
            continue;
        };
        let lines: Vec<_> = block
            .lines
            .clone()
            .map(|n| doc.line_range(n))
            .filter(|r| {
                doc.spans()
                    .iter()
                    .any(|s| s.role == Role::CodeBlock && s.range == *r)
            })
            .collect();
        if lines.is_empty() {
            continue;
        }
        let code: String = lines
            .iter()
            .map(|r| format!("{}\n", &doc.text()[r.clone()]))
            .collect();
        let Some(colored) = highlight.highlight(lang, &code) else {
            continue;
        };
        let colored: Vec<_> = colored.lines().collect();
        if colored.len() != lines.len() {
            continue;
        }
        for (r, line) in lines.iter().zip(colored) {
            replaced.insert(r.start, line.to_string());
        }
    }
    replaced
}
