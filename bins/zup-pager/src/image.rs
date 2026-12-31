//! The images of Markdown (--image): whether they are shown, how they
//! are sent, and what the terminal and less are told for them, as mdee
//! does: in the text by their data or the paths of their files, or in
//! tmux, sent once through it before the pager starts.

use ansitext_image::probe::Probe;
use ansitext_image::tmux::Passthrough;
use ansitext_image::{Form, Kind, Queue, Way};
use ansitext_markdown::ImageSettings;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

/// The least version of less which passes the APC of an image on
/// (LESSANSIOSCCHARS with "_*", less 715)
pub const LESS_VERSION: u32 = 715;

/// The least version of less which shows the placeholders as printable
/// (LESSUTFCHARDEF), enough in tmux, where the text has no APC
pub const LESS_PLACEHOLDER: u32 = 632;

/// How long the terminal is waited for
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);

/// The pager the text goes to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pager {
    None,
    /// less, and its version
    Less(u32),
    Other,
}

impl Pager {
    /// No pager, or less of the version `least` or later
    fn shows(self, least: u32) -> bool {
        match self {
            Pager::None => true,
            Pager::Less(v) => v >= least,
            Pager::Other => false,
        }
    }
}

/// The images shown: their types, how they are sent, and
/// `allow-passthrough` of tmux turned on, put back when it is dropped
#[derive(Debug)]
pub struct Images {
    pub types: Vec<Kind>,
    pub way: Way,
    pub passthrough: Option<Passthrough>,
}

/// A variable of the environment, not empty
fn set(get_env: &impl Fn(&str) -> Option<String>, k: &str) -> Option<String> {
    get_env(k).filter(|v| !v.is_empty())
}

/// The terminal is not asked under screen or Emacs, which may take the
/// queries for their own, nor on a terminal which may show them as
/// text, nor in tests (`ANSITEXT_NO_TTY`)
fn may_ask(get_env: &impl Fn(&str) -> Option<String>) -> bool {
    set(get_env, "STY").is_none()
        && set(get_env, "INSIDE_EMACS").is_none()
        && set(get_env, "ANSITEXT_NO_TTY").is_none()
        && !matches!(
            get_env("TERM").unwrap_or_default().as_str(),
            "linux" | "dumb" | ""
        )
}

fn tty() -> Option<std::fs::File> {
    std::fs::File::options()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()
}

/// The directory of the PNG made of the other types, to be sent by its
/// path: zup-UID in TMPDIR
fn cache(get_env: &impl Fn(&str) -> Option<String>) -> Option<std::path::PathBuf> {
    let base = set(get_env, "TMPDIR").unwrap_or_else(|| "/tmp".into());
    ansitext_image::cache_dir(std::path::Path::new(&base), "zup")
}

/// Whether the images of `types` are shown, and how: not to a file
/// (`output_file`) or what is not a terminal or a pipe.  The terminal,
/// or tmux, is asked only for Markdown (`markdown`); otherwise the
/// environment tells, as before.
///
/// - In tmux, the terminal outside, as tmux tells it (`ZUP_TMUX` in
///   tests: NAME:VERSION:GRAPHICS:FILE), and asked through it when the
///   output is the terminal; `allow-passthrough` is turned on for the
///   pane meanwhile.  The images are sent once, by their files when the
///   terminal reads them, with less 632 or later.
/// - Elsewhere, the terminal as it answers (`ZUP_PROBE` in tests),
///   believed before the environment, with less 715 or later.  The
///   images are in the text by their files when it reads them, but not
///   in herdr, or as `inline` says.
pub fn images(
    types: &[Kind],
    inline: Option<Form>,
    pager: Pager,
    markdown: bool,
    output_file: bool,
    get_env: &impl Fn(&str) -> Option<String>,
) -> Option<Images> {
    if output_file || !output_shows() {
        return None;
    }
    let shown = |way: Way, passthrough: Option<Passthrough>| {
        Some(Images {
            types: types.to_vec(),
            way,
            passthrough,
        })
    };
    if !markdown {
        if !(pager.shows(LESS_VERSION) && ansitext_image::terminal::by_env(get_env)) {
            return None;
        }
        return shown(Way::default(), None);
    }
    if set(get_env, "TMUX").is_some() {
        let (outside, passthrough) = in_tmux(get_env)?;
        if !ansitext_image::terminal::draws_in_tmux(&outside) {
            return None;
        }
        if !pager.shows(LESS_PLACEHOLDER) {
            return None;
        }
        let way = Way {
            form: if outside.file { Form::File } else { Form::Data },
            once: true,
            tmux: true,
            cache: outside.file.then(|| cache(get_env)).flatten(),
            ..Way::default()
        };
        return shown(way, passthrough);
    }
    // screen does not pass the images on, and the variables which tell the
    // terminal outside are inherited in it
    if set(get_env, "STY").is_some() {
        return None;
    }
    let probe = match get_env("ZUP_PROBE") {
        Some(f) => Probe::from_fields(&f),
        None if may_ask(get_env) && std::io::stdout().is_terminal() => {
            tty().and_then(|t| ansitext_image::probe::probe(&t, PROBE_TIMEOUT))
        }
        None => None,
    };
    if !ansitext_image::terminal::draws(probe.as_ref(), get_env) {
        return None;
    }
    if !pager.shows(LESS_VERSION) {
        return None;
    }
    let reads = probe.is_some_and(|p| p.file) && set(get_env, "HERDR_ENV").is_none();
    let form = inline.unwrap_or(if reads { Form::File } else { Form::Data });
    let way = Way {
        form,
        cache: (form == Form::File).then(|| cache(get_env)).flatten(),
        ..Way::default()
    };
    shown(way, None)
}

/// The terminal outside of tmux, and `allow-passthrough` turned on, or
/// none when no images are shown
fn in_tmux(get_env: &impl Fn(&str) -> Option<String>) -> Option<(Probe, Option<Passthrough>)> {
    if let Some(f) = get_env("ZUP_TMUX") {
        return Some((Probe::from_fields(&f)?, None));
    }
    if !may_ask(get_env) {
        return None;
    }
    let pane = set(get_env, "TMUX_PANE")?;
    let client = ansitext_image::tmux::display(&pane)?;
    let passthrough = Passthrough::enable("tmux", &pane, &client.passthrough);
    if passthrough.changed() {
        catch_signals();
    }
    // herdr takes images only with kitty_graphics
    let mut outside = Probe {
        graphics: !client.name.eq_ignore_ascii_case("libghostty"),
        name: Some(client.name),
        version: client.version,
        file: false,
    };
    if std::io::stdout().is_terminal()
        && let Some((graphics, file)) =
            tty().and_then(|t| ansitext_image::tmux::probe_through(&t, PROBE_TIMEOUT))
    {
        outside.graphics = graphics;
        outside.file = file;
    }
    Some((outside, passthrough.changed().then_some(passthrough)))
}

/// The signal caught while `allow-passthrough` is to be put back
static CAUGHT: AtomicI32 = AtomicI32::new(0);

extern "C" fn caught(sig: libc::c_int) {
    CAUGHT.store(sig, Ordering::SeqCst);
}

/// SIGINT, SIGTERM and SIGHUP are caught, to put `allow-passthrough`
/// back before zup ends by them (see `check_signal`)
fn catch_signals() {
    for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only stores the number
        unsafe { libc::signal(s, caught as *const () as libc::sighandler_t) };
    }
}

/// After a signal caught, `allow-passthrough` is put back, and zup
/// ends by the signal
pub fn check_signal(images: &mut Option<Images>) {
    let sig = CAUGHT.swap(0, Ordering::SeqCst);
    if sig == 0 {
        return;
    }
    if let Some(p) = images.as_mut().and_then(|i| i.passthrough.as_mut()) {
        p.restore();
    }
    // SAFETY: the default action of the signal, taken
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

/// Sends the images kept to be sent once: to the terminal, or to the
/// file of `ZUP_TTY` in tests; nothing with `ANSITEXT_NO_TTY` alone
pub fn send_queued(images: &Images, queue: &Queue, get_env: &impl Fn(&str) -> Option<String>) {
    let sends = queue.take();
    if sends.is_empty() {
        return;
    }
    let out = match set(get_env, "ZUP_TTY") {
        Some(f) => std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(f)
            .ok(),
        None if set(get_env, "ANSITEXT_NO_TTY").is_none() => tty(),
        None => None,
    };
    if let Some(mut out) = out {
        let _ = ansitext_image::send(&mut out, &sends, images.way.tmux);
    }
}

/// Whether the standard output is the terminal or a pipe, which may go
/// to a pager: not a file, where the rows would stay without the image
pub fn output_shows() -> bool {
    use std::os::unix::fs::FileTypeExt;
    let out = std::io::stdout();
    if out.is_terminal() {
        return true;
    }
    // the file of the standard output, by its descriptor
    let fd = std::os::fd::AsFd::as_fd(&out);
    let Ok(file) = fd.try_clone_to_owned().map(std::fs::File::from) else {
        return false;
    };
    file.metadata().is_ok_and(|m| m.file_type().is_fifo())
}

/// The size of a cell of `TERM_CELLSIZE` (WxH, of positive numbers)
pub fn cell_size(get_env: &impl Fn(&str) -> Option<String>) -> Option<(f64, f64)> {
    let v = get_env("TERM_CELLSIZE")?;
    let (w, h) = v.split_once('x')?;
    let (w, h): (f64, f64) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// The pixels of a cell of the screen in width, as the terminal tells
/// (TIOCGWINSZ of /dev/tty), for the resolution of the image sent; not
/// with `ANSITEXT_NO_TTY`
pub fn screen_cell_width(get_env: &impl Fn(&str) -> Option<String>) -> Option<f64> {
    use std::os::fd::AsRawFd;
    if get_env("ANSITEXT_NO_TTY").is_some_and(|v| !v.is_empty()) {
        return None;
    }
    let tty = std::fs::File::open("/dev/tty").ok()?;
    let mut ws = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCGWINSZ fills a winsize of the descriptor, which is open
    let ok = unsafe { libc::ioctl(tty.as_raw_fd(), libc::TIOCGWINSZ, &mut ws) } == 0;
    (ok && ws.ws_col > 0 && ws.ws_xpixel > 0)
        .then(|| f64::from(ws.ws_xpixel) / f64::from(ws.ws_col))
}

/// The settings of the images of a text shown: the types, the terminal,
/// and the size of its cells
pub fn settings(
    images: &Images,
    term: (usize, usize),
    get_env: &impl Fn(&str) -> Option<String>,
) -> ImageSettings {
    ImageSettings {
        types: images.types.clone(),
        way: images.way.clone(),
        room: ansitext_image::Room {
            term,
            cell: cell_size(get_env),
            ..Default::default()
        },
        screen_cell_width: screen_cell_width(get_env),
        ..Default::default()
    }
}

/// What less is given to show the images: the placeholder printable
/// (LESSUTFCHARDEF), and the APC passed on (LESSANSIOSCCHARS and
/// LESSANSIOSCALLOW) when they are in the text (`apc`), added to the
/// values of the user, or to those of zup and less
pub fn less_env(
    get_env: &impl Fn(&str) -> Option<String>,
    apc: bool,
) -> Vec<(&'static str, String)> {
    let user = |k: &str| get_env(k).filter(|v| !v.is_empty());
    // that of zup, when the user has none
    let default = |k: &str| {
        crate::pager::LESS_ENV
            .iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, v)| v.to_string())
    };
    let mut env = vec![(
        "LESSUTFCHARDEF",
        format!(
            "{},10EEEE:p",
            user("LESSUTFCHARDEF").unwrap_or_else(|| default("LESSUTFCHARDEF"))
        ),
    )];
    if !apc {
        return env;
    }
    env.extend([
        (
            "LESSANSIOSCCHARS",
            format!("{}_*", user("LESSANSIOSCCHARS").unwrap_or("]".into())),
        ),
        (
            "LESSANSIOSCALLOW",
            format!("{},0", user("LESSANSIOSCALLOW").unwrap_or("8".into())),
        ),
    ]);
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cellsize() {
        let env = |v: &'static str| move |k: &str| (k == "TERM_CELLSIZE").then(|| v.to_string());
        assert_eq!(cell_size(&env("10x20.5")), Some((10.0, 20.5)));
        assert_eq!(cell_size(&env("0x20")), None);
        assert_eq!(cell_size(&env("10")), None);
    }
}
