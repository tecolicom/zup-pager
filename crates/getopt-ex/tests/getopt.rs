//! Tests of the reading of the options.

use getopt_ex::getopt::{Item, Kind, Spec, parse};

const SPECS: &[Spec] = &[
    Spec {
        name: "highlight",
        aliases: &["hi"],
        kind: Kind::Attached,
    },
    Spec {
        name: "debug",
        aliases: &["d"],
        kind: Kind::Incr,
    },
];

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn attached_value() {
    let opt = |value: Option<&str>| Item::Opt {
        name: "highlight",
        value: value.map(String::from),
        negated: false,
    };
    assert_eq!(
        parse(SPECS, &v(&["--hi", "f"]), true).unwrap(),
        [opt(None), Item::Arg("f".into())]
    );
    assert_eq!(
        parse(SPECS, &v(&["--hi=sky", "f"]), true).unwrap(),
        [opt(Some("sky")), Item::Arg("f".into())]
    );
    assert_eq!(parse(SPECS, &v(&["-dd"]), true).unwrap().len(), 2);
}
