//! Dividing a text into lines.

use crate::buffer::Rest;
use crate::fold::{Folder, Line};
use crate::options::{FoldError, Width};

impl Folder {
    /// Divide the whole text into lines.
    pub fn chops(&self, text: &str) -> Chops<'_> {
        Chops {
            folder: self,
            rest: Rest::new(text),
            state: Progress::New,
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
}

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
        let (line, progress) = self.folder.fold_rest(columns, &mut self.rest);
        if !progress {
            return self.fail(FoldError::NoProgress);
        }
        // An empty line is not the end when there is text after it: trim
        // makes a line of spaces empty.
        (!line.text.is_empty() || !self.rest.is_empty()).then_some(Ok(line))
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
            let v: Vec<_> = f.chops("abcdef").take(10).collect();
            assert_eq!(v.last(), Some(&Err(FoldError::NoProgress)), "{p} {n}");
            assert!(v.len() < 10);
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
}
