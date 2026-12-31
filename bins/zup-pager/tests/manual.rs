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

/// The commands of zup in the examples (```sh) of the README, but
/// those of the chapter Install, and those with a pipe
fn examples_of(text: &str) -> Vec<String> {
    let (mut found, mut chapter, mut sh) = (vec![], String::new(), false);
    for l in text.lines() {
        if l.starts_with("```") {
            sh = l == "```sh";
        } else if sh {
            let command = l.split(" #").next().unwrap_or_default().trim();
            if command.starts_with("zup ")
                && !command.contains(['|', '$'])
                && chapter != "## Install"
            {
                found.push(command.to_string());
            }
        } else if l.starts_with("## ") {
            chapter = l.to_string();
        }
    }
    found
}

#[test]
fn examples_of_the_readme() {
    let examples = examples_of(&read("README.md"));
    assert!(examples.len() >= 4, "{examples:?}");
    for e in examples {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_zup"))
            .arg("-n")
            .args(e.split_whitespace().skip(1))
            .env("GETOPTEX_NO_USER_SETTINGS", "1")
            .env("ANSITEXT_NO_TTY", "1")
            .env_remove("ZUP_OPTS")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("zup runs");
        assert!(
            out.status.success(),
            "{e}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The lines of code right after a heading of the manual
fn code_after<'a>(text: &'a str, heading: &str) -> Vec<&'a str> {
    let mut code: Vec<_> = text
        .lines()
        .skip_while(|l| *l != heading)
        .skip(2)
        .take_while(|l| l.is_empty() || l.starts_with("    "))
        .map(|l| l.strip_prefix("    ").unwrap_or(l))
        .collect();
    while code.last().is_some_and(|l| l.is_empty()) {
        code.pop();
    }
    code
}

#[test]
fn lists_of_the_manual() {
    // each division of the options has its lines of the usage first
    let (usage, manual) = (read("bins/zup-pager/src/usage.txt"), read("docs/zup.1.md"));
    let mut divisions: Vec<(String, Vec<&str>)> = vec![];
    for l in usage.lines() {
        if let Some(name) = l.strip_suffix(':').filter(|l| !l.starts_with(' ')) {
            divisions.push((format!("## {name}"), vec![]));
        } else if let (Some(o), Some(d)) = (l.strip_prefix("    "), divisions.last_mut()) {
            d.1.push(o);
        }
    }
    assert_eq!(divisions.len(), 5, "{divisions:?}");
    for (heading, lines) in &divisions {
        assert_eq!(&code_after(&manual, heading), lines, "{heading}");
    }
    let of_manual: Vec<_> = manual
        .lines()
        .skip_while(|l| *l != "# OPTIONS")
        .skip(1)
        .take_while(|l| !l.starts_with("# "))
        .filter(|l| l.starts_with("## "))
        .collect();
    assert_eq!(
        of_manual,
        divisions.iter().map(|d| d.0.as_str()).collect::<Vec<_>>()
    );
    // and the synopsis has some of them
    let some: Vec<_> = manual
        .lines()
        .skip_while(|l| *l != "# SYNOPSIS")
        .take_while(|l| *l != "# DESCRIPTION")
        .filter_map(|l| l.strip_prefix("    "))
        .collect();
    assert!(some.len() >= 5, "{some:?}");
    for l in some {
        assert!(divisions.iter().any(|d| d.1.contains(&l)), "{l}");
    }
}

#[test]
fn version_of_the_manual() {
    let line = format!("\n# VERSION\n\nVersion {}\n", env!("CARGO_PKG_VERSION"));
    assert!(read("docs/zup.1.md").contains(&line), "no {line:?}");
}
