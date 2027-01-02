//! The options of ansicolumn, and the settings of ansitext-column they make.

use crate::CliError;
use ansitext::{Ambiguous, Boundary, Linebreak};
use ansitext_color::{Config, Painter};
use ansitext_column::{Border, ColumnError, Fillup, Labels, LineStyle, Marks, Settings};
use getopt_ex::getopt::{Item, Kind, Spec, parse};
use getopt_ex::rpn::rpn_calc;

const fn spec(name: &'static str, aliases: &'static [&'static str], kind: Kind) -> Spec {
    Spec {
        name,
        aliases,
        kind,
    }
}

/// The options of ansicolumn which atcolumn takes, as App::ansicolumn has them
const SPECS: &[Spec] = &[
    spec("debug", &[], Kind::Flag),
    spec("help", &["h"], Kind::Flag),
    spec("version", &["v"], Kind::Flag),
    spec("width", &["w", "c"], Kind::Required),
    spec("document", &["D"], Kind::Negatable),
    spec("parallel", &["V"], Kind::Negatable),
    spec("filename", &["H"], Kind::Negatable),
    spec("filename_format", &[], Kind::Required),
    spec("ignore_empty", &["I"], Kind::Negatable),
    spec("page", &["P"], Kind::OptionalInt),
    spec("no_page", &[], Kind::Flag),
    spec("pane", &["C"], Kind::Required),
    spec("pane_width", &["S", "pw"], Kind::Required),
    spec("widen", &["W"], Kind::Negatable),
    spec("height", &[], Kind::Required),
    spec("column_unit", &["cu"], Kind::RequiredInt),
    spec("margin", &[], Kind::RequiredInt),
    spec("tabstop", &[], Kind::RequiredInt),
    spec("tabhead", &[], Kind::Required),
    spec("tabspace", &[], Kind::Required),
    spec("tabstyle", &["ts"], Kind::Optional),
    spec("linestyle", &["ls"], Kind::Required),
    spec("boundary", &[], Kind::Required),
    spec("linebreak", &["lb"], Kind::Required),
    spec("runin", &[], Kind::RequiredInt),
    spec("runout", &[], Kind::RequiredInt),
    spec("runlen", &[], Kind::RequiredInt),
    spec("pagebreak", &[], Kind::Negatable),
    spec("border", &[], Kind::Optional),
    spec("B", &[], Kind::Flag),
    spec("no_border", &[], Kind::Flag),
    spec("border_style", &["bs"], Kind::Required),
    spec("inset", &[], Kind::Required),
    spec("paint_margin", &[], Kind::Flag),
    spec("label", &[], Kind::Hash),
    spec("page_label", &[], Kind::Hash),
    spec("mark", &[], Kind::Hash),
    spec("white_space", &[], Kind::Negatable),
    spec("isolation", &[], Kind::Negatable),
    spec("fillup", &[], Kind::Optional),
    spec("F", &[], Kind::Flag),
    spec("fillup_str", &[], Kind::Optional),
    spec("ambiguous", &[], Kind::Required),
    spec("discard_el", &[], Kind::Negatable),
    spec("padchar", &[], Kind::Required),
    spec("colormap", &["cm"], Kind::List),
    spec("highlight", &["hi"], Kind::Optional),
    spec("no_highlight", &[], Kind::Flag),
    spec("no_hi", &[], Kind::Flag),
    spec("table", &["t"], Kind::Flag),
    spec("table_columns_limit", &["l"], Kind::RequiredInt),
    spec("table_right", &["R"], Kind::Required),
    spec("table_center", &[], Kind::Required),
    spec("item_format", &[], Kind::Required),
    spec("table_wrap_mark", &[], Kind::Required),
    spec("table_cell_mark", &[], Kind::Required),
    spec("table_head", &[], Kind::RequiredInt),
    spec("table_group", &[], Kind::Negatable),
    spec("table_remove", &["K"], Kind::Required),
    spec("table_tight", &[], Kind::Negatable),
    spec("padding", &[], Kind::Negatable),
    spec("separator", &["s"], Kind::Required),
    spec("regex_sep", &["r"], Kind::Flag),
    spec("output_separator", &["o"], Kind::Required),
    spec("pages", &[], Kind::Negatable),
    spec("intact", &[], Kind::Negatable),
    // not supported
    spec("fillrows", &["x"], Kind::Flag),
    spec("table_align", &["A"], Kind::Negatable),
    spec("table_tabs", &["T"], Kind::Incr),
    spec("table_squeeze", &[], Kind::Negatable),
    spec("up", &["U"], Kind::Optional),
    spec("cell", &["X"], Kind::Required),
    spec("paragraph", &["p"], Kind::Negatable),
    spec("ignore_space", &["is"], Kind::Negatable),
    spec("pane_osc", &[], Kind::Negatable),
    spec("ask_geometry", &[], Kind::Negatable),
    spec("factotum", &[], Kind::List),
    spec("2up", &[], Kind::Flag),
    spec("3up", &[], Kind::Flag),
    spec("4up", &[], Kind::Flag),
    spec("5up", &[], Kind::Flag),
    spec("6up", &[], Kind::Flag),
    spec("7up", &[], Kind::Flag),
    spec("8up", &[], Kind::Flag),
    spec("9up", &[], Kind::Flag),
];

/// The first of the options which are not supported
const UNSUPPORTED: &str = "fillrows";

fn supported(name: &str) -> bool {
    let first = SPECS.iter().position(|s| s.name == UNSUPPORTED).unwrap();
    SPECS[..first].iter().any(|s| s.name == name)
}

/// The names of the tab styles of Text::ANSI::Fold
pub const TABSTYLES: &[&str] = &[
    "arrow",
    "bar",
    "blank",
    "block",
    "circle-arrow",
    "cuneiform",
    "curved-arrow",
    "dash",
    "dot",
    "double-arrow",
    "emspace",
    "harpoon",
    "middle-dot",
    "needle",
    "pin",
    "shade",
    "shadow-arrow",
    "space",
    "squat-arrow",
    "squiggle",
    "symbol",
    "triangle",
    "triple-arrow",
    "wave-arrow",
    "white-arrow",
];

/// The names `--highlight` takes, before `:STYLE`; the first two are for
/// zup only
pub const HIGHLIGHTERS: &[&str] = &[
    "irosashi",
    "iro",
    "pandoc",
    "skylighting",
    "sky",
    "sourcehighlight",
    "gnu",
];

/// Whether the name is of a highlighter
pub fn is_highlighter(name: &str) -> bool {
    HIGHLIGHTERS.contains(&name.split(':').next().unwrap_or(""))
}

/// The values of the options of ansicolumn, with the defaults of
/// App::ansicolumn
#[derive(Clone, Debug)]
pub struct ColumnOpts {
    pub debug: bool,
    pub width: Option<usize>,
    pub document: bool,
    pub parallel: Option<bool>,
    pub filename: bool,
    pub filename_format: String,
    pub ignore_empty: bool,
    pub page: Option<usize>,
    pub pane: Option<usize>,
    pub pane_width: Option<usize>,
    pub widen: Option<bool>,
    pub height: usize,
    pub column_unit: usize,
    pub margin: usize,
    pub tabstop: usize,
    pub tabhead: Option<String>,
    pub tabspace: Option<String>,
    pub tabstyle: Option<String>,
    pub linestyle: String,
    pub boundary: String,
    pub linebreak: String,
    pub runin: usize,
    pub runout: usize,
    pub pagebreak: bool,
    pub border: Option<String>,
    pub border_style: String,
    pub inset: Option<String>,
    pub paint_margin: bool,
    pub label: Vec<(String, String)>,
    pub page_label: Vec<(String, String)>,
    pub mark: Vec<(String, String)>,
    /// 2 is the default, which -D makes 0
    pub white_space: u8,
    pub isolation: u8,
    /// --pages: a file of each part which form feeds divide
    pub pages: bool,
    /// --intact: the lines joined by US and GS are kept as they are
    pub intact: bool,
    pub fillup: Option<String>,
    pub fillup_str: String,
    pub ambiguous: String,
    pub discard_el: bool,
    pub padchar: String,
    pub colormap: Vec<String>,
    /// The highlighter, `""` for the default one
    pub highlight: Option<String>,
    /// The size of the terminal
    pub term: (usize, usize),
    /// -t and its options
    pub table: bool,
    pub table_columns_limit: i64,
    pub table_right: String,
    pub table_center: String,
    pub item_format: String,
    pub table_wrap_mark: String,
    pub table_cell_mark: String,
    pub table_head: usize,
    pub table_group: bool,
    pub table_remove: String,
    pub table_tight: bool,
    pub padding: bool,
    pub separator: String,
    pub regex_sep: bool,
    pub output_separator: String,
    pub ignore_space: bool,
}

impl ColumnOpts {
    fn new(term: (usize, usize)) -> ColumnOpts {
        ColumnOpts {
            debug: false,
            width: None,
            document: false,
            parallel: None,
            filename: false,
            filename_format: ": %s".into(),
            ignore_empty: false,
            page: None,
            pane: None,
            pane_width: None,
            widen: None,
            height: 0,
            column_unit: 8,
            margin: 1,
            tabstop: 8,
            tabhead: None,
            tabspace: None,
            tabstyle: None,
            linestyle: String::new(),
            boundary: String::new(),
            linebreak: String::new(),
            runin: 2,
            runout: 2,
            pagebreak: true,
            border: None,
            border_style: "box".into(),
            inset: None,
            paint_margin: false,
            label: vec![],
            page_label: vec![],
            mark: vec![],
            white_space: 2,
            isolation: 2,
            pages: false,
            intact: false,
            fillup: None,
            fillup_str: String::new(),
            ambiguous: "narrow".into(),
            discard_el: true,
            padchar: " ".into(),
            colormap: vec![],
            highlight: None,
            term,
            table: false,
            table_columns_limit: -1,
            table_right: String::new(),
            table_center: String::new(),
            item_format: String::new(),
            table_wrap_mark: String::new(),
            table_cell_mark: String::new(),
            table_head: 0,
            table_group: false,
            table_remove: String::new(),
            table_tight: true,
            padding: false,
            separator: " ".into(),
            regex_sep: false,
            output_separator: "  ".into(),
            ignore_space: true,
        }
    }
}

/// What to do
#[derive(Clone, Debug)]
pub enum Action {
    Run(Box<ColumnOpts>),
    Help,
    Version,
    /// `--tabstyle` without a value: the list of the styles
    TabStyles,
}

fn err(message: impl Into<String>) -> CliError {
    CliError::new(message, 2)
}

/// A number, or an RPN expression of the width (the height for
/// `--height`) of the terminal; a fraction is cut
fn number(name: &str, value: &str, term: (usize, usize)) -> Result<usize, CliError> {
    let v = value.strip_prefix('=').unwrap_or(value);
    if v.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(v.parse().unwrap_or(0));
    }
    let init = if name == "height" { term.1 } else { term.0 };
    rpn_calc(init as f64, v, term.0 as f64, term.1 as f64)
        .map(|n| n as usize)
        .ok_or_else(|| err(format!("{v}: invalid {}.", name.replace('_', "-"))))
}

fn one_of(name: &str, value: &str, values: &[&str]) -> Result<String, CliError> {
    if values.contains(&value) {
        Ok(value.to_string())
    } else {
        Err(err(format!("Value \"{value}\" invalid for option {name}")))
    }
}

fn int(v: &str) -> usize {
    v.parse::<i64>().map_or(0, |n| n.max(0) as usize)
}

/// Read the options of ansicolumn.  The rest of the arguments are the
/// files.  `term` is the size of the terminal, for the RPN.
pub fn parse_column_opts(
    argv: Vec<String>,
    term: (usize, usize),
) -> Result<(Action, Vec<String>), CliError> {
    let mut o = ColumnOpts::new(term);
    let mut files = vec![];
    for item in parse(SPECS, &argv, true)? {
        let (name, value, negated) = match item {
            Item::Arg(a) => {
                files.push(a);
                continue;
            }
            Item::Opt {
                name,
                value,
                negated,
            } => (name, value, negated),
        };
        if !supported(name) {
            return Err(err(format!("--{}: not supported", name.replace('_', "-"))));
        }
        let on = !negated;
        let v = value.clone().unwrap_or_default();
        let pair = || match v.split_once('=') {
            Some((k, x)) => (k.to_string(), x.to_string()),
            None => (v.clone(), "1".to_string()),
        };
        match name {
            "debug" => o.debug = true,
            "help" => return Ok((Action::Help, files)),
            "version" => return Ok((Action::Version, files)),
            "width" => o.width = Some(number(name, &v, term)?),
            "document" => o.document = on,
            "parallel" => o.parallel = Some(on),
            "filename" => o.filename = on,
            "filename_format" => o.filename_format = v,
            "ignore_empty" => o.ignore_empty = on,
            "page" => o.page = Some(int(&v)),
            "no_page" => o.page = None,
            "pane" => o.pane = Some(number(name, &v, term)?).filter(|&n| n > 0),
            "pane_width" => o.pane_width = Some(number(name, &v, term)?).filter(|&n| n > 0),
            "widen" => o.widen = Some(on),
            "height" => o.height = number(name, &v, term)?,
            "column_unit" => o.column_unit = int(&v).max(1),
            "margin" => o.margin = int(&v),
            "tabstop" => o.tabstop = int(&v).max(1),
            "tabhead" => o.tabhead = Some(v),
            "tabspace" => o.tabspace = Some(v),
            "tabstyle" if v.is_empty() => return Ok((Action::TabStyles, files)),
            "tabstyle" => o.tabstyle = Some(v),
            "linestyle" => {
                o.linestyle = one_of(name, &v, &["none", "wordwrap", "wrap", "truncate"])?
            }
            "boundary" => o.boundary = one_of(name, &v, &["none", "word", "space"])?,
            "linebreak" => o.linebreak = v,
            "runin" => o.runin = int(&v),
            "runout" => o.runout = int(&v),
            "runlen" => (o.runin, o.runout) = (int(&v), int(&v)),
            "pagebreak" => o.pagebreak = on,
            "border" => o.border = Some(v),
            "B" => o.border = Some(String::new()),
            "no_border" => o.border = Some("none".into()),
            "border_style" => o.border_style = v,
            "inset" => o.inset = Some(v),
            "paint_margin" => o.paint_margin = true,
            "label" => o.label.push(pair()),
            "page_label" => o.page_label.push(pair()),
            "mark" => o.mark.push(pair()),
            "white_space" => o.white_space = on as u8,
            "isolation" => o.isolation = on as u8,
            "pages" => o.pages = on,
            "intact" => o.intact = on,
            "fillup" => o.fillup = Some(one_of(name, &v, &["pane", "page", "none", ""])?),
            "F" => o.fillup = Some(String::new()),
            "fillup_str" => o.fillup_str = v,
            "ambiguous" => o.ambiguous = one_of(name, &v, &["wide", "narrow"])?,
            "discard_el" => o.discard_el = on,
            "padchar" => o.padchar = v,
            "colormap" => o.colormap.push(v),
            "highlight" => {
                // a file after the option is not its value
                if !v.is_empty() && !is_highlighter(&v) && std::path::Path::new(&v).exists() {
                    files.push(v);
                    o.highlight = Some(String::new());
                } else {
                    o.highlight = Some(v);
                }
            }
            "no_highlight" | "no_hi" => o.highlight = None,
            "table" => o.table = true,
            "table_columns_limit" => o.table_columns_limit = v.parse().unwrap_or(-1),
            "table_right" => o.table_right = v,
            "table_center" => o.table_center = v,
            "item_format" => o.item_format = v,
            "table_wrap_mark" => o.table_wrap_mark = v,
            "table_cell_mark" => o.table_cell_mark = v,
            "table_head" => o.table_head = int(&v),
            "table_group" => o.table_group = on,
            "table_remove" => o.table_remove = v,
            "table_tight" => o.table_tight = on,
            "padding" => o.padding = on,
            "separator" => o.separator = v,
            "regex_sep" => o.regex_sep = true,
            "output_separator" => o.output_separator = v,
            _ => unreachable!("{name}"),
        }
    }
    Ok((Action::Run(Box::new(o)), files))
}

/// A character, or its code point as U+XXXX
pub fn character(s: &str) -> Option<char> {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => char::from_u32(u32::from_str_radix(s.strip_prefix("U+")?, 16).ok()?),
    }
}

/// Whether the glob (`*` and `?`) matches the name
fn glob(pattern: &str, name: &str) -> bool {
    fn m(p: &[u8], n: &[u8]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some(b'*'), _) => m(&p[1..], n) || (!n.is_empty() && m(p, &n[1..])),
            (Some(b'?'), Some(_)) => m(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a == b => m(&p[1..], &n[1..]),
            _ => false,
        }
    }
    m(pattern.as_bytes(), name.as_bytes())
}

/// The items of a colormap parameter: commas divide them but in
/// parentheses
fn items(param: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut depth = 0;
    for c in param.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ',' | ' ' | '\t' if depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

const COLOR_LABELS: [&str; 3] = ["BORDER", "BORDER_LABEL", "TEXT"];

/// The specs of the colors of `--colormap`, as Getopt::EX::LabeledParam
/// reads them: `LABEL=SPEC`, `LABEL=+SPEC` to add, `LABEL=-CHARS` to
/// remove, with wildcards in the labels
fn colormap(params: &[String]) -> [String; 3] {
    let mut map: [String; 3] = Default::default();
    for item in params.iter().flat_map(|p| items(p)) {
        let mut labels = vec![];
        let mut rest = item.as_str();
        while let Some(eq) = rest.find('=') {
            let l = &rest[..eq];
            if l.is_empty()
                || !l
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_*?".contains(&b))
            {
                break;
            }
            labels.push(l);
            rest = &rest[eq + 1..];
        }
        for l in labels {
            for (i, name) in COLOR_LABELS.iter().enumerate() {
                if !glob(l, name) {
                    continue;
                }
                if let Some(add) = rest.strip_prefix('+') {
                    map[i].push_str(add.trim_start_matches('+'));
                } else if let Some(del) = rest.strip_prefix('-') {
                    let del = del.trim_start_matches('-');
                    map[i].retain(|c| !del.contains(c));
                } else {
                    map[i] = rest.to_string();
                }
            }
        }
    }
    map
}

fn column_error(e: ColumnError) -> CliError {
    CliError::new(e.to_string(), 255)
}

impl ColumnOpts {
    /// The settings, as setup_options of ansicolumn makes them.  `files`
    /// is the number of the files: more than one are side by side.
    pub fn settings(&self, files: usize, color: &Config) -> Result<Settings, CliError> {
        let mut s = Settings::default();
        let parallel = self.parallel.unwrap_or(files > 1);
        let mut linestyle = self.linestyle.clone();
        let mut widen = self.widen;
        let mut border = self.border.clone();
        let mut border_on = false;
        let mut style = self.border_style.clone();
        let mut fillup = self.fillup.clone();
        let mut boundary = self.boundary.clone();
        let mut linebreak = self.linebreak.clone();
        let mut height = self.height;
        let (mut white_space, mut isolation) = (self.white_space, self.isolation);
        if parallel {
            if linestyle.is_empty() {
                linestyle = "wrap".into();
            }
            widen.get_or_insert(true);
            border.get_or_insert_with(String::new);
        }
        if let Some(b) = &border {
            if !b.is_empty() {
                style = b.clone();
            }
            border_on = true;
            fillup.get_or_insert_with(|| "pane".into());
        }
        if linestyle == "wordwrap" {
            linestyle = "wrap".into();
            boundary = "word".into();
        }
        if let Some(p) = self.page {
            if self.pane.is_some() && self.pane_width.is_none() {
                widen = Some(true);
            }
            if height == 0 {
                height = if p > 0 {
                    p
                } else {
                    self.term.1.saturating_sub(1)
                };
            }
            if linestyle.is_empty() {
                linestyle = "wrap".into();
            }
            border_on = true;
            fillup.get_or_insert_with(|| "pane".into());
        }
        if self.document {
            widen = Some(true);
            if linebreak.is_empty() {
                linebreak = "all".into();
            }
            if linestyle.is_empty() {
                linestyle = "wrap".into();
            }
            if boundary.is_empty() {
                boundary = "word".into();
            }
            if white_space > 1 {
                white_space = 0;
            }
            if isolation > 1 {
                isolation = 0;
            }
        }
        let [c_border, c_label, c_text] = colormap(&self.colormap);
        let paint = |spec: &str| -> Result<Option<Painter>, CliError> {
            if spec.is_empty() {
                return Ok(None);
            }
            Painter::new(spec, color)
                .map(Some)
                .map_err(|e| err(format!("{spec}: {e}")))
        };
        s.colors.border = paint(&c_border)?;
        s.colors.border_label = paint(&c_label)?;
        s.colors.text = paint(&c_text)?;
        let inset = match &self.inset {
            None => None,
            Some(i) => {
                let bad = || column_error(ColumnError::BadInset(i.clone()));
                let num = |x: &str| {
                    (!x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
                        .then(|| x.parse::<u16>().ok())
                        .flatten()
                        .map(usize::from)
                };
                // LEFT[,RIGHT[,TOP[,BOTTOM]]]; the lines are none when left out
                let n: Vec<usize> = i
                    .split(',')
                    .map(|x| num(x).ok_or_else(bad))
                    .collect::<Result<_, _>>()?;
                if n.len() > 4 {
                    return Err(bad());
                }
                let at = |i: usize| n.get(i).copied();
                let right = at(1).unwrap_or(n[0]);
                Some((n[0], right, at(2).unwrap_or(0), at(3).unwrap_or(0)))
            }
        };
        if border_on {
            let b = Border::parse(&style).map_err(column_error)?;
            s.paint_margin = self.paint_margin;
            s.border = Some(match inset {
                Some((l, r, top, bottom)) => {
                    s.blank = (top, bottom);
                    b.with_inset(l, r)
                }
                None => b,
            });
        }
        s.width = self.width.filter(|&w| w > 0).unwrap_or(self.term.0);
        s.panes = self.pane;
        s.pane_width = self.pane_width;
        s.widen = widen.unwrap_or(false);
        s.height = height;
        s.fillup = match fillup.as_deref() {
            None | Some("none") | Some("no") => Fillup::None,
            Some("page") => Fillup::Page,
            Some(_) => Fillup::Pane,
        };
        s.fillup_str = self.fillup_str.clone();
        s.linestyle = match linestyle.as_str() {
            "wrap" => LineStyle::Wrap,
            "truncate" => LineStyle::Truncate,
            _ => LineStyle::None,
        };
        let f = &mut s.fold;
        f.boundary = match boundary.as_str() {
            "word" => Boundary::Word,
            "space" => Boundary::Space,
            _ => Boundary::None,
        };
        f.linebreak = match linebreak.as_str() {
            "all" => Linebreak {
                runin: true,
                runout: true,
            },
            "runin" => Linebreak {
                runin: true,
                runout: false,
            },
            "runout" => Linebreak {
                runin: false,
                runout: true,
            },
            _ => Linebreak::default(),
        };
        f.runin = self.runin;
        f.runout = self.runout;
        f.ambiguous = if self.ambiguous == "wide" {
            Ambiguous::Wide
        } else {
            Ambiguous::Narrow
        };
        f.padchar = self.padchar.chars().next().unwrap_or(' ');
        f.tabstop = self.tabstop;
        if let Some(t) = &self.tabstyle {
            *f = f.clone().tabstyle(t).map_err(|e| err(e.to_string()))?;
        }
        for (v, slot) in [
            (&self.tabhead, &mut f.tabhead),
            (&self.tabspace, &mut f.tabspace),
        ] {
            if let Some(v) = v {
                *slot = character(v).ok_or_else(|| err(format!("{v}: invalid name")))?;
            }
        }
        f.discard.el = self.discard_el;
        s.column_unit = self.column_unit;
        s.margin = self.margin;
        s.pagebreak = self.pagebreak;
        s.ignore_empty = self.ignore_empty;
        s.white_space = white_space != 0;
        s.isolation = isolation != 0;
        s.intact = self.intact;
        s.parallel = parallel;
        s.parallel_pages = parallel && self.page.is_some();
        s.filename = self.filename;
        s.filename_format = self.filename_format.clone();
        s.labels = Labels::parse(&self.label);
        s.page_labels = Labels::parse(&self.page_label);
        let mut marks = Marks::default();
        for (k, v) in &self.mark {
            marks.set(k, v).map_err(column_error)?;
        }
        s.marks = marks;
        Ok(s)
    }
}

/// The list of the tab styles, as `--tabstyle` without a value prints it
pub fn tabstyle_list() -> String {
    let max = TABSTYLES.iter().map(|s| s.len()).max().unwrap_or(0);
    let mut out = String::new();
    for name in TABSTYLES {
        if let Ok(o) = ansitext::FoldOptions::new(ansitext::Width::Unlimited).tabstyle(name) {
            let space: String = std::iter::repeat_n(o.tabspace, 7).collect();
            out.push_str(&format!("{name:>max$} {}{space}\n", o.tabhead));
        }
    }
    out
}
