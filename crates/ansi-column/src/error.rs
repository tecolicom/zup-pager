use std::fmt;

/// An error in the settings, or in laying them out
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnError {
    /// A border style not known
    UnknownStyle(String),
    /// A part of a border style other than t, b, l, r, c, n, s, w and e
    UnknownPart(String),
    /// An inset which is not one or two numbers
    BadInset(String),
    /// A mark not known
    UnknownMark(String),
    /// The panes have no room for the text
    NotEnoughSpace,
    /// The pages have no room for the text
    NotEnoughHeight,
}

impl fmt::Display for ColumnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ColumnError::UnknownStyle(s) => write!(f, "{s}: Unknown style."),
            ColumnError::UnknownPart(s) => write!(f, "{s}: Unknown border part."),
            ColumnError::BadInset(s) => write!(f, "{s}: Invalid inset."),
            ColumnError::UnknownMark(s) => write!(f, "{s}: unknown mark"),
            ColumnError::NotEnoughSpace => write!(f, "Not enough space."),
            ColumnError::NotEnoughHeight => write!(f, "Not enough height."),
        }
    }
}

impl std::error::Error for ColumnError {}
