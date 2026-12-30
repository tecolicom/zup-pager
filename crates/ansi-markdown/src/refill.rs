//! The lines of a paragraph joined, as `refill_block` of md.pm joins
//! them: not after a hard break or a `<br>`, nor before a list marker,
//! a rule, a definition or the definition of a footnote.

use crate::inline::Inline;
use crate::parse::Block;
use crate::role::Role;
use crate::settings::RefillMode;
use ansi_text::{UnfoldOptions, unfold};
use std::collections::HashSet;

/// Perl's `\h`
fn is_h(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

/// The bytes of `^\h*(?:>\h?){0,depth}\h*`
fn prefix_len(line: &str, depth: usize) -> usize {
    let mut rest = line.trim_start_matches(is_h);
    for _ in 0..depth {
        match rest.strip_prefix('>') {
            Some(r) => {
                rest = r;
                if let Some(c) = rest.chars().next().filter(|&c| is_h(c)) {
                    rest = &rest[c.len_utf8()..];
                }
            }
            None => break,
        }
    }
    rest = rest.trim_start_matches(is_h);
    line.len() - rest.len()
}

/// `^\h*(?:[*+-]|(?:\d+|#)[.)])\h+`
fn is_marker(line: &str) -> bool {
    let s = line.trim_start_matches(is_h);
    let rest = if let Some(r) = s.strip_prefix(['*', '+', '-']) {
        r
    } else {
        let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let r = if digits > 0 {
            &s[digits..]
        } else if let Some(r) = s.strip_prefix('#') {
            r
        } else {
            return false;
        };
        match r.strip_prefix(['.', ')']) {
            Some(r) => r,
            None => return false,
        }
    };
    rest.starts_with(is_h)
}

/// `^ {0,3}(?:[-*_][ ]*){3,}\r?$`
fn is_rule(line: &str) -> bool {
    let line = line.trim_end_matches('\r');
    let s = line.trim_start_matches(' ');
    if line.len() - s.len() > 3 {
        return false;
    }
    let marks = s.chars().filter(|&c| c != ' ').count();
    marks >= 3 && s.chars().all(|c| matches!(c, '-' | '*' | '_' | ' '))
}

/// `^\h*[:~]\h`
fn is_definition(line: &str) -> bool {
    let s = line.trim_start_matches(is_h);
    s.strip_prefix([':', '~'])
        .is_some_and(|r| r.starts_with(is_h))
}

/// `^PREFIX\[\^[^\]\s]+\]:`
fn is_note(line: &str, depth: usize) -> bool {
    let s = &line[prefix_len(line, depth)..];
    let Some(r) = s.strip_prefix("[^") else {
        return false;
    };
    let n = r.len()
        - r.trim_start_matches(|c: char| c != ']' && !c.is_whitespace())
            .len();
    n > 0 && r[n..].starts_with("]:")
}

/// A hard break at the end: an odd number of backslashes, or two spaces
/// or more.
fn is_hard(line: &str) -> bool {
    let line = line.trim_end_matches('\r');
    let backslashes = line.len() - line.trim_end_matches('\\').len();
    backslashes % 2 == 1 || line.ends_with("  ")
}

/// The lines of the paragraph, joined by the mode, with their colors,
/// and the line of the source each begins with.
pub(crate) fn refill(inline: &Inline, block: &Block, mode: RefillMode) -> Vec<(String, usize)> {
    let doc = inline.doc;
    let lines = block.lines.clone();
    let range = doc.line_range(lines.start).start..doc.line_range(lines.end - 1).end;
    let each = |text: String| -> Vec<(String, usize)> {
        text.split('\n')
            .enumerate()
            .map(|(k, l)| (l.to_string(), lines.start + k))
            .collect()
    };
    if mode != RefillMode::Commonmark {
        return each(inline.paint(range));
    }
    let first = doc.line(lines.start);
    let depth = first[..block.column.min(first.len())].matches('>').count();
    // the ends of the <br> in the paragraph
    let spans = doc.spans();
    let first = spans.partition_point(|s| s.range.start < range.start);
    let brs: HashSet<usize> = spans[first..]
        .iter()
        .take_while(|s| s.range.start < range.end)
        .filter(|s| s.role == Role::BrMark)
        .map(|s| s.range.end)
        .collect();
    let br = |n: usize| {
        let r = doc.line_range(n);
        let end = r.start
            + doc
                .line(n)
                .trim_end_matches(is_h)
                .trim_end_matches('\r')
                .len();
        brs.contains(&end)
    };
    // whether each line begins a group: a line which does not is joined
    // to the line before, without the marks of the quotes at its head
    let new: Vec<bool> = lines
        .clone()
        .enumerate()
        .map(|(k, n)| {
            let line = doc.line(n);
            k == 0
                || is_hard(doc.line(n - 1))
                || br(n - 1)
                || is_marker(line)
                || is_rule(line)
                || is_definition(line)
                || is_note(line, depth)
        })
        .collect();
    let skips: Vec<_> = lines
        .clone()
        .zip(&new)
        .filter(|(_, new)| !**new)
        .map(|(n, _)| {
            let r = doc.line_range(n);
            r.start..r.start + prefix_len(doc.line(n), depth)
        })
        .collect();
    let painted: Vec<String> = inline
        .paint_skipping(range.clone(), &skips)
        .split('\n')
        .map(str::to_string)
        .collect();
    if painted.len() != lines.len() {
        return each(inline.paint(range));
    }
    let mut groups: Vec<(Vec<String>, usize)> = Vec::new();
    for (k, n) in lines.clone().enumerate() {
        match groups.last_mut() {
            Some((g, _)) if !new[k] => g.push(painted[k].clone()),
            _ => groups.push((vec![painted[k].clone()], n)),
        }
    }
    groups
        .into_iter()
        .map(|(g, n)| (unfold(&g.join("\n"), &UnfoldOptions::default()), n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert_eq!(prefix_len("  > >  x", 2), 7);
        assert_eq!(prefix_len("> > x", 1), 2);
        assert!(is_marker("- a") && is_marker("10. a") && is_marker("#) a"));
        assert!(!is_marker("-a") && !is_marker("a. b"));
        assert!(is_rule("* * *") && is_rule("---") && !is_rule("--"));
        assert!(is_definition(": def") && !is_definition(":def"));
        assert!(is_note("[^1]: note", 0) && !is_note("[^]: x", 0));
        assert!(is_hard("a  ") && is_hard("a\\") && !is_hard("a\\\\") && !is_hard("a "));
    }
}
