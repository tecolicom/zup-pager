//! The indent of the later lines (--autoindent, --keepindent).

use crate::args::Keep;
use ansi_text::{Ambiguous, Width, display_width};
use fancy_regex::Regex;

pub struct Indent {
    regex: Regex,
    keep: Option<Keep>,
    /// Put in the place of each column which is not kept
    fill: String,
}

impl Indent {
    pub fn new(pattern: &str, keep: Option<Keep>, fill: &str) -> Result<Self, String> {
        let error = |e: &str| format!("--autoindent: {pattern}: {e}");
        let converted = convert(pattern, keep == Some(Keep::Named)).map_err(|e| error(&e))?;
        let regex = Regex::new(&format!("^(?:{converted})")).map_err(|e| error(&e.to_string()))?;
        Ok(Indent {
            regex,
            keep,
            fill: fill.to_string(),
        })
    }

    /// The prefix for the lines after this one, or None if the pattern
    /// does not match.  An indent as wide as `max` leaves no room for the
    /// text, and is given up.
    pub fn prefix(&self, line: &str, max: Width) -> Result<Option<String>, String> {
        let Some(captures) = self
            .regex
            .captures(line)
            .map_err(|e| format!("--autoindent: {e}"))?
        else {
            return Ok(None);
        };
        let matched = captures.get(0).map_or("", |m| m.as_str());
        let columns = |s: &str| display_width(s, Ambiguous::Narrow, Some(8));
        match max {
            Width::Columns(n) if columns(matched) < n => {}
            _ => return Ok(Some(String::new())),
        }
        let blank = |s: &str| self.fill.repeat(columns(s));
        Ok(Some(match self.keep {
            None => blank(matched),
            Some(Keep::All) => matched.to_string(),
            Some(Keep::Group | Keep::Named) => {
                // groups can be nested, and out of the match in a lookahead
                let mut spans: Vec<_> = captures
                    .iter()
                    .skip(1)
                    .flatten()
                    .map(|m| (m.start(), m.end().min(matched.len())))
                    .collect();
                spans.sort_unstable();
                let mut prefix = String::new();
                let mut at = 0;
                for (start, end) in spans {
                    if start > at {
                        prefix.push_str(&blank(&matched[at..start.min(matched.len())]));
                        at = start.min(matched.len());
                    }
                    if end > at {
                        prefix.push_str(&matched[at..end]);
                        at = end;
                    }
                }
                prefix + &blank(&matched[at..])
            }
        }))
    }
}

/// Rewrite a Perl regex for the regex crate: `\\h` is a hexadecimal digit
/// there.  When only named groups capture, plain parentheses just group.
fn convert(pattern: &str, named_only: bool) -> Result<String, String> {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        let len = c.len_utf8();
        if c == '\\' {
            let Some(next) = rest[len..].chars().next() else {
                return Err("trailing backslash".into());
            };
            match next {
                'h' if in_class => out.push_str(r"\t\p{Zs}"),
                'h' => out.push_str(r"[\t\p{Zs}]"),
                '1'..='9' | 'g' | 'k' | 'K' if !in_class => {
                    return Err(format!("\\{next} is not supported"));
                }
                _ => out.extend([c, next]),
            }
            rest = &rest[len + next.len_utf8()..];
            continue;
        }
        if in_class {
            in_class = c != ']';
        } else if c == '[' {
            in_class = true;
            // "]" at the head is a character of the class
            let head = ["[^]", "[]"].into_iter().find(|s| rest.starts_with(s));
            if let Some(head) = head {
                out.push_str(&head[..head.len() - 1]);
                out.push_str("\\]");
                rest = &rest[head.len()..];
                continue;
            }
        } else if c == '(' {
            for bad in ["(?{", "(??{", "(?R)", "(?&", "(?P>", "(?P="] {
                if rest.starts_with(bad) {
                    return Err(format!("{bad} is not supported"));
                }
            }
            if named_only && !rest[1..].starts_with(['?', '*']) {
                out.push_str("(?:");
                rest = &rest[1..];
                continue;
            }
        }
        out.push(c);
        rest = &rest[len..];
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAT: &str = r"^\h*((?:>\h?)*)(?:[-*]\h+)?";

    fn p(keep: Option<Keep>, line: &str) -> String {
        Indent::new(PAT, keep, " ")
            .unwrap()
            .prefix(line, Width::Columns(30))
            .unwrap()
            .unwrap()
    }

    #[test]
    fn prefixes() {
        assert_eq!(p(None, "- item"), "  ");
        assert_eq!(p(Some(Keep::All), "- item"), "- ");
        assert_eq!(p(Some(Keep::Group), "> - item"), ">   ");
        let i = Indent::new(r"(?<q>>\h*)([-*] )?", Some(Keep::Named), ".").unwrap();
        assert_eq!(
            i.prefix("> - item", Width::Columns(30)).unwrap().unwrap(),
            "> .."
        );
    }

    #[test]
    fn lookahead() {
        let i = Indent::new(r".*TIME (?=COMMAND)", None, " ").unwrap();
        let prefix = i.prefix("PID TIME COMMAND", Width::Columns(30)).unwrap();
        assert_eq!(prefix, Some(" ".repeat(9)));
        assert_eq!(i.prefix("PID COMMAND", Width::Columns(30)).unwrap(), None);
    }

    #[test]
    fn alternatives_are_all_at_the_head() {
        let i = Indent::new("a|b", None, " ").unwrap();
        assert_eq!(i.prefix("xb", Width::Columns(30)).unwrap(), None);
    }

    #[test]
    fn too_wide() {
        let i = Indent::new(r"\w+ ", None, " ").unwrap();
        assert_eq!(i.prefix("abc def", Width::Columns(4)).unwrap().unwrap(), "");
        assert_eq!(
            i.prefix("abc def", Width::Columns(5)).unwrap().unwrap(),
            "    "
        );
        assert_eq!(i.prefix("abc def", Width::Unlimited).unwrap().unwrap(), "");
    }

    #[test]
    fn horizontal_space() {
        let i = Indent::new(r"[\h>]+", None, "").unwrap();
        assert!(i.regex.is_match("\t>\u{3000}x").unwrap());
        assert!(!i.regex.is_match("f").unwrap());
        // not a horizontal space
        assert!(
            Indent::new(r"\\h", None, "")
                .unwrap()
                .regex
                .is_match(r"\h")
                .unwrap()
        );
    }

    #[test]
    fn not_supported() {
        for bad in [
            r"(a)\1",
            r"(?<a>a)\k<a>",
            r"(a)\g1",
            r"a\Kb",
            "(?{1})",
            "(?R)",
            "(?&a)",
            "(",
        ] {
            assert!(Indent::new(bad, None, " ").is_err(), "{bad}");
        }
    }
}
