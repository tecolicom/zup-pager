//! Tests of the rendering, compared with the output of Perl's ansicolumn.

use ansitext::{Boundary, Linebreak, display_width, strip_sequences};
use ansitext_color::{Config, Painter};
use ansitext_column::*;
use serde_json::Value;
use std::path::PathBuf;

fn conformance() -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    )
}

fn required() -> bool {
    std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_some()
}

/// The records, or none if there is no data and it is not required
fn load() -> Vec<Value> {
    let file = conformance().join("data/column.jsonl");
    match std::fs::read_to_string(&file) {
        Ok(text) => text
            .lines()
            .skip(1)
            .map(|l| serde_json::from_str(l).unwrap())
            .collect(),
        Err(e) if !required() => {
            eprintln!("skipped: {}: {e}", file.display());
            vec![]
        }
        Err(e) => panic!("{}: {e}", file.display()),
    }
}

fn input(name: &str) -> String {
    let file = conformance().join("data/column-input").join(name);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// The ids which need not match, from column-known.txt
fn known() -> Vec<String> {
    let text =
        std::fs::read_to_string(conformance().join("data/column-known.txt")).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.split('\t').next())
        .map(str::to_string)
        .collect()
}

fn painter(spec: &str) -> Option<Painter> {
    Some(Painter::new(spec, &Config::default()).unwrap())
}

/// The settings of the arguments of the records here, as ansicolumn's
/// setup_options makes them.  Only the options of these records.
fn settings(args: &[String]) -> Settings {
    let mut s = Settings::default();
    let (mut document, mut border, mut page, mut bs, mut fillup) =
        (false, false, None, "box".to_string(), None);
    let (mut inset, mut labels, mut page_labels) = (None, vec![], vec![]);
    let mut it = args.iter();
    let pair = |v: &str| {
        let (k, v) = v.split_once('=').unwrap();
        (k.to_string(), v.to_string())
    };
    while let Some(a) = it.next() {
        if let Some(v) = a.strip_prefix("--bs=") {
            bs = v.to_string();
        } else if let Some(v) = a.strip_prefix("--cm=") {
            for (k, v) in v.split(',').map(pair) {
                match k.as_str() {
                    "BORDER" => s.colors.border = painter(&v),
                    "BORDER_LABEL" => s.colors.border_label = painter(&v),
                    "TEXT" => s.colors.text = painter(&v),
                    _ => panic!("{k}"),
                }
            }
        } else if let Some(v) = a.strip_prefix("--height=") {
            s.height = v.parse().unwrap();
        } else if let Some(v) = a.strip_prefix("--inset=") {
            let (l, r) = v.split_once(',').unwrap_or((v, v));
            inset = Some((l.parse().unwrap(), r.parse().unwrap()));
        } else if let Some(v) = a.strip_prefix("--fillup=") {
            fillup = Some(match v {
                "page" => Fillup::Page,
                "none" => Fillup::None,
                _ => Fillup::Pane,
            });
        } else if let Some(v) = a.strip_prefix("--fillup-str=") {
            s.fillup_str = v.to_string();
        } else if a == "--filename" {
            s.filename = true;
        } else if a == "--label" {
            labels.push(pair(it.next().unwrap()));
        } else if a == "--page-label" {
            page_labels.push(pair(it.next().unwrap()));
        } else if a == "--mark" {
            let (k, v) = pair(it.next().unwrap());
            s.marks.set(&k, &v).unwrap();
        } else if let Some(v) = a.strip_prefix("-w") {
            s.width = v.parse().unwrap();
        } else if let Some(v) = a.strip_prefix("-C") {
            s.panes = Some(v.parse().unwrap());
        } else if let Some(flags) = a.strip_prefix('-') {
            let mut chars = flags.chars();
            while let Some(c) = chars.next() {
                match c {
                    'D' => document = true,
                    'B' => border = true,
                    'P' => {
                        page = Some(chars.as_str().parse().unwrap_or(0));
                        break;
                    }
                    _ => panic!("{a}"),
                }
            }
        } else {
            panic!("{a}");
        }
    }
    if border {
        fillup = fillup.or(Some(Fillup::Pane));
    }
    if let Some(p) = page {
        s.widen = s.panes.is_some();
        if s.height == 0 {
            s.height = if p > 0 { p } else { 23 };
        }
        s.linestyle = LineStyle::Wrap;
        border = true;
        fillup = fillup.or(Some(Fillup::Pane));
    }
    if document {
        s.widen = true;
        s.fold.linebreak = Linebreak {
            runin: true,
            runout: true,
        };
        s.linestyle = LineStyle::Wrap;
        s.fold.boundary = Boundary::Word;
        s.white_space = false;
        s.isolation = false;
    }
    s.fillup = fillup.unwrap_or_default();
    if border {
        let b = Border::parse(&bs).unwrap();
        s.border = Some(match inset {
            Some((l, r)) => b.with_inset(l, r),
            None => b,
        });
    }
    s.labels = Labels::parse(&labels);
    s.page_labels = Labels::parse(&page_labels);
    s
}

fn render(r: &Value) -> String {
    let args: Vec<String> = r["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_string())
        .collect();
    let s = settings(&args);
    let docs = r["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let f = f.as_str().unwrap();
            Document::new(f, &input(f), s.pagebreak)
        })
        .collect();
    layout(docs, &s).unwrap().render_all(&s)
}

#[test]
fn records() {
    let cases = [
        "doc-border",
        "doc-page",
        "nup",
        "nup2col",
        "styles",
        "inset",
        "fillup",
        "labels",
        "color",
    ];
    let known = known();
    let (mut n, mut bad) = (0, vec![]);
    for r in load() {
        let id = r["id"].as_str().unwrap();
        let case = id.trim_start_matches("col:").split('#').next().unwrap();
        if !cases.contains(&case) || known.iter().any(|k| k == id) {
            continue;
        }
        n += 1;
        let out = render(&r);
        if out != r["out"].as_str().unwrap() {
            bad.push(id.to_string());
            if bad.len() == 1 {
                eprintln!("{id}: got\n{out}\nexpected\n{}", r["out"].as_str().unwrap());
            }
        }
    }
    assert!(n > 0 || !required(), "no record");
    assert!(
        bad.is_empty(),
        "{} of {n} differ: {}",
        bad.len(),
        bad.join(" ")
    );
}

fn strip(s: &str) -> String {
    strip_sequences(s).into_owned()
}

#[test]
fn wide_and_colored_lines_align() {
    if load().is_empty() {
        return;
    }
    for f in ["yamanashi.txt", "color.txt"] {
        let s = settings(&["-DBP20".into(), "-w100".into(), "-C2".into()]);
        let out = layout(vec![Document::new(f, &input(f), true)], &s)
            .unwrap()
            .render_all(&s);
        // the left border and its margin, the pane, and the margin of the center
        let center = 2 + 46 + 1;
        for line in out.lines() {
            let plain = strip(line);
            assert_eq!(
                display_width(&plain, Default::default(), None),
                100,
                "{f}: {line:?}"
            );
            let mut col = 0;
            let at = plain.chars().find(|c| {
                let here = col;
                col += display_width(&c.to_string(), Default::default(), None);
                here == center
            });
            assert!(
                at.is_some_and(|c| ('\u{2500}'..='\u{257f}').contains(&c)),
                "{f}: {line:?}"
            );
        }
    }
}

#[test]
fn labels_in_border() {
    let mut s = Settings {
        width: 40,
        panes: Some(2),
        widen: true,
        height: 6,
        ..Settings::default()
    };
    s.border = Some(Border::parse("box").unwrap());
    s.fillup = Fillup::Pane;
    s.linestyle = LineStyle::Wrap;
    let pairs = |p: &[(&str, &str)]| {
        p.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<Vec<_>>()
    };
    s.labels = Labels::parse(&pairs(&[
        ("N", "%n"),
        ("S", " %n/%N "),
        ("NE", "%p/%P"),
        ("SW", "%L%R"),
    ]));
    let text: String = (1..=12).map(|i| format!("{i}\n")).collect();
    let out = layout(vec![Document::new("a", &text, true)], &s)
        .unwrap()
        .render_all(&s);
    let lines: Vec<&str> = out.lines().collect();
    // checked with: ansicolumn -w40 -C2 -BP6 --label N=%n --label 'S= %n/%N ' --label NE=%p/%P --label SW=%L%R
    assert_eq!(lines[0], "┌────────1─────1/2─┐┌────────2─────1/2─┐");
    assert_eq!(lines[5], "└─>──── 1/3 ───────┘└─<──── 2/3 ───────┘");
    assert_eq!(lines[6], "┌────────3─────2/2─┐");
    // a label with only marks is not shown where they are empty
    s.marks.set("RIGHT", "").unwrap();
    let out = layout(vec![Document::new("a", &text, true)], &s)
        .unwrap()
        .render_all(&s);
    assert_eq!(
        out.lines().nth(5).unwrap(),
        "└────── 1/3 ───────┘└─<──── 2/3 ───────┘"
    );
}

// the length of a name is not limited, as it is in the text
#[test]
fn a_very_long_name_is_cut_at_once() {
    let mut s = Settings {
        width: 40,
        panes: Some(1),
        widen: true,
        height: 5,
        border: Some(Border::parse("box").unwrap()),
        ..Settings::default()
    };
    let name = "日本".repeat(50_000);
    for (format, want) in [(" %f @1", "┌ 日本"), (" %F @1", "┌ …")] {
        s.labels = Labels::parse(&[("NW".to_string(), format.to_string())]);
        let start = std::time::Instant::now();
        let out = layout(vec![Document::new(&name, "a\n", true)], &s)
            .unwrap()
            .render_all(&s);
        assert!(start.elapsed().as_secs_f64() < 1.0, "{:?}", start.elapsed());
        let top = out.lines().next().unwrap();
        assert!(top.starts_with(want), "{top:.100}");
        assert_eq!(display_width(top, Default::default(), None), 40);
    }
}

// a row of files side by side with no line at all has its border
#[test]
fn empty_files_side_by_side_have_a_border() {
    let s = Settings {
        width: 20,
        panes: Some(2),
        widen: true,
        parallel: true,
        border: Some(Border::parse("box").unwrap()),
        ..Settings::default()
    };
    let docs = vec![Document::new("a", "", true), Document::new("b", "", true)];
    let out = layout(docs, &s).unwrap().render_all(&s);
    assert_eq!(out, "┌────────┐┌────────┐\n└────────┘└────────┘\n");
}

// a row of thousands of panes, as nup -L makes, has a label on each
#[test]
fn labels_of_many_panes_in_linear_time() {
    let time = |panes: usize| {
        let mut s = Settings {
            width: panes * 20,
            panes: Some(panes),
            widen: true,
            height: 5,
            border: Some(Border::parse("box").unwrap()),
            colors: Colors {
                border: painter("L10"),
                border_label: painter("R"),
                ..Colors::default()
            },
            ..Settings::default()
        };
        s.labels = Labels::parse(&[("NE".to_string(), "%n".to_string())]);
        let text = "a\n".repeat(panes * 3);
        let l = layout(vec![Document::new("a", &text, true)], &s).unwrap();
        let start = std::time::Instant::now();
        let out = l.render_all(&s);
        let time = start.elapsed().as_secs_f64();
        let top = strip_sequences(out.lines().next().unwrap()).into_owned();
        assert_eq!(top.matches('┐').count(), panes);
        assert!(top.ends_with(&format!("{panes}─┐")), "{top}");
        time
    };
    let (small, large) = (time(200), time(1600));
    // 8 times the size: 64 times if it were quadratic
    assert!(large < small * 24.0 || large < 0.05, "{small} {large}");
}
