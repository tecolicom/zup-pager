//! Deflates the grammars, and makes the table of them: the name, the
//! names of the grammars which it needs, and the data.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;
use std::{env, fs};

use serde_json::Value;

/// What a grammar needs, when it is not what it includes.  The code in
/// the fences of Markdown is colored apart from it, by the language of
/// each, so it needs no languages but those outside of them.
const NEEDS: &[(&str, &[&str])] = &[("markdown", &["html", "html-derivative", "yaml"])];

/// The grammars which are put into another one
const INJECTIONS: &[(&str, &[&str])] = &[(
    "vue",
    &[
        "vue-directives",
        "vue-interpolations",
        "vue-sfc-style-variable-injection",
    ],
)];

/// The scopes of the other grammars in the patterns
fn includes(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(s)) = map.get("include")
                && !s.starts_with(['#', '$'])
            {
                found.insert(s.split('#').next().unwrap().to_string());
            }
            map.values().for_each(|v| includes(v, found));
        }
        Value::Array(list) => list.iter().for_each(|v| includes(v, found)),
        _ => {}
    }
}

fn of<'a>(table: &[(&str, &'a [&'a str])], name: &str) -> Option<&'a [&'a str]> {
    table.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=grammars");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut grammars: BTreeMap<String, Value> = BTreeMap::new();
    for entry in fs::read_dir("grammars").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            let value = serde_json::from_slice(&fs::read(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            grammars.insert(name, value);
        }
    }
    let scopes: BTreeMap<&str, &str> = grammars
        .iter()
        .map(|(n, g)| (g["scopeName"].as_str().unwrap(), n.as_str()))
        .collect();
    let direct: BTreeMap<&str, Vec<&str>> = grammars
        .iter()
        .map(|(name, g)| {
            let mut needs: Vec<&str> = match of(NEEDS, name) {
                Some(list) => list.to_vec(),
                None => {
                    let mut found = BTreeSet::new();
                    includes(g, &mut found);
                    found
                        .iter()
                        .filter_map(|s| scopes.get(s.as_str()).copied())
                        .collect()
                }
            };
            needs.extend(of(INJECTIONS, name).unwrap_or(&[]));
            (name.as_str(), needs)
        })
        .collect();
    let mut table = String::from("&[\n");
    for (name, g) in &grammars {
        let mut needs = BTreeSet::new();
        let mut todo = direct[name.as_str()].clone();
        while let Some(n) = todo.pop() {
            if n != name && needs.insert(n) {
                todo.extend(&direct[n]);
            }
        }
        let needs: Vec<&str> = needs.into_iter().collect();
        let data = miniz_oxide::deflate::compress_to_vec(&serde_json::to_vec(g).unwrap(), 9);
        let file = out.join(format!("{name}.deflate"));
        fs::write(&file, data).unwrap();
        writeln!(table, "({name:?}, &{needs:?}, include_bytes!({file:?})),").unwrap();
    }
    table.push_str("]\n");
    fs::write(out.join("grammars.rs"), table).unwrap();
}
