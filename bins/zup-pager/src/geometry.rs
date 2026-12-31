//! The layout of the panes and the pager, as script/nup and the
//! finalize of App::optex::up decide them for a terminal.

use crate::args::{FileName, ZupOpts};
use ansitext_color::Config;
use ansitext_column::Place;
use ansitext_tools::column_opts::{Action, parse_column_opts};
use ansitext_tools::term::Source;
use ansitext_tools::{CliError, default_rc};
use getopt_ex::rc::Rc;

/// The panes of the width of a page in one row, with `-L`
const LATERAL_PANES: usize = 10000;

/// The keys of less for the pages, as App::optex::up has them
const PAGE_KEYS: &str = concat!(
    "j forw-screen;k back-screen;",
    r"\kd forw-screen;\ku back-screen;",
    "d forw-screen;u back-screen;",
    "^D forw-screen;^U back-screen;",
    r"\r forw-screen;\n forw-screen;",
    "J goto-end;K goto-line",
);

/// The command of the key of a level: "|^" gives the lines from the
/// start to the bottom of the screen to the shell of less, which is
/// made sh; wc counts them into a file, which is named for the level
/// when it is all written, and less is ended.  The keys after a "|" in
/// a noaction are not read, and ";" would end the line of
/// LESSKEY_CONTENT.
macro_rules! level_key {
    ($n:literal) => {
        concat!(
            r"\e",
            $n,
            r#" noaction |\^exec /bin/sh -c 'wc -l >"$ZUP_LEVEL_DIR/n" && mv "$ZUP_LEVEL_DIR/n" "$ZUP_LEVEL_DIR/"#,
            $n,
            r#"" && kill -TERM $PPID'\r"#
        )
    };
}

/// The keys of less for the levels of Markdown: ESC and 0, 1 or 2,
/// which less does not have
pub const LEVEL_KEYS: &str = concat!(level_key!("0"), ";", level_key!("1"), ";", level_key!("2"));

impl Plan {
    /// The lines of the text on the screen of less, in a terminal of the
    /// lines: without that of the prompt, and those the rows leave
    pub fn screen(&self, lines: usize) -> usize {
        lines.saturating_sub(1 + self.rest).max(1)
    }

    /// The variables for less
    pub fn less_env(&self) -> Vec<(&'static str, String)> {
        match self.rest {
            0 => vec![],
            n => vec![("LESS_LINES", format!("-{n}"))],
        }
    }
}

/// What is decided
#[derive(Clone, Debug)]
pub struct Plan {
    /// The options of ansicolumn, before the files
    pub ac_args: Vec<String>,
    /// The pager, or none
    pub pager: Option<String>,
    /// The keys of less, for LESSKEY_CONTENT
    pub lesskey: Option<String>,
    /// Whether the pager is less
    pub less: bool,
    /// Whether the text is in pages of the screen, one under another
    pub paged: bool,
    /// Whether the pages or the files are in one row (-L)
    pub lateral: bool,
    /// The columns of the layout, and the panes on them
    pub width: usize,
    pub cols: usize,
    /// The lines of a pane, when the rows of them are given: a text in
    /// pages is in rows of these lines
    pub height: Option<usize>,
    /// The lines of the screen which the rows of panes leave, by which less
    /// takes the screen as lower (LESS_LINES); 0 when that is given
    pub rest: usize,
    /// The version of less, when it is the pager and it was asked (0:
    /// not known)
    pub less_version: u32,
    /// Whether an image is made to fit the height of a pane: when the
    /// rows or the page make the panes lower than the screen, there is
    /// more than a column, and the files are not side by side (mdee
    /// 1264-1267)
    pub image_pane: bool,
    /// The lines of `-d`
    pub debug: Vec<String>,
    /// Whether the input is shown as it comes
    pub stream: bool,
}

/// The parts of the border: whether there is the line of the top, and
/// the columns of the lines, without the margin
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderSize {
    pub top: bool,
    pub left: usize,
    pub center: usize,
    pub right: usize,
}

/// The border by the options of ansicolumn, or none when they are wrong
/// (which is told later, when they are used)
pub fn ask_border(ac_args: &[String], size: (usize, usize)) -> Option<BorderSize> {
    let args = Rc::parse(default_rc::ANSICOLUMN)
        .expand(ac_args.to_vec())
        .ok()?;
    let (Action::Run(opts), _) = parse_column_opts(args, size).ok()? else {
        return None;
    };
    let s = opts.settings(1, &Config::default()).ok()?;
    let width = |p| s.border.as_ref().map_or(0, |b| b.line_width(p));
    Some(BorderSize {
        top: s.border.as_ref().is_some_and(|b| b.has_line(Place::Top)),
        left: width(Place::Left),
        center: width(Place::Center),
        right: width(Place::Right),
    })
}

fn invalid(message: String) -> CliError {
    CliError::new(message, 2)
}

fn numbers(s: &str, seps: &[char]) -> Option<(usize, Option<usize>)> {
    match s.split_once(seps) {
        Some((c, r)) => Some((c.parse().ok()?, Some(r.parse().ok()?))),
        None => Some((s.parse().ok()?, None)),
    }
}

/// The options of ansicolumn for the files and the labels.  The name of
/// the file is at the left of the top line of the border, and the number
/// of the pane at the right.  For a style without the top line, the
/// number is in the middle of the bottom line, and the names of files
/// side by side are in the header of ansicolumn.
fn labels(
    o: &ZupOpts,
    several: bool,
    side_by_side: bool,
    lateral: bool,
    marked: bool,
    stream: bool,
    top: bool,
) -> Vec<String> {
    let mut args: Vec<String> = vec![];
    if several {
        // ansicolumn puts more than one file side by side by itself
        args.push(if side_by_side { "-V" } else { "--no-parallel" }.into());
    }
    if side_by_side {
        // the header, which ansicolumn shows by default
        let header = o.filename.is_some() && !top;
        args.push(
            if header {
                "--filename"
            } else {
                "--no-filename"
            }
            .into(),
        );
    }
    // the user has a label in the place of the name, which the name would
    // hide

    let user_label = o.column_args.iter().any(|a| {
        a.starts_with("NW=") || a.starts_with("--label=NW=") || a.starts_with("--page-label=NW=")
    });
    if let Some(name) = o.filename.filter(|_| several && top && !user_label) {
        let mut name = match name {
            FileName::Base => "%f",
            FileName::Path => "%F",
        }
        .to_string();
        // files one after another: whether there is a page or a file
        // above and below, but not in a file, which is not scrolled
        if !side_by_side && o.output.is_none() {
            name = format!("%U{name}%D");
            for m in ["UP=▴ ", "UP_END=▵ ", "DOWN= ▾", "DOWN_END= ▿"] {
                args.extend(["--mark".into(), m.into()]);
            }
        }
        // each pane has a file of its own, or goes out of the screen
        let label = if side_by_side || lateral {
            "--label"
        } else {
            "--page-label"
        };
        args.extend([label.into(), format!("NW= {name} @1")]);
    }
    let mut number = match (o.page_number, stream) {
        (false, _) => "",
        // the total is not known
        (true, true) => "%n",
        (true, false) => "%n/%N",
    }
    .to_string();
    if marked {
        number = format!("%L{number}%R");
    }
    if !number.is_empty() {
        let place = if top { "NE" } else { "S" };
        let end = if top { "@1" } else { "" };
        args.extend(["--label".into(), format!("{place}= {number} {end}")]);
    }
    args
}

/// The plan for the options, the terminal and the environment.
/// `highlight` is whether the highlighter can be used, `stream` whether
/// the input can be shown as it comes, by what is known before (the
/// input, Markdown, the labels of the user): not either with -L, or
/// with the panes side by side without pages, whose height is made of
/// all the lines.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    o: &ZupOpts,
    term: (usize, usize),
    source: Source,
    get_env: &impl Fn(&str) -> Option<String>,
    highlight: bool,
    less_features: impl Fn(&str) -> (u32, bool, bool),
    stream: bool,
) -> Result<Plan, CliError> {
    let mut debug = vec![];
    let mut pass = o.pass.clone();
    // More than one file are shown one after another, each in pages of
    // its own, or side by side with -V.  The output of the command of -e
    // is one document; one input is several files with --pages of
    // ansicolumn, as mdee gives.
    let several = (o.files.len() > 1 && !o.exec) || o.column_args.iter().any(|a| a == "--pages");
    let side_by_side = several && o.parallel;
    let one_by_one = several && !o.parallel;
    let paginate = o.paginate && !side_by_side;
    // -A is not for files one after another: the border has their names,
    // and without it and the pages nothing would tell where a file ends
    let auto_paginate = o.auto_paginate && !one_by_one;
    // up.pm
    let (mut pane, mut row) = (None, None);
    if let Some(p) = &o.pane {
        let (c, r) = numbers(p, &[','])
            .filter(|(_, r)| p.contains(',') == r.is_some())
            .ok_or_else(|| invalid(format!("Invalid pane format: {p} (expected C or C,R)")))?;
        pane = Some(c);
        row = r;
    }
    if let Some(r) = &o.row {
        row = Some(
            r.parse()
                .map_err(|_| invalid(format!("{r}: invalid row")))?,
        );
    }
    if let Some(g) = &o.grid {
        let (c, r) = numbers(g, &['x', ','])
            .and_then(|(c, r)| Some((c, r?)))
            .ok_or_else(|| invalid(format!("Invalid grid format: {g} (expected CxR or C,R)")))?;
        pane = pane.or(Some(c));
        row = row.or(Some(r));
    }
    let marked = o.lateral && o.output.is_none() && (paginate || side_by_side);
    let mut lateral = o.lateral && o.output.is_none() && (paginate || side_by_side);
    if lateral && row.is_some() {
        return Err(invalid(
            "--lateral cannot be used with the number of rows (-R, -C, -G).".into(),
        ));
    }
    if lateral {
        for m in ["LEFT=◂ ", "LEFT_END=◃ ", "RIGHT= ▸", "RIGHT_END= ▹"] {
            pass.extend(["--mark".into(), m.into()]);
        }
    }
    let (term_width, term_height) = (o.width.unwrap_or(term.0), term.1);
    debug.push(format!(
        "term={}x{} ({}) width={} layout_width={term_width}",
        term.0,
        term.1,
        source.name(),
        o.width.map_or("-".into(), |w| w.to_string()),
    ));
    let cols = pane.unwrap_or((term_width / o.pane_width.max(1)).max(1));
    let height = row.map(|r| term_height.saturating_sub(1) / r.max(1));
    let show = |v: Option<usize>| v.map_or("-".into(), |v| v.to_string());
    debug.push(format!(
        "pane_width={} cols={cols} rows={} height={}",
        o.pane_width,
        show(row),
        show(height)
    ));
    if lateral && auto_paginate && cols <= 1 {
        lateral = false;
        pass.extend([
            "--mark".into(),
            "LEFT_END=".into(),
            "--mark".into(),
            "RIGHT_END=".into(),
        ]);
    }
    let single = auto_paginate && cols <= 1 && !lateral && row.is_none();
    let no_page = !paginate || single;
    let border: Vec<String> = match (&o.border_style, single) {
        (Some(bs), _) => vec![format!("--bs={bs}")],
        (None, true) => vec!["--bs=none".into(), "--inset=0".into()],
        (None, false) => vec!["--bs=heavy-box".into()],
    };
    // the border as the options make it, those of the user too
    let border_size = {
        let mut args = border.clone();
        args.extend([
            "-DBP".into(),
            format!("-w{term_width}"),
            format!("-C{cols}"),
        ]);
        args.extend_from_slice(&pass);
        args.extend_from_slice(&o.column_args);
        ask_border(&args, term)
    };
    let top = border_size.is_none_or(|b| b.top);
    let env = |k: &str| get_env(k).filter(|v| !v.is_empty());
    let stream = stream && !lateral && (!no_page || single);
    let mut pager = o.pager.clone().unwrap_or_else(|| {
        (!no_page)
            .then(|| env("ZUP_PAGE_PAGER"))
            .flatten()
            .or_else(|| env("ZUP_PAGER"))
            // without -F, so that less acts the same with any length;
            // --file-size reads all the input before showing it, for the
            // percentage, which a stream has not
            .unwrap_or(if stream { "less" } else { "less --file-size" }.into())
    });
    // The width of a pane, with the space to the next one, is the same as
    // without -L: the screen does not need the edges and the center of
    // the border in the same way (frame has one line for two panes, and
    // box:1 a space which the last pane has no need of).
    let panes_in = |width: usize, by: usize| match border_size {
        Some(b) => (width + b.center).saturating_sub(b.left + b.right) / by.max(1),
        None => width / by.max(1),
    };
    let lateral_width = panes_in(term_width, cols).max(1);
    debug.push(format!(
        "paginate={} ({}) lateral={} lateral_width={lateral_width}",
        u8::from(!no_page),
        if !paginate && !o.paginate {
            "--no-paginate"
        } else if !paginate {
            "side by side"
        } else if no_page {
            "-A with one column"
        } else if lateral {
            "--lateral"
        } else {
            "default"
        },
        u8::from(lateral),
    ));
    // less, by the name of the command, and what it can do: only when
    // it pages, or scrolls sideways
    let less = (!o.no_pager && o.output.is_none())
        .then(|| pager.split_whitespace().next())
        .flatten()
        .filter(|c| *c == "less" || c.ends_with("/less"))
        .map(String::from);
    let (version, align_shift, align_record) = match &less {
        // and for the images, which need it to take them
        Some(l) if lateral || !no_page || o.image.is_some() => less_features(l),
        _ => (0, false, false),
    };
    let user_less = get_env("LESS").unwrap_or_default();
    if align_record
        && !no_page
        && ![&pager, &user_less]
            .iter()
            .any(|s| s.contains("--align-record"))
    {
        pager.push_str(" --align-record=-1");
    }
    let mut lesskey = None;
    if lateral && less.is_some() {
        // +Gg is not for the row: G, the key of noaction, would come after
        // g and leave less at the right end.  --file-size (less 590) reads
        // all the input as well.
        let size = if version >= 590 { "--file-size" } else { "" };
        pager = pager
            .split(' ')
            .map(|w| if w == "+Gg" { size } else { w })
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        pager.push_str(&format!(" -S --shift={lateral_width} --rscroll=-"));
        if align_shift {
            pager.push_str(" --align-shift");
        }
        let right = if version >= 710 {
            "right-limit-scroll"
        } else {
            "right-scroll"
        };
        let n = panes_in(term.0, lateral_width).max(1);
        let (fwd, back) = if align_shift {
            (format!("{n}\\e)"), format!("{n}\\e("))
        } else {
            ("\\e)".repeat(n), "\\e(".repeat(n))
        };
        let end = if align_shift {
            format!("noaction {n}L")
        } else {
            "end-scroll".into()
        };
        let mut keys = vec![
            format!("h left-scroll;l {right};, left-scroll;. {right}"),
            format!("\\kl left-scroll;\\kr {right};\\e( left-scroll;\\e) {right}"),
            "H no-scroll;L end-scroll".into(),
        ];
        if paginate {
            keys.extend([
                format!("g no-scroll;G {end};< no-scroll;> {end}"),
                format!("\\  noaction {fwd};f noaction {fwd};b noaction {back}"),
                // down and up: a file has a row of its own, as high as the
                // screen, and they move by the file
                PAGE_KEYS.into(),
            ]);
        } else {
            keys.push("< no-scroll;> end-scroll".into());
        }
        lesskey = Some(get_env("ZUP_LESSKEY").unwrap_or_else(|| keys.join(";")));
    } else if !lateral && !no_page && get_env("ZUP_LESSKEY").is_none() && less.is_some() {
        // by the height of a pane when the screen has rows of them
        lesskey = Some(match (row, height) {
            (Some(r), Some(h)) if r > 1 => PAGE_KEYS
                .replace("forw-screen", &format!("noaction {h}e"))
                .replace("back-screen", &format!("noaction {h}y")),
            _ => PAGE_KEYS.to_string(),
        });
    }
    // The rows may leave some lines of the screen, and then space, the end
    // of the text and a search would put the pages out of place
    let rest = match (row, height) {
        (Some(r), Some(h)) if !no_page && less.is_some() && get_env("LESS_LINES").is_none() => {
            term_height.saturating_sub(1).saturating_sub(h * r.max(1))
        }
        _ => 0,
    };
    if rest > 0 {
        debug.push(format!("less_lines=-{rest}"));
    }
    let lesskey = lesskey.filter(|k| !k.is_empty());
    if let Some(k) = &lesskey {
        debug.push(format!("lesskey={k}"));
    }
    let mut ac_args = vec![];
    if highlight && let Some(name) = &o.highlight {
        ac_args.push(format!("--highlight={name}"));
    }
    ac_args.extend(border);
    ac_args.extend(["--cm=BORDER=L13".into(), "-DBP".into()]);
    if lateral {
        ac_args.extend([
            format!("-w{}", lateral_width * LATERAL_PANES),
            format!("-S{lateral_width}"),
        ]);
    } else {
        ac_args.extend([format!("-w{term_width}"), format!("-C{cols}")]);
    }
    if let Some(h) = height {
        ac_args.push(format!("--height={h}"));
    }
    if no_page {
        ac_args.push("--no-page".into());
    }
    ac_args.extend(labels(
        o,
        several,
        side_by_side,
        lateral,
        marked,
        stream,
        top,
    ));
    ac_args.extend(pass);
    ac_args.extend(o.column_args.iter().cloned());
    let pager = (!o.no_pager && !pager.is_empty() && o.output.is_none()).then_some(pager);
    debug.push(format!(
        "pager={} less={version} align_shift={} align_record={}",
        pager.as_deref().unwrap_or("-"),
        u8::from(align_shift),
        u8::from(align_record)
    ));
    debug.push(format!("stream={}", u8::from(stream)));
    Ok(Plan {
        stream,
        less: less.is_some() && pager.is_some(),
        paged: !no_page && !lateral,
        lateral,
        less_version: version,
        width: term_width,
        cols,
        height,
        rest,
        image_pane: (row.is_some() || o.page) && !single && !side_by_side,
        lesskey,
        ac_args,
        pager,
        debug,
    })
}
