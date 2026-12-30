//! The colors of the spans, put on the source.  A span in another is
//! colored first, and the color of the outer one comes back after it.

use crate::colormap::HIDE;
use crate::parse::{Document, Span};
use crate::role::Role;
use crate::settings::{Level, Omit, Settings};
use ansitext_color::Painter;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub(crate) struct Inline<'a> {
    pub doc: &'a Document,
    pub settings: &'a Settings,
    pub level: Level,
    /// The text put in the place of a span, by its start: the lines of
    /// highlighted code.
    pub replaced: HashMap<usize, String>,
    /// The ends of the `<br>` which break the cells of tables.
    pub breaks: HashSet<usize>,
    /// The bytes of the tables formatted: a `<br>` elsewhere is shown as
    /// it is written.
    pub tables: Vec<Range<usize>>,
    /// The bytes of the headings, in order: the markup in them is as it
    /// is written, but with `heading_markup`.
    pub headings: Vec<Range<usize>>,
}

impl Inline<'_> {
    /// The text of `range` with the colors of the spans in it.
    pub fn paint(&self, range: Range<usize>) -> String {
        self.paint_skipping(range, &[])
    }

    /// The text of `range` with the colors, without the bytes of
    /// `skips` (the marks of the quotes at the head of the lines which
    /// are joined), in order.
    pub fn paint_skipping(&self, range: Range<usize>, skips: &[Range<usize>]) -> String {
        let spans = self.doc.spans();
        let mut i = spans.partition_point(|s| s.range.start < range.start);
        self.paint_in(range, spans, &mut i, skips)
    }

    fn push_raw(&self, out: &mut String, range: Range<usize>, skips: &[Range<usize>]) {
        let text = self.doc.text();
        let mut at = range.start;
        // the skips are in order, and do not overlap
        let first = skips.partition_point(|s| s.end <= at);
        for s in &skips[first..] {
            if s.start >= range.end {
                break;
            }
            out.push_str(&text[at..s.start.max(at)]);
            at = s.end.min(range.end);
        }
        out.push_str(&text[at..range.end]);
    }

    fn paint_in(
        &self,
        range: Range<usize>,
        spans: &[Span],
        i: &mut usize,
        skips: &[Range<usize>],
    ) -> String {
        let mut out = String::new();
        let mut at = range.start;
        while let Some(span) = spans.get(*i) {
            if span.range.start >= range.end {
                break;
            }
            *i += 1;
            if span.range.start < at {
                continue;
            }
            self.push_raw(&mut out, at..span.range.start, skips);
            let end = span.range.end.min(range.end);
            let k = skips.partition_point(|s| s.end < end);
            if skips
                .get(k)
                .is_some_and(|s| s.start <= span.range.start && end <= s.end)
            {
                at = end;
                continue;
            }
            let inner = self.paint_in(span.range.start..end, spans, i, skips);
            let inner = match self.replaced.get(&span.range.start) {
                Some(text) if span.role == Role::CodeBlock => text.clone(),
                _ => inner,
            };
            out.push_str(&self.decorate(span, inner));
            if span.role == Role::BrMark && self.breaks.contains(&span.range.end) {
                out.push('\u{2028}');
            }
            at = end;
        }
        self.push_raw(&mut out, at..range.end, skips);
        out
    }

    fn decorate(&self, span: &Span, mut inner: String) -> String {
        let s = self.settings;
        let format = self.level >= Level::Format;
        let role = span.role;
        // md.pm colors the headings before these, and the links after
        if !s.heading_markup && is_heading_markup(role) && self.in_heading(span) {
            return inner;
        }
        match role {
            Role::Escape => {
                return if format && s.omit.contains(&Omit::Escape) {
                    String::new()
                } else {
                    inner
                };
            }
            // md.pm takes the URL away, and gives it by OSC 8
            Role::LinkUrl if format => return String::new(),
            // a <br> out of the tables is shown as written
            Role::BrMark
                if format
                    && !self
                        .tables
                        .iter()
                        .any(|t| t.start <= span.range.start && span.range.end <= t.end) =>
            {
                return inner;
            }
            // the ticks of md.pm, which are not those of the source
            Role::CodeTick if format => {
                inner = if self.opens_code(span) {
                    s.tick_open.clone()
                } else {
                    s.tick_close.clone()
                };
            }
            _ => {}
        }
        if let Some(level) = heading_level(role)
            && s.is_hashed(level)
            && inner.starts_with('#')
            && !inner.trim_end().ends_with('#')
        {
            inner.push(' ');
            inner.push_str(&"#".repeat(usize::from(level)));
        }
        let label = match role {
            Role::LinkUrl => "link_mark",
            // an image whose file is not found (md.pm image_missing)
            Role::Image | Role::ImageLink
                if self
                    .doc
                    .link_url(span.range.start)
                    .is_some_and(|u| crate::image::is_missing(u, s.image.dir.as_deref())) =>
            {
                "image_missing"
            }
            r => r.label(),
        };
        // a kind not shown is left as it is, with its marks
        let owner = match role {
            Role::BoldMark => "bold",
            Role::ItalicMark => "italic",
            Role::StrikeMark => "strike",
            Role::CodeTick => "code_inline",
            _ => label,
        };
        if !s.is_shown(owner) {
            return inner;
        }
        let map = &s.colormap;
        let spec = if role.is_mark() {
            match map.mark(label) {
                Some(HIDE) if format => return String::new(),
                Some(HIDE) => map.default_mark(label),
                spec => spec,
            }
        } else {
            match map.get(label) {
                Some(HIDE) if format => return String::new(),
                Some(HIDE) => None,
                spec => spec,
            }
        };
        let painted = match spec.filter(|s| !s.is_empty()) {
            Some(spec) => match Painter::new(spec, &s.color) {
                // Perl colors the newline of an empty line
                Ok(p) if inner.is_empty() => p.paint("\n").trim_end_matches('\n').to_string(),
                Ok(p) => p.paint(&inner),
                Err(_) => inner,
            },
            None => inner,
        };
        match role {
            Role::Link | Role::Image if s.osc8 => match self.doc.link_url(span.range.start) {
                Some(url) => osc8(url, &painted),
                None => painted,
            },
            _ => painted,
        }
    }
}

impl Inline<'_> {
    fn in_heading(&self, span: &Span) -> bool {
        let i = self.headings.partition_point(|h| h.end < span.range.end);
        self.headings
            .get(i)
            .is_some_and(|h| h.start <= span.range.start && span.range.end <= h.end)
    }

    /// The tick is the one before the code.
    fn opens_code(&self, tick: &Span) -> bool {
        let spans = self.doc.spans();
        let i = spans.partition_point(|s| s.range.start < tick.range.end);
        spans[i..]
            .iter()
            .take_while(|s| s.range.start == tick.range.end)
            .any(|s| s.role == Role::CodeInline)
    }
}

/// The markup which `heading_markup` colors in the headings (the
/// inline steps of md.pm)
fn is_heading_markup(role: Role) -> bool {
    matches!(
        role,
        Role::CodeInline
            | Role::CodeTick
            | Role::HorizontalRule
            | Role::Bold
            | Role::Italic
            | Role::Strike
            | Role::EmphasisMark
            | Role::BoldMark
            | Role::ItalicMark
            | Role::StrikeMark
    )
}

fn heading_level(role: Role) -> Option<u8> {
    (1..=6).find(|&n| Role::heading(n) == Some(role))
}

/// A hyperlink of OSC 8; the bytes of the URL out of ASCII and the
/// controls are escaped, as `uri_escape_utf8($url, "^\x20-\x7e")`.
fn osc8(url: &str, text: &str) -> String {
    let mut escaped = String::new();
    for b in url.bytes() {
        if (0x20..=0x7e).contains(&b) {
            escaped.push(char::from(b));
        } else {
            escaped.push_str(&format!("%{b:02X}"));
        }
    }
    format!("\x1b]8;;{escaped}\x1b\\{text}\x1b]8;;\x1b\\")
}
