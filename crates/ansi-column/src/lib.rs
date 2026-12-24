//! Lay out text with ANSI sequences and wide characters in columns.

#![forbid(unsafe_code)]

mod border;
mod error;
mod styles;

pub use border::{Border, Place, border_styles};
pub use error::ColumnError;
