//! Joining folded lines.

use crate::seq::{is_introducer, leading_seq};
use crate::tables;
use crate::width::contains;

/// What ends a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnd {
    /// Any newline: LF, CRLF, CR, VT, FF, NEL and the separators
    #[default]
    Any,
    CarriageReturn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfoldOptions {
    pub line_end: LineEnd,
    /// Put between a wide character and an alphabet.
    pub interscript: String,
}

impl Default for UnfoldOptions {
    fn default() -> Self {
        UnfoldOptions {
            line_end: LineEnd::Any,
            interscript: " ".into(),
        }
    }
}

fn is_newline(c: char) -> bool {
    matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

impl LineEnd {
    /// The length of a line end at the head.
    fn length(self, s: &str) -> Option<usize> {
        let c = s.chars().next()?;
        match self {
            LineEnd::Any if s.starts_with("\r\n") => Some(2),
            LineEnd::Any => is_newline(c).then_some(c.len_utf8()),
            LineEnd::CarriageReturn => (c == '\r').then_some(1),
        }
    }
}

/// Join lines.  A line break is removed with the indent after it.  A
/// space is put in its place unless the characters next to it are of a
/// script written without spaces.  A line break without text on both
/// sides, such as an empty line, is left as it is.
pub fn unfold(text: &str, options: &UnfoldOptions) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        if is_introducer(c)
            && let Some((_, seq)) = leading_seq(&text[at..])
        {
            out.push_str(seq);
            at += seq.len();
            continue;
        }
        out.push(c);
        at += c.len_utf8();
        if !is_char(c) {
            continue;
        }
        let mut end = at;
        while let Some(m) = text[end..]
            .chars()
            .next()
            .filter(|&m| contains(tables::MARK, m))
        {
            end += m.len_utf8();
        }
        let before = gap(&text[end..]);
        let Some(newline) = options.line_end.length(&text[end + before.len()..]) else {
            continue;
        };
        let indent = gap(&text[end + before.len() + newline..]);
        let next = end + before.len() + newline + indent.len();
        let Some(next_char) = text[next..].chars().next().filter(|&c| is_char(c)) else {
            continue;
        };
        out.push_str(&text[at..end]);
        // A space at the end of the line is that of the original text,
        // which the folding left there.
        if push_sequences(&mut out, before) {
            out.push(' ');
        } else {
            out.push_str(joint(c, next_char, &options.interscript));
        }
        push_sequences(&mut out, indent);
        at = next;
    }
    out
}

/// A character to be looked at, with marks after it left out.
fn is_char(c: char) -> bool {
    !(matches!(c, ' ' | '\t' | '\x1b') || is_newline(c) || contains(tables::MARK, c))
}

/// Sequences, spaces and tabs at the head.
fn gap(s: &str) -> &str {
    let mut len = 0;
    loop {
        if s[len..].starts_with([' ', '\t']) {
            len += 1;
        } else if let Some((_, seq)) = leading_seq(&s[len..]) {
            len += seq.len();
        } else {
            return &s[..len];
        }
    }
}

/// Put the sequences in the gap, and tell if there were spaces too.
fn push_sequences(out: &mut String, gap: &str) -> bool {
    let mut spaces = false;
    let mut rest = gap;
    while !rest.is_empty() {
        let len = match leading_seq(rest) {
            Some((_, seq)) => {
                out.push_str(seq);
                seq.len()
            }
            None => {
                spaces = true;
                1
            }
        };
        rest = &rest[len..];
    }
    spaces
}

/// Symbols written without spaces next to wide characters: ‥ …
fn is_concat_symbol(c: char) -> bool {
    matches!(c, '\u{2025}' | '\u{2026}')
}

/// The string between two characters.  After wide punctuation, natural
/// Japanese has priority over Korean.
fn joint(last: char, next: char, interscript: &str) -> &str {
    if contains(tables::CONCAT_PUNCTUATION, last) {
        return "";
    }
    if contains(tables::HANGUL, last) || contains(tables::HANGUL, next) {
        return " ";
    }
    if contains(tables::CONCAT_PUNCTUATION, next) {
        return "";
    }
    match (
        contains(tables::CONCAT_SCRIPT, last),
        contains(tables::CONCAT_SCRIPT, next),
    ) {
        (false, false) => " ",
        (true, true) => "",
        _ if is_concat_symbol(last) || is_concat_symbol(next) => "",
        _ => interscript,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_by_script() {
        let u = |s| unfold(s, &UnfoldOptions::default());
        assert_eq!(
            u("日本\n語です\nabc\ndef 漢\nabc"),
            "日本語です abc def 漢 abc"
        );
        assert_eq!(u("한국\n어"), "한국 어");
        assert_eq!(u("one\n\ntwo\n"), "one\n\ntwo\n");
        assert_eq!(u("\x1b[31m日本\x1b[m\n  語"), "\x1b[31m日本\x1b[m語");
    }

    #[test]
    fn options() {
        let o = UnfoldOptions {
            interscript: String::new(),
            ..Default::default()
        };
        assert_eq!(unfold("漢\nabc", &o), "漢abc");
        let o = UnfoldOptions {
            line_end: LineEnd::CarriageReturn,
            ..Default::default()
        };
        assert_eq!(unfold("a\rb\nc", &o), "a b\nc");
    }
}
