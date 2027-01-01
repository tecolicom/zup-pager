//! Syntax highlighting inside, by irosashi with the grammars in this
//! crate

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use ::irosashi::{CodeToTokensOptions, FontStyle, HighlighterBuilder, TokenStyle, TokensResult};
use ansitext_color::Rgb;

use crate::{Error, Highlighter, grammars};

/// The themes in the format of VS Code, in the colors of those of the
/// same names for skylighting
const THEMES: &[(&str, &str)] = &[
    ("ajisai", include_str!("../themes/ajisai.json")),
    ("hydrangea", include_str!("../themes/hydrangea.json")),
];

/// The name for the theme in use
const THEME: &str = "theme";

/// The names of the languages which are not those of the grammars: those
/// of skylighting, and the extensions and the names of files
const NAMES: &[(&str, &str)] = &[
    ("bash", "shellscript"),
    ("zsh", "shellscript"),
    ("cs", "csharp"),
    ("dockerfile", "docker"),
    ("dosbat", "bat"),
    ("objectivec", "objective-c"),
    ("makefile", "make"),
    ("javascriptreact", "jsx"),
    ("typescriptreact", "tsx"),
    ("commonlisp", "common-lisp"),
    ("protobuf", "proto"),
    ("rest", "rst"),
    ("rhtml", "erb"),
    ("xslt", "xsl"),
    ("bib", "bibtex"),
    ("clj", "clojure"),
    ("cljs", "clojure"),
    ("cmakelists.txt", "cmake"),
    ("coffeescript", "coffee"),
    ("cts", "typescript"),
    ("mts", "typescript"),
    ("el", "emacs-lisp"),
    ("elisp", "emacs-lisp"),
    ("emacs", "emacs-lisp"),
    ("fs", "fsharp"),
    ("fsx", "fsharp"),
    ("gemfile", "ruby"),
    ("gemspec", "ruby"),
    ("rakefile", "ruby"),
    ("rake", "ruby"),
    ("gql", "graphql"),
    ("gradle", "groovy"),
    ("hbs", "handlebars"),
    ("jl", "julia"),
    ("kts", "kotlin"),
    ("ml", "ocaml"),
    ("mli", "ocaml"),
    ("pas", "pascal"),
    ("plist", "xml"),
    ("svg", "xml"),
    ("xsd", "xml"),
    ("ps1", "powershell"),
    ("psm1", "powershell"),
    ("pwsh", "powershell"),
    ("pyi", "python"),
    ("rakumod", "raku"),
    ("sbt", "scala"),
    ("scm", "scheme"),
    ("sty", "latex"),
    ("cls", "latex"),
    ("styl", "stylus"),
    ("sv", "system-verilog"),
    ("svh", "system-verilog"),
    ("systemverilog", "system-verilog"),
    ("typ", "typst"),
    ("vhd", "vhdl"),
    ("vim", "viml"),
    ("vimrc", "viml"),
    ("xhtml", "html"),
];

/// The grammars which are parts of other ones
const PARTS: &[&str] = &[
    "cpp-macro",
    "html-derivative",
    "regexp",
    "vue-directives",
    "vue-interpolations",
    "vue-sfc-style-variable-injection",
];

/// The highlighter inside.  The grammars of a language are read when a
/// text of it comes.
pub struct Irosashi {
    rgb24: bool,
    theme: Arc<[u8]>,
    /// One for each language, with the grammars which it needs
    languages: Mutex<HashMap<String, Arc<::irosashi::Highlighter>>>,
}

impl Irosashi {
    /// A highlighter in 24 bit colors or in 256 colors.  The style is
    /// ajisai, hydrangea, or the file of a theme of VS Code, which has
    /// `/` or `.` in its name; the one of the background without it.
    pub fn new(rgb24: bool, style: Option<String>, dark: bool) -> Result<Irosashi, Error> {
        let style = style.unwrap_or_else(|| if dark { "hydrangea" } else { "ajisai" }.into());
        let theme: Arc<[u8]> = if style.contains(['/', '.']) {
            let error = |e: &dyn std::fmt::Display| Error {
                message: format!("{style}: {e}"),
            };
            let data: Arc<[u8]> = std::fs::read(&style).map_err(|e| error(&e))?.into();
            HighlighterBuilder::without_bundled_assets()
                .theme(THEME, data.clone())
                .and_then(HighlighterBuilder::build)
                .and_then(|h| h.theme_colors(THEME))
                .map_err(|e| error(&e))?;
            data
        } else {
            let text = THEMES.iter().find(|(n, _)| *n == style).map(|(_, t)| *t);
            text.map(|t| t.as_bytes().into()).ok_or_else(|| Error {
                message: format!("{style}: no such style"),
            })?
        };
        Ok(Irosashi {
            rgb24,
            theme,
            languages: Mutex::default(),
        })
    }

    /// The names of the languages which are not those of the grammars,
    /// and the grammar of each
    pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
        NAMES.iter().copied()
    }

    /// irosashi with the grammars for a language
    fn get(&self, language: &str) -> Option<Arc<::irosashi::Highlighter>> {
        let mut languages = self
            .languages
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(h) = languages.get(language) {
            return Some(h.clone());
        }
        let grammar = grammars::find(language)?;
        let mut builder = HighlighterBuilder::without_bundled_assets()
            .theme(THEME, self.theme.clone())
            .ok()?;
        let needs = grammar.1.iter().filter_map(|n| grammars::find(n));
        for g in [grammar].into_iter().chain(needs) {
            builder = builder.grammar(g.0, grammars::json(g)).ok()?;
        }
        let h = Arc::new(builder.build().ok()?);
        languages.insert(language.to_string(), h.clone());
        Some(h)
    }

    /// The parameters of SGR for a style; empty for the one of the
    /// terminal.  The background is not shown.
    fn sgr(&self, result: &TokensResult, style: &TokenStyle) -> String {
        let mut codes: Vec<String> = vec![];
        if let Some(color) = style.color.map(|id| result.color(id))
            && !color.eq_ignore_ascii_case(result.fg())
            && let Some(Rgb(r, g, b)) = rgb(color)
        {
            codes.push(if self.rgb24 {
                format!("38;2;{r};{g};{b}")
            } else {
                let n = ansitext_color::rgb24_number(Rgb(r, g, b), &Default::default());
                format!("38;5;{n}")
            });
        }
        for (flag, code) in [
            (FontStyle::BOLD, "1"),
            (FontStyle::ITALIC, "3"),
            (FontStyle::UNDERLINE, "4"),
            (FontStyle::STRIKETHROUGH, "9"),
        ] {
            if style.font_style.contains(flag) {
                codes.push(code.into());
            }
        }
        codes.join(";")
    }
}

impl Highlighter for Irosashi {
    fn markdown(&self) -> bool {
        true
    }

    /// The name of the grammar
    fn language(&self, name: &str) -> Option<String> {
        let grammar = NAMES.iter().find(|(n, _)| *n == name).map(|(_, g)| *g);
        let name = grammar.unwrap_or(name);
        (!PARTS.contains(&name) && grammars::find(name).is_some()).then(|| name.to_string())
    }

    fn highlight(&self, language: &str, text: &str) -> Option<String> {
        let h = self.get(language)?;
        let result = h
            .code_to_tokens(text, &CodeToTokensOptions::new(language, THEME))
            .ok()?;
        let source = result.source.as_str();
        let mut styles: HashMap<TokenStyle, Rc<str>> = HashMap::new();
        let mut out = String::with_capacity(source.len() * 3);
        // the end of what is in `out`; what the tokens do not have, as
        // the newlines, is put as it is
        let mut done = 0;
        for line in &result.lines {
            let mut now: Rc<str> = "".into();
            for token in &line.tokens {
                let range = line.range.start + token.start..line.range.start + token.end;
                let part = &source[range.clone()];
                if part.trim().is_empty() {
                    // it goes with what comes next
                    continue;
                }
                let sgr = styles
                    .entry(token.style)
                    .or_insert_with(|| self.sgr(&result, &token.style).into())
                    .clone();
                if sgr != now && !now.is_empty() {
                    out.push_str("\x1b[0m");
                }
                out.push_str(&source[done..range.start]);
                if sgr != now && !sgr.is_empty() {
                    out.push_str(&format!("\x1b[{sgr}m"));
                }
                out.push_str(part);
                done = range.end;
                now = sgr;
            }
            if !now.is_empty() {
                out.push_str("\x1b[0m");
            }
        }
        out.push_str(&source[done..]);
        Some(out)
    }
}

/// The color of `#rgb` or `#rrggbb`, with alpha or not
fn rgb(color: &str) -> Option<Rgb> {
    let hex = color.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let (len, scale) = match hex.len() {
        3 | 4 => (1, 17),
        6 | 8 => (2, 1),
        _ => return None,
    };
    let part = |i: usize| {
        let n = u8::from_str_radix(&hex[i * len..][..len], 16).ok()?;
        Some(n * scale)
    };
    Some(Rgb(part(0)?, part(1)?, part(2)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn rules(name: &str) -> (Value, Vec<Value>) {
        let text = THEMES.iter().find(|(n, _)| *n == name).unwrap().1;
        let theme: Value = serde_json::from_str(text).unwrap();
        let rules = theme["tokenColors"].as_array().unwrap().clone();
        (theme, rules)
    }

    /// The contrast ratio of WCAG to a background of a luminance
    fn contrast(color: &str, background: f64) -> f64 {
        let Rgb(r, g, b) = rgb(color).unwrap();
        let l = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let y = 0.2126 * l(r) + 0.7152 * l(g) + 0.0722 * l(b);
        (y.max(background) + 0.05) / (y.min(background) + 0.05)
    }

    /// hydrangea is ajisai in light colors: the same rules, and a color
    /// of one for a color of the other
    #[test]
    fn themes_match() {
        let (_, light) = rules("ajisai");
        let (_, dark) = rules("hydrangea");
        assert_eq!(light.len(), dark.len());
        let mut colors: HashMap<String, String> = HashMap::new();
        for (l, d) in light.iter().zip(&dark) {
            assert_eq!(l["scope"], d["scope"]);
            let (l, d) = (&l["settings"], &d["settings"]);
            assert_eq!(l["fontStyle"], d["fontStyle"]);
            let color = |v: &Value| v["foreground"].as_str().unwrap().to_string();
            let before = colors.entry(color(l)).or_insert_with(|| color(d));
            assert_eq!(*before, color(d));
        }
    }

    #[test]
    fn colors_can_be_read() {
        for (name, background, least) in [("ajisai", 1.0, 2.8), ("hydrangea", 0.0, 4.5)] {
            for rule in rules(name).1 {
                let color = rule["settings"]["foreground"].as_str().unwrap();
                let c = contrast(color, background);
                assert!(c >= least, "{name}: {color}: {c}");
            }
        }
    }
}
