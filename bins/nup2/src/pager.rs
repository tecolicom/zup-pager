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

/// Give the text to the pager, run by `sh -c`, and wait for it
pub fn page(command: &str, text: &str) -> io::Result<()> {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command).stdin(Stdio::piped());
    for (k, v) in LESS_ENV {
        if std::env::var_os(k).is_none() {
            cmd.env(k, v);
        }
    }
    let mut child = cmd.spawn()?;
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
