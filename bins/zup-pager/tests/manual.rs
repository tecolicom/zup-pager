//! The documents for the users agree with the command.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The top of the repository
fn top() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(name: &str) -> String {
    let path = top().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The name of an option as it is written: `--[no-]x=#` is `--x`
fn name(word: &str) -> Option<String> {
    let w = word.replace("[no-]", "");
    let dashes = w.bytes().take_while(|b| *b == b'-').count();
    if !(1..=2).contains(&dashes) {
        return None;
    }
    let body: String = w[dashes..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    (!body.is_empty()).then(|| format!("{}{body}", &w[..dashes]))
}

/// The options of the usage: the words at the head of a line
fn options_of_the_usage() -> BTreeSet<String> {
    read("bins/zup-pager/src/usage.txt")
        .lines()
        .filter(|l| l.starts_with("    "))
        .flat_map(|l| {
            l.split_whitespace()
                .filter(|w| *w != "..")
                .map_while(name)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The options of the manual: those in bold at the head of a line in
/// the chapter OPTIONS
fn options_of_the_chapter() -> BTreeSet<String> {
    let text = read("docs/zup.1.md");
    text.lines()
        .skip_while(|l| *l != "# OPTIONS")
        .skip(1)
        .take_while(|l| !l.starts_with("# "))
        .filter(|l| l.starts_with("**-"))
        .flat_map(|l| {
            l.split("**")
                .skip(1)
                .step_by(2)
                .filter_map(name)
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn options_of_the_manual() {
    let (usage, manual) = (options_of_the_usage(), options_of_the_chapter());
    assert!(usage.contains("--pane-width"), "{usage:?}");
    let missing: Vec<_> = usage.difference(&manual).collect();
    let unknown: Vec<_> = manual.difference(&usage).collect();
    assert!(
        missing.is_empty() && unknown.is_empty(),
        "not in the manual: {missing:?}\nnot in the usage: {unknown:?}"
    );
}
