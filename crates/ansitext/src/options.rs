//! The settings of folding.

use crate::width::Ambiguous;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Columns(usize),
    /// Do not fold.  A line ends only at a newline and the like.
    Unlimited,
}

/// Where a line is not folded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Boundary {
    /// Fold anywhere.
    #[default]
    None,
    /// Not in a word: letters and digits of the scripts written with
    /// spaces between words, the marks inside it (`3.1415`, `that's`,
    /// `12:30`), and what is next to a no-break space.
    Word,
    /// Not between any characters but spaces and wide characters.
    Space,
}

/// Japanese line breaking rules (kinsoku).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Linebreak {
    /// Bring closing brackets and the like at the head of the next line
    /// into this line.
    pub runin: bool,
    /// Send opening brackets at the end of this line to the next.
    pub runout: bool,
}

/// Sequences to be removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Discard {
    /// Erase line
    pub el: bool,
    /// Operating system commands
    pub osc: bool,
    /// All control strings, OSC included
    pub control: bool,
}

/// The settings.  The names and the defaults are those of the Perl
/// module `Text::ANSI::Fold`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldOptions {
    pub width: Width,
    /// Fill lines up to the width with `padchar`.
    pub padding: bool,
    pub padchar: char,
    /// Remove spaces at the end of a folded line.
    pub trim: bool,
    pub boundary: Boundary,
    /// String put at the head of the second and later lines.
    pub prefix: String,
    pub ambiguous: Ambiguous,
    /// Columns kept free at the right, for run-in characters.
    pub margin: usize,
    pub linebreak: Linebreak,
    /// The widest run-in.
    pub runin: usize,
    /// The widest run-out.
    pub runout: usize,
    /// Expand tabs.
    pub expand: bool,
    pub tabstop: usize,
    pub tabhead: char,
    pub tabspace: char,
    pub discard: Discard,
    /// Fold in the middle of a wide character, which is replaced by
    /// `lefthalf` and `righthalf`.
    pub splitwide: bool,
    pub lefthalf: char,
    pub righthalf: char,
}

impl FoldOptions {
    pub fn new(width: Width) -> Self {
        FoldOptions {
            width,
            padding: false,
            padchar: ' ',
            trim: false,
            boundary: Boundary::None,
            prefix: String::new(),
            ambiguous: Ambiguous::Narrow,
            margin: 0,
            linebreak: Linebreak::default(),
            runin: 2,
            runout: 2,
            expand: false,
            tabstop: 8,
            tabhead: ' ',
            tabspace: ' ',
            discard: Discard::default(),
            splitwide: false,
            lefthalf: '\u{a0}',
            righthalf: '\u{a0}',
        }
    }

    /// Set `tabhead` and `tabspace` by the name of a style such as
    /// `shade`, or by two names as in `needle,space`.
    pub fn tabstyle(mut self, name: &str) -> Result<Self, FoldError> {
        let mut words = name
            .split(|c: char| !(c == '-' || c == '_' || c.is_alphanumeric()))
            .filter(|w| !w.is_empty());
        let find = |word: &str| {
            TABSTYLE
                .iter()
                .find(|style| style.0 == word)
                .ok_or_else(|| FoldError::UnknownTabstyle(word.to_string()))
        };
        let head = words
            .next()
            .ok_or_else(|| FoldError::UnknownTabstyle(name.to_string()))?;
        self.tabhead = find(head)?.1;
        self.tabspace = find(words.next().unwrap_or(head))?.2;
        Ok(self)
    }
}

pub(crate) const MAX_TABSTOP: usize = 1 << 20;

/// Name, the first character and the rest
const TABSTYLE: &[(&str, char, char)] = &[
    ("arrow", '\u{2192}', '\u{2192}'),
    ("bar", '\u{257a}', '\u{2500}'),
    ("blank", '\u{2423}', '\u{2423}'),
    ("block", '\u{2582}', '\u{2581}'),
    ("circle-arrow", '\u{27b2}', '\u{27b2}'),
    ("cuneiform", '\u{122f0}', '\u{122f0}'),
    ("curved-arrow", '\u{27a5}', '\u{27a5}'),
    ("dash", '\u{257a}', '\u{254c}'),
    ("dot", '.', '.'),
    ("double-arrow", '\u{21d2}', '\u{21d2}'),
    ("emspace", '\u{2003}', '\u{2003}'),
    ("harpoon", '\u{21c0}', '\u{21c0}'),
    ("middle-dot", '\u{b7}', '\u{b7}'),
    ("needle", '\u{257a}', '\u{2500}'),
    ("pin", '\u{257a}', '\u{2500}'),
    ("shade", '\u{2592}', '\u{2591}'),
    ("shadow-arrow", '\u{27ae}', '\u{27ae}'),
    ("space", ' ', ' '),
    ("squat-arrow", '\u{27a7}', '\u{27a7}'),
    ("squiggle", '\u{21dd}', '\u{21dd}'),
    ("symbol", '\u{2409}', '\u{2420}'),
    ("triangle", '\u{25b8}', '\u{25b9}'),
    ("triple-arrow", '\u{21db}', '\u{21db}'),
    ("wave-arrow", '\u{219d}', '\u{219d}'),
    ("white-arrow", '\u{21e8}', '\u{21e8}'),
];

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FoldError {
    /// The margin leaves no room in the width.
    MarginTooBig,
    /// The tab stop is 0 or too large.
    InvalidTabstop,
    /// `tabhead` or `tabspace` is a tab, which is to be expanded.
    TabInTab,
    UnknownTabstyle(String),
    /// Nothing but the prefix fits in the width.
    NoProgress,
}

impl fmt::Display for FoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FoldError::MarginTooBig => write!(f, "no room is left in the width"),
            FoldError::InvalidTabstop => write!(f, "invalid tab stop"),
            FoldError::TabInTab => write!(f, "a tab cannot be expanded to tabs"),
            FoldError::UnknownTabstyle(name) => write!(f, "{name}: unknown tab style"),
            FoldError::NoProgress => write!(f, "no text fits in the width after the prefix"),
        }
    }
}

impl std::error::Error for FoldError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_tabs() {
        let new = |o| crate::Folder::new(o).map(|_| ());
        let o = FoldOptions::new(Width::Columns(8));
        for tabstop in [0, usize::MAX, i64::MAX as usize] {
            assert_eq!(
                new(FoldOptions {
                    tabstop,
                    ..o.clone()
                }),
                Err(FoldError::InvalidTabstop)
            );
        }
        // a tab in the place of a tab would be expanded again, forever
        let tab = FoldOptions {
            tabhead: '\t',
            ..o.clone()
        };
        assert_eq!(new(tab.clone()), Ok(()));
        assert_eq!(
            new(FoldOptions {
                expand: true,
                ..tab
            }),
            Err(FoldError::TabInTab)
        );
        let tab = FoldOptions {
            tabspace: '\t',
            expand: true,
            ..o
        };
        assert_eq!(new(tab), Err(FoldError::TabInTab));
    }

    #[test]
    fn defaults() {
        let o = FoldOptions::new(Width::Columns(80));
        assert_eq!((o.runin, o.runout, o.tabstop, o.margin), (2, 2, 8, 0));
        assert_eq!((o.padchar, o.tabhead, o.tabspace), (' ', ' ', ' '));
        assert_eq!((o.lefthalf, o.righthalf), ('\u{a0}', '\u{a0}'));
    }

    #[test]
    fn tabstyle() {
        let o = FoldOptions::new(Width::Columns(8));
        let s = o.clone().tabstyle("shade").unwrap();
        assert_eq!((s.tabhead, s.tabspace), ('\u{2592}', '\u{2591}'));
        let s = o.clone().tabstyle("needle,dot").unwrap();
        assert_eq!((s.tabhead, s.tabspace), ('\u{257a}', '.'));
        for bad in ["nope", "dot,nope", ""] {
            assert!(
                matches!(o.clone().tabstyle(bad), Err(FoldError::UnknownTabstyle(_))),
                "{bad}"
            );
        }
    }
}
