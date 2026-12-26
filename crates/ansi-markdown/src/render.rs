//! The drawing of a document at a level.

use crate::inline::Inline;
use crate::parse::Document;
use crate::settings::{Level, Settings};

/// The highlighter of the code of a fenced block.
pub trait Highlight {
    /// The code colored, or None when the language is not known.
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
    _highlight: &dyn Highlight,
) -> String {
    if level == Level::Source {
        return doc.text().to_string();
    }
    let inline = Inline {
        doc,
        settings,
        level,
    };
    inline.paint(0..doc.text().len())
}
