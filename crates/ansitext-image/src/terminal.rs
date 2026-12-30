//! Whether the terminal draws the images by the Unicode placeholders,
//! as mdee (`image_terminal`) tells it: by what the terminal answers
//! (see [`crate::probe`]), which is believed before the environment,
//! as `TERM_PROGRAM` is not passed over ssh and is inherited by a
//! terminal started from another.  A terminal which takes the images
//! may not draw the placeholders, so the name decides, not the images.

use crate::probe::Probe;

/// The numbers of a version as far as they go: 3.6.0beta2 is 3.6.0
pub fn version_ge(have: &str, want: &[u32]) -> bool {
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

/// The least version of iTerm2 which draws the placeholders
const ITERM2: [u32; 3] = [3, 7, 3];

/// By the environment alone: herdr, Ghostty, iTerm2 3.7.3 or later,
/// and kitty
pub fn by_env(get_env: &impl Fn(&str) -> Option<String>) -> bool {
    let env = |k: &str| get_env(k).unwrap_or_default();
    !env("HERDR_ENV").is_empty() || by_term(get_env)
}

/// By `TERM_PROGRAM` and `TERM`: Ghostty, iTerm2 3.7.3 or later, and
/// kitty
fn by_term(get_env: &impl Fn(&str) -> Option<String>) -> bool {
    let env = |k: &str| get_env(k).unwrap_or_default();
    match env("TERM_PROGRAM").as_str() {
        "ghostty" => true,
        "iTerm.app" => version_ge(&env("TERM_PROGRAM_VERSION"), &ITERM2),
        _ => env("TERM") == "xterm-kitty",
    }
}

/// By the answer of the terminal, when it gave one: iTerm2 3.7.3 or
/// later, Ghostty and kitty which take the images.  Another name, or
/// none, is herdr (`HERDR_ENV`), which tells no name, when it takes
/// them, or told by `TERM_PROGRAM` and `TERM`, as mdee does.  No answer
/// is told by the environment.
pub fn draws(probe: Option<&Probe>, get_env: &impl Fn(&str) -> Option<String>) -> bool {
    let Some(p) = probe else {
        return by_env(get_env);
    };
    match p.name.as_deref().map(str::to_lowercase).as_deref() {
        Some("iterm2") => p.graphics && version_ge(p.version.as_deref().unwrap_or(""), &ITERM2),
        Some("ghostty" | "kitty") => p.graphics,
        _ => {
            (p.graphics && get_env("HERDR_ENV").is_some_and(|v| !v.is_empty())) || by_term(get_env)
        }
    }
}

/// In tmux, by what the terminal outside answers: one which takes the
/// images, iTerm2 3.7.3 or later
pub fn draws_in_tmux(t: &Probe) -> bool {
    t.graphics
        && (t.name.as_deref().map(str::to_lowercase).as_deref() != Some("iterm2")
            || version_ge(t.version.as_deref().unwrap_or(""), &ITERM2))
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

    fn p(fields: &str) -> Probe {
        Probe::from_fields(fields).unwrap()
    }

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k: &str| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn draws_by_answer() {
        let none = env(&[]);
        assert!(!draws(Some(&p("iTerm2:3.7.2:1:1")), &none));
        assert!(draws(Some(&p("iTerm2:3.7.3:1:0")), &none));
        assert!(!draws(Some(&p("iTerm2:3.7.3:0:0")), &none));
        assert!(draws(Some(&p("ghostty:1.2.0:1:0")), &none));
        // believed before the environment
        let kitty = env(&[("TERM", "xterm-kitty")]);
        assert!(!draws(Some(&p("kitty:0.40:0:0")), &kitty));
        let herdr = env(&[("HERDR_ENV", "1")]);
        assert!(draws(Some(&p("::1:0")), &herdr));
        assert!(!draws(Some(&p("::0:0")), &herdr));
        // another name: herdr when it takes the images, or the
        // environment
        assert!(draws(
            Some(&p("foo:1:1:1")),
            &env(&[("TERM_PROGRAM", "ghostty")])
        ));
        assert!(draws(Some(&p("foo:1:1:1")), &herdr));
        assert!(!draws(Some(&p("foo:1:0:0")), &herdr));
        // no answer: the environment
        assert!(draws(None, &herdr));
        assert!(!draws(None, &none));
    }

    #[test]
    fn draws_in_tmux_by_answer() {
        assert!(draws_in_tmux(&p("ghostty:1.2:1:0")));
        assert!(!draws_in_tmux(&p("iterm2:3.6:1:1")));
        assert!(draws_in_tmux(&p("iTerm2:3.7.10:1:1")));
        assert!(!draws_in_tmux(&p("kitty:0.40:0:0")));
    }
}
