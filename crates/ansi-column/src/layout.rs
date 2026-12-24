//! The layout: the lines of the files folded and put in panes.

use crate::border::Place;
use crate::document::Document;
use crate::error::ColumnError;
use crate::settings::{Fillup, LineStyle, Settings};
use ansi_text::{FoldOptions, Folder, Width};

/// The files laid out in panes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The width of a pane, without the border
    pub span: usize,
    /// The number of panes in a row
    pub panes: usize,
    /// A file each, or the files side by side
    pub groups: Vec<Group>,
}

/// What is shown in a row of panes: a file in pages, or files side by
/// side
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// A file in pages has one column, of all its lines: the pane `i` of
    /// the page `p` is the `height` lines from `(p * panes + i) * height`.
    /// Files side by side have a column each.
    pub columns: Vec<Column>,
    /// The width of each column
    pub spans: Vec<usize>,
    /// The lines of a pane in pages, without the border; none for files
    /// side by side, which are as long as the longest
    pub height: Option<usize>,
    /// The numbers of all the pages and panes, for the labels
    pub total_pages: usize,
    pub total_panes: usize,
}

/// The lines of a file
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub lines: Vec<String>,
}

fn div(a: isize, b: isize) -> isize {
    (a + b - 1) / b
}

fn roundup(a: isize, b: isize) -> isize {
    if b == 0 { a } else { div(a, b) * b }
}

fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// The OSC of ansicolumn at the start of a line (`ESC]2674;...ST`)
fn strip_line_osc(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("\x1b]2674;") else {
        return line;
    };
    let end = rest.find(['\x07', '\x1b']).unwrap_or(rest.len());
    let after = &rest[end..];
    if let Some(a) = after.strip_prefix('\x07') {
        a
    } else if let Some(a) = after.strip_prefix("\x1b\\") {
        a
    } else {
        line
    }
}

/// The lines with the tabs expanded, and the width of the widest
fn prepare(doc: &mut Document, s: &Settings) -> Result<usize, ColumnError> {
    let mut o = FoldOptions::new(Width::Unlimited);
    o.expand = true;
    o.tabstop = s.fold.tabstop;
    o.tabhead = s.fold.tabhead;
    o.tabspace = s.fold.tabspace;
    o.ambiguous = s.fold.ambiguous;
    let folder = Folder::new(o).map_err(ColumnError::Fold)?;
    let mut max = 0;
    for line in doc.parts.iter_mut().flatten() {
        let mut text = strip_line_osc(line).to_string();
        let mut result = String::new();
        loop {
            let f = folder.fold(&text);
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
        *line = result;
    }
    Ok(max)
}

/// The width and the number of the panes (Perl's set_horizontal)
fn horizontal(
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

/// Fold the lines into the width (Perl's set_contents)
fn contents(doc: &mut Document, span: usize, s: &Settings) -> Result<(), ColumnError> {
    if s.linestyle == LineStyle::None {
        return Ok(());
    }
    let mut o = s.fold.clone();
    o.width = Width::Columns(span);
    o.margin = s.runin_margin();
    o.padding = true;
    o.expand = false;
    let folder = Folder::new(o).map_err(ColumnError::Fold)?;
    for part in &mut doc.parts {
        let mut lines = Vec::with_capacity(part.len());
        for line in part.iter() {
            match s.linestyle {
                LineStyle::Truncate => lines.push(folder.fold(line).text),
                _ => {
                    for l in folder.chops(line) {
                        lines.push(l.map_err(ColumnError::Fold)?.text);
                    }
                }
            }
        }
        *part = lines;
    }
    Ok(())
}

/// Move the lines of a part among the panes (Perl's space_layout): a
/// line before the bottom of a pane which is the first of a paragraph
/// going on in the next pane is moved there, and the blank lines at the
/// top of a pane are removed.  The lines are copied once, in order, so
/// that the time is in proportion to their number.
fn space_layout(dp: &mut Vec<String>, height: usize, s: &Settings) {
    if height == 0 {
        return;
    }
    let mut rest = std::mem::take(dp).into_iter().peekable();
    let mut out: Vec<String> = Vec::with_capacity(rest.len());
    let mut page = 0;
    loop {
        let top = page * height;
        while out.len() < top {
            match rest.next() {
                Some(line) => out.push(line),
                None => break,
            }
        }
        // the top of the page is the next line, if there is one
        let Some(next) = rest.peek() else { break };
        if out.len() < top {
            break;
        }
        let isolated = !s.isolation
            && height >= 4
            && top > 2
            && is_blank(&out[top - 2])
            && !is_blank(&out[top - 1])
            && !is_blank(next);
        if isolated {
            out.insert(top - 1, String::new());
        } else if !s.white_space {
            while rest.next_if(|l| is_blank(l)).is_some() {}
        }
        page += 1;
    }
    out.extend(rest);
    *dp = out;
}

fn fill(dp: &mut Vec<String>, len: usize, s: &str) {
    let rem = dp.len() % len;
    if rem != 0 {
        dp.extend(std::iter::repeat_n(s.to_string(), len - rem));
    }
}

/// A file in pages (Perl's set_vertical, set_layout and page_out)
fn pages(doc: Document, span: usize, panes: usize, s: &Settings) -> Result<Group, ColumnError> {
    let bh = s.border_height();
    let n = doc.lines().count();
    let height = if s.height > 0 {
        s.height
    } else {
        div(n as isize, panes as isize) as usize + bh
    };
    if height <= bh {
        return Err(ColumnError::NotEnoughHeight);
    }
    let h = height - bh;
    let mut dp = Vec::with_capacity(n);
    let last = doc.parts.len().saturating_sub(1);
    for (i, mut part) in doc.parts.into_iter().enumerate() {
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
        total_pages: total_pages as usize,
        total_panes: total_panes as usize,
    })
}

/// Lay out the files: each in pages, or side by side with `parallel`
pub fn layout(mut docs: Vec<Document>, s: &Settings) -> Result<Layout, ColumnError> {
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
    Ok(Layout {
        span,
        panes,
        groups,
    })
}
