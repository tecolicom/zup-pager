//! Compare with the output of the Perl version, byte by byte.

use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[test]
fn conformance_cli() {
    let dir = std::env::var_os("ANSI_CONFORMANCE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../conformance"),
        PathBuf::from,
    );
    let file = dir.join("data/cli.jsonl");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if std::env::var_os("ANSI_CONFORMANCE_REQUIRED").is_none() => {
            eprintln!("skipped: {}: {e}", file.display());
            return;
        }
        Err(e) => panic!("{}: {e}", file.display()),
    };
    let records: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|r| r["op"] == "cli")
        .collect();
    assert!(!records.is_empty());

    let mut failed = 0;
    for r in &records {
        let args = r["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap());
        let mut child = Command::new(env!("CARGO_BIN_EXE_ansifold"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(r["in"].as_str().unwrap().as_bytes());
        let output = child.wait_with_output().unwrap();
        let status = output.status.code().map(i64::from);
        let stdout = String::from_utf8(output.stdout).unwrap();
        let want = &r["out"];
        if status != want["status"].as_i64() || want["stdout"].as_str().is_some_and(|s| s != stdout)
        {
            failed += 1;
            eprintln!(
                "{} {}\n  in   {:?}\n  want {} {:?}\n  got  {status:?} {stdout:?}\n  {}",
                r["id"],
                r["args"],
                r["in"].as_str().unwrap(),
                want["status"],
                want["stdout"].as_str().unwrap_or_default(),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
    assert_eq!(failed, 0, "{failed} of {} do not match", records.len());
    eprintln!("{} records match", records.len());
}
