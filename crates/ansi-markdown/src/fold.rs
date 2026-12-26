//! The lines folded, as `--fold-by` of md.pm folds them with ansifold:
//! the later lines of a list item, a definition or a quote have the
//! marks of the quotes, and spaces in the place of the rest.

use crate::settings::Settings;
use ansi_text::{Boundary, FoldOptions, Folder, Indent, KeepIndent, Linebreak, Width};

const SGR: &str = r"(?:\x1b\[[\d:;]*[mK])*";
const SGR_END: &str = r"(?:\x1b\[[0;]*[mK])*";
const LIST_MARKER: &str = r"(?:[*+-]|(?:\d+|#)[.)])";

/// `{AUTOINDENT}` of md.pm
fn autoindent() -> String {
    let quote_marks = format!(r"(?:{SGR}>[\x20\t]?)*{SGR_END}");
    let def_mark = format!(r"{SGR}[:~]{SGR_END}");
    let item_mark = format!(r"(?:{LIST_MARKER}|{def_mark})");
    format!(r"^[\x20\t]*(?<q>{quote_marks})(?:[\x20\t]*{item_mark}[\x20\t]+|[\x20\t]+)?")
}

pub(crate) struct LineFolder {
    indent: Indent,
    options: FoldOptions,
}

impl LineFolder {
    pub fn new(s: &Settings) -> LineFolder {
        let mut o = FoldOptions::new(Width::Columns(s.fold_width.max(1)));
        o.boundary = match s.fold_boundary.as_str() {
            "space" => Boundary::Space,
            "none" => Boundary::None,
            _ => Boundary::Word,
        };
        o.linebreak = Linebreak {
            runin: true,
            runout: true,
        };
        o.trim = true;
        o.runin = s.fold_runin;
        o.runout = s.fold_runout;
        let indent = Indent::new(&autoindent(), Some(KeepIndent::Named), " ")
            .unwrap_or_else(|e| panic!("AUTOINDENT: {e}"));
        LineFolder { indent, options: o }
    }

    /// The lines of a line folded.
    pub fn fold(&self, line: &str) -> Vec<String> {
        let mut o = self.options.clone();
        o.prefix = self
            .indent
            .prefix(line, o.width)
            .ok()
            .flatten()
            .unwrap_or_default();
        match Folder::new(o) {
            Ok(folder) => {
                let lines: Vec<String> = folder
                    .chops(line)
                    .filter_map(Result::ok)
                    .map(|l| l.text)
                    .collect();
                if lines.is_empty() {
                    vec![String::new()]
                } else {
                    lines
                }
            }
            Err(_) => vec![line.to_string()],
        }
    }
}
