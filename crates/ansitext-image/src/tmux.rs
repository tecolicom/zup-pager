//! tmux, which shows the images of the terminal outside when they are
//! put in its passthrough sequence (`ESC P tmux; ... ESC \`), with
//! `allow-passthrough` on for the pane (tmux 3.3 or later), as mdee
//! (`tmux_probe`) and Text::ANSI::Image (`tmux`) do.  tmux tells the
//! name of the terminal outside, and whether it takes colors of 24
//! bits (`RGB`), without which the placeholders lose the id of the
//! image.

use crate::probe::{Pixel, ask, split_name};
use std::fs::File;
use std::process::Command;
use std::time::Duration;

/// The most bytes of a passthrough sequence: tmux drops one of more
/// than 1 MB, and sets the modes of the mouse again before each, for
/// which iTerm2 waits 1/20 second
pub const DCS_MAX: usize = 500_000;

/// The sequences of the images in `s` (APC of `ESC _ G`), in
/// passthrough sequences with their ESCs doubled: those next to each
/// other in one, up to [`DCS_MAX`] bytes, not cut in the middle of one
pub fn pass(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 100 + 16);
    let mut rest = s;
    while let Some(i) = rest.find("\x1b_G") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // the sequences next to each other, each whole
        let mut dcs: Vec<String> = vec![String::new()];
        while rest.starts_with("\x1b_G") {
            let Some(end) = rest[1..].find('\x1b').map(|e| e + 1) else {
                break;
            };
            if !rest[end..].starts_with("\x1b\\") {
                break;
            }
            let apc = rest[..end + 2].replace('\x1b', "\x1b\x1b");
            let last = dcs.last_mut().unwrap_or_else(|| unreachable!());
            if !last.is_empty() && last.len() + apc.len() > DCS_MAX {
                dcs.push(apc);
            } else {
                last.push_str(&apc);
            }
            rest = &rest[end + 2..];
        }
        if dcs[0].is_empty() {
            // not a whole sequence: as it is
            out.push_str("\x1b_G");
            rest = &rest[3..];
            continue;
        }
        for d in dcs {
            out.push_str("\x1bPtmux;");
            out.push_str(&d);
            out.push_str("\x1b\\");
        }
    }
    out.push_str(rest);
    out
}

/// The terminal outside, as tmux tells it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub name: String,
    pub version: Option<String>,
    /// `allow-passthrough` of the pane
    pub passthrough: String,
}

/// The names of the terminals outside which may show the images
const NAMES: [&str; 4] = ["iterm2", "ghostty", "kitty", "libghostty"];

/// What `display-message` tells (`TYPE|FEATURES|PASSTHROUGH`): none
/// without `RGB`, or of another terminal
pub fn parse_display(out: &str) -> Option<Client> {
    let mut f = out.trim_end_matches(['\n', '\r']).splitn(3, '|');
    let (term, features, passthrough) = (f.next()?, f.next()?, f.next()?);
    features.split(',').any(|f| f == "RGB").then_some(())?;
    let (name, version) = split_name(term)?;
    NAMES
        .contains(&name.to_lowercase().as_str())
        .then_some(())?;
    Some(Client {
        name,
        version,
        passthrough: passthrough.into(),
    })
}

/// Asks tmux of the terminal outside of the pane
pub fn display(pane: &str) -> Option<Client> {
    let out = Command::new("tmux")
        .args([
            "display-message",
            "-p",
            "-t",
            pane,
            "#{client_termtype}|#{client_termfeatures}|#{allow-passthrough}",
        ])
        .output()
        .ok()?;
    out.status.success().then_some(())?;
    parse_display(&String::from_utf8_lossy(&out.stdout))
}

/// `allow-passthrough` turned on for a pane, and put back as it was
/// when it is dropped
#[derive(Debug)]
pub struct Passthrough {
    program: String,
    pane: String,
    /// the value of the pane, or none when it had none; none when
    /// nothing was changed
    back: Option<Option<String>>,
}

impl Passthrough {
    /// Turns it on, when it is `off` (or `0`) now; `program` is tmux
    pub fn enable(program: &str, pane: &str, current: &str) -> Passthrough {
        let mut p = Passthrough {
            program: program.into(),
            pane: pane.into(),
            back: None,
        };
        if current == "off" || current == "0" {
            let own = p
                .run(&["show-options", "-pqv", "-t", pane, "allow-passthrough"])
                .map(|o| o.trim().to_string());
            if p.run(&["set-option", "-p", "-t", pane, "allow-passthrough", "on"])
                .is_some()
            {
                p.back = Some(own.filter(|o| !o.is_empty()));
            }
        }
        p
    }

    /// The output of tmux with `args`, when it succeeds
    fn run(&self, args: &[&str]) -> Option<String> {
        let out = Command::new(&self.program).args(args).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Whether it was turned on
    pub fn changed(&self) -> bool {
        self.back.is_some()
    }

    /// Puts it back as it was, once
    pub fn restore(&mut self) {
        let Some(back) = self.back.take() else {
            return;
        };
        let pane = self.pane.clone();
        match back {
            Some(v) => self.run(&["set-option", "-p", "-t", &pane, "allow-passthrough", &v]),
            None => self.run(&["set-option", "-pu", "-t", &pane, "allow-passthrough"]),
        };
    }
}

impl Drop for Passthrough {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Asks the terminal outside, through tmux, whether it takes the images
/// and reads a file by its path, for `timeout`: none when it does not
/// answer
pub fn probe_through(tty: &File, timeout: Duration) -> Option<(bool, bool)> {
    let pixel = Pixel::new()?;
    let path = {
        use std::os::unix::ffi::OsStrExt;
        crate::base64(pixel.0.as_os_str().as_bytes())
    };
    let query = pass(&format!(
        "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b_Gi=32,s=1,v=1,a=q,t=f,f=100;{path}\x1b\\"
    ));
    // each reply ends with ESC and a backslash
    let two = |b: &[u8]| b.windows(2).filter(|w| *w == b"\x1b\\").count() >= 2;
    let got = ask(tty, query.as_bytes(), timeout, two);
    drop(pixel);
    let has = |w: &[u8]| got.windows(w.len()).any(|g| g == w);
    has(b"\x1b_Gi=3").then(|| (has(b"\x1b_Gi=31;OK\x1b\\"), has(b"\x1b_Gi=32;OK\x1b\\")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::tests::{PTY, pty};
    use std::path::{Path, PathBuf};

    #[test]
    fn pass_wraps() {
        assert_eq!(
            pass("a\x1b_Gx\x1b\\\x1b_Gy\x1b\\b"),
            "a\x1bPtmux;\x1b\x1b_Gx\x1b\x1b\\\x1b\x1b_Gy\x1b\x1b\\\x1b\\b"
        );
    }

    #[test]
    fn pass_plain() {
        assert_eq!(pass("a\x1b[31mb"), "a\x1b[31mb");
    }

    /// The passthrough sequences taken off, and the ESCs of each made one
    fn unpass(s: &str) -> String {
        s.split("\x1bPtmux;")
            .filter(|p| !p.is_empty())
            .map(|p| {
                p.strip_suffix("\x1b\\")
                    .unwrap()
                    .replace("\x1b\x1b", "\x1b")
            })
            .collect()
    }

    #[test]
    fn pass_splits() {
        let apc = format!("\x1b_Gq=2,m=1;{}\x1b\\", "A".repeat(4096));
        let all = apc.repeat(300);
        let p = pass(&all);
        let parts: Vec<&str> = p.split("\x1bPtmux;").filter(|p| !p.is_empty()).collect();
        assert!(parts.len() > 1, "{}", parts.len());
        for part in &parts {
            assert!(part.len() - 2 <= DCS_MAX, "{}", part.len());
            // whole sequences in each
            assert!(part.ends_with("\x1b\x1b\\\x1b\\"));
        }
        assert_eq!(unpass(&p), all);
    }

    #[test]
    fn parse_display_ok() {
        assert_eq!(
            parse_display("ghostty 1.2.0|256,RGB,title|off\n"),
            Some(Client {
                name: "ghostty".into(),
                version: Some("1.2.0".into()),
                passthrough: "off".into(),
            })
        );
        assert_eq!(
            parse_display("iTerm2 3.7.10|RGB|on").map(|c| c.name),
            Some("iTerm2".into())
        );
        let c = parse_display("libghostty|RGB|on").unwrap();
        assert_eq!((c.name.as_str(), c.version), ("libghostty", None));
    }

    #[test]
    fn parse_display_rejects() {
        assert_eq!(parse_display("ghostty 1.2.0|256,title|off"), None);
        assert_eq!(parse_display("xterm-256color|RGB|on"), None);
        assert_eq!(parse_display("ghostty 1.2.0|RGB"), None);
        assert_eq!(parse_display(""), None);
    }

    /// A tmux which writes its arguments to log, and tells `own` to
    /// show-options
    fn fake_tmux(dir: &Path, own: &str) -> (String, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(dir).unwrap();
        let log = dir.join("log");
        let _ = std::fs::remove_file(&log);
        std::fs::write(dir.join("own"), own).unwrap();
        let tmux = dir.join("tmux");
        std::fs::write(
            &tmux,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\ncase $1 in show-options) cat '{}';; esac\n",
                log.display(),
                dir.join("own").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&tmux, std::fs::Permissions::from_mode(0o755)).unwrap();
        (tmux.to_str().unwrap().into(), log)
    }

    fn lines(log: &Path) -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    #[test]
    fn passthrough_restores() {
        let dir = std::env::temp_dir().join(format!("ansitext-image-tmux-{}", std::process::id()));
        let (tmux, log) = fake_tmux(&dir.join("a"), "all\n");
        let p = Passthrough::enable(&tmux, "%1", "off");
        assert!(p.changed());
        drop(p);
        assert_eq!(
            lines(&log),
            [
                "show-options -pqv -t %1 allow-passthrough",
                "set-option -p -t %1 allow-passthrough on",
                "set-option -p -t %1 allow-passthrough all",
            ]
        );
        let (tmux, log) = fake_tmux(&dir.join("b"), "");
        let mut p = Passthrough::enable(&tmux, "%1", "0");
        p.restore();
        p.restore();
        drop(p);
        assert_eq!(
            lines(&log).last().map(String::as_str),
            Some("set-option -pu -t %1 allow-passthrough")
        );
        assert_eq!(lines(&log).len(), 3);
        let (tmux, log) = fake_tmux(&dir.join("c"), "");
        let p = Passthrough::enable(&tmux, "%1", "on");
        assert!(!p.changed());
        drop(p);
        assert!(lines(&log).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_through_answered() {
        use std::io::{Read, Write};
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, mut master) = pty();
        let t = std::thread::spawn(move || {
            let mut got = Vec::new();
            let mut buf = [0; 4096];
            while !(got.ends_with(b"\x1b\x1b\\\x1b\\") && got.windows(6).any(|w| w == b"f=100;")) {
                match master.read(&mut buf) {
                    Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                    _ => break,
                }
            }
            let _ = master.write_all(b"\x1b_Gi=31;OK\x1b\\\x1b_Gi=32;ENOENT:x\x1b\\");
            (got, master)
        });
        let r = probe_through(&tty, Duration::from_secs(2));
        drop(tty);
        let (got, _master) = t.join().unwrap();
        assert!(got.starts_with(b"\x1bPtmux;\x1b\x1b_Gi=31,"), "{got:?}");
        assert_eq!(r, Some((true, false)));
    }

    #[test]
    fn probe_through_silent() {
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, _master) = pty();
        assert_eq!(probe_through(&tty, Duration::from_millis(200)), None);
    }
}
