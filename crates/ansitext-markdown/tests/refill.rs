//! The lines of paragraphs joined at level 2, as md.pm refill_block does

use ansitext::strip_sequences;
use ansitext_markdown::{
    Document, Level, Mode, NoHighlight, ParseOptions, RefillMode, Settings, render,
};

fn level2(text: &str, refill: RefillMode) -> String {
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold = false;
    s.refill = refill;
    let doc = Document::parse(text, &ParseOptions::default());
    strip_sequences(&render(&doc, &s, Level::Format, &NoHighlight)).into_owned()
}

const CM: RefillMode = RefillMode::Commonmark;

#[test]
fn commonmark_joins() {
    assert_eq!(level2("一行目\n二行目\n", CM), "一行目二行目\n");
    assert_eq!(level2("one\ntwo\n", CM), "one two\n");
    assert_eq!(level2("one\n   two\n\nthree\n", CM), "one two\n\nthree\n");
}

#[test]
fn hard_break_kept() {
    assert_eq!(level2("a  \nb\n", CM), "a  \nb\n");
    assert_eq!(level2("a\\\nb\n", CM), "a\nb\n");
    // a <br> in a paragraph is shown as written
    assert_eq!(level2("c<br>\nd\n", CM), "c<br>\nd\n");
    assert_eq!(level2("`c<br>`\nd\n", CM), "c<br> d\n");
}

#[test]
fn breaks_mode() {
    assert_eq!(level2("one\ntwo\n", RefillMode::Breaks), "one\ntwo\n");
    assert_eq!(level2("one\ntwo\n", RefillMode::Off), "one\ntwo\n");
}

#[test]
fn quote_and_item() {
    assert_eq!(level2("> one\n> two\n", CM), "> one two\n");
    assert_eq!(
        level2("- one\n  two\n- three\n", CM),
        "- one two\n- three\n"
    );
    assert_eq!(level2("> - one\n>   two\n", CM), "> - one two\n");
}

#[test]
fn mode_names() {
    for (name, mode) in [
        ("", CM),
        ("1", CM),
        ("commonmark", CM),
        ("breaks", RefillMode::Breaks),
        ("qiita", RefillMode::Breaks),
        ("zenn", RefillMode::Breaks),
        ("0", RefillMode::Off),
        ("none", RefillMode::Off),
    ] {
        assert_eq!(RefillMode::from_name(name), Ok(mode), "{name}");
    }
    assert!(RefillMode::from_name("x").is_err());
}

#[test]
fn hard_break_keeps_prefix() {
    // the line after a hard break keeps the marks of the quote and the
    // indent of the item (mdee --style=cat)
    assert_eq!(level2("> - x  \n>   y\n", CM), "> - x  \n>   y\n");
    assert_eq!(level2("- a  \n  b\n", CM), "- a  \n  b\n");
    assert_eq!(level2("> - a<br>\n>   b\n", CM), "> - a<br>\n>   b\n");
    assert_eq!(level2("> a\\\n> b\n", CM), "> a\n> b\n");
    // and a line joined after it does not
    assert_eq!(level2("> a\\\n> b\n> c\n", CM), "> a\n> b c\n");
}
