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
pub fn page(command: &str, text: &str) -> io::Result<()> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command).stdin(Stdio::piped());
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
