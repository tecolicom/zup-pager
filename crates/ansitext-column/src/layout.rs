//! The layout: the lines of the files folded and put in panes.

use crate::border::Place;
use crate::document::Document;
use crate::error::ColumnError;
use crate::settings::{Fillup, LineStyle, Settings};
use ansitext::{Boundary, FoldOptions, Folder, Linebreak, Width};
use std::collections::VecDeque;

/// The files laid out in panes, to be rendered.  The fields are for
/// the tests, not a part of the interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The width of a pane, without the border
    #[doc(hidden)]
    pub span: usize,
    /// The number of panes in a row
    #[doc(hidden)]
    pub panes: usize,
    /// A file each, or the files side by side
    #[doc(hidden)]
    pub groups: Vec<Group>,
}

/// What is shown in a row of panes: a file in pages, or files side by
/// side
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// A file in pages has one column, of all its lines: the pane `i` of
    /// the page `p` is the `height` lines from `(p * panes + i) * height`.
    /// Files side by side have a column each.
    #[doc(hidden)]
    pub columns: Vec<Column>,
    /// The width of each column
    #[doc(hidden)]
    pub spans: Vec<usize>,
    /// The lines of a pane in pages, without the border; none for files
    /// side by side, which are as long as the longest
    #[doc(hidden)]
    pub height: Option<usize>,
    /// The number of the pages of each column, for files side by side in
    /// pages: the page `p` has the `height` lines of each from
    /// `p * height`
    #[doc(hidden)]
    pub pages: Option<Vec<usize>>,
    /// Whether a file is above or below this one, for the marks of the
    /// labels: files in pages are shown one after another
    #[doc(hidden)]
    pub above: bool,
    #[doc(hidden)]
    pub below: bool,
    /// The numbers of all the pages and panes, for the labels
    #[doc(hidden)]
    pub total_pages: usize,
    #[doc(hidden)]
    pub total_panes: usize,
}

/// The lines of a file
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    #[doc(hidden)]
    pub name: String,
    #[doc(hidden)]
    pub lines: Vec<String>,
}

fn div(a: isize, b: isize) -> isize {
    (a + b - 1) / b
}

fn roundup(a: isize, b: isize) -> isize {
    if b == 0 { a } else { div(a, b) * b }
}

pub(crate) fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

use crate::intact::{GROUP as GROUP_SEP, GROUP_FIRST, SEP as INTACT_SEP};

fn group_mark(line: &str) -> Option<char> {
    line.chars()
        .next()
        .filter(|&c| c == GROUP_SEP || c == GROUP_FIRST)
}

/// The OSC of ansicolumn at the start of a line (`ESC]2674;...ST`):
/// its parameters and its length
pub(crate) fn line_osc(line: &str) -> Option<(&str, usize)> {
    let rest = line.strip_prefix("\x1b]2674;")?;
    let end = rest.find(['\x07', '\x1b']).unwrap_or(rest.len());
    let after = &rest[end..];
    let st = if after.starts_with('\x07') {
        1
    } else if after.starts_with("\x1b\\") {
        2
    } else {
        return None;
    };
    Some((&rest[..end], 7 + end + st))
}

/// The line without the OSCs of ansicolumn at its start: the name of the
/// file may come before another
#[doc(hidden)]
pub fn strip_line_osc(line: &str) -> &str {
    let mut line = line;
    while let Some((_, n)) = line_osc(line) {
        line = &line[n..];
    }
    line
}

/// need=N of the OSC, or 0: the line needs N lines in the pane, itself
/// included
fn line_need(line: &str) -> usize {
    line_osc(line)
        .and_then(|(p, _)| {
            p.split(';')
                .find_map(|kv| kv.strip_prefix("need="))
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|n| n.parse().ok())
        })
        .unwrap_or(0)
}

/// The lines folded from a line are all needed
fn add_need(line: &str, add: usize) -> String {
    let need = line_need(line);
    if need == 0 {
        return line.to_string();
    }
    let (params, n) = line_osc(line).unwrap();
    let params: Vec<String> = params
        .split(';')
        .map(|kv| match kv.strip_prefix("need=") {
            Some(_) => format!("need={}", need.saturating_add(add)),
            None => kv.to_string(),
        })
        .collect();
    format!("\x1b]2674;{}\x1b\\{}", params.join(";"), &line[n..])
}

/// --intact: a line divided into the lines it joins, each with its mark
/// (INTACT_SEP, then GROUP_FIRST or GROUP_SEP for a line of a group)
fn divide_intact(line: &str) -> Vec<String> {
    let group = |part: &str| -> Vec<String> {
        part.split(GROUP_SEP)
            .enumerate()
            .map(|(i, l)| {
                let mark = if i == 0 { GROUP_FIRST } else { GROUP_SEP };
                format!("{INTACT_SEP}{mark}{l}")
            })
            .collect()
    };
    if line.contains(INTACT_SEP) {
        line.split(INTACT_SEP)
            .flat_map(|p| {
                if p.contains(GROUP_SEP) {
                    group(p)
                } else {
                    vec![format!("{INTACT_SEP}{p}")]
                }
            })
            .collect()
    } else if line.contains(GROUP_SEP) {
        group(line)
    } else {
        vec![line.to_string()]
    }
}

/// The tabs of a line expanded (`prepare`, for a line at a time)
pub(crate) struct Prepare {
    folder: Folder,
    intact: bool,
}

impl Prepare {
    pub(crate) fn new(s: &Settings) -> Result<Prepare, ColumnError> {
        let mut o = FoldOptions::new(Width::Unlimited);
        o.expand = true;
        o.tabstop = s.fold.tabstop;
        o.tabhead = s.fold.tabhead;
        o.tabspace = s.fold.tabspace;
        o.ambiguous = s.fold.ambiguous;
        let folder = Folder::new(o).map_err(ColumnError::Fold)?;
        Ok(Prepare {
            folder,
            intact: s.intact,
        })
    }

    /// The lines a line is divided into (by --intact)
    pub(crate) fn divide(&self, line: &str) -> Vec<String> {
        if self.intact {
            divide_intact(line)
        } else {
            vec![line.to_string()]
        }
    }

    /// The line with the tabs expanded, and its width
    pub(crate) fn line(&self, line: &str) -> (String, usize) {
        let mut max = 0;
        // the marks of --intact stay at the start
        let mut head = String::new();
        let mut text: &str = line;
        if self.intact
            && let Some(t) = text.strip_prefix(INTACT_SEP)
        {
            head.push(INTACT_SEP);
            text = t;
            if let Some(m) = group_mark(text) {
                head.push(m);
                text = &text[m.len_utf8()..];
            }
        }
        let mut text = text.to_string();
        let mut result = head;
        loop {
            let f = self.folder.fold(&text);
            result.push_str(&f.text);
            max = max.max(f.width);
            // a fold stops before a form feed in the middle of the text
            let ff = f.rest.len() - f.rest.trim_start_matches('\x0c').len();
            result.push_str(&f.rest[..ff]);
            let rest = &f.rest[ff..];
            if rest.is_empty() || rest == text {
                result.push_str(rest);
                break;
            }
            text = rest.to_string();
        }
        (result, max)
    }
}

/// The lines with the tabs expanded, and the width of the widest
fn prepare(doc: &mut Document, s: &Settings) -> Result<usize, ColumnError> {
    let p = Prepare::new(s)?;
    for part in &mut doc.parts {
        *part = part.iter().flat_map(|l| p.divide(l)).collect();
    }
    let mut max = 0;
    for line in doc.parts.iter_mut().flatten() {
        let (l, w) = p.line(line);
        max = max.max(w);
        *line = l;
    }
    Ok(max)
}

/// The width and the number of the panes (Perl's set_horizontal)
pub(crate) fn horizontal(
    max_len: usize,
    panes: Option<usize>,
    s: &Settings,
) -> Result<(usize, usize), ColumnError> {
    let bc = s.border_width(Place::Center) as isize;
    let width =
        s.width as isize - (s.border_width(Place::Left) + s.border_width(Place::Right)) as isize;
    let unit = s.column_unit.max(1) as isize;
    let claim = (max_len + s.runin_margin()) as isize + if bc > 0 { bc } else { s.margin as isize };
    let claim = claim.max(1);
    let or1 = |n: isize| if n < 1 { 1 } else { n };
    let (mut span, panes) = match (s.widen, s.pane_width) {
        (true, None) => {
            let panes = panes
                .map_or_else(|| or1(width / claim), |n| n as isize)
                .max(1);
            ((width + bc) / panes, panes)
        }
        (_, pw) => {
            let span = pw
                .map_or_else(|| roundup(claim, unit), |n| n as isize)
                .max(1);
            (
                span,
                panes
                    .map_or_else(|| or1((width + bc) / span), |n| n as isize)
                    .max(1),
            )
        }
    };
    span -= bc;
    if span < 1 {
        return Err(ColumnError::NotEnoughSpace);
    }
    Ok((span as usize, panes as usize))
}

/// The panes of a row and the width inside each (`span`), as
/// App-ansicolumn's `--ask-geometry` tells them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub panes: usize,
    pub span: usize,
}

/// The geometry of the layout for lines of `max_len` columns at most:
/// the panes and their width, as `layout` makes them
pub fn geometry(s: &Settings, max_len: usize) -> Result<Geometry, ColumnError> {
    let (span, panes) = horizontal(max_len, s.panes, s)?;
    Ok(Geometry { panes, span })
}

/// Fold the lines into the width (Perl's set_contents)
/// The lines folded to the width of a pane (`contents`, for a line at a
/// time)
pub(crate) enum Contents {
    /// --linestyle=none: only the mark of --intact is taken out
    None { intact: bool },
    Fold {
        /// That of the lines, and that of the lines kept intact
        folders: Box<(Folder, Folder)>,
        truncate: bool,
        keep: bool,
    },
}

impl Contents {
    pub(crate) fn new(span: usize, s: &Settings) -> Result<Contents, ColumnError> {
        if s.linestyle == LineStyle::None {
            return Ok(Contents::None { intact: s.intact });
        }
        let mut o = s.fold.clone();
        o.width = Width::Columns(span);
        o.margin = s.runin_margin();
        o.padding = true;
        o.expand = false;
        // a line kept intact is laid out as it is: one which fits the pane
        // is not folded, and a wider one is cut at the width of the pane
        let mut io = o.clone();
        io.margin = 0;
        io.boundary = Boundary::None;
        io.linebreak = Linebreak::default();
        Ok(Contents::Fold {
            folders: Box::new((
                Folder::new(o).map_err(ColumnError::Fold)?,
                Folder::new(io).map_err(ColumnError::Fold)?,
            )),
            truncate: s.linestyle == LineStyle::Truncate,
            keep: s.intact,
        })
    }

    /// The lines of the pane a line is folded into
    pub(crate) fn line(&self, line: &str) -> Result<Vec<String>, ColumnError> {
        let (folder, intact, truncate, keep) = match self {
            Contents::None { intact } => {
                // the mark of a group stays, for the layout
                let l = match line.strip_prefix(INTACT_SEP).filter(|_| *intact) {
                    Some(t) => t.to_string(),
                    None => line.to_string(),
                };
                return Ok(vec![l]);
            }
            Contents::Fold {
                folders,
                truncate,
                keep,
            } => (&folders.0, &folders.1, *truncate, *keep),
        };
        let chops = |f: &Folder, line: &str| -> Result<Vec<String>, ColumnError> {
            if truncate {
                return Ok(vec![f.fold(line).text]);
            }
            f.chops(line)
                .map(|l| l.map(|l| l.text).map_err(ColumnError::Fold))
                .collect()
        };
        let mut out = match line.strip_prefix(INTACT_SEP).filter(|_| keep) {
            None => chops(folder, line)?,
            Some(text) => match group_mark(text) {
                None => chops(intact, text)?,
                Some(m) => {
                    // a line folded from a line of a group is in it
                    let c = chops(intact, &text[m.len_utf8()..])?;
                    c.into_iter()
                        .enumerate()
                        .map(|(i, l)| format!("{}{l}", if i == 0 { m } else { GROUP_SEP }))
                        .collect()
                }
            },
        };
        if out.len() > 1 {
            out[0] = add_need(&out[0], out.len() - 1);
        }
        Ok(out)
    }
}

fn contents(doc: &mut Document, span: usize, s: &Settings) -> Result<(), ColumnError> {
    let c = Contents::new(span, s)?;
    for part in &mut doc.parts {
        let mut lines = Vec::with_capacity(part.len());
        for line in part.iter() {
            lines.extend(c.line(line)?);
        }
        *part = lines;
    }
    Ok(())
}

/// Move the lines of a part among the panes (Perl's space_layout): a
/// line before the bottom of a pane which is the first of a paragraph
/// going on in the next pane is moved there, and the blank lines at the
/// top of a pane are removed.  A group which goes over the bottom of a
/// pane, and is not higher than a pane, goes to the top of the next, and
/// so does a line which needs more lines than are left in the pane,
/// unless all the rest fits.  The lines are copied once, in order, so
/// that the time is in proportion to their number.
fn space_layout(dp: &mut Vec<String>, height: usize, s: &Settings) {
    if height == 0 {
        return;
    }
    let mut rest: VecDeque<String> = std::mem::take(dp).into();
    let mut out: Vec<String> = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        next_pane(&mut out, &mut rest, height, s);
    }
    *dp = out;
}

/// One pane of `space_layout`: the lines of the next pane, from `rest`,
/// are put at the end of `out`, which has the panes before (only its
/// last two lines are looked at).  The decision looks at most
/// `2 * height` lines of `rest`.  `height` is not 0.
pub(crate) fn next_pane(
    out: &mut Vec<String>,
    rest: &mut VecDeque<String>,
    height: usize,
    s: &Settings,
) {
    // the line before the bottom is the first of a paragraph going on in
    // the next pane: the lines from the bottom are rest[bottom..]
    let isolated = |rest: &VecDeque<String>, bottom: usize| {
        !s.isolation
            && bottom >= 2
            && bottom < rest.len()
            && is_blank(&rest[bottom - 2])
            && !is_blank(&rest[bottom - 1])
            && !is_blank(&rest[bottom])
    };
    let top = out.len();
    let moved = !s.isolation
        && height >= 4
        && top > 2
        && is_blank(&out[top - 2])
        && !is_blank(&out[top - 1])
        && !is_blank(&rest[0]);
    if moved {
        let last = out.pop().unwrap();
        out.push(String::new());
        rest.push_front(last);
    } else if !s.white_space {
        while rest.front().is_some_and(|l| is_blank(l)) {
            rest.pop_front();
        }
    }
    let mut i = 1;
    while i < height && i < rest.len() {
        let mut need = line_need(&rest[i]);
        if i.saturating_add(need) == height && height >= 4 && isolated(rest, height) {
            need += 1;
        }
        if need <= height && i.saturating_add(need).min(rest.len()) > height {
            for _ in i..height {
                rest.insert(i, String::new());
            }
            break;
        }
        if rest[i].starts_with(GROUP_FIRST) {
            let mut end = i;
            while end + 1 < rest.len() && end < i + height && rest[end + 1].starts_with(GROUP_SEP) {
                end += 1;
            }
            if end >= height {
                if end - i < height {
                    for _ in i..height {
                        rest.insert(i, String::new());
                    }
                }
                break;
            }
            i = end;
        }
        i += 1;
    }
    let n = height.min(rest.len());
    out.extend(rest.drain(..n));
}

/// The marks of the groups and the OSCs of the lines taken out, after
/// the layout
pub(crate) fn strip_marks(dp: &mut [String], s: &Settings) {
    for line in dp {
        let mut t: &str = line;
        if s.intact
            && let Some(m) = group_mark(t)
        {
            t = &t[m.len_utf8()..];
        }
        let t = strip_line_osc(t);
        if t.len() != line.len() {
            *line = t.to_string();
        }
    }
}

pub(crate) fn fill(dp: &mut Vec<String>, len: usize, s: &str) {
    let rem = dp.len() % len;
    if rem != 0 {
        dp.extend(std::iter::repeat_n(s.to_string(), len - rem));
    }
}

/// The lines of a pane in pages, without the border, for `n` lines in
/// the panes (Perl's set_vertical)
fn pane_height(n: usize, panes: usize, s: &Settings) -> Result<usize, ColumnError> {
    let bh = s.border_height();
    let height = if s.height > 0 {
        s.height
    } else {
        div(n as isize, panes as isize) as usize + bh
    };
    if height <= bh {
        return Err(ColumnError::NotEnoughHeight);
    }
    Ok(height - bh)
}

/// The lines of the parts of a file laid out in panes of `h` lines, of
/// which a page has `panes` (Perl's set_layout)
fn paned(parts: Vec<Vec<String>>, h: usize, panes: usize, s: &Settings) -> Vec<String> {
    let mut dp = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    let last = parts.len().saturating_sub(1);
    for (i, mut part) in parts.into_iter().enumerate() {
        space_layout(&mut part, h, s);
        let empty = part.is_empty();
        dp.extend(part);
        // every part but the last ends at the bottom of a pane, and takes
        // one even without a line
        if i < last {
            if empty {
                dp.push(s.fillup_str.clone());
            }
            fill(&mut dp, h, &s.fillup_str);
        }
    }
    match s.fillup {
        Fillup::None => {}
        Fillup::Pane => fill(&mut dp, h, &s.fillup_str),
        Fillup::Page => fill(&mut dp, h * panes, &s.fillup_str),
    }
    strip_marks(&mut dp, s);
    dp
}

/// A file in pages (Perl's page_out)
fn pages(doc: Document, span: usize, panes: usize, s: &Settings) -> Result<Group, ColumnError> {
    let h = pane_height(doc.lines().count(), panes, s)?;
    let dp = paned(doc.parts, h, panes, s);
    let (lines, page) = (dp.len() as isize, (panes * h) as isize);
    let total_pages = roundup(lines, page) / page;
    let rest = lines - (total_pages - 1) * page;
    let total_panes = if total_pages == 0 {
        0
    } else {
        (total_pages - 1) * panes as isize + roundup(rest, h as isize) / h as isize
    };
    Ok(Group {
        columns: vec![Column {
            name: doc.name,
            lines: dp,
        }],
        spans: vec![span],
        height: Some(h),
        pages: None,
        above: false,
        below: false,
        total_pages: total_pages as usize,
        total_panes: total_panes as usize,
    })
}

/// The files side by side, each a column of pages which go on below
/// (Perl's parallel_pages).  The files which do not fit the width are
/// below, after the last page of those before.
fn columns_of_pages(
    docs: Vec<Document>,
    span: usize,
    panes: usize,
    s: &Settings,
) -> Result<Vec<Group>, ColumnError> {
    let h = pane_height(0, panes, s)?;
    let files = docs.len();
    let mut groups = vec![];
    let mut docs = docs.into_iter().peekable();
    while docs.peek().is_some() {
        // a column is filled up to the end of its last page
        let mut columns: Vec<Column> = docs
            .by_ref()
            .take(panes)
            .map(|d| Column {
                lines: paned(d.parts, h, 1, s),
                name: d.name,
            })
            .collect();
        // an empty file has its place
        let pages: Vec<usize> = columns
            .iter()
            .map(|c| c.lines.len().div_ceil(h).max(1))
            .collect();
        let longest = columns.iter().map(|c| c.lines.len()).max().unwrap_or(0);
        for c in &mut columns {
            c.lines.resize(longest, s.fillup_str.clone());
        }
        let total = pages.iter().copied().max().unwrap_or(0);
        let shown = groups.len() * panes;
        groups.push(Group {
            spans: vec![span; columns.len()],
            above: shown > 0,
            below: shown + columns.len() < files,
            columns,
            height: Some(h),
            pages: Some(pages),
            total_pages: total,
            total_panes: total,
        });
    }
    Ok(groups)
}

/// Lay out the files: each in pages, or side by side with `parallel`.
/// `ESC]2674;file=NAME ESC\` at the start of a document gives its name.
pub fn layout(mut docs: Vec<Document>, s: &Settings) -> Result<Layout, ColumnError> {
    for d in &mut docs {
        d.take_name();
    }
    if s.ignore_empty {
        docs.retain(|d| !d.is_empty());
    }
    let mut max_len = 0;
    for d in &mut docs {
        max_len = max_len.max(prepare(d, s)?);
    }
    if s.parallel {
        let n = s.panes.unwrap_or(docs.len()).max(1);
        let (span, panes) = horizontal(max_len, Some(n), s)?;
        for d in &mut docs {
            contents(d, span, s)?;
            if s.parallel_pages {
                continue;
            }
            // the files are not laid out in panes: no group is kept in one
            for part in &mut d.parts {
                strip_marks(part, s);
            }
        }
        if s.parallel_pages {
            let groups = columns_of_pages(docs, span, panes, s)?;
            return Ok(Layout {
                span,
                panes,
                groups,
            });
        }
        let total_panes = docs.len();
        let total_pages = div(total_panes as isize, panes as isize) as usize;
        let mut groups = vec![];
        let mut docs = docs.into_iter().peekable();
        while docs.peek().is_some() {
            let mut columns: Vec<Column> = docs
                .by_ref()
                .take(panes)
                .map(|d| Column {
                    lines: d.parts.into_iter().flatten().collect(),
                    name: d.name,
                })
                .collect();
            let max = columns.iter().map(|c| c.lines.len()).max().unwrap_or(0);
            for c in &mut columns {
                c.lines.resize(max, s.fillup_str.clone());
            }
            groups.push(Group {
                spans: vec![span; columns.len()],
                columns,
                height: None,
                pages: None,
                above: false,
                below: false,
                total_pages,
                total_panes,
            });
        }
        return Ok(Layout {
            span,
            panes,
            groups,
        });
    }
    let (span, panes) = horizontal(max_len, s.panes, s)?;
    let mut groups = vec![];
    for mut d in docs {
        if d.is_empty() {
            continue;
        }
        contents(&mut d, span, s)?;
        groups.push(pages(d, span, panes, s)?);
    }
    let last = groups.len().saturating_sub(1);
    for (i, g) in groups.iter_mut().enumerate() {
        g.above = i > 0;
        g.below = i < last;
    }
    Ok(Layout {
        span,
        panes,
        groups,
    })
}
