//! Compare with the results of the Perl version, byte by byte.

use ansi_text::*;
use serde_json::{Value, json};
use std::path::PathBuf;

/// The records, or none if there is no data and it is not required.
fn records(op: &str) -> Vec<Value> {
    let dir = std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    );
    let file = dir.join("data/lib.jsonl");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_none() => {
            eprintln!("skipped: {}: {e}", file.display());
            return vec![];
        }
        Err(e) => panic!("{}: {e}", file.display()),
    };
    let v: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r["op"] == op)
        .collect();
    assert!(!v.is_empty(), "no record of {op}");
    v
}

fn ch(v: &Value) -> char {
    v.as_str().unwrap().chars().next().unwrap()
}

fn width(n: i64) -> Width {
    if n < 0 {
        Width::Unlimited
    } else {
        Width::Columns(n as usize)
    }
}

fn options(opt: &Value) -> FoldOptions {
    let mut o = FoldOptions::new(Width::Unlimited);
    for (key, v) in opt.as_object().unwrap() {
        let int = || v.as_u64().unwrap() as usize;
        match key.as_str() {
            "width" => o.width = width(v.as_i64().unwrap()),
            "padding" => o.padding = true,
            "trim" => o.trim = true,
            "expand" => o.expand = true,
            "splitwide" => o.splitwide = true,
            "margin" => o.margin = int(),
            "runin" => o.runin = int(),
            "runout" => o.runout = int(),
            "tabstop" => o.tabstop = int(),
            "linebreak" => {
                o.linebreak = Linebreak {
                    runin: int() & 1 != 0,
                    runout: int() & 2 != 0,
                };
            }
            "padchar" => o.padchar = ch(v),
            "tabhead" => o.tabhead = ch(v),
            "tabspace" => o.tabspace = ch(v),
            "lefthalf" => o.lefthalf = ch(v),
            "righthalf" => o.righthalf = ch(v),
            "prefix" => o.prefix = v.as_str().unwrap().into(),
            "ambiguous" => o.ambiguous = Ambiguous::Wide,
            "boundary" => {
                o.boundary = if v == "word" {
                    Boundary::Word
                } else {
                    Boundary::Space
                };
            }
            "discard" => {
                let has = |s: &str| v.as_array().unwrap().iter().any(|x| x == s);
                o.discard = Discard {
                    el: has("EL"),
                    osc: has("OSC"),
                    control: has("CONTROL"),
                };
            }
            _ => panic!("unknown option {key}"),
        }
    }
    o
}

fn text(r: &Value) -> &str {
    r["in"].as_str().unwrap()
}

/// Run all and show some of the failures.  An error is None.
fn check(records: Vec<Value>, run: impl Fn(&Value) -> Option<Value>) {
    let mut failed = 0;
    for r in &records {
        let want = if r["err"] == true {
            None
        } else {
            Some(r["out"].clone())
        };
        let got = run(r);
        if got != want {
            failed += 1;
            if failed <= 10 {
                eprintln!(
                    "{} {} {}\n  in   {:?}\n  want {want:?}\n  got  {got:?}",
                    r["id"],
                    r["op"],
                    r["opt"],
                    text(r)
                );
            }
        }
    }
    assert_eq!(failed, 0, "{failed} of {} do not match", records.len());
    eprintln!("{} records match", records.len());
}

fn fold(r: &Value) -> Option<Value> {
    let f = Folder::new(options(&r["opt"])).ok()?.fold(text(r));
    Some(json!([f.text, f.rest, f.width]))
}

#[test]
fn conformance_fold_basic() {
    let mut v = records("fold");
    let later = ["boundary", "linebreak", "trim"];
    v.retain(|r| later.iter().all(|k| r["opt"].get(k).is_none()));
    check(v, fold);
}

#[test]
fn conformance_width() {
    check(records("width"), |r| {
        let o = options(&r["opt"]);
        Some(json!(display_width(
            text(r),
            o.ambiguous,
            o.expand.then_some(o.tabstop)
        )))
    });
}

#[test]
fn conformance_fold() {
    check(records("fold"), fold);
}

#[test]
fn conformance_chops() {
    check(records("chops"), |r| {
        let folder = Folder::new(options(&r["opt"])).ok()?;
        let mut chops = folder.chops(text(r));
        let lines: Result<Vec<Line>, FoldError> = match r["widths"].as_array() {
            None => chops.collect(),
            Some(list) => list
                .iter()
                .map_while(|n| chops.next_with(width(n.as_i64().unwrap())))
                .collect(),
        };
        let lines = lines.ok()?;
        let text: Vec<_> = lines.iter().map(|l| &l.text).collect();
        let width: Vec<_> = lines.iter().map(|l| l.width).collect();
        Some(json!([text, width]))
    });
}

#[test]
fn conformance_substr() {
    check(records("substr"), |r| {
        let o = options(&r["opt"]);
        let offset = r["offset"].as_i64().unwrap() as isize;
        // a negative length is for all of the rest
        let length = r["length"].as_i64().and_then(|n| usize::try_from(n).ok());
        let out = match r["replacement"].as_str() {
            None => substr(text(r), offset, length, &o),
            Some(s) => replace_substr(text(r), offset, length, s, &o),
        };
        Some(json!(out.ok()?))
    });
}

#[test]
fn conformance_unfold() {
    let mut v = records("unfold");
    let all = v.len();
    // other regexes are not supported
    v.retain(|r| matches!(r["opt"]["newline"].as_str(), None | Some("\\R" | "\r")));
    eprintln!("{} records with other newlines are skipped", all - v.len());
    check(v, |r| {
        let mut o = UnfoldOptions::default();
        if r["opt"]["newline"] == "\r" {
            o.line_end = LineEnd::CarriageReturn;
        }
        if let Some(s) = r["opt"]["interscript"].as_str() {
            o.interscript = s.into();
        }
        Some(json!(unfold(text(r), &o)))
    });
}
