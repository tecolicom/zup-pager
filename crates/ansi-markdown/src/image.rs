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
    /// How the images are sent
    pub way: ansi_image::Way,
    /// The images sent once (`way.once`), kept for the caller to send
    pub queue: ansi_image::Queue,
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

/// What joins the lines kept in one pane (intact=image)
const GROUP_SEP: char = '\x1d';

/// `\h` of Perl
fn is_h(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

/// An image of a line which is an image and nothing else: its URL, and
/// the size of an `<img>` (pixels of CSS) when it has one
#[derive(Debug, PartialEq)]
pub(crate) struct ImageRef {
    pub url: String,
    pub size: Option<(Option<f64>, Option<f64>)>,
    /// an `<img>`, whose attributes of pandoc are not looked at
    pub html: bool,
}

/// The image of a line which is an image alone (md.pm image_blocks): a
/// Markdown image, alone or as a link, with the attributes of pandoc,
/// or an HTML `<img>` with only `<p>`, `<div>`, `<a>` or `<center>`
/// around it.
pub(crate) fn image_line(line: &str) -> Option<ImageRef> {
    let t = line.trim_matches(is_h);
    markdown_image(t).or_else(|| html_image(t))
}

/// `\[?!\[(?:$LT)?\]\(<?(?<url>[^>)\s\n]+)>?\)(?:$ATTRIBUTES)?(?:\]\([^)\n]*\)(?:$ATTRIBUTES)?)?`
fn markdown_image(t: &str) -> Option<ImageRef> {
    let t = t.strip_prefix('[').unwrap_or(t);
    let t = t.strip_prefix("![")?;
    let t = skip_link_text(t)?;
    let t = t.strip_prefix("](")?;
    let t = t.strip_prefix('<').unwrap_or(t);
    let end = t
        .find(|c: char| c == '>' || c == ')' || c.is_whitespace())
        .unwrap_or(t.len());
    if end == 0 {
        return None;
    }
    let url = &t[..end];
    let t = &t[end..];
    let t = t.strip_prefix('>').unwrap_or(t);
    let mut t = t.strip_prefix(')')?;
    t = skip_attributes(t).unwrap_or(t);
    if let Some(r) = t.strip_prefix("](") {
        let close = r.find(')')?;
        t = &r[close + 1..];
        t = skip_attributes(t).unwrap_or(t);
    }
    t.is_empty().then(|| ImageRef {
        url: url.to_string(),
        size: None,
        html: false,
    })
}

/// `(?:$LT)?\]`: the text of a link, up to its `]` (not taken): code
/// spans, escapes, and characters but `` ` ``, `\` and `]`
fn skip_link_text(t: &str) -> Option<&str> {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b']' => return Some(&t[i..]),
            b'\\' => {
                // `\.`: any character but a newline
                let c = t[i + 1..].chars().next()?;
                i += 1 + c.len_utf8();
            }
            b'`' => i += 1 + t[i + 1..].find('`')? + 1,
            _ => i += t[i..].chars().next()?.len_utf8(),
        }
    }
    None
}

/// `$ATTRIBUTES` of md.pm: `{#id .class key="value"}`, `{-}`; what is
/// after them, or none
fn skip_attributes(t: &str) -> Option<&str> {
    let mut r = t.strip_prefix('{')?.trim_start_matches(is_h);
    let mut first = true;
    loop {
        if let Some(rest) = r.strip_prefix('}') {
            return (!first).then_some(rest);
        }
        if !first {
            let n = r.len() - r.trim_start_matches(is_h).len();
            if n == 0 {
                return None;
            }
            r = &r[n..];
            if let Some(rest) = r.strip_prefix('}') {
                return Some(rest);
            }
        }
        r = skip_attribute(r)?;
        first = false;
    }
}

/// `-|[#.][^\s{}"'=]++|[\w:.-]++=(?:"[^"\n]*+"|'[^'\n]*+'|[^\s{}"']++)`
fn skip_attribute(r: &str) -> Option<&str> {
    let not_in = |c: char, set: &str| !c.is_whitespace() && !set.contains(c);
    if let Some(rest) = r.strip_prefix('-')
        && rest.starts_with(|c: char| is_h(c) || c == '}')
    {
        return Some(rest);
    }
    if let Some(rest) = r.strip_prefix(['#', '.']) {
        let n = rest.find(|c| !not_in(c, "{}\"'=")).unwrap_or(rest.len());
        return (n > 0).then(|| &rest[n..]);
    }
    let n = r
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || matches!(c, ':' | '.' | '-')))
        .unwrap_or(r.len());
    let rest = r[n..].strip_prefix('=').filter(|_| n > 0)?;
    for q in ['"', '\''] {
        if let Some(v) = rest.strip_prefix(q) {
            let close = v.find(q)?;
            return Some(&v[close + 1..]);
        }
    }
    let m = rest.find(|c| !not_in(c, "{}\"'")).unwrap_or(rest.len());
    (m > 0).then(|| &rest[m..])
}

/// `(?:<(?:p|div|a|center)\b[^>\n]*>\h*)*<img\b(?<attr>[^>\n]*)>(?:\h*</(?:p|div|a|center)>)*`
fn html_image(t: &str) -> Option<ImageRef> {
    let tag_of = |t: &str, open: &str| -> Option<usize> {
        ["p", "div", "a", "center"].iter().find_map(|name| {
            let r = t.strip_prefix(open)?.strip_prefix(name)?;
            // \b
            (!r.starts_with(|c: char| c.is_alphanumeric() || c == '_')).then(|| t.len() - r.len())
        })
    };
    let mut t = t;
    while let Some(n) = tag_of(t, "<") {
        let close = t[n..].find('>')?;
        t = t[n + close + 1..].trim_start_matches(is_h);
    }
    let r = t.strip_prefix("<img")?;
    if r.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let close = r.find('>')?;
    let attr = &r[..close];
    let mut t = &r[close + 1..];
    loop {
        let s = t.trim_start_matches(is_h);
        match tag_of(s, "</") {
            Some(n) if s[n..].starts_with('>') => t = &s[n + 1..],
            _ => break,
        }
    }
    if !t.is_empty() {
        return None;
    }
    let url = html_attr(attr, "src", false)?;
    let num = |name| {
        html_attr(attr, name, true).and_then(|v| {
            let v = v.strip_suffix("px").unwrap_or(&v).to_string();
            v.parse::<f64>().ok()
        })
    };
    let (w, h) = (num("width"), num("height"));
    Some(ImageRef {
        url,
        size: (w.is_some() || h.is_some()).then_some((w, h)),
        html: true,
    })
}

/// The value of an attribute of a tag, without the case of its name.
/// `number`: `(?<![-\w])NAME\h*=\h*(["']?)\h*(\d+(?:\.\d+)?)(?:px)?\h*\1(?=[\s/>]|\z)`,
/// the number with its px; else `\bNAME\h*=\h*(?|"([^"]*)"|'([^']*)'|([^\s"'>]+))`.
fn html_attr(attr: &str, name: &str, number: bool) -> Option<String> {
    let lower = attr.to_ascii_lowercase();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(at) = lower[from..].find(name).map(|p| p + from) {
        from = at + name.len();
        let before = lower[..at].chars().next_back();
        if before.is_some_and(|c| word(c) || (number && c == '-')) {
            continue;
        }
        let r = attr[at + name.len()..].trim_start_matches(is_h);
        let Some(r) = r.strip_prefix('=') else {
            continue;
        };
        let r = r.trim_start_matches(is_h);
        if !number {
            for q in ['"', '\''] {
                if let Some(v) = r.strip_prefix(q) {
                    return v.find(q).map(|c| v[..c].to_string());
                }
            }
            let n = r
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '>'))
                .unwrap_or(r.len());
            return (n > 0).then(|| r[..n].to_string());
        }
        let (q, r) = match r.strip_prefix(['"', '\'']) {
            Some(v) => (&r[..1], v),
            None => ("", r),
        };
        let r = r.trim_start_matches(is_h);
        let digits = r
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(r.len());
        let value = &r[..digits];
        let valid = !value.is_empty()
            && !value.starts_with('.')
            && !value.ends_with('.')
            && value.matches('.').count() <= 1;
        if !valid {
            continue;
        }
        let r = &r[digits..];
        let px = r.strip_prefix("px").or_else(|| r.strip_prefix("PX"));
        let r = px.unwrap_or(r).trim_start_matches(is_h);
        let Some(r) = r.strip_prefix(q) else {
            continue;
        };
        if r.is_empty() || r.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
            return Some(value.to_string());
        }
    }
    None
}

/// The lines which may be images: out of the code blocks, the front
/// matter and the comments
pub(crate) fn candidates(doc: &crate::parse::Document) -> Vec<bool> {
    use crate::parse::BlockKind;
    let mut out = vec![true; doc.line_count()];
    for b in doc.blocks() {
        let excluded = match &b.kind {
            BlockKind::CodeBlock { .. } | BlockKind::FrontMatter => true,
            BlockKind::Html => doc.line(b.lines.start).trim_start().starts_with("<!--"),
            _ => false,
        };
        if excluded {
            for i in b.lines.clone() {
                if let Some(f) = out.get_mut(i) {
                    *f = false;
                }
            }
        }
    }
    out
}

/// md.pm heading_lines: the lines from the headings right above the
/// line `at` to it (the headings, the empty lines, and a line of an HTML
/// tag around the image), when the headings are kept with it
fn heading_lines(doc: &crate::parse::Document, s: &crate::settings::Settings, at: usize) -> usize {
    if s.keep.heading_with == 0 || !s.is_intact("image") {
        return 0;
    }
    let is_heading = |l: &str| {
        let lead = l.len() - l.trim_start_matches(' ').len();
        let r = &l[lead..];
        let n = r.len() - r.trim_start_matches('#').len();
        lead <= 3 && (1..=6).contains(&n) && (r.len() == n || r[n..].starts_with(is_h))
    };
    let is_blank = |l: &str| l.chars().all(is_h);
    let is_tag = |l: &str| {
        let t = l.trim_matches(is_h);
        t.starts_with('<') && t.ends_with('>') && !t[1..t.len() - 1].contains('>')
    };
    let mut i = at;
    // a tag right above the image
    if i > 0 && is_tag(doc.line(i - 1)) {
        i -= 1;
    }
    let mut top = None;
    loop {
        let mut j = i;
        while j > 0 && is_blank(doc.line(j - 1)) {
            j -= 1;
        }
        if j > 0 && is_heading(doc.line(j - 1)) {
            i = j - 1;
            top = Some(i);
        } else {
            break;
        }
    }
    top.map_or(0, |t| at - t)
}

/// The color of a label, as inline.rs gives it
fn paint(s: &crate::settings::Settings, label: &str, text: &str) -> String {
    if !s.is_shown(label) {
        return text.to_string();
    }
    match s
        .colormap
        .get(label)
        .filter(|spec| !spec.is_empty() && *spec != crate::colormap::HIDE)
    {
        Some(spec) => ansi_color::Painter::new(spec, &s.color)
            .map(|p| p.paint(text))
            .unwrap_or_else(|_| text.to_string()),
        None => text.to_string(),
    }
}

/// The line `at` of the document shown with the rows of its image
/// below, when it is an image alone whose file is shown: the line, as
/// it is in the color of `code_info`, and the rows, put in the middle;
/// joined by GS into one when they are kept in one pane (intact=image).
/// None when it is not shown.
pub(crate) fn image_entry(
    doc: &crate::parse::Document,
    s: &crate::settings::Settings,
    at: usize,
) -> Option<Vec<String>> {
    let im = &s.image;
    let line = doc.line(at);
    let found = image_line(line)?;
    let dir = im.dir.clone().unwrap_or_else(|| PathBuf::from("."));
    let path = local_path(&found.url, &dir)?;
    let (term_cols, term_rows) = im.room.term;
    // the fold width, or that of the terminal, and not wider than it
    let width = if s.fold { s.fold_width } else { 0 };
    let full = match (width, term_cols) {
        (0, t) => t,
        (w, 0) => w,
        (w, t) => w.min(t),
    };
    if full == 0 {
        return None;
    }
    let intact = s.is_intact("image");
    let headings = heading_lines(doc, s, at);
    // a long line of an image is folded in the pane, and takes more
    // lines than the one in the margin; they are kept with the image,
    // the headings only when there is room
    // (in the width of the terminal, or the pane, when it is not folded
    // here)
    let folded = if intact {
        let w = ansi_text::display_width(line, ansi_text::Ambiguous::Narrow, None);
        w.saturating_sub(1) / full
    } else {
        0
    };
    let above = headings + folded;
    let max_cols = ((full as f64 * 0.9) as usize).max(1);
    // md.pm image_rows: the rows of the pane, or of the terminal, but
    // the lines above kept with it
    let height = match im.pane_height {
        Some(p) => p + 1,
        None if above > 0 => term_rows,
        None => 0,
    };
    let max_rows = if height == 0 {
        0
    } else {
        let most = height as isize - ansi_image::MARGIN as isize - folded as isize;
        let mut room = most - headings as isize;
        if room < 1 {
            room = most;
        }
        if room < 1 {
            // one row at least, kept below the folded line (0 would be
            // the rows of the terminal)
            usize::from(im.pane_height.is_some() || folded > 0)
        } else {
            room as usize
        }
    };
    let room = ansi_image::Room {
        width: max_cols,
        rows: max_rows,
        ..im.room.clone()
    };
    let image = ansi_image::rows(
        &path,
        &im.types,
        found.size,
        &room,
        im.screen_cell_width,
        &im.way,
    )?;
    if let Some(send) = image.send {
        im.queue.push(send);
    }
    let rows = image.rows;
    // in the middle of the width, and of the room at its right
    let cols = rows[0].matches(ansi_image::PLACEHOLDER).count();
    // (the terminal, when the fold width is wider)
    let center = if width > 0 && width == full {
        width + im.room_right
    } else {
        full
    };
    let pad = " ".repeat(center.saturating_sub(cols) / 2);
    let indent: String = line.chars().take_while(|c| is_h(*c)).collect();
    let mut tags = line.trim_matches(is_h).to_string();
    if !found.html && s.omit.contains(&crate::settings::Omit::Attribute) {
        tags = strip_attributes(&tags);
    }
    let mut out = vec![indent + &paint(s, "code_info", &tags)];
    out.extend(rows.into_iter().map(|r| format!("{pad}{r}")));
    Some(if intact {
        vec![out.join(&GROUP_SEP.to_string())]
    } else {
        out
    })
}

/// `s/\)\K$ATTRIBUTES//g`
fn strip_attributes(t: &str) -> String {
    let mut out = String::new();
    let mut r = t;
    while let Some(p) = r.find(')') {
        out.push_str(&r[..=p]);
        r = &r[p + 1..];
        if let Some(rest) = skip_attributes(r) {
            r = rest;
        }
    }
    out.push_str(r);
    out
}
