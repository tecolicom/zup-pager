//! The rc files of Getopt::EX: `option default` and `option NAME`.

use crate::CliError;
use std::path::PathBuf;

/// The options of one file or module
#[derive(Clone, Debug, Default)]
struct Bucket {
    /// The definitions, the last one first: the first found is used
    options: Vec<(String, Vec<String>)>,
}

impl Bucket {
    fn get(&self, name: &str) -> Option<&[String]> {
        self.options
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, a)| a.as_slice())
    }
}

/// The definitions of options from rc files and modules, looked up in the
/// order they are given
#[derive(Clone, Debug, Default)]
pub struct Rc {
    buckets: Vec<Bucket>,
    ignored: Vec<String>,
}

/// Split a string into words as Text::ParseWords::shellwords does
pub fn shellwords(s: &str) -> Vec<String> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if let Some(w) = word.take() {
                    words.push(w);
                }
            }
            '\'' => {
                let w = word.get_or_insert_with(String::new);
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    w.push(c);
                }
            }
            '"' => {
                let w = word.get_or_insert_with(String::new);
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            if let Some(n) = chars.next() {
                                w.push(n);
                            }
                        }
                        c => w.push(c),
                    }
                }
            }
            '\\' => {
                let w = word.get_or_insert_with(String::new);
                if let Some(n) = chars.next() {
                    w.push(n);
                }
            }
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    words
}

/// The text of an rc file as Getopt::EX::Module::readrc makes it: Perl
/// code after `__PERL__` is not read, comment lines are removed, and a
/// backslash at the end of a line joins the next
fn clean(text: &str, ignored: &mut Vec<String>) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let l = line.trim_end_matches('\n');
        if ["__CODE__", "__PERL__", "__PERL5__"].contains(&l.trim_end()) {
            ignored.push(l.to_string());
            break;
        }
        let t = l.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        out.push_str(line);
    }
    out.replace("\\\n", "")
}

/// The rc file of a program: `$XDG_CONFIG_HOME/PROG/PROGrc`,
/// `$XDG_CONFIG_HOME/PROGrc` or `~/.PROGrc`, the first one found.
/// `GETOPTEX_NO_USER_SETTINGS` of `1`, `*` or a list of names with the
/// program stops it.
pub fn rc_file(prog: &str, get_env: &impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(no) = get_env("GETOPTEX_NO_USER_SETTINGS") {
        match no.as_str() {
            "" | "0" => {}
            "1" | "*" => return None,
            list => {
                if list.split([' ', '\t', '\n', ',']).any(|n| n == prog) {
                    return None;
                }
            }
        }
    }
    let home = PathBuf::from(get_env("HOME")?);
    let xdg = get_env("XDG_CONFIG_HOME")
        .filter(|x| !x.is_empty())
        .map_or_else(|| home.join(".config"), PathBuf::from);
    [
        xdg.join(prog).join(format!("{prog}rc")),
        xdg.join(format!("{prog}rc")),
        home.join(format!(".{prog}rc")),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

/// The most expansions of an argument list, to stop a definition which
/// refers to itself
const MAX_EXPANSIONS: usize = 100;

impl Rc {
    /// The `option` lines of a text.  Other lines are kept in `ignored`.
    pub fn parse(text: &str) -> Rc {
        let mut bucket = Bucket::default();
        let mut ignored = vec![];
        for line in clean(text, &mut ignored).lines() {
            let mut it = line.split_whitespace();
            let (cmd, name) = (it.next(), it.next());
            let rest = match (cmd, name) {
                (Some("option"), Some(name)) => {
                    let after = line.trim_start()["option".len()..].trim_start();
                    let mut rest = after[name.len()..].trim_start().to_string();
                    // help after //
                    if let Some(at) = rest
                        .find(" // ")
                        .or_else(|| rest.starts_with("// ").then_some(0))
                    {
                        rest.truncate(at);
                    }
                    (name, rest)
                }
                _ => {
                    ignored.push(line.to_string());
                    continue;
                }
            };
            if rest.1.trim().is_empty() {
                ignored.push(line.to_string());
                continue;
            }
            bucket
                .options
                .insert(0, (rest.0.to_string(), shellwords(&rest.1)));
        }
        Rc {
            buckets: vec![bucket],
            ignored,
        }
    }

    /// The rc file of the program, or none
    pub fn load(prog: &str, get_env: impl Fn(&str) -> Option<String>) -> Rc {
        match rc_file(prog, &get_env).and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(text) => Rc::parse(&text),
            None => Rc::default(),
        }
    }

    /// These definitions, and the other ones after them
    pub fn with(mut self, other: Rc) -> Rc {
        self.buckets.extend(other.buckets);
        self.ignored.extend(other.ignored);
        self
    }

    /// The lines which are not read
    pub fn ignored(&self) -> &[String] {
        &self.ignored
    }

    fn find(&self, name: &str) -> Option<&[String]> {
        self.buckets.iter().find_map(|b| b.get(name))
    }

    /// The arguments with the defaults before them and the options
    /// defined replaced, up to `--`, as Getopt::EX::Loader::expand does
    pub fn expand(&self, argv: Vec<String>) -> Result<Vec<String>, CliError> {
        let mut args: Vec<String> = self
            .buckets
            .iter()
            .filter_map(|b| b.get("default"))
            .flatten()
            .cloned()
            .collect();
        args.extend(argv);
        let mut count = 0;
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--" {
                break;
            }
            let current = args[i].clone();
            let def = match current.as_str() {
                "default" => None,
                name => self.find(name),
            };
            let def = match def {
                Some(d) => d.to_vec(),
                None => match current.split_once('=') {
                    Some((n, v)) if !n.is_empty() && n != "default" => match self.find(n) {
                        Some(d) => {
                            let d = d.to_vec();
                            args.splice(i..=i, [n.to_string(), v.to_string()]);
                            d
                        }
                        None => {
                            i += 1;
                            continue;
                        }
                    },
                    _ => {
                        i += 1;
                        continue;
                    }
                },
            };
            count += 1;
            if count > MAX_EXPANSIONS {
                return Err(CliError {
                    message: format!("{current}: too many expansions"),
                    status: 2,
                });
            }
            let mut follow = args.split_off(i);
            let mut s = Vec::with_capacity(def.len());
            for d in def {
                s.push(substitute_index(&d, &follow));
            }
            follow.remove(0);
            for d in &mut s {
                while let Some(at) = d.find("$<shift>") {
                    let v = if follow.is_empty() {
                        String::new()
                    } else {
                        follow.remove(0)
                    };
                    d.replace_range(at..at + "$<shift>".len(), &v);
                }
                if d.contains("$<") || d.starts_with("-M") {
                    return Err(CliError {
                        message: format!("{current}: {d}: not supported in a definition"),
                        status: 2,
                    });
                }
            }
            args.extend(s);
            args.extend(follow);
        }
        Ok(args)
    }
}

/// `$<n>`: the argument n after the one expanded, which is 0; a negative
/// n counts from the end
fn substitute_index(d: &str, follow: &[String]) -> String {
    let mut out = String::new();
    let mut rest = d;
    while let Some(at) = rest.find("$<") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let end = after.find('>');
        let n = end.and_then(|e| after[..e].parse::<isize>().ok());
        match (end, n) {
            (Some(e), Some(n)) => {
                let idx = if n < 0 { follow.len() as isize + n } else { n };
                if idx >= 0
                    && let Some(v) = follow.get(idx as usize)
                {
                    out.push_str(v);
                }
                rest = &after[e + 1..];
            }
            _ => {
                out.push_str("$<");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
