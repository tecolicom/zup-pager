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

/// The marks of `--intact` in the lines: what keeps lines together
pub mod intact {
    /// What joins the lines kept intact into one line
    pub const SEP: char = '\x1f';
    /// What joins the lines of a group, which are kept in one pane, and
    /// the mark of every line of it but the first
    pub const GROUP: char = '\x1d';
    /// The mark of the first line of a group
    pub const GROUP_FIRST: char = '\x1e';
    /// All the marks
    pub const ALL: [char; 3] = [SEP, GROUP, GROUP_FIRST];
}

pub use border::{Border, Place, border_styles};
pub use document::Document;
pub use error::ColumnError;
pub use label::{Label, Labels, Marks};
pub use layout::{Column, Geometry, Group, Layout, geometry, layout};
pub use render::Window;
pub use settings::{Colors, Fillup, LineStyle, Settings};
pub use stream::Stream;
