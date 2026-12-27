//! The place in the text: the lines of the source of Markdown marked at
//! the end of the lines drawn, so that the place shown by less is found
//! again when the text is drawn at another level.

/// The mark at the end of a line: `ESC]2675;FILE:LINE ESC\`, which lire
/// alone makes, and takes away before the text goes to less
const MARK: &str = "\x1b]2675;";
const ST: &str = "\x1b\\";

/// A line of the source: the file (from 0) and the line in it (from 0)
pub type Source = (usize, usize);

/// The line with the mark of its source.  A blank line has no mark,
/// which would make it not blank for the layout.
pub fn mark(line: &str, source: Source) -> String {
    if ansi_text::strip_sequences(line).trim().is_empty() {
        return line.to_string();
    }
    format!("{line}{MARK}{}:{}{ST}", source.0, source.1)
}

/// The sources of the lines of the text, by the marks, which are taken
/// away
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources(Vec<Vec<Source>>);

/// The text without the marks, and the sources of its lines
pub fn strip(text: &str) -> (String, Sources) {
    let mut out = String::with_capacity(text.len());
    let mut lines = vec![];
    for line in text.split_inclusive('\n') {
        let mut found = vec![];
        let mut rest = line;
        while let Some(at) = rest.find(MARK) {
            out.push_str(&rest[..at]);
            let after = &rest[at + MARK.len()..];
            let end = after.find(ST).unwrap_or(after.len());
            if let Some((f, l)) = after[..end].split_once(':')
                && let (Ok(f), Ok(l)) = (f.parse(), l.parse())
            {
                found.push((f, l));
            }
            rest = &after[(end + ST.len()).min(after.len())..];
        }
        out.push_str(rest);
        lines.push(found);
    }
    (out, Sources(lines))
}

impl Sources {
    /// The source of a screen of `rows` lines from `top` (from 0): the
    /// first of the sources shown, which is that of the top of its first
    /// pane; or the last one before it, when the screen shows none
    pub fn at_screen(&self, top: usize, rows: usize) -> Option<Source> {
        let end = top.saturating_add(rows).min(self.0.len());
        let shown = self.0.get(top..end).unwrap_or_default();
        shown
            .iter()
            .flatten()
            .min()
            .or_else(|| self.0[..top.min(self.0.len())].iter().flatten().max())
            .copied()
    }

    /// The line (from 0) which shows the source, or the first source
    /// after it, at the top of its page when the text is in pages of
    /// `page` lines
    pub fn line_for(&self, source: Source, page: Option<usize>) -> usize {
        let next = self.0.iter().flatten().filter(|&&x| x >= source).min();
        let line = match next {
            Some(n) => self.0.iter().position(|s| s.contains(n)).unwrap_or(0),
            None => self.0.len().saturating_sub(1),
        };
        match page {
            Some(p) if p > 0 => line / p * p,
            _ => line,
        }
    }

    /// The number of lines
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_taken_away() {
        let text = format!("{}\n\n{}\n", mark("a", (0, 3)), mark("b", (0, 5)));
        let (out, s) = strip(&text);
        assert_eq!(out, "a\n\nb\n");
        assert_eq!(s, Sources(vec![vec![(0, 3)], vec![], vec![(0, 5)]]));
        assert_eq!(mark("  ", (0, 1)), "  ");
        assert_eq!(mark("\x1b[1m\x1b[m", (0, 1)), "\x1b[1m\x1b[m");
    }

    #[test]
    fn screen_and_line() {
        // two panes: the left from line 10, the right from line 20
        let line = |l: usize, r: usize| format!("{}  {}\n", mark("x", (0, l)), mark("y", (0, r)));
        let mut text = String::new();
        for i in 0..4 {
            text += &line(i, 4 + i);
        }
        for i in 0..4 {
            text += &line(8 + i, 12 + i);
        }
        let (_, s) = strip(&text);
        assert_eq!(s.at_screen(4, 4), Some((0, 8)));
        assert_eq!(s.at_screen(0, 4), Some((0, 0)));
        // the source 13 is in the right pane of the second page
        assert_eq!(s.line_for((0, 13), Some(4)), 4);
        assert_eq!(s.line_for((0, 13), None), 5);
        assert_eq!(s.line_for((0, 9), None), 5);
        assert_eq!(s.line_for((0, 5), None), 1);
        assert_eq!(s.line_for((0, 99), Some(4)), 4);
        // no source shown: the last before
        let (_, s) = strip(&format!("{}\n\n\n", mark("a", (0, 2))));
        assert_eq!(s.at_screen(1, 2), Some((0, 2)));
    }
}
