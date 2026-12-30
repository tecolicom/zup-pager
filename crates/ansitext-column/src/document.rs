//! The text of a file, as parts of lines.

/// The text of a file, as a list of parts, each of them a list of lines.
/// The parts are what form feeds divide: there is one part when the text
/// is not divided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub name: String,
    pub parts: Vec<Vec<String>>,
}

/// The length of the line end at the start of s: `\R` but a form feed
fn eol(s: &str) -> usize {
    if s.starts_with("\r\n") {
        return 2;
    }
    match s.chars().next() {
        Some(c @ ('\n' | '\x0b' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')) => c.len_utf8(),
        _ => 0,
    }
}

/// Split the text into lines as Perl's split does: the empty lines at
/// the end are not kept.
fn split_lines(text: &str) -> Vec<String> {
    let mut lines = split_eol(text);
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Split the text into lines at `\R`, all of them: a text without a line
/// end is a line
pub(crate) fn split_eol(text: &str) -> Vec<String> {
    let mut lines = vec![];
    let (mut start, mut i) = (0, 0);
    while i < text.len() {
        match eol(&text[i..]) {
            0 => i += text[i..].chars().next().map_or(1, char::len_utf8),
            n => {
                lines.push(text[start..i].to_string());
                i += n;
                start = i;
            }
        }
    }
    lines.push(text[start..].to_string());
    lines
}

/// The length of an SGR sequence at the start of s, with only the
/// characters given in its parameters
fn sgr(s: &str, params: impl Fn(u8) -> bool) -> usize {
    let b = s.as_bytes();
    if !s.starts_with("\x1b[") {
        return 0;
    }
    let n = b[2..].iter().take_while(|&&c| params(c)).count();
    if b.get(2 + n) == Some(&b'm') {
        3 + n
    } else {
        0
    }
}

/// Split the text into parts at form feeds.  The colors just before a
/// form feed and a reset just after it go with it.  No part is made
/// after the last form feed when nothing follows it.
fn split_formfeed(text: &str) -> Vec<String> {
    let mut parts = formfeed_parts(text);
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    if parts.is_empty() {
        parts.push(String::new());
    }
    parts
}

/// The parts of the text between form feeds, all of them
pub(crate) fn formfeed_parts(text: &str) -> Vec<String> {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        // colors, then a form feed
        let mut j = 0;
        loop {
            let n = sgr(&rest[j..], |c| c.is_ascii_digit() || c == b';' || c == b':');
            if n == 0 {
                break;
            }
            j += n;
        }
        if rest[j..].starts_with('\x0c') {
            j += 1;
            loop {
                let n = sgr(&rest[j..], |c| c == b'0');
                if n == 0 {
                    break;
                }
                j += n;
            }
            out.push('\x0c');
            i += j;
        } else {
            let c = rest.chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out.split('\x0c').map(str::to_string).collect()
}

impl Document {
    /// Divide the text into lines at `\R`, without the carriage returns.
    /// With `formfeed`, the text is divided into parts at form feeds;
    /// without it, a form feed is left in the lines.
    pub fn new(name: &str, text: &str, formfeed: bool) -> Document {
        let parts = if formfeed {
            split_formfeed(text)
                .iter()
                .map(|p| split_lines(p))
                .collect()
        } else {
            vec![split_lines(text)]
        };
        Document {
            name: name.to_string(),
            parts,
        }
    }

    /// Whether there is no line
    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(Vec::is_empty)
    }

    /// A document of each part (--pages)
    pub fn pages(self) -> Vec<Document> {
        let name = self.name;
        self.parts
            .into_iter()
            .map(|p| Document {
                name: name.clone(),
                parts: vec![p],
            })
            .collect()
    }

    /// All the lines
    pub fn lines(&self) -> impl Iterator<Item = &String> {
        self.parts.iter().flatten()
    }
}
