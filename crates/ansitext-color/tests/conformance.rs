//! Compare with the results of Term::ANSIColor::Concise.

use ansitext_color::*;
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
fn not_yet(_spec: &str) -> bool {
    false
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

/// An item of the sequences, for the comparison by nearness.
#[derive(Debug, PartialEq)]
enum Tok {
    Raw(String),
    /// The target (38, 48 or 58) and the number of the 256 colors.
    C256(String, i64),
    /// The target and the components of a 24-bit color.
    C24(String, [i64; 3]),
}

/// The value of a number, which may be written as a fraction by Perl.
fn num(s: &str) -> Option<i64> {
    s.parse::<f64>().ok().map(|f| f as i64)
}

fn toks(s: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(i) = rest.find("\x1b[") {
        if i > 0 {
            out.push(Tok::Raw(rest[..i].into()));
        }
        let body = &rest[i + 2..];
        let end = body
            .find(|c: char| c.is_ascii_alphabetic() || c == '@')
            .unwrap_or(body.len());
        let (params, fin) = (&body[..end], body.get(end..end + 1).unwrap_or(""));
        out.push(Tok::Raw(format!("CSI {fin}")));
        if fin == "m" {
            let p: Vec<&str> = params.split(';').collect();
            let mut k = 0;
            while k < p.len() {
                let colon: Vec<&str> = p[k].split(':').collect();
                match (p[k], p.get(k + 1).copied()) {
                    ("38" | "48", Some("5")) if k + 2 < p.len() => {
                        out.push(Tok::C256(p[k].into(), num(p[k + 2]).unwrap_or(-1)));
                        k += 3;
                    }
                    ("38" | "48", Some("2")) if k + 4 < p.len() => {
                        let c =
                            [num(p[k + 2]), num(p[k + 3]), num(p[k + 4])].map(|x| x.unwrap_or(-1));
                        out.push(Tok::C24(p[k].into(), c));
                        k += 5;
                    }
                    _ if colon.len() == 3 && colon[1] == "5" => {
                        out.push(Tok::C256(colon[0].into(), num(colon[2]).unwrap_or(-1)));
                        k += 1;
                    }
                    _ if colon.len() == 6 && colon[1] == "2" => {
                        let c =
                            [num(colon[3]), num(colon[4]), num(colon[5])].map(|x| x.unwrap_or(-1));
                        out.push(Tok::C24(colon[0].into(), c));
                        k += 1;
                    }
                    _ => {
                        out.push(Tok::Raw(p[k].into()));
                        k += 1;
                    }
                }
            }
        } else {
            out.push(Tok::Raw(params.into()));
        }
        rest = body.get(end + 1..).unwrap_or("");
    }
    if !rest.is_empty() {
        out.push(Tok::Raw(rest.into()));
    }
    out
}

/// The coordinates of a number of the 256 colors: the cube, or the gray.
fn coord(n: i64) -> (u8, [i64; 3]) {
    match n {
        16..=231 => (1, [(n - 16) / 36, (n - 16) / 6 % 6, (n - 16) % 6]),
        232..=255 => (2, [n - 232, 0, 0]),
        _ => (0, [n, 0, 0]),
    }
}

/// The largest difference of the colors, or None if the items differ
/// otherwise.  A difference of the 256 colors is counted in the cube or
/// the gray levels.
fn diff(a: &[Tok], b: &[Tok]) -> Option<(i64, i64)> {
    if a.len() != b.len() {
        return None;
    }
    let (mut d24, mut d256) = (0, 0);
    for (x, y) in a.iter().zip(b) {
        match (x, y) {
            (Tok::C24(p, c), Tok::C24(q, e)) if p == q => {
                d24 = (0..3).map(|i| (c[i] - e[i]).abs()).fold(d24, i64::max);
            }
            (Tok::C256(p, m), Tok::C256(q, n)) if p == q => {
                let ((s, c), (t, e)) = (coord(*m), coord(*n));
                if s != t || (s == 0 && m != n) {
                    return None;
                }
                d256 = (0..3).map(|i| (c[i] - e[i]).abs()).fold(d256, i64::max);
            }
            _ if x == y => {}
            _ => return None,
        }
    }
    Some((d24, d256))
}

/// Compare the approx records of `op` with what `f` gives.
fn approx(
    op: &str,
    f: impl Fn(&Value) -> Result<Vec<Tok>, SpecError>,
    want: impl Fn(&Value) -> Vec<Tok>,
) {
    let (mut n, mut fail, mut max24, mut max256) = (0, vec![], 0, 0);
    let mut over = 0;
    for r in records(op) {
        if r["class"] != "approx" {
            continue;
        }
        n += 1;
        let spec = r["spec"].as_str().unwrap();
        let got = f(&r);
        match (got, r["err"] == true) {
            (Err(_), true) => {}
            (Ok(g), false) => match diff(&g, &want(&r)) {
                Some((d24, d256)) => {
                    max24 = max24.max(d24);
                    max256 = max256.max(d256);
                    if d24 > 3 || d256 > 1 {
                        over += 1;
                        fail.push(format!("{}: {spec:?}: {g:?} != {}", r["id"], r["out"]));
                    }
                }
                None => fail.push(format!("{}: {spec:?}: {g:?} != {}", r["id"], r["out"])),
            },
            (g, _) => fail.push(format!("{}: {spec:?}: {g:?} != {}", r["id"], r["out"])),
        }
    }
    eprintln!(
        "{op} approx: {n} compared, {} failed ({over} out of the bounds), max difference 24-bit {max24}, 256 {max256}",
        fail.len()
    );
    assert!(
        fail.is_empty(),
        "{} failed:\n{}",
        fail.len(),
        fail[..fail.len().min(30)].join("\n")
    );
}

#[test]
fn code_approx() {
    approx(
        "code",
        |r| ansi_code(r["spec"].as_str().unwrap(), &config(&r["opt"])).map(|s| toks(&s)),
        |r| toks(r["out"].as_str().unwrap()),
    );
}

#[test]
fn object_approx() {
    let rgb = |c: [i64; 3]| vec![Tok::C24("38".into(), c)];
    approx(
        "object",
        |r| color_object(r["spec"].as_str().unwrap()).map(|c| rgb([c.0, c.1, c.2].map(i64::from))),
        |r| {
            let v: Vec<i64> = r["out"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect();
            rgb([v[0], v[1], v[2]])
        },
    );
}

/// Compare the records of `op`: exact ones byte by byte, approx ones
/// by `toks` and `diff`.
fn compare(
    op: &str,
    f: impl Fn(&Value) -> Result<Vec<String>, SpecError>,
    want: impl Fn(&Value) -> Vec<String>,
) {
    let (mut n, mut fail) = (0, vec![]);
    for r in records(op) {
        n += 1;
        let spec = r["spec"].as_str().unwrap();
        let ok = match (f(&r), r["err"] == true) {
            (Err(_), true) => true,
            (Ok(g), false) => {
                let w = want(&r);
                if r["class"] == "exact" {
                    g == w
                } else {
                    g.iter().zip(&w).all(|(a, b)| matches!(diff(&toks(a), &toks(b)), Some((d24, d256)) if d24 <= 3 && d256 <= 1))
                }
            }
            _ => false,
        };
        if !ok {
            fail.push(format!(
                "{}: {spec:?} {:?}: {:?} != {}",
                r["id"],
                r["text"],
                f(&r),
                r["out"]
            ));
        }
    }
    eprintln!("{op}: {n} compared, {} failed", fail.len());
    assert!(
        fail.is_empty(),
        "{} failed:\n{}",
        fail.len(),
        fail[..fail.len().min(30)].join("\n")
    );
}

#[test]
fn pair_all() {
    compare(
        "pair",
        |r| {
            let p = ansi_pair(r["spec"].as_str().unwrap(), &config(&r["opt"]))?;
            Ok(vec![p.start, p.end, (p.el as u8).to_string()])
        },
        |r| {
            let o = &r["out"];
            vec![
                o["start"].as_str().unwrap().into(),
                o["end"].as_str().unwrap().into(),
                o["el"].to_string(),
            ]
        },
    );
}

#[test]
fn apply_all() {
    compare(
        "apply",
        |r| {
            ansitext_color(
                r["spec"].as_str().unwrap(),
                r["text"].as_str().unwrap(),
                &config(&r["opt"]),
            )
            .map(|s| vec![s])
        },
        |r| vec![r["out"].as_str().unwrap().into()],
    );
}
