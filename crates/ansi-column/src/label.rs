//! Labels on the border, and the marks in them.

use crate::error::ColumnError;

/// A label: the column from the edge (`@N`), the format and whether it
/// has a mark
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Label {
    pub offset: Option<usize>,
    pub format: String,
    pub marked: bool,
}

/// The labels at the corners and the middles of the top and the bottom
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Labels {
    pub nw: Option<Label>,
    pub n: Option<Label>,
    pub ne: Option<Label>,
    pub sw: Option<Label>,
    pub s: Option<Label>,
    pub se: Option<Label>,
}

/// The marks of `%L %R %U %D`, where there is something in the
/// direction, and where there is nothing (`_end`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marks {
    pub left: String,
    pub right: String,
    pub up: String,
    pub down: String,
    pub left_end: String,
    pub right_end: String,
    pub up_end: String,
    pub down_end: String,
}

impl Default for Marks {
    fn default() -> Self {
        Marks {
            left: "<".into(),
            right: ">".into(),
            up: "^".into(),
            down: "v".into(),
            left_end: String::new(),
            right_end: String::new(),
            up_end: String::new(),
            down_end: String::new(),
        }
    }
}

impl Marks {
    /// Set a mark by its name (`LEFT`, `RIGHT_END` and so on, in any case)
    pub fn set(&mut self, name: &str, text: &str) -> Result<(), ColumnError> {
        let m = match name.to_ascii_uppercase().as_str() {
            "LEFT" => &mut self.left,
            "RIGHT" => &mut self.right,
            "UP" => &mut self.up,
            "DOWN" => &mut self.down,
            "LEFT_END" => &mut self.left_end,
            "RIGHT_END" => &mut self.right_end,
            "UP_END" => &mut self.up_end,
            "DOWN_END" => &mut self.down_end,
            _ => return Err(ColumnError::UnknownMark(name.to_string())),
        };
        *m = text.to_string();
        Ok(())
    }
}

impl Labels {
    /// The labels of `--label POS=FORMAT`: the positions are nw, n, ne,
    /// sw, s and se in any case, and a later one wins.  `@N` at the end
    /// of the format is the column from the edge.  An empty format is
    /// no label.
    pub fn parse(pairs: &[(String, String)]) -> Labels {
        let mut l = Labels::default();
        for (key, format) in pairs {
            let slot = match key.to_ascii_lowercase().as_str() {
                "nw" => &mut l.nw,
                "n" => &mut l.n,
                "ne" => &mut l.ne,
                "sw" => &mut l.sw,
                "s" => &mut l.s,
                "se" => &mut l.se,
                _ => continue,
            };
            if format.is_empty() {
                *slot = None;
                continue;
            }
            let mut format = format.as_str();
            let mut offset = None;
            if let Some(at) = format.rfind('@') {
                let digits = &format[at + 1..];
                if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                    offset = digits.parse().ok();
                    format = &format[..at];
                }
            }
            let marked = ["%L", "%R", "%U", "%D"].iter().any(|m| format.contains(m));
            *slot = Some(Label {
                offset,
                format: format.to_string(),
                marked,
            });
        }
        l
    }
}
