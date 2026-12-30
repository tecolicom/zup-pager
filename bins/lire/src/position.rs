//! The place in the text: the lines of the source marked at the head of
//! the lines drawn, so that the place shown by less is found
//! again when the text is drawn at another level.

/// A line of the source: the file (from 0) and the line in it (from 0)
pub type Source = (usize, usize);

/// What marks the lines: `ESC]2675;KEY;FILE:LINE ESC\`, with a key of
/// this run of lire, so that an OSC of the text is never taken for one
#[derive(Clone, Debug)]
pub struct Marker {
    head: String,
}

const ST: &str = "\x1b\\";

impl Marker {
    pub fn new() -> Marker {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Marker {
            head: format!("\x1b]2675;lire{:x}{:x};", std::process::id(), nanos),
        }
    }

    /// The line with the mark of its source at its head, which goes with
    /// the first part of the line when the layout folds it again (at the
    /// end, the run-in of the fold could leave the mark alone on a line).
    /// It goes after the OSC of ansicolumn (`ESC]2674;...ST`), which is
    /// looked for at the start of a line.  A blank line has no mark,
    /// which would make it not blank for the layout.
    pub fn mark(&self, line: &str, source: Source) -> String {
        if ansi_text::strip_sequences(line).trim().is_empty() {
            return line.to_string();
        }
        let at = line
            .strip_prefix("\x1b]2674;")
            .and_then(|r| r.find(ST))
            .map_or(0, |n| "\x1b]2674;".len() + n + ST.len());
        let (osc, body) = line.split_at(at);
        format!("{osc}{}{}:{}{ST}{body}", self.head, source.0, source.1)
    }

    /// The text without the marks, and the sources of its lines.  Only
    /// the marks made by this marker are taken away.
    pub fn strip(&self, text: &str) -> (String, Sources) {
        let mut out = String::with_capacity(text.len());
        let mut lines = vec![];
        for line in text.split_inclusive('\n') {
            let mut found = vec![];
            let mut rest = line;
            while let Some(at) = rest.find(&self.head) {
                let after = &rest[at + self.head.len()..];
                let parsed = after.find(ST).and_then(|end| {
                    let (f, l) = after[..end].split_once(':')?;
                    Some(((f.parse().ok()?, l.parse().ok()?), end + ST.len()))
                });
                match parsed {
                    Some((source, len)) => {
                        out.push_str(&rest[..at]);
                        found.push(source);
                        rest = &after[len..];
                    }
                    // not a mark: kept as it is
                    None => {
                        let keep = at + self.head.len();
                        out.push_str(&rest[..keep]);
                        rest = &rest[keep..];
                    }
                }
            }
            out.push_str(rest);
            lines.push(found);
        }
        (out, Sources(lines))
    }
}

/// The sources of the lines of the text, by the marks
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources(Vec<Vec<Source>>);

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
        let m = Marker::new();
        let text = format!("{}\n\n{}\n", m.mark("a", (0, 3)), m.mark("b\r", (0, 5)));
        let (out, s) = m.strip(&text);
        assert_eq!(out, "a\n\nb\r\n");
        assert_eq!(s, Sources(vec![vec![(0, 3)], vec![], vec![(0, 5)]]));
        assert_eq!(m.mark("  ", (0, 1)), "  ");
        assert_eq!(m.mark("\x1b[1m\x1b[m", (0, 1)), "\x1b[1m\x1b[m");
        // the OSC of the text, and the marks of another run, are kept
        let other = Marker {
            head: "\x1b]2675;other;".into(),
        };
        let text = format!(
            "x \x1b]2675;0:1\x1b\\ {} {}{}9\n",
            other.mark("y", (0, 2)),
            m.mark("z", (1, 4)),
            m.head
        );
        let (out, s) = m.strip(&text);
        assert_eq!(
            out,
            format!(
                "x \x1b]2675;0:1\x1b\\ {} z{}9\n",
                other.mark("y", (0, 2)),
                m.head
            )
        );
        assert_eq!(s, Sources(vec![vec![(1, 4)]]));
    }

    // the mark goes with the first part of a line folded again by the
    // layout; at the end, the run-in left it alone on a line, which was
    // blank when the mark was taken away
    #[test]
    fn mark_stays_with_the_text() {
        use ansi_text::{FoldOptions, Folder, Width};
        let m = Marker::new();
        let mut o = FoldOptions::new(Width::Columns(10));
        o.linebreak.runin = true;
        o.runin = 2;
        let folder = Folder::new(o).unwrap();
        let lines: Vec<String> = folder
            .chops(&m.mark("xxxxxxxxx、yy", (0, 1)))
            .map(|l| l.unwrap().text)
            .collect();
        let (out, s) = m.strip(&lines.join("\n"));
        assert_eq!(out, "xxxxxxxxx、\nyy");
        assert_eq!(s, Sources(vec![vec![(0, 1)], vec![]]));
        let lines: Vec<String> = folder
            .chops(&m.mark("xxxxxxxxx、", (0, 1)))
            .map(|l| l.unwrap().text)
            .collect();
        assert_eq!(m.strip(&lines.join("\n")).0, "xxxxxxxxx、");
    }

    // the OSC of ansicolumn is looked for at the start of a line
    #[test]
    fn mark_after_the_osc_of_ansicolumn() {
        let m = Marker::new();
        let line = m.mark("\x1b]2674;need=3\x1b\\# a", (0, 1));
        assert!(
            line.starts_with("\x1b]2674;need=3\x1b\\\x1b]2675;"),
            "{line:?}"
        );
        assert_eq!(m.strip(&line).0, "\x1b]2674;need=3\x1b\\# a");
    }

    #[test]
    fn screen_and_line() {
        // two panes: the left from line 10, the right from line 20
        let m = Marker::new();
        let line =
            |l: usize, r: usize| format!("{}  {}\n", m.mark("x", (0, l)), m.mark("y", (0, r)));
        let mut text = String::new();
        for i in 0..4 {
            text += &line(i, 4 + i);
        }
        for i in 0..4 {
            text += &line(8 + i, 12 + i);
        }
        let (_, s) = m.strip(&text);
        assert_eq!(s.at_screen(4, 4), Some((0, 8)));
        assert_eq!(s.at_screen(0, 4), Some((0, 0)));
        // the source 13 is in the right pane of the second page
        assert_eq!(s.line_for((0, 13), Some(4)), 4);
        assert_eq!(s.line_for((0, 13), None), 5);
        assert_eq!(s.line_for((0, 9), None), 5);
        assert_eq!(s.line_for((0, 5), None), 1);
        assert_eq!(s.line_for((0, 99), Some(4)), 4);
        // no source shown: the last before
        let (_, s) = m.strip(&format!("{}\n\n\n", m.mark("a", (0, 2))));
        assert_eq!(s.at_screen(1, 2), Some((0, 2)));
    }
}
