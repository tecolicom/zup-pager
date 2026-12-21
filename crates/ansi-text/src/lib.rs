//! Fold, measure and cut text with ANSI sequences and East Asian characters.

#![forbid(unsafe_code)]
#![allow(dead_code)] // until fold uses them

mod seq;
mod tables;
mod width;

pub use seq::{SeqKind, Token, leading_seq, strip_sequences, tokens};
pub use width::Ambiguous;
