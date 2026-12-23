//! The settings, which Term::ANSIColor::Concise keeps in its package
//! variables.

/// How colors are produced and applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Produce 24-bit colors, instead of the nearest of the 256 colors.
    pub rgb24: bool,
    /// Map the components to the 6 levels of the 256 colors linearly.
    pub linear_256: bool,
    /// Map gray to the 24 gray levels linearly.
    pub linear_gray: bool,
    /// Do not put Erase Line after the reset of a color with a background.
    pub no_reset_el: bool,
    /// Produce each SGR item as a sequence of its own.
    pub split_ansi: bool,
    /// Color again after each reset in the text (the new behavior).
    pub cumulative: bool,
    /// Apply no color at all.
    pub no_color: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            rgb24: false,
            linear_256: false,
            linear_gray: false,
            no_reset_el: false,
            split_ansi: false,
            cumulative: true,
            no_color: false,
        }
    }
}

/// True as Perl takes a string.
fn truthy(v: &Option<String>) -> bool {
    matches!(v.as_deref(), Some(s) if !s.is_empty() && s != "0")
}

impl Config {
    /// The settings from the environment variables, read as
    /// Term::ANSIColor::Concise does.  `get` is `|k| std::env::var(k).ok()`
    /// or the like.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Config {
        let flag = |k: &str| truthy(&get(k));
        let rgb24 = match get("ANSICOLOR_RGB24") {
            Some(v) => truthy(&Some(v)),
            None => matches!(get("COLORTERM").as_deref(), Some("truecolor" | "24bit")),
        };
        Config {
            rgb24,
            linear_256: flag("ANSICOLOR_LINEAR_256"),
            linear_gray: flag("ANSICOLOR_LINEAR_GRAY"),
            no_reset_el: flag("ANSICOLOR_NO_RESET_EL"),
            split_ansi: flag("ANSICOLOR_SPLIT_ANSI"),
            cumulative: !flag("ANSICOLOR_NO_CUMULATIVE"),
            no_color: !flag("ANSICOLOR_NO_NO_COLOR") && get("NO_COLOR").is_some(),
        }
    }
}

/// A spec which cannot be produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecError {
    /// The spec, or the part of it, which is wrong.
    pub spec: String,
    /// What is wrong.
    pub reason: String,
}

impl SpecError {
    pub(crate) fn new(spec: &str, reason: impl Into<String>) -> Self {
        SpecError {
            spec: spec.into(),
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for SpecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "color spec error: {}: {:?}", self.reason, self.spec)
    }
}

impl std::error::Error for SpecError {}
