//! Color and format Markdown for the terminal, from the positions in the
//! source that the parse gives.  The text keeps its look: the colors and
//! the formatting are put on the source, not drawn from a tree.
#![forbid(unsafe_code)]

mod parse;
mod role;

pub use parse::{Block, BlockKind, Document, ParseOptions, Span};
pub use role::Role;
