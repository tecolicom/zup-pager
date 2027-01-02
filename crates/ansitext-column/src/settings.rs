//! The settings of the layout and the rendering.

use crate::border::Border;
use crate::label::{Labels, Marks};
use ansitext::{FoldOptions, Width};
use ansitext_color::Painter;

/// How long lines are put in a pane
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineStyle {
    /// As they are
    #[default]
    None,
    /// Folded
    Wrap,
    /// Cut at the width
    Truncate,
}

/// What is filled with `fillup_str` at the end of a file
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fillup {
    /// Nothing
    #[default]
    None,
    /// The last pane
    Pane,
    /// The last page
    Page,
}

/// The colors of the border, the labels on it and the text
#[derive(Clone, Debug, Default)]
pub struct Colors {
    pub border: Option<Painter>,
    pub border_label: Option<Painter>,
    pub text: Option<Painter>,
}

/// The settings.  The names are those of the options of ansicolumn, with
/// the values its setup_options makes of them: `-D` and `-P` are given
/// as the settings they make, such as `height` and `linestyle`.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The width of the output
    pub width: usize,
    /// The number of panes (-C)
    pub panes: Option<usize>,
    /// The width of a pane (-S)
    pub pane_width: Option<usize>,
    /// Widen the panes to the width (-W)
    pub widen: bool,
    /// The height of a page with the border, or 0 for the height the text
    /// takes
    pub height: usize,
    pub border: Option<Border>,
    /// The margins of the text at the border have the color of the text, if any,
    /// and not of the border
    pub paint_margin: bool,
    pub fillup: Fillup,
    pub fillup_str: String,
    pub linestyle: LineStyle,
    /// The folding: boundary, linebreak, runin, runout, ambiguous,
    /// padchar, discard, and those of tabs.  The width, the margin and
    /// the padding are set for the panes.
    pub fold: FoldOptions,
    pub column_unit: usize,
    pub margin: usize,
    pub pagebreak: bool,
    pub ignore_empty: bool,
    /// Keep empty lines at the top of a pane
    pub white_space: bool,
    /// The empty lines put at the top and the bottom of every pane, which
    /// are in its height
    pub blank: (usize, usize),
    /// --intact: the lines joined by US are laid out as they are, and
    /// the lines joined by GS are kept in one pane
    pub intact: bool,
    /// Let the first line of a paragraph be at the bottom of a pane
    pub isolation: bool,
    /// The files side by side (-V)
    pub parallel: bool,
    /// Divide the files side by side into pages of the height (-P), which
    /// go on below in their columns; the others always are
    pub parallel_pages: bool,
    /// The names of the files above them in the parallel view
    pub filename: bool,
    pub filename_format: String,
    pub labels: Labels,
    pub page_labels: Labels,
    pub marks: Marks,
    pub colors: Colors,
}

impl Default for Settings {
    /// The settings of ansicolumn without options, in the width of 80
    fn default() -> Self {
        let mut fold = FoldOptions::new(Width::Unlimited);
        fold.discard.el = true;
        Settings {
            width: 80,
            panes: None,
            pane_width: None,
            widen: false,
            height: 0,
            border: None,
            paint_margin: false,
            fillup: Fillup::None,
            fillup_str: String::new(),
            linestyle: LineStyle::None,
            fold,
            column_unit: 8,
            margin: 1,
            pagebreak: true,
            ignore_empty: false,
            white_space: true,
            blank: (0, 0),
            intact: false,
            isolation: true,
            parallel: false,
            parallel_pages: false,
            filename: false,
            filename_format: ": %s".into(),
            labels: Labels::default(),
            page_labels: Labels::default(),
            marks: Marks::default(),
            colors: Colors::default(),
        }
    }
}

impl Settings {
    /// The width of a place of the border, or 0 without the border
    pub(crate) fn border_width(&self, place: crate::Place) -> usize {
        self.border.as_ref().map_or(0, |b| b.width(place))
    }

    /// The lines of the top and the bottom, with the empty lines of a pane
    pub(crate) fn border_height(&self) -> usize {
        let lines = self.border.as_ref().map_or(0, |b| {
            b.has_line(crate::Place::Top) as usize + b.has_line(crate::Place::Bottom) as usize
        });
        lines + self.blank.0 + self.blank.1
    }

    /// The room kept for run-in characters
    pub(crate) fn runin_margin(&self) -> usize {
        if self.fold.linebreak.runin {
            self.fold.runin
        } else {
            0
        }
    }
}
