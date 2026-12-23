//! Compare with the results of Term::ANSIColor::Concise.

use ansi_color::*;
use serde_json::Value;
use std::path::PathBuf;

/// The records, or none if there is no data and it is not required.
fn records(op: &str) -> Vec<Value> {
    let dir = std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    );
    let file = dir.join("data/color.jsonl");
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

fn config(opt: &Value) -> Config {
    let on = |k: &str| opt[k].as_u64().unwrap() != 0;
    Config {
        rgb24: on("rgb24"),
        linear_256: on("linear_256"),
        linear_gray: on("linear_gray"),
        no_reset_el: on("no_reset_el"),
        split_ansi: on("split_ansi"),
        cumulative: !on("no_cumulative"),
        no_color: on("no_color"),
    }
}

/// The specs the implementation does not handle yet.
fn not_yet(spec: &str) -> bool {
    spec.contains(['<', '#', '('])
        || spec
            .as_bytes()
            .windows(6)
            .any(|w| w.iter().all(u8::is_ascii_hexdigit))
}

#[test]
fn code_exact() {
    let (mut n, mut skipped, mut fail) = (0, 0, vec![]);
    for r in records("code") {
        let spec = r["spec"].as_str().unwrap();
        if r["class"] != "exact" || not_yet(spec) {
            skipped += 1;
            continue;
        }
        n += 1;
        let got = ansi_code(spec, &config(&r["opt"]));
        let ok = if r["err"] == true {
            got.is_err()
        } else {
            got.as_deref() == Ok(r["out"].as_str().unwrap())
        };
        if !ok {
            fail.push(format!("{}: {spec:?}: {got:?} != {}", r["id"], r["out"]));
        }
    }
    eprintln!("code_exact: {n} compared, {skipped} skipped");
    assert!(
        fail.is_empty(),
        "{} failed:\n{}",
        fail.len(),
        fail[..fail.len().min(30)].join("\n")
    );
}
