//! Fold, measure and cut text with ANSI sequences and East Asian characters.

#![forbid(unsafe_code)]

#[allow(dead_code)] // until every table is used
mod tables;
mod width;

pub use width::Ambiguous;
