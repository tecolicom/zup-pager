//! Folding a line.

use crate::buffer::Rest;
use crate::kinsoku::{
    Word, begins_with_word, is_glue, leading_runin, trailing_runout, trailing_word, word_fits,
};
use crate::options::{FoldError, FoldOptions, MAX_TABSTOP, Width};
use crate::seq::{SeqKind, is_incomplete_csi, leading_seq, osc8_opens, strip_sequences};
use crate::tables;
use crate::width::{Ambiguous, contains, is_printable_ascii, vwidth};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// The width of `Width::Unlimited`
const UNLIMITED: i64 = i64::MAX / 4;

const SGR_RESET: &str = "\x1b[m";
const OSC8_RESET: &str = "\x1b]8;;\x1b\\";

/// A folded line and its width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub width: usize,
}

/// The first line of a text, and the rest of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folded {
    pub text: String,
    /// The text to be folded next.  Colors and links are opened again.
    pub rest: String,
    pub width: usize,
}

/// Folds text by the settings.
#[derive(Clone, Debug)]
pub struct Folder {
    options: FoldOptions,
    prefix_width: usize,
}

/// The colors and the links, which are closed at the end of a line.
#[derive(Debug, Default)]
struct State {
    colors: Vec<String>,
    /// The colors when the line was erased, to paint the padding
    background: Vec<String>,
    /// The background is to be the first ones of `colors`.  They are not
    /// copied until `colors` changes, as a line can be erased many times.
    erased: Option<usize>,
    /// Reset not put yet: it goes to the next line if no text follows
    reset: Option<String>,
    link: Option<String>,
}

impl State {
    fn pop_reset(&mut self) -> Option<String> {
        let reset = self.reset.take()?;
        self.truncate(0);
        Some(reset)
    }

    /// Leave the first colors.
    fn truncate(&mut self, len: usize) {
        self.settle();
        self.colors.truncate(len);
    }

    fn settle(&mut self) {
        if let Some(n) = self.erased.take() {
            self.background = self.colors[..n].to_vec();
            self.background.retain(|c| !is_erase(c));
        }
    }
}

fn is_eol(c: char) -> bool {
    matches!(c, '\0' | '\n'..='\r' | '\u{2028}' | '\u{2029}')
}

/// The length of the longest head made of the characters.
fn span(s: &str, f: impl Fn(char) -> bool) -> usize {
    s.find(|c| !f(c)).unwrap_or(s.len())
}

/// The width without sequences, with overstruck characters counted once.
pub(crate) fn pwidth(s: &str, ambiguous: Ambiguous) -> usize {
    if is_printable_ascii(s) {
        return s.len();
    }
    if !s.contains('\x08') {
        return vwidth(&strip_sequences(s), ambiguous);
    }
    let mut left = String::with_capacity(s.len());
    let mut graphemes = s.graphemes(true).peekable();
    while let Some(g) = graphemes.next() {
        if graphemes.next_if_eq(&"\x08").is_some() {
            graphemes.next_if_eq(&"\x08");
        } else {
            left.push_str(g);
        }
    }
    vwidth(&strip_sequences(&left), ambiguous)
}

/// The longest head within the width, in graphemes and at least one, and
/// its width.
fn simple_fold(s: &str, width: usize, ambiguous: Ambiguous) -> (usize, usize) {
    // The character after the width is checked too, as it may be a mark on
    // the last one.
    let look = s.len().min(width.saturating_add(1));
    if s.is_char_boundary(look) && is_printable_ascii(&s[..look]) {
        let n = s.len().min(width);
        return (n, n);
    }
    let mut total = 0;
    let mut end = 0;
    for g in s.graphemes(true) {
        let w = vwidth(g, ambiguous);
        if total + w > width && end > 0 {
            break;
        }
        total += w;
        end += g.len();
        if total > width {
            break;
        }
    }
    (end, vwidth(&s[..end], ambiguous))
}

impl Folder {
    pub fn new(options: FoldOptions) -> Result<Self, FoldError> {
        if let Width::Columns(n) = options.width
            && n <= options.margin
        {
            return Err(FoldError::MarginTooBig);
        }
        if options.tabstop == 0 || options.tabstop > MAX_TABSTOP {
            return Err(FoldError::InvalidTabstop);
        }
        if options.expand && (options.tabhead == '\t' || options.tabspace == '\t') {
            return Err(FoldError::TabInTab);
        }
        let prefix_width = pwidth(&options.prefix, options.ambiguous);
        Ok(Folder {
            options,
            prefix_width,
        })
    }

    pub fn options(&self) -> &FoldOptions {
        &self.options
    }

    /// Take the first line of the text.
    ///
    /// The rest begins with the prefix.  If the width has no room for more
    /// than the prefix, the rest never becomes empty; [`Folder::chops`]
    /// finds that and gives an error.
    pub fn fold(&self, text: &str) -> Folded {
        let mut rest = Rest::new(text);
        let width = self.columns(self.options.width).expect("checked by new");
        let line = self.fold_rest(width, &mut rest);
        Folded {
            text: line.text,
            rest: rest.as_str().to_string(),
            width: line.width,
        }
    }

    /// The room for text in the width.
    pub(crate) fn columns(&self, width: Width) -> Result<i64, FoldError> {
        let margin = self.options.margin as i64;
        match width {
            Width::Unlimited => Ok(UNLIMITED - margin),
            Width::Columns(n) if n as i64 > margin => Ok((n as i64).min(UNLIMITED - 1) - margin),
            Width::Columns(_) => Err(FoldError::MarginTooBig),
        }
    }

    /// If the text goes on without being folded at this width.
    fn is_unlimited(&self, width: i64) -> bool {
        width + self.options.margin as i64 == UNLIMITED
    }

    /// Take a line from the text.  `width` is that of `columns`.
    ///
    /// This is `fold` of `Text::ANSI::Fold`, in the same order.
    pub(crate) fn fold_rest(&self, width: i64, rest: &mut Rest) -> Line {
        let opt = &self.options;
        let ambiguous = opt.ambiguous;
        let unlimited = self.is_unlimited(width);

        // The prefix put at the head by the previous call does not count
        // as progress: there must be something after it.
        let head = if rest.as_str().starts_with(&opt.prefix) {
            opt.prefix.as_str()
        } else {
            ""
        };
        let head_width = if head.is_empty() {
            0
        } else {
            self.prefix_width as i64
        };
        // the room of a line with nothing after the prefix yet
        let head_room = if width > head_width {
            width - head_width
        } else {
            width
        };

        let mut folded = String::new();
        let mut eol = String::new();
        let mut room = width;
        let mut split = false;
        let mut state = State::default();
        // up to here the line has only sequences and form feeds
        let mut blank = 0;

        'fold: while !rest.is_empty() {
            let s = rest.as_str();
            let first = s.chars().next().unwrap_or_default();

            if is_eol(first) {
                // newline, NUL, VT, line and paragraph separator
                let cr = span(s, |c| c == '\r');
                let len = match first {
                    '\r' | '\n' if s[cr..].starts_with('\n') => cr + 1,
                    // this must be the part of CRNL
                    '\r' if cr == s.len() => cr,
                    '\r' => {
                        folded.push_str(&s[..cr]);
                        rest.consume(cr);
                        room = width;
                        continue;
                    }
                    '\x0c' => {
                        // It is at the beginning when no text is before it.
                        if folded.starts_with(head) {
                            blank = blank.max(head.len());
                        }
                        if strip_sequences(&folded[blank..]).contains(|c| c != '\x0c') {
                            break;
                        }
                        let ff = span(s, |c| c == '\x0c');
                        folded.push_str(&s[..ff]);
                        blank = folded.len();
                        rest.consume(ff);
                        continue;
                    }
                    _ => first.len_utf8(),
                };
                eol.push_str(&s[..len]);
                rest.consume(len);
                break;
            }

            let seq = leading_seq(s);
            match seq {
                Some((kind @ (SeqKind::Osc | SeqKind::ControlString), seq)) => {
                    let osc = kind == SeqKind::Osc;
                    if !(opt.discard.control || osc && opt.discard.osc) {
                        folded.push_str(seq);
                        // reopened on the next line
                        if let Some(open) = osc8_opens(seq) {
                            state.link = open.then(|| seq.to_string());
                        }
                    }
                    let len = seq.len();
                    rest.consume(len);
                    continue;
                }
                // erase line (assume 0)
                Some((SeqKind::Erase, seq)) => {
                    if !opt.discard.el {
                        folded.push_str(seq);
                    }
                    state.erased = Some(state.colors.len());
                    state.colors.push(seq.to_string());
                    let len = seq.len();
                    rest.consume(len);
                    continue;
                }
                Some((SeqKind::Reset, _)) => {
                    let resets = seq_span(s, SeqKind::Reset);
                    let erases = seq_span(&s[resets..], SeqKind::Erase);
                    if erases > 0 {
                        state.background.clear();
                        state.erased = None;
                    }
                    state.reset = Some(s[..resets + erases].to_string());
                    rest.consume(resets + erases);
                    continue;
                }
                _ => {}
            }

            // sequences with no visible text after them stay on this line
            if room < 1 && !ends_with_sequences(s) {
                break;
            }
            if room < 2 && !opt.splitwide && room != head_room && contains(self.wide(), first) {
                break;
            }

            if let Some(reset) = state.pop_reset() {
                folded.push_str(&reset);
            }

            match seq {
                Some((SeqKind::Color, seq)) => {
                    folded.push_str(seq);
                    state.colors.push(seq.to_string());
                    let len = seq.len();
                    rest.consume(len);
                    continue;
                }
                // No width: the cursor movement is not counted.  At the
                // folding point it goes with the text after it, as color
                // does.  SGR of other forms is not known as a sequence.
                Some((SeqKind::OtherCsi, seq)) if !seq.ends_with('m') => {
                    folded.push_str(seq);
                    let len = seq.len();
                    rest.consume(len);
                    continue;
                }
                _ => {}
            }

            // incomplete sequence
            if rest.is_all_escapes() || is_incomplete_csi(s) {
                folded.push_str(s);
                rest.consume(s.len());
                break;
            }

            if opt.expand && first == '\t' {
                let stop = opt.tabstop as i64;
                let space = stop - (width - room).rem_euclid(stop);
                let mut tab = String::from(opt.tabhead);
                tab.extend(std::iter::repeat_n(opt.tabspace, space as usize - 1));
                rest.consume(1);
                rest.prepend(&tab);
                continue;
            }

            // overstruck characters
            let mut struck = false;
            while let Some((len, last)) = overstrike(rest.as_str()) {
                let s = rest.as_str();
                let w = vwidth(&s[last..len], ambiguous) as i64;
                if w > room && room != width {
                    break 'fold;
                }
                folded.push_str(&s[..len]);
                rest.consume(len);
                room -= w;
                struck = true;
                if room < 0 {
                    break 'fold;
                }
                if room < 1 {
                    break;
                }
            }
            if struck {
                continue;
            }

            if room < 1 {
                // SGR of a form not known, with nothing after it
                break;
            }
            let s = rest.as_str();
            let limit = if unlimited {
                usize::MAX
            } else {
                room as usize * 2 + 8
            };
            let run = &s[..run_length(s, limit, opt.expand)];
            // without a limit the whole run is taken: only its width is needed
            let (len, w) = if unlimited {
                (run.len(), vwidth(run, ambiguous))
            } else {
                simple_fold(run, room as usize, ambiguous)
            };
            let w = w as i64;
            if len == run.len() && w <= room {
                folded.push_str(run);
                rest.consume(len);
                room -= w;
                continue;
            }
            if opt.splitwide {
                let next = run[len..].chars().next();
                if w == room - 1
                    && let Some(c) = next.filter(|&c| contains(tables::WIDE, c))
                {
                    folded.push_str(&run[..len]);
                    folded.push(opt.lefthalf);
                    rest.consume(len + c.len_utf8());
                    rest.prepend(opt.righthalf.encode_utf8(&mut [0; 4]));
                    room -= w + 1;
                    split = true;
                    continue;
                }
                if w > room {
                    split = true;
                    if w - 1 > room && room != head_room {
                        break;
                    }
                    folded.push(opt.lefthalf);
                    rest.consume(len);
                    rest.prepend(opt.righthalf.encode_utf8(&mut [0; 4]));
                    room -= w - 1;
                    continue;
                }
            }
            if w > room && room != head_room {
                break;
            }
            folded.push_str(&run[..len]);
            rest.consume(len);
            room -= w;
        }

        // A line which ends with a newline is not folded there, and nothing
        // is moved over it.
        let is_folded = eol.is_empty();

        let words = if is_folded {
            Word::at(&folded, rest.as_str(), opt.boundary)
        } else {
            &[]
        };
        for &word in words {
            if !begins_with_word(rest.as_str(), word) {
                break;
            }
            let Some(at) = trailing_word(&folded, word) else {
                continue;
            };
            // Break the line before the word only when enough space will be
            // provided for the word in the next turn.
            let l = pwidth(&folded[at..], ambiguous) as i64;
            let next = width - self.prefix_width as i64;
            if room + l < next
                && l <= next
                && pwidth(&folded[..at], ambiguous) as i64 > head_width
                && word_fits(rest.as_str(), word, (next - l) as usize, ambiguous)
            {
                // The reset goes with the word.  Keep the colors, so that
                // they are closed on this line and reopened before the word.
                rest.prepend(&state.reset.take().unwrap_or_default());
                rest.prepend(&folded[at..]);
                folded.truncate(at);
                room += l;
                break;
            }
        }

        // A line which ends before a form feed is not folded there, either.
        if is_folded
            && !rest.is_empty()
            && !rest.as_str().starts_with('\x0c')
            && opt.linebreak.runout
            && let Some(out) = trailing_runout(&folded)
        {
            let w = pwidth(&folded[out.text..], ambiguous);
            if out.start > 0
                && !folded[..out.start].ends_with(is_glue)
                && pwidth(&folded[..out.start], ambiguous) as i64 > head_width
                && w <= opt.runout
            {
                // The reset goes with the characters, and so do the colors
                // just before them.  Others are closed and reopened.
                let keep = state.colors.len().saturating_sub(out.colors);
                state.truncate(keep);
                rest.prepend(&state.reset.take().unwrap_or_default());
                rest.prepend(&folded[out.start..]);
                folded.truncate(out.start);
                room += w as i64;
            }
        }

        if let Some(reset) = state.pop_reset() {
            folded.push_str(&reset);
        }
        room += opt.margin as i64;

        if is_folded && !split && opt.linebreak.runin {
            let mut left = opt.runin;
            let mut found = false;
            while left > 0
                && let Some(run) = leading_runin(rest.as_str())
            {
                let w = vwidth(run.text, ambiguous);
                if w > left {
                    break;
                }
                left -= w;
                if !run.color.is_empty() {
                    state.colors.push(run.color.to_string());
                }
                if run.has_reset {
                    state.truncate(0);
                }
                room -= w as i64;
                found = true;
                let len = run.len;
                let (text, mut after) = rest.as_str()[..len].split_at(run.after);
                folded.push_str(text);
                // as in the text: one after the reset stays
                if opt.discard.el {
                    after = &after[seq_span(after, SeqKind::Erase)..];
                }
                folded.push_str(after);
                rest.consume(len);
            }
            // colors and the end of the link with no visible text after
            // them stay on this line, and do not make a line of their own
            if found {
                let s = rest.as_str();
                let (mut len, mut closed) = (0, false);
                while let Some((kind, seq)) = leading_seq(&s[len..]) {
                    match kind {
                        SeqKind::Color | SeqKind::Reset => {}
                        SeqKind::Osc if state.link.is_some() && osc8_opens(seq) == Some(false) => {
                            closed = true;
                        }
                        _ => break,
                    }
                    len += seq.len();
                }
                if len == s.len() {
                    folded.push_str(s);
                    if closed {
                        state.link = None;
                    }
                    rest.consume(len);
                }
            }
        }

        // spaces at the end of a folded line, unless they are colored
        if opt.trim
            && is_folded
            && state.colors.is_empty()
            && state.link.is_none()
            && rest.as_str().chars().next().is_some_and(|c| !is_eol(c))
        {
            let len = folded.trim_end_matches(' ').len();
            room += (folded.len() - len) as i64;
            folded.truncate(len);
        }

        let more = !rest.is_empty();
        if !state.colors.is_empty() {
            folded.push_str(SGR_RESET);
            if more {
                rest.prepend(&state.colors.concat());
            }
        }
        if let Some(link) = &state.link {
            folded.push_str(OSC8_RESET);
            if more {
                rest.prepend(link);
            }
        }
        if opt.padding && !unlimited && room > 0 {
            state.settle();
            let paint = !state.background.is_empty();
            folded.extend(state.background.iter().map(String::as_str));
            folded.extend(std::iter::repeat_n(opt.padchar, room as usize));
            if paint {
                folded.push_str(SGR_RESET);
            }
        }
        // "0" is false in Perl
        if more && opt.prefix != "0" {
            rest.prepend(&opt.prefix);
        }

        folded.push_str(&eol);
        let used = width + opt.margin as i64 - room;
        Line {
            text: folded,
            width: used.max(0) as usize,
        }
    }

    fn wide(&self) -> tables::Ranges {
        match self.options.ambiguous {
            Ambiguous::Narrow => tables::WIDE,
            Ambiguous::Wide => tables::WIDE_AMBIGUOUS,
        }
    }
}

fn is_erase(s: &str) -> bool {
    matches!(leading_seq(s), Some((SeqKind::Erase, _)))
}

/// The length of the sequences of the kind at the head.
pub(crate) fn seq_span(s: &str, kind: SeqKind) -> usize {
    let mut len = 0;
    while let Some((k, seq)) = leading_seq(&s[len..])
        && k == kind
    {
        len += seq.len();
    }
    len
}

/// If there is nothing but sequences to the end of the line.
fn ends_with_sequences(mut s: &str) -> bool {
    while let Some((_, seq)) = leading_seq(s) {
        s = &s[seq.len()..];
    }
    s.chars().next().is_none_or(is_eol)
}

/// Characters struck over at the head: the length of them, and where the
/// last character begins.
fn overstrike(s: &str) -> Option<(usize, usize)> {
    // a look at the first characters is enough for almost all text
    let first = s.graphemes(true).next()?;
    s[first.len()..].starts_with('\x08').then_some(())?;
    let mut at = 0;
    loop {
        let len = s[at..].graphemes(true).next().map_or(0, str::len);
        let bs = span(&s[at + len..], |c| c == '\x08');
        if len == 0 || bs == 0 {
            return Some((at + len, at));
        }
        at += len + bs;
    }
}

/// The length of the text to be measured at once: characters with no
/// special handling and not overstruck, up to the limit and then to the
/// end of the grapheme.
fn run_length(s: &str, limit: usize, expand: bool) -> usize {
    let escapes = s.bytes().take(limit).take_while(|&b| b == 0x1b).count();
    if escapes > 0 {
        return escapes;
    }
    let mut end = 0;
    let mut count = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if is_eol(c) || c == '\x1b' || expand && c == '\t' {
            break;
        }
        if chars.peek().is_some_and(|&(_, next)| next == '\x08') {
            break;
        }
        end = i + c.len_utf8();
        count += 1;
        if count >= limit && is_grapheme_boundary(s, end) {
            break;
        }
    }
    // the head of a grapheme which is overstruck is not a part of the run
    while end > 0 && !is_grapheme_boundary(s, end) {
        end = s.floor_char_boundary(end - 1);
    }
    if end == 0 {
        // it cannot be divided: take the first one at least
        end = s.graphemes(true).next().map_or(0, str::len);
    }
    end
}

pub(crate) fn is_grapheme_boundary(s: &str, at: usize) -> bool {
    GraphemeCursor::new(at, s.len(), true)
        .is_boundary(s, 0)
        .unwrap_or(true)
}

/// The width of the first line.  Sequences have no width.  Tabs are
/// expanded when the tab stop is given.
pub fn display_width(text: &str, ambiguous: Ambiguous, expand: Option<usize>) -> usize {
    if is_printable_ascii(text) {
        return text.len();
    }
    let mut options = FoldOptions::new(Width::Unlimited);
    options.ambiguous = ambiguous;
    options.expand = expand.is_some();
    options.tabstop = expand.unwrap_or(8).max(1);
    let folder = Folder {
        options,
        prefix_width: 0,
    };
    let mut rest = Rest::new(text);
    folder.fold_rest(UNLIMITED, &mut rest).width
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(text: &str, o: FoldOptions) -> (String, String, usize) {
        let r = Folder::new(o).unwrap().fold(text);
        (r.text, r.rest, r.width)
    }
    fn w(n: usize) -> FoldOptions {
        FoldOptions::new(Width::Columns(n))
    }
    fn t(a: &str, b: &str, n: usize) -> (String, String, usize) {
        (a.into(), b.into(), n)
    }

    #[test]
    fn restores_color() {
        assert_eq!(
            f("\x1b[31mabcdef\x1b[m", w(3)),
            t("\x1b[31mabc\x1b[m", "\x1b[31mdef\x1b[m", 3)
        );
    }
    #[test]
    fn reopens_link() {
        assert_eq!(
            f("\x1b]8;;http://x\x1b\\abcdef\x1b]8;;\x1b\\", w(3)),
            t(
                "\x1b]8;;http://x\x1b\\abc\x1b]8;;\x1b\\",
                "\x1b]8;;http://x\x1b\\def\x1b]8;;\x1b\\",
                3
            )
        );
    }
    #[test]
    fn erase_colors_padding() {
        let o = FoldOptions {
            padding: true,
            ..w(4)
        };
        assert_eq!(
            f("\x1b[41m\x1b[Kab\x1b[m", o),
            t("\x1b[41m\x1b[Kab\x1b[m\x1b[41m  \x1b[m", "", 2)
        );
    }
    #[test]
    fn overstrike() {
        assert_eq!(f("a\x08ab\x08bc", w(2)), t("a\x08ab\x08b", "c", 2));
    }
    #[test]
    fn overstrike_of_decomposed_character() {
        // the Perl version dies
        let s = "abe\u{301}\x08e\u{301}";
        assert_eq!(f(s, w(10)), t(s, "", 3));
        assert_eq!(f(s, w(2)), t("ab", "e\u{301}\x08e\u{301}", 2));
    }
    #[test]
    fn wide_takes_at_least_one() {
        assert_eq!(f("漢字", w(1)), t("漢", "字", 2));
    }
    #[test]
    fn splitwide() {
        let o = FoldOptions {
            splitwide: true,
            lefthalf: '<',
            righthalf: '>',
            ..w(2)
        };
        assert_eq!(f("a漢b", o), t("a<", ">b", 2));
    }
    #[test]
    fn expands_tab() {
        assert_eq!(
            f(
                "a\tb",
                FoldOptions {
                    expand: true,
                    ..w(10)
                }
            ),
            t("a       b", "", 9)
        );
    }
    #[test]
    fn broken_escapes_survive() {
        assert_eq!(f("ab\x1b", w(5)), t("ab\x1b", "", 2));
        assert_eq!(f("ab\x1b[3", w(5)), t("ab\x1b[3", "", 2));
        assert_eq!(f("a\x1b\x1b漢b", w(3)), t("a\x1b\x1b", "漢b", 3));
        assert_eq!(f("a\x1b]8;;x", w(9)), t("a\x1b]8;;x", "", 7));
        // the Perl version dies
        assert_eq!(f("ab\x1b[?1m\n", w(2)), t("ab", "\x1b[?1m\n", 2));
    }
    #[test]
    fn invalid_settings() {
        assert_eq!(
            Folder::new(FoldOptions { margin: 3, ..w(3) }).unwrap_err(),
            FoldError::MarginTooBig
        );
        assert_eq!(Folder::new(w(0)).unwrap_err(), FoldError::MarginTooBig);
        assert_eq!(
            Folder::new(FoldOptions { tabstop: 0, ..w(3) }).unwrap_err(),
            FoldError::InvalidTabstop
        );
    }
    #[test]
    fn first_line_width() {
        assert_eq!(display_width("ab\ncd", Ambiguous::Narrow, None), 2);
        assert_eq!(
            display_width("\x1b[31m漢\x1b[m", Ambiguous::Narrow, None),
            2
        );
        assert_eq!(display_width("a\tb", Ambiguous::Narrow, Some(4)), 5);
    }
}
