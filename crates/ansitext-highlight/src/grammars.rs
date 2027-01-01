//! The grammars of `grammars/`, which `build.rs` put into the binary

/// A grammar: its name, the names of the grammars which it needs, and
/// its JSON deflated
pub(crate) type Grammar = (&'static str, &'static [&'static str], &'static [u8]);

/// The grammars by the order of their names
pub(crate) static GRAMMARS: &[Grammar] = include!(concat!(env!("OUT_DIR"), "/grammars.rs"));

pub(crate) fn find(name: &str) -> Option<&'static Grammar> {
    let at = GRAMMARS.binary_search_by(|(n, ..)| (*n).cmp(name)).ok()?;
    Some(&GRAMMARS[at])
}

/// The JSON of a grammar
pub(crate) fn json(grammar: &Grammar) -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec(grammar.2).expect("a grammar of this crate")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammars_are_there() {
        assert!(GRAMMARS.is_sorted_by_key(|(n, ..)| *n));
        for g in GRAMMARS {
            assert!(find(g.0).is_some());
            assert!(json(g).starts_with(b"{"), "{}", g.0);
            assert!(g.1.iter().all(|n| find(n).is_some()), "{}", g.0);
        }
        assert!(find("ada").is_none());
    }

    #[test]
    fn needs_follow_the_includes() {
        assert_eq!(find("rust").unwrap().1, [""; 0]);
        assert_eq!(find("cpp").unwrap().1, ["cpp-macro", "regexp"]);
        // html brings css and javascript
        assert!(find("perl").unwrap().1.contains(&"css"));
        assert!(find("vue").unwrap().1.contains(&"vue-directives"));
        assert!(!find("markdown").unwrap().1.contains(&"perl"));
    }
}
