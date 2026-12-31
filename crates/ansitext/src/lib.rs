//! Fold, measure and cut text with ANSI sequences and East Asian characters.
//!
//! The results are those of the Perl module `Text::ANSI::Fold`.  See
//! [`Folder`] first.

#![forbid(unsafe_code)]

mod buffer;
mod chops;
mod fold;
mod indent;
mod kinsoku;
mod options;
mod seq;
mod substr;
mod tables;
mod unfold;
mod width;

pub use chops::Chops;
pub use fold::{Folded, Folder, Line, display_width};
pub use indent::{Indent, KeepIndent};
pub use options::{Boundary, Discard, FoldError, FoldOptions, Linebreak, Width};
pub use seq::{SeqKind, Token, leading_seq, strip_sequences, tokens};
pub use substr::{replace_substr, substr};
pub use tables::UNICODE_VERSION;
pub use unfold::{LineEnd, UnfoldOptions, unfold};
pub use width::Ambiguous;

/// Perl's `\h`: a space or the tab, not an end of a line
pub fn is_hspace(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

/// The examples in docs/development.ja.md
#[cfg(doctest)]
#[doc = include_str!("../../../docs/development.ja.md")]
struct Readme;
