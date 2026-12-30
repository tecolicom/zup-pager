//! The numbers of the sequences of a spec, and the sequences made of
//! them: `ansi_numbers`, `ansi_code` and `csi_code` of
//! Term::ANSIColor::Concise.

use crate::config::{Config, SpecError};
use crate::spec::{Token, tokens};

/// An item of a spec: an SGR parameter, or a sequence of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Sgr(String),
    /// The name of the sequence and its parameters.
    Csi(String, Vec<String>),
}

const FG: u32 = 0;
const BG: u32 = 10;
const UL: u32 = 20;

/// The color numbers for the target: separate items, or one item
/// joined with colons for the underline.
fn color_numbers(target: u32, kind: u32, values: Vec<String>, out: &mut Vec<Item>) {
    let n = 38 + target;
    if target != UL {
        out.push(Item::Sgr(n.to_string()));
        out.push(Item::Sgr(kind.to_string()));
        out.extend(values.into_iter().map(Item::Sgr));
    } else {
        // ITU-T T.416: 2:[color space]:R:G:B, the color space left empty
        let mut v = vec![n.to_string(), kind.to_string()];
        if kind == 2 {
            v.push(String::new());
        }
        v.extend(values);
        out.push(Item::Sgr(v.join(":")));
    }
}

/// The number of a basic 16 color, or 39 for the default.
fn c16_number(c: u8) -> u32 {
    let base = match c.to_ascii_uppercase() {
        b'K' => 0,
        b'R' => 1,
        b'G' => 2,
        b'Y' => 3,
        b'B' => 4,
        b'M' => 5,
        b'C' => 6,
        b'W' => 7,
        _ => return 39,
    };
    base + if c.is_ascii_uppercase() { 30 } else { 90 }
}

/// The number of `000`..`555` and `L00`..`L25` in the 256 colors.
fn ansi256_number(code: &str) -> u32 {
    let d: Vec<u32> = code
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|c| (c - b'0') as u32)
        .collect();
    if code.as_bytes()[0].is_ascii_digit() {
        d[0] * 36 + d[1] * 6 + d[2] + 16
    } else {
        match d[0] * 10 + d[1] {
            0 => 16,
            25 => 231,
            n => n - 1 + 232,
        }
    }
}

fn effect_number(c: u8) -> Option<u32> {
    Some(match c {
        b'Z' => 0,
        b'D' => 1,
        b'P' => 2,
        b'I' => 3,
        b'U' => 4,
        b'F' => 5,
        b'Q' => 6,
        b'S' => 7,
        b'H' => 8,
        b'X' => 9,
        _ => return None,
    })
}

/// The items of a spec.
pub(crate) fn ansi_numbers(spec: &str, cfg: &Config) -> Result<Vec<Item>, SpecError> {
    let mut out = Vec::new();
    let mut target = FG;
    for tok in tokens(spec) {
        match tok {
            Token::Slash => target = if target == BG { FG } else { BG },
            Token::Reset => target = FG,
            Token::Uline => target = UL,
            Token::Full(full, mods) => {
                let (kind, values) = crate::rgb::rgb_seq(spec, &full, mods, cfg)?;
                color_numbers(target, kind, values, &mut out);
            }
            Token::C256(code) => {
                color_numbers(target, 5, vec![ansi256_number(code).to_string()], &mut out);
            }
            Token::C16(c) => {
                let n = c16_number(c);
                if target == UL && n != 39 {
                    // 30-37 and 90-97 have no counterpart for underline
                    let i = if n < 90 { n - 30 } else { n - 90 + 8 };
                    color_numbers(target, 5, vec![i.to_string()], &mut out);
                } else {
                    out.push(Item::Sgr((n + target).to_string()));
                }
            }
            Token::Value(values) => out.push(Item::Sgr(format!("{}{values}", 38 + target))),
            Token::Efct(e) => {
                let (offset, e) = match e.strip_prefix('~') {
                    Some(e) => (20, e),
                    None => (0, e),
                };
                let (c, style) = e.split_at(1);
                if let Some(n) = effect_number(c.as_bytes()[0].to_ascii_uppercase()) {
                    out.push(Item::Sgr(format!("{}{style}", n + offset)));
                }
            }
            Token::Csi(name, params) => {
                let name = name.to_ascii_uppercase();
                if name != "SGR" && params.contains(':') {
                    return Err(SpecError::new(spec, format!("{{{name}({params})}}")));
                }
                let params = params
                    .split(|c: char| !(c.is_ascii_digit() || c == ':'))
                    .filter(|p| !p.is_empty())
                    .map(String::from)
                    .collect();
                out.push(Item::Csi(name, params));
            }
            Token::CsiAbbr => out.push(Item::Csi("EL".into(), vec![])),
            Token::Err(rest) => return Err(SpecError::new(spec, format!("{rest:?}"))),
        }
        if cfg.split_ansi
            && let Some(i) = out.iter().position(|x| matches!(x, Item::Sgr(_)))
        {
            let sgr = out
                .split_off(i)
                .into_iter()
                .map(|x| match x {
                    Item::Sgr(s) => s,
                    Item::Csi(..) => unreachable!("an SGR item is followed only by SGR items"),
                })
                .collect();
            out.push(Item::Csi("SGR".into(), sgr));
        }
    }
    Ok(out)
}

/// The fixed sequences, which take no parameters.
fn other_sequence(name: &str) -> Option<&'static str> {
    Some(match name {
        "CSI" => "\x1b[",
        "OSC" => "\x1b]",
        "RIS" => "\x1bc",
        "DECSC" => "\x1b7",
        "DECRC" => "\x1b8",
        "DECEC" => "\x1b[?25h",
        "DECDC" => "\x1b[?25l",
        "DECELRM" => "\x1b[?69h",
        "DECDLRM" => "\x1b[?69l",
        _ => return None,
    })
}

fn csi_terminator(name: &str) -> Option<char> {
    Some(match name {
        "ICH" => '@',
        "CUU" => 'A',
        "CUD" => 'B',
        "CUF" => 'C',
        "CUB" => 'D',
        "CNL" => 'E',
        "CPL" => 'F',
        "CHA" => 'G',
        "CUP" => 'H',
        "ED" => 'J',
        "EL" => 'K',
        "IL" => 'L',
        "DL" => 'M',
        "DCH" => 'P',
        "SU" => 'S',
        "SD" => 'T',
        "ECH" => 'X',
        "VPA" => 'd',
        "VPR" => 'e',
        "HVP" => 'f',
        "SGR" => 'm',
        "DSR" => 'n',
        "SCP" => 's',
        "RCP" => 'u',
        "CPR" => 'R',
        "STBM" => 'r',
        "SLRM" => 's',
        _ => return None,
    })
}

/// The sequence of a name, such as `CUP`, `EL` or `SGR`, with its
/// parameters.
pub fn csi_code(name: &str, params: &[&str]) -> Result<String, SpecError> {
    if let Some(seq) = other_sequence(name) {
        return Ok(seq.into());
    }
    let c = csi_terminator(name).ok_or_else(|| SpecError::new(name, "unknown ANSI name"))?;
    let params = match params {
        [p] if name == "SGR" && !p.is_empty() && p.bytes().all(|c| c == b'0') => &[][..],
        _ => params,
    };
    Ok(format!("\x1b[{}{c}", params.join(";")))
}

/// The sequences of a spec.
pub fn ansi_code(spec: &str, cfg: &Config) -> Result<String, SpecError> {
    let items = ansi_numbers(spec, cfg)?;
    let mut code = String::new();
    let mut sgr: Vec<&str> = Vec::new();
    for item in &items {
        match item {
            Item::Sgr(s) => sgr.push(s),
            Item::Csi(name, params) => {
                if !sgr.is_empty() {
                    code += &csi_code("SGR", &sgr)?;
                    sgr.clear();
                }
                let p: Vec<&str> = params.iter().map(String::as_str).collect();
                code += &csi_code(name, &p)
                    .map_err(|e| SpecError::new(spec, format!("{}: {:?}", e.reason, e.spec)))?;
            }
        }
    }
    if !sgr.is_empty() {
        code += &csi_code("SGR", &sgr)?;
    }
    Ok(code)
}
