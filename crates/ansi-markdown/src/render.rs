//! The drawing of a document at a level.

use crate::inline::Inline;
use crate::parse::{BlockKind, Document};
use crate::role::Role;
use crate::settings::{Level, Settings};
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
    let inline = Inline {
        doc,
        settings,
        level,
        replaced: highlighted(doc, highlight),
    };
    inline.paint(0..doc.text().len())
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
