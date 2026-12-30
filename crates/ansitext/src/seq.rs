//! Control sequences (ECMA-48), as the regexes of `Text::ANSI::Fold` read them.

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqKind {
    /// SGR with no parameter but 0: `ESC [ m`, `ESC [ 0 m`
    Reset,
    /// Other SGR
    Color,
    /// Erase line: `ESC [ K`
    Erase,
    /// Other CSI sequences, and any of those introduced by U+009B
    OtherCsi,
    /// Operating system command, such as the hyperlink of OSC 8
    Osc,
    /// DCS, SOS, PM and APC
    ControlString,
}

/// A piece of text or a sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token<'a> {
    Text(&'a str),
    Seq(SeqKind, &'a str),
}

/// The introducer at the head of the string, whether the rest is complete
/// or not.
enum Introducer {
    /// CSI and the length of it
    Csi(usize),
    /// A control string, and if it is OSC
    String(usize, bool),
}

fn introducer(s: &str) -> Option<Introducer> {
    let b = s.as_bytes();
    match b {
        [0x1b, b'[', ..] => Some(Introducer::Csi(2)),
        [0x1b, b']', ..] => Some(Introducer::String(2, true)),
        [0x1b, b'P' | b'^' | b'_' | b'X', ..] => Some(Introducer::String(2, false)),
        // C1 controls in UTF-8
        [0xc2, 0x9b, ..] => Some(Introducer::Csi(2)),
        [0xc2, 0x9d, ..] => Some(Introducer::String(2, true)),
        [0xc2, 0x90 | 0x98 | 0x9e | 0x9f, ..] => Some(Introducer::String(2, false)),
        _ => None,
    }
}

/// The length of the CSI introducer, parameters and intermediates, which
/// is the whole string when the final byte is missing.
fn csi_body(s: &str, head: usize) -> usize {
    let b = s.as_bytes();
    let mut i = head;
    while b.get(i).is_some_and(|c| (0x30..=0x3f).contains(c)) {
        i += 1;
    }
    while b.get(i).is_some_and(|c| (0x20..=0x2f).contains(c)) {
        i += 1;
    }
    i
}

/// If the string is nothing but the beginning of a CSI sequence.
pub(crate) fn is_incomplete_csi(s: &str) -> bool {
    matches!(introducer(s), Some(Introducer::Csi(head)) if csi_body(s, head) == s.len())
}

/// The complete sequence at the head of the string.  There is none if it
/// is cut off.
pub fn leading_seq(s: &str) -> Option<(SeqKind, &str)> {
    match introducer(s)? {
        Introducer::Csi(head) => {
            let body = csi_body(s, head);
            let last = *s.as_bytes().get(body)?;
            if !(0x40..=0x7e).contains(&last) {
                return None;
            }
            let param = &s.as_bytes()[head..body];
            let numeric = s.starts_with('\x1b')
                && param.iter().all(|c| matches!(c, b'0'..=b'9' | b':' | b';'));
            let kind = match last {
                b'm' if numeric && param.iter().all(|c| matches!(c, b'0' | b';')) => SeqKind::Reset,
                b'm' if numeric => SeqKind::Color,
                b'K' if numeric => SeqKind::Erase,
                _ => SeqKind::OtherCsi,
            };
            Some((kind, &s[..=body]))
        }
        Introducer::String(head, osc) => {
            let mut end = None;
            for (i, c) in s[head..].char_indices() {
                let at = head + i;
                end = match c {
                    '\x07' | '\u{9c}' => Some(at + c.len_utf8()),
                    '\x1b' if s[at..].starts_with("\x1b\\") => Some(at + 2),
                    '\0'..='\x06' | '\x0e'..='\x1f' | '\x7f'..='\u{9f}' => return None,
                    _ => continue,
                };
                break;
            }
            let kind = if osc {
                SeqKind::Osc
            } else {
                SeqKind::ControlString
            };
            end.map(|end| (kind, &s[..end]))
        }
    }
}

/// Text and sequences in order.  Joined, they are the string again.
pub fn tokens(s: &str) -> impl Iterator<Item = Token<'_>> {
    let mut rest = s;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        if let Some((kind, seq)) = leading_seq(rest) {
            rest = &rest[seq.len()..];
            return Some(Token::Seq(kind, seq));
        }
        let end = rest
            .char_indices()
            .skip(1)
            .find(|&(i, c)| is_introducer(c) && leading_seq(&rest[i..]).is_some())
            .map_or(rest.len(), |(i, _)| i);
        let (text, next) = rest.split_at(end);
        rest = next;
        Some(Token::Text(text))
    })
}

/// If a sequence can begin with the character.
pub(crate) fn is_introducer(c: char) -> bool {
    c == '\x1b' || ('\u{90}'..='\u{9f}').contains(&c)
}

/// The string without the sequences in it.
pub fn strip_sequences(s: &str) -> Cow<'_, str> {
    if !s.contains(is_introducer) {
        return Cow::Borrowed(s);
    }
    tokens(s)
        .filter_map(|t| match t {
            Token::Text(text) => Some(text),
            Token::Seq(..) => None,
        })
        .collect::<String>()
        .into()
}

/// For OSC 8, if it opens a link or closes it.
pub(crate) fn osc8_opens(seq: &str) -> Option<bool> {
    let body = seq
        .strip_prefix("\x1b]")
        .or_else(|| seq.strip_prefix('\u{9d}'))?;
    let (_, uri) = body.strip_prefix("8;")?.split_once(';')?;
    let uri = uri
        .strip_suffix("\x1b\\")
        .or_else(|| uri.strip_suffix('\u{9c}'))
        .or_else(|| uri.strip_suffix('\x07'))?;
    // the regex of the original does not go over a newline
    (!uri.contains('\n')).then_some(!uri.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        use SeqKind::*;
        for (s, k, n) in [
            ("\x1b[m", Reset, 3),
            ("\x1b[0;0mx", Reset, 6),
            ("\x1b[38;5;9mx", Color, 9),
            ("\x1b[4:3mx", Color, 6),
            ("\x1b[K", Erase, 3),
            ("\x1b[2C", OtherCsi, 4),
            ("\u{9b}2C", OtherCsi, 4),
            ("\u{9b}31m", OtherCsi, 5),
            ("\x1b]8;;u\x1b\\x", Osc, 8),
            ("\x1b]0;t\x07", Osc, 6),
            ("\x1b]a\nb\x07", Osc, 6),
            ("\x1bPq\x1b\\", ControlString, 5),
        ] {
            let (kind, seq) = leading_seq(s).unwrap();
            assert_eq!((kind, seq.len()), (k, n), "{s:?}");
        }
        for s in [
            "",
            "a\x1b[m",
            "\x1b",
            "\x1b[3",
            "\x1b]8;;x",
            "\x1b]a\0b\x07",
        ] {
            assert_eq!(leading_seq(s), None, "{s:?}");
        }
    }

    #[test]
    fn strip() {
        assert_eq!(strip_sequences("a\x1b[31m漢\x1b[m\x1b[3"), "a漢\x1b[3");
        assert_eq!(strip_sequences("abc"), "abc");
    }

    #[test]
    fn tokens_join_to_the_text() {
        let s = "a\x1b[31m漢\x1b\x1b[m\x1b]0;t\x07b\u{9b}3";
        let v: Vec<_> = tokens(s).collect();
        assert_eq!(
            v,
            [
                Token::Text("a"),
                Token::Seq(SeqKind::Color, "\x1b[31m"),
                Token::Text("漢\x1b"),
                Token::Seq(SeqKind::Reset, "\x1b[m"),
                Token::Seq(SeqKind::Osc, "\x1b]0;t\x07"),
                Token::Text("b\u{9b}3"),
            ]
        );
    }

    #[test]
    fn links() {
        assert_eq!(osc8_opens("\x1b]8;;http://x\x1b\\"), Some(true));
        assert_eq!(osc8_opens("\x1b]8;id=1;u\x07"), Some(true));
        assert_eq!(osc8_opens("\x1b]8;;\x1b\\"), Some(false));
        assert_eq!(osc8_opens("\x1b]0;title\x07"), None);
    }
}
