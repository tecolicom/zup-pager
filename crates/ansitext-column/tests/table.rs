//! Tables, as ansicolumn -t makes them

use ansitext::{Ambiguous, display_width, strip_sequences};
use ansitext_column::table::{Align, TableOptions, format};

fn rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| r.iter().map(|c| c.to_string()).collect())
        .collect()
}

fn opts() -> TableOptions {
    TableOptions {
        separator: " │ ".into(),
        ..TableOptions::default()
    }
}

#[test]
fn align() {
    let o = TableOptions {
        align: vec![Align::Left, Align::Right],
        ..opts()
    };
    let out = format(&rows(&[&["a", "b"], &["1", "22"]]), &o).unwrap();
    assert_eq!(out, ["a │  b", "1 │ 22"]);
}

#[test]
fn center_and_padding() {
    let o = TableOptions {
        align: vec![Align::Center, Align::Left],
        padding: true,
        ..opts()
    };
    let out = format(&rows(&[&["a", "b"], &["123", "22"]]), &o).unwrap();
    assert_eq!(out, [" a  │ b ", "123 │ 22"]);
}

#[test]
fn wide_cells_align() {
    let o = TableOptions {
        padding: true,
        ..opts()
    };
    let out = format(
        &rows(&[&["日本", "x"], &["\x1b[31mred\x1b[m", "yy"], &["😀", "z"]]),
        &o,
    )
    .unwrap();
    let at = |line: &str| {
        let plain = strip_sequences(line);
        let i = plain.find('│').unwrap();
        display_width(&plain[..i], Ambiguous::Narrow, None)
    };
    assert_eq!(out.iter().map(|l| at(l)).collect::<Vec<_>>(), [5, 5, 5]);
}

#[test]
fn wrap_mark() {
    let o = TableOptions {
        width: Some(10),
        wrap_mark: "+".into(),
        ..opts()
    };
    let out = format(&rows(&[&["x", "abcdefgh"]]), &o).unwrap();
    assert_eq!(out, ["x │ abcde", "  │ +fgh"]);
}

#[test]
fn line_separator_and_cell_mark() {
    let o = TableOptions {
        item_format: " %s ".into(),
        cell_mark: "‣".into(),
        head: 1,
        separator: "│".into(),
        padding: true,
        ..TableOptions::default()
    };
    let out = format(&rows(&[&["a\u{2028}b", "c"], &["1", "2"]]), &o).unwrap();
    assert_eq!(out, [" a │ c ", " b │   ", "‣1 │ 2 "]);
}

#[test]
fn ragged_and_empty() {
    assert!(format(&[], &opts()).unwrap().is_empty());
    let out = format(&rows(&[&["a", "b", "c"], &["1"]]), &opts()).unwrap();
    assert_eq!(out, ["a │ b │ c", "1"]);
}
