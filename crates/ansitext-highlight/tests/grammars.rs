//! The grammars in this crate: each has a permissive license on record.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

const ALLOWED: &[&str] = &[
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    // "Permission to copy, use, modify, sell and distribute this
    // software is granted", of the bundles of TextMate
    "TextMate",
];

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("grammars")
}

fn names() -> BTreeSet<String> {
    fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect()
}

/// The name, the license, the source and the hash of each
fn sources() -> Vec<[String; 4]> {
    fs::read_to_string(dir().join("SOURCES.tsv"))
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<String> = l.split('\t').map(str::to_string).collect();
            f.try_into().unwrap()
        })
        .collect()
}

#[test]
fn every_grammar_has_a_license() {
    let recorded: BTreeSet<String> = sources().into_iter().map(|[n, ..]| n).collect();
    assert_eq!(names(), recorded);
    assert!(recorded.len() > 80);
    let texts = fs::read_to_string(dir().join("LICENSES.txt")).unwrap();
    for [name, license, url, _] in sources() {
        assert!(ALLOWED.contains(&license.as_str()), "{name}: {license}");
        assert!(url.starts_with("https://"), "{name}: {url}");
        let head = format!("{name} ({license})");
        assert!(texts.lines().any(|l| l == head), "{head}");
    }
}

#[test]
fn no_copyleft() {
    let names = names();
    for n in [
        "ada",
        "ahk2",
        "bird2",
        "gnuplot",
        "hcl",
        "nginx",
        "org",
        "racket",
        "terraform",
    ] {
        assert!(!names.contains(n), "{n}");
    }
    let texts = fs::read_to_string(dir().join("LICENSES.txt")).unwrap();
    for t in ["GNU GENERAL PUBLIC", "GNU LESSER", "Mozilla Public License"] {
        assert!(!texts.contains(t), "{t}");
    }
}

/// They are what `update-grammars.pl` made, which makes the record too
#[test]
fn hashes() {
    for [name, _, _, hash] in sources() {
        let data = fs::read(dir().join(format!("{name}.json"))).unwrap();
        let sum: String = Sha256::digest(&data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sum, hash, "{name}");
    }
}
