//! What moves over the folding point: words and prohibited characters.
//!
//! The functions look at the end of the folded part or the head of the
//! rest, and tell how much is to be moved.

use crate::fold::{is_grapheme_boundary, pwidth};
use crate::options::Boundary;
use crate::seq::{SeqKind, is_introducer, leading_seq};
use crate::tables;
use crate::width::{Ambiguous, contains};

/// What is taken as a word, and kept in a line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    /// Characters other than spaces
    Space,
    /// Letters and digits
    Plain,
    /// With the marks inside a word, and the characters next to a no-break
    /// space.  One at the folding point is divided from the character on
    /// its other side, which tells what it is: `head` takes any character
    /// at the head of the rest, and `tail` at the end of the folded part.
    Marks { head: bool, tail: bool },
}

/// How a character is taken
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Letter,
    /// next to a no-break space, or one
    Glued,
    /// a mark, with which a word does not begin
    Infix,
}

impl Word {
    /// What to try, in order: a word with marks can be too long for a line.
    pub(crate) fn at(folded: &str, rest: &str, boundary: Boundary) -> &'static [Word] {
        const NONE: Word = Word::Marks {
            head: false,
            tail: false,
        };
        const HEAD: Word = Word::Marks {
            head: true,
            tail: false,
        };
        const TAIL: Word = Word::Marks {
            head: false,
            tail: true,
        };
        match boundary {
            Boundary::None => return &[],
            Boundary::Space => return &[Word::Space],
            Boundary::Word => {}
        }
        let mut before = folded.chars().rev();
        let mut after = rest.chars();
        let (last, first) = (before.next(), after.next());
        if last.is_some_and(is_glue) {
            &[HEAD, Word::Plain]
        } else if first.is_some_and(is_glue) {
            &[TAIL, Word::Plain]
        } else if is_infix(last, first, after.next()) {
            &[HEAD, Word::Plain]
        } else if is_infix(before.next(), last, first) {
            &[TAIL, Word::Plain]
        } else {
            &[NONE, Word::Plain]
        }
    }

    /// `edge` tells that any character is taken here, and `next` the first
    /// character after it other than marks.
    fn part(
        self,
        s: &str,
        at: usize,
        c: char,
        edge: bool,
        next: impl FnOnce() -> Option<char>,
    ) -> Option<Part> {
        match self {
            Word::Space => return contains(tables::NONBREAKING, c).then_some(Part::Letter),
            _ if contains(tables::WORD, c) => return Some(Part::Letter),
            Word::Plain => return None,
            Word::Marks { .. } => {}
        }
        let prev = s[..at].chars().next_back();
        let after = &s[at + c.len_utf8()..];
        if is_glue(c) {
            return Some(Part::Glued);
        }
        if !c.is_whitespace()
            && !c.is_control()
            && (edge || prev.is_some_and(is_glue) || next().is_some_and(is_glue))
        {
            return Some(Part::Glued);
        }
        is_infix(prev, Some(c), after.chars().next()).then_some(Part::Infix)
    }

    /// The length of a character of a word, with a backspace after a
    /// letter, or the marks on another character.
    fn unit(self, s: &str, at: usize) -> Option<usize> {
        let c = s[at..].chars().next()?;
        let len = c.len_utf8();
        let after = &s[at + len..];
        let edge = at == 0 && matches!(self, Word::Marks { head: true, .. });
        let next = || after.chars().find(|&c| !contains(tables::MARK, c));
        Some(match self.part(s, at, c, edge, next)? {
            Part::Letter => len + usize::from(after.starts_with('\x08')),
            Part::Infix => len,
            Part::Glued if is_glue(c) => len,
            Part::Glued => {
                let base = after.trim_start_matches(|c| contains(tables::MARK, c));
                len + after.len() - base.len()
            }
        })
    }

    /// If it is a mark on a character after a no-break space.  Marks of
    /// Thai and others are not letters.
    fn is_mark_after_glue(self, s: &str, at: usize, c: char) -> bool {
        if !matches!(self, Word::Marks { .. }) || !contains(tables::MARK, c) {
            return false;
        }
        let base = s[..at].trim_end_matches(|c| contains(tables::MARK, c));
        let mut before = base.chars().rev();
        match before.next() {
            Some(c) if is_glue(c) => true,
            Some(c) if c.is_whitespace() || c.is_control() => false,
            _ => before.next().is_some_and(is_glue),
        }
    }
}

/// No-break spaces: the characters on both sides stay together.
pub(crate) fn is_glue(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{2060}')
}

/// A mark inside a word: 3.1415, foo.txt, that's, 1,234, 12:30, and the
/// middle dot of Catalan.
fn is_infix(prev: Option<char>, mark: Option<char>, next: Option<char>) -> bool {
    let (Some(prev), Some(mark), Some(next)) = (prev, mark, next) else {
        return false;
    };
    let table = match mark {
        '.' | '\'' | '\u{2019}' => tables::WORD,
        ',' | ':' => tables::DIGIT,
        '\u{b7}' => tables::LATIN,
        _ => return false,
    };
    contains(table, prev) && contains(table, next)
}

/// If there is a word at the head.
pub(crate) fn begins_with_word(s: &str, word: Word) -> bool {
    word.unit(s, 0).is_some()
}

/// If the word at the head is within the width.  It does not look at all
/// of a long word, which would be done again for every line.
pub(crate) fn word_fits(s: &str, word: Word, width: usize, ambiguous: Ambiguous) -> bool {
    let mut limit = width.saturating_mul(2).saturating_add(16);
    let mut len = 0;
    loop {
        while len < limit {
            let Some(n) = word.unit(s, len) else {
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
pub(crate) fn trailing_word(s: &str, word: Word) -> Option<usize> {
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
    // The first character after `end` other than marks, and if the marks
    // before `end` are on a character after a no-break space: not to look
    // at all of the marks again for each of them
    let mut next = None;
    let mut on_glued = None;
    while end > tail {
        let unit = s[tail..end].strip_suffix('\x08').unwrap_or(&s[tail..end]);
        let struck = tail + unit.len() < end;
        let Some(c) = unit.chars().next_back() else {
            break;
        };
        let at = tail + unit.len() - c.len_utf8();
        if struck {
            next = Some('\x08');
        }
        let edge = matches!(word, Word::Marks { tail: true, .. }) && next.is_none();
        let part = match word.part(s, at, c, edge, || next) {
            Some(part) if part == Part::Letter || !struck => part,
            None if !struck
                && *on_glued.get_or_insert_with(|| word.is_mark_after_glue(s, at, c)) =>
            {
                Part::Glued
            }
            _ => break,
        };
        if !contains(tables::MARK, c) {
            next = Some(c);
            on_glued = None;
        }
        end = at;
        // do not separate combining characters from their base
        let joined = contains(tables::MARK, c) || matches!(c, '\u{200c}' | '\u{200d}');
        if part != Part::Infix && !joined {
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
    /// Where the sequences after the character begin
    pub after: usize,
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
    let after_at = at;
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
        after: after_at,
        len: at,
    })
}
