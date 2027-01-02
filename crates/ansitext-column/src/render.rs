//! Rendering the layout: the panes in rows, with the border and labels.

use crate::border::Place;
use crate::label::{Label, Labels};
use crate::layout::{Group, Layout};
use crate::settings::Settings;
use ansitext::{FoldOptions, Folder, Width, display_width, replace_substr};
use ansitext_color::Painter;
use std::borrow::Cow;

/// Where a pane starts: the line `start` of the column `column`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Window {
    pub(crate) column: usize,
    pub(crate) start: usize,
}

fn paint(p: &Option<Painter>, text: &str) -> String {
    match p {
        Some(p) => p.paint(text),
        None => text.to_string(),
    }
}

/// What a label has besides the numbers of the pane and the page
struct More<'a> {
    panes: usize,
    pages: usize,
    left: &'a str,
    right: &'a str,
    up: &'a str,
    down: &'a str,
}

/// The values of a label
struct Values<'a> {
    n: usize,
    p: usize,
    /// The name for `%f`, without the directory
    base: Cow<'a, str>,
    /// The name for `%F`, as it is given
    file: Cow<'a, str>,
    more: More<'a>,
}

impl<'a> Values<'a> {
    fn new(n: usize, p: usize, file: &'a str, more: More<'a>) -> Values<'a> {
        Values {
            n,
            p,
            base: basename(file).into(),
            file: file.into(),
            more,
        }
    }
}

fn basename(file: &str) -> &str {
    let f = file.trim_end_matches('/');
    match f.rfind('/') {
        Some(i) => &f[i + 1..],
        None if f.is_empty() && !file.is_empty() => "/",
        None => f,
    }
}

/// Expand `%n %p %f %F %N %P %L %R %U %D` and `%%`
fn expand(format: &str, v: &Values, n: usize, p: usize) -> String {
    let mut out = String::new();
    let mut it = format.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let m = &v.more;
        match it.peek() {
            Some('n') => out.push_str(&n.to_string()),
            Some('p') => out.push_str(&p.to_string()),
            Some('f') => out.push_str(&v.base),
            Some('F') => out.push_str(&v.file),
            Some('N') => out.push_str(&m.panes.to_string()),
            Some('P') => out.push_str(&m.pages.to_string()),
            Some('L') => out.push_str(m.left),
            Some('R') => out.push_str(m.right),
            Some('U') => out.push_str(m.up),
            Some('D') => out.push_str(m.down),
            Some('%') => out.push('%'),
            _ => {
                out.push('%');
                continue;
            }
        }
        it.next();
    }
    out
}

/// Whether the format has `%c`
fn has(format: &str, c: char) -> bool {
    let mut it = format.chars();
    while let Some(x) = it.next() {
        if x == '%' && it.next() == Some(c) {
            return true;
        }
    }
    false
}

/// Which part of a name is kept when it is shortened
#[derive(Clone, Copy)]
enum Keep {
    Start,
    End,
}

/// The name of `n` characters of it, and the mark of what is cut
fn cut(name: &str, n: usize, keep: Keep) -> String {
    match keep {
        Keep::Start => format!("{}…", name.chars().take(n).collect::<String>()),
        Keep::End => {
            let skip = name.chars().count().saturating_sub(n);
            format!("…{}", name.chars().skip(skip).collect::<String>())
        }
    }
}

/// A label with its place on a line
struct Placed {
    at: isize,
    width: usize,
    text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    Left,
    Center,
    Right,
}

impl Settings {
    fn width_of(&self, s: &str) -> usize {
        display_width(s, self.fold.ambiguous, None)
    }

    fn border_get(&self, place: Place, row: usize) -> String {
        self.border
            .as_ref()
            .map_or_else(String::new, |b| b.get(place, row))
    }

    /// The names shortened when the labels do not fit in the width, so
    /// that they do not go over each other or the next pane: `%f` at its
    /// end, then `%F` at its start
    fn shorten(&self, v: &mut Values, labels: &[&Option<Label>; 3], width: usize) {
        let formats: Vec<&str> = labels
            .iter()
            .filter_map(|l| l.as_ref().map(|l| l.format.as_str()))
            .collect();
        let fits = |v: &Values| {
            let w: usize = formats
                .iter()
                .map(|f| self.width_of(&expand(f, v, v.n, v.p)))
                .sum();
            w <= width
        };
        for (c, keep) in [('f', Keep::Start), ('F', Keep::End)] {
            if !formats.iter().any(|f| has(f, c)) || fits(v) {
                continue;
            }
            let name = if c == 'f' { &v.base } else { &v.file }.to_string();
            let mut set = |n: usize| {
                let s = Cow::Owned(cut(&name, n, keep));
                if c == 'f' {
                    v.base = s;
                } else {
                    v.file = s;
                }
                fits(v)
            };
            // the most characters which fit, from 0 to all but one
            let (mut lo, mut hi) = (0, name.chars().count());
            if hi == 0 {
                continue;
            }
            while lo + 1 < hi {
                let mid = lo.midpoint(hi);
                if set(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            set(lo);
        }
    }

    /// Put the labels on a line of the border.  The line is divided once
    /// for all of them, as it may have thousands of panes.  When some are
    /// over others they are put one by one, the later over the earlier.
    fn overlay(&self, line: String, labels: &[Placed]) -> String {
        let mut o = FoldOptions::new(Width::Unlimited);
        o.ambiguous = self.fold.ambiguous;
        let mut sorted: Vec<&Placed> = labels.iter().collect();
        sorted.sort_by_key(|l| l.at);
        let mut end = 0;
        let apart = sorted.iter().all(|l| {
            let apart = l.width > 0 && l.at >= end;
            end = l.at + l.width as isize;
            apart
        });
        if !apart {
            return labels.iter().fold(line, |line, l| {
                match replace_substr(&line, l.at, Some(l.width), &l.text, &o) {
                    Ok(Some(line)) => line,
                    _ => line,
                }
            });
        }
        let Ok(folder) = Folder::new(o) else {
            return line;
        };
        let mut chops = folder.chops(&line);
        let mut out = String::with_capacity(line.len());
        let mut take = |width: Width| match chops.next_with(width) {
            Some(Ok(l)) => l.text,
            _ => String::new(),
        };
        let mut end = 0;
        for l in sorted {
            // not negative, as they are in order from 0
            out.push_str(&take(Width::Columns((l.at - end) as usize)));
            take(Width::Columns(l.width));
            out.push_str(&l.text);
            end = l.at + l.width as isize;
        }
        out.push_str(&take(Width::Unlimited));
        out
    }

    /// Where to put the labels on a line of the border, between the
    /// columns `fs` and `fe`; `ml` and `mr` are the margins `@0` reaches
    fn place(
        &self,
        (fs, fe): (usize, usize),
        (ml, mr): (usize, usize),
        mut v: Values,
        labels: [&Option<Label>; 3],
        // the columns a label with a name can take, when it is less
        room: Option<usize>,
    ) -> Vec<Placed> {
        self.shorten(&mut v, &labels, room.unwrap_or(fe.saturating_sub(fs)));
        let v = &v;
        let (fs, fe, ml, mr) = (fs as isize, fe as isize, ml as isize, mr as isize);
        let pos = |spot: Spot, offset: Option<usize>, lw: isize| match spot {
            Spot::Left => fs - ml + offset.map_or(ml, |o| o as isize),
            Spot::Right => fe + mr - offset.map_or(mr, |o| o as isize) - lw,
            Spot::Center => fs + (fe - fs - lw) / 2,
        };
        let mut placed = vec![];
        for (spot, label) in [
            (Spot::Left, labels[0]),
            (Spot::Right, labels[2]),
            (Spot::Center, labels[1]),
        ] {
            let Some(label) = label else { continue };
            if label.format.is_empty() {
                continue;
            }
            let text = expand(&label.format, v, v.n, v.p);
            if label.marked && text.chars().all(char::is_whitespace) {
                continue;
            }
            let lw = self.width_of(&text) as isize;
            let mut at = pos(spot, label.offset, lw);
            // a label in the middle grows to the left first
            if spot == Spot::Center && label.format.contains('%') {
                let narrow = self.width_of(&expand(&label.format, v, 1, 1)) as isize;
                if lw > narrow {
                    at = pos(spot, label.offset, narrow) - (lw - narrow + 1) / 2;
                }
            }
            placed.push(Placed {
                at,
                width: lw as usize,
                text: paint(&self.colors.border_label, &text),
            });
        }
        placed
    }
}

fn labels_at(l: &Labels, top: bool) -> [&Option<Label>; 3] {
    if top {
        [&l.nw, &l.n, &l.ne]
    } else {
        [&l.sw, &l.s, &l.se]
    }
}

fn has_labels(l: &Labels, top: bool) -> bool {
    labels_at(l, top).iter().any(|l| l.is_some())
}

/// A row of panes to be drawn
struct Row<'a> {
    panes: Vec<&'a [String]>,
    spans: Vec<usize>,
    names: Vec<&'a str>,
    /// The pages of each pane, for columns of pages
    pages: Option<&'a [usize]>,
    /// The page, from 1
    page: usize,
    /// Whether a file is above or below this one
    above: bool,
    below: bool,
    total_pages: usize,
    total_panes: usize,
}

impl Layout {
    fn draw(&self, s: &Settings, row: &Row) -> Vec<String> {
        let mut out = vec![];
        let top = s.border_get(Place::Top, 0);
        let bottom = s.border_get(Place::Bottom, 0);
        let border = |place, pos| paint(&s.colors.border, &s.border_get(place, pos));
        // the margins which go with the text, and the border without them
        let (ml, mr) = match &s.border {
            Some(b) if s.paint_margin && s.colors.text.is_some() => b.inset(),
            _ => (0, 0),
        };
        let bare = |place, pos| {
            let t = s.border_get(place, pos);
            let n = t.chars().count();
            let skip = if place == Place::Left { 0 } else { mr };
            let end = if place == Place::Right { n } else { n - ml };
            let t: String = t.chars().take(end).skip(skip).collect();
            paint(&s.colors.border, &t)
        };
        // the panes of a column of pages are numbered in it
        let n0 = match row.pages {
            Some(_) => row.page - 1,
            None => (row.page - 1) * self.panes,
        };
        let npanes = row.panes.len();
        let bw = |place| s.width_of(&s.border_get(place, 0));
        let (bw_l, bw_c, bw_r) = (bw(Place::Left), bw(Place::Center), bw(Place::Right));
        // `own`: the pages of the column, for a pane of a column of pages
        let more = |i: Option<usize>, own: Option<usize>| {
            let m = &s.marks;
            let total_pages = own.unwrap_or(row.total_pages);
            More {
                panes: own.unwrap_or(row.total_panes),
                pages: total_pages,
                left: match i {
                    None => "",
                    Some(i) if i > 0 => &m.left,
                    _ => &m.left_end,
                },
                right: match i {
                    None => "",
                    Some(i) if i + 1 < npanes => &m.right,
                    _ => &m.right_end,
                },
                up: if row.page > 1 || row.above {
                    &m.up
                } else {
                    &m.up_end
                },
                down: if row.page < total_pages || row.below {
                    &m.down
                } else {
                    &m.down_end
                },
            }
        };
        let line_of = |side: &str, pos: usize, is_top: bool| {
            let fill: Vec<String> = row.spans[..npanes.min(row.spans.len())]
                .iter()
                .map(|&w| paint(&s.colors.border, &side.repeat(w)))
                .collect();
            let mut line = [
                border(Place::Left, pos),
                fill.join(&border(Place::Center, pos)),
                border(Place::Right, pos),
            ]
            .concat();
            if has_labels(&s.labels, is_top) {
                let mut fp = bw_l;
                let mut placed = vec![];
                for i in 0..npanes {
                    let name = row.names.get(i).copied().unwrap_or("");
                    let more = more(Some(i), row.pages.and_then(|p| p.get(i).copied()));
                    // no label below the last page of a column
                    if row.pages.is_none() || row.page <= more.pages {
                        let n = if row.pages.is_some() { n0 } else { n0 + i };
                        placed.extend(s.place(
                            (fp, fp + self.span),
                            (bw_l, bw_r),
                            Values::new(n + 1, row.page, name, more),
                            labels_at(&s.labels, is_top),
                            None,
                        ));
                    }
                    fp += self.span + bw_c;
                }
                line = s.overlay(line, &placed);
            }
            if has_labels(&s.page_labels, is_top) {
                let w = s.width_of(&line);
                let name = row.names.first().copied().unwrap_or("");
                // with labels on the panes, a name is in the first pane,
                // and not over its other labels
                let [_, center, right] = labels_at(&s.labels, is_top);
                let others: Vec<&Label> = [center, right].into_iter().flatten().collect();
                let room = (!others.is_empty()).then(|| {
                    let v = Values::new(n0 + 1, row.page, name, more(Some(0), None));
                    let taken = others
                        .iter()
                        .map(|l| s.width_of(&expand(&l.format, &v, v.n, v.p)));
                    self.span.saturating_sub(taken.sum())
                });
                let v = Values::new(n0 + 1, row.page, name, more(None, None));
                let placed = s.place(
                    (1, w.saturating_sub(1)),
                    (1, 1),
                    v,
                    labels_at(&s.page_labels, is_top),
                    room,
                );
                line = s.overlay(line, &placed);
            }
            line
        };
        if !top.is_empty() {
            out.push(line_of(&top, 0, true));
        }
        let text = row.panes.iter().map(|p| p.len()).max().unwrap_or(0);
        let (above, below) = s.blank;
        let max = above + text + below;
        for i in 0..max {
            let blank = i < above || i >= above + text;
            let pos = if top.is_empty() && i == 0 {
                0
            } else if bottom.is_empty() && i + 1 == max {
                2
            } else {
                1
            };
            let mut spans = row.spans.iter();
            let panes: Vec<String> = row
                .panes
                .iter()
                .filter_map(|p| {
                    let line = if blank { "" } else { p.get(i - above)? };
                    let w = *spans.next().unwrap_or(&self.span);
                    let pad = w.saturating_sub(s.width_of(line));
                    let (l, r) = (" ".repeat(ml), " ".repeat(pad + mr));
                    Some(paint(&s.colors.text, &format!("{l}{line}{r}")))
                })
                .collect();
            out.push(
                [
                    bare(Place::Left, pos),
                    panes.join(&bare(Place::Center, pos)),
                    bare(Place::Right, pos),
                ]
                .concat(),
            );
        }
        if !bottom.is_empty() {
            out.push(line_of(&bottom, 2, false));
        }
        out
    }

    fn page_row<'a>(&self, g: &'a Group, windows: &[Window], page: usize) -> Row<'a> {
        let mut row = Row {
            panes: vec![],
            spans: vec![],
            names: vec![],
            pages: g.pages.as_deref(),
            page,
            above: g.above,
            below: g.below,
            total_pages: g.total_pages,
            total_panes: g.total_panes,
        };
        for w in windows {
            let Some(c) = g.columns.get(w.column) else {
                continue;
            };
            let end = g
                .height
                .map_or(c.lines.len(), |h| (w.start + h).min(c.lines.len()));
            let lines = c.lines.get(w.start..end).unwrap_or(&[]);
            // no pane after the end of a file in pages; a file side by side
            // has its pane, empty or not
            if lines.is_empty() && g.height.is_some() && g.pages.is_none() {
                continue;
            }
            row.panes.push(lines);
            row.spans
                .push(g.spans.get(w.column).copied().unwrap_or(self.span));
            row.names.push(&c.name);
        }
        row
    }

    /// Draw the windows of the group as one screen: the pane `i` shows
    /// the lines of `windows[i]`, the height of the group from its start
    /// (all the rest with no height).  `page` is the page of the labels,
    /// from 1.  The lines have no newline.
    pub(crate) fn render_page(
        &self,
        s: &Settings,
        group: usize,
        windows: &[Window],
        page: usize,
    ) -> Vec<String> {
        let Some(g) = self.groups.get(group) else {
            return vec![];
        };
        self.draw(s, &self.page_row(g, windows, page.max(1)))
    }

    /// All the output of ansicolumn: the pages of each file, or the files
    /// side by side with the names above them; a newline after each line
    pub fn render_all(&self, s: &Settings) -> String {
        let mut out = String::new();
        let mut push = |lines: Vec<String>| {
            for l in lines {
                out.push_str(&l);
                out.push('\n');
            }
        };
        for (gi, g) in self.groups.iter().enumerate() {
            match g.height {
                Some(h) if g.pages.is_some() => {
                    if s.filename {
                        push(vec![names_above(g, s)]);
                    }
                    for p in 0..g.total_pages {
                        let windows: Vec<Window> = (0..g.columns.len())
                            .map(|i| Window {
                                column: i,
                                start: p * h,
                            })
                            .collect();
                        push(self.render_page(s, gi, &windows, p + 1));
                    }
                }
                Some(h) => {
                    let len = g.columns.first().map_or(0, |c| c.lines.len());
                    let pages = len.div_ceil(self.panes * h.max(1));
                    for p in 0..pages {
                        let windows: Vec<Window> = (0..self.panes)
                            .map(|i| Window {
                                column: 0,
                                start: (p * self.panes + i) * h,
                            })
                            .collect();
                        push(self.render_page(s, gi, &windows, p + 1));
                    }
                }
                None => {
                    if s.filename {
                        push(vec![names_above(g, s)]);
                    }
                    let windows: Vec<Window> = (0..g.columns.len())
                        .map(|i| Window {
                            column: i,
                            start: 0,
                        })
                        .collect();
                    push(self.render_page(s, gi, &windows, gi + 1));
                }
            }
        }
        out
    }
}

/// The names of files side by side, above them
fn names_above(g: &Group, s: &Settings) -> String {
    let bw_c = s.border_width(Place::Center);
    let mut header = String::new();
    let last = g.columns.len().saturating_sub(1);
    for (i, c) in g.columns.iter().enumerate() {
        let name = s.filename_format.replace("%s", &c.name).replace("%%", "%");
        if i < last {
            header.push_str(&fit(&name, g.spans[i] + bw_c, s));
        } else {
            header.push_str(&name);
        }
    }
    header
}

/// The text cut or padded to the width (`%-W.Ws`)
fn fit(text: &str, width: usize, s: &Settings) -> String {
    let mut o = FoldOptions::new(Width::Columns(width.max(1)));
    o.ambiguous = s.fold.ambiguous;
    let mut t = if width == 0 {
        String::new()
    } else {
        ansitext::Folder::new(o).map_or_else(|_| text.to_string(), |f| f.fold(text).text)
    };
    let pad = width.saturating_sub(s.width_of(&t));
    t.push_str(&" ".repeat(pad));
    t
}

#[cfg(test)]
mod tests {
    use crate::{Document, Settings, layout};

    // each pane shows the lines of its own window
    #[test]
    fn independent_windows() {
        let s = Settings {
            width: 40,
            panes: Some(2),
            height: 4,
            ..Settings::default()
        };
        let text: String = (0..10).map(|i| format!("line {i}\n")).collect();
        let l = layout(vec![Document::new("t", &text, true)], &s).unwrap();
        let w = [
            super::Window {
                column: 0,
                start: 0,
            },
            super::Window {
                column: 0,
                start: 3,
            },
        ];
        let page = l.render_page(&s, 0, &w, 1);
        assert_eq!(page.len(), 4);
        for (i, row) in page.iter().enumerate() {
            let row = ansitext::strip_sequences(row);
            assert!(row.contains(&format!("line {i} ")), "{row}");
            assert!(row.contains(&format!("line {}", i + 3)), "{row}");
        }
    }
}
