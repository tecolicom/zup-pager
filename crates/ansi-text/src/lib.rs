//! Fold, measure and cut text with ANSI sequences and East Asian characters.

#![forbid(unsafe_code)]
#![allow(dead_code)] // until all are used

mod buffer;
mod chops;
mod fold;
mod kinsoku;
mod options;
mod seq;
mod tables;
mod width;

pub use chops::Chops;
pub use fold::{Folded, Folder, Line, display_width};
pub use options::{Boundary, Discard, FoldError, FoldOptions, Linebreak, Width};
pub use seq::{SeqKind, Token, leading_seq, strip_sequences, tokens};
pub use width::Ambiguous;
