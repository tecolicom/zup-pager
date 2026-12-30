//! The parse of a text by comrak, as blocks and spans of the source.

use crate::role::Role;
use comrak::nodes::{AstNode, LineColumn, NodeValue};
use comrak::{Arena, Options, parse_document};
use std::ops::Range;

/// How to parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    /// A YAML front matter between `---` lines at the start (md.pm
    /// `front_matter`).
    pub front_matter: bool,
    /// Definition lists (`term` and `: definition`).
    pub definition_lists: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        ParseOptions {
            front_matter: true,
            definition_lists: true,
        }
    }
}

/// The kind of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    CodeBlock { info: String },
    Table,
    List,
    Item,
    BlockQuote,
    Definition,
    ThematicBreak,
    Html,
    FrontMatter,
}

/// A block, and its lines, counted from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub lines: Range<usize>,
    /// The byte of the first line where the block starts, after the
    /// marks of the quotes and the lists it is in.
    pub column: usize,
}

/// A span of the source, in bytes, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub role: Role,
}

/// A text and its parse.  It is parsed once, and can be drawn again
/// at another level or width.
#[derive(Clone, Debug)]
pub struct Document {
    /// The source as it was given
    source: String,
    /// The source with a CR alone made LF, as comrak takes it for the
    /// end of a line: the positions are those of the source
    text: String,
    line_starts: Vec<usize>,
    blocks: Vec<Block>,
    spans: Vec<Span>,
    links: Vec<(usize, String)>,
}

impl Document {
    pub fn parse(source: &str, opts: &ParseOptions) -> Document {
        let text: String = if source.contains('\r') {
            let b = source.as_bytes();
            source
                .char_indices()
                .map(|(i, c)| {
                    if c == '\r' && b.get(i + 1) != Some(&b'\n') {
                        '\n'
                    } else {
                        c
                    }
                })
                .collect()
        } else {
            source.to_string()
        };
        let text = text.as_str();
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        let mut doc = Document {
            source: source.to_string(),
            text: text.to_string(),
            line_starts,
            blocks: Vec::new(),
            spans: Vec::new(),
            links: Vec::new(),
        };
        let mut options = Options::default();
        let ext = &mut options.extension;
        ext.strikethrough = true;
        ext.table = true;
        ext.autolink = true;
        ext.tasklist = true;
        ext.footnotes = true;
        ext.alerts = true;
        ext.description_lists = opts.definition_lists;
        if opts.front_matter {
            ext.front_matter_delimiter = Some("---".into());
        }
        options.parse.escaped_char_spans = true;
        let arena = Arena::new();
        let root = parse_document(&arena, text, &options);
        for node in root.descendants() {
            doc.visit(node);
        }
        doc.spans
            .sort_by(|a, b| (a.range.start, b.range.end).cmp(&(b.range.start, a.range.end)));
        doc.links.sort();
        doc
    }

    /// The source as it was given.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The text that was parsed: the source with a CR alone made LF.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The blocks, in the order of the text; a block in another comes
    /// after it.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The spans, by their start; of two at the same place, the longer
    /// one first.
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The URL of the link whose span starts at `start`.
    pub fn link_url(&self, start: usize) -> Option<&str> {
        let i = self.links.binary_search_by_key(&start, |l| l.0).ok()?;
        Some(&self.links[i].1)
    }

    /// The number of lines.  A last line without a newline counts.
    pub fn line_count(&self) -> usize {
        self.line_starts.len() - usize::from(self.text.ends_with('\n') || self.text.is_empty())
    }

    /// The bytes of a line, without its newline.
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let start = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.text.len());
        let end = self
            .line_starts
            .get(line + 1)
            .map_or(self.text.len(), |n| n - 1);
        start..end.max(start)
    }

    /// The text of a line, without its newline.
    pub fn line(&self, line: usize) -> &str {
        &self.text[self.line_range(line)]
    }

    /// The byte of a position of comrak (lines and columns from 1, the
    /// columns in bytes).
    fn byte(&self, at: LineColumn) -> usize {
        let line = at.line.saturating_sub(1);
        let start = self.line_range(line).start;
        let mut byte = (start + at.column.saturating_sub(1)).min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        byte
    }

    /// The bytes of a node: comrak's end is the last byte, which may be
    /// a byte inside a character.  A newline at the end is left out.
    fn range(&self, node: &AstNode) -> Range<usize> {
        let pos = node.data().sourcepos;
        let start = self.byte(pos.start);
        let mut end = (self.byte(pos.end) + 1).min(self.text.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        while end > start && matches!(self.text.as_bytes()[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        start..end.max(start)
    }

    fn lines(&self, node: &AstNode) -> Range<usize> {
        let pos = node.data().sourcepos;
        pos.start.line.saturating_sub(1)..pos.end.line.max(pos.start.line)
    }

    fn span(&mut self, range: Range<usize>, role: Role) {
        // an empty line of code has the background of the block
        let empty = role == Role::CodeBlock && range.start == range.end;
        if (range.start < range.end || empty) && range.end <= self.text.len() {
            self.spans.push(Span { range, role });
        }
    }

    fn block(&mut self, kind: BlockKind, lines: Range<usize>) {
        self.blocks.push(Block {
            kind,
            lines,
            column: 0,
        });
    }

    /// A block of a node, with the column where it starts.
    fn node_block<'a>(&mut self, kind: BlockKind, node: &'a AstNode<'a>) {
        let column = node.data().sourcepos.start.column.saturating_sub(1);
        self.blocks.push(Block {
            kind,
            lines: self.lines(node),
            column,
        });
    }

    fn visit<'a>(&mut self, node: &'a AstNode<'a>) {
        let value = node.data().value.clone();
        let range = self.range(node);
        match value {
            NodeValue::FrontMatter(_) => self.front_matter(),
            NodeValue::Paragraph => self.node_block(BlockKind::Paragraph, node),
            NodeValue::List(_) => self.node_block(BlockKind::List, node),
            NodeValue::Item(_) | NodeValue::TaskItem(_) => self.node_block(BlockKind::Item, node),
            // the backslash of a hard line break, which omit=escape takes
            NodeValue::LineBreak if self.text[range.clone()].starts_with('\\') => {
                self.span(range.start..range.start + 1, Role::Escape)
            }
            NodeValue::Table(_) => {
                self.block(BlockKind::Table, self.lines(node));
                let column = node.data().sourcepos.start.column.saturating_sub(1);
                if let Some(b) = self.blocks.last_mut() {
                    b.column = column;
                }
            }
            NodeValue::DescriptionItem(_) => self.block(BlockKind::Definition, self.lines(node)),
            NodeValue::DescriptionDetails => self.definition_mark(node),
            NodeValue::Heading(h) => {
                self.block(BlockKind::Heading(h.level), self.lines(node));
                if let Some(role) = Role::heading(h.level) {
                    self.span(range, role);
                }
            }
            NodeValue::ThematicBreak(_) => {
                self.block(BlockKind::ThematicBreak, self.lines(node));
                self.span(range, Role::HorizontalRule);
            }
            NodeValue::BlockQuote | NodeValue::Alert(_) => {
                self.block(BlockKind::BlockQuote, self.lines(node));
                if !node
                    .ancestors()
                    .skip(1)
                    .any(|a| matches!(a.data().value, NodeValue::BlockQuote | NodeValue::Alert(_)))
                {
                    self.quote_marks(node);
                }
            }
            NodeValue::HtmlBlock(_) => {
                self.block(BlockKind::Html, self.lines(node));
                if self.text[range.clone()].starts_with("<!--") {
                    self.span(range, Role::Comment);
                }
            }
            NodeValue::CodeBlock(c) => {
                let lines = self.lines(node);
                self.block(
                    BlockKind::CodeBlock {
                        info: c.info.clone(),
                    },
                    lines.clone(),
                );
                let column = node.data().sourcepos.start.column.saturating_sub(1);
                self.code_block(lines, column, c.fenced, c.fence_char, c.closed);
            }
            NodeValue::Strong(_) => self.emphasis(range, Role::Bold, Role::BoldMark, 2),
            NodeValue::Emph(_) => self.emphasis(range, Role::Italic, Role::ItalicMark, 1),
            NodeValue::Strikethrough(_) => {
                let n = self.text[range.clone()]
                    .bytes()
                    .take_while(|&b| b == b'~')
                    .count();
                self.emphasis(range, Role::Strike, Role::StrikeMark, n.clamp(1, 2));
            }
            NodeValue::Code(c) => {
                let n = c.num_backticks;
                if range.len() >= 2 * n {
                    // a space at each end goes with the ticks, when the
                    // code is not all spaces (CommonMark)
                    let inner = &self.text[range.start + n..range.end - n];
                    let pad = usize::from(
                        inner.len() >= 2
                            && inner.starts_with(' ')
                            && inner.ends_with(' ')
                            && inner.bytes().any(|b| b != b' '),
                    );
                    let open = range.start + n + pad;
                    let close = range.end - n - pad;
                    self.span(range.start..open, Role::CodeTick);
                    self.span(open..close, Role::CodeInline);
                    self.span(close..range.end, Role::CodeTick);
                }
            }
            NodeValue::Link(link) => {
                self.links.push((range.start, link.url.clone()));
                self.span(range.clone(), Role::Link);
                self.link_marks(node, range, 0);
            }
            NodeValue::Image(link) => {
                self.links.push((range.start, link.url.clone()));
                self.span(range.clone(), Role::Image);
                self.link_marks(node, range, 1);
            }
            NodeValue::HtmlInline(html) => {
                let lower = html.to_ascii_lowercase();
                let tag = lower.trim_end_matches(['/', '>', ' ']);
                if tag == "<br" {
                    self.span(range, Role::BrMark);
                } else if html.starts_with("<!--") {
                    self.span(range, Role::Comment);
                }
            }
            NodeValue::Escaped => self.span(range.start..range.start + 1, Role::Escape),
            _ => {}
        }
    }

    fn emphasis(&mut self, range: Range<usize>, role: Role, mark: Role, n: usize) {
        if range.len() >= 2 * n {
            self.span(range.clone(), role);
            self.span(range.start..range.start + n, mark);
            self.span(range.end - n..range.end, mark);
        }
    }

    /// `[`, `]` and `(...)` of an inline link, or of an image after its
    /// `!` (`skip` 1).  An autolink has no marks.
    fn link_marks<'a>(&mut self, node: &'a AstNode<'a>, range: Range<usize>, skip: usize) {
        let open = range.start + skip;
        if !self.text[open.min(range.end)..range.end].starts_with('[') {
            return;
        }
        let text_end = match node.last_child() {
            Some(last) => self.range(last).end,
            None => open + 1,
        };
        let close = self.text[text_end..range.end]
            .find(']')
            .map_or(range.end, |i| text_end + i);
        self.span(open..open + 1, Role::LinkMark);
        self.span(close..(close + 1).min(range.end), Role::LinkMark);
        self.span(close + 1..range.end, Role::LinkUrl);
    }

    /// The `>` of the lines of a quote and the quotes in it.
    fn quote_marks<'a>(&mut self, node: &'a AstNode<'a>) {
        let column = node.data().sourcepos.start.column.saturating_sub(1);
        for line in self.lines(node) {
            let r = self.line_range(line);
            let bytes = &self.text.as_bytes()[r.clone()];
            let mut at = column.min(bytes.len());
            let mut marks: Vec<Range<usize>> = Vec::new();
            loop {
                let spaces = bytes[at..]
                    .iter()
                    .take(3)
                    .take_while(|&&b| b == b' ')
                    .count();
                if bytes.get(at + spaces) != Some(&b'>') {
                    break;
                }
                at += spaces;
                let start = r.start + at;
                at += 1;
                if matches!(bytes.get(at), Some(b' ' | b'\t')) {
                    at += 1;
                }
                // a mark just after a mark is one with it, as md.pm
                // colors (?:>\h?)+
                match marks.last_mut() {
                    Some(m) if spaces == 0 && m.end == start => m.end = r.start + at,
                    _ => marks.push(start..r.start + at),
                }
            }
            for m in marks {
                self.span(m, Role::Blockquote);
            }
        }
    }

    fn definition_mark<'a>(&mut self, node: &'a AstNode<'a>) {
        let line = self.lines(node).start;
        let r = self.line_range(line);
        let text = &self.text[r.clone()];
        let at = text.len() - text.trim_start().len();
        if text[at..].starts_with([':', '~']) {
            self.span(r.start + at..r.start + at + 1, Role::DefinitionMark);
        }
    }

    /// The head of a line of a code block which is not code: the marks
    /// of the quotes and the indent of the items it is in, up to the
    /// column of the block.  For an indented code block, which keeps its
    /// indent, only up to the last mark of a quote and a space after it.
    fn code_head(&self, line: usize, column: usize, fenced: bool) -> usize {
        let text = self.line(line);
        let n = text
            .bytes()
            .take(column)
            .take_while(|b| matches!(b, b'>' | b' ' | b'\t'))
            .count();
        if fenced {
            return n;
        }
        match text[..n].rfind('>') {
            Some(q) => q + 1 + usize::from(matches!(text.as_bytes().get(q + 1), Some(b' '))),
            None => 0,
        }
    }

    fn code_block(
        &mut self,
        lines: Range<usize>,
        column: usize,
        fenced: bool,
        fence: u8,
        closed: bool,
    ) {
        let mut content = lines.clone();
        if fenced {
            let first = self.line_range(lines.start);
            // the fence is at the column of the block
            let head = if self.text.as_bytes().get(first.start + column) == Some(&fence) {
                column
            } else {
                self.code_head(lines.start, column, true)
            };
            let text = &self.text[first.start + head..first.end];
            let at = head + text.len() - text.trim_start().len();
            let text = &self.text[first.start + at..first.end];
            let n = text.bytes().take_while(|&b| b == fence).count();
            let info = &text[n..];
            let lead = info.len() - info.trim_start().len();
            let info_start = first.start + at + n + lead;
            let info_end = info_start + info.trim().len();
            self.span(first.start + at..first.start + at + n, Role::CodeMark);
            self.span(info_start..info_end, Role::CodeInfo);
            content.start += 1;
            if closed && lines.end > content.start {
                content.end -= 1;
                let last = self.line_range(lines.end - 1);
                let head = self.code_head(lines.end - 1, column, true);
                let text = &self.text[last.start + head..last.end];
                let at = head + text.len() - text.trim_start().len();
                let n = self.text[last.start + at..last.end]
                    .bytes()
                    .take_while(|&b| b == fence)
                    .count();
                self.span(last.start + at..last.start + at + n, Role::CodeMark);
            }
        }
        for line in content {
            let r = self.line_range(line);
            let head = self.code_head(line, column, fenced);
            self.span(r.start + head..r.end, Role::CodeBlock);
        }
    }

    /// The front matter: `---`, the lines up to the next `---`, and it.
    fn front_matter(&mut self) {
        let end = (1..self.line_count()).find(|&l| self.line(l).trim_end() == "---");
        let Some(end) = end else { return };
        self.block(BlockKind::FrontMatter, 0..end + 1);
        for line in [0, end] {
            let r = self.line_range(line);
            self.span(r.start..r.start + 3, Role::MetaMark);
        }
        for line in 1..end {
            let r = self.line_range(line);
            self.span(r, Role::MetaBlock);
        }
    }
}
