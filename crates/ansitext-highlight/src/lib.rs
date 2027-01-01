//! Syntax highlighting by the rules of Text::ANSI::Highlight: by
//! irosashi with the grammars in this crate, or by the skylighting
//! command.

#![forbid(unsafe_code)]

mod grammars;
mod irosashi;

use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub use irosashi::Irosashi;

/// The name of a highlighter which is not there
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// A highlighter of texts in a language
pub trait Highlighter: Send + Sync {
    /// The name of the language for the highlighter, or none when it
    /// does not know it
    fn language(&self, name: &str) -> Option<String>;
    /// The text in colors, or none when it is not colored
    fn highlight(&self, language: &str, text: &str) -> Option<String>;
    /// Whether it colors the text around the code of Markdown, as
    /// Markdown
    fn markdown(&self) -> bool {
        false
    }
}

/// The number of colors of skylighting (`-C`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyColors {
    C16,
    C256,
    True,
}

/// The skylighting command: `skylighting -f ansi -r -C N (-S STYLE | -t
/// THEME) -s LANG`
#[derive(Clone, Debug)]
pub struct Skylighting {
    pub colors: SkyColors,
    /// The style: one of skylighting, ajisai or hydrangea, or a theme
    /// file; the default one of the background without it
    pub style: Option<String>,
    /// Whether the background of the terminal is dark
    pub dark: bool,
}

/// The largest file to color
pub const MAX_SIZE: usize = 256 * 1024;

/// Other names of the languages (`%ALIAS` of Text::ANSI::Highlight)
const ALIAS: &[(&str, &str)] = &[
    ("pl", "perl"),
    ("pm", "perl"),
    ("t", "perl"),
    ("psgi", "perl"),
    ("cpanfile", "perl"),
    ("sh", "bash"),
    ("shell", "bash"),
    ("ksh", "bash"),
    ("dash", "bash"),
    ("bashrc", "bash"),
    ("profile", "bash"),
    ("py", "python"),
    ("python3", "python"),
    ("rb", "ruby"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("node", "javascript"),
    ("jsx", "javascriptreact"),
    ("ts", "typescript"),
    ("tsx", "typescriptreact"),
    ("yml", "yaml"),
    ("h", "c"),
    ("c++", "cpp"),
    ("cc", "cpp"),
    ("cxx", "cpp"),
    ("hpp", "cpp"),
    ("hh", "cpp"),
    ("c#", "cs"),
    ("csharp", "cs"),
    ("objective-c", "objectivec"),
    ("m", "objectivec"),
    ("rs", "rust"),
    ("hs", "haskell"),
    ("kt", "kotlin"),
    ("md", "markdown"),
    ("mkd", "markdown"),
    ("mk", "makefile"),
    ("make", "makefile"),
    ("gnumakefile", "makefile"),
    ("tex", "latex"),
    ("htm", "html"),
    ("el", "commonlisp"),
    ("lisp", "commonlisp"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("erl", "erlang"),
    ("patch", "diff"),
    ("conf", "ini"),
    ("cfg", "ini"),
    ("tclsh", "tcl"),
];

/// The names of interpreters which are not those of a language
const INTERPRETER: &[(&str, &str)] = &[
    ("node", "javascript"),
    ("tclsh", "tcl"),
    ("ksh", "bash"),
    ("dash", "bash"),
];

/// The languages of skylighting 0.15 (`%LANGUAGE` of the skylighting
/// module)
const LANGUAGES: &str = "
    abc abnf actionscript ada agda apache asciidoc asn1 asp ats awk bash
    bibtex boo c cabal changelog clojure cmake cobol coffee coldfusion
    comments commonlisp context cpp crystal cs css csv curry d dart
    debiancontrol default desktop diff djangotemplate dockerfile dosbat
    dot doxygen doxygenlua dtd eiffel elixir elixireex elixirheex elm
    email erlang fasm fortranfixed fortranfree fsharp gap gcc gdscript
    gleam glsl gnuassembler go gpr graphql groovy haml hamlet haskell
    haxe html idl idris ini isocpp j java javadoc javascript
    javascriptreact jinja jira json jsp julia k kotlin latex lex
    lilypond literatecurry literatehaskell llvm logfile lua m4 makefile
    mandoc mathematica matlab maxima mediawiki mermaid meson metafont
    mips modelines modula2 modula3 monobasic mustache nasm nginx nim
    ninja nix noweb objectivec objectivecpp ocaml ocamllex ocamlyacc
    octave odin opencl orgmode pascal perl php pike postscript povray
    powershell prolog protobuf pure purebasic purescript python q qml
    quarto r racket raku rdoc relaxng relaxngcompact rest rhtml
    rmarkdown roff rtf ruby rust sas sass scala scheme sci scss sed sgml
    sml sparql spdxcomments sql sqlmysql sqlpostgresql stan stata swift
    systemverilog tcl tcsh terraform texinfo textile tlaplus todo toml
    typescript typst verilog vhdl vue xml xorg xslt xul yacc yaml zig
    zsh
";

/// The styles of Text::ANSI::Highlight: ajisai is pygments without the
/// colors which are yellow in 16 colors, hydrangea is ajisai in light
/// colors for a dark background
const THEMES: &[(&str, &str)] = &[
    ("ajisai", include_str!("../themes/ajisai.theme")),
    ("hydrangea", include_str!("../themes/hydrangea.theme")),
];

/// The file of a theme of this crate, written in the temporary
/// directory once
fn theme_file(name: &str) -> Option<PathBuf> {
    let (_, text) = THEMES.iter().find(|(n, _)| *n == name)?;
    let dir = std::env::temp_dir().join(format!("ansitext-themes-{}", env!("CARGO_PKG_VERSION")));
    let file = dir.join(format!("{name}.theme"));
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text) {
        std::fs::create_dir_all(&dir).ok()?;
        // by another name first: another process can read it meanwhile
        let tmp = dir.join(format!("{name}.theme.{}", std::process::id()));
        std::fs::write(&tmp, text).ok()?;
        std::fs::rename(&tmp, &file).ok()?;
    }
    Some(file)
}

impl Skylighting {
    /// The options of the style: the default one of the background
    /// without a style (ajisai in 16 colors, whose colors are those of
    /// the terminal), and the theme file for a style of this crate
    fn style_options(&self) -> Option<Vec<String>> {
        let style = match &self.style {
            Some(s) => s.clone(),
            None if self.dark && self.colors != SkyColors::C16 => "hydrangea".into(),
            None => "ajisai".into(),
        };
        if let Some(file) = (!style.contains(['/', '.']))
            .then(|| theme_file(&style))
            .flatten()
        {
            return Some(vec!["-t".into(), file.to_string_lossy().into_owned()]);
        }
        let is_file = style.contains(['/', '.']) || std::path::Path::new(&style).is_file();
        Some(vec![if is_file { "-t" } else { "-S" }.into(), style])
    }
}

impl Highlighter for Skylighting {
    fn markdown(&self) -> bool {
        true
    }

    fn language(&self, name: &str) -> Option<String> {
        LANGUAGES
            .split_whitespace()
            .any(|l| l == name)
            .then(|| name.to_string())
    }

    fn highlight(&self, language: &str, text: &str) -> Option<String> {
        let colors = match self.colors {
            SkyColors::C16 => "16",
            SkyColors::C256 => "256",
            SkyColors::True => "true",
        };
        let mut child = Command::new("skylighting")
            .args(["-f", "ansi", "-r", "-C", colors])
            .args(self.style_options()?)
            .args(["-s", language])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut stdin = child.stdin.take()?;
        let input = text.to_string();
        // a thread writes, so that a large output does not stop it
        let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        let output = child.wait_with_output().ok()?;
        let _ = writer.join();
        if !output.status.success() {
            return None;
        }
        Some(clean(&String::from_utf8_lossy(&output.stdout)))
    }
}

/// The sequences of skylighting which do nothing: `\e[22;23;24m` after
/// every reset, and a reset where there is no color to reset; and the
/// sequences next to each other in one (`clean` of the skylighting
/// module)
pub fn clean(s: &str) -> String {
    let s = s.replace("\x1b[0m\x1b[22;23;24m", "\x1b[0m");
    // the resets with nothing to reset
    let mut out = String::with_capacity(s.len());
    let mut idle = true;
    for (text, sgr) in pieces(&s) {
        if text.contains('\n') {
            idle = true;
        }
        out.push_str(text);
        match sgr {
            Some("0") if idle => {}
            Some("0") => {
                out.push_str("\x1b[0m");
                idle = true;
            }
            Some(p) => {
                out.push_str(&format!("\x1b[{p}m"));
                idle = false;
            }
            None => {}
        }
    }
    // the sequences next to each other, but after a reset
    let mut merged = String::with_capacity(out.len());
    let mut pending: Option<String> = None;
    for (text, sgr) in pieces(&out) {
        if !text.is_empty() {
            if let Some(p) = pending.take() {
                merged.push_str(&format!("\x1b[{p}m"));
            }
            merged.push_str(text);
        }
        let Some(p) = sgr else { continue };
        let joinable =
            |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit() || b == b';');
        pending = match pending.take() {
            Some(acc) if joinable(p) && joinable(&acc) && acc != "0" => Some(format!("{acc};{p}")),
            Some(acc) => {
                merged.push_str(&format!("\x1b[{acc}m"));
                Some(p.to_string())
            }
            None => Some(p.to_string()),
        };
    }
    if let Some(p) = pending {
        merged.push_str(&format!("\x1b[{p}m"));
    }
    merged
}

/// The text before each SGR sequence, and the parameters of it
fn pieces(s: &str) -> Vec<(&str, Option<&str>)> {
    let mut out = vec![];
    let mut rest = s;
    loop {
        let Some(at) = rest.find("\x1b[") else {
            out.push((rest, None));
            return out;
        };
        let after = &rest[at + 2..];
        let len = after
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b';' || *b == b':')
            .count();
        if after.as_bytes().get(len) == Some(&b'm') {
            out.push((&rest[..at], Some(&after[..len])));
            rest = &after[len + 1..];
        } else {
            // not an SGR sequence: a part of the text
            let (head, tail) = rest.split_at(at + 2);
            out.push((head, None));
            rest = tail;
        }
    }
}

/// The SGR sequences without the colors of the background (40-49,
/// 100-107, and the color after 48); a sequence with nothing left is gone
pub fn no_background(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (text, sgr) in pieces(s) {
        out.push_str(text);
        let Some(param) = sgr else { continue };
        let mut input = param.split(';').peekable();
        let mut kept: Vec<&str> = vec![];
        while let Some(p) = input.next() {
            let n = if p == "38" || p == "48" {
                match input.peek() {
                    Some(&"5") => 2,
                    Some(&"2") => 4,
                    _ => 0,
                }
            } else {
                0
            };
            let color: Vec<&str> = (0..n).filter_map(|_| input.next()).collect();
            let head = p.split(':').next().unwrap_or("");
            let background = matches!(head.parse::<u32>(), Ok(40..=49 | 100..=107))
                && head.len() == if head.starts_with('1') { 3 } else { 2 };
            if background {
                continue;
            }
            kept.push(p);
            kept.extend(color);
        }
        if !kept.is_empty() || param.is_empty() {
            out.push_str(&format!("\x1b[{}m", kept.join(";")));
        }
    }
    out
}

/// The language of a script by the interpreter on its first line
pub fn interpreter(line: &str) -> Option<String> {
    let rest = line.strip_prefix("#!")?.trim_start();
    let mut words = rest.split_whitespace();
    let mut command = words.next()?;
    if command == "env" || command.ends_with("/env") {
        let mut w = words.peekable();
        while w
            .peek()
            .is_some_and(|x| x.starts_with('-') || x.contains('='))
        {
            w.next();
        }
        command = w.next()?;
    }
    let base = command.rsplit('/').next().unwrap_or(command);
    let name = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if name.is_empty() {
        return None;
    }
    Some(
        INTERPRETER
            .iter()
            .find(|(k, _)| *k == name)
            .map_or(name, |(_, v)| v)
            .to_string(),
    )
}

/// The language of a name for the highlighter: the name as it is, and
/// then the alias.  Markdown is not a language here.
pub fn language(h: &dyn Highlighter, name: &str) -> Option<String> {
    let name = name.to_lowercase();
    if name.is_empty() {
        return None;
    }
    let alias = ALIAS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
    [name.as_str()]
        .into_iter()
        .chain(alias)
        .filter(|n| *n != "markdown")
        .find_map(|n| h.language(n))
}

/// The language of a file: by its extension, its name, and the
/// interpreter on its first line
pub fn file_language(h: &dyn Highlighter, file: &str, content: &str) -> Option<String> {
    let base = file.rsplit('/').next().unwrap_or(file);
    let ext = base
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty());
    let line = content.split('\n').next().unwrap_or("");
    let interp = interpreter(line);
    ext.into_iter()
        .chain([base])
        .chain(interp.as_deref())
        .find_map(|n| language(h, n))
}

/// Whether the file is of Markdown, by its name
pub fn is_markdown(file: &str) -> bool {
    let lower = file.to_lowercase();
    [".md", ".markdown", ".mkd"]
        .iter()
        .any(|e| lower.ends_with(e))
}

/// The text for the highlighter: LF for CR LF, when every line has it.
/// None for a text which is not to be colored; else whether it had CR LF.
fn prepare(text: &str) -> Option<(String, bool)> {
    if text.is_empty() || text.contains('\x1b') {
        return None;
    }
    let crlf = text.contains("\r\n");
    let mut t = text.to_string();
    if crlf {
        if text.replace("\r\n", "").contains('\n') {
            return None;
        }
        t = text.replace("\r\n", "\n");
    }
    (!t.contains('\r')).then_some((t, crlf))
}

fn strip_sgr(s: &str) -> String {
    pieces(s).into_iter().map(|(t, _)| t).collect()
}

/// What the highlighter gave, when it is the text in colors
fn accept(color: &str, text: &str, crlf: bool) -> Option<String> {
    let mut color = color
        .trim_start_matches('\n')
        .trim_end_matches('\n')
        .to_string();
    let lead = text.len() - text.trim_start_matches('\n').len();
    if lead > 0 && lead < text.len() {
        color.insert_str(0, &text[..lead]);
    }
    let trail = text.len() - text.trim_end_matches('\n').len();
    if trail > 0 {
        color.push_str(&text[text.len() - trail..]);
    }
    if strip_sgr(&color) != text {
        return None;
    }
    // some color
    let colored = pieces(&color)
        .iter()
        .any(|(_, p)| p.is_some_and(|p| p.bytes().any(|b| (b'1'..=b'9').contains(&b))));
    if !colored {
        return None;
    }
    Some(if crlf {
        color.replace('\n', "\r\n")
    } else {
        color
    })
}

/// The content of a file in colors, without the colors of the
/// background; a Markdown file by [`markdown`].  None when it is not
/// colored: an empty one, one larger than [`MAX_SIZE`], one with an
/// escape character, one of a language which is not known, and one
/// which the highlighter does not give back as it is.
pub fn highlight_file(h: &dyn Highlighter, file: &str, content: &str) -> Option<String> {
    if content.is_empty() || content.len() > MAX_SIZE {
        return None;
    }
    if is_markdown(file) {
        return markdown(h, content);
    }
    let lang = file_language(h, file, content)?;
    color(h, &lang, content)
}

/// Whether the background of `TERM_BGCOLOR` is dark: the L of Lab
/// under 50
pub fn background_is_dark(term_bgcolor: Option<&str>) -> bool {
    term_bgcolor
        .and_then(|bg| ansitext_color::color_object(bg).ok())
        .is_some_and(|rgb| ansitext_color::luminance(rgb) < 50.0)
}

/// The highlighter of `--highlight[=NAME[:STYLE]]`: pandoc, skylighting
/// and sky are the skylighting command
pub fn highlighter(
    name: &str,
    rgb24: bool,
    term_bgcolor: Option<&str>,
) -> Result<Skylighting, Error> {
    let (name, style) = match name.split_once(':') {
        Some((n, s)) => (n, Some(s.to_string()).filter(|s| !s.is_empty())),
        None => (name, None),
    };
    match name {
        "" | "pandoc" | "skylighting" | "sky" => Ok(Skylighting {
            colors: if rgb24 {
                SkyColors::True
            } else {
                SkyColors::C256
            },
            style,
            dark: background_is_dark(term_bgcolor),
        }),
        "sourcehighlight" | "gnu" => Err(Error {
            message: format!("--highlight={name}: not supported"),
        }),
        _ => Err(Error {
            message: format!("{name}: no such highlighter"),
        }),
    }
}

/// irosashi inside, and skylighting for the languages which have no
/// grammar inside
struct Auto {
    iro: Irosashi,
    sky: Option<Skylighting>,
}

impl Highlighter for Auto {
    fn markdown(&self) -> bool {
        true
    }

    fn language(&self, name: &str) -> Option<String> {
        self.iro
            .language(name)
            .or_else(|| self.sky.as_ref()?.language(name))
    }

    fn highlight(&self, language: &str, text: &str) -> Option<String> {
        if grammars::find(language).is_some() {
            return self.iro.highlight(language, text);
        }
        self.sky.as_ref()?.highlight(language, text)
    }
}

/// The highlighter of zup of `NAME[:STYLE]`: irosashi and iro are the
/// one inside, the names of [`highlighter`] are skylighting, and no name
/// is the one inside with skylighting for the other languages.
/// `skylighting` is whether the command is there; without it there is
/// no highlighter of its names.
pub fn choose(
    name: &str,
    rgb24: bool,
    term_bgcolor: Option<&str>,
    skylighting: bool,
) -> Result<Option<Box<dyn Highlighter>>, Error> {
    let (kind, style) = name.split_once(':').unwrap_or((name, ""));
    let inside = || {
        let style = (!style.is_empty()).then(|| style.to_string());
        Irosashi::new(rgb24, style, background_is_dark(term_bgcolor))
    };
    Ok(match kind {
        "" => {
            // a style which both have
            let both = THEMES.iter().any(|(n, _)| *n == style);
            let sky = if both { name } else { "" };
            let sky = highlighter(sky, rgb24, term_bgcolor)?;
            Some(Box::new(Auto {
                iro: inside()?,
                sky: skylighting.then_some(sky),
            }))
        }
        "irosashi" | "iro" => Some(Box::new(inside()?)),
        _ => {
            let sky = highlighter(name, rgb24, term_bgcolor)?;
            skylighting.then(|| Box::new(sky) as Box<dyn Highlighter>)
        }
    })
}

/// The code of a block in colors by the info of its fence, as the code
/// in a fence is: by the name in the forms of pandoc (`{.sh}`) and by
/// the other names of the languages too, and without the colors of the
/// background; none when it is not colored
pub fn code(h: &dyn Highlighter, info: &str, text: &str) -> Option<String> {
    color(h, &language(h, fence_language(info))?, text)
}

/// A text in colors of a language, without the colors of the
/// background; none when it is not colored
fn color(h: &dyn Highlighter, lang: &str, text: &str) -> Option<String> {
    let (text, crlf) = prepare(text)?;
    let out = h.highlight(lang, &text)?;
    accept(&out, &text, crlf).map(|c| no_background(&c))
}

/// The lines of a text: where each begins, and where it ends before
/// its newline
fn lines_from(text: &str, from: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut at = Some(from);
    std::iter::from_fn(move || {
        let start = at?;
        let end = text[start..].find('\n').map(|i| start + i);
        at = end.map(|e| e + 1);
        Some((start, end.unwrap_or(text.len())))
    })
}

/// The mark of a fence at the top of a line, after up to three spaces:
/// where it begins, its character, and its length (three or more)
fn fence_mark(line: &str) -> Option<(usize, u8, usize)> {
    let indent = line.bytes().take_while(|b| *b == b' ').count();
    let c = *line.as_bytes().get(indent)?;
    if indent > 3 || !(c == b'`' || c == b'~') {
        return None;
    }
    let run = line[indent..].bytes().take_while(|b| *b == c).count();
    (run >= 3).then_some((indent, c, run))
}

/// A fenced code block of Markdown, by the byte offsets in the text
struct Fence {
    start: usize,
    code: std::ops::Range<usize>,
    end: usize,
    info: String,
}

/// The first fenced code block from a line at or after `from`: the
/// closing fence is of the same character as the opening one, and at
/// least as long (CommonMark).  A fence which is not closed is not a
/// block, but a shorter one of its marks can be, as the regex of
/// Text::ANSI::Highlight takes it.
fn find_fence(text: &str, from: usize) -> Option<Fence> {
    let first = if from == 0 || text.as_bytes()[from - 1] == b'\n' {
        from
    } else {
        text[from..].find('\n').map(|i| from + i + 1)?
    };
    for (start, eol) in lines_from(text, first) {
        if eol == text.len() {
            // the opening fence needs its newline
            return None;
        }
        let Some((indent, c, run)) = fence_mark(&text[start..eol]) else {
            continue;
        };
        let code_start = eol + 1;
        for len in (3..=run).rev() {
            let closing = lines_from(text, code_start).find(|&(s, e)| {
                fence_mark(&text[s..e]).is_some_and(|(_, cc, r)| cc == c && r >= len) && {
                    let line = &text[s..e];
                    let rest = line.trim_start_matches(' ').trim_start_matches(c as char);
                    rest.bytes().all(|b| b == b' ' || b == b'\t')
                }
            });
            if let Some((s, e)) = closing {
                return Some(Fence {
                    start,
                    code: code_start..s,
                    end: e,
                    info: text[start + indent + len..eol].to_string(),
                });
            }
        }
    }
    None
}

/// Whether a line of the text begins a fence (not a block of code
/// with it)
fn has_fence(text: &str) -> bool {
    text.split('\n').any(|l| fence_mark(l).is_some())
}

/// Front matter at the top of the text which is not closed: `---` and
/// no line of `---` or `...` after it
fn open_front_matter(text: &str) -> bool {
    let Some((first, rest)) = text.split_once('\n') else {
        return false;
    };
    let is_end = |l: &str, marks: &[&str]| {
        marks.iter().any(|m| {
            l.strip_prefix(m)
                .is_some_and(|r| r.bytes().all(|b| b == b' ' || b == b'\t'))
        })
    };
    is_end(first, &["---"]) && !rest.split('\n').any(|l| is_end(l, &["---", "..."]))
}

/// The name of the language of a fence: its first word, or the first
/// class in braces as in ```` ```{.perl .numberLines} ````
fn fence_language(info: &str) -> &str {
    let s = info.trim_start_matches([' ', '\t']);
    let s = s
        .strip_prefix('{')
        .map(|r| r.trim_start_matches([' ', '\t']))
        .and_then(|r| r.strip_prefix('.'))
        .unwrap_or(s);
    let len = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || "_+#.-".contains(c)))
        .unwrap_or(s.len());
    &s[..len]
}

/// The code of a fence in colors, by the language of the fence; Markdown
/// in a fence is colored as Markdown, and a block which has a module
/// for its name by the parts of it
fn fence_code(h: &dyn Highlighter, info: &str, code: &str) -> Option<String> {
    let name = fence_language(info);
    if ["markdown", "md", "mkd"].contains(&name.to_lowercase().as_str()) {
        return markdown(h, code);
    }
    let mut colored = false;
    let mut out = String::with_capacity(code.len() * 2);
    for (lang, text) in block_parts(info, code) {
        let c = lang
            .and_then(|l| language(h, l))
            .and_then(|l| color(h, &l, text));
        colored |= c.is_some();
        out.push_str(c.as_deref().unwrap_or(text));
    }
    colored.then_some(out)
}

/// A Markdown text in colors (`markdown` of Text::ANSI::Highlight): the
/// code in the fences, each by the language of its fence, and the text
/// around them as Markdown, when the highlighter knows Markdown.  The
/// lines of the fences are as they are.  The text around the code is
/// given in pieces which have no fence in them; a piece which has one,
/// one which is not closed, is left as it is, and so is front matter at
/// the top which is not closed.  None when nothing is colored.
pub fn markdown(h: &dyn Highlighter, text: &str) -> Option<String> {
    // the fences are found in a text of LF; CR comes back at the end,
    // when every line has it
    let crlf = text.contains("\r\n") && !text.replace("\r\n", "").contains('\n');
    let text = if crlf {
        text.replace("\r\n", "\n")
    } else {
        text.to_string()
    };
    let mut out = String::with_capacity(text.len() * 2);
    let mut colored = false;
    let mut put = |piece: &str, color: Option<String>| {
        colored |= color.is_some();
        out.push_str(color.as_deref().unwrap_or(piece));
    };
    let prose = |piece: &str, first: bool| {
        (h.markdown() && !has_fence(piece) && !(first && open_front_matter(piece)))
            .then(|| color(h, "markdown", piece))
            .flatten()
    };
    let mut pos = 0;
    while let Some(f) = find_fence(&text, pos) {
        let piece = &text[pos..f.start];
        put(piece, prose(piece, pos == 0));
        put(&text[f.start..f.code.start], None);
        let code = &text[f.code.clone()];
        put(code, fence_code(h, &f.info, code));
        put(&text[f.code.end..f.end], None);
        pos = f.end;
    }
    let piece = &text[pos..];
    put(piece, prose(piece, pos == 0));
    colored.then(|| if crlf { out.replace('\n', "\r\n") } else { out })
}

/// The parts of the text of a block, by the line of its fence: the
/// language and the text of each, whose texts are that of the block
/// when they are put together (`parts` of Text::ANSI::Highlight).  It
/// is one part with the name of the fence for the language, when there
/// is no module for a block of that name; the module here is that of
/// pandoc-embedz.
pub fn block_parts<'a>(info: &'a str, text: &'a str) -> Vec<(Option<&'a str>, &'a str)> {
    let name = fence_language(info);
    if name == "embedz" {
        let parts = embedz_parts(info, text);
        if parts.iter().map(|(_, t)| *t).collect::<String>() == text {
            return parts;
        }
    }
    vec![(Some(name), text)]
}

/// The names of the attributes of a fence: the words before `=`
fn attributes(info: &str) -> Vec<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
    info.match_indices('=')
        .filter_map(|(i, _)| {
            let start = info[..i].rfind(|c: char| !word(c)).map_or(0, |j| j + 1);
            (start < i).then(|| &info[start..i])
        })
        .collect()
}

/// The word after `format=` in the attributes, or `format:` in YAML
fn format_after<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let w = s.strip_prefix(key)?.trim_start_matches([' ', '\t']);
    let w = w.strip_prefix(['"', '\'']).unwrap_or(w);
    let len = w
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(w.len());
    (len > 0).then(|| &w[..len])
}

/// The language of the data of embedz by its format: CSV has none, as
/// its colors, one for each column, mean nothing in the data
fn embedz_data(format: Option<&str>) -> Option<&'static str> {
    match format?.to_lowercase().as_str() {
        "json" => Some("json"),
        "yaml" => Some("yaml"),
        "toml" => Some("toml"),
        _ => None,
    }
}

/// The parts of a block of pandoc-embedz (Text::ANSI::Highlight::Block::
/// embedz): `---`, YAML, `---`, the template of Jinja2, `---`, and the
/// data.  A block without the line of `---` at the top is one part, and
/// what it is depends on the attributes of the fence.
fn embedz_parts<'a>(info: &'a str, text: &'a str) -> Vec<(Option<&'a str>, &'a str)> {
    if text.is_empty() {
        return vec![];
    }
    let attr = attributes(info);
    let has = |n: &str| attr.contains(&n);
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
    let mut format = info
        .match_indices("format=")
        .find(|(i, _)| !info[..*i].ends_with(word))
        .and_then(|(i, _)| format_after(&info[i..], "format="));
    let mut as_ = has("as") || has("template");
    if !text.starts_with("---") {
        let lang = if has("define") {
            Some("jinja")
        } else if as_ && has("data") {
            Some("yaml")
        } else if as_ {
            embedz_data(format)
        } else {
            Some("jinja")
        };
        return vec![(lang, text)];
    }
    // the lines of --- and the sections between them: the third and the
    // following are in the data
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().unwrap_or("");
    let is_sep = |l: &str| l.trim_end_matches('\n').trim_matches([' ', '\t']) == "---";
    let mut section: Vec<std::ops::Range<usize>> =
        std::iter::once(first.len()..first.len()).collect();
    let mut at = first.len();
    for l in lines {
        if section.len() < 5 && is_sep(l) {
            section.push(at..at + l.len());
            section.push(at + l.len()..at + l.len());
        } else {
            section.last_mut().unwrap().end = at + l.len();
        }
        at += l.len();
    }
    let s = |i: usize| section.get(i).map(|r| &text[r.clone()]);
    let yaml = s(0).unwrap_or("");
    for l in yaml.split('\n') {
        if format.is_none() {
            format = format_after(l, "format:");
        }
        as_ |= l.starts_with("as:") || l.starts_with("template:");
    }
    let middle = if as_ && s(3).is_none() {
        embedz_data(format)
    } else {
        Some("jinja")
    };
    let mut parts = vec![(None, first), (Some("yaml"), yaml)];
    if let (Some(sep), Some(t)) = (s(1), s(2)) {
        parts.extend([(None, sep), (middle, t)]);
    }
    if let (Some(sep), Some(d)) = (s(3), s(4)) {
        parts.extend([(None, sep), (embedz_data(format), d)]);
    }
    parts.retain(|(_, t)| !t.is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So that the order of the name and its alias does not matter
    /// for skylighting
    #[test]
    fn no_alias_is_a_language_of_skylighting() {
        let mut languages = LANGUAGES.split_whitespace();
        assert!(!languages.any(|l| ALIAS.iter().any(|(k, _)| *k == l)));
    }
}
