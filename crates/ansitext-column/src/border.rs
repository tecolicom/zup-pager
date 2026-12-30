//! Border styles, as App::ansicolumn::Border has them.

use crate::error::ColumnError;
use crate::styles::STYLES;

/// A style in the table: the top and bottom lines, and the rows of the
/// left, center and right.  A row list of one is used on all the rows;
/// the second is for the middle and the third for the bottom.
pub(crate) struct Style {
    pub top: &'static str,
    pub bottom: &'static str,
    pub left: &'static [&'static str],
    pub center: &'static [&'static str],
    pub right: &'static [&'static str],
}

impl Style {
    fn line(&self, p: Part) -> &'static str {
        match p {
            Part::T => self.top,
            Part::B => self.bottom,
            _ => "",
        }
    }
    fn rows(&self, p: Part) -> &'static [&'static str] {
        match p {
            Part::L => self.left,
            Part::C => self.center,
            Part::R => self.right,
            _ => &[],
        }
    }
}

/// A place of the border
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Top,
    Bottom,
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    T,
    B,
    L,
    R,
    C,
}

const PARTS: [Part; 5] = [Part::T, Part::B, Part::L, Part::R, Part::C];

impl Part {
    fn index(self) -> usize {
        self as usize
    }
    fn of(c: char) -> Option<Part> {
        Some(match c {
            't' | 'n' => Part::T,
            'b' | 's' => Part::B,
            'l' | 'w' => Part::L,
            'r' | 'e' => Part::R,
            'c' => Part::C,
            _ => return None,
        })
    }
}

/// A border: the lines of the top and the bottom, the rows of the left,
/// the center and the right, and the margin between them and the text
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Border {
    top: String,
    bottom: String,
    left: [String; 3],
    center: [String; 3],
    right: [String; 3],
    inset: (usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    None,
    Draw,
    Blank,
}

fn find(name: &str) -> Option<&'static Style> {
    STYLES.iter().find(|(n, _)| *n == name).map(|(_, s)| s)
}

/// STYLE:DRAW:BLANK: the style, and the parts to draw and to leave blank
fn piece(s: &str) -> Result<(String, Vec<Part>, Vec<Part>), ColumnError> {
    let mut it = s.splitn(3, ':');
    let name = it.next().unwrap_or("");
    let mut draw = it.next().unwrap_or("");
    let blank = it.next().unwrap_or("");
    let minus = draw.starts_with('-');
    if minus {
        draw = &draw[1..];
    }
    let parts = |x: &str| {
        x.chars()
            .map(|c| Part::of(c).ok_or_else(|| ColumnError::UnknownPart(s.to_string())))
            .collect::<Result<Vec<_>, _>>()
    };
    let (mut draw, blank) = (parts(draw)?, parts(blank)?);
    if minus || draw.is_empty() {
        let not = if minus { draw } else { blank.clone() };
        draw = PARTS.into_iter().filter(|p| !not.contains(p)).collect();
    }
    Ok((name.replace('-', "_"), draw, blank))
}

impl Border {
    /// Parse STYLE[:DRAW[:BLANK]] joined by +.  Each part is taken from the
    /// last style which draws it or leaves it blank.
    pub fn parse(spec: &str) -> Result<Border, ColumnError> {
        let unknown = || ColumnError::UnknownStyle(spec.to_string());
        let mut from: [Option<&Style>; 5] = [None; 5];
        let mut how = [How::None; 5];
        for s in spec.split('+') {
            let (name, draw, blank) = piece(s)?;
            let style = find(&name).ok_or_else(unknown)?;
            for &p in blank.iter().chain(&draw) {
                from[p.index()] = Some(style);
            }
            for &p in &blank {
                how[p.index()] = How::Blank;
            }
            for &p in &draw {
                how[p.index()] = How::Draw;
            }
        }
        if from.iter().all(Option::is_none) {
            return Err(unknown());
        }
        let line = |p: Part| match how[p.index()] {
            How::Draw => from[p.index()].map_or("", |s| s.line(p)).to_string(),
            How::Blank => " ".to_string(),
            How::None => String::new(),
        };
        let (top, bottom) = (line(Part::T), line(Part::B));
        let fill = |row: usize| {
            let l = [top.as_str(), "", bottom.as_str()][row];
            if l.is_empty() { " " } else { l }.to_string()
        };
        let rows = |p: Part| -> [String; 3] {
            let r = from[p.index()].map_or(&[][..], |s| s.rows(p));
            let mut row: [String; 3] = if r.is_empty() {
                Default::default()
            } else {
                std::array::from_fn(|i| r[i % r.len()].to_string())
            };
            if how[p.index()] == How::Blank {
                let n = row[1].chars().count();
                return std::array::from_fn(|i| fill(i).repeat(n));
            }
            for (i, l) in [(0, Part::T), (2, Part::B)] {
                let keep = how[l.index()] == How::Draw
                    && from[p.index()].is_some_and(|s| {
                        from[l.index()].is_some_and(|t| std::ptr::eq(s, t)) || !s.line(l).is_empty()
                    });
                if !keep {
                    row[i] = row[1].clone();
                }
            }
            row
        };
        Ok(Border {
            left: rows(Part::L),
            center: rows(Part::C),
            right: rows(Part::R),
            top,
            bottom,
            inset: (1, 1),
        })
    }

    /// The margin between the lines and the text, on the left and the
    /// right of the text
    pub fn with_inset(mut self, left: usize, right: usize) -> Border {
        self.inset = (left, right);
        self
    }

    /// The margins of the text on the left and the right
    pub fn inset(&self) -> (usize, usize) {
        self.inset
    }

    fn fill(&self, row: usize) -> &str {
        let l = [self.top.as_str(), "", self.bottom.as_str()][row.min(2)];
        if l.is_empty() { " " } else { l }
    }

    /// The top or bottom line, or the string of the left, right or center
    /// on the row (0: the top, 1: the middle, 2: the bottom), with the margin
    pub fn get(&self, place: Place, row: usize) -> String {
        let row = row.min(2);
        let line = match place {
            Place::Top => return self.top.clone(),
            Place::Bottom => return self.bottom.clone(),
            Place::Left => &self.left[row],
            Place::Center => &self.center[row],
            Place::Right => &self.right[row],
        };
        let fill = self.fill(row);
        let (l, r) = self.inset;
        let mut s = String::new();
        if place != Place::Left {
            s.push_str(&fill.repeat(r));
        }
        s.push_str(line);
        if place != Place::Right {
            s.push_str(&fill.repeat(l));
        }
        s
    }

    /// The columns of the place with the margin, as `get(place, 0)` has
    pub fn width(&self, place: Place) -> usize {
        self.get(place, 0).chars().count()
    }

    /// The columns of the line of the left, center or right, without the
    /// margin; 1 or 0 for the top and the bottom
    #[doc(hidden)]
    pub fn line_width(&self, place: Place) -> usize {
        match place {
            Place::Top | Place::Bottom => self.has_line(place) as usize,
            Place::Left => self.left[0].chars().count(),
            Place::Center => self.center[0].chars().count(),
            Place::Right => self.right[0].chars().count(),
        }
    }

    /// Whether the top or the bottom has a line (a blank one, too)
    #[doc(hidden)]
    pub fn has_line(&self, place: Place) -> bool {
        match place {
            Place::Top => !self.top.is_empty(),
            Place::Bottom => !self.bottom.is_empty(),
            _ => false,
        }
    }
}

/// The names of the border styles
#[doc(hidden)]
pub fn border_styles() -> Vec<&'static str> {
    STYLES.iter().map(|(n, _)| *n).collect()
}
