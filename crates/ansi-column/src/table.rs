//! Tables, as `ansicolumn -t` makes them (App-ansicolumn 2.01,
//! `table_out` of ansicolumn.pm and Table.pm): the cells of each column
//! in one width, wrapped when the table is wider than the width given.

use crate::error::ColumnError;
use ansi_text::{Boundary, FoldOptions, Folder, Linebreak, Width, display_width};
use std::cell::RefCell;
use std::collections::HashMap;

const LINE_SEPARATOR: char = '\u{2028}';
const GROUP_SEPARATOR: char = '\u{1d}';

/// Where the text of a cell is put in its column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Right,
    Center,
}

/// How a table is made.
#[derive(Clone, Debug)]
pub struct TableOptions {
    /// The place of the text of each column; the columns after these
    /// are at the left.
    pub align: Vec<Align>,
    /// What is put between the columns (`--output-separator`).
    pub separator: String,
    /// The last column is padded too (`--padding`).
    pub padding: bool,
    /// The width of the table, over which the cells are wrapped (`-w`).
    pub width: Option<usize>,
    /// Put at the head of the first line of a cell, in a column which
    /// has a cell of lines (`--table-cell-mark`).
    pub cell_mark: String,
    /// Put at the head of a line which a wrapped cell goes on to
    /// (`--table-wrap-mark`).
    pub wrap_mark: String,
    /// The rows at the top which are a head, and have no cell mark
    /// (`--table-head`).
    pub head: usize,
    /// A format of the cell, `PRE%sPOST` (`--item-format`).
    pub item_format: String,
    /// The spaces at the end of the format may be left out of the last
    /// column, for the table to fit the width (`--table-tight`).
    pub tight: bool,
    /// The lines of a row are joined by GROUP SEPARATOR (`--table-group`).
    pub group: bool,
    /// How the cells are folded: the boundary, the line breaking, the
    /// run-in and run-out and the ambiguous width.  The width in it is
    /// not used.
    pub fold: FoldOptions,
}

impl Default for TableOptions {
    fn default() -> Self {
        let mut fold = FoldOptions::new(Width::Unlimited);
        fold.boundary = Boundary::Word;
        fold.linebreak = Linebreak {
            runin: true,
            runout: true,
        };
        TableOptions {
            align: Vec::new(),
            separator: " ".into(),
            padding: false,
            width: None,
            cell_mark: String::new(),
            wrap_mark: String::new(),
            head: 0,
            item_format: String::new(),
            tight: true,
            group: false,
            fold,
        }
    }
}

/// The lines of a table of the rows.  A row may have fewer cells than
/// the others.
pub fn format(rows: &[Vec<String>], opts: &TableOptions) -> Result<Vec<String>, ColumnError> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let t = Table::new(opts);
    let (pre, post) = match opts.item_format.as_str() {
        "" => (String::new(), String::new()),
        f => split_format(f).ok_or_else(|| ColumnError::BadFormat(f.to_string()))?,
    };
    let sep = t.width(&opts.separator);
    let mut tight = 0;
    let mut lines: Vec<Vec<String>>;
    let mut continued: Vec<Vec<u8>> = Vec::new();
    let mut length: Vec<Vec<usize>> = Vec::new();
    if let Some(width) = opts.width {
        let cw: Vec<Vec<usize>> = rows
            .iter()
            .map(|r| r.iter().map(|c| t.cell_width(c)).collect())
            .collect();
        let content = column_max(&cw);
        let overhead = t.width(&pre) + t.width(&post);
        let mut budget = width as i64 - sep as i64 * (content.len() as i64 - 1);
        if opts.tight && !post.is_empty() && post.bytes().all(|b| b == b' ') {
            tight = post.len();
            budget += tight as i64;
        }
        (lines, continued, length) = t.fit_table_rows(rows, &cw, &content, budget, overhead, 4);
    } else if rows.iter().flatten().any(|c| c.contains(LINE_SEPARATOR)) {
        let cw: Vec<Vec<usize>> = rows
            .iter()
            .map(|r| r.iter().map(|c| t.cell_width(c)).collect())
            .collect();
        (lines, continued, length) = t.expand_table_rows(rows, &cw, &[], &[]);
    } else {
        lines = rows.to_vec();
    }
    let blank: Vec<Vec<bool>> = lines
        .iter()
        .map(|l| l.iter().map(String::is_empty).collect())
        .collect();
    if length.is_empty() {
        length = lines
            .iter()
            .map(|l| l.iter().map(|c| t.width(c)).collect())
            .collect();
    }
    if !opts.item_format.is_empty() {
        let add = t.width(&pre) + t.width(&post);
        // the last column has a shorter format when the table is wider
        // than the width
        let (mut last, mut cut) = (usize::MAX, 0);
        if tight > 0 {
            let w: Vec<usize> = column_max(&length).iter().map(|w| w + add).collect();
            let total = w.iter().sum::<usize>() + sep * (w.len() - 1);
            let over = total as i64 - opts.width.unwrap_or(0) as i64;
            if over > 0 {
                (last, cut) = (w.len() - 1, tight.min(over as usize));
            }
        }
        let short = &post[..post.len() - cut];
        for (r, line) in lines.iter_mut().enumerate() {
            for (c, cell) in line.iter_mut().enumerate() {
                let post = if c == last { short } else { &post };
                *cell = format!("{pre}{cell}{post}");
                length[r][c] += add - if c == last { cut } else { 0 };
            }
        }
    }
    // the marks, in place of the spaces at the head as far as they are
    // wide
    let mut marked: HashMap<(usize, usize), String> = HashMap::new();
    let mut put_mark = |lines: &mut Vec<Vec<String>>,
                        length: &mut Vec<Vec<usize>>,
                        mark: &str,
                        r: usize,
                        c: usize| {
        let mw = t.width(mark);
        let cell = &mut lines[r][c];
        let spaces = cell
            .chars()
            .take(mw)
            .take_while(|&ch| is_hspace(ch))
            .map(char::len_utf8)
            .sum::<usize>();
        *cell = format!("{mark}{}", &cell[spaces..]);
        length[r][c] = t.width(cell);
        marked.insert((r, c), mark.to_string());
    };
    let is_continued = |r: usize| continued.get(r).is_some_and(|c| c.iter().any(|&k| k > 0));
    if !opts.wrap_mark.is_empty() {
        for r in 0..lines.len() {
            for c in 0..lines[r].len() {
                if continued.get(r).and_then(|k| k.get(c)) == Some(&1) {
                    put_mark(&mut lines, &mut length, &opts.wrap_mark, r, c);
                }
            }
        }
    }
    if !opts.cell_mark.is_empty() && (0..lines.len()).any(is_continued) {
        let mut wrapped = vec![false; column_count(&lines)];
        for kinds in &continued {
            for (c, &k) in kinds.iter().enumerate() {
                if k > 0 {
                    wrapped[c] = true;
                }
            }
        }
        let mut row = 0;
        for r in 0..lines.len() {
            if is_continued(r) {
                continue;
            }
            row += 1;
            if row <= opts.head {
                continue;
            }
            for c in 0..lines[r].len() {
                if wrapped[c] && !blank[r][c] {
                    put_mark(&mut lines, &mut length, &opts.cell_mark, r, c);
                }
            }
        }
    }
    let max = column_max(&length);
    let align = |c: usize| opts.align.get(c).copied().unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for (r, line) in lines.iter_mut().enumerate() {
        if line.is_empty() {
            continue;
        }
        let n = line.len();
        let mut cells = Vec::with_capacity(n);
        for (c, cell) in line.iter_mut().enumerate() {
            let mut len = length[r][c];
            if align(c) != Align::Left && max[c] > len {
                let mut pad = max[c] - len;
                if align(c) == Align::Center {
                    pad /= 2;
                }
                let mut text = format!("{}{cell}", " ".repeat(pad));
                // the mark stays at the left edge of the cell
                if let Some(mark) = marked.get(&(r, c))
                    && let Some(rest) = text[pad..].strip_prefix(mark.as_str())
                {
                    text = format!("{mark}{}{rest}", " ".repeat(pad));
                }
                *cell = text;
                len += pad;
            }
            let last = c == n - 1 && align(c) != Align::Right && !opts.padding;
            let space = " ".repeat(max[c].saturating_sub(len));
            cells.push(match align(c) {
                _ if last => cell.clone(),
                Align::Right => format!("{space}{cell}"),
                _ => format!("{cell}{space}"),
            });
        }
        let text = cells.join(&opts.separator);
        match out.last_mut() {
            Some(prev) if opts.group && is_continued(r) => {
                prev.push(GROUP_SEPARATOR);
                prev.push_str(&text);
            }
            _ => out.push(text),
        }
    }
    Ok(out)
}

/// `PRE%sPOST`, with no other `%`
fn split_format(f: &str) -> Option<(String, String)> {
    let (pre, post) = f.split_once("%s")?;
    (!pre.contains('%') && !post.contains('%')).then(|| (pre.to_string(), post.to_string()))
}

fn is_hspace(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

fn column_count<T>(rows: &[Vec<T>]) -> usize {
    rows.iter().map(Vec::len).max().unwrap_or(0)
}

/// The largest of each column; a row without the column counts nothing.
fn column_max(rows: &[Vec<usize>]) -> Vec<usize> {
    let mut max = vec![0; column_count(rows)];
    for row in rows {
        for (c, &w) in row.iter().enumerate() {
            max[c] = max[c].max(w);
        }
    }
    max
}

/// The width of each column, for the content of each, in the budget
/// (`table_widths` of Table.pm, without `--cell`): the columns which
/// do not fit share it by the water level rule.
fn table_widths(
    content: &[usize],
    budget: i64,
    overhead: usize,
    fixed: &[Option<usize>],
    floor: usize,
) -> Vec<usize> {
    let mut target = content.to_vec();
    let mut free = Vec::new();
    for (i, t) in target.iter_mut().enumerate() {
        match fixed.get(i).copied().flatten() {
            Some(w) => *t = w,
            None => free.push(i),
        }
    }
    if free.is_empty() {
        return target;
    }
    let mut remain = budget;
    for (i, t) in target.iter().enumerate() {
        if fixed.get(i).copied().flatten().is_some() {
            remain -= (t + overhead) as i64;
        }
    }
    let cost = |level: usize| -> i64 {
        free.iter()
            .map(|&i| (content[i].min(level) + overhead) as i64)
            .sum()
    };
    let top = content.iter().copied().max().unwrap_or(0);
    if cost(top) <= remain {
        return target;
    }
    let mut level = floor;
    let free_top = free.iter().map(|&i| content[i]).max().unwrap_or(0);
    let mut l = free_top;
    while l > floor {
        if cost(l) <= remain {
            level = l;
            break;
        }
        l -= 1;
    }
    for &i in &free {
        target[i] = content[i].min(level);
    }
    let left = remain - cost(level);
    if left > 0 {
        let mut wrapped: Vec<usize> = free
            .iter()
            .copied()
            .filter(|&i| content[i] > level)
            .collect();
        wrapped.sort_by(|&a, &b| content[b].cmp(&content[a]).then(a.cmp(&b)));
        for &i in wrapped.iter().take(left as usize) {
            target[i] += 1;
        }
    }
    target
}

/// The lines of a cell wrapped, and their widths
type Wrapped = (Vec<String>, Vec<usize>);

type Expanded = (Vec<Vec<String>>, Vec<Vec<u8>>, Vec<Vec<usize>>);

struct Table<'a> {
    opts: &'a TableOptions,
    runin: RefCell<usize>,
    /// The lines of the cells wrapped, by the width and the line
    cache: RefCell<HashMap<(usize, usize, String), Wrapped>>,
}

impl Table<'_> {
    fn new(opts: &TableOptions) -> Table<'_> {
        Table {
            opts,
            runin: RefCell::new(opts.fold.runin),
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn width(&self, s: &str) -> usize {
        display_width(s, self.opts.fold.ambiguous, None)
    }

    /// The run-in margin of a column of the width.
    fn table_margin(&self, width: usize) -> usize {
        if self.opts.fold.linebreak.runin {
            (*self.runin.borrow()).min(width.saturating_sub(1))
        } else {
            0
        }
    }

    /// The lines of a cell: a LINE SEPARATOR breaks it.  The colors
    /// which go on over it are closed and opened again.
    fn cell_lines(&self, cell: &str) -> Vec<String> {
        if !cell.contains(LINE_SEPARATOR) {
            return vec![cell.to_string()];
        }
        let mut opts = self.opts.fold.clone();
        opts.width = Width::Unlimited;
        opts.margin = 0;
        opts.padding = false;
        let mut lines: Vec<String> = match Folder::new(opts) {
            Ok(folder) => folder
                .chops(cell)
                .filter_map(Result::ok)
                .map(|l| l.text.trim_end_matches(LINE_SEPARATOR).to_string())
                .collect(),
            Err(_) => cell.split(LINE_SEPARATOR).map(str::to_string).collect(),
        };
        if ends_with_separator(cell) {
            lines.push(String::new());
        }
        lines
    }

    fn cell_width(&self, cell: &str) -> usize {
        self.cell_lines(cell)
            .iter()
            .map(|l| self.width(l))
            .max()
            .unwrap_or(0)
    }

    /// The width over which a cell is wrapped, in a column of the width
    /// whose widest cell is `content` wide.
    fn cell_limit(&self, width: usize, content: usize) -> usize {
        if content > width {
            width - self.table_margin(width)
        } else {
            width
        }
    }

    /// A line of a cell wrapped at the width, and the width of each
    /// line, without the spaces at its end.
    fn wrap_cell_line(&self, line: &str, width: usize) -> (Vec<String>, Vec<usize>) {
        let key = (width, *self.runin.borrow(), line.to_string());
        if let Some(v) = self.cache.borrow().get(&key) {
            return v.clone();
        }
        let mut opts = self.opts.fold.clone();
        opts.width = Width::Columns(width.max(1));
        opts.margin = self.table_margin(width);
        opts.runin = *self.runin.borrow();
        opts.padding = false;
        let (mut chops, mut widths) = (Vec::new(), Vec::new());
        if let Ok(folder) = Folder::new(opts) {
            for l in folder.chops(line).filter_map(Result::ok) {
                let (text, trimmed) = trim_end_spaces(&l.text);
                let w = match trimmed {
                    Some(sp) if sp.bytes().all(|b| b == b' ') => l.width - sp.len(),
                    Some(_) => self.width(&text),
                    None => l.width,
                };
                chops.push(text);
                widths.push(w);
            }
        }
        if chops.is_empty() {
            (chops, widths) = (vec![String::new()], vec![0]);
        }
        let v = (chops, widths);
        self.cache.borrow_mut().insert(key, v.clone());
        v
    }

    /// How wide the column comes out when it is wrapped at the width.
    fn column_width(
        &self,
        rows: &[Vec<String>],
        rw: &[Vec<usize>],
        i: usize,
        width: usize,
        content: usize,
    ) -> usize {
        let limit = self.cell_limit(width, content);
        let mut max = 0;
        for (r, row) in rows.iter().enumerate() {
            let Some(cell) = row.get(i) else { continue };
            let lines = self.cell_lines(cell);
            for line in &lines {
                let lw = if lines.len() > 1 {
                    self.width(line)
                } else {
                    rw[r][i]
                };
                let w = if lw > limit {
                    self.wrap_cell_line(line, width)
                        .1
                        .into_iter()
                        .max()
                        .unwrap_or(0)
                } else {
                    lw
                };
                max = max.max(w);
            }
        }
        max
    }

    /// Wrap the cells wider than their target, and make each row as
    /// many rows as its tallest cell has lines.  The kinds of the lines
    /// after the first of a cell are 1 for a line of a wrapped cell and
    /// 2 for one after a LINE SEPARATOR.
    fn expand_table_rows(
        &self,
        rows: &[Vec<String>],
        rw: &[Vec<usize>],
        target: &[usize],
        content: &[usize],
    ) -> Expanded {
        let limit: Vec<usize> = target
            .iter()
            .enumerate()
            .map(|(i, &w)| self.cell_limit(w, content[i]))
            .collect();
        let (mut out, mut continued, mut ow) = (Vec::new(), Vec::new(), Vec::new());
        for (r, row) in rows.iter().enumerate() {
            let mut cells = Vec::new();
            let mut widths = Vec::new();
            let mut kinds = Vec::new();
            for (i, cell) in row.iter().enumerate() {
                let lines = self.cell_lines(cell);
                let (mut chops, mut length, mut kind) = (Vec::new(), Vec::new(), Vec::new());
                for (n, line) in lines.iter().enumerate() {
                    let lw = if lines.len() > 1 {
                        self.width(line)
                    } else {
                        rw[r][i]
                    };
                    let (c, l) = match target.get(i) {
                        Some(&w) if lw > limit[i] => self.wrap_cell_line(line, w),
                        _ => (vec![line.clone()], vec![lw]),
                    };
                    kind.push(if n > 0 { 2 } else { 0 });
                    kind.extend(std::iter::repeat_n(1, c.len() - 1));
                    chops.extend(c);
                    length.extend(l);
                }
                cells.push(chops);
                widths.push(length);
                kinds.push(kind);
            }
            let height = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);
            for k in 0..height {
                out.push(
                    cells
                        .iter()
                        .map(|c| c.get(k).cloned().unwrap_or_default())
                        .collect(),
                );
                ow.push(
                    widths
                        .iter()
                        .map(|w| w.get(k).copied().unwrap_or(0))
                        .collect(),
                );
                continued.push(
                    kinds
                        .iter()
                        .map(|kd| {
                            if k > 0 {
                                kd.get(k).copied().unwrap_or(0)
                            } else {
                                0
                            }
                        })
                        .collect(),
                );
            }
        }
        (out, continued, ow)
    }

    /// The rounds for one budget: a wrapped column which leaves two or
    /// more columns unused is fixed at the width it takes, and the
    /// others are given the rest again.  The widths the columns were
    /// wrapped at, and the widths of the cells.
    fn fit_table_rounds(
        &self,
        rows: &[Vec<String>],
        rw: &[Vec<usize>],
        content: &[usize],
        budget: i64,
        overhead: usize,
        floor: usize,
    ) -> (Vec<usize>, Vec<Vec<usize>>) {
        let mut fix: Vec<Option<usize>> = vec![None; content.len()];
        let mut wrap: Vec<Option<usize>> = vec![None; content.len()];
        loop {
            let target = table_widths(content, budget, overhead, &fix, floor);
            let width: Vec<usize> = (0..content.len())
                .map(|i| wrap[i].unwrap_or(target[i]))
                .collect();
            let (_, _, ow) = self.expand_table_rows(rows, rw, &width, content);
            let mut changed = false;
            for i in 0..content.len() {
                if fix[i].is_some() || content[i] <= target[i] {
                    continue;
                }
                let usable = target[i] as i64 - self.table_margin(target[i]) as i64;
                let measured = ow
                    .iter()
                    .map(|r| r.get(i).copied().unwrap_or(0))
                    .max()
                    .unwrap_or(0);
                if measured as i64 >= usable - 1 {
                    continue;
                }
                fix[i] = Some(measured);
                wrap[i] = Some(target[i]);
                changed = true;
            }
            if !changed {
                return (width, ow);
            }
        }
    }

    /// Wrap the table into the budget (`fit_table_rows` of Table.pm).
    fn fit_table_rows(
        &self,
        rows: &[Vec<String>],
        rw: &[Vec<usize>],
        content: &[usize],
        budget: i64,
        overhead: usize,
        mut floor: usize,
    ) -> Expanded {
        let used = |cw: &[usize]| -> i64 { cw.iter().map(|&w| (w + overhead) as i64).sum() };
        let fit = |b: i64, floor: usize| {
            let (target, ow) = self.fit_table_rounds(rows, rw, content, b, overhead, floor);
            let cw: Vec<usize> = (0..content.len())
                .map(|i| {
                    ow.iter()
                        .map(|r| r.get(i).copied().unwrap_or(0))
                        .max()
                        .unwrap_or(0)
                })
                .collect();
            let u = used(&cw);
            (target, cw, u)
        };
        let mut best = fit(budget, floor);
        // too narrow for the run-in margin: do without it
        if best.2 > budget {
            *self.runin.borrow_mut() = 0;
            floor = 2;
            best = fit(budget, floor);
        }
        let mut tried = budget;
        // each round makes the table wider within the budget, or stops
        while budget - best.2 > 0 {
            let left = budget - best.2;
            let mut next = None;
            let mut t = tried + left;
            while t > tried {
                let r = fit(t, floor);
                if r.2 > budget {
                    t -= 1;
                    continue;
                }
                if r.2 > best.2 {
                    next = Some(r);
                    tried = t;
                }
                break;
            }
            match next {
                Some(n) => best = n,
                None => break,
            }
        }
        let (mut t, mut cw, mut u) = best;
        let mut order: Vec<usize> = (0..content.len()).collect();
        order.sort_by(|&a, &b| content[b].cmp(&content[a]).then(a.cmp(&b)));
        for i in order {
            'widen: while budget - u > 0 && content[i] > t[i] {
                let left = (budget - u) as usize;
                for d in 1..=left {
                    let m = self.column_width(rows, rw, i, t[i] + d, content[i]);
                    if m <= cw[i] || u + m as i64 - cw[i] as i64 > budget {
                        continue;
                    }
                    u += m as i64 - cw[i] as i64;
                    cw[i] = m;
                    t[i] += d;
                    continue 'widen;
                }
                break;
            }
        }
        self.expand_table_rows(rows, rw, &t, content)
    }
}

/// A LINE SEPARATOR at the end, before the resets of colors and links.
fn ends_with_separator(cell: &str) -> bool {
    let mut s = cell;
    loop {
        if s.ends_with(LINE_SEPARATOR) {
            return true;
        }
        match strip_last_sequence(s) {
            Some(rest) => s = rest,
            None => return false,
        }
    }
}

/// The text without an SGR or an OSC 8 at its end.
fn strip_last_sequence(s: &str) -> Option<&str> {
    if let Some(body) = s.strip_suffix('m')
        && let Some(i) = body.rfind("\x1b[")
        && body[i + 2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b';')
    {
        return Some(&s[..i]);
    }
    if let Some(body) = s.strip_suffix("\x1b\\")
        && let Some(i) = body.rfind("\x1b]8;;")
        && !body[i + 1..].contains('\x1b')
    {
        return Some(&s[..i]);
    }
    None
}

/// The text without the horizontal spaces at its end, before the
/// sequences there, and the spaces taken away.
fn trim_end_spaces(s: &str) -> (String, Option<String>) {
    let mut end = s.len();
    while let Some(rest) = strip_last_sequence(&s[..end]) {
        end = rest.len();
    }
    let body = &s[..end];
    let kept = body.trim_end_matches(is_hspace);
    if kept.len() == body.len() {
        return (s.to_string(), None);
    }
    (
        format!("{kept}{}", &s[end..]),
        Some(body[kept.len()..].to_string()),
    )
}
