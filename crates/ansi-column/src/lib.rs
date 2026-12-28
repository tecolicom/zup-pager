//! Lay out text with ANSI sequences and wide characters in columns.

#![forbid(unsafe_code)]

mod border;
mod document;
mod error;
mod label;
mod layout;
mod render;
mod settings;
mod stream;
mod styles;
pub mod table;

pub use border::{Border, Place, border_styles};
pub use document::Document;
pub use error::ColumnError;
pub use label::{Label, Labels, Marks};
pub use layout::{Column, Geometry, Group, Layout, geometry, layout};
pub use render::Window;
pub use settings::{Colors, Fillup, LineStyle, Settings};
pub use stream::Stream;
