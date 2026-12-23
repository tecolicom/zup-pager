//! Colors by their values, and their numbers in the 256 colors.

use crate::config::{Config, SpecError};
use crate::names::NAMES;
use crate::spec::Full;

/// A 24-bit color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// The levels of the components for the 6 levels of the 256 colors:
/// 0..=74 is 0, then 40 values each, and 235..=255 is 5.
const NONLINEAR: [u8; 6] = [0, 75, 115, 155, 195, 235];

/// The level, 0 to 5, of a component in the 256 colors.
pub fn map_256_to_6(i: u8, linear: bool) -> u8 {
    if linear {
        (5 * i as u32 / 255) as u8
    } else {
        NONLINEAR.iter().rposition(|&b| i >= b).unwrap_or(0) as u8
    }
}

/// The nearest of the 256 colors, as Term::ANSIColor::Concise takes it:
/// a gray goes to the 24 gray levels.
pub fn rgb24_number(rgb: Rgb, cfg: &Config) -> u8 {
    let Rgb(r, g, b) = rgb;
    if r != 0 && r != 255 && r == g && r == b {
        let r = r as i32;
        let gray = if cfg.linear_gray {
            // 25 segments, for black and the 24 grays
            r * 25 / 255 - 1
        } else {
            // 8, 18, 28, ... 238
            ((r - 3) / 10).min(23)
        };
        if gray >= 0 {
            return (gray + 232) as u8;
        }
        return 16;
    }
    let l = |c| map_256_to_6(c, cfg.linear_256);
    l(r) * 36 + l(g) * 6 + l(b) + 16
}

/// The color of a name, normalized as Graphics::ColorNames does.
/// Six hex digits, after `#` or `0x` or not, are taken for the value.
pub fn color_name(name: &str) -> Option<Rgb> {
    let key = name.to_lowercase();
    let hex = key
        .strip_prefix('#')
        .or_else(|| key.strip_prefix("0x"))
        .unwrap_or(&key);
    if hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    let key: String = key
        .chars()
        .filter(|c| matches!(c, '0'..='9' | 'a'..='z' | '%'))
        .collect();
    let i = NAMES.binary_search_by(|(k, _)| (*k).cmp(&key)).ok()?;
    let [r, g, b] = NAMES[i].1;
    Some(Rgb(r, g, b))
}

/// `RRGGBB`, or a multiple of three hex digits: a component of n
/// digits is scaled from 16^n - 1 to 255, and cut to an integer.
fn hex_rgb(hex: &str) -> Rgb {
    let n = hex.len() / 3;
    let c = |i: usize| -> u8 {
        let part = &hex[i * n..(i + 1) * n];
        // more than 32 bits a component makes no difference
        let (v, bits) = part.bytes().fold((0u64, 0u32), |(v, bits), d| {
            if bits >= 32 {
                (v, bits)
            } else {
                (v * 16 + (d as char).to_digit(16).unwrap() as u64, bits + 4)
            }
        });
        let max = (1u64 << bits) - 1;
        (v * 255 / max) as u8
    };
    Rgb(c(0), c(1), c(2))
}

/// The numbers of a triplet, which are to be integers.
pub(crate) fn triplet(s: &str) -> Option<[i64; 3]> {
    let v: Vec<i64> = s
        .split(',')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    v.try_into().ok()
}

/// The color of a full color spec, before the modifiers.
pub(crate) fn full_rgb(spec: &str, full: &Full<'_>) -> Result<Rgb, SpecError> {
    match *full {
        Full::Hex(hex) => Ok(hex_rgb(hex)),
        Full::Dec(dec) => {
            let v = triplet(dec).ok_or_else(|| SpecError::new(spec, "not integers"))?;
            let c = |x: i64| u8::try_from(x).map_err(|_| SpecError::new(spec, "out of 0..=255"));
            Ok(Rgb(c(v[0])?, c(v[1])?, c(v[2])?))
        }
        Full::Name(name) => {
            color_name(name).ok_or_else(|| SpecError::new(spec, "unknown color name"))
        }
        Full::Hsl(_) | Full::Lch(_) | Full::Lab(_) => crate::space::space_rgb(spec, full),
    }
}

/// The type (2 for 24-bit, 5 for the 256 colors) and the values of a
/// full color with its modifiers.
pub(crate) fn rgb_seq(
    spec: &str,
    full: &Full<'_>,
    mods: &str,
    cfg: &Config,
) -> Result<(u32, Vec<String>), SpecError> {
    let mut rgb = full_rgb(spec, full)?;
    if !mods.is_empty() {
        rgb = crate::space::transform(spec, mods, rgb)?;
    }
    Ok(if cfg.rgb24 {
        (
            2,
            vec![rgb.0.to_string(), rgb.1.to_string(), rgb.2.to_string()],
        )
    } else {
        (5, vec![rgb24_number(rgb, cfg).to_string()])
    })
}
