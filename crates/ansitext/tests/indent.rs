//! The indent of folded lines, as atfold --autoindent and --keepindent

use ansitext::{Indent, KeepIndent, Width};

#[test]
fn named_groups_are_kept() {
    let i = Indent::new(r"(?<q>>\h*)([-*] )?", Some(KeepIndent::Named), " ").unwrap();
    let prefix = i.prefix("> - item", Width::Columns(30)).unwrap();
    assert_eq!(prefix.as_deref(), Some(">   "));
}

#[test]
fn not_kept() {
    let i = Indent::new(r"^\h*(?:[-*]\h+)?", None, " ").unwrap();
    assert_eq!(
        i.prefix("- item", Width::Columns(30)).unwrap().as_deref(),
        Some("  ")
    );
}
