//! The size of the terminal.

/// The columns and the lines of the terminal: of `/dev/tty`, or else
/// `COLUMNS` and `LINES`, or else 80x24.  `ANSI_RS_NO_TTY` (not empty)
/// stops looking at `/dev/tty`, for tests.
pub fn term_size(get_env: impl Fn(&str) -> Option<String>) -> (usize, usize) {
    let no_tty = get_env("ANSI_RS_NO_TTY").is_some_and(|v| !v.is_empty());
    if !no_tty
        && let Ok(tty) = std::fs::File::open("/dev/tty")
        && let Some((w, h)) = terminal_size::terminal_size_of(&tty)
        && w.0 > 0
        && h.0 > 0
    {
        return (w.0 as usize, h.0 as usize);
    }
    let num = |k: &str| {
        get_env(k)
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
    };
    (num("COLUMNS").unwrap_or(80), num("LINES").unwrap_or(24))
}
