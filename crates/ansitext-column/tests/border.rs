//! Compare with the border styles of App::ansicolumn.

use ansitext_column::{Border, ColumnError, Place};
use serde_json::{Value, json};
use std::path::PathBuf;

/// The records, or none if there is no data and it is not required.
fn records(file: &str) -> Vec<Value> {
    let dir = std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    );
    let file = dir.join("data").join(file);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_none() => {
            eprintln!("skipped: {}: {e}", file.display());
            return vec![];
        }
        Err(e) => panic!("{}: {e}", file.display()),
    };
    text.lines()
        .skip(1)
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect()
}

fn border(r: &Value) -> Option<Border> {
    let b = Border::parse(r["style"].as_str().unwrap()).ok()?;
    Some(match r["inset"].as_array() {
        Some(i) => b.with_inset(
            i[0].as_u64().unwrap() as usize,
            i[1].as_u64().unwrap() as usize,
        ),
        None => b,
    })
}

#[test]
fn border_records() {
    let recs = records("border.jsonl");
    let mut bad = vec![];
    for r in &recs {
        let id = r["id"].as_str().unwrap();
        let Some(b) = border(r) else {
            if r["err"] != true {
                bad.push(format!("{id}: error"));
            }
            continue;
        };
        if r["err"] == true {
            bad.push(format!("{id}: not an error"));
            continue;
        }
        let rows = |p| (0..3).map(|i| b.get(p, i)).collect::<Vec<_>>();
        let get = json!({
            "top": b.get(Place::Top, 0), "bottom": b.get(Place::Bottom, 0),
            "left": rows(Place::Left), "center": rows(Place::Center), "right": rows(Place::Right),
        });
        let (l, r_) = b.inset();
        let geometry = json!({
            "top": b.has_line(Place::Top) as u8, "bottom": b.has_line(Place::Bottom) as u8,
            "left": b.line_width(Place::Left), "center": b.line_width(Place::Center),
            "right": b.line_width(Place::Right), "inset": format!("{l},{r_}"),
        });
        if get != r["get"] {
            bad.push(format!("{id}: get {get} != {}", r["get"]));
        }
        if geometry != r["geometry"] {
            bad.push(format!("{id}: geometry {geometry} != {}", r["geometry"]));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {}:\n{}",
        bad.len(),
        recs.len(),
        bad.join("\n")
    );
}

#[test]
fn width_counts_the_inset() {
    let b = Border::parse("box").unwrap();
    assert_eq!(b.width(Place::Left), 2);
    assert_eq!(b.width(Place::Center), 4);
    assert_eq!(b.width(Place::Right), 2);
    assert_eq!(
        Border::parse("box")
            .unwrap()
            .with_inset(0, 0)
            .width(Place::Center),
        2
    );
}

#[test]
fn errors() {
    assert_eq!(
        Border::parse("nosuch").unwrap_err().to_string(),
        "nosuch: Unknown style."
    );
    assert_eq!(
        Border::parse("box:x").unwrap_err().to_string(),
        "box:x: Unknown border part."
    );
    assert!(ansitext_column::border_styles().contains(&"heavy_box"));
    assert_eq!(ansitext_column::border_styles().len(), 75);
}

// a gap of any size would be made as spaces
#[test]
fn a_huge_gap_is_an_error() {
    for s in ["box:1001", "box:4000000000", "box:99999999999999999999"] {
        assert!(
            matches!(Border::parse(s), Err(ColumnError::GapTooLarge(_))),
            "{s}"
        );
    }
    assert!(Border::parse("box:1000").is_ok());
}
