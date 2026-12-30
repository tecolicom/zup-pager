//! What the drawing does: the keys of the config of md.pm (App-mdee 2.00,
//! md.pm 835-894), with the same names.

use crate::colormap::{Colormap, HIDE, Mode};
use std::fmt;

/// An error in a setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsError(pub String);

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SettingsError {}

/// How much is done to the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The source as it is.
    Source = 0,
    /// The source colored, with every mark.
    Color = 1,
    /// Marks hidden, tables formatted, paragraphs joined and folded: what
    /// mdee shows.
    Format = 2,
}

/// What is left out of the text (md.pm `omit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Omit {
    Comment,
    FrontMatter,
    Escape,
    Attribute,
}

/// How the lines of a paragraph are joined (md.pm `refill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RefillMode {
    #[default]
    Off,
    /// A newline in a paragraph is a space, or nothing between wide
    /// characters.
    Commonmark,
    /// A newline in a paragraph is kept as a line break.
    Breaks,
}

impl RefillMode {
    /// The mode of a name (md.pm `refill_mode`): `qiita` and `zenn` are
    /// `breaks`; `1` and the empty name are `commonmark`.
    pub fn from_name(name: &str) -> Result<RefillMode, SettingsError> {
        match name {
            "" | "1" | "commonmark" => Ok(RefillMode::Commonmark),
            "breaks" | "qiita" | "zenn" => Ok(RefillMode::Breaks),
            "0" | "none" => Ok(RefillMode::Off),
            _ => Err(SettingsError(format!(
                "refill: commonmark, breaks, qiita, zenn or none expected: {name}"
            ))),
        }
    }
}

/// The look of a table (md.pm `table_style`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TableStyle {
    /// Column separators, with box-drawing characters when `rule` is on.
    #[default]
    Lattice,
    /// Rules above, below and under the head; no separators.
    ThreeLine,
    /// Spaces and the rule under the head only.
    Simple,
}

/// What of a table kept intact is kept in one pane (md.pm `keep.table`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeepTable {
    None,
    /// The lines of a row.
    Row,
    /// Also the head, the rule under it and the first row, and the rule
    /// under the table with the last row.
    #[default]
    Head,
    /// The whole table.
    All,
}

impl KeepTable {
    /// The names of md.pm: none, row, head and all.
    pub fn from_name(name: &str) -> Option<KeepTable> {
        Some(match name {
            "none" => KeepTable::None,
            "row" => KeepTable::Row,
            "head" => KeepTable::Head,
            "all" => KeepTable::All,
            _ => return None,
        })
    }
}

/// What of a block is kept in one pane (md.pm `keep`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keep {
    /// What of a table is kept, when it is kept intact.
    pub table: KeepTable,
    /// The lines of text kept with a heading before them (0: none).
    pub heading_with: usize,
    /// The same for a list item of one line and its description, and a
    /// term and its definition, after an empty line.
    pub item_with: usize,
}

/// The settings of the drawing.  The default is that of md.pm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    pub base_color: Option<String>,
    pub colormap: Colormap,
    /// How the colors are made (24-bit colors, and so on).
    pub color: ansitext_color::Config,
    pub osc8: bool,
    /// `hashed.h1` to `hashed.h6`: the marks of a heading repeated at its
    /// end.
    pub hashed: [bool; 6],
    pub omit: Vec<Omit>,
    pub heading_markup: bool,
    pub cjk_friendly: bool,
    pub tick_open: String,
    pub tick_close: String,
    pub fold: bool,
    pub fold_width: usize,
    pub fold_runin: usize,
    pub fold_runout: usize,
    pub fold_boundary: String,
    pub refill: RefillMode,
    pub table: bool,
    pub table_trim: bool,
    pub table_style: TableStyle,
    pub rule: bool,
    pub table_width: usize,
    pub table_cell_mark: String,
    pub table_wrap_mark: String,
    pub keep: Keep,
    /// The parts kept intact by ansicolumn --intact, separated by colons:
    /// `table` joins the lines of a table by US, and by GS what is kept
    /// in one pane.
    pub intact: String,
    /// The labels shown (md.pm `--show`): one which is false is not
    /// colored, and the marks of its kind are left as they are.  `all`
    /// sets all the labels, and `header` the headings.
    pub show: std::collections::BTreeMap<String, bool>,
    /// The images: the directory of their paths, and those shown
    pub image: crate::image::ImageSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings::md(Mode::Light)
    }
}

impl Settings {
    /// The defaults of md.pm, in a mode.
    pub fn md(mode: Mode) -> Settings {
        Settings {
            mode,
            base_color: None,
            colormap: Colormap::new(mode, None),
            color: ansitext_color::Config::default(),
            osc8: true,
            hashed: [false; 6],
            omit: Vec::new(),
            heading_markup: false,
            cjk_friendly: false,
            tick_open: "`".into(),
            tick_close: "\u{b4}".into(),
            fold: false,
            fold_width: 80,
            fold_runin: 4,
            fold_runout: 4,
            fold_boundary: "word".into(),
            refill: RefillMode::Off,
            table: true,
            table_trim: true,
            table_style: TableStyle::Lattice,
            rule: true,
            table_width: 0,
            table_cell_mark: String::new(),
            table_wrap_mark: String::new(),
            keep: Keep::default(),
            intact: String::new(),
            show: Default::default(),
            image: Default::default(),
        }
    }

    /// The defaults of mdee: the themes hashed, nomark, markcell and
    /// doubleline, with fold, refill and table on.  The double underline
    /// of doubleline is given without looking at the terminal.
    pub fn mdee_default(mode: Mode) -> Settings {
        Settings::mdee(mode, None)
    }

    /// The defaults of mdee, with a base color (`--base-color`).
    pub fn mdee(mode: Mode, base_color: Option<&str>) -> Settings {
        let mut s = Settings::md(mode);
        if let Some(b) = base_color.filter(|b| !b.is_empty()) {
            s.base_color = Some(b.to_string());
            s.colormap = Colormap::new(mode, Some(b));
        }
        s.hashed = [false, false, true, true, true, true];
        for label in ["emphasis_mark", "code_tick", "link_mark", "br_mark"] {
            s.set_color(label, HIDE);
        }
        s.omit = vec![Omit::Escape];
        s.table_cell_mark = "\u{2023}".into();
        s.set_color("h4", "${base}U:2;D");
        s.fold = true;
        s.table_width = s.fold_width;
        s.refill = RefillMode::Commonmark;
        s.table = true;
        s
    }

    fn set_color(&mut self, label: &str, spec: &str) {
        self.colormap
            .set(label, spec)
            .unwrap_or_else(|e| panic!("a default color: {e}"));
    }

    /// Whether the label is shown (`show`).
    pub fn is_shown(&self, label: &str) -> bool {
        let heading = label.len() == 2 && label.starts_with('h');
        self.show
            .get(label)
            .or_else(|| heading.then(|| self.show.get("header")).flatten())
            .or_else(|| self.show.get("all"))
            .copied()
            .unwrap_or(true)
    }

    /// Whether the part (`table`) is kept intact.
    pub fn is_intact(&self, name: &str) -> bool {
        self.intact.split(':').any(|n| n == name)
    }

    /// The marks of a heading are repeated at its end.
    pub fn is_hashed(&self, level: u8) -> bool {
        usize::from(level)
            .checked_sub(1)
            .and_then(|i| self.hashed.get(i))
            .copied()
            .unwrap_or(false)
    }
}
