//! The colors of the labels, with the defaults of md.pm (App-mdee 2.00,
//! md.pm 899-959) and its rules of `setup_colors` (1046-1095).

use crate::settings::SettingsError;
use std::collections::BTreeMap;

/// The colors of the terminal's background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

/// The value of a label that hides its text at level 2 and later, as
/// `sub{""}` of md.pm.
pub const HIDE: &str = "hide";

const LIGHT: &[(&str, &str)] = &[
    ("code_mark", "L20"),
    ("code_tick", "L15/L23"),
    ("code_info", "${base_name}=y70"),
    ("code_block", "/L24;E"),
    ("code_inline", "L00/L23"),
    ("meta_mark", "L15/L10E"),
    ("meta_block", "L25/L12E"),
    ("comment", "${base}+r60"),
    ("link", "I"),
    ("image", "I"),
    ("image_link", "I"),
    ("image_missing", "RI"),
    ("h1", "L25D/${base};E"),
    ("h2", "L25D/${base}+y20;E"),
    ("h3", "L25DN/${base}+y20"),
    ("h4", "${base}UD"),
    ("h5", "${base}UD"),
    ("h6", "${base}D"),
    ("bold", "D"),
    ("italic", "I"),
    ("strike", "X"),
    ("emphasis_mark", "L18"),
    ("definition_mark", "L20"),
    ("blockquote", "L20"),
    ("horizontal_rule", "L15"),
];

const DARK: &[(&str, &str)] = &[
    ("code_mark", "L10"),
    ("code_tick", "L15/L05"),
    ("code_info", "L10"),
    ("code_block", "/L03;E"),
    ("code_inline", "L25/L05"),
    ("meta_mark", "L10/L15E"),
    ("meta_block", "L00/L13E"),
    ("h1", "L00D/${base};E"),
    ("h2", "L00D/${base}-y15;E"),
    ("h3", "L00DN/${base}-y15"),
    ("h4", "${base}UD"),
    ("h5", "${base}UD"),
    ("h6", "${base}D"),
    ("emphasis_mark", "L10"),
    ("definition_mark", "L10"),
    ("blockquote", "L10"),
];

/// The labels which can be set: those of md.pm.  `bold_mark` and the
/// other marks have no default, and fall back to `emphasis_mark`.
pub const LABELS: &[&str] = &[
    "code_mark",
    "code_tick",
    "code_info",
    "code_block",
    "code_inline",
    "meta_mark",
    "meta_block",
    "comment",
    "link",
    "image",
    "image_link",
    "image_missing",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "bold",
    "italic",
    "strike",
    "emphasis_mark",
    "bold_mark",
    "italic_mark",
    "strike_mark",
    "link_mark",
    "br_mark",
    "definition_mark",
    "blockquote",
    "horizontal_rule",
];

/// The color of each label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colormap {
    base: String,
    base_name: String,
    colors: BTreeMap<String, String>,
    defaults: BTreeMap<String, String>,
}

impl Colormap {
    /// The defaults of a mode.  A base color which is a bare name gets
    /// the luminance of the mode (`Coral` is `<Coral>=y25` in light).
    pub fn new(mode: Mode, base_color: Option<&str>) -> Colormap {
        let y = match mode {
            Mode::Light => "=y25",
            Mode::Dark => "=y80",
        };
        let base = match base_color.filter(|b| !b.is_empty()) {
            Some(b) if is_name(b) => format!("<{b}>{y}"),
            Some(b) => b.to_string(),
            None => format!("<RoyalBlue>{y}"),
        };
        let base_name = strip_luminance(&base).to_string();
        let mut c = Colormap {
            base,
            base_name,
            colors: BTreeMap::new(),
            defaults: BTreeMap::new(),
        };
        let mut table: BTreeMap<&str, &str> = LIGHT.iter().copied().collect();
        if mode == Mode::Dark {
            table.extend(DARK.iter().copied());
        }
        for (label, spec) in table {
            let spec = c.expand(spec);
            c.defaults.insert(label.into(), spec.clone());
            c.colors.insert(label.into(), spec);
        }
        c
    }

    fn expand(&self, spec: &str) -> String {
        spec.replace("${base_name}", &self.base_name)
            .replace("${base}", &self.base)
    }

    /// Set the color of a label.  `${base}` and `${base_name}` are put
    /// in; a value with `+` at the head is added to the current one;
    /// `hide` hides the text at level 2 and later; an empty value is no
    /// color.
    pub fn set(&mut self, label: &str, spec: &str) -> Result<(), SettingsError> {
        if !LABELS.contains(&label) {
            return Err(SettingsError(format!("{label}: unknown color label")));
        }
        let spec = self.expand(spec);
        let spec = match spec.strip_prefix('+') {
            Some(more) => format!("{}{more}", self.get(label).unwrap_or("")),
            None => spec,
        };
        if spec != HIDE && !spec.is_empty() {
            ansitext_color::ansi_code(&spec, &ansitext_color::Config::default())
                .map_err(|e| SettingsError(format!("{label}={spec}: {e}")))?;
        }
        self.colors.insert(label.into(), spec);
        Ok(())
    }

    /// The color of a label, or None if it has none.
    pub fn get(&self, label: &str) -> Option<&str> {
        self.colors.get(label).map(String::as_str)
    }

    /// The color of a mark: that of `emphasis_mark` when the mark has
    /// none (md.pm `mark_color`).
    pub fn mark(&self, label: &str) -> Option<&str> {
        self.get(label)
            .filter(|s| !s.is_empty())
            .or_else(|| self.get("emphasis_mark"))
    }

    /// The default color of a label, of its mark, for a mark which is
    /// hidden but shown at level 1.
    pub fn default_mark(&self, label: &str) -> Option<&str> {
        self.defaults
            .get(label)
            .or_else(|| self.defaults.get("emphasis_mark"))
            .map(String::as_str)
    }

    /// `${base}` as it is put in the colors.
    pub fn base(&self) -> &str {
        &self.base
    }
}

/// `^[A-Za-z]\w*$`
fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// `s/=y\d+$//`
fn strip_luminance(s: &str) -> &str {
    if let Some(i) = s.rfind("=y") {
        let digits = &s[i + 2..];
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return &s[..i];
        }
    }
    s
}
