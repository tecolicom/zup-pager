//! Color spaces and modifiers: the `ColorObject` implementation of
//! Term::ANSIColor::Concise, and its `Transform`.
//!
//! A color is kept as sRGB components of 0.0 to 1.0, which may be out
//! of the range after a conversion from Lab, as Graphics::ColorObject
//! keeps it.  The integers come where Concise takes them: the getters of
//! RGB, HSL and luminance cut the values to integers.

use crate::config::SpecError;
use crate::rgb::{Rgb, full_color, triplet};
use crate::spec::{Full, Token, tokens};

/// The matrices of sRGB of Graphics::ColorObject: linear RGB to XYZ,
/// and back, as row vectors times them.
/// The digits are copied as they are.
#[allow(clippy::excessive_precision)]
const M: [[f64; 3]; 3] = [
    [0.4124237575757575, 0.2126560000000000, 0.0193323636363636],
    [0.3575789999999999, 0.7151579999999998, 0.1191930000000000],
    [0.1804650000000000, 0.0721860000000000, 0.9504490000000001],
];
#[allow(clippy::excessive_precision)]
const MSTAR: [[f64; 3]; 3] = [
    [3.2407109439941704, -0.9692581090654827, 0.0556349466243886],
    [-1.5372603195869781, 1.8759955135292130, -0.2039948042894247],
    [-0.4985709144606416, 0.0415556779089489, 1.0570639858633826],
];
/// The xy of D65.
const D65: (f64, f64) = (0.312713, 0.329016);
const EPSILON: f64 = 0.008856;
const KAPPA: f64 = 903.3;

fn mult(v: [f64; 3], m: &[[f64; 3]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|j| v[0] * m[0][j] + v[1] * m[1][j] + v[2] * m[2][j])
}

/// The power which keeps the sign.
fn apow(v: f64, p: f64) -> f64 {
    if v >= 0.0 { v.powf(p) } else { -(-v).powf(p) }
}

fn to_linear(x: f64) -> f64 {
    if x.abs() <= 0.04045 {
        x / 12.92
    } else {
        apow((x + 0.055) / 1.055, 2.4)
    }
}

fn from_linear(x: f64) -> f64 {
    if x.abs() <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * apow(x, 1.0 / 2.4) - 0.055
    }
}

fn white() -> [f64; 3] {
    let (x, y) = D65;
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// A color, kept in XYZ as Graphics::ColorObject keeps it: RGB values
/// out of the gamut stay as they are until the RGB values are taken.
#[derive(Clone, Copy, Debug)]
struct Color([f64; 3]);

impl Color {
    fn rgb(r: f64, g: f64, b: f64) -> Color {
        Color::from_rgb1([r / 255.0, g / 255.0, b / 255.0])
    }

    /// From RGB values of 0.0 to 1.0.
    fn from_rgb1(rgb: [f64; 3]) -> Color {
        Color(mult(rgb.map(to_linear), &M))
    }

    /// RGB values of 0.0 to 1.0, or out of the range.
    fn rgb1(self) -> [f64; 3] {
        mult(self.0, &MSTAR).map(from_linear)
    }

    /// The components of 0 to 255: clipped and rounded.
    fn get_rgb(self) -> Rgb {
        let [r, g, b] = self.rgb1().map(|x| {
            let x = if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
            (255.0 * x).round_ties_even() as u8
        });
        Rgb(r, g, b)
    }

    /// Hue of 0 to 360, saturation and lightness of 0 to 100, cut to
    /// integers.
    fn get_hsl(self) -> [f64; 3] {
        let [r, g, b] = self.rgb1();
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let l = (max + min) / 2.0;
        if delta == 0.0 {
            return [0.0, 0.0, (l * 100.0).trunc()];
        }
        let mut h = if r == max {
            (g - b) / delta
        } else if g == max {
            2.0 + (b - r) / delta
        } else {
            4.0 + (r - g) / delta
        } * 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        let s = if l <= 0.5 {
            delta / (max + min)
        } else {
            delta / (2.0 - max - min)
        };
        [h.trunc(), (s * 100.0).trunc(), (l * 100.0).trunc()]
    }

    fn hsl(h: f64, s: f64, l: f64) -> Color {
        let (s, l) = (s / 100.0, l / 100.0);
        let (p1, p2) = if l <= 0.5 {
            let p1 = l * (1.0 - s);
            (p1, 2.0 * l - p1)
        } else {
            let p2 = l + s - l * s;
            (2.0 * l - p2, p2)
        };
        let quant = |h: f64| {
            let h = h.rem_euclid(360.0);
            if h < 60.0 {
                p1 + (p2 - p1) * h / 60.0
            } else if h < 180.0 {
                p2
            } else if h < 240.0 {
                p1 + (p2 - p1) * (240.0 - h) / 60.0
            } else {
                p1
            }
        };
        Color::from_rgb1([quant(h + 120.0), quant(h), quant(h - 120.0)])
    }

    fn get_lab(self) -> [f64; 3] {
        let w = white();
        let f = |v: f64| {
            if v > EPSILON {
                v.cbrt()
            } else {
                (KAPPA * v + 16.0) / 116.0
            }
        };
        let [fx, fy, fz] = [0, 1, 2].map(|i| f(self.0[i] / w[i]));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    fn lab(l: f64, a: f64, b: f64) -> Color {
        let w = white();
        let yr = if l > KAPPA * EPSILON {
            ((l + 16.0) / 116.0).powi(3)
        } else {
            l / KAPPA
        };
        let fy = if yr > EPSILON {
            (l + 16.0) / 116.0
        } else {
            (KAPPA * yr + 16.0) / 116.0
        };
        let fx = a / 500.0 + fy;
        let fz = fy - b / 200.0;
        let r = |f: f64| {
            if f.powi(3) > EPSILON {
                f.powi(3)
            } else {
                (116.0 * f - 16.0) / KAPPA
            }
        };
        Color([r(fx) * w[0], yr * w[1], r(fz) * w[2]])
    }

    /// Lightness, chroma and hue in degrees of -180 to 180.
    fn get_lch(self) -> [f64; 3] {
        let [l, a, b] = self.get_lab();
        [l, a.hypot(b), b.atan2(a).to_degrees()]
    }

    fn lch(l: f64, c: f64, h: f64) -> Color {
        let h = h.to_radians();
        Color::lab(l, c * h.cos(), c * h.sin())
    }

    fn get_luminance(self) -> f64 {
        self.get_lab()[0].trunc()
    }

    fn in_gamut(self) -> bool {
        self.rgb1().iter().all(|x| (0.0..=1.0).contains(x))
    }

    /// The color of the luminance, with the chroma lowered as far as it
    /// takes to stay in the sRGB gamut.
    fn set_luminance(self, l: f64) -> Color {
        let [_, a, b] = self.get_lab();
        let new = Color::lab(l, a, b);
        if new.in_gamut() {
            return new;
        }
        let (mut lo, mut hi) = (0.0, 100.0);
        while hi - lo > 1.0 {
            let mid = (lo + hi) / 2.0;
            if Color::lab(l, a * mid / 100.0, b * mid / 100.0).in_gamut() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Color::lab(l, a * lo / 100.0, b * lo / 100.0)
    }

    fn greyscale(self) -> Color {
        let [h, _, l] = self.get_hsl();
        Color::hsl(h, 0.0, l)
    }
}

/// The `%` of Perl on integers: the sign of the result is that of the
/// right operand.
fn perl_mod(v: f64, base: f64) -> f64 {
    v.trunc().rem_euclid(base)
}

fn adjust(v: f64, amount: f64, mark: u8) -> f64 {
    match mark {
        b'-' => v - amount,
        b'+' => v + amount,
        b'=' => amount,
        b'*' => v * amount / 100.0,
        _ => perl_mod(v + amount, 100.0),
    }
}

/// The value of the digits of a modifier, 0 if there are none.
fn amount(digits: &str) -> f64 {
    digits.parse::<f64>().unwrap_or(0.0)
}

/// The color with the modifiers, `[-+=*%][A-Za-z]\d*` each, applied.
pub(crate) fn transform(spec: &str, mods: &str, rgb: [f64; 3]) -> Result<Rgb, SpecError> {
    let mut color = Color::rgb(rgb[0], rgb[1], rgb[2]);
    let s = mods.as_bytes();
    let mut i = 0;
    while i + 1 < s.len() {
        let (mark, com) = (s[i], s[i + 1]);
        let n = s[i + 2..].iter().take_while(|c| c.is_ascii_digit()).count();
        let abs = amount(&mods[i + 2..i + 2 + n]);
        i += 2 + n;
        color = match com {
            b'l' => {
                let [h, s, l] = color.get_hsl();
                Color::hsl(h, s, adjust(l, abs, mark))
            }
            b'y' => color.set_luminance(adjust(color.get_luminance(), abs, mark)),
            b's' => {
                let [h, s, l] = color.get_hsl();
                Color::hsl(h, adjust(s, abs, mark), l)
            }
            b'i' => {
                let Rgb(r, g, b) = color.get_rgb();
                Color::rgb((255 - r).into(), (255 - g).into(), (255 - b).into())
            }
            b'g' => {
                let g = (color.get_luminance() * 255.0 / 100.0).trunc();
                Color::rgb(g, g, g)
            }
            b'G' => color.greyscale(),
            b'r' => {
                let dig = if mark == b'-' { -abs } else { abs };
                let [l, c, h] = color.get_lch();
                Color::lch(l, c, perl_mod(h + dig, 360.0))
            }
            b'h' | b'c' => {
                let [h, s, l] = color.get_hsl();
                let dig = if com == b'c' { 180.0 } else { abs };
                let dig = if mark == b'-' { -dig } else { dig };
                Color::hsl(perl_mod(h + dig, 360.0), s, l)
            }
            _ => {
                return Err(SpecError::new(
                    spec,
                    format!("invalid color adjustment: {}", &mods[i - 2 - n..i]),
                ));
            }
        };
    }
    Ok(color.get_rgb())
}

/// The color of `hsl()`, `lch()` or `lab()`.
pub(crate) fn space_rgb(spec: &str, full: &Full<'_>) -> Result<Rgb, SpecError> {
    let (Full::Hsl(t) | Full::Lch(t) | Full::Lab(t)) = *full else {
        unreachable!("not a color space");
    };
    let [x, y, z] = triplet(t)
        .map_err(|e| SpecError::new(spec, e))?
        .map(|v| v as f64);
    let color = match full {
        // the saturation and the lightness are percentages
        Full::Hsl(_) => Color::hsl(x, y.clamp(0.0, 100.0), z.clamp(0.0, 100.0)),
        Full::Lch(_) => Color::lch(x, y, z),
        _ => Color::lab(x, y, z),
    };
    Ok(color.get_rgb())
}

/// The luminance of a color: the L of Lab, cut to an integer, as the
/// luminance of Term::ANSIColor::Concise::ColorObject.
pub fn luminance(rgb: Rgb) -> f64 {
    Color::rgb(rgb.0 as f64, rgb.1 as f64, rgb.2 as f64).get_luminance()
}

/// The color of a spec of one full color, with its modifiers:
/// `color_object` of Term::ANSIColor::Concise.
pub fn color_object(spec: &str) -> Result<Rgb, SpecError> {
    let mut t = tokens(spec);
    // the tokens stop at a newline, which is not a part of a spec
    match (
        t.next(),
        t.next().or(spec.contains('\n').then_some(Token::Err("\n"))),
    ) {
        (Some(Token::Full(full, mods)), None) => full_color(spec, &full, mods),
        _ => Err(SpecError::new(spec, "not a full color spec")),
    }
}
