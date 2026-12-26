//! What is kept with what follows it in a pane: the lines a heading
//! needs, and a list item of one line with its description, told to
//! ansicolumn by `ESC]2674;need=N ESC\` at their start, as
//! `keep_needs` of md.pm does (as by `.ne` of roff).

use crate::parse::{BlockKind, Document};
use crate::settings::Settings;
use ansi_text::{display_width, strip_sequences};

/// What a line of the output is to be kept with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mark {
    pub heading: bool,
    pub item: bool,
}

/// Perl's `\h`
fn is_h(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

fn is_blank(line: &str) -> bool {
    line.chars().all(is_h)
}

/// `^(\h*)(?:[*+-]|(?:\d+|#)[.)])\h+\S`: the indent of the item
fn item_indent(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(is_h);
    let indent = &line[..line.len() - rest.len()];
    let after = if let Some(r) = rest.strip_prefix(['*', '+', '-']) {
        r
    } else {
        let d = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let r = if d > 0 {
            &rest[d..]
        } else {
            rest.strip_prefix('#')?
        };
        r.strip_prefix(['.', ')'])?
    };
    let text = after.trim_start_matches(is_h);
    (text.len() < after.len() && !text.is_empty() && !text.starts_with(char::is_whitespace))
        .then_some(indent)
}

/// `^[ ]{0,2}[:~]`, and `\h` after it with `space`
fn is_definition(line: &str, space: bool) -> bool {
    let rest = line.trim_start_matches(' ');
    line.len() - rest.len() <= 2
        && rest
            .strip_prefix([':', '~'])
            .is_some_and(|r| !space || r.starts_with(is_h))
}

/// The marks of the lines of the source: the ATX headings, and the items
/// of one line with an indented description after an empty line, and the
/// terms with their definition after one.
pub(crate) fn source_marks(doc: &Document, s: &Settings) -> Vec<Mark> {
    let n = doc.line_count();
    let mut marks = vec![Mark::default(); n];
    let mut code = vec![false; n];
    for b in doc.blocks() {
        match b.kind {
            BlockKind::Heading(_) if s.keep.heading_with > 0 => {
                let line = doc.line(b.lines.start);
                let t = line.trim_start_matches(' ');
                if line.len() - t.len() <= 3 && t.starts_with('#') {
                    marks[b.lines.start].heading = true;
                }
            }
            BlockKind::CodeBlock { .. } | BlockKind::Html | BlockKind::FrontMatter => {
                code[b.lines.clone()].iter_mut().for_each(|c| *c = true);
            }
            _ => {}
        }
    }
    if s.keep.item_with == 0 {
        return marks;
    }
    for i in 0..n {
        if code[i] {
            continue;
        }
        let line = doc.line(i);
        if let Some(indent) = item_indent(line) {
            let mut j = i + 1;
            while j < n && is_blank(doc.line(j)) {
                j += 1;
            }
            if j > i + 1 && j < n && !code[j] {
                let desc = doc.line(j);
                if let Some(rest) = desc.strip_prefix(indent) {
                    let text = rest.trim_start_matches(is_h);
                    let spaces = rest[..rest.len() - text.len()].chars().count();
                    if spaces >= 2 && !text.is_empty() {
                        marks[i].item = true;
                    }
                }
            }
        }
        // a term with its first definition after an empty line
        if (i == 0 || doc.line(i - 1).is_empty())
            && line.starts_with(|c: char| !c.is_whitespace())
            && !is_definition(line, false)
            && i + 2 < n
            && doc.line(i + 1).is_empty()
            && is_definition(doc.line(i + 2), true)
        {
            marks[i].item = true;
        }
    }
    marks
}

/// GS before the first US: the lines of a group are as many as are in it
fn group_lines(line: &str) -> usize {
    line.split('\x1f')
        .next()
        .unwrap_or("")
        .matches('\x1d')
        .count()
}

/// `^\h*<[^>]*>\h*$`: an HTML tag alone, which is not counted
fn is_tag(line: &str) -> bool {
    let t = strip_sequences(line);
    let t = t.trim_matches(is_h);
    t.starts_with('<') && t.ends_with('>') && !t[1..t.len() - 1].contains('>')
}

/// The OSC of need=N put at the start of the lines marked, from the
/// bottom, so that a heading after a heading needs its lines too.
pub(crate) fn keep_needs(lines: &mut [String], marks: &[Mark], s: &Settings) {
    let n = lines.len();
    let mut need: Vec<Option<usize>> = vec![None; n];
    for i in (0..n).rev() {
        let mark = marks.get(i).copied().unwrap_or_default();
        let keep = if mark.heading {
            s.keep.heading_with
        } else if mark.item {
            // one which is to be folded is not kept
            let width = display_width(&strip_sequences(&lines[i]), Default::default(), None);
            if s.fold && width > s.fold_width {
                continue;
            }
            s.keep.item_with
        } else {
            continue;
        };
        let mut next = i + 1;
        while next < n && is_blank(&lines[next]) {
            next += 1;
        }
        if next >= n {
            continue;
        }
        let text = need[next].unwrap_or_else(|| {
            let (mut lines_needed, mut count) = (0, 0);
            for line in &lines[next..] {
                if count >= keep || is_blank(line) {
                    break;
                }
                let group = group_lines(line);
                lines_needed += 1 + group;
                if group > 0 {
                    break;
                }
                if !is_tag(line) {
                    count += 1;
                }
            }
            lines_needed
        });
        let n_i = next - i + text;
        need[i] = Some(n_i);
        if n_i > 0 {
            lines[i] = format!("\x1b]2674;need={n_i}\x1b\\{}", lines[i]);
        }
    }
}
