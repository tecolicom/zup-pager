//! The images of a text: the files of their URLs (App::Greple::md::Image)
//! and those not found (md.pm `missing_image`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The images of the text: where their paths start, the types shown,
/// and the room of the terminal for them
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageSettings {
    /// The directory of the file shown, or none for the standard input,
    /// whose images are not looked for
    pub dir: Option<PathBuf>,
    /// The types of the images shown below the lines which are images:
    /// none, no images
    pub types: Vec<ansi_image::Kind>,
    /// The terminal and the size of a cell; the most columns and rows
    /// are taken for each image
    pub room: ansi_image::Room,
    /// The pixels of a cell of the screen, as the terminal tells
    pub screen_cell_width: Option<f64>,
    /// The height of a pane, when the layout gives it
    pub pane_height: Option<usize>,
    /// Columns at the right of the fold width, free of text, over which
    /// an image is centered as well (md.pm image_room)
    pub room_right: usize,
}

// the sizes are never NaN
impl Eq for ImageSettings {}

/// `^[a-z][a-z0-9+.-]*:`: a URL of a scheme
fn has_scheme(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    let mut c = scheme.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic())
        && c.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// The local file of the image of a URL, or none.  Nothing is fetched
/// from the network.
///
/// - `images/a.png`, `/path/a.png`: a path, relative to `dir`, the
///   directory of the Markdown file.
/// - `https://raw.githubusercontent.com/OWNER/REPO/BRANCH/PATH` and
///   `https://github.com/OWNER/REPO/blob/BRANCH/PATH` (or raw): PATH in
///   the work tree of the git repository which has `dir`, when one of
///   its remotes is github.com/OWNER/REPO.  The branch is not looked at.
pub fn local_path(url: &str, dir: &Path) -> Option<PathBuf> {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !has_scheme(url) {
        return Some(if url.starts_with('/') {
            PathBuf::from(url)
        } else {
            dir.join(url)
        });
    }
    let lower = url.to_ascii_lowercase();
    let tail = |prefix: &str| lower.starts_with(prefix).then(|| &url[prefix.len()..]);
    let (owner, repo, rest) = if let Some(t) = tail("https://raw.githubusercontent.com/") {
        let mut p = t.splitn(3, '/');
        (p.next()?, p.next()?, p.next()?)
    } else {
        let mut p = tail("https://github.com/")?.splitn(4, '/');
        let (o, r, how, rest) = (p.next()?, p.next()?, p.next()?, p.next()?);
        if !how.eq_ignore_ascii_case("blob") && !how.eq_ignore_ascii_case("raw") {
            return None;
        }
        (o, r, rest)
    };
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let top = git_top(&dir)?;
    if !remote_urls(&top)
        .iter()
        .any(|u| is_remote_of(u, owner, repo))
    {
        return None;
    }
    // BRANCH/PATH: the branch may have slashes, so the path is the
    // longest tail that names a file in the work tree.  No part of it
    // may go up, and the file must be in the work tree.
    let parts: Vec<String> = rest.split('/').map(percent_decode).collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || p == "." || p == ".." || p.contains('/'))
    {
        return None;
    }
    let real_top = top.canonicalize().ok()?;
    for i in 1..parts.len() {
        let mut path = top.clone();
        path.extend(&parts[i..]);
        if !path.is_file() {
            continue;
        }
        let Ok(real) = path.canonicalize() else {
            continue;
        };
        if real.starts_with(&real_top) && real != real_top {
            return Some(real);
        }
    }
    None
}

/// `github\.com[:/]OWNER/REPO(?:\.git)?/?$`, without the case
fn is_remote_of(url: &str, owner: &str, repo: &str) -> bool {
    let url = url.to_ascii_lowercase();
    let url = url.strip_suffix('/').unwrap_or(&url);
    let url = url.strip_suffix(".git").unwrap_or(url);
    let want = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    ["github.com/", "github.com:"]
        .iter()
        .any(|h| url.ends_with(&format!("{h}{want}")))
}

/// %XX made the byte it is (as a character of Latin-1, as Perl's chr)
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The top of the work tree of the git repository which has the
/// directory, found by its .git (a directory, or a file in a worktree)
fn git_top(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

/// The URLs of the remotes of a repository, from git itself (no shell)
fn remote_urls(top: &Path) -> Vec<String> {
    let Ok(out) = Command::new("git")
        .arg("-C")
        .arg(top)
        .args(["config", "--get-regexp", r"^remote\..*\.url$"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1).map(String::from))
        .collect()
}

/// An image whose file, a path in the text, is not found, for the
/// author to see: a URL is not looked at, nor is the text of the
/// standard input, which has no directory (`dir` none).  A path with %XX
/// is found in either form.
pub(crate) fn is_missing(url: &str, dir: Option<&Path>) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    if has_scheme(url) || url.starts_with('#') {
        return false;
    }
    let url = url.split(['?', '#']).next().unwrap_or_default();
    if url.is_empty() {
        return false;
    }
    let Some(path) = local_path(url, dir) else {
        return false;
    };
    let decoded = percent_decode(&path.to_string_lossy());
    !(path.exists() || Path::new(&decoded).exists())
}
