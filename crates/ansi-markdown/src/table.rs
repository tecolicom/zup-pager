//! The tables of Markdown, formatted by ansi-column as md.pm does
//! (`format_rows`, `parse_separator` and `fix_separator` of md.pm).

use crate::inline::Inline;
use crate::parse::{Block, Document};
use crate::role::Role;
use crate::settings::{KeepTable, TableStyle};
use ansi_column::table::{Align, TableOptions, format};
use ansi_text::{Boundary, Linebreak, display_width, strip_sequences};
use std::ops::Range;

/// The cells of the rows of a table, by their bytes, and the place of
/// the text of each column.
pub(crate) struct Cells {
    /// The first line, before the table: the marks of the quotes and
    /// the lists it is in.
    pub prefix: Range<usize>,
    /// The cells of each line; None for the cells of the line of the
    /// separator.
    pub rows: Vec<Option<Vec<Range<usize>>>>,
    pub align: Vec<Align>,
}

fn is_trimmed(c: char) -> bool {
    c.is_whitespace() && c != '\u{a0}'
}

/// The cells of a table, trimmed when `trim`.
pub(crate) fn cells(doc: &Document, block: &Block, trim: bool) -> Cells {
    let text = doc.text();
    let first = doc.line_range(block.lines.start);
    let prefix = first.start..(first.start + block.column).min(first.end);
    let mut rows = Vec::new();
    let mut align = Vec::new();
    for (n, line) in block.lines.clone().enumerate() {
        let r = doc.line_range(line);
        let start = if n == 0 {
            prefix.end
        } else {
            let s = &text[r.clone()];
            r.start + (s.len() - s.trim_start_matches([' ', '\t', '>']).len())
        };
        let cells = split_cells(text, start..r.end);
        if n == 1 {
            align = cells
                .iter()
                .map(|c| {
                    let s = text[c.clone()].trim();
                    match (s.starts_with(':'), s.ends_with(':')) {
                        (true, true) => Align::Center,
                        (false, true) => Align::Right,
                        _ => Align::Left,
                    }
                })
                .collect();
            rows.push(None);
            continue;
        }
        let cells = cells
            .into_iter()
            .map(|c| {
                if !trim {
                    return c;
                }
                let s = &text[c.clone()];
                let lead = s.len() - s.trim_start_matches(is_trimmed).len();
                let kept = s.trim_matches(is_trimmed).len();
                c.start + lead..c.start + lead + kept
            })
            .collect();
        rows.push(Some(cells));
    }
    Cells {
        prefix,
        rows,
        align,
    }
}

/// The cells of a row, between the pipes which are not escaped; the
/// pipes at the head and at the end are not between cells.
fn split_cells(text: &str, range: Range<usize>) -> Vec<Range<usize>> {
    let line = &text[range.clone()];
    let end = line.trim_end().len();
    let bytes = line.as_bytes();
    let mut pipes: Vec<usize> = (0..end)
        .filter(|&i| bytes[i] == b'|' && (i == 0 || bytes[i - 1] != b'\\'))
        .collect();
    let mut start = 0;
    let mut stop = end;
    if pipes.first() == Some(&0) {
        pipes.remove(0);
        start = 1;
    }
    if end > start && pipes.last() == Some(&(end - 1)) {
        pipes.pop();
        stop = end - 1;
    }
    let mut cells = Vec::new();
    let mut at = start;
    for p in pipes {
        cells.push(range.start + at..range.start + p);
        at = p + 1;
    }
    cells.push(range.start + at..range.start + stop.max(at));
    cells
}

/// The places after which a `<br>` breaks a cell: not at the end of the
/// cell.
pub(crate) fn breaks(doc: &Document, cells: &Cells) -> Vec<usize> {
    let mut out = Vec::new();
    let spans = doc.spans();
    for cell in cells.rows.iter().flatten().flatten() {
        let first = spans.partition_point(|s| s.range.start < cell.start);
        for span in spans[first..]
            .iter()
            .take_while(|s| s.range.start < cell.end)
        {
            if span.role == Role::BrMark && span.range.end < cell.end {
                out.push(span.range.end);
            }
        }
    }
    out
}

/// The lines of the table, formatted.
pub(crate) fn format_table(inline: &Inline, cells: &Cells) -> String {
    let s = inline.settings;
    let open = matches!(s.table_style, TableStyle::ThreeLine | TableStyle::Simple);
    let sep = if s.rule || open { "\u{2502}" } else { "|" };
    let rows: Vec<Vec<String>> = cells
        .rows
        .iter()
        .map(|row| match row {
            // \| in a cell is a pipe, in code too (GFM)
            Some(cells) => cells
                .iter()
                .map(|c| inline.paint(c.clone()).replace("\\|", "|"))
                .collect(),
            None => vec!["-".to_string(); cells.align.len()],
        })
        .collect();
    let head_prefix = inline.paint(cells.prefix.clone());
    let prefix = blank_prefix(&head_prefix);
    let room = display_width(&strip_sequences(&prefix), Default::default(), None);
    let width = (s.table_width > 0).then(|| s.table_width.saturating_sub(room).max(1));
    let mut opts = TableOptions {
        align: cells.align.clone(),
        separator: sep.into(),
        padding: true,
        cell_mark: s.table_cell_mark.clone(),
        wrap_mark: s.table_wrap_mark.clone(),
        head: 2,
        group: s.is_intact("table") && s.keep.table != KeepTable::None,
        ..TableOptions::default()
    };
    opts.fold.boundary = Boundary::Word;
    opts.fold.linebreak = Linebreak {
        runin: true,
        runout: true,
    };
    opts.fold.runin = 2;
    opts.fold.runout = 2;
    let run = |gap: usize, width: Option<usize>| {
        let mut o = opts.clone();
        o.item_format = format!(" %s{}", " ".repeat(gap - 1));
        o.width = width;
        format(&rows, &o).unwrap_or_default()
    };
    let mut lines = None;
    let gap = if open { 1 } else { 0 };
    let gap = if gap == 0 {
        // as wide as it is, when it fits
        let wide = run(2, None);
        let fits = match (width, wide.first()) {
            (Some(w), Some(first)) => first_width(first) <= w,
            _ => true,
        };
        if fits {
            lines = Some(wide);
        }
        1
    } else {
        gap
    };
    let mut lines = lines.unwrap_or_else(|| run(gap, width));
    for line in &mut lines {
        *line = fix_separator(line, sep);
    }
    if open {
        for line in &mut lines {
            *line = line
                .chars()
                .map(|c| match c {
                    '\u{2502}' | '\u{253c}' | '\u{251c}' | '\u{2524}' => ' ',
                    c => c,
                })
                .collect();
        }
        let is_rule = |l: &str| !l.is_empty() && l.chars().all(|c| c == '\u{2500}' || c == ' ');
        if s.table_style == TableStyle::ThreeLine {
            let w = lines.first().map_or(0, |l| first_width(l));
            let rule = "\u{2500}".repeat(w);
            lines.insert(0, rule.clone());
            lines.push(rule);
        } else if let Some(rule) = lines.iter().find(|l| is_rule(l)).cloned() {
            lines.push(rule);
        }
        if !s.rule {
            for line in lines.iter_mut() {
                if is_rule(line.as_str()) {
                    *line = line.replace('\u{2500}', "-");
                }
            }
        }
    }
    let mut out = String::new();
    if s.is_intact("table") {
        // joined into one line by US, and by GS what is kept in one pane
        // (keep.table): the lines of a row, which come so from
        // ansi-column (group), and with "head" the head, the rule under
        // it and the first row, and a rule under the table with the last
        // row; with "all" the whole table
        let last = lines.len().saturating_sub(1);
        let head = (1..lines.len()).find(|&i| {
            !lines[i].is_empty()
                && lines[i].chars().all(|c| {
                    matches!(
                        c,
                        '\u{2500}' | '\u{253c}' | '\u{251c}' | '\u{2524}' | '|' | '-' | ' '
                    )
                })
        });
        let glue = |i: usize| match s.keep.table {
            KeepTable::All => true,
            KeepTable::Head => i <= (head.unwrap_or(0) + 1).min(last) || (open && i == last),
            _ => false,
        };
        let gs = format!("{GROUP_SEP}{prefix}");
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                out.push(if glue(i) { GROUP_SEP } else { INTACT_SEP });
            }
            out.push_str(if i == 0 { &head_prefix } else { &prefix });
            out.push_str(&line.replace(GROUP_SEP, &gs));
        }
        out.push('\n');
        return out;
    }
    for (i, line) in lines.iter().enumerate() {
        out.push_str(if i == 0 { &head_prefix } else { &prefix });
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// What joins the lines of a table kept intact into one line
const INTACT_SEP: char = '\x1f';
/// What joins the lines kept in one pane
const GROUP_SEP: char = '\x1d';

/// The width of the first line, up to GS
fn first_width(line: &str) -> usize {
    let first = line.split(GROUP_SEP).next().unwrap_or("");
    display_width(&strip_sequences(first), Default::default(), None)
}

/// The prefix of the lines after the first: the marks of the quotes
/// and the spaces, and a space for any other character.
fn blank_prefix(prefix: &str) -> String {
    let mut out = String::new();
    let mut chars = prefix.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            out.push(c);
            match chars.next() {
                Some('[') => {
                    out.push('[');
                    for c in chars.by_ref() {
                        out.push(c);
                        if ('\x40'..='\x7e').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    out.push(']');
                    while let Some(c) = chars.next() {
                        out.push(c);
                        if c == '\x07' || (c == '\x1b' && chars.peek() == Some(&'\\')) {
                            if c == '\x1b' {
                                out.push(chars.next().unwrap_or('\\'));
                            }
                            break;
                        }
                    }
                }
                Some(c) => out.push(c),
                None => {}
            }
        } else if c == '>' || c.is_whitespace() {
            out.push(c);
        } else {
            out.push(' ');
        }
    }
    out
}

/// The line of the separator drawn with the rules: the spaces and the
/// dashes are `─`, the separators between are `┼`, and those at the
/// ends `├` and `┤`; with `|`, the spaces are `-`.
fn fix_separator(line: &str, sep: &str) -> String {
    let sep = sep.chars().next().unwrap_or('|');
    let ok = line.chars().all(|c| c == ' ' || c == '-' || c == sep) && line.contains('-');
    if !ok {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    let first = chars.iter().position(|&c| c != ' ');
    let last = chars.iter().rposition(|&c| c != ' ');
    let (Some(first), Some(last)) = (first, last) else {
        return line.to_string();
    };
    let rule = sep == '\u{2502}';
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| match c {
            c if c == sep && rule && i == first => '\u{251c}',
            c if c == sep && rule && i == last => '\u{2524}',
            c if c == sep && rule => '\u{253c}',
            c if c == sep => '|',
            _ if rule => '\u{2500}',
            _ => '-',
        })
        .collect()
}
