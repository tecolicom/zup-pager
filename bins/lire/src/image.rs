//! The images of Markdown (--image): whether they are shown, and what
//! the terminal and less are told for them, as mdee does with the data
//! of the images in the text (`--image-inline=data`).

use ansi_markdown::ImageSettings;
use std::io::IsTerminal;

/// The least version of less which passes the APC of an image on
/// (LESSANSIOSCCHARS with "_*", less 715)
pub const LESS_VERSION: u32 = 715;

/// The numbers of a version as far as they go: 3.6.0beta2 is 3.6.0
fn version_ge(have: &str, want: &[u32]) -> bool {
    let nums: Vec<u32> = have
        .split('.')
        .map_while(|p| {
            let d: String = p.chars().take_while(char::is_ascii_digit).collect();
            d.parse().ok()
        })
        .collect();
    for (i, w) in want.iter().enumerate() {
        let h = nums.get(i).copied().unwrap_or(0);
        if h != *w {
            return h > *w;
        }
    }
    true
}

/// Whether the terminal takes the images by the Unicode placeholders of
/// the kitty protocol, as its environment tells (mdee image_terminal,
/// without asking the terminal): herdr, Ghostty, iTerm2 3.7.3 or later,
/// and kitty
pub fn terminal(get_env: &impl Fn(&str) -> Option<String>) -> bool {
    let env = |k: &str| get_env(k).unwrap_or_default();
    if !env("HERDR_ENV").is_empty() {
        return true;
    }
    match env("TERM_PROGRAM").as_str() {
        "ghostty" => true,
        "iTerm.app" => version_ge(&env("TERM_PROGRAM_VERSION"), &[3, 7, 3]),
        _ => env("TERM") == "xterm-kitty",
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
/// with `ANSI_RS_NO_TTY`
pub fn screen_cell_width(get_env: &impl Fn(&str) -> Option<String>) -> Option<f64> {
    use std::os::fd::AsRawFd;
    if get_env("ANSI_RS_NO_TTY").is_some_and(|v| !v.is_empty()) {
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
    types: &[ansi_image::Kind],
    term: (usize, usize),
    get_env: &impl Fn(&str) -> Option<String>,
) -> ImageSettings {
    ImageSettings {
        types: types.to_vec(),
        room: ansi_image::Room {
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
/// LESSANSIOSCALLOW), added to the values of the user, or to those of
/// lire and less
pub fn less_env(get_env: &impl Fn(&str) -> Option<String>) -> Vec<(&'static str, String)> {
    let user = |k: &str| get_env(k).filter(|v| !v.is_empty());
    // that of lire, when the user has none
    let default = |k: &str| {
        crate::pager::LESS_ENV
            .iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, v)| v.to_string())
    };
    vec![
        (
            "LESSUTFCHARDEF",
            format!(
                "{},10EEEE:p",
                user("LESSUTFCHARDEF").unwrap_or_else(|| default("LESSUTFCHARDEF"))
            ),
        ),
        (
            "LESSANSIOSCCHARS",
            format!("{}_*", user("LESSANSIOSCCHARS").unwrap_or("]".into())),
        ),
        (
            "LESSANSIOSCALLOW",
            format!("{},0", user("LESSANSIOSCALLOW").unwrap_or("8".into())),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(version_ge("3.7.3", &[3, 7, 3]));
        assert!(version_ge("3.10.0", &[3, 7, 3]));
        assert!(version_ge("4", &[3, 7, 3]));
        assert!(!version_ge("3.7.2", &[3, 7, 3]));
        assert!(!version_ge("3.6.0beta2", &[3, 7, 3]));
        assert!(!version_ge("", &[3, 7, 3]));
    }

    #[test]
    fn cellsize() {
        let env = |v: &'static str| move |k: &str| (k == "TERM_CELLSIZE").then(|| v.to_string());
        assert_eq!(cell_size(&env("10x20.5")), Some((10.0, 20.5)));
        assert_eq!(cell_size(&env("0x20")), None);
        assert_eq!(cell_size(&env("10")), None);
    }
}
