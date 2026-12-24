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
