//! Tests of the layout, with values checked with Perl's ansicolumn.

use ansitext::{Boundary, Linebreak};
use ansitext_column::*;
use serde_json::Value;
use std::path::PathBuf;

fn conformance() -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    )
}

/// An input of the records, or none if there is no data and it is not
/// required.
fn input(name: &str) -> Option<String> {
    let file = conformance().join("data/column-input").join(name);
    match std::fs::read_to_string(&file) {
        Ok(text) => Some(text),
        Err(e) if std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_none() => {
            eprintln!("skipped: {}: {e}", file.display());
            None
        }
        Err(e) => panic!("{}: {e}", file.display()),
    }
}

fn record(id: &str) -> Value {
    let text = std::fs::read_to_string(conformance().join("data/column.jsonl")).unwrap();
    text.lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no record {id}"))
}

/// -DBP<height> -w<width> -C<panes>, as setup_options makes them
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

fn lines(n: usize, width: usize) -> String {
    (0..n)
        .map(|i| format!("{:<width$}\n", format!("line {i}")))
        .collect()
}

#[test]
fn document_split() {
    let d = Document::new("a", "a\x0cb\r\nc\n", true);
    assert_eq!(d.parts, vec![vec!["a"], vec!["b", "c"]]);
    let d = Document::new("a", "a\x0cb\r\nc\n", false);
    assert_eq!(d.parts, vec![vec!["a\x0cb", "c"]]);
    let d = Document::new("a", "x\x1b[31m\x0c\x1b[my\n", true);
    assert_eq!(d.parts, vec![vec!["x"], vec!["y"]]);
    // the lines and the parts at the end are not kept when they are empty
    assert_eq!(Document::new("a", "a\n\n\n", true).parts, vec![vec!["a"]]);
    assert_eq!(Document::new("a", "a\x0c", true).parts, vec![vec!["a"]]);
    assert_eq!(
        Document::new("a", "\x0ca", true).parts,
        vec![vec![], vec!["a"]]
    );
    assert_eq!(
        Document::new("a", "a\rb\x0bc\u{2028}d\n", false).parts,
        vec![vec!["a", "b", "c", "d"]]
    );
    assert!(Document::new("a", "\x0c", true).is_empty());
    assert!(Document::new("a", "\n", true).is_empty());
    assert!(!Document::new("a", "\n\nx", true).is_empty());
}

#[test]
fn horizontal() {
    let doc = || vec![Document::new("a", &lines(3, 30), true)];
    let s = Settings {
        width: 80,
        ..Settings::default()
    };
    let l = layout(doc(), &s).unwrap();
    assert_eq!((l.span, l.panes), (32, 2));
    let s = Settings {
        width: 80,
        widen: true,
        ..Settings::default()
    };
    let l = layout(doc(), &s).unwrap();
    assert_eq!((l.span, l.panes), (40, 2));
    let s = Settings {
        width: 80,
        pane_width: Some(40),
        ..Settings::default()
    };
    let l = layout(doc(), &s).unwrap();
    assert_eq!((l.span, l.panes), (40, 2));
    // the run-in has room in the panes
    let mut s = Settings {
        width: 80,
        ..Settings::default()
    };
    s.fold.linebreak.runin = true;
    s.fold.runin = 4;
    let l = layout(doc(), &s).unwrap();
    assert_eq!((l.span, l.panes), (40, 2));
    let l = layout(doc(), &doc_settings(160, 2, 0)).unwrap();
    assert_eq!((l.span, l.panes), (76, 2));
}

#[test]
fn fold_and_pages() {
    let Some(text) = input("en.txt") else { return };
    let s = doc_settings(100, 2, 20);
    let l = layout(vec![Document::new("en.txt", &text, true)], &s).unwrap();
    let g = &l.groups[0];
    let out = record("col:doc-page#1")["out"]
        .as_str()
        .unwrap()
        .to_string();
    let rows: Vec<&str> = out.lines().collect();
    let pages = rows.iter().filter(|r| r.starts_with('┌')).count();
    assert_eq!(g.total_pages, pages);
    assert_eq!(g.total_panes, 6);
    assert_eq!(g.height, Some(18));
    let lines = &g.columns[0].lines;
    for p in 0..pages {
        for i in 0..l.panes {
            let Some(line) = lines.get((p * l.panes + i) * 18) else {
                continue;
            };
            let row = rows[p * 20 + 1];
            assert!(
                row.contains(line.trim_end()),
                "page {p} pane {i}: {line:?} not in {row:?}"
            );
        }
    }
}

#[test]
fn space_layout() {
    let mut s = Settings {
        width: 20,
        height: 5,
        isolation: false,
        ..Settings::default()
    };
    s.linestyle = LineStyle::Wrap;
    let text = "1\n2\n3\n\np1\np2\np3\n";
    let l = layout(vec![Document::new("a", text, true)], &s).unwrap();
    let got: Vec<&str> = l.groups[0].columns[0]
        .lines
        .iter()
        .map(|l| l.trim_end())
        .collect();
    assert_eq!(got, ["1", "2", "3", "", "", "p1", "p2", "p3"]);
    // the empty lines at the top of a pane are removed
    let s = Settings {
        width: 20,
        height: 5,
        white_space: false,
        ..Settings::default()
    };
    let text = "a\nb\nc\nd\ne\n\n\nx\n";
    let l = layout(vec![Document::new("a", text, true)], &s).unwrap();
    let got: Vec<&str> = l.groups[0].columns[0]
        .lines
        .iter()
        .map(|l| l.trim_end())
        .collect();
    assert_eq!(got, ["a", "b", "c", "d", "e", "x"]);
}

#[test]
fn empty_inputs() {
    let s = doc_settings(80, 2, 10);
    for text in ["", "\x0c", "\n", "\x0c\x0c\n"] {
        let l = layout(vec![Document::new("e", text, true)], &s).unwrap();
        assert!(
            l.groups
                .iter()
                .all(|g| g.columns.iter().all(|c| c.lines.is_empty())),
            "{text:?}"
        );
    }
    let l = layout(vec![], &s).unwrap();
    assert!(l.groups.is_empty());
    let p = Settings {
        parallel: true,
        ..doc_settings(80, 2, 0)
    };
    layout(
        vec![Document::new("e", "", false), Document::new("f", "", false)],
        &p,
    )
    .unwrap();
    layout(vec![], &p).unwrap();
}

#[test]
fn not_enough_room() {
    let mut s = doc_settings(8, 2, 0);
    s.fold.linebreak = Default::default();
    let doc = || vec![Document::new("a", "abc\n", true)];
    assert_eq!(layout(doc(), &s).unwrap_err(), ColumnError::NotEnoughSpace);
    let s = doc_settings(80, 2, 1);
    assert_eq!(layout(doc(), &s).unwrap_err(), ColumnError::NotEnoughHeight);
    // the run-in takes the width of a narrow pane
    let s = doc_settings(5, 1, 0);
    assert!(matches!(
        layout(doc(), &s).unwrap_err(),
        ColumnError::Fold(_)
    ));
}

#[test]
fn parallel_groups() {
    let s = Settings {
        parallel: true,
        ..doc_settings(80, 2, 0)
    };
    let docs = vec![
        Document::new("a", "a1\na2\na3\n", false),
        Document::new("b", "b1\n", false),
        Document::new("c", "c1\nc2\n", false),
    ];
    let l = layout(docs, &s).unwrap();
    assert_eq!(l.groups.len(), 2);
    assert_eq!(l.groups[0].columns.len(), 2);
    assert_eq!(l.groups[0].columns[1].lines.len(), 3);
    assert_eq!(l.groups[1].columns[0].name, "c");
    assert_eq!((l.groups[0].total_pages, l.groups[0].total_panes), (2, 3));
    assert_eq!(l.groups[0].height, None);
}

#[test]
fn many_blank_lines_in_linear_time() {
    // the blank lines at the top of the panes are removed at once
    let s = doc_settings(80, 1, 23);
    let text = format!("x\n{}y\n", "\n".repeat(200_000));
    let start = std::time::Instant::now();
    let l = layout(vec![Document::new("a", &text, true)], &s).unwrap();
    let got: Vec<&str> = l.groups[0].columns[0]
        .lines
        .iter()
        .map(|l| l.trim_end())
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(got, ["x", "y"]);
    assert!(start.elapsed().as_secs_f64() < 3.0, "{:?}", start.elapsed());
}

// a file with nothing to show is not above or below another
#[test]
fn neighbors_are_the_files_shown() {
    let docs = |texts: &[&str]| -> Vec<Document> {
        texts.iter().map(|t| Document::new("t", t, true)).collect()
    };
    let near = |texts: &[&str], parallel: bool| -> Vec<(bool, bool)> {
        let s = Settings {
            parallel,
            ..Settings::default()
        };
        let l = layout(docs(texts), &s).unwrap();
        l.groups.iter().map(|g| (g.above, g.below)).collect()
    };
    assert_eq!(
        near(&["", "a\n", "", "b\n", ""], false),
        [(false, true), (true, false)]
    );
    assert_eq!(near(&["a\n"], false), [(false, false)]);
    assert_eq!(near(&["a\n", "b\n"], true), [(false, false)]);
}
