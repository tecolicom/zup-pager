//! Syntax highlighting by the skylighting command, by the rules of
//! Text::ANSI::Highlight and its skylighting module.

use crate::CliError;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A highlighter of texts in a language
pub trait Highlighter: Send + Sync {
    /// The name of the language for the highlighter, or none when it
    /// does not know it
    fn language(&self, name: &str) -> Option<String>;
    /// The text in colors, or none when it is not colored
    fn highlight(&self, language: &str, text: &str) -> Option<String>;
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
    let dir = std::env::temp_dir().join(format!("ansi-rs-themes-{}", env!("CARGO_PKG_VERSION")));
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

/// The language of a name for the highlighter: the alias first, and
/// then the name as it is.  Markdown is not a language here.
pub fn language(h: &dyn Highlighter, name: &str) -> Option<String> {
    let name = name.to_lowercase();
    if name.is_empty() {
        return None;
    }
    let alias = ALIAS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
    alias
        .into_iter()
        .chain([name.as_str()])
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
/// background.  None when it is not colored: a Markdown file, an empty
/// one, one larger than [`MAX_SIZE`], one with an escape character, one
/// of a language which is not known, and one which the highlighter does
/// not give back as it is.
pub fn highlight_file(h: &dyn Highlighter, file: &str, content: &str) -> Option<String> {
    if is_markdown(file) || content.is_empty() || content.len() > MAX_SIZE {
        return None;
    }
    let lang = file_language(h, file, content)?;
    let (text, crlf) = prepare(content)?;
    let out = h.highlight(&lang, &text)?;
    accept(&out, &text, crlf).map(|c| no_background(&c))
}

/// Whether the background of `TERM_BGCOLOR` is dark: the L of Lab
/// under 50
pub fn background_is_dark(term_bgcolor: Option<&str>) -> bool {
    term_bgcolor
        .and_then(|bg| ansi_color::color_object(bg).ok())
        .is_some_and(|rgb| ansi_color::luminance(rgb) < 50.0)
}

/// The highlighter of `--highlight[=NAME[:STYLE]]`: pandoc, skylighting
/// and sky are the skylighting command
pub fn highlighter(
    name: &str,
    rgb24: bool,
    term_bgcolor: Option<&str>,
) -> Result<Skylighting, CliError> {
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
        "sourcehighlight" | "gnu" => Err(CliError::new(
            format!("--highlight={name}: not supported"),
            2,
        )),
        _ => Err(CliError::new(format!("{name}: no such highlighter"), 2)),
    }
}
