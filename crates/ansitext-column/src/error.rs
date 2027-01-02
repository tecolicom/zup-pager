use std::fmt;

/// An error in the settings, or in laying them out
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnError {
    /// A border style not known
    UnknownStyle(String),
    /// A part of a border style other than t, b, l, r, c, n, s, w and e
    UnknownPart(String),
    /// Two numbers of the gap in a border style
    ManyGaps(String),
    /// A gap over 1000 in a border style
    GapTooLarge(String),
    /// An inset which is not one to four numbers
    BadInset(String),
    /// A mark not known
    UnknownMark(String),
    /// The panes have no room for the text
    NotEnoughSpace,
    /// The pages have no room for the text
    NotEnoughHeight,
    /// The layout needs all the text: it is not made a few lines at a time
    NotStreamable,
    /// A setting of the folding the width of the panes cannot take
    Fold(ansitext::FoldError),
    /// An item format which is not PRE%sPOST
    BadFormat(String),
}

impl fmt::Display for ColumnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ColumnError::UnknownStyle(s) => write!(f, "{s}: Unknown style."),
            ColumnError::UnknownPart(s) => write!(f, "{s}: Unknown border part."),
            ColumnError::ManyGaps(s) => write!(f, "{s}: More than one gap of the border."),
            ColumnError::GapTooLarge(s) => write!(f, "{s}: The gap of the border is too large."),
            ColumnError::BadInset(s) => write!(f, "{s}: Invalid inset."),
            ColumnError::UnknownMark(s) => write!(f, "{s}: unknown mark"),
            ColumnError::NotEnoughSpace => write!(f, "Not enough space."),
            ColumnError::NotEnoughHeight => write!(f, "Not enough height."),
            ColumnError::NotStreamable => write!(f, "the layout needs all the text"),
            ColumnError::Fold(e) => write!(f, "{e}"),
            ColumnError::BadFormat(s) => write!(f, "{s}: only a format of one %s is supported."),
        }
    }
}

impl std::error::Error for ColumnError {}
