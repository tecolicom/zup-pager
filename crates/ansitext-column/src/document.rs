//! The text of a file, as parts of lines.

use crate::layout::line_osc;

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

    /// Take the name of the file out of the first line of each part, in
    /// place of the name given.  The first one is that of the document.
    pub(crate) fn take_name(&mut self) {
        let mut name = None;
        for part in &mut self.parts {
            let Some(file) = part.first_mut().and_then(take_file) else {
                continue;
            };
            name.get_or_insert(file);
            // nothing but the name
            if part.len() == 1 && part[0].is_empty() {
                part.clear();
            }
        }
        if let Some(name) = name {
            self.name = name;
        }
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

/// Take the name of the file (`ESC]2674;file=NAME ESC\`) out of the start
/// of a line, the first of the text or of a part.  The name is
/// percent-encoded UTF-8; the control characters in it are not taken, as
/// it goes to the terminal.
pub(crate) fn take_file(line: &mut String) -> Option<String> {
    let (params, len) = line_osc(line)?;
    let value = params.strip_prefix("file=")?.split(';').next()?;
    let mut bytes = vec![];
    let mut rest = value.as_bytes();
    while let Some((&c, after)) = rest.split_first() {
        let hex = |i: usize| after.get(i).and_then(|&c| (c as char).to_digit(16));
        if let (b'%', Some(h), Some(l)) = (c, hex(0), hex(1)) {
            bytes.push((h * 16 + l) as u8);
            rest = &after[2..];
        } else {
            bytes.push(c);
            rest = after;
        }
    }
    let name = String::from_utf8_lossy(&bytes)
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    line.drain(..len);
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::take_file;

    #[test]
    fn names() {
        for (value, name) in [
            ("a.md", "a.md"),
            ("%E6%97%A5%3B%25.md", "日;%.md"),
            ("a%1B%5B2J%0Ab%C2%9B", "a[2Jb"),
            ("%FF", "\u{fffd}"),
            ("a;x=1", "a"),
            ("100%", "100%"),
            ("%é%4", "%é%4"),
            ("", ""),
        ] {
            for st in ["\x1b\\", "\x07"] {
                let mut line = format!("\x1b]2674;file={value}{st}text");
                assert_eq!(take_file(&mut line).as_deref(), Some(name), "{value}");
                assert_eq!(line, "text", "{value}");
            }
        }
        for text in [
            "a",
            "\x1b]2674;need=2\x1b\\a",
            "x\x1b]2674;file=a\x1b\\",
            "\x1b]2674;file=a",
        ] {
            let mut line = text.to_string();
            assert_eq!(take_file(&mut line), None, "{text:?}");
            assert_eq!(line, text);
        }
    }
}
