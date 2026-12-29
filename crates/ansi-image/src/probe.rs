//! Asking the terminal what it is and what it takes, in one round trip,
//! as Text::ANSI::Image `probe` does: its name and version (XTVERSION),
//! whether it takes the images of the kitty graphics protocol (a query
//! of an image sent in it), and whether it reads a file of this machine
//! by its path (a query of a file made for it), which it does not on
//! another one.  The replies end with that of DA1, which every terminal
//! gives.

use std::path::Path;

/// What the terminal tells
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    /// Its name, as XTVERSION tells
    pub name: Option<String>,
    /// Its version, as XTVERSION tells
    pub version: Option<String>,
    /// It takes the images of the kitty graphics protocol
    pub graphics: bool,
    /// It reads a file by its path
    pub file: bool,
}

impl Probe {
    /// The fields of `NAME:VERSION:GRAPHICS:FILE`, as tests give them
    /// in place of a terminal: an empty NAME or VERSION is none, and
    /// GRAPHICS and FILE are true when they are `1`.  None when it is
    /// empty.
    pub fn from_fields(s: &str) -> Option<Probe> {
        if s.is_empty() {
            return None;
        }
        let mut f = s.split(':');
        let mut next = || f.next().unwrap_or_default();
        let some = |v: &str| (!v.is_empty()).then(|| v.to_string());
        let (name, version) = (some(next()), some(next()));
        let (graphics, file) = (next() == "1", next() == "1");
        Some(Probe {
            name,
            version,
            graphics,
            file,
        })
    }
}

/// The queries, in the order of Text::ANSI::Image: XTVERSION, an image
/// of a pixel sent in it (id 31), the file of `path` (id 32), and DA1
pub fn queries(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let path = crate::base64(path.as_os_str().as_bytes());
    format!(
        "\x1b[>0q\
         \x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\
         \x1b_Gi=32,s=1,v=1,a=q,t=f,f=100;{path}\x1b\\\
         \x1b[c"
    )
}

/// Whether the input has the reply of DA1: `ESC [ ? <digits and ;> c`
pub fn da1_end(input: &[u8]) -> bool {
    (0..input.len()).any(|i| {
        let Some(rest) = input[i..].strip_prefix(b"\x1b[?") else {
            return false;
        };
        let n = rest
            .iter()
            .take_while(|b| b.is_ascii_digit() || **b == b';')
            .count();
        rest.get(n) == Some(&b'c')
    })
}

fn contains(input: &[u8], what: &[u8]) -> bool {
    input.windows(what.len()).any(|w| w == what)
}

/// The name and the version of `NAME VERSION`, `NAME(VERSION)` or
/// `NAME vVERSION`, or the name alone
pub fn split_name(s: &str) -> Option<(String, Option<String>)> {
    let sep = |c: char| c.is_whitespace() || c == '(';
    let end = s.find(sep).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let rest = s[end..].trim_start_matches(sep);
    let rest = rest.strip_prefix('v').unwrap_or(rest);
    let version: String = rest
        .chars()
        .take_while(|c| !(c.is_whitespace() || matches!(c, '(' | ')' | ':')))
        .collect();
    Some((
        s[..end].to_string(),
        (!version.is_empty()).then_some(version),
    ))
}

/// What the replies tell, or none without the reply of DA1
pub fn replies(input: &[u8]) -> Option<Probe> {
    if !da1_end(input) {
        return None;
    }
    let mut p = Probe {
        graphics: contains(input, b"\x1b_Gi=31;OK\x1b\\"),
        file: contains(input, b"\x1b_Gi=32;OK\x1b\\"),
        ..Probe::default()
    };
    // ESC P > | TEXT ESC \
    if let Some(i) = (0..input.len()).find(|i| input[*i..].starts_with(b"\x1bP>|")) {
        let text = &input[i + 4..];
        if let Some(n) = text.iter().position(|b| *b == 0x1b)
            && text[n..].starts_with(b"\x1b\\")
            && let Some((name, version)) = split_name(&String::from_utf8_lossy(&text[..n]))
        {
            p.name = Some(name);
            p.version = version;
        }
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, version: Option<&str>, graphics: bool, file: bool) -> Option<Probe> {
        Some(Probe {
            name: Some(name.into()),
            version: version.map(String::from),
            graphics,
            file,
        })
    }

    #[test]
    fn replies_named() {
        let r = b"\x1bP>|iTerm2 3.7.10\x1b\\\x1b_Gi=31;OK\x1b\\\x1b_Gi=32;OK\x1b\\\x1b[?62;4c";
        assert_eq!(replies(r), named("iTerm2", Some("3.7.10"), true, true));
    }

    #[test]
    fn replies_paren() {
        let r = b"\x1bP>|kitty(0.40.1)\x1b\\\x1b[?62;c";
        assert_eq!(replies(r), named("kitty", Some("0.40.1"), false, false));
    }

    #[test]
    fn replies_error() {
        let r = b"\x1b_Gi=31;ENOENT:x\x1b\\\x1b[?1c";
        assert_eq!(
            replies(r),
            Some(Probe {
                graphics: false,
                ..Probe::default()
            })
        );
    }

    #[test]
    fn replies_no_da1() {
        assert_eq!(replies(b"\x1bP>|kitty(0.40.1)\x1b\\"), None);
        assert_eq!(replies(b"\x1b[?62;4"), None);
    }

    #[test]
    fn replies_noise() {
        let r = b"jk\x1bP>|ghostty 1.2.0\x1b\\\x1b[?1;2$y\x1b_Gi=31;OK\x1b\\\x1b[?62;22c";
        assert_eq!(replies(r), named("ghostty", Some("1.2.0"), true, false));
    }

    #[test]
    fn names() {
        assert_eq!(split_name("libghostty"), Some(("libghostty".into(), None)));
        assert_eq!(
            split_name("tmux v3.8a"),
            Some(("tmux".into(), Some("3.8a".into())))
        );
        assert_eq!(split_name(""), None);
        assert_eq!(split_name("(x)"), None);
    }

    #[test]
    fn queries_order() {
        let q = queries(Path::new("/tmp/a b"));
        assert!(q.starts_with("\x1b[>0q"), "{q:?}");
        let a = q
            .find("\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\")
            .unwrap();
        let b = q
            .find("\x1b_Gi=32,s=1,v=1,a=q,t=f,f=100;L3RtcC9hIGI=\x1b\\")
            .unwrap();
        assert!(a < b);
        assert!(q.ends_with("\x1b[c"), "{q:?}");
    }

    #[test]
    fn from_fields() {
        assert_eq!(
            Probe::from_fields("kitty:0.40:1:0"),
            named("kitty", Some("0.40"), true, false)
        );
        assert_eq!(
            Probe::from_fields("::1:1"),
            Some(Probe {
                graphics: true,
                file: true,
                ..Probe::default()
            })
        );
        assert_eq!(Probe::from_fields(""), None);
    }
}
