//! The pager.

use std::io::{self, Write};
use std::process::{Command, Stdio};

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

/// Give the text to the pager, run by `sh -c`, and wait for it
/// with the keys for less after those of the user in LESSKEY_CONTENT
pub fn page(command: &str, text: &str, lesskey: Option<&str>) -> io::Result<()> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command).stdin(Stdio::piped());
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
    // the pager is started first, so that it takes the signals as usual
    let mut child = cmd.spawn()?;
    let _ignore = IgnoreInterrupt::new();
    let mut stdin = child.stdin.take().expect("piped");
    match stdin.write_all(text.as_bytes()) {
        // the pager has quit
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {}
        other => other?,
    }
    drop(stdin);
    child.wait()?;
    Ok(())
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
