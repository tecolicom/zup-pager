//! Dividing a text into lines.

use crate::buffer::Rest;
use crate::fold::{Folder, Line};
use crate::options::{FoldError, Width};
use crate::seq::strip_sequences;

impl Folder {
    /// Divide the whole text into lines.
    pub fn chops(&self, text: &str) -> Chops<'_> {
        Chops {
            folder: self,
            rest: Rest::new(text),
            state: Progress::New,
            least: (usize::MAX, usize::MAX),
            stalled: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    New,
    Going,
    Failed,
}

/// The lines of a text, made by [`Folder::chops`].  After an error there
/// are no more lines.
#[derive(Clone, Debug)]
pub struct Chops<'a> {
    folder: &'a Folder,
    rest: Rest,
    state: Progress,
    /// The least of the original text and of the text put back, so far
    least: (usize, usize),
    /// The number of lines since then
    stalled: usize,
}

/// Lines which take nothing from the text, before they are given up.  One
/// is usual, as a half of a wide character is put back.
const MAX_STALLED: usize = 16;

impl Chops<'_> {
    /// The next line in a width of its own.  `Width::Columns(0)` gives an
    /// empty line, and takes nothing from the text.
    pub fn next_with(&mut self, width: Width) -> Option<Result<Line, FoldError>> {
        if self.state == Progress::Failed {
            return None;
        }
        if width == Width::Columns(0) {
            return Some(Ok(Line {
                text: String::new(),
                width: 0,
            }));
        }
        // an empty text can have a line, of padding
        if self.rest.is_empty() && self.state != Progress::New {
            return None;
        }
        self.state = Progress::Going;
        let columns = match self.folder.columns(width) {
            Ok(n) => n,
            Err(e) => return self.fail(e),
        };
        self.rest.mark();
        let line = self.folder.fold_rest(columns, &mut self.rest);
        if !self.rest.is_empty() && (self.rest.is_unchanged() || self.is_stalled()) {
            return self.fail(FoldError::NoProgress);
        }
        // An empty line is not the end when there is text after it: trim
        // makes a line of spaces empty.
        (!line.text.is_empty() || !self.rest.is_empty()).then_some(Ok(line))
    }

    /// If the text has not become shorter for lines.  The rest can change
    /// all the same, when colors or parts of the prefix are added to it.
    fn is_stalled(&mut self) -> bool {
        let (carried, left) = self.rest.carried();
        // the length without sequences is needed only when nothing is taken
        let now = if left < self.least.0 {
            (left, usize::MAX)
        } else {
            (left, strip_sequences(carried).len())
        };
        if now < self.least {
            self.least = now;
            self.stalled = 0;
        } else {
            self.stalled += 1;
        }
        self.stalled > MAX_STALLED
    }

    fn fail(&mut self, e: FoldError) -> Option<Result<Line, FoldError>> {
        self.state = Progress::Failed;
        Some(Err(e))
    }

    /// The text left.  Colors and links are opened again at the head.
    pub fn rest(&self) -> &str {
        self.rest.as_str()
    }
}

impl Iterator for Chops<'_> {
    type Item = Result<Line, FoldError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_with(self.folder.options().width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::{Boundary, FoldOptions, Linebreak};

    fn w(n: usize) -> FoldOptions {
        FoldOptions::new(Width::Columns(n))
    }
    fn c(text: &str, o: FoldOptions) -> Vec<String> {
        Folder::new(o)
            .unwrap()
            .chops(text)
            .map(|l| l.unwrap().text)
            .collect()
    }

    #[test]
    fn word() {
        let o = FoldOptions {
            boundary: Boundary::Word,
            ..w(10)
        };
        assert_eq!(c("hello world again", o), ["hello ", "world ", "again"]);
    }
    #[test]
    fn kinsoku() {
        let o = FoldOptions {
            linebreak: Linebreak {
                runin: true,
                runout: true,
            },
            ..w(4)
        };
        assert_eq!(c("漢字。漢「字」", o), ["漢字。", "漢", "「字」"]);
    }
    #[test]
    fn no_line_of_the_end_of_a_link_after_runin() {
        let o = || FoldOptions {
            linebreak: Linebreak {
                runin: true,
                runout: true,
            },
            ..w(3)
        };
        let (open, close) = ("\x1b]8;;http://x\x1b\\", "\x1b]8;;\x1b\\");
        for (tail, want) in [
            (format!("{close}\x1b[m"), format!("{close}\x1b[m\x1b[m")),
            (close.to_string(), format!("{close}\x1b[m")),
            (format!("\x1b[m{close}"), format!("\x1b[m{close}")),
        ] {
            let got = c(&format!("{open}\x1b[3mabc:{tail}"), o());
            assert_eq!(got, [format!("{open}\x1b[3mabc:{want}")], "{tail:?}");
        }
        // text after them is on the next line, in the link or not
        assert_eq!(
            c(&format!("{open}abc:{close}d"), o()),
            [format!("{open}abc:{close}"), format!("{open}{close}d")]
        );
    }
    #[test]
    fn trimmed_empty_line_is_not_the_end() {
        let o = FoldOptions { trim: true, ..w(4) };
        assert_eq!(
            c("aaaa bbbb        cccc", o),
            ["aaaa", " bbb", "b", "", " ccc", "c"]
        );
    }
    #[test]
    fn prefix() {
        let o = |n| FoldOptions {
            prefix: "> ".into(),
            ..w(n)
        };
        assert_eq!(c("abcdefghij", o(5)), ["abcde", "> fgh", "> ij"]);
        assert_eq!(c("abc\x0cdef", o(10)), ["abc", "> \x0cdef"]);
    }
    #[test]
    fn too_wide_prefix_is_an_error() {
        // the Perl version dies or never ends
        for (p, n) in [(">>", 2), (">>>", 2), (">>>", 1)] {
            let f = Folder::new(FoldOptions {
                prefix: p.into(),
                ..w(n)
            })
            .unwrap();
            let v: Vec<_> = f.chops("abcdef").take(40).collect();
            assert_eq!(v.last(), Some(&Err(FoldError::NoProgress)), "{p} {n}");
            assert!(v.len() < 40);
        }
    }
    #[test]
    fn colored_prefix_is_not_taken_as_no_progress() {
        for (prefix, width, text) in [
            (
                "\x1b[38;2;100;100;100m|\x1b[m ",
                20,
                "The quick brown fox jumps over the lazy dog",
            ),
            ("\x1b[32m│\x1b[m ", 10, "abcdefghijklmnopqrstuvwxyz"),
            (">\x1b[34;1m\x1b[m ", 10, "ab\ncd\nef"),
            ("0", 1, "0123"),
        ] {
            let o = FoldOptions {
                prefix: prefix.into(),
                ..w(width)
            };
            let lines = c(text, o);
            // "0" is false in Perl, and is not put
            let put = if prefix == "0" { "" } else { prefix };
            let joined: String = lines[0].clone()
                + &lines[1..]
                    .iter()
                    .map(|l| l.strip_prefix(put).unwrap())
                    .collect::<String>();
            assert_eq!(joined, text);
        }
    }
    #[test]
    fn no_progress_is_always_found() {
        let tab = FoldOptions {
            prefix: "\t".into(),
            expand: true,
            ..w(8)
        };
        let half = FoldOptions {
            splitwide: true,
            lefthalf: '漢',
            righthalf: '字',
            ..w(1)
        };
        let color = FoldOptions {
            prefix: "\x1b[31m>>".into(),
            ..w(2)
        };
        for (text, o) in [("abcdefghijkl", tab), ("a漢字b", half), ("abcdef", color)] {
            let v: Vec<_> = Folder::new(o).unwrap().chops(text).take(100).collect();
            assert_eq!(v.last(), Some(&Err(FoldError::NoProgress)), "{text}");
            assert!(v.len() < 100);
        }
    }
    #[test]
    fn width_list() {
        let f = Folder::new(FoldOptions::new(Width::Unlimited)).unwrap();
        let mut c = f.chops("1223334444");
        let got = [1, 0, 2, 3].map(|n| c.next_with(Width::Columns(n)).unwrap().unwrap().text);
        assert_eq!(got, ["1", "", "22", "333"]);
        assert_eq!(c.rest(), "4444");
        assert_eq!(c.next_with(Width::Unlimited).unwrap().unwrap().text, "4444");
        assert_eq!(c.next_with(Width::Columns(3)), None);
    }
    #[test]
    fn empty_text() {
        assert!(c("", w(3)).is_empty());
        assert_eq!(
            c(
                "",
                FoldOptions {
                    padding: true,
                    ..w(3)
                }
            ),
            ["   "]
        );
    }

    /// Many marks on a character next to a no-break space are looked at
    /// once, not once for each of them.
    #[test]
    fn words_with_many_marks_in_linear_time() {
        let mut o = w(4);
        o.boundary = Boundary::Word;
        let start = std::time::Instant::now();
        for (head, mark, tail) in [
            ("x ab", "\u{301}", "\u{a0}c"),
            ("x \u{a0}\u{e01}", "\u{e31}", "c"),
            ("x \u{a0}\u{e01}", "\u{e31}", "\u{a0}c"),
            ("x a", "\u{e31}", "\u{a0}c"),
        ] {
            let text = format!("{head}{}{tail}", mark.repeat(10000));
            assert_eq!(c(&text, o.clone()).concat(), text);
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
    }
}
