//! What moves over the folding point: words and prohibited characters.
//!
//! The functions look at the end of the folded part or the head of the
//! rest, and tell how much is to be moved.

use crate::fold::{is_grapheme_boundary, pwidth};
use crate::options::Boundary;
use crate::seq::{SeqKind, is_introducer, leading_seq};
use crate::tables;
use crate::width::{Ambiguous, contains};

/// A character of a word, and a backspace after it if any, at the head.
fn word_unit(s: &str, table: tables::Ranges) -> Option<usize> {
    let c = s.chars().next().filter(|&c| contains(table, c))?;
    let len = c.len_utf8();
    Some(if s[len..].starts_with('\x08') {
        len + 1
    } else {
        len
    })
}

fn word_table(boundary: Boundary) -> Option<tables::Ranges> {
    match boundary {
        Boundary::None => None,
        Boundary::Word => Some(tables::WORD),
        Boundary::Space => Some(tables::NONBREAKING),
    }
}

/// If there is a word at the head.
pub(crate) fn begins_with_word(s: &str, boundary: Boundary) -> bool {
    word_table(boundary).is_some_and(|table| word_unit(s, table).is_some())
}

/// If the word at the head is within the width.  It does not look at all
/// of a long word, which would be done again for every line.
pub(crate) fn word_fits(s: &str, boundary: Boundary, width: usize, ambiguous: Ambiguous) -> bool {
    let Some(table) = word_table(boundary) else {
        return false;
    };
    let mut limit = width.saturating_mul(2).saturating_add(16);
    let mut len = 0;
    loop {
        while len < limit {
            let Some(n) = word_unit(&s[len..], table) else {
                return pwidth(&s[..len], ambiguous) <= width;
            };
            len += n;
        }
        // The whole word is as wide as this part, or wider, if the part is
        // divided from the rest and has no beginning of a sequence.
        let mut cut = len;
        while !is_grapheme_boundary(s, cut) || s[cut..].starts_with('\x08') {
            cut = s.floor_char_boundary(cut - 1);
        }
        let part = &s[..cut];
        if !part.contains(is_control_introducer) && pwidth(part, ambiguous) > width {
            return false;
        }
        limit = limit.saturating_mul(2);
    }
}

/// Where the word at the end begins.
pub(crate) fn trailing_word(s: &str, boundary: Boundary) -> Option<usize> {
    let table = word_table(boundary)?;
    // not to take the final character of a sequence as a part of the word
    let mut tail = 0;
    while let Some(i) = s[tail..].find(is_control_introducer) {
        match leading_seq(&s[tail + i..]) {
            Some((_, seq)) => tail += i + seq.len(),
            None => break,
        }
    }
    let mut start = None;
    let mut end = s.len();
    while end > tail {
        let unit = s[tail..end].strip_suffix('\x08').unwrap_or(&s[tail..end]);
        let Some(c) = unit.chars().next_back().filter(|&c| contains(table, c)) else {
            break;
        };
        end = tail + unit.len() - c.len_utf8();
        // do not separate combining characters from their base
        if !(contains(tables::MARK, c) || matches!(c, '\u{200c}' | '\u{200d}')) {
            start = Some(end);
        }
    }
    // "." of the original does not go over a newline
    start.filter(|&at| !s[tail..at].contains('\n'))
}

/// ESC, CSI, DCS, SOS, OSC, PM and APC
fn is_control_introducer(c: char) -> bool {
    is_introducer(c) && !matches!(c, '\u{91}'..='\u{97}' | '\u{99}' | '\u{9a}' | '\u{9c}')
}

/// Characters to be sent to the next line.
pub(crate) struct Runout {
    /// The colors just before them begin here, and go with them.
    pub start: usize,
    pub colors: usize,
    pub text: usize,
}

pub(crate) fn trailing_runout(s: &str) -> Option<Runout> {
    let mut text = s.len();
    let mut next = None;
    loop {
        let head = &s[..text];
        // struck over by the same character
        let base = head.trim_end_matches('\x08');
        let bs = head.len() - base.len();
        let Some(c) = base
            .chars()
            .next_back()
            .filter(|&c| contains(tables::PROHIBIT_END, c))
        else {
            break;
        };
        if bs > 0 && !(bs <= 2 && next == Some(c)) {
            break;
        }
        text = base.len() - c.len_utf8();
        next = Some(c);
    }
    next?;

    let mut start = text;
    let mut colors = 0;
    let mut at = text;
    let mut count = 0;
    while let Some(color) = trailing_color(&s[..at]) {
        at -= color.len();
        count += 1;
        if !matches!(leading_seq(color), Some((SeqKind::Reset, _))) {
            (start, colors) = (at, count);
        }
    }
    Some(Runout {
        start,
        colors,
        text,
    })
}

/// SGR at the end.
fn trailing_color(s: &str) -> Option<&str> {
    let body = s.strip_suffix('m')?;
    let head = body.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, ':' | ';'));
    head.strip_suffix("\x1b[").map(|before| &s[before.len()..])
}

/// A character to be brought from the next line, with the sequences
/// around it.
pub(crate) struct Runin<'a> {
    pub color: &'a str,
    pub text: &'a str,
    pub has_reset: bool,
    pub len: usize,
}

pub(crate) fn leading_runin(s: &str) -> Option<Runin<'_>> {
    let mut at = 0;
    while let Some((SeqKind::Color | SeqKind::Reset, seq)) = leading_seq(&s[at..]) {
        at += seq.len();
    }
    let color = &s[..at];
    let body = &s[at..];
    let first = body.chars().next()?;
    let len = if contains(tables::PROHIBIT_HEAD, first) || contains(tables::SPACE_SEPARATOR, first)
    {
        first.len_utf8()
    } else {
        tables::PROHIBIT_HEAD_SEQ
            .iter()
            .find(|seq| body.starts_with(**seq))?
            .len()
    };
    let text = &body[..len];
    at += len;
    // struck over by the same character
    loop {
        let rest = &s[at..];
        let bs = rest.len() - rest.trim_start_matches('\x08').len();
        if !(1..=2).contains(&bs) || !rest[bs..].starts_with(text) {
            break;
        }
        at += bs + len;
    }
    let after = &s[at..];
    let mut reset = crate::fold::seq_span(after, SeqKind::Erase);
    let resets = crate::fold::seq_span(&after[reset..], SeqKind::Reset);
    if resets > 0 {
        reset += resets;
        reset += crate::fold::seq_span(&after[reset..], SeqKind::Erase);
        at += reset;
    }
    Some(Runin {
        color,
        text,
        has_reset: resets > 0,
        len: at,
    })
}
