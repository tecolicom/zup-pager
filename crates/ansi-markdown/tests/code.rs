//! Code blocks: the fences, the info string and the code

use ansi_markdown::{Document, Highlight, Level, NoHighlight, ParseOptions, Settings, render};
use ansi_text::strip_sequences;

const PERL: &str = "```perl\nprint 1;\nprint 2;\n```\n";

fn paint(label: &str, text: &str) -> String {
    let s = Settings::default();
    let spec = s.colormap.get(label).unwrap().to_string();
    ansi_color::ansi_color(&spec, text, &s.color).unwrap()
}

fn draw(text: &str, hl: &dyn Highlight) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    render(&doc, &Settings::default(), Level::Color, hl)
}

struct Fake;

impl Highlight for Fake {
    fn highlight(&self, lang: &str, code: &str) -> Option<String> {
        (lang == "perl").then(|| code.replace("print", "PRINT"))
    }
}

struct Fails;

impl Highlight for Fails {
    fn highlight(&self, _: &str, _: &str) -> Option<String> {
        None
    }
}

#[test]
fn fence_colors() {
    let out = draw(PERL, &NoHighlight);
    let first = out.lines().next().unwrap();
    assert_eq!(
        first,
        paint("code_mark", "```") + &paint("code_info", "perl")
    );
    assert_eq!(out.lines().nth(3).unwrap(), paint("code_mark", "```"));
}

#[test]
fn highlighted() {
    let out = draw(PERL, &Fake);
    assert_eq!(strip_sequences(&out), PERL.replace("print", "PRINT"));
    assert_eq!(out.lines().nth(1).unwrap(), paint("code_block", "PRINT 1;"));
    // not a language of the highlighter
    let ruby = PERL.replace("perl", "ruby");
    assert_eq!(strip_sequences(&draw(&ruby, &Fake)), ruby);
}

#[test]
fn highlighter_fails() {
    let out = draw(PERL, &Fails);
    assert_eq!(strip_sequences(&out), PERL);
    assert_eq!(out.lines().nth(1).unwrap(), paint("code_block", "print 1;"));
}

#[test]
fn indented_and_unclosed() {
    assert_eq!(
        strip_sequences(&draw("    print 1;\n", &Fake)),
        "    print 1;\n"
    );
    let open = "```perl\nprint 1;\n";
    assert_eq!(strip_sequences(&draw(open, &Fake)), "```perl\nPRINT 1;\n");
}

#[test]
fn blank_line_in_code() {
    let text = "```perl\nprint 1;\n\nprint 2;\n```\n";
    let out = draw(text, &Fake);
    assert_eq!(strip_sequences(&out), text.replace("print", "PRINT"));
    // the background reaches the end of an empty line too, as in Perl:
    // ansi_color("/L24;E", "\n")
    assert_eq!(
        out.lines().nth(2).unwrap(),
        "\x1b[48;5;255m\x1b[K\x1b[K\x1b[m"
    );
}

/// It takes only code without the marks of a quote
struct NoQuote;

impl Highlight for NoQuote {
    fn highlight(&self, _: &str, code: &str) -> Option<String> {
        (!code.contains('>')).then(|| code.replace("print", "PRINT"))
    }
}

#[test]
fn highlighted_in_quote() {
    // the highlighter is given the code without the marks of the quote
    let out = draw("> ```perl\n> print 1;\n> ```\n", &NoQuote);
    assert_eq!(strip_sequences(&out), "> ```perl\n> PRINT 1;\n> ```\n");
}
