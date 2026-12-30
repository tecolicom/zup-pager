//! The drawing of a document at a level.

use crate::fold::LineFolder;
use crate::inline::Inline;
use crate::keep;
use crate::parse::{Block, BlockKind, Document};
use crate::refill;
use crate::role::Role;
use crate::settings::{Level, RefillMode, Settings};
use crate::table;
use std::collections::HashMap;
use std::ops::Range;

/// The highlighter of the code of a fenced block.
pub trait Highlight {
    /// The code colored, with as many lines, or None when the language
    /// is not known.
    fn highlight(&self, lang: &str, code: &str) -> Option<String>;
    /// The languages and the code of all the blocks, told before any is
    /// colored, as they are colored then: one which takes long may color
    /// them at the same time.
    fn prepare(&self, _blocks: &[(&str, &str)]) {}
}

/// A highlighter which knows no language.
pub struct NoHighlight;

impl Highlight for NoHighlight {
    fn highlight(&self, _lang: &str, _code: &str) -> Option<String> {
        None
    }
}

/// The document drawn at a level.
pub fn render(
    doc: &Document,
    settings: &Settings,
    level: Level,
    highlight: &dyn Highlight,
) -> String {
    if level == Level::Source {
        return doc.source().to_string();
    }
    if level == Level::Color && settings.image.types.is_empty() {
        return inline(doc, settings, level, highlight, &[]).paint(0..doc.text().len());
    }
    let lines = render_lines(doc, settings, level, highlight);
    let mut out = lines
        .iter()
        .map(|l| l.0.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if doc.text().ends_with('\n') {
        out.push('\n');
    }
    out
}

/// The lines of the document drawn at a level, each with the lines of
/// the source (from 0) it comes from: its own, or those of its part of
/// a paragraph or of its table; or none.  The lines joined with newlines, and a
/// newline at the end when the text has one, are what `render` gives.
pub fn render_lines(
    doc: &Document,
    settings: &Settings,
    level: Level,
    highlight: &dyn Highlight,
) -> Vec<(String, Option<Range<usize>>)> {
    let numbered = |text: &str| {
        let text = text.strip_suffix('\n').unwrap_or(text);
        text.split('\n')
            .enumerate()
            .map(|(i, l)| (l.to_string(), Some(i..i + 1)))
            .collect()
    };
    if level == Level::Source {
        return numbered(doc.text());
    }
    if level == Level::Color {
        let painted = inline(doc, settings, level, highlight, &[]).paint(0..doc.text().len());
        let lines: Vec<(String, Option<Range<usize>>)> = numbered(&painted);
        if settings.image.types.is_empty() {
            return lines;
        }
        let (lines, mut sources): (Vec<String>, Vec<_>) = lines.into_iter().unzip();
        let mut lines: Vec<(String, bool)> = lines.into_iter().map(|l| (l, false)).collect();
        let mut marks = vec![keep::Mark::default(); lines.len()];
        with_images(doc, settings, &mut lines, &mut sources, &mut marks);
        return lines.into_iter().map(|l| l.0).zip(sources).collect();
    }
    let tables: Vec<_> = if level >= Level::Format && settings.table {
        doc.blocks()
            .iter()
            .filter(|b| b.kind == BlockKind::Table)
            .map(|b| (b, table::cells(doc, b, settings.table_trim)))
            .collect()
    } else {
        Vec::new()
    };
    format(&inline(doc, settings, level, highlight, &tables), &tables)
}

/// What paints the text: with the tables of level 2 (of which the cells
/// are not painted as text)
fn inline<'a>(
    doc: &'a Document,
    settings: &'a Settings,
    level: Level,
    highlight: &dyn Highlight,
    tables: &[(&Block, table::Cells)],
) -> Inline<'a> {
    Inline {
        doc,
        settings,
        level,
        replaced: highlighted(doc, highlight),
        breaks: tables
            .iter()
            .flat_map(|(_, c)| table::breaks(doc, c))
            .collect(),
        tables: tables
            .iter()
            .map(|(b, _)| doc.line_range(b.lines.start).start..doc.line_range(b.lines.end - 1).end)
            .collect(),
        headings: doc
            .spans()
            .iter()
            .filter(|s| (1..=6).any(|n| Role::heading(n) == Some(s.role)))
            .map(|s| s.range.clone())
            .collect(),
    }
}

/// What takes the place of some lines at level 2.
enum Region<'a> {
    Table(&'a table::Cells),
    Paragraph(&'a Block),
}

/// What marks a line: its mark by the source line, and the line it
/// comes from
type MarkLine<'a> = dyn FnMut(&mut Vec<keep::Mark>, Option<usize>, Option<Range<usize>>) + 'a;

/// Level 2: the tables formatted, the paragraphs joined, and the lines
/// folded.
fn format(
    inline: &Inline,
    tables: &[(&Block, table::Cells)],
) -> Vec<(String, Option<Range<usize>>)> {
    let doc = inline.doc;
    let s = inline.settings;
    let mut regions: Vec<(std::ops::Range<usize>, Region)> = tables
        .iter()
        .map(|(b, c)| (b.lines.clone(), Region::Table(c)))
        .collect();
    if s.refill != RefillMode::Off {
        regions.extend(
            doc.blocks()
                .iter()
                .filter(|b| b.kind == BlockKind::Paragraph)
                .map(|b| (b.lines.clone(), Region::Paragraph(b))),
        );
    }
    regions.sort_by_key(|r| r.0.start);
    let foldable = foldable_lines(doc, s);
    let source_marks = keep::source_marks(doc, s);
    // the lines, whether each is folded, and its mark
    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut sources: Vec<Option<Range<usize>>> = Vec::new();
    let mut marks: Vec<keep::Mark> = Vec::new();
    // the mark of a line by its source, and the line it comes from
    let mut mark = |marks: &mut Vec<keep::Mark>, src: Option<usize>, from: Option<Range<usize>>| {
        sources.push(from);
        marks.push(
            src.and_then(|i| source_marks.get(i).copied())
                .unwrap_or_default(),
        );
    };
    let paint_lines = |lines: &mut Vec<(String, bool)>,
                       marks: &mut Vec<keep::Mark>,
                       mark: &mut MarkLine,
                       from: usize,
                       to: usize| {
        if from >= to {
            return;
        }
        let range = doc.line_range(from).start..doc.line_range(to - 1).end;
        for (k, line) in inline.paint(range).split('\n').enumerate() {
            lines.push((
                line.to_string(),
                foldable.get(from + k).copied().unwrap_or(false),
            ));
            mark(marks, Some(from + k), Some(from + k..from + k + 1));
        }
    };
    let mut at = 0;
    for (range, region) in &regions {
        if range.start < at || range.is_empty() {
            continue;
        }
        paint_lines(&mut lines, &mut marks, &mut mark, at, range.start);
        match region {
            Region::Table(cells) => {
                let t = table::format_table(inline, cells);
                // the lines of a table come from its start, but have no
                // mark of a source line
                for l in t.lines() {
                    lines.push((l.to_string(), false));
                    mark(&mut marks, None, Some(range.clone()));
                }
            }
            Region::Paragraph(block) => {
                // a line joined comes from the lines up to the next one
                let refilled = refill::refill(inline, block, s.refill);
                let starts: Vec<usize> = refilled.iter().map(|r| r.1).collect();
                for (i, (l, src)) in refilled.into_iter().enumerate() {
                    let end = starts.get(i + 1).copied().unwrap_or(block.lines.end);
                    lines.push((l, s.fold));
                    mark(&mut marks, Some(src), Some(src..end.max(src + 1)));
                }
            }
        }
        at = range.end;
    }
    paint_lines(&mut lines, &mut marks, &mut mark, at, doc.line_count());
    if !s.image.types.is_empty() {
        with_images(doc, s, &mut lines, &mut sources, &mut marks);
    }
    if s.keep.heading_with > 0 || s.keep.item_with > 0 {
        let mut texts: Vec<String> = lines.iter().map(|l| l.0.clone()).collect();
        keep::keep_needs(&mut texts, &marks, s);
        for (l, t) in lines.iter_mut().zip(texts) {
            l.0 = t;
        }
    }
    let folder = s.fold.then(|| LineFolder::new(s));
    let mut out = Vec::with_capacity(lines.len());
    for ((line, fold), src) in lines.iter().zip(sources) {
        match &folder {
            Some(f) if *fold => {
                // a line may hold newlines, which the folder keeps
                for l in f.fold(line).join("\n").split('\n') {
                    out.push((l.to_string(), src.clone()));
                }
            }
            _ => out.extend(line.split('\n').map(|l| (l.to_string(), src.clone()))),
        }
    }
    out
}

/// The lines which are an image alone, each the only one of its source
/// line, followed by the rows of the image (md.pm image_blocks); the
/// line and the rows are not folded, and have the source of the line
fn with_images(
    doc: &Document,
    s: &Settings,
    lines: &mut Vec<(String, bool)>,
    sources: &mut Vec<Option<Range<usize>>>,
    marks: &mut Vec<keep::Mark>,
) {
    let candidates = crate::image::candidates(doc);
    let mut i = 0;
    while i < lines.len() {
        let Some(src) = sources[i].clone() else {
            i += 1;
            continue;
        };
        let alone = src.len() == 1
            && candidates.get(src.start).copied().unwrap_or(false)
            && (i == 0 || sources[i - 1] != sources[i]);
        let n = sources[i..]
            .iter()
            .take_while(|x| **x == sources[i])
            .count();
        let entries = alone
            .then(|| crate::image::image_entry(doc, s, src.start))
            .flatten();
        let Some(entries) = entries else {
            i += n;
            continue;
        };
        let k = entries.len();
        let mark = marks[i];
        lines.splice(i..i + n, entries.into_iter().map(|e| (e, false)));
        sources.splice(i..i + n, std::iter::repeat_n(Some(src), k));
        marks.splice(
            i..i + n,
            std::iter::once(mark).chain(std::iter::repeat_n(keep::Mark::default(), k - 1)),
        );
        i += k;
    }
}

/// The lines which `--fold-by` of md.pm folds, but the paragraphs
/// joined: the lines of the list items, the definitions and the quotes,
/// out of the code blocks, the comments, the front matter and the tables.
fn foldable_lines(doc: &Document, s: &Settings) -> Vec<bool> {
    let n = doc.line_count();
    if !s.fold {
        return vec![false; n];
    }
    let mut out: Vec<bool> = (0..n)
        .map(|i| {
            let line = doc.line(i);
            let t = line.trim_start_matches([' ', '\t']);
            let item = t
                .split_once([' ', '\t'])
                .is_some_and(|(m, rest)| is_list_marker(m) && !rest.trim().is_empty());
            let lead = line.len() - line.trim_start_matches(' ').len();
            let quote = lead <= 3 && line[lead..].starts_with('>');
            item || quote
        })
        .collect();
    for b in doc.blocks() {
        let excluded = match &b.kind {
            BlockKind::CodeBlock { .. } | BlockKind::FrontMatter | BlockKind::Table => true,
            BlockKind::Html => doc.line(b.lines.start).trim_start().starts_with("<!--"),
            BlockKind::Definition => {
                for i in b.lines.clone() {
                    let line = doc.line(i);
                    let t = line.trim_start_matches(' ');
                    if line.len() - t.len() <= 2
                        && t.strip_prefix([':', '~'])
                            .is_some_and(|r| r.starts_with([' ', '\t']))
                    {
                        out[i] = true;
                    }
                }
                false
            }
            _ => false,
        };
        if excluded {
            for i in b.lines.clone() {
                if let Some(f) = out.get_mut(i) {
                    *f = false;
                }
            }
        }
    }
    out
}

/// `[*+-]|(?:\d+|#)[.)]`
fn is_list_marker(m: &str) -> bool {
    matches!(m, "*" | "+" | "-")
        || m.strip_suffix(['.', ')'])
            .is_some_and(|n| n == "#" || (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// The lines of the code of the blocks with a language, highlighted, by
/// the start of each line.  The lines are colored with `code_block`
/// after it, as md.pm does.
fn highlighted(doc: &Document, highlight: &dyn Highlight) -> HashMap<usize, String> {
    let blocks = code_blocks(doc);
    let told: Vec<(&str, &str)> = blocks
        .iter()
        .map(|(lang, _, code)| (*lang, code.as_str()))
        .collect();
    if !told.is_empty() {
        highlight.prepare(&told);
    }
    let mut replaced = HashMap::new();
    for (lang, lines, code) in &blocks {
        let Some(colored) = highlight.highlight(lang, code) else {
            continue;
        };
        let colored: Vec<_> = colored.lines().collect();
        if colored.len() != lines.len() {
            continue;
        }
        for (r, line) in lines.iter().zip(colored) {
            replaced.insert(r.start, line.to_string());
        }
    }
    replaced
}

/// The blocks of code with a language: the language, the spans of the
/// lines of the code, and the code
fn code_blocks(doc: &Document) -> Vec<(&str, Vec<Range<usize>>, String)> {
    let mut blocks = vec![];
    // the spans of code, by the ends of their lines
    let mut code_lines: Option<HashMap<usize, Range<usize>>> = None;
    for block in doc.blocks() {
        let BlockKind::CodeBlock { info } = &block.kind else {
            continue;
        };
        let Some(lang) = info.split_whitespace().next() else {
            continue;
        };
        let code_lines = code_lines.get_or_insert_with(|| {
            doc.spans()
                .iter()
                .filter(|s| s.role == Role::CodeBlock)
                .map(|s| (s.range.end, s.range.clone()))
                .collect()
        });
        let lines: Vec<Range<usize>> = block
            .lines
            .clone()
            .filter_map(|n| {
                let r = doc.line_range(n);
                code_lines
                    .get(&r.end)
                    .filter(|c| c.start >= r.start)
                    .cloned()
            })
            .collect();
        if lines.is_empty() {
            continue;
        }
        let code: String = lines
            .iter()
            .map(|r| format!("{}\n", &doc.text()[r.clone()]))
            .collect();
        blocks.push((lang, lines, code));
    }
    blocks
}
