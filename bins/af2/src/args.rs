//! Command line options, as Getopt::Long reads them with bundling.

use crate::widths::{Widths, colrm, cut, parse_widths};
use ansi_text::{Ambiguous, Boundary, FoldOptions, Folder, Linebreak, Width};

/// What is repeated at the head of the later lines, of the string matched
/// by --autoindent.  The rest becomes spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    All,
    Group,
    Named,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// The width in it is that of `widths` when it is single.
    pub fold: FoldOptions,
    pub widths: Widths,
    pub autoindent: Option<String>,
    pub keepindent: Option<Keep>,
    pub indentchar: String,
    /// The number of newlines added after each line
    pub paragraph: usize,
    pub refill: bool,
    pub crmode: bool,
    pub separate: String,
    pub files: Vec<String>,
}

#[derive(Debug)]
pub enum Action {
    Run(Box<Config>),
    Help,
    Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    None,
    /// `--name` and `--no-name`
    Negatable,
    Required,
    /// The next argument is taken unless it looks like an option.
    Optional,
    /// The next argument is taken only when it is a number.
    OptionalNumber,
}

const OPTIONS: &[(&str, Option<char>, Value)] = &[
    ("width", Some('w'), Value::Required),
    ("boundary", None, Value::Required),
    ("padding", None, Value::Optional),
    ("padchar", None, Value::Required),
    ("trim", None, Value::Negatable),
    ("prefix", None, Value::Required),
    ("autoindent", None, Value::Required),
    ("keepindent", None, Value::Optional),
    ("no-keepindent", None, Value::None),
    ("indentchar", None, Value::Required),
    ("ambiguous", None, Value::Required),
    ("paragraph", Some('p'), Value::None),
    ("refill", Some('r'), Value::None),
    ("separate", None, Value::Required),
    ("linebreak", None, Value::Required),
    ("lb", None, Value::Required),
    ("runin", None, Value::Required),
    ("runout", None, Value::Required),
    ("runlen", None, Value::Required),
    ("margin", None, Value::Required),
    ("nonewline", Some('n'), Value::None),
    ("splitwide", None, Value::Optional),
    ("lefthalf", None, Value::Required),
    ("righthalf", None, Value::Required),
    ("smart", Some('s'), Value::Negatable),
    ("crmode", None, Value::Negatable),
    ("expand", Some('x'), Value::OptionalNumber),
    ("tabstop", None, Value::Required),
    ("tabhead", None, Value::Required),
    ("tabspace", None, Value::Required),
    ("tabstyle", None, Value::Required),
    ("discard", None, Value::Required),
    ("colrm", None, Value::None),
    ("cut", Some('c'), Value::Required),
    ("help", Some('h'), Value::None),
    ("version", Some('v'), Value::None),
];

/// Find an option by the name, which can be abbreviated.  Returns the
/// name, the kind of the value, and false for `--no-name`.
fn find_long(name: &str) -> Result<(&'static str, Value, bool), String> {
    let name = name.to_lowercase().replace('_', "-");
    let mut found = vec![];
    for &(long, _, value) in OPTIONS {
        let mut spelling = vec![(long.to_string(), true)];
        if value == Value::Negatable {
            spelling.push((format!("no-{long}"), false));
            spelling.push((format!("no{long}"), false));
        }
        for (s, on) in spelling {
            if s == name {
                return Ok((long, value, on));
            }
            if !name.is_empty() && s.starts_with(&name) && !found.contains(&(long, value, on)) {
                found.push((long, value, on));
            }
        }
    }
    match found[..] {
        [one] => Ok(one),
        [] => Err(format!("unknown option: --{name}")),
        _ => Err(format!("option --{name} is ambiguous")),
    }
}

fn is_number(s: &str) -> bool {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// The options in order, before their relations are considered
struct Parser {
    config: Config,
    width: Vec<String>,
    expand: i64,
    tabstyle: Option<String>,
    tabhead: Option<char>,
    tabspace: Option<char>,
    splitwide: Option<String>,
    keepindent: Option<String>,
    colrm: bool,
    cut: Option<String>,
}

pub fn parse(args: Vec<String>, terminal: impl Fn() -> usize) -> Result<Action, String> {
    let mut fold = FoldOptions::new(Width::Unlimited);
    (fold.runin, fold.runout) = (4, 4);
    (fold.lefthalf, fold.righthalf) = ('\u{25d6}', '\u{25d7}');
    let mut p = Parser {
        config: Config {
            fold,
            widths: Widths::Single(Width::Unlimited),
            autoindent: None,
            keepindent: None,
            indentchar: " ".into(),
            paragraph: 0,
            refill: false,
            crmode: false,
            separate: "\n".into(),
            files: vec![],
        },
        width: vec![],
        expand: 0,
        tabstyle: None,
        tabhead: None,
        tabspace: None,
        splitwide: None,
        keepindent: None,
        colrm: false,
        cut: None,
    };

    let mut args = std::collections::VecDeque::from(args);
    while let Some(arg) = args.pop_front() {
        if arg == "--" {
            p.config.files.extend(args.drain(..));
        } else if let Some(long) = arg.strip_prefix("--") {
            let (name, given) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (long, None),
            };
            let (name, kind, on) = find_long(name)?;
            let value = match kind {
                Value::None | Value::Negatable if given.is_some() => {
                    return Err(format!("option --{name} does not take a value"));
                }
                Value::None | Value::Negatable => None,
                _ if given.is_some() => given,
                _ => next_value(name, kind, &mut args)?,
            };
            if let Some(action) = p.set(name, value, on)? {
                return Ok(action);
            }
        } else if arg.len() > 1 && arg.starts_with('-') {
            let mut rest = &arg[1..];
            while let Some(c) = rest.chars().next() {
                rest = &rest[c.len_utf8()..];
                let &(name, _, kind) = OPTIONS
                    .iter()
                    .find(|o| o.1 == Some(c))
                    .ok_or_else(|| format!("unknown option: -{c}"))?;
                let value = match kind {
                    Value::None | Value::Negatable => None,
                    Value::OptionalNumber if !rest.is_empty() => {
                        let sign = usize::from(rest.starts_with(['-', '+']));
                        let digits = rest[sign..].bytes().take_while(u8::is_ascii_digit).count();
                        let len = if digits > 0 { sign + digits } else { 0 };
                        let (value, next) = rest.split_at(len);
                        rest = next;
                        (len > 0).then(|| value.to_string())
                    }
                    _ if !rest.is_empty() => Some(std::mem::take(&mut rest).to_string()),
                    _ => next_value(name, kind, &mut args)?,
                };
                if let Some(action) = p.set(name, value, true)? {
                    return Ok(action);
                }
            }
        } else {
            p.config.files.push(arg);
        }
    }
    Ok(Action::Run(Box::new(p.finish(terminal)?)))
}

fn next_value(
    name: &str,
    kind: Value,
    args: &mut std::collections::VecDeque<String>,
) -> Result<Option<String>, String> {
    let take = args.front().is_some_and(|next| match kind {
        Value::Required => true,
        Value::Optional => next == "-" || !next.starts_with('-'),
        Value::OptionalNumber => is_number(next),
        Value::None | Value::Negatable => false,
    });
    match args.pop_front_if(|_| take) {
        None if kind == Value::Required => Err(format!("option --{name} requires a value")),
        value => Ok(value),
    }
}

impl Parser {
    fn set(
        &mut self,
        name: &str,
        value: Option<String>,
        on: bool,
    ) -> Result<Option<Action>, String> {
        let given = value.is_some();
        let v = value.unwrap_or_default();
        let error = |what: &str| format!("option --{name}: {v}: {what}");
        let int = || {
            v.parse::<u32>()
                .map(|n| n as usize)
                .map_err(|_| error("invalid number"))
        };
        let char = || character(&v).ok_or_else(|| error("not a character"));
        let c = &mut self.config;
        let f = &mut c.fold;
        match name {
            "width" => self.width.push(v),
            "boundary" => {
                f.boundary = match v.as_str() {
                    "none" => Boundary::None,
                    "word" => Boundary::Word,
                    "space" => Boundary::Space,
                    _ => return Err(error("must be none, word or space")),
                }
            }
            "padding" => {
                f.padding = true;
                if !v.is_empty() {
                    f.padchar = char()?;
                }
            }
            "padchar" => f.padchar = char()?,
            "trim" => f.trim = on,
            "prefix" => f.prefix = v,
            "autoindent" => c.autoindent = Some(v).filter(|v| !v.is_empty()),
            "keepindent" => self.keepindent = Some(v),
            "no-keepindent" => self.keepindent = None,
            "indentchar" => c.indentchar = v,
            "ambiguous" => {
                f.ambiguous = match v.as_str() {
                    "wide" => Ambiguous::Wide,
                    "narrow" => Ambiguous::Narrow,
                    _ => return Err(error("must be wide or narrow")),
                }
            }
            "paragraph" => c.paragraph += 1,
            "refill" => c.refill = true,
            "separate" => c.separate = unescape(&v).ok_or_else(|| error("unknown escape"))?,
            "linebreak" | "lb" => {
                let v = v.to_lowercase();
                let has = |s| v.contains("all") || v.contains(s);
                f.linebreak = Linebreak {
                    runin: has("runin"),
                    runout: has("runout"),
                };
            }
            "runin" => f.runin = int()?,
            "runout" => f.runout = int()?,
            "runlen" => (f.runin, f.runout) = (int()?, int()?),
            "margin" => f.margin = int()?,
            "nonewline" => c.separate.clear(),
            "splitwide" => self.splitwide = Some(v),
            "lefthalf" => f.lefthalf = char()?,
            "righthalf" => f.righthalf = char()?,
            "smart" => {
                f.boundary = if on { Boundary::Word } else { Boundary::None };
                f.linebreak = Linebreak {
                    runin: on,
                    runout: on,
                };
                f.trim = on;
            }
            "crmode" => {
                c.crmode = on;
                if on {
                    c.separate = "\r".into();
                }
            }
            "expand" if !given => self.expand = -1,
            "expand" => self.expand = v.parse().map_err(|_| error("invalid number"))?,
            "tabstop" => f.tabstop = int()?,
            "tabhead" => self.tabhead = Some(char()?),
            "tabspace" => self.tabspace = Some(char()?),
            "tabstyle" => self.tabstyle = Some(v),
            "discard" => match v.to_uppercase().as_str() {
                "EL" => f.discard.el = true,
                "OSC" => f.discard.osc = true,
                "CONTROL" => f.discard.control = true,
                _ => return Err(error("must be EL, OSC or CONTROL")),
            },
            "colrm" => self.colrm = true,
            "cut" => self.cut = Some(v),
            "help" => return Ok(Some(Action::Help)),
            "version" => return Ok(Some(Action::Version)),
            _ => unreachable!("{name} is not in the match"),
        }
        Ok(None)
    }

    fn finish(self, terminal: impl Fn() -> usize) -> Result<Config, String> {
        let mut c = self.config;
        let mut width = self.width;
        if self.colrm {
            let n = c
                .files
                .iter()
                .take_while(|s| s.bytes().all(|b| b.is_ascii_digit()) && !s.is_empty());
            let n = n.count();
            let args: Result<Vec<usize>, _> = c
                .files
                .drain(..n)
                .map(|s| s.parse::<u32>().map(|n| n as usize))
                .collect();
            width = vec![colrm(&args.map_err(|e| format!("--colrm: {e}"))?)?];
        } else if let Some(list) = self.cut {
            width = vec![cut(&list)?];
        }
        c.widths = parse_widths(&width, terminal)?;

        c.fold.expand = self.expand != 0;
        if let Ok(n @ 1..) = usize::try_from(self.expand) {
            c.fold.tabstop = n;
        }
        if let Some(style) = self.tabstyle {
            c.fold = c.fold.tabstyle(&style).map_err(|e| e.to_string())?;
        }
        c.fold.tabhead = self.tabhead.unwrap_or(c.fold.tabhead);
        c.fold.tabspace = self.tabspace.unwrap_or(c.fold.tabspace);

        if let Some(v) = self.splitwide {
            c.fold.splitwide = true;
            if !v.is_empty() {
                let mut chars = v.chars();
                let half = match (chars.next(), chars.next(), chars.next()) {
                    (Some(l), r, None) => Some((l, r.unwrap_or(l))),
                    _ => match v.split_once(',') {
                        Some((l, r)) => character(l).zip(character(r)),
                        None => character(&v).map(|c| (c, c)),
                    },
                };
                (c.fold.lefthalf, c.fold.righthalf) =
                    half.ok_or_else(|| format!("option --splitwide: {v}: not characters"))?;
            }
        }
        c.keepindent = match self.keepindent.as_deref() {
            None => None,
            Some("" | "all") => Some(Keep::All),
            Some("group") => Some(Keep::Group),
            Some("named") => Some(Keep::Named),
            Some(v) => {
                return Err(format!(
                    "{v}: unknown --keepindent value (all, group or named)"
                ));
            }
        };
        if let Widths::Single(width) = c.widths {
            c.fold.width = width;
        }
        Folder::new(c.fold.clone()).map_err(|e| e.to_string())?;
        Ok(c)
    }
}

/// A character, or its code point as U+XXXX.
fn character(s: &str) -> Option<char> {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => char::from_u32(u32::from_str_radix(s.strip_prefix("U+")?, 16).ok()?),
    }
}

fn unescape(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                '\\' => '\\',
                'x' => {
                    let hex: String = chars.by_ref().take(2).collect();
                    let ok = hex.len() == 2 && hex.bytes().all(|b| b.is_ascii_hexdigit());
                    char::from(ok.then(|| u8::from_str_radix(&hex, 16).ok()).flatten()?)
                }
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_parse(a: &[&str]) -> Result<Action, String> {
        parse(a.iter().map(|s| s.to_string()).collect(), || 100)
    }
    fn cfg(a: &[&str]) -> Box<Config> {
        match try_parse(a) {
            Ok(Action::Run(c)) => c,
            Ok(_) => panic!("{a:?}"),
            Err(e) => panic!("{a:?}: {e}"),
        }
    }

    #[test]
    fn smart() {
        let c = cfg(&["-sw72", "f"]);
        let all = Linebreak {
            runin: true,
            runout: true,
        };
        assert_eq!(
            (c.fold.boundary, c.fold.trim, c.fold.linebreak),
            (Boundary::Word, true, all)
        );
        assert_eq!((c.fold.runin, c.fold.runout), (4, 4));
        assert_eq!(c.files, ["f"]);
        assert!(!cfg(&["-s", "--no-trim"]).fold.trim);
        assert_eq!(cfg(&["-s", "--nosmart"]).fold.boundary, Boundary::None);
    }

    #[test]
    fn forms() {
        // abbreviated, and after a file name
        let c = cfg(&["f", "--bound", "word"]);
        assert_eq!((c.fold.boundary, c.files.len()), (Boundary::Word, 1));
        assert_eq!(cfg(&["-w", "-1"]).widths, Widths::Single(Width::Unlimited));
        assert_eq!(cfg(&["--", "-w10"]).files, ["-w10"]);
        assert_eq!(cfg(&["-", "-w10"]).files, ["-"]);
        assert_eq!(cfg(&["-ppr"]).paragraph, 2);
    }

    #[test]
    fn optional_values() {
        let c = cfg(&["-x4"]);
        assert_eq!((c.fold.expand, c.fold.tabstop), (true, 4));
        let c = cfg(&["-x", "f"]);
        assert_eq!((c.fold.expand, c.fold.tabstop, c.files.len()), (true, 8, 1));
        let c = cfg(&["--padding", "_", "-w4"]);
        assert_eq!((c.fold.padding, c.fold.padchar), (true, '_'));
        let c = cfg(&["--padding", "-w4"]);
        assert_eq!((c.fold.padding, c.fold.padchar), (true, ' '));
        let c = cfg(&["--splitwide=<>"]);
        assert_eq!(
            (c.fold.splitwide, c.fold.lefthalf, c.fold.righthalf),
            (true, '<', '>')
        );
        assert_eq!(cfg(&["--splitwide"]).fold.lefthalf, '\u{25d6}');
        assert_eq!(cfg(&["--keepindent=named"]).keepindent, Some(Keep::Named));
        assert_eq!(cfg(&["--keepindent", "--no-keepindent"]).keepindent, None);
    }

    #[test]
    fn characters() {
        assert_eq!(cfg(&["--separate", r"\x3a\t"]).separate, ":\t");
        assert_eq!(cfg(&["-n"]).separate, "");
        assert_eq!(cfg(&["--tabhead=U+2592"]).fold.tabhead, '\u{2592}');
        assert_eq!(
            cfg(&["--tabstyle=shade", "--tabspace=."]).fold.tabspace,
            '.'
        );
    }

    #[test]
    fn errors() {
        for bad in [
            &["--bogus"][..],
            &["--run"],
            &["--run", "3"],
            &["--debug"],
            &["-z"],
            &["-w"],
            &["--separate", r"\q"],
            &["--boundary=x"],
            &["--margin=x"],
            &["--margin=-1"],
            &["-w0"],
            &["--trim=1"],
            &["--tabhead=ab"],
            &["--tabstop=0"],
            &["--padding=ab"],
            &["--autoindent=a", "--keepindent=foo"],
            &["--expand=a"],
        ] {
            assert!(try_parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn help_and_version() {
        assert!(matches!(try_parse(&["--help"]), Ok(Action::Help)));
        assert!(matches!(try_parse(&["-v"]), Ok(Action::Version)));
    }
}
