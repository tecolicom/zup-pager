//! Options read as Getopt::Long reads them with `bundling`,
//! `no_auto_abbrev` and `no_ignore_case`.

use crate::CliError;

/// What an option takes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// No value
    Flag,
    /// No value, and `--no-NAME` or `--noNAME` (`!`)
    Negatable,
    /// A value (`=s`)
    Required,
    /// An integer (`=i`)
    RequiredInt,
    /// A value which can be left out (`:s`)
    Optional,
    /// An integer which can be left out (`:i`)
    OptionalInt,
    /// A value given only with `=` (`?` of getoptlong.sh)
    Attached,
    /// `KEY=VALUE` (`=s%`)
    Hash,
    /// A value, more than once (`=s@`)
    List,
    /// Counted (`+`)
    Incr,
}

/// An option: its name, which Getopt::EX::Hashed also gives with `-` for
/// `_`, and its other names
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub kind: Kind,
}

/// An option with its value, or an argument which is not an option
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Opt {
        name: &'static str,
        value: Option<String>,
        negated: bool,
    },
    Arg(String),
}

fn usage(message: String) -> CliError {
    CliError { message, status: 2 }
}

fn names(spec: &Spec) -> impl Iterator<Item = String> + '_ {
    std::iter::once(spec.name.to_string())
        .chain(spec.name.contains('_').then(|| spec.name.replace('_', "-")))
        .chain(spec.aliases.iter().map(|a| a.to_string()))
}

fn is_int(s: &str) -> bool {
    let s = s.strip_prefix(['-', '+']).unwrap_or(s);
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Find a long option: the spec, and whether it is negated
fn find_long<'a>(specs: &'a [Spec], name: &str) -> Option<(&'a Spec, bool)> {
    if let Some(s) = specs.iter().find(|s| names(s).any(|n| n == name)) {
        return Some((s, false));
    }
    let base = name
        .strip_prefix("no-")
        .or_else(|| name.strip_prefix("no"))?;
    specs
        .iter()
        .find(|s| s.kind == Kind::Negatable && names(s).any(|n| n == base))
        .map(|s| (s, true))
}

fn find_short(specs: &[Spec], c: char) -> Option<&Spec> {
    let mut buf = [0; 4];
    let c = &*c.encode_utf8(&mut buf);
    specs.iter().find(|s| names(s).any(|n| n == c))
}

/// Whether the next argument is taken for a value which can be left out
fn takes_next(kind: Kind, next: Option<&String>) -> bool {
    match (kind, next) {
        (Kind::OptionalInt, Some(n)) => is_int(n),
        (Kind::Optional, Some(n)) => !n.starts_with('-') || n == "-",
        _ => false,
    }
}

fn check(spec: &Spec, value: &str, shown: &str) -> Result<(), CliError> {
    if matches!(spec.kind, Kind::RequiredInt | Kind::OptionalInt) && !is_int(value) {
        return Err(usage(format!(
            "Value \"{value}\" invalid for option {shown} (number expected)"
        )));
    }
    Ok(())
}

/// Read the arguments.  With `permute`, options may follow the other
/// arguments; without it, the first of them ends the options.
pub fn parse(specs: &[Spec], argv: &[String], permute: bool) -> Result<Vec<Item>, CliError> {
    let mut out = vec![];
    let mut i = 0;
    let opt = |spec: &Spec, value: Option<String>, negated| Item::Opt {
        name: spec.name,
        value,
        negated,
    };
    while i < argv.len() {
        let a = &argv[i];
        i += 1;
        if a == "--" {
            out.extend(argv[i..].iter().cloned().map(Item::Arg));
            break;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let (spec, negated) =
                find_long(specs, name).ok_or_else(|| usage(format!("Unknown option: {name}")))?;
            let value = match spec.kind {
                Kind::Flag | Kind::Negatable | Kind::Incr => {
                    if value.is_some() {
                        return Err(usage(format!("Option {name} does not take an argument")));
                    }
                    None
                }
                Kind::Required | Kind::RequiredInt | Kind::Hash | Kind::List => match value {
                    Some(v) => Some(v),
                    None if i < argv.len() => {
                        i += 1;
                        Some(argv[i - 1].clone())
                    }
                    None => return Err(usage(format!("Option {name} requires an argument"))),
                },
                Kind::Attached => value,
                Kind::Optional | Kind::OptionalInt => match value {
                    Some(v) => Some(v),
                    None if takes_next(spec.kind, argv.get(i)) => {
                        i += 1;
                        Some(argv[i - 1].clone())
                    }
                    None => None,
                },
            };
            if let Some(v) = &value {
                check(spec, v, name)?;
            }
            out.push(opt(spec, value, negated));
            continue;
        }
        if a.len() > 1 && a.starts_with('-') {
            let bundle = &a[1..];
            for (at, c) in bundle.char_indices() {
                let spec =
                    find_short(specs, c).ok_or_else(|| usage(format!("Unknown option: {c}")))?;
                let rest = &bundle[at + c.len_utf8()..];
                match spec.kind {
                    Kind::Flag | Kind::Negatable | Kind::Incr => out.push(opt(spec, None, false)),
                    Kind::Attached => out.push(opt(spec, None, false)),
                    Kind::Required | Kind::RequiredInt | Kind::Hash | Kind::List => {
                        let value = if !rest.is_empty() {
                            rest.to_string()
                        } else if i < argv.len() {
                            i += 1;
                            argv[i - 1].clone()
                        } else {
                            return Err(usage(format!("Option {c} requires an argument")));
                        };
                        check(spec, &value, &c.to_string())?;
                        out.push(opt(spec, Some(value), false));
                        break;
                    }
                    Kind::Optional | Kind::OptionalInt => {
                        if !rest.is_empty() {
                            if spec.kind == Kind::Optional || is_int(rest) {
                                out.push(opt(spec, Some(rest.to_string()), false));
                                break;
                            }
                            out.push(opt(spec, None, false));
                            continue;
                        }
                        let value = takes_next(spec.kind, argv.get(i)).then(|| {
                            i += 1;
                            argv[i - 1].clone()
                        });
                        out.push(opt(spec, value, false));
                    }
                }
            }
            continue;
        }
        out.push(Item::Arg(a.clone()));
        if !permute {
            out.extend(argv[i..].iter().cloned().map(Item::Arg));
            break;
        }
    }
    Ok(out)
}
