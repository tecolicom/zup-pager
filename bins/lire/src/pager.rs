//! The pager.

use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

/// The variables for less, given to the pager when they are not set
pub const LESS_ENV: &[(&str, &str)] = &[
    ("LESS", "-R"),
    ("LESSANSIENDCHARS", "mK"),
    (
        "LESSUTFCHARDEF",
        "E000-F8FF:p,F0000-FFFFD:p,100000-10FFFD:p",
    ),
];

/// SIGINT and SIGQUIT ignored while it lives, and set back as they were
/// at the end: ^C on the terminal is for the pager (less stops a search
/// or F by it), and this process has to wait for the pager, as git does
struct IgnoreInterrupt([libc::sighandler_t; 2]);

const SIGNALS: [libc::c_int; 2] = [libc::SIGINT, libc::SIGQUIT];

impl IgnoreInterrupt {
    fn new() -> IgnoreInterrupt {
        // SAFETY: signal() with SIG_IGN installs no handler of our own
        IgnoreInterrupt(SIGNALS.map(|s| unsafe { libc::signal(s, libc::SIG_IGN) }))
    }
}

impl Drop for IgnoreInterrupt {
    fn drop(&mut self) {
        for (s, old) in SIGNALS.iter().zip(self.0) {
            if old != libc::SIG_ERR {
                // SAFETY: the action is the one signal() gave back
                unsafe { libc::signal(*s, old) };
            }
        }
    }
}

/// A directory of this process, in which the keys of the levels of
/// less leave what they tell, and which is removed at the end
pub struct LevelDir(PathBuf);

impl LevelDir {
    pub fn new() -> io::Result<LevelDir> {
        let template = std::env::temp_dir().join("lire.XXXXXX");
        let mut bytes = template.into_os_string().into_vec();
        bytes.push(0);
        // SAFETY: the template ends with a NUL, and mkdtemp writes only
        // the X's in it
        let p = unsafe { libc::mkdtemp(bytes.as_mut_ptr().cast()) };
        if p.is_null() {
            return Err(io::Error::last_os_error());
        }
        bytes.pop();
        Ok(LevelDir(PathBuf::from(OsString::from_vec(bytes))))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The level asked for by a key, and the lines to the bottom of the
    /// screen; the file of the key is taken away
    fn take(&self) -> Option<(u8, usize)> {
        let mut asked = None;
        for name in ["n", "0", "1", "2"] {
            let file = self.0.join(name);
            if let Ok(text) = std::fs::read_to_string(&file) {
                let _ = std::fs::remove_file(&file);
                if let (Ok(level), Ok(bottom)) = (name.parse(), text.trim().parse()) {
                    asked = asked.or(Some((level, bottom)));
                }
            }
        }
        asked
    }
}

impl Drop for LevelDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Give the text to the pager, run by `sh -c`, and wait for it
/// with the keys for less after those of the user in LESSKEY_CONTENT.
/// With the directory of the levels, the level asked for by a key, and
/// the lines to the bottom of the screen then, are given back.
pub fn page(
    command: &str,
    text: &str,
    lesskey: Option<&str>,
    levels: Option<&LevelDir>,
    env: &[(&str, String)],
) -> io::Result<Option<(u8, usize)>> {
    let mut p = Paging::start(command, lesskey, levels, env)?;
    p.write(text)?;
    p.finish()
}

/// The pager, run by `sh -c`, to which the text is written a part at a
/// time: as `page`, which is the text written at once
pub struct Paging<'a> {
    child: Child,
    stdin: Option<ChildStdin>,
    levels: Option<&'a LevelDir>,
    _ignore: IgnoreInterrupt,
}

impl<'a> Paging<'a> {
    /// Start the pager, with the keys and the variables of `page`
    pub fn start(
        command: &str,
        lesskey: Option<&str>,
        levels: Option<&'a LevelDir>,
        env: &[(&str, String)],
    ) -> io::Result<Paging<'a>> {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command).stdin(Stdio::piped());
        if let Some(d) = levels {
            cmd.env("LIRE_LEVEL_DIR", d.path());
        }
        if let Some(keys) = lesskey {
            let user = std::env::var("LESSKEY_CONTENT").unwrap_or_default();
            cmd.env(
                "LESSKEY_CONTENT",
                if user.is_empty() {
                    keys.to_string()
                } else {
                    format!("{user}\n#command\n{keys}")
                },
            );
        }
        for (k, v) in LESS_ENV {
            if std::env::var_os(k).is_none() {
                cmd.env(k, v);
            }
        }
        // those given, which are made of the values of the user, in place of
        // the defaults
        for (k, v) in env {
            cmd.env(k, v);
        }
        // the pager is started first, so that it takes the signals as usual
        let mut child = cmd.spawn()?;
        let _ignore = IgnoreInterrupt::new();
        let stdin = child.stdin.take();
        Ok(Paging {
            child,
            stdin,
            levels,
            _ignore,
        })
    }

    /// Write the text to the pager: false when the pager has quit
    pub fn write(&mut self, text: &str) -> io::Result<bool> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Ok(false);
        };
        match stdin.write_all(text.as_bytes()) {
            Ok(()) => Ok(true),
            // the pager has quit
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                self.stdin = None;
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    /// Whether the pager has quit
    pub fn gone(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// The end of the text: wait for the pager, and give what `page` gives
    pub fn finish(mut self) -> io::Result<Option<(u8, usize)>> {
        drop(self.stdin.take());
        let status = self.child.wait()?;
        // a level asked for by a key, which ends less by SIGTERM: a count
        // left by a key whose less went on is not taken
        let ended =
            status.signal() == Some(libc::SIGTERM) || status.code() == Some(128 + libc::SIGTERM);
        let asked = self.levels.and_then(LevelDir::take);
        Ok(asked.filter(|_| ended))
    }
}

/// Whether the pager is less with -F (in its options or in LESS),
/// which shows nothing before it has a screen of lines
pub fn quits_if_one_screen(pager: &str, less_env: &str) -> bool {
    let mut words = pager.split_whitespace();
    if !words
        .next()
        .is_some_and(|c| c == "less" || c.ends_with("/less"))
    {
        return false;
    }
    words.chain(less_env.split_whitespace()).any(|w| {
        w == "--quit-if-one-screen"
            || (w.starts_with('-') && !w.starts_with("--") && w[1..].contains('F'))
    })
}

/// The version of less, and whether it takes --align-shift and
/// --align-record, by its --version with them; 0 and false when it does
/// not run
pub fn less_features(less: &str) -> (u32, bool, bool) {
    let Ok(out) = Command::new(less)
        .args(["--align-shift", "--align-record=-1", "--version"])
        .stdin(Stdio::null())
        .output()
    else {
        return (0, false, false);
    };
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let version = text.lines().find_map(|l| {
        let digits: String = l
            .strip_prefix("less ")?
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse::<u32>().ok()
    });
    let Some(version) = version else {
        return (0, false, false);
    };
    // "There is no --align-shift option"
    let has = |name: &str| {
        !text.lines().any(|l| {
            l.split_once("There is no ").is_some_and(|(_, r)| {
                r.trim_start_matches('-').starts_with(name) && r.contains(" option")
            })
        })
    };
    (version, has("align-shift"), has("align-record"))
}

impl crate::stream::Sink for Paging<'_> {
    fn write(&mut self, lines: &[String]) -> io::Result<bool> {
        let mut text = String::new();
        for l in lines {
            text.push_str(l);
            text.push('\n');
        }
        Paging::write(self, &text)
    }
    fn gone(&mut self) -> bool {
        Paging::gone(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn quits_if_one_screen_by_f() {
        assert!(quits_if_one_screen("less -F", ""));
        assert!(quits_if_one_screen("/opt/bin/less -RF +Gg", ""));
        assert!(quits_if_one_screen("less --quit-if-one-screen", ""));
        assert!(quits_if_one_screen("less", "-FRX"));
        assert!(quits_if_one_screen("less", "-R --quit-if-one-screen"));
        assert!(!quits_if_one_screen("less", "-crM"));
        assert!(!quits_if_one_screen("less --file-size", ""));
        assert!(!quits_if_one_screen("less --follow-name", ""));
        assert!(!quits_if_one_screen("more -F", ""));
    }

    #[test]
    fn paging_writes_to_pager() {
        let file = std::env::temp_dir().join(format!("lire-paging-{}", std::process::id()));
        let command = format!("cat > '{}'", file.display());
        let mut p = Paging::start(&command, None, None, &[]).unwrap();
        assert!(p.write("one\n").unwrap());
        assert!(p.write("two\n").unwrap());
        assert_eq!(p.finish().unwrap(), None);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(text, "one\ntwo\n");
    }

    #[test]
    fn paging_tells_pager_gone() {
        let mut p = Paging::start("true", None, None, &[]).unwrap();
        let start = Instant::now();
        while !p.gone() {
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "the pager goes on"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!p.write("line\n").unwrap());
        assert_eq!(p.finish().unwrap(), None);
    }
}
