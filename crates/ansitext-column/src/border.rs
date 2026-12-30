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

/// The widest gap taken: a wider one is no use, and would only take memory
const MAX_GAP: usize = 1000;

/// A piece of a border spec
struct Piece {
    name: String,
    draw: Vec<Part>,
    blank: Vec<Part>,
    /// The spaces between the panes, which have lines of their own
    gap: Option<usize>,
}

/// The digits at the end of the parts, taken off
fn take_digits<'a>(parts: &mut &'a str) -> &'a str {
    let n = parts.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (letters, digits) = parts.split_at(n);
    *parts = letters;
    digits
}

/// STYLE:DRAW:BLANK: the style, and the parts to draw and to leave
/// blank.  A number at the end of DRAW or BLANK is the gap.
fn piece(s: &str) -> Result<Piece, ColumnError> {
    let mut it = s.splitn(3, ':');
    let name = it.next().unwrap_or("");
    let mut draw = it.next().unwrap_or("");
    let mut blank = it.next().unwrap_or("");
    let minus = draw.starts_with('-');
    if minus {
        draw = &draw[1..];
    }
    let parts = |x: &str| {
        x.chars()
            .map(|c| Part::of(c).ok_or_else(|| ColumnError::UnknownPart(s.to_string())))
            .collect::<Result<Vec<_>, _>>()
    };
    let digits = take_digits(&mut draw);
    let mut draw = parts(draw)?;
    let more = take_digits(&mut blank);
    if !digits.is_empty() && !more.is_empty() {
        return Err(ColumnError::ManyGaps(s.to_string()));
    }
    let blank = parts(blank)?;
    let gap = match [digits, more].concat().as_str() {
        "" => None,
        d => Some(
            d.parse()
                .ok()
                .filter(|&n| n <= MAX_GAP)
                .ok_or_else(|| ColumnError::GapTooLarge(s.to_string()))?,
        ),
    };
    if minus || draw.is_empty() {
        let not = if minus { draw } else { blank.clone() };
        draw = PARTS.into_iter().filter(|p| !not.contains(p)).collect();
    }
    Ok(Piece {
        name: name.replace('-', "_"),
        draw,
        blank,
        gap,
    })
}

/// The rows of a part: the rows given are repeated
fn three(r: &[&str]) -> [String; 3] {
    if r.is_empty() {
        Default::default()
    } else {
        std::array::from_fn(|i| r[i % r.len()].to_string())
    }
}

/// What a part of the border is taken from: a style, or one whose center
/// is made with a gap
#[derive(Clone)]
struct Source {
    style: &'static Style,
    /// The number of the piece, and the rows of the center: the right,
    /// the gap and the left
    center: Option<(usize, [String; 3])>,
}

impl Source {
    /// The gap has no effect on a style without the left and the right
    fn new(style: &'static Style, piece: usize, gap: Option<usize>) -> Source {
        let (left, right) = (three(style.left), three(style.right));
        let center = gap
            .filter(|_| left.iter().chain(&right).any(|s| !s.is_empty()))
            .map(|n| {
                let row = |i: usize| format!("{}{}{}", right[i], " ".repeat(n), left[i]);
                (piece, std::array::from_fn(row))
            });
        Source { style, center }
    }

    fn rows(&self, p: Part) -> [String; 3] {
        match &self.center {
            Some((_, rows)) if p == Part::C => rows.clone(),
            _ => three(self.style.rows(p)),
        }
    }

    /// Whether both are of one style.  That with a gap is a style of its
    /// own.
    fn same(&self, other: &Source) -> bool {
        let piece = |s: &Source| s.center.as_ref().map(|c| c.0);
        std::ptr::eq(self.style, other.style) && piece(self) == piece(other)
    }
}

impl Border {
    /// Parse STYLE[:DRAW[:BLANK]] joined by +.  Each part is taken from the
    /// last style which draws it or leaves it blank.  A number at the end of
    /// DRAW or BLANK (`box:1`, `frame:bc1`) gives the panes lines of their
    /// own, with that many spaces between them.
    pub fn parse(spec: &str) -> Result<Border, ColumnError> {
        let unknown = || ColumnError::UnknownStyle(spec.to_string());
        let mut from: [Option<Source>; 5] = Default::default();
        let mut how = [How::None; 5];
        for (i, s) in spec.split('+').enumerate() {
            let Piece {
                name,
                draw,
                blank,
                gap,
            } = piece(s)?;
            let source = Source::new(find(&name).ok_or_else(unknown)?, i, gap);
            for &p in blank.iter().chain(&draw) {
                from[p.index()] = Some(source.clone());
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
            How::Draw => from[p.index()]
                .as_ref()
                .map_or("", |s| s.style.line(p))
                .to_string(),
            How::Blank => " ".to_string(),
            How::None => String::new(),
        };
        let (top, bottom) = (line(Part::T), line(Part::B));
        let fill = |row: usize| {
            let l = [top.as_str(), "", bottom.as_str()][row];
            if l.is_empty() { " " } else { l }.to_string()
        };
        let rows = |p: Part| -> [String; 3] {
            let source = from[p.index()].as_ref();
            let mut row = source.map_or_else(Default::default, |s| s.rows(p));
            if how[p.index()] == How::Blank {
                let n = row[1].chars().count();
                return std::array::from_fn(|i| fill(i).repeat(n));
            }
            for (i, l) in [(0, Part::T), (2, Part::B)] {
                let keep = how[l.index()] == How::Draw
                    && source.is_some_and(|s| {
                        from[l.index()].as_ref().is_some_and(|t| s.same(t))
                            || !s.style.line(l).is_empty()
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
