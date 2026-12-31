//! Compare with the records of ansicolumn.

use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn conformance_dir() -> PathBuf {
    std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    )
}

/// The message without the name of the program and the place in Perl
fn message(stderr: &str) -> String {
    let line = stderr.lines().next().unwrap_or_default();
    let line = line.strip_prefix("atcolumn: ").unwrap_or(line);
    match line.find(" at /") {
        Some(at) => line[..at].to_string(),
        None => line.to_string(),
    }
}

#[test]
fn column_records() {
    let dir = conformance_dir();
    let file = dir.join("data/column.jsonl");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_none() => {
            eprintln!("skipped: {}: {e}", file.display());
            return;
        }
        Err(e) => panic!("{}: {e}", file.display()),
    };
    let known: Vec<String> = std::fs::read_to_string(dir.join("data/column-known.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            l.split('\t')
                .next()
                .filter(|id| !id.is_empty())
                .map(String::from)
        })
        .collect();
    let records: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r.get("id").is_some())
        .collect();
    assert!(!records.is_empty());
    let (mut differ, mut unknown) = (vec![], vec![]);
    for r in &records {
        let strs = |k: &str| {
            r[k].as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_atcolumn"));
        cmd.args(strs("args"))
            .args(strs("files"))
            .current_dir(dir.join("data/column-input"))
            .env("GETOPTEX_NO_USER_SETTINGS", "1")
            .env("ANSITEXT_NO_TTY", "1")
            .env_remove("COLUMNS")
            .env_remove("LINES")
            .env_remove("COLORTERM")
            .env_remove("NO_COLOR")
            .env_remove("TERM_BGCOLOR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // as gen-column.pl removes them
        for (k, _) in std::env::vars().filter(|(k, _)| {
            ["ANSICOLOR", "NUP", "LESS"]
                .iter()
                .any(|p| k.starts_with(p))
        }) {
            cmd.env_remove(k);
        }
        for (k, v) in r["env"].as_object().unwrap() {
            cmd.env(k, v.as_str().unwrap());
        }
        let mut child = cmd.spawn().unwrap();
        // stdin is the name of a file to read
        let input = r["stdin"]
            .as_str()
            .map(|f| std::fs::read(dir.join("data/column-input").join(f)).unwrap())
            .unwrap_or_default();
        let _ = child.stdin.take().unwrap().write_all(&input);
        let output = child.wait_with_output().unwrap();
        let status = output.status.code().map(i64::from);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let want_status = r["status"].as_i64();
        let same = status == want_status
            && if want_status == Some(0) {
                stdout == r["out"].as_str().unwrap()
            } else {
                message(&stderr) == message(r["stderr"].as_str().unwrap_or_default())
            };
        if same {
            continue;
        }
        let id = r["id"].as_str().unwrap().to_string();
        if !known.contains(&id) {
            eprintln!(
                "{id} {:?}\n  want {want_status:?} {:?}\n  got  {status:?} {:?}",
                r["args"],
                message(r["stderr"].as_str().unwrap_or_default()),
                message(&stderr)
            );
            unknown.push(id.clone());
        }
        differ.push(id);
    }
    eprintln!(
        "{} records, {} differ (known: {})",
        records.len(),
        differ.len(),
        differ.len() - unknown.len()
    );
    assert!(unknown.is_empty(), "not known: {unknown:?}");
}
