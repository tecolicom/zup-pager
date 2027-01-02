//! A file laid out in pages a few lines at a time: the pages are drawn
//! as the lines come, as `layout` and `render_all` draw them from all
//! the text.

use crate::Place;
use crate::document::{formfeed_parts, split_eol, take_file};
use crate::error::ColumnError;
use crate::layout::{
    Column, Contents, Group, Layout, Prepare, fill, horizontal, is_blank, next_pane, strip_marks,
};
use crate::render::Window;
use crate::settings::{Fillup, Settings};
use std::collections::VecDeque;

/// A line, or the form feed which ends a part
enum Item {
    Line(String),
    Break,
}

/// The layout of one file in pages, given a line at a time.  When
/// nothing is flushed, the lines drawn are those of `layout` and
/// `render_all` for all the text, the lines given each with a newline.
pub struct Stream {
    s: Settings,
    name: String,
    /// The name is taken from the text
    named: bool,
    /// The next line is the first of the text or of a part
    head: bool,
    span: usize,
    panes: usize,
    /// The lines of a pane; 0 for one pane of all the lines
    h: usize,
    prepare: Prepare,
    contents: Contents,
    /// The items before the first line which is not empty: a text of
    /// empty lines is not shown at all
    held: Vec<Item>,
    started: bool,
    /// Empty lines, which are not kept at the end of a part
    blanks: usize,
    /// The lines of the part not yet in panes
    rest: VecDeque<String>,
    /// The lines of the panes not yet drawn
    out: Vec<String>,
    /// The lines the part has put in panes
    part_lines: usize,
    /// The next pane is the first of a part, or of a page after a flush:
    /// no line of the pane before is moved to it
    fresh: bool,
    /// The page drawn next, from 1
    page: usize,
    /// With one pane of all the lines: a line not blank has come, and the
    /// blank lines are not taken out from the top any more
    top_done: bool,
    /// The blank lines taken out from the top of that pane, which are
    /// filled up at the end (the height is that of all the lines)
    top_removed: usize,
    /// With one pane of all the lines: its first line is drawn
    drawn: bool,
}

/// Whether a line of a pane is drawn the same when it is the first or the
/// last: the top and the bottom are on lines of their own, or the sides
/// are the same there
fn plain_rows(s: &Settings) -> bool {
    s.border.as_ref().is_none_or(|b| {
        let same = |row| {
            [Place::Left, Place::Right]
                .iter()
                .all(|&p| b.get(p, 1) == b.get(p, row))
        };
        (b.has_line(Place::Top) || s.blank.0 > 0 || same(0))
            && (b.has_line(Place::Bottom) || s.blank.1 > 0 || same(2))
    })
}

impl Stream {
    /// The layout of the file `name` by the settings; a name at the start
    /// of the text (`ESC]2674;file=NAME ESC\`) takes its place.
    /// One which comes first in a later part is for the pages from there,
    /// as those before it are already drawn.  The width of the
    /// panes must not be made of the lines (the number of the panes with
    /// --widen, or the width of a pane), and the height neither, but with
    /// one pane: `NotStreamable` otherwise, and with the files side by
    /// side.
    pub fn new(s: &Settings, name: &str) -> Result<Stream, ColumnError> {
        let known = s.pane_width.is_some() || (s.widen && s.panes.is_some());
        if !known || s.parallel {
            return Err(ColumnError::NotStreamable);
        }
        let (span, panes) = horizontal(0, s.panes, s)?;
        let bh = s.border_height();
        let h = if s.height > 0 {
            if s.height <= bh {
                return Err(ColumnError::NotEnoughHeight);
            }
            s.height - bh
        } else if panes == 1 && plain_rows(s) {
            0
        } else {
            return Err(ColumnError::NotStreamable);
        };
        Ok(Stream {
            s: s.clone(),
            name: name.to_string(),
            named: false,
            head: true,
            span,
            panes,
            h,
            prepare: Prepare::new(s)?,
            contents: Contents::new(span, s)?,
            held: vec![],
            started: false,
            blanks: 0,
            rest: VecDeque::new(),
            out: vec![],
            part_lines: 0,
            fresh: true,
            page: 1,
            top_done: false,
            top_removed: 0,
            drawn: false,
        })
    }

    /// Take a line (without its newline), and give the lines of the
    /// pages it completes, if any
    pub fn push(&mut self, line: &str) -> Result<Vec<String>, ColumnError> {
        let segments = if self.s.pagebreak {
            formfeed_parts(line)
        } else {
            vec![line.to_string()]
        };
        let mut out = vec![];
        for (i, seg) in segments.iter().enumerate() {
            if i > 0 {
                self.item(Item::Break, &mut out)?;
                self.head = true;
            }
            for mut l in split_eol(seg) {
                if std::mem::take(&mut self.head)
                    && let Some(name) = take_file(&mut l)
                    && !std::mem::replace(&mut self.named, true)
                {
                    self.name = name;
                }
                self.item(Item::Line(l), &mut out)?;
            }
        }
        Ok(out)
    }

    /// Whether lines are taken and not drawn yet
    pub fn pending(&self) -> bool {
        self.started && (!self.rest.is_empty() || !self.out.is_empty())
    }

    /// The page not full drawn, filled up to its height; the next line
    /// goes to the next page.  Nothing when there is nothing to draw.
    pub fn flush(&mut self) -> Vec<String> {
        let mut out = vec![];
        if !self.pending() || self.h == 0 {
            return out;
        }
        self.decide(true);
        let page = self.panes * self.h;
        while self.out.len() > page {
            let lines: Vec<String> = self.out.drain(..page).collect();
            out.extend(self.draw(lines, false));
        }
        fill(&mut self.out, page, &self.s.fillup_str);
        let lines = std::mem::take(&mut self.out);
        out.extend(self.draw(lines, false));
        self.fresh = true;
        out
    }

    /// A page of no line, with its border: after a flush, to fill up a
    /// screen higher than the page.  Nothing with one pane of all the
    /// lines.
    pub fn empty_page(&mut self) -> Vec<String> {
        if self.h == 0 {
            return vec![];
        }
        let lines = vec![self.s.fillup_str.clone(); self.panes * self.h];
        self.draw(lines, false)
    }

    /// The end of the text: the lines of the pages left
    pub fn finish(mut self) -> Result<Vec<String>, ColumnError> {
        let mut out = vec![];
        if !self.started {
            return Ok(out);
        }
        if self.h == 0 {
            // only blank lines: nothing is shown
            if !self.drawn {
                return Ok(out);
            }
            if self.s.fillup != Fillup::None {
                for _ in 0..self.top_removed {
                    let l = self.s.fillup_str.clone();
                    out.extend(self.draw_line(l));
                }
            }
            let (rows, at) = self.row_of(String::new(), true);
            out.extend(rows.into_iter().skip(at + 1));
            return Ok(out);
        }
        self.decide(true);
        let (h, fs) = (self.h, self.s.fillup_str.clone());
        match self.s.fillup {
            Fillup::None => {}
            Fillup::Pane => fill(&mut self.out, h, &fs),
            Fillup::Page => fill(&mut self.out, h * self.panes, &fs),
        }
        let page = self.panes * h;
        while !self.out.is_empty() {
            let n = page.min(self.out.len());
            let lines: Vec<String> = self.out.drain(..n).collect();
            let last = self.out.is_empty();
            out.extend(self.draw(lines, last));
        }
        Ok(out)
    }

    fn item(&mut self, it: Item, out: &mut Vec<String>) -> Result<(), ColumnError> {
        if self.started {
            return self.take(it, out);
        }
        let begins = matches!(&it, Item::Line(l) if !l.is_empty());
        self.held.push(it);
        if begins {
            self.started = true;
            for it in std::mem::take(&mut self.held) {
                self.take(it, out)?;
            }
        }
        Ok(())
    }

    fn take(&mut self, it: Item, out: &mut Vec<String>) -> Result<(), ColumnError> {
        match it {
            Item::Line(l) if l.is_empty() => self.blanks += 1,
            Item::Line(l) => {
                for _ in 0..std::mem::take(&mut self.blanks) {
                    self.line("", out)?;
                }
                self.line(&l, out)?;
            }
            Item::Break => {
                // the empty lines at the end of a part are not kept
                self.blanks = 0;
                self.end_part(out);
            }
        }
        Ok(())
    }

    fn line(&mut self, line: &str, out: &mut Vec<String>) -> Result<(), ColumnError> {
        for d in self.prepare.divide(line) {
            let (p, _) = self.prepare.line(&d);
            for f in self.contents.line(&p)? {
                if self.h > 0 {
                    self.rest.push_back(f);
                    continue;
                }
                // one pane of all the lines: only the blank lines at its
                // top are taken out
                if !self.top_done {
                    if !self.s.white_space && is_blank(&f) {
                        self.top_removed += 1;
                        continue;
                    }
                    self.top_done = true;
                }
                out.extend(self.draw_line(f));
            }
        }
        if self.h > 0 {
            self.decide(false);
            self.emit(out);
        }
        Ok(())
    }

    /// Put the lines in panes: with `all`, all of them; otherwise only
    /// while those after a pane are enough for its decision, which looks
    /// at most `2 * h` lines
    fn decide(&mut self, all: bool) {
        let h = self.h;
        loop {
            // the blank lines at the top of a pane are taken out before
            // the lines after it are counted; no line is moved to a pane
            // whose top is blank
            if !self.s.white_space && self.rest.front().is_some_and(|l| is_blank(l)) {
                while self.rest.front().is_some_and(|l| is_blank(l)) {
                    self.rest.pop_front();
                }
                self.fresh = true;
            }
            if self.rest.is_empty() || !(all || self.rest.len() > 2 * h) {
                break;
            }
            let before = self.out.len();
            if self.fresh {
                let mut t = vec![];
                next_pane(&mut t, &mut self.rest, h, &self.s);
                self.out.extend(t);
                self.fresh = false;
            } else {
                next_pane(&mut self.out, &mut self.rest, h, &self.s);
            }
            self.part_lines += self.out.len() - before;
        }
    }

    /// Draw the full pages.  The last pane of a page may lose its last
    /// line to the next pane, so that a page is drawn when a pane of the
    /// next is made, or when the next pane is fresh.
    fn emit(&mut self, out: &mut Vec<String>) {
        let page = self.panes * self.h;
        while self.out.len() > page || (self.fresh && self.out.len() >= page) {
            if self.out.is_empty() {
                break;
            }
            let lines: Vec<String> = self.out.drain(..page).collect();
            out.extend(self.draw(lines, false));
        }
    }

    /// A form feed: the part is put in panes, to the bottom of its last
    /// pane, which it takes even without a line
    fn end_part(&mut self, out: &mut Vec<String>) {
        if self.h == 0 {
            return;
        }
        self.decide(true);
        if self.part_lines == 0 {
            self.out.push(self.s.fillup_str.clone());
        }
        fill(&mut self.out, self.h, &self.s.fillup_str);
        self.part_lines = 0;
        self.fresh = true;
        self.emit(out);
    }

    /// Draw a line of the one pane of all the lines: the first with the
    /// top of the pane, whose bottom is drawn at the end
    fn draw_line(&mut self, line: String) -> Vec<String> {
        let (mut rows, at) = self.row_of(line, false);
        rows.truncate(at + 1);
        if std::mem::replace(&mut self.drawn, true) {
            rows.drain(..at);
        }
        rows
    }

    /// The one pane with only this line, and the row of the line in it
    fn row_of(&mut self, line: String, last: bool) -> (Vec<String>, usize) {
        let top = self
            .s
            .border
            .as_ref()
            .is_some_and(|b| b.has_line(Place::Top));
        self.page = 1;
        (self.draw(vec![line], last), top as usize + self.s.blank.0)
    }

    /// Draw a page of the lines of its panes
    fn draw(&mut self, mut lines: Vec<String>, last: bool) -> Vec<String> {
        strip_marks(&mut lines, &self.s);
        let h = if self.h == 0 { lines.len() } else { self.h };
        let page = self.page;
        self.page += 1;
        let panes_here = lines.len().div_ceil(h.max(1));
        let layout = Layout {
            span: self.span,
            panes: self.panes,
            groups: vec![Group {
                pages: None,
                columns: vec![Column {
                    name: self.name.clone(),
                    lines,
                }],
                spans: vec![self.span],
                height: Some(h),
                above: false,
                below: false,
                // not known before the end: one more
                total_pages: if last { page } else { page + 1 },
                total_panes: (page - 1) * self.panes + panes_here + usize::from(!last),
            }],
        };
        let windows: Vec<Window> = (0..self.panes)
            .map(|i| Window {
                column: 0,
                start: i * h,
            })
            .collect();
        layout.render_page(&self.s, 0, &windows, page)
    }
}
