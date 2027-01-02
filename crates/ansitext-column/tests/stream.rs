//! Tests of the layout of the lines a few at a time: the same as that
//! of all the text when nothing is flushed.

use ansitext::{Boundary, Linebreak};
use ansitext_column::*;

/// -DBP<height> -w<width> -C<panes>, as in tests/layout.rs
fn doc_settings(width: usize, panes: usize, height: usize) -> Settings {
    let mut s = Settings {
        width,
        panes: Some(panes),
        widen: true,
        height,
        border: Some(Border::parse("box").unwrap()),
        fillup: Fillup::Pane,
        linestyle: LineStyle::Wrap,
        white_space: false,
        isolation: false,
        ..Settings::default()
    };
    s.fold.linebreak = Linebreak {
        runin: true,
        runout: true,
    };
    s.fold.boundary = Boundary::Word;
    s
}

/// The lines of all the text, laid out at once
fn at_once(text: &str, s: &Settings) -> Vec<String> {
    let doc = Document::new("-", text, s.pagebreak);
    let out = layout(vec![doc], s).unwrap().render_all(s);
    out.lines().map(str::to_string).collect()
}

/// The lines of the text given a line at a time (the lines of
/// `str::lines`, as the lines read without their newlines)
fn a_line_at_a_time(text: &str, s: &Settings) -> Vec<String> {
    let mut st = Stream::new(s, "-").unwrap();
    let mut out = vec![];
    for line in text.lines() {
        out.extend(st.push(line).unwrap());
    }
    out.extend(st.finish().unwrap());
    out
}

fn same(text: &str, s: &Settings) {
    let want = at_once(text, s);
    let got = a_line_at_a_time(text, s);
    if got != want {
        let n = got.iter().zip(&want).take_while(|(a, b)| a == b).count();
        panic!(
            "differ at line {n} of {} and {}:\n got: {:?}\nwant: {:?}",
            got.len(),
            want.len(),
            got.get(n),
            want.get(n)
        );
    }
}

fn seq(a: usize, b: usize) -> String {
    (a..=b).map(|i| format!("{i}\n")).collect()
}

/// Paragraphs of 1 to 7 lines, with a blank line between them
fn paragraphs() -> String {
    let mut t = String::new();
    for p in 0..60 {
        for l in 0..(p % 7 + 1) {
            t.push_str(&format!("paragraph {p} line {l} of some words\n"));
        }
        t.push('\n');
    }
    t
}

#[test]
fn stream_same_as_layout_plain() {
    let s = doc_settings(80, 3, 20);
    same(&seq(1, 500), &s);
    // the last page full, or one line more
    let h = 20 - 2;
    same(&seq(1, 3 * h), &s);
    same(&seq(1, 3 * h + 1), &s);
    same(&seq(1, 3 * h - 1), &s);
}

#[test]
fn stream_same_as_layout_paragraphs() {
    for panes in [1, 2, 3] {
        for height in [6, 7, 10, 23] {
            let s = doc_settings(80, panes, height);
            same(&paragraphs(), &s);
        }
    }
    let mut s = doc_settings(80, 3, 10);
    s.white_space = true;
    same(&paragraphs(), &s);
    // blank lines at the start and the end
    same(
        &format!("\n\n\n{}\n\n\n", paragraphs()),
        &doc_settings(80, 3, 10),
    );
}

#[test]
fn stream_same_as_layout_long_lines() {
    let mut t = String::new();
    for i in 0..80 {
        match i % 4 {
            0 => t.push_str(&format!(
                "{i} {}\n",
                "long words go over the pane ".repeat(4)
            )),
            1 => t.push_str(&format!("{i} {}\n", "全角の文字が続く行".repeat(5))),
            2 => t.push_str(&format!("{i} \x1b[31mred\x1b[m and \x1b[1mbold\x1b[m\n")),
            _ => t.push_str(&format!("{i}\ttab\there\n")),
        }
    }
    for panes in [2, 3] {
        same(&t, &doc_settings(80, panes, 12));
    }
}

#[test]
fn stream_same_as_layout_formfeed() {
    let mut s = doc_settings(80, 3, 10);
    s.pagebreak = true;
    let t = format!(
        "{}\x0c{}\x0c\x0c{}\x1b[31m\x0c\x1b[m{}\n\x0clast\n",
        seq(1, 11),
        seq(12, 30),
        seq(31, 33),
        seq(34, 40)
    );
    same(&t, &s);
    // a form feed at the start, in the middle of a line, and at the end
    same("\x0cfirst\nab\x0ccd\nend\n\x0c\n", &s);
    same(&format!("{}\n\n\x0c\n\n{}", seq(1, 5), seq(6, 9)), &s);
}

#[test]
fn stream_same_as_layout_fillup() {
    for f in [Fillup::None, Fillup::Pane, Fillup::Page] {
        let mut s = doc_settings(80, 3, 10);
        s.fillup = f;
        same(&seq(1, 30), &s);
        same(&seq(1, 7), &s);
    }
}

#[test]
fn stream_same_as_layout_short() {
    let s = doc_settings(80, 3, 10);
    same("", &s);
    same("\n\n\n", &s);
    same("one\n", &s);
    same("one\ntwo", &s);
    same("   \n", &s);
}

#[test]
fn stream_same_as_layout_one_pane_no_page() {
    let mut s = doc_settings(80, 1, 0);
    s.border = Some(Border::parse("none").unwrap().with_inset(0, 0));
    same(&seq(1, 100), &s);
    same(&paragraphs(), &s);
    same(&format!("\n\n{}\n\n", seq(1, 5)), &s);
    same("   \n", &s);
}

#[test]
fn stream_same_as_layout_one_pane_with_border() {
    // the top is drawn with the first line, and the bottom at the end
    for (style, blank) in [
        ("box", (0, 0)),
        ("heavy-box", (1, 1)),
        ("very-fat-frame:-lcrtb:lcrt", (1, 1)),
        ("very-fat-frame:-lcrtb:lcrt", (0, 0)),
    ] {
        for fillup in [Fillup::None, Fillup::Pane] {
            let mut s = doc_settings(80, 1, 0);
            s.border = Some(Border::parse(style).unwrap().with_inset(2, 2));
            s.blank = blank;
            s.fillup = fillup;
            same(&seq(1, 100), &s);
            same("one\n", &s);
            same("", &s);
            same("   \n", &s);
            same(&paragraphs(), &s);
            same(&format!("\n  \n{}\n\n", seq(1, 5)), &s);
        }
    }
    let mut s = doc_settings(80, 1, 0);
    s.blank = (1, 1);
    let mut st = Stream::new(&s, "-").unwrap();
    assert_eq!(st.push("one").unwrap().len(), 3);
    assert_eq!(st.push("two").unwrap().len(), 1);
    assert_eq!(st.finish().unwrap().len(), 2);
}

#[test]
fn flush_pads_page() {
    let s = doc_settings(80, 3, 10);
    let mut st = Stream::new(&s, "-").unwrap();
    let mut out = vec![];
    for line in seq(1, 15).lines() {
        out.extend(st.push(line).unwrap());
    }
    assert!(out.is_empty());
    assert!(st.pending());
    let page = st.flush();
    // a page of the height, with its border
    assert_eq!(page.len(), 10);
    assert!(page.iter().any(|l| l.contains("15")));
    assert!(!st.pending());
    // the next line starts the next page, in its first pane
    st.push("next").unwrap();
    let rest = st.finish().unwrap();
    assert_eq!(rest.len(), 10);
    assert!(rest[1].contains("next"), "{rest:?}");
}

#[test]
fn flush_empty_is_empty() {
    let s = doc_settings(80, 3, 10);
    let mut st = Stream::new(&s, "-").unwrap();
    assert!(st.flush().is_empty());
    st.push("a").unwrap();
    assert!(!st.flush().is_empty());
    assert!(st.flush().is_empty());
    // only blank lines are not shown, as with all the text
    let mut st = Stream::new(&s, "-").unwrap();
    st.push("").unwrap();
    assert!(!st.pending());
    assert!(st.flush().is_empty());
}

#[test]
fn new_needs_known_width() {
    let mut s = doc_settings(80, 3, 10);
    s.widen = false;
    s.panes = None;
    s.pane_width = None;
    assert!(matches!(
        Stream::new(&s, "-"),
        Err(ColumnError::NotStreamable)
    ));
    s.pane_width = Some(20);
    assert!(Stream::new(&s, "-").is_ok());
}

#[test]
fn new_rejects_parallel() {
    let mut s = doc_settings(80, 3, 10);
    s.parallel = true;
    assert!(matches!(
        Stream::new(&s, "-"),
        Err(ColumnError::NotStreamable)
    ));
    // the height made of the lines, with more than one pane
    let s = doc_settings(80, 3, 0);
    assert!(matches!(
        Stream::new(&s, "-"),
        Err(ColumnError::NotStreamable)
    ));
}

#[test]
fn empty_page_is_a_page() {
    let s = doc_settings(80, 3, 10);
    let mut st = Stream::new(&s, "-").unwrap();
    let page = st.empty_page();
    assert_eq!(page.len(), 10);
    assert!(
        page[1..9]
            .iter()
            .all(|l| !l.chars().any(char::is_alphanumeric))
    );
}

#[test]
fn stream_same_as_layout_blank_runs() {
    // runs of blank lines longer than twice the height, empty and of
    // spaces, at the top of the panes
    let mut t = String::new();
    for p in 0..30 {
        for l in 0..(p % 4 + 1) {
            t.push_str(&format!("p{p} l{l}\n"));
        }
        let blank = if p % 2 == 0 { "" } else { "   " };
        for _ in 0..(p * 7 % 60) {
            t.push_str(blank);
            t.push('\n');
        }
    }
    for height in [6, 10, 23] {
        same(&t, &doc_settings(80, 3, height));
    }
}

#[test]
fn flush_blank_after_flush_is_empty() {
    let s = doc_settings(80, 3, 10);
    let mut st = Stream::new(&s, "-").unwrap();
    st.push("a").unwrap();
    assert!(!st.flush().is_empty());
    // a line of spaces at the top of a pane is taken out: nothing to show
    st.push("   ").unwrap();
    assert!(st.flush().is_empty());
    assert!(!st.pending());
}

// the name in the text is taken as the lines come, and not shown
#[test]
fn the_name_of_the_file_in_the_text() {
    let mut s = doc_settings(60, 2, 6);
    s.labels = Labels::parse(&[("NW".to_string(), "<%F>".to_string())]);
    let osc = |name: &str| format!("\x1b]2674;file={name}\x1b\\");
    for text in [
        format!("{}a\nb\n\x0c{}c\n", osc("dir/a.md"), osc("b.md")),
        format!("{}\x1b]2674;need=2\x1b\\a\nb\n", osc("a.md")),
        format!("{}\n\ntext\n", osc("a.md")),
        format!("{}\n\x0c{}\n\x0cc\n", osc("a.md"), osc("b.md")),
        format!("{}\n", osc("a.md")),
        "a\nb\n".to_string(),
    ] {
        same(&text, &s);
        let out = a_line_at_a_time(&text, &s).join("\n");
        assert!(!out.contains("2674"), "{text:?}: {out}");
        if text.contains("dir/a.md") {
            assert!(out.contains("<dir/a.md>"), "{out}");
            assert!(!out.contains("<b.md>"), "{out}");
        }
    }
}
