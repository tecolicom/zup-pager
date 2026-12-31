//! The size of the terminal.

/// Where the size of the terminal comes from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tty,
    Columns,
    Default,
}

impl Source {
    /// The name in the debug output of nup
    pub fn name(self) -> &'static str {
        match self {
            Source::Tty => "tty",
            Source::Columns => "COLUMNS",
            Source::Default => "default",
        }
    }
}

/// The columns and the lines of the terminal, and where they come
/// from: `/dev/tty`, or else `COLUMNS` and `LINES`, or else 80x24.
/// `ANSITEXT_NO_TTY` (not empty) stops looking at `/dev/tty`, for tests.
pub fn term_size_source(get_env: impl Fn(&str) -> Option<String>) -> ((usize, usize), Source) {
    let no_tty = get_env("ANSITEXT_NO_TTY").is_some_and(|v| !v.is_empty());
    if !no_tty
        && let Ok(tty) = std::fs::File::open("/dev/tty")
        && let Some((w, h)) = terminal_size::terminal_size_of(&tty)
        && w.0 > 0
        && h.0 > 0
    {
        return ((w.0 as usize, h.0 as usize), Source::Tty);
    }
    let num = |k: &str| {
        get_env(k)
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
    };
    let (w, h) = (num("COLUMNS"), num("LINES"));
    let source = if w.is_some() {
        Source::Columns
    } else {
        Source::Default
    };
    ((w.unwrap_or(80), h.unwrap_or(24)), source)
}

/// The columns and the lines of the terminal, as [`term_size_source`]
pub fn term_size(get_env: impl Fn(&str) -> Option<String>) -> (usize, usize) {
    term_size_source(get_env).0
}
