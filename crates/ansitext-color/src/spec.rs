//! The lexical analysis of a spec: `$colorspec_re` of
//! Term::ANSIColor::Concise, with its alternatives tried in the same
//! order, ignoring the case.

/// A color given by its value, before the modifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Full<'a> {
    /// `RRGGBB` or `#` and a multiple of three hex digits, without `#`.
    Hex(&'a str),
    /// The three numbers of `(r,g,b)` or `rgb(r,g,b)`.
    Dec(&'a str),
    Hsl(&'a str),
    Lch(&'a str),
    Lab(&'a str),
    /// `<name>`, without the brackets.
    Name(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    Slash,
    Reset,
    Uline,
    /// A color by its value, and the modifiers after it.
    Full(Full<'a>, &'a str),
    /// `000`..`555` or `L00`..`L25`.
    C256(&'a str),
    /// One of `KRGYBMCWT`, in either case.
    C16(u8),
    /// The values after `V`, from the colon.
    Value(&'a str),
    /// An effect: `~X`, `X:style` or `X`.
    Efct(&'a str),
    /// `{NAME(params)}`: the name and the params.
    Csi(&'a str, &'a str),
    /// `E`, in either case.
    CsiAbbr,
    /// The rest of the spec, which is not a spec.
    Err(&'a str),
}

/// The tokens of a spec.  It stops at a newline, as the match of Perl
/// does, without an error.
pub(crate) struct Tokens<'a> {
    s: &'a str,
    pos: usize,
}

pub(crate) fn tokens(s: &str) -> Tokens<'_> {
    Tokens { s, pos: 0 }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;
    fn next(&mut self) -> Option<Token<'a>> {
        let rest = &self.s[self.pos..];
        if rest.is_empty() {
            return None;
        }
        let (tok, len) = match token(rest) {
            Some(t) => t,
            None => {
                // `(?<err> .+)`: the dot does not take a newline
                let len = rest.find('\n').unwrap_or(rest.len());
                if len == 0 {
                    self.pos = self.s.len();
                    return None;
                }
                (Token::Err(&rest[..len]), len)
            }
        };
        self.pos += len;
        Some(tok)
    }
}

fn eq_ic(s: &[u8], i: usize, word: &str) -> bool {
    s.len() >= i + word.len() && s[i..i + word.len()].eq_ignore_ascii_case(word.as_bytes())
}

fn count(s: &[u8], i: usize, f: impl Fn(u8) -> bool) -> usize {
    s[i.min(s.len())..].iter().take_while(|&&c| f(c)).count()
}

/// The length of `-? \d+ (\.\d+)?` at `i`.
fn digit(s: &[u8], i: usize) -> Option<usize> {
    let mut j = i;
    if s.get(j) == Some(&b'-') {
        j += 1;
    }
    let n = count(s, j, |c| c.is_ascii_digit());
    if n == 0 {
        return None;
    }
    j += n;
    if s.get(j) == Some(&b'.') {
        let m = count(s, j + 1, |c| c.is_ascii_digit());
        if m > 0 {
            j += 1 + m;
        }
    }
    Some(j - i)
}

/// The length of `\( DIGIT , DIGIT , DIGIT \)` at `i`.
fn triplet(s: &[u8], i: usize) -> Option<usize> {
    let mut j = i;
    if s.get(j) != Some(&b'(') {
        return None;
    }
    j += 1;
    for k in 0..3 {
        j += digit(s, j)?;
        let close = if k == 2 { b')' } else { b',' };
        if s.get(j) != Some(&close) {
            return None;
        }
        j += 1;
    }
    Some(j - i)
}

/// The length of the modifiers, `([-+=*%][A-Za-z]\d*)*`, at `i`.
fn modifiers(s: &[u8], i: usize) -> usize {
    let mut j = i;
    while matches!(s.get(j), Some(b'-' | b'+' | b'=' | b'*' | b'%'))
        && s.get(j + 1).is_some_and(u8::is_ascii_alphabetic)
    {
        j += 2;
        j += count(s, j, |c| c.is_ascii_digit());
    }
    j - i
}

/// The color by its value at the start, and its length.
fn full<'a>(t: &'a str) -> Option<(Full<'a>, usize)> {
    let s = t.as_bytes();
    if s.len() >= 6 && s[..6].iter().all(u8::is_ascii_hexdigit) {
        return Some((Full::Hex(&t[..6]), 6));
    }
    if s.first() == Some(&b'#') {
        let n = count(s, 1, |c| c.is_ascii_hexdigit()) / 3 * 3;
        if n > 0 {
            return Some((Full::Hex(&t[1..1 + n]), 1 + n));
        }
    }
    let skip = if eq_ic(s, 0, "rgb") { 3 } else { 0 };
    if let Some(n) = triplet(s, skip) {
        return Some((Full::Dec(&t[skip + 1..skip + n - 1]), skip + n));
    }
    for (word, make) in [
        ("hsl", Full::Hsl as fn(&'a str) -> Full<'a>),
        ("lch", Full::Lch),
        ("lab", Full::Lab),
    ] {
        if eq_ic(s, 0, word)
            && let Some(n) = triplet(s, 3)
        {
            return Some((make(&t[4..2 + n]), 3 + n));
        }
    }
    // `\w+`, of ASCII only
    if s.first() == Some(&b'<') {
        let n: usize = t[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .map(char::len_utf8)
            .sum();
        if n > 0 && s.get(1 + n) == Some(&b'>') {
            return Some((Full::Name(&t[1..1 + n]), 2 + n));
        }
    }
    None
}

/// The token at the start of `t`, and its length.
fn token(t: &str) -> Option<(Token<'_>, usize)> {
    let s = t.as_bytes();
    let c = s[0];
    match c {
        b'/' => return Some((Token::Slash, 1)),
        b'^' => return Some((Token::Reset, 1)),
        b'_' => return Some((Token::Uline, 1)),
        _ => {}
    }
    if let Some((f, n)) = full(t) {
        let m = modifiers(s, n);
        return Some((Token::Full(f, &t[n..n + m]), n + m));
    }
    let l6 = |c: u8| (b'0'..=b'5').contains(&c);
    if s.len() >= 3 && s[..3].iter().all(|&c| l6(c)) {
        return Some((Token::C256(&t[..3]), 3));
    }
    if c.eq_ignore_ascii_case(&b'L') && s.len() >= 3 {
        let (a, b) = (s[1], s[2]);
        if (matches!(a, b'0' | b'1') && b.is_ascii_digit()) || (a == b'2' && l6(b)) {
            return Some((Token::C256(&t[..3]), 3));
        }
    }
    let up = c.to_ascii_uppercase();
    if b"KRGYBMCWT".contains(&up) {
        return Some((Token::C16(c), 1));
    }
    if up == b'V' && s.get(1) == Some(&b':') {
        // `:[\d:]*\d`: the longest run which ends with a digit
        let n = count(s, 1, |c| c.is_ascii_digit() || c == b':');
        if let Some(k) = s[1..1 + n].iter().rposition(u8::is_ascii_digit) {
            return Some((Token::Value(&t[1..2 + k]), 2 + k));
        }
    }
    let efct = |c: u8| b"DPIUFQSHX".contains(&c.to_ascii_uppercase());
    if c == b'~' && s.get(1).is_some_and(|&c| efct(c)) {
        return Some((Token::Efct(&t[..2]), 2));
    }
    if efct(c) && s.get(1) == Some(&b':') {
        let n = count(s, 2, |c| c.is_ascii_digit() || c == b':');
        return Some((Token::Efct(&t[..2 + n]), 2 + n));
    }
    if efct(c) || matches!(up, b';' | b'N' | b'Z') {
        return Some((Token::Efct(&t[..1]), 1));
    }
    if c == b'{' {
        let n = count(s, 1, |c| c.is_ascii_alphabetic());
        if n > 0 {
            let mut j = 1 + n;
            let paren = s.get(j) == Some(&b'(');
            if paren {
                j += 1;
            }
            let p = count(s, j, |c| c.is_ascii_digit() || b",:;".contains(&c));
            let params = &t[j..j + p];
            j += p;
            if paren {
                if s.get(j) == Some(&b')') {
                    j += 1;
                } else {
                    j = usize::MAX;
                }
            }
            if j != usize::MAX && s.get(j) == Some(&b'}') {
                return Some((Token::Csi(&t[1..1 + n], params), j + 1));
            }
        }
    }
    if up == b'E' {
        return Some((Token::CsiAbbr, 1));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(s: &str) -> Vec<Token<'_>> {
        tokens(s).collect()
    }

    #[test]
    fn lexing() {
        assert_eq!(
            all("R/W"),
            [Token::C16(b'R'), Token::Slash, Token::C16(b'W')]
        );
        assert_eq!(all("#abc+l10"), [Token::Full(Full::Hex("abc"), "+l10")]);
        assert_eq!(all("rgb(1,2,3)"), [Token::Full(Full::Dec("1,2,3"), "")]);
        assert_eq!(all("HSL(1,2,3)"), [Token::Full(Full::Hsl("1,2,3"), "")]);
        assert_eq!(all("<red>"), [Token::Full(Full::Name("red"), "")]);
        assert_eq!(all("l25"), [Token::C256("l25")]);
        assert_eq!(all("V:48:5:"), [Token::Value(":48:5"), Token::Err(":")]);
        assert_eq!(all("U:3"), [Token::Efct("U:3")]);
        assert_eq!(all("{CUP(1,2)}"), [Token::Csi("CUP", "1,2")]);
        assert_eq!(all("{CUP(1,2}"), [Token::Err("{CUP(1,2}")]);
        assert_eq!(all("L26"), [Token::Err("L26")]);
        assert_eq!(all("R\nG"), [Token::C16(b'R')]);
    }
}
