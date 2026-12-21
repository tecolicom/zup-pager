//! The text left to be folded.

/// A string which is consumed from the head, and to which colors, words
/// and so on are put back at the head.
///
/// The consumed part is kept as room to write in, so that the rest does
/// not have to be copied for every line.
#[derive(Clone, Debug)]
pub(crate) struct Rest {
    buf: String,
    /// The text begins here.
    start: usize,
}

impl Rest {
    pub fn new(text: &str) -> Self {
        Rest {
            buf: text.to_string(),
            start: 0,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.buf[self.start..]
    }

    pub fn len(&self) -> usize {
        self.buf.len() - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Remove from the head.  It must be at a character boundary.
    pub fn consume(&mut self, bytes: usize) {
        self.start += bytes;
        debug_assert!(self.buf.is_char_boundary(self.start));
    }

    pub fn prepend(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        if self.start < s.len() {
            // twice as large every time, to be linear in total
            let room = s.len() + self.len();
            let mut buf = String::with_capacity(room + self.len());
            buf.extend(std::iter::repeat_n(' ', room));
            buf.push_str(self.as_str());
            self.buf = buf;
            self.start = room;
        }
        let at = self.start - s.len();
        // the consumed text may have a character over the place
        let boundary = self.buf.floor_char_boundary(at);
        if boundary < at {
            self.buf
                .replace_range(boundary..self.start, &" ".repeat(self.start - boundary));
        }
        self.buf.replace_range(at..self.start, s);
        self.start = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepends_over_what_is_consumed() {
        let mut r = Rest::new("漢字abc");
        r.consume(3);
        r.prepend("\x1b[31m");
        assert_eq!(r.as_str(), "\x1b[31m字abc");
        r.prepend(&"x".repeat(100));
        assert_eq!(r.as_str().len(), 111);
        r.consume(105);
        assert_eq!(r.as_str(), "字abc");
        r.consume(6);
        assert_eq!(r.as_str(), "");
    }

    #[test]
    fn prepends_in_the_middle_of_a_character() {
        // the place to write is not a character boundary of the old text
        for n in 1..=9 {
            let mut r = Rest::new("漢字仮名");
            r.consume(9);
            let s = "x".repeat(n);
            r.prepend(&s);
            assert_eq!(r.as_str(), s + "名");
        }
    }
}
