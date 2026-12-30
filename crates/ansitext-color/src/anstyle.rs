//! Conversion to the types of anstyle.

use crate::config::{Config, SpecError};
use crate::numbers::{Item, ansi_numbers};
use ::anstyle::{Ansi256Color, AnsiColor, Color, Effects, RgbColor, Style};

fn basic(n: u32) -> AnsiColor {
    use AnsiColor::*;
    [
        Black,
        Red,
        Green,
        Yellow,
        Blue,
        Magenta,
        Cyan,
        White,
        BrightBlack,
        BrightRed,
        BrightGreen,
        BrightYellow,
        BrightBlue,
        BrightMagenta,
        BrightCyan,
        BrightWhite,
    ][n as usize]
}

/// The color of `5;N` or `2;R;G;B` in the parameters.
fn extended(p: &[&str]) -> Option<(Color, usize)> {
    let n = |s: &&str| s.parse::<u8>().ok();
    match p {
        ["5", c, ..] => Some((Ansi256Color(n(c)?).into(), 2)),
        ["2", r, g, b, ..] => Some((RgbColor(n(r)?, n(g)?, n(b)?).into(), 4)),
        _ => None,
    }
}

/// The style of a spec, or None if it has what a style cannot show:
/// Erase Line and other sequences, `V:`, `~` effects, reset, the
/// default colors, rapid blink and the styles of underline.
pub fn to_anstyle(spec: &str, cfg: &Config) -> Result<Option<Style>, SpecError> {
    let cfg = Config {
        split_ansi: false,
        ..cfg.clone()
    };
    let items = ansi_numbers(spec, &cfg)?;
    let mut sgr = Vec::new();
    for item in &items {
        match item {
            Item::Sgr(s) => sgr.push(s.as_str()),
            Item::Csi(..) => return Ok(None),
        }
    }
    let mut style = Style::new();
    let mut i = 0;
    while i < sgr.len() {
        let p = sgr[i];
        i += 1;
        let Ok(n) = p.parse::<u32>() else {
            // `58:5:N` or `58:2::R:G:B`
            let c: Vec<&str> = p.split(':').collect();
            let color = match c.as_slice() {
                ["58", "5", n] => n.parse().ok().map(|n| Ansi256Color(n).into()),
                ["58", "2", "", r, g, b] => match (r.parse(), g.parse(), b.parse()) {
                    (Ok(r), Ok(g), Ok(b)) => Some(RgbColor(r, g, b).into()),
                    _ => None,
                },
                _ => None,
            };
            match color {
                Some(c) => style = style.underline_color(Some(c)),
                None => return Ok(None),
            }
            continue;
        };
        let effect = |e: Effects| style.effects(style.get_effects() | e);
        style = match n {
            1 => effect(Effects::BOLD),
            2 => effect(Effects::DIMMED),
            3 => effect(Effects::ITALIC),
            4 => effect(Effects::UNDERLINE),
            5 => effect(Effects::BLINK),
            7 => effect(Effects::INVERT),
            8 => effect(Effects::HIDDEN),
            9 => effect(Effects::STRIKETHROUGH),
            30..=37 => style.fg_color(Some(basic(n - 30).into())),
            90..=97 => style.fg_color(Some(basic(n - 90 + 8).into())),
            40..=47 => style.bg_color(Some(basic(n - 40).into())),
            100..=107 => style.bg_color(Some(basic(n - 100 + 8).into())),
            38 | 48 => {
                let Some((c, k)) = extended(&sgr[i..]) else {
                    return Ok(None);
                };
                i += k;
                if n == 38 {
                    style.fg_color(Some(c))
                } else {
                    style.bg_color(Some(c))
                }
            }
            _ => return Ok(None),
        };
    }
    Ok(Some(style))
}
