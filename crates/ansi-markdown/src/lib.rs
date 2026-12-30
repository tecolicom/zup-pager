//! Color and format Markdown for the terminal, from the positions in the
//! source that the parse gives.  The text keeps its look: the colors and
//! the formatting are put on the source, not drawn from a tree.
#![forbid(unsafe_code)]

mod colormap;
mod fold;
mod image;
mod inline;
mod keep;
mod marks;
mod parse;
mod refill;
mod render;
mod role;
mod settings;
mod table;

pub use colormap::{Colormap, HIDE, LABELS, Mode};
pub use image::{ImageSettings, local_path};
pub use parse::{Block, BlockKind, Document, ParseOptions, Span};
pub use render::{Highlight, NoHighlight, render, render_lines};
pub use role::Role;
pub use settings::{Keep, KeepTable, Level, Omit, RefillMode, Settings, SettingsError, TableStyle};
