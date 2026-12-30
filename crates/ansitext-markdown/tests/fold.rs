//! Folding at level 2, as md.pm --fold-by does.  The expected texts are
//! those of the Perl mdee 2.00 (`mdee --style=cat -w 20`), without the
//! colors.

use ansitext::strip_sequences;
use ansitext_markdown::{Document, Level, Mode, NoHighlight, ParseOptions, Settings, render};

fn fold(text: &str, width: usize) -> String {
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold_width = width;
    s.table_width = width;
    let doc = Document::parse(text, &ParseOptions::default());
    strip_sequences(&render(&doc, &s, Level::Format, &NoHighlight)).into_owned()
}

#[test]
fn fold_item_indent() {
    assert_eq!(
        fold("- alpha beta gamma delta epsilon zeta\n", 20),
        "- alpha beta gamma\n  delta epsilon zeta\n"
    );
}

#[test]
fn nested_quote_list_fold() {
    assert_eq!(
        fold("> - alpha beta gamma delta epsilon zeta\n", 20),
        "> - alpha beta gamma\n>   delta epsilon\n>   zeta\n"
    );
}

#[test]
fn nested_quote_fold() {
    // the marks of both quotes are repeated (mdee --style=cat -w 30)
    assert_eq!(
        fold("> > one two three four five six seven eight nine\n", 30),
        "> > one two three four five\n> > six seven eight nine\n"
    );
}

#[test]
fn paragraph_joined_and_folded() {
    assert_eq!(
        fold("one two three four five six seven\neight\n", 20),
        "one two three four\nfive six seven eight\n"
    );
}

#[test]
fn code_not_folded() {
    let code = "```\nlong code line which is not folded at all\n```\n";
    assert_eq!(fold(code, 10), code);
}

#[test]
fn heading_not_folded() {
    let h = "# a heading which is longer than the width\n";
    assert_eq!(fold(h, 10), h);
}

#[test]
fn fold_off() {
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold = false;
    s.fold_width = 10;
    let text = "- alpha beta gamma delta\n";
    let doc = Document::parse(text, &ParseOptions::default());
    assert_eq!(
        strip_sequences(&render(&doc, &s, Level::Format, &NoHighlight)),
        text
    );
}
