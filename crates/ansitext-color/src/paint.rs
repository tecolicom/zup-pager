//! Applying colors to text: `ansi_pair`, `has_background` and
//! `apply_color` of Term::ANSIColor::Concise.  The substitutions of Perl
//! are done by scanning the text once.

use crate::config::{Config, SpecError};
use crate::numbers::ansi_code;

const RESET: &str = "\x1b[m";
const EL: &str = "\x1b[K";

/// The sequences to start and to end a color.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub start: String,
    pub end: String,
    /// The spec has Erase Line, which the color is to reach the end of
    /// the line with.
    pub el: bool,
}

/// The pair of sequences of a spec.  The end has Erase Line after the
/// reset when the color has a background, unless `no_reset_el`.
pub fn ansi_pair(spec: &str, cfg: &Config) -> Result<Pair, SpecError> {
    let start = ansi_code(spec, cfg)?;
    if start.is_empty() {
        return Ok(Pair {
            start,
            end: String::new(),
            el: false,
        });
    }
    // the last Erase Line: /(.*)(\e\[[0;]*K)(.*)/
    let last_el = start.match_indices("\x1b[").filter_map(|(i, _)| {
        let n = start[i + 2..]
            .bytes()
            .take_while(|c| matches!(c, b'0' | b';'))
            .count();
        (start.as_bytes().get(i + 2 + n) == Some(&b'K')).then_some((i, i + 3 + n))
    });
    if let Some((i, j)) = last_el.last() {
        let end = if j < start.len() {
            format!("{}{EL}{RESET}", &start[..i])
        } else {
            format!("{EL}{RESET}")
        };
        return Ok(Pair {
            start,
            end,
            el: true,
        });
    }
    let end = if cfg.no_reset_el || !has_background(&start) {
        RESET.into()
    } else {
        format!("{RESET}{EL}")
    };
    Ok(Pair {
        start,
        end,
        el: false,
    })
}

/// True if the SGR sequences in the text set a background color.
pub fn has_background(seq: &str) -> bool {
    let mut rest = seq;
    while let Some(i) = rest.find("\x1b[") {
        rest = &rest[i + 2..];
        let n = rest
            .bytes()
            .take_while(|c| c.is_ascii_digit() || matches!(c, b';' | b':'))
            .count();
        if rest.as_bytes().get(n) != Some(&b'm') {
            continue;
        }
        let mut p = rest[..n].split(';');
        while let Some(x) = p.next() {
            let head = x.split(':').next().unwrap_or("");
            let bg = matches!(head.parse::<u32>(), Ok(40..=48 | 100..=107))
                && (head.len() == 2 || head.len() == 3)
                && !head.starts_with('0');
            if bg {
                return true;
            }
            if x == "38" || x == "58" {
                match p.next() {
                    Some("5") => {
                        p.next();
                    }
                    Some("2") => {
                        p.next();
                        p.next();
                        p.next();
                    }
                    _ => {}
                }
            }
        }
        rest = &rest[n..];
    }
    false
}

fn is_eol(c: char) -> bool {
    matches!(c, '\0' | '\n'..='\r' | '\u{2028}' | '\u{2029}')
}

/// The end of `\e\[[0;]*` followed by one of `fin`, at `i`.
fn csi_at(s: &[u8], i: usize, fin: &[u8]) -> Option<usize> {
    if s.get(i) != Some(&0x1b) || s.get(i + 1) != Some(&b'[') {
        return None;
    }
    let n = s[i + 2..]
        .iter()
        .take_while(|c| matches!(c, b'0' | b';'))
        .count();
    let j = i + 2 + n;
    s.get(j).is_some_and(|c| fin.contains(c)).then_some(j + 1)
}

/// The end of the resets at `i`: `\e\[[0;]*m (?: \e\[[0;]*[Km] )*`.
fn resets_at(s: &[u8], i: usize) -> Option<usize> {
    let mut j = csi_at(s, i, b"m")?;
    while let Some(k) = csi_at(s, j, b"Km") {
        j = k;
    }
    Some(j)
}

/// The text with `piece` put at the positions, in order.
fn insert(text: &str, at: &[usize], piece: &str) -> String {
    let mut out = String::with_capacity(text.len() + at.len() * piece.len());
    let mut last = 0;
    for &i in at {
        out += &text[last..i];
        out += piece;
        last = i;
    }
    out += &text[last..];
    out
}

/// A color to apply to texts.
#[derive(Clone, Debug)]
pub struct Painter {
    pair: Pair,
    cumulative: bool,
    no_color: bool,
}

impl Painter {
    /// The painter of a spec.  With `no_color`, the spec is not read
    /// and the texts are left as they are.
    pub fn new(spec: &str, cfg: &Config) -> Result<Painter, SpecError> {
        let pair = if cfg.no_color {
            Pair {
                start: String::new(),
                end: String::new(),
                el: false,
            }
        } else {
            ansi_pair(spec, cfg)?
        };
        Ok(Painter {
            pair,
            cumulative: cfg.cumulative,
            no_color: cfg.no_color,
        })
    }

    /// The pair of sequences.
    pub fn pair(&self) -> &Pair {
        &self.pair
    }

    /// The text with the color: at the start of each line and after
    /// each reset in it, and the end before each end of a line.
    pub fn paint(&self, text: &str) -> String {
        if self.no_color {
            text.into()
        } else if self.cumulative {
            self.paint_cumulative(text)
        } else {
            self.paint_old(text)
        }
    }

    fn paint_cumulative(&self, text: &str) -> String {
        let Pair { start, end, el } = &self.pair;
        let s = text.as_bytes();
        let n = s.len();
        // the positions to start the color
        let mut at = Vec::new();
        // `(?=.)`: a character but a newline
        let more = |i: usize| i < n && s[i] != b'\n';
        if *el || more(0) {
            at.push(0);
        }
        let mut i = 0;
        while i < n {
            let c = text[i..].chars().next().unwrap();
            let next = i + c.len_utf8();
            if is_eol(c) {
                // el: `\p{IsEOL}(?!\z)`, or else followed by `(?=.)`
                if if *el { next < n } else { more(next) } {
                    at.push(next);
                }
                i = next;
            } else if let Some(j) = resets_at(s, i) {
                if *el || more(j) {
                    at.push(j);
                }
                i = j;
            } else {
                i = next;
            }
        }
        let t = insert(text, &at, start);
        // the positions to end the color: before each end of a line, and
        // at the end unless the text ends with one
        let t_b = t.as_bytes();
        let after_km = |i: usize| {
            i >= 3 && t_b[i - 3] == 0x1b && t_b[i - 2] == b'[' && matches!(t_b[i - 1], b'K' | b'm')
        };
        let mut at = Vec::new();
        let mut last_eol = true;
        for (i, c) in t.char_indices() {
            let eol = is_eol(c);
            if eol && (*el || !after_km(i)) {
                at.push(i);
            }
            last_eol = eol;
        }
        let tail = if *el {
            t.is_empty() || !last_eol
        } else {
            !t.is_empty() && !last_eol && !after_km(t.len())
        };
        if tail {
            at.push(t.len());
        }
        insert(&t, &at, end)
    }

    /// The old behavior: each run of plain characters at the start of a
    /// line or after a reset is put between the start and the end.
    fn paint_old(&self, text: &str) -> String {
        let Pair { start, end, el } = &self.pair;
        let s = text.as_bytes();
        let n = s.len();
        let plain = |i: usize| -> usize {
            text[i..]
                .chars()
                .take_while(|&c| c != '\x1b' && !is_eol(c))
                .map(char::len_utf8)
                .sum()
        };
        let prev = |i: usize| text[..i].chars().next_back();
        let mut out = String::with_capacity(n + n / 4);
        let mut last = 0;
        let wrap = |out: &mut String, last: &mut usize, i: usize, len: usize| {
            *out += &text[*last..i];
            *out += start;
            *out += &text[i..i + len];
            *out += end;
            *last = i + len;
        };
        let mut i = 0;
        let mut empty_at = usize::MAX;
        while i <= n {
            // `\A` or `(?<=\p{IsEOL})`
            if i == 0 || prev(i).is_some_and(is_eol) {
                let len = plain(i);
                if len > 0 {
                    wrap(&mut out, &mut last, i, len);
                    i += len;
                    continue;
                }
                if *el && prev(i) != Some('\n') && empty_at != i {
                    wrap(&mut out, &mut last, i, 0);
                    empty_at = i;
                }
            }
            if let Some(j) = resets_at(s, i) {
                let len = plain(j);
                if len > 0 || *el {
                    wrap(&mut out, &mut last, j, len);
                    if len == 0 {
                        empty_at = j;
                    }
                }
                i = j + len;
                continue;
            }
            match text[i.min(n)..].chars().next() {
                Some(c) => i += c.len_utf8(),
                None => break,
            }
        }
        out += &text[last..];
        out
    }
}

/// The text with the color of the spec.
pub fn ansitext_color(spec: &str, text: &str, cfg: &Config) -> Result<String, SpecError> {
    Ok(Painter::new(spec, cfg)?.paint(text))
}
