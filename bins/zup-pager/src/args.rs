//! The options of nup, as script/nup has them.

use ansitext_color::Rgb;
use ansitext_markdown::{Level, Mode};
use ansitext_tools::CliError;
use getopt_ex::getopt::{Item, Kind, Spec, parse};

const fn spec(name: &'static str, aliases: &'static [&'static str], kind: Kind) -> Spec {
    Spec {
        name,
        aliases,
        kind,
    }
}

const SPECS: &[Spec] = &[
    spec("help", &["h"], Kind::Flag),
    spec("version", &[], Kind::Flag),
    spec("debug", &["d"], Kind::Incr),
    spec("dryrun", &["n"], Kind::Flag),
    spec("alias", &[], Kind::Hash),
    spec("highlight", &["hi"], Kind::Attached),
    spec("no_highlight", &["no-hi"], Kind::Flag),
    spec("pager", &[], Kind::Required),
    spec("no_pager", &[], Kind::Flag),
    spec("output", &["o"], Kind::Required),
    spec("parallel", &["V"], Kind::Negatable),
    spec("document", &["D"], Kind::Negatable),
    spec("paginate", &[], Kind::Negatable),
    spec("partial", &[], Kind::Negatable),
    spec("F", &[], Kind::Flag),
    spec("auto_paginate", &["A"], Kind::Negatable),
    spec("lateral", &["L"], Kind::Negatable),
    spec("filename", &["H"], Kind::Attached),
    spec("no_filename", &[], Kind::Flag),
    spec("grid", &["G"], Kind::Required),
    spec("pane", &["C"], Kind::Required),
    spec("row", &["R"], Kind::Required),
    spec("page", &["P"], Kind::Required),
    spec("pane_width", &["S"], Kind::RequiredInt),
    spec("width", &["w"], Kind::Required),
    spec("border_style", &["bs"], Kind::Required),
    spec("line_style", &["ls"], Kind::Required),
    spec("runin", &[], Kind::Required),
    spec("runout", &[], Kind::Required),
    spec("runlen", &[], Kind::Required),
    spec("boundary", &[], Kind::Required),
    spec("colormap", &["cm"], Kind::Required),
    spec("page_number", &[], Kind::Negatable),
    spec("folio", &[], Kind::Attached),
    spec("no_folio", &[], Kind::Flag),
    spec("white_board", &[], Kind::Flag),
    spec("black_board", &[], Kind::Flag),
    spec("green_board", &[], Kind::Flag),
    spec("slate_board", &[], Kind::Flag),
    spec("1", &[], Kind::Flag),
    spec("2", &[], Kind::Flag),
    spec("3", &[], Kind::Flag),
    spec("4", &[], Kind::Flag),
    spec("5", &[], Kind::Flag),
    spec("6", &[], Kind::Flag),
    spec("7", &[], Kind::Flag),
    spec("8", &[], Kind::Flag),
    spec("9", &[], Kind::Flag),
    // Markdown
    spec("markdown", &[], Kind::Negatable),
    spec("level", &[], Kind::Required),
    spec("style", &["s"], Kind::Required),
    spec("filter", &["f"], Kind::Flag),
    spec("plain", &["p"], Kind::Flag),
    spec("mode", &["m"], Kind::Required),
    spec("fold", &[], Kind::Negatable),
    spec("refill", &[], Kind::Attached),
    spec("no_refill", &[], Kind::Flag),
    spec("r", &[], Kind::Flag),
    spec("table", &[], Kind::Negatable),
    spec("trim", &[], Kind::Negatable),
    spec("rule", &[], Kind::Negatable),
    spec("table_style", &["ts"], Kind::Required),
    spec("keep", &[], Kind::Hash),
    spec("fold_width", &[], Kind::RequiredInt),
    spec("base_color", &["B"], Kind::Required),
    // only --hm=VALUE takes a value: a file may follow --hm
    spec("heading_markup", &["hm"], Kind::Attached),
    spec("show", &[], Kind::List),
    // the options of mdee not supported
    spec("theme", &["t"], Kind::Required),
    spec("config", &[], Kind::Hash),
    spec("adjust", &[], Kind::Hash),
    spec("cat_v", &[], Kind::Flag),
    spec("trace", &["x"], Kind::Negatable),
    spec("expand", &[], Kind::Negatable),
    spec("image", &[], Kind::Attached),
    spec("no_image", &[], Kind::Flag),
    spec("image_inline", &[], Kind::Required),
    spec("bundle", &[], Kind::Flag),
    spec("upgrade", &[], Kind::Attached),
    spec("docker", &[], Kind::Flag),
    spec("docker_image", &[], Kind::Required),
    spec("nup", &[], Kind::Negatable),
    // not supported
    spec("exec", &["e"], Kind::Flag),
    spec("textconv", &[], Kind::Attached),
    spec("device", &["T"], Kind::Required),
    spec("pdf_opts", &[], Kind::Required),
    spec("geometry", &[], Kind::Flag),
];

/// How the text is shown (mdee's --style)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// In panes, paged (the default)
    Nup,
    /// Folded to the width, to the pager
    Pager,
    /// Folded to the width, to the output
    Cat,
    /// Not folded nor refilled, to the output
    Filter,
    /// Not folded, refilled nor the tables formatted, to the output
    Raw,
}

/// The name of a file on the border (--filename)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileName {
    /// Without the directories
    Base,
    /// As it is given
    Path,
}

/// The options of mdee, as they are given
#[derive(Clone, Debug, Default)]
pub struct MdOpts {
    pub fold: Option<bool>,
    /// `--refill=MODE` (`""` for `--refill`), `--no-refill` is `none`
    pub refill: Option<String>,
    /// `-r`: the default of --refill reversed
    pub reverse_refill: bool,
    pub table: Option<bool>,
    pub trim: Option<bool>,
    pub rule: Option<bool>,
    pub table_style: Option<String>,
    /// `--keep TYPE=WHAT[,...]`, in order
    pub keep: Vec<(String, String)>,
    pub fold_width: Option<usize>,
    pub runin: Option<String>,
    pub runout: Option<String>,
    pub boundary: Option<String>,
    pub base_color: Option<String>,
    /// `--cm` of the labels of Markdown (lower case), in order
    pub colormap: Vec<String>,
    pub heading_markup: Option<String>,
    /// `--show LABEL[=VALUE]`, in order
    pub show: Vec<String>,
}

/// The values of the options
#[derive(Clone, Debug)]
pub struct ZupOpts {
    /// Markdown or not, by `--[no-]markdown`; by the name of a file
    /// without them
    pub markdown: Option<bool>,
    /// The stage of formatting of Markdown, by `--level`
    pub level: Option<Level>,
    pub style: Style,
    pub mode: Option<Mode>,
    /// The options of mdee for the Markdown
    pub md: MdOpts,
    /// `-e`: the first of the files is a command to run, and the others
    /// are its arguments
    pub exec: bool,
    /// The color of the lines of the standard error of `-e`, by
    /// `--cm STDERR=COLOR`
    pub stderr_color: String,
    pub debug: usize,
    pub dryrun: bool,
    /// The highlighter, `NAME[:STYLE]`; empty for the one inside, with
    /// skylighting for the languages which it does not know
    pub highlight: Option<String>,
    /// The pager of `--pager`
    pub pager: Option<String>,
    pub no_pager: bool,
    pub output: Option<String>,
    /// Tell the size of the terminal and the panes, and end
    pub geometry: bool,
    /// -V: each file in a column, the next one on the right
    pub parallel: bool,
    /// The pages; when it is not given, only without -V
    pub paginate: Option<bool>,
    /// The page not full shown when the input stops (with the input
    /// shown as it comes)
    pub partial: bool,
    pub auto_paginate: bool,
    /// -L: each file in a row, the next one below
    pub lateral: Option<bool>,
    pub grid: Option<String>,
    pub pane: Option<String>,
    pub row: Option<String>,
    pub pane_width: usize,
    /// The width of the layout, when it is a number
    pub width: Option<usize>,
    pub border_style: Option<String>,
    pub folio: Option<Folio>,
    pub page_number: bool,
    /// The names of the files, when there are more than one
    pub filename: Option<FileName>,
    /// --image: the types of the images shown below the lines which are
    /// images, or none
    pub image: Option<Vec<ansitext_image::Kind>>,
    /// --image-inline: how the images are put in the text, or as the
    /// terminal tells
    pub image_inline: Option<ansitext_image::Form>,
    /// --page (-P) given, which makes the panes lower than the screen
    pub page: bool,
    /// The options for ansicolumn, in the order they are given
    pub pass: Vec<String>,
    /// The options of `--ac ... --`
    pub column_args: Vec<String>,
    pub files: Vec<String>,
}

impl Default for ZupOpts {
    fn default() -> ZupOpts {
        ZupOpts {
            markdown: None,
            level: None,
            style: Style::Nup,
            mode: None,
            md: MdOpts::default(),
            exec: false,
            stderr_color: "R".into(),
            debug: 0,
            dryrun: false,
            highlight: Some(String::new()),
            pager: None,
            no_pager: false,
            output: None,
            parallel: false,
            paginate: None,
            partial: true,
            auto_paginate: true,
            lateral: None,
            grid: None,
            pane: None,
            row: None,
            pane_width: 85,
            width: None,
            border_style: None,
            folio: None,
            page_number: true,
            geometry: false,
            filename: Some(FileName::Base),
            // all the images are shown by default, as mdee does
            image: Some(vec![
                ansitext_image::Kind::Png,
                ansitext_image::Kind::Jpeg,
                ansitext_image::Kind::Gif,
            ]),
            image_inline: None,
            page: false,
            pass: vec![],
            column_args: vec![],
            files: vec![],
        }
    }
}

pub enum Action {
    Run(Box<ZupOpts>),
    Help,
    Version,
}

fn invalid(message: String) -> CliError {
    CliError::new(message, 2)
}

/// The types of --image: those given, separated by commas, or all with
/// no value
fn image_types(v: &str) -> Result<Vec<ansitext_image::Kind>, CliError> {
    use ansitext_image::Kind;
    if v.is_empty() {
        return Ok(vec![Kind::Png, Kind::Jpeg, Kind::Gif]);
    }
    v.split(',')
        .map(|t| match Kind::from_name(t) {
            Some(k) => Ok(k),
            None if t == "mermaid" => Err(not_supported("--image=mermaid")),
            None => Err(invalid(format!(
                "--image: unknown type: {t} (png, jpeg, gif or mermaid)"
            ))),
        })
        .collect()
}

fn not_supported(what: &str) -> CliError {
    CliError::new(format!("{what}: not supported"), 2)
}

/// Take the options of `--ac ... --` (`--column-opts`), and the one of
/// `--ac=OPTION`, out of the arguments, before the `--` which ends the
/// options
fn column_opts(argv: Vec<String>) -> (Vec<String>, Vec<String>) {
    let (mut rest, mut column) = (vec![], vec![]);
    let mut it = argv.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--" => {
                rest.push(a);
                rest.extend(it.by_ref());
            }
            "--ac" | "--column-opts" => {
                for b in it.by_ref() {
                    if b == "--" {
                        break;
                    }
                    column.push(b);
                }
            }
            _ => match a.split_once('=') {
                Some(("--ac" | "--column-opts", one)) => column.push(one.to_string()),
                _ => rest.push(a),
            },
        }
    }
    (rest, column)
}

/// The arguments divided at the command of `-e`: the options of zup
/// up to `-e` (or all the arguments), and the command with its
/// arguments, which are given to it as they are
pub fn split_exec(mut argv: Vec<String>) -> (Vec<String>, Vec<String>) {
    let mut column = false;
    for (i, a) in argv.iter().enumerate() {
        match a.as_str() {
            // those of --ac, up to their "--"
            "--" if column => column = false,
            _ if column => {}
            "--ac" | "--column-opts" => column = true,
            "--" => break,
            "-e" | "--exec" => {
                let command = argv.split_off(i + 1);
                return (argv, command);
            }
            _ => {}
        }
    }
    (argv, vec![])
}

/// --folio: the text on folios of a color
#[derive(Clone, Debug)]
pub struct Folio {
    /// The background
    color: String,
    rgb: Rgb,
    light: bool,
}

impl Folio {
    /// The folio of a color: light or dark, one of the boards, the name
    /// of a color, or a color as in --cm
    fn new(color: &str) -> Result<Folio, CliError> {
        let named = format!("<{color}>");
        let bg = match color {
            "" | "light" | "white" => "L24",
            "dark" | "black" => "L05",
            "green" => "(30,77,43)",
            "slate" => "<dark_slategray>",
            _ if ansitext_color::color_object(&named).is_ok() => &named,
            _ => color,
        };
        // L00 to L25: the grays from black to white
        let gray = bg
            .strip_prefix('L')
            .filter(|n| n.len() == 2)
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|&n| n <= 25);
        let rgb = match gray {
            Some(0) => Rgb(0, 0, 0),
            Some(25) => Rgb(255, 255, 255),
            Some(n) => Rgb(n * 10 - 2, n * 10 - 2, n * 10 - 2),
            None => ansitext_color::color_object(bg)
                .map_err(|_| invalid(format!("--folio: no such color '{color}'")))?,
        };
        Ok(Folio {
            color: bg.into(),
            rgb,
            light: ansitext_color::luminance(rgb) >= 50.0,
        })
    }

    /// The color of the folio, nearer to that of the text by the percent
    fn shade(&self, percent: u32) -> String {
        let to = if self.light { 0 } else { 255 };
        let mix = |c: u8| (c as u32 * (100 - percent) + to * percent + 50) / 100;
        let Rgb(r, g, b) = self.rgb;
        format!("({},{},{})", mix(r), mix(g), mix(b))
    }

    /// The colors of the code in Markdown, which are seen on the folio
    pub fn code_colors(&self) -> Vec<(&'static str, String)> {
        let inline = self.shade(10);
        let mut colors = vec![
            ("code_mark", self.shade(35)),
            ("code_tick", format!("{}/{inline}", self.shade(45))),
            ("code_block", format!("/{};E", self.shade(5))),
            (
                "code_inline",
                format!("{}/{inline}", if self.light { "L00" } else { "L25" }),
            ),
        ];
        // that of the light mode is seen on a light one
        if !self.light {
            colors.push(("code_info", self.shade(50)));
        }
        colors
    }

    /// TEXT of --cm
    fn text(&self) -> String {
        let fg = if self.light { "000" } else { "555" };
        format!("{fg}/{}", self.color)
    }

    /// What the other colors are chosen for, as TERM_BGCOLOR
    pub fn background(&self) -> &'static str {
        if self.light { "#ffffff" } else { "#000000" }
    }
}

/// A wide frame, blank, and without the bottom
const FOLIO_BORDER: &str = "very-fat-frame:-lcrtb:lcrt";

/// Read the arguments of nup: the options can follow the files
///
/// `term_bgcolor` is the background of the terminal, for --folio
pub fn parse_zup(argv: Vec<String>, term_bgcolor: Option<&str>) -> Result<Action, CliError> {
    let (argv, column_args) = column_opts(argv);
    let mut o = ZupOpts {
        column_args,
        ..ZupOpts::default()
    };
    // --folio without a color
    let mut opposite = false;
    // with -e, the options end at the command, whose arguments follow
    let items = match parse(SPECS, &argv, false) {
        Ok(items)
            if items
                .iter()
                .any(|i| matches!(i, Item::Opt { name: "exec", .. })) =>
        {
            items
        }
        _ => parse(SPECS, &argv, true)?,
    };
    for item in items {
        let (name, value, negated) = match item {
            Item::Arg(a) => {
                o.files.push(a);
                continue;
            }
            Item::Opt {
                name,
                value,
                negated,
            } => (name, value, negated),
        };
        let on = !negated;
        let v = value.unwrap_or_default();
        let mut pass = |words: Vec<String>| o.pass.extend(words);
        match name {
            "help" => return Ok(Action::Help),
            "version" => return Ok(Action::Version),
            "debug" => o.debug += 1,
            "dryrun" => o.dryrun = true,
            "alias" => {}
            "folio" => {
                opposite = v.is_empty();
                o.folio = Some(Folio::new(&v)?);
            }
            "no_folio" => o.folio = None,
            "highlight" => o.highlight = Some(v),
            "no_highlight" => o.highlight = None,
            // the last one of the two wins
            "pager" => {
                o.pager = Some(v);
                o.no_pager = false;
            }
            "no_pager" => o.no_pager = true,
            "output" if v.to_lowercase().ends_with(".pdf") => {
                return Err(not_supported("PDF output"));
            }
            "output" => o.output = Some(v),
            "parallel" => o.parallel = on,
            "paginate" => o.paginate = Some(on),
            "partial" => o.partial = on,
            "F" => o.paginate = Some(false),
            "auto_paginate" => o.auto_paginate = on,
            "lateral" => o.lateral = Some(on),
            "document" => pass(vec![if on { "-D" } else { "--no-document" }.into()]),
            "filename" => {
                o.filename = Some(match v.as_str() {
                    "" | "name" => FileName::Base,
                    "path" => FileName::Path,
                    _ => {
                        return Err(invalid(format!(
                            "--filename: name or path expected, not '{v}'"
                        )));
                    }
                })
            }
            "no_filename" => o.filename = None,
            "grid" => o.grid = Some(v),
            "pane" => o.pane = Some(v),
            "row" => o.row = Some(v),
            "page" => {
                o.page = true;
                pass(vec![format!("--page={v}")])
            }
            "pane_width" => o.pane_width = v.parse().unwrap_or(0),
            // a number is the width of the layout; another is for ansicolumn
            "width" if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
                o.width = v.parse().ok()
            }
            "width" => pass(vec!["-w".into(), v]),
            "border_style" => o.border_style = Some(v),
            "line_style" => pass(vec![format!("--linestyle={v}")]),
            "runin" | "runout" | "runlen" | "boundary" => {
                pass(vec![format!("--{name}={v}")]);
                match name {
                    "runin" => o.md.runin = Some(v),
                    "runout" => o.md.runout = Some(v),
                    "runlen" => {
                        o.md.runin = Some(v.clone());
                        o.md.runout = Some(v);
                    }
                    _ => o.md.boundary = Some(v),
                }
            }
            // the labels of Markdown are in lower case, those of the
            // panes (TEXT, BORDER) in upper case
            "colormap" if v.starts_with(|c: char| c.is_ascii_lowercase()) => o.md.colormap.push(v),
            // that of the standard error of -e is of zup
            "colormap" if v.starts_with("STDERR=") => {
                o.stderr_color = v["STDERR=".len()..].to_string()
            }
            "colormap" => pass(vec![format!("--cm={v}")]),
            "fold" => o.md.fold = Some(on),
            "refill" => o.md.refill = Some(v),
            "no_refill" => o.md.refill = Some("none".into()),
            "r" => o.md.reverse_refill = true,
            "table" => o.md.table = Some(on),
            "trim" => o.md.trim = Some(on),
            "rule" => o.md.rule = Some(on),
            "table_style" => o.md.table_style = Some(v),
            "keep" => {
                for one in v.split(',') {
                    let (k, w) = one.split_once('=').unwrap_or((one, ""));
                    o.md.keep.push((k.to_string(), w.to_string()));
                }
            }
            "fold_width" => o.md.fold_width = v.parse().ok(),
            "base_color" => o.md.base_color = Some(v),
            "heading_markup" => o.md.heading_markup = Some(v),
            "show" => o.md.show.push(v),
            "image" => o.image = Some(image_types(&v)?),
            "no_image" => o.image = None,
            // the images are put in the text by their data or the paths
            // of their files
            "image_inline" => match v.as_str() {
                "data" => o.image_inline = Some(ansitext_image::Form::Data),
                "file" => o.image_inline = Some(ansitext_image::Form::File),
                "rows" | "none" => {
                    return Err(not_supported(&format!("--image-inline={v}")));
                }
                _ => {
                    return Err(invalid(format!(
                        "--image-inline: file, data, rows or none, not '{v}'"
                    )));
                }
            },
            "theme" | "config" | "adjust" | "cat_v" | "trace" | "expand" | "bundle" | "upgrade"
            | "docker" | "docker_image" | "nup" => {
                return Err(not_supported(&format!("--{}", name.replace('_', "-"))));
            }
            "page_number" => o.page_number = on,
            "white_board" | "black_board" | "green_board" | "slate_board" => {
                opposite = false;
                o.folio = Some(Folio::new(name.trim_end_matches("_board"))?)
            }
            n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => o.pane = Some(n.into()),
            "markdown" => o.markdown = Some(on),
            "level" => {
                o.level = Some(match v.as_str() {
                    "0" => Level::Source,
                    "1" => Level::Color,
                    "2" => Level::Format,
                    _ => return Err(invalid(format!("--level: 0, 1 or 2 expected, not '{v}'"))),
                })
            }
            "style" => {
                o.style = match v.as_str() {
                    "nup" => Style::Nup,
                    "pager" => Style::Pager,
                    "cat" => Style::Cat,
                    "filter" => Style::Filter,
                    "raw" => Style::Raw,
                    _ => {
                        return Err(invalid(format!(
                            "--style: nup, pager, cat, filter or raw expected, not '{v}'"
                        )));
                    }
                }
            }
            "filter" => o.style = Style::Filter,
            "plain" => o.style = Style::Pager,
            "mode" => {
                o.mode = Some(match v.as_str() {
                    "light" => Mode::Light,
                    "dark" => Mode::Dark,
                    _ => {
                        return Err(invalid(format!(
                            "--mode: light or dark expected, not '{v}'"
                        )));
                    }
                })
            }
            "exec" => o.exec = true,
            "textconv" => return Err(not_supported("--textconv")),
            "device" => return Err(not_supported("--device")),
            "pdf_opts" => return Err(not_supported("--pdf-opts")),
            "geometry" => o.geometry = true,
            _ => unreachable!("{name}"),
        }
    }
    // the opposite of the terminal; light when that is not known
    if opposite && o.folio.is_some() {
        let light = match o.mode {
            Some(mode) => mode == Mode::Light,
            None => term_bgcolor
                .and_then(|bg| ansitext_color::color_object(bg).ok())
                .is_some_and(|rgb| ansitext_color::luminance(rgb) >= 50.0),
        };
        o.folio = Some(Folio::new(if light { "dark" } else { "light" })?);
    }
    // before the options given, which win
    let mut first = vec!["--paint-margin".to_string()];
    if let Some(folio) = &o.folio {
        o.border_style.get_or_insert_with(|| FOLIO_BORDER.into());
        first.push(format!("--cm=TEXT={}", folio.text()));
        first.push("--inset=2,2,1,1".into());
    }
    o.pass.splice(0..0, first);
    Ok(Action::Run(Box::new(o)))
}
