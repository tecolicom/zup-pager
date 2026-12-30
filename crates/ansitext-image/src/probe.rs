//! Asking the terminal what it is and what it takes, in one round trip,
//! as Text::ANSI::Image `probe` does: its name and version (XTVERSION),
//! whether it takes the images of the kitty graphics protocol (a query
//! of an image sent in it), and whether it reads a file of this machine
//! by its path (a query of a file made for it), which it does not on
//! another one.  The replies end with that of DA1, which every terminal
//! gives.

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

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

/// A PNG of a pixel, for the query of a file: iTerm2 reads nothing
/// else by its path
const PIXEL: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC";

fn unbase64(s: &str) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut n, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let Some(v) = T.iter().position(|t| *t == c) else {
            continue;
        };
        n = (n << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    out
}

/// The modes of the terminal being asked, and its descriptor, for the
/// handler of the signals
static SAVED: AtomicPtr<libc::termios> = AtomicPtr::new(std::ptr::null_mut());
static SAVED_FD: AtomicI32 = AtomicI32::new(-1);
const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
/// The handlers which were there, of each of SIGNALS
static BEFORE: [AtomicUsize; 3] = [const { AtomicUsize::new(libc::SIG_DFL) }; 3];
/// A signal came: the wait ends
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// The modes put back, and the signal taken as it would have been: by
/// the handler which was there, ignored, or by its default action
extern "C" fn on_signal(sig: libc::c_int) {
    let t = SAVED.load(Ordering::SeqCst);
    INTERRUPTED.store(true, Ordering::SeqCst);
    let Some(i) = SIGNALS.iter().position(|s| *s == sig) else {
        return;
    };
    let before = BEFORE[i].load(Ordering::SeqCst);
    // SAFETY: tcsetattr, tcflush, signal and raise are
    // async-signal-safe, the modes are those saved, which live until
    // they are taken back, and a handler which was there is a function
    // of a signal
    unsafe {
        if !t.is_null() {
            let fd = SAVED_FD.load(Ordering::SeqCst);
            libc::tcsetattr(fd, libc::TCSANOW, t);
            libc::tcflush(fd, libc::TCIFLUSH);
        }
        match before {
            libc::SIG_IGN => {}
            libc::SIG_DFL => {
                libc::signal(sig, libc::SIG_DFL);
                libc::raise(sig);
            }
            f => {
                let f: extern "C" fn(libc::c_int) = std::mem::transmute(f);
                f(sig);
            }
        }
    }
}

/// Writes `query` to the terminal and reads what it answers, until
/// `done` says that it is all or for `timeout`.  On a terminal, echo and
/// the input by lines are off meanwhile, and are put back, with the
/// input not read thrown away, at the end and on SIGINT, SIGTERM and
/// SIGHUP.
pub fn ask(tty: &File, query: &[u8], timeout: Duration, done: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    use std::io::{Read, Write};
    let fd = tty.as_raw_fd();
    // SAFETY: a termios is filled by tcgetattr
    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    let term = unsafe { libc::tcgetattr(fd, &mut old) } == 0;
    let mut handlers = Vec::new();
    if term {
        SAVED_FD.store(fd, Ordering::SeqCst);
        SAVED.store(Box::into_raw(Box::new(old)), Ordering::SeqCst);
        INTERRUPTED.store(false, Ordering::SeqCst);
        for (i, s) in SIGNALS.into_iter().enumerate() {
            // SAFETY: the handler does only what is safe in it
            let h = unsafe { libc::signal(s, on_signal as *const () as libc::sighandler_t) };
            BEFORE[i].store(h, Ordering::SeqCst);
            handlers.push((s, h));
        }
        let mut raw = old;
        raw.c_lflag &= !(libc::ECHO | libc::ICANON);
        raw.c_cc[libc::VMIN] = 1;
        raw.c_cc[libc::VTIME] = 0;
        // SAFETY: the modes of an open terminal
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) };
    }
    let mut got = Vec::new();
    if (&*tty).write_all(query).is_ok() {
        let end = Instant::now() + timeout;
        let mut buf = [0; 4096];
        while !done(&got) && !INTERRUPTED.load(Ordering::SeqCst) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let mut p = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one pollfd; a while at a time, for a signal
            // taken by another thread
            let r = unsafe {
                libc::poll(
                    &mut p,
                    1,
                    left.as_micros().div_ceil(1000).min(50) as libc::c_int,
                )
            };
            if r < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            if r == 0 {
                // the time left is looked at again
                continue;
            }
            if r < 0 {
                break;
            }
            match (&*tty).read(&mut buf) {
                Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                _ => break,
            }
        }
    }
    if term {
        // SAFETY: the modes saved, of the same terminal
        // not TCSAFLUSH, which waits until the output has gone
        unsafe {
            libc::tcsetattr(fd, libc::TCSANOW, &old);
            libc::tcflush(fd, libc::TCIFLUSH);
        }
        for (s, h) in handlers {
            // SAFETY: the handler which was there
            unsafe { libc::signal(s, h) };
        }
        let t = SAVED.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if !t.is_null() {
            // SAFETY: made by Box::into_raw above, and no longer seen
            drop(unsafe { Box::from_raw(t) });
        }
    }
    got
}

static SERIAL: AtomicU32 = AtomicU32::new(0);

/// A PNG of a pixel in a file of its own, for a query: removed when it
/// is dropped
pub(crate) struct Pixel(pub std::path::PathBuf);

impl Pixel {
    /// A file made anew, for the user alone, of a name not known before
    /// (the time in it), so that no file nor link put there is written
    pub(crate) fn new() -> Option<Pixel> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        for _ in 0..16 {
            let n = SERIAL.fetch_add(1, Ordering::Relaxed);
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let path = std::env::temp_dir().join(format!(
                "tty-graphics-protocol-{}-{n}-{t:08x}.png",
                std::process::id()
            ));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(mut f) => {
                    let pixel = Pixel(path);
                    f.write_all(&unbase64(PIXEL)).ok()?;
                    return Some(pixel);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Pixel {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Asks the terminal (see the module), for `timeout`: none when it does
/// not answer
pub fn probe(tty: &File, timeout: Duration) -> Option<Probe> {
    let pixel = Pixel::new()?;
    let got = ask(tty, queries(&pixel.0).as_bytes(), timeout, da1_end);
    drop(pixel);
    replies(&got)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use std::os::fd::FromRawFd;
    use std::sync::Mutex;

    /// the terminals are asked one at a time: the handlers of the
    /// signals are of the process
    pub(crate) static PTY: Mutex<()> = Mutex::new(());

    /// A pty: the terminal and the other side
    pub(crate) fn pty() -> (File, File) {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty fills the two descriptors
        let r = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(r, 0);
        // SAFETY: both are open and ours
        unsafe { (File::from_raw_fd(slave), File::from_raw_fd(master)) }
    }

    fn lflag(f: &File) -> libc::tcflag_t {
        // SAFETY: a termios is filled by tcgetattr
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        assert_eq!(unsafe { libc::tcgetattr(f.as_raw_fd(), &mut t) }, 0);
        t.c_lflag
    }

    /// The other side reads the queries up to DA1, and answers.  It is
    /// given back, not closed, which would throw away the reply not read.
    fn answer(mut master: File, reply: &'static [u8]) -> std::thread::JoinHandle<(Vec<u8>, File)> {
        use std::io::{Read, Write};
        std::thread::spawn(move || {
            let mut got = Vec::new();
            let mut buf = [0; 4096];
            // it ends when the terminal is closed
            while !got.ends_with(b"\x1b[c") {
                match master.read(&mut buf) {
                    Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                    _ => return (got, master),
                }
            }
            let _ = master.write_all(reply);
            (got, master)
        })
    }

    fn left() -> Vec<String> {
        let prefix = format!("tty-graphics-protocol-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with(&prefix))
            .collect()
    }

    #[test]
    fn probe_answered() {
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, master) = pty();
        let t = answer(
            master,
            b"\x1bP>|ghostty 1.2.0\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[?62c",
        );
        let p = probe(&tty, Duration::from_secs(2));
        drop(tty);
        let (got, _master) = t.join().unwrap();
        assert!(got.starts_with(b"\x1b[>0q"));
        assert_eq!(p, named("ghostty", Some("1.2.0"), true, false));
    }

    #[test]
    fn probe_silent() {
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, _master) = pty();
        let start = Instant::now();
        assert_eq!(probe(&tty, Duration::from_millis(300)), None);
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(300), "{took:?}");
        assert!(took < Duration::from_millis(800), "{took:?}");
    }

    #[test]
    fn probe_restores_termios() {
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, master) = pty();
        let before = lflag(&tty);
        assert_ne!(before & libc::ECHO, 0);
        let t = answer(master, b"\x1b[?62c");
        let p = probe(&tty, Duration::from_secs(2));
        let after = lflag(&tty);
        drop(tty);
        t.join().unwrap();
        assert!(p.is_some());
        assert_eq!(after, before);
        assert_eq!(left(), Vec::<String>::new());
    }

    static HUPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    extern "C" fn count_hup(_: libc::c_int) {
        HUPS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn ask_keeps_the_handler() {
        let _l = PTY.lock().unwrap_or_else(|e| e.into_inner());
        let (tty, _master) = pty();
        // SAFETY: the handler only counts
        let old =
            unsafe { libc::signal(libc::SIGHUP, count_hup as *const () as libc::sighandler_t) };
        let t = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            // SAFETY: a signal to this process
            unsafe { libc::kill(libc::getpid(), libc::SIGHUP) };
        });
        let before = lflag(&tty);
        let start = Instant::now();
        ask(&tty, b"?", Duration::from_secs(1), |_| false);
        t.join().unwrap();
        // the handler which was there took it, and the wait ended
        assert_eq!(HUPS.load(Ordering::SeqCst), 1);
        assert!(
            start.elapsed() < Duration::from_millis(800),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(lflag(&tty), before);
        // SAFETY: the handler which was there before the test
        unsafe { libc::signal(libc::SIGHUP, old) };
    }

    #[test]
    fn pixel_of_its_own() {
        use std::os::unix::fs::PermissionsExt;
        let p = Pixel::new().unwrap();
        let q = Pixel::new().unwrap();
        assert_ne!(p.0, q.0);
        let mode = std::fs::metadata(&p.0).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(
            p.0.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("tty-graphics-protocol-")
        );
    }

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
