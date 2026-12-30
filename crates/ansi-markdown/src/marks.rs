//! What the lines of Markdown begin with, as md.pm matches them

/// Perl's `\h`
pub(crate) use ansi_text::is_hspace as is_h;

/// What follows the list marker at the start, `[*+-]|(?:\d+|#)[.)]`, or
/// none when there is none
pub(crate) fn list_marker(s: &str) -> Option<&str> {
    if let Some(r) = s.strip_prefix(['*', '+', '-']) {
        return Some(r);
    }
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let r = if digits > 0 {
        &s[digits..]
    } else {
        s.strip_prefix('#')?
    };
    r.strip_prefix(['.', ')'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_markers() {
        for (s, rest) in [
            ("- a", Some(" a")),
            ("* a", Some(" a")),
            ("+", Some("")),
            ("1. a", Some(" a")),
            ("12) a", Some(" a")),
            ("#. a", Some(" a")),
            ("1 a", None),
            (". a", None),
            ("#a", None),
            (" - a", None),
            ("a", None),
        ] {
            assert_eq!(list_marker(s), rest, "{s:?}");
        }
    }
}
