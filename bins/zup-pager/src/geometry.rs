//! The layout of the panes and the pager, as script/nup and the
//! finalize of App::optex::up decide them for a terminal.

use crate::args::ZupOpts;
use ansitext_tools::CliError;
use ansitext_tools::term::Source;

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

fn invalid(message: String) -> CliError {
    CliError::new(message, 2)
}

fn numbers(s: &str, seps: &[char]) -> Option<(usize, Option<usize>)> {
    match s.split_once(seps) {
        Some((c, r)) => Some((c.parse().ok()?, Some(r.parse().ok()?))),
        None => Some((s.parse().ok()?, None)),
    }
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
    // the output of the command of -e is one document
    let side_by_side = o.parallel || (o.files.len() > 1 && !o.exec);
    let paginate = o.paginate && !side_by_side;
    if side_by_side && o.page_number {
        pass.extend(["--label".into(), "NW= %n @1".into()]);
    }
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
    let mut lateral = o.lateral && o.output.is_none() && (paginate || side_by_side);
    if lateral && row.is_some() {
        return Err(invalid(
            "--lateral cannot be used with the number of rows (-R, -C, -G).".into(),
        ));
    }
    if lateral {
        if side_by_side {
            let n = if o.page_number { "%n" } else { "" };
            pass.extend(["--label".into(), format!("NW= %L{n}%R @1")]);
        } else if paginate {
            let n = if o.page_number { "%n/%N" } else { "" };
            pass.extend(["--label".into(), format!("S= %L{n}%R ")]);
        }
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
    if lateral && o.auto_paginate && cols <= 1 {
        lateral = false;
        pass.extend([
            "--mark".into(),
            "LEFT_END=".into(),
            "--mark".into(),
            "RIGHT_END=".into(),
        ]);
    }
    let single = o.auto_paginate && cols <= 1 && !lateral;
    let no_page = !paginate || single;
    let border: Vec<String> = match (&o.border_style, single) {
        (Some(bs), _) => vec![format!("--bs={bs}")],
        (None, true) => vec!["--bs=none".into(), "--inset=0".into()],
        (None, false) => vec!["--bs=heavy-box".into()],
    };
    let env = |k: &str| get_env(k).filter(|v| !v.is_empty());
    let stream = stream && !lateral && (!no_page || single);
    if stream {
        // the total of the pages is not known
        for p in &mut pass {
            if p.contains("%n/%N") {
                *p = p.replace("%n/%N", "%n");
            }
        }
    }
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
    let lateral_width = (term_width / cols.max(1)).max(1);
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
        pager = pager
            .split(' ')
            .filter(|w| *w != "+Gg")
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
        let n = (term.0 / lateral_width).max(1);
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
                format!("j noaction {fwd};k noaction {back}"),
                format!("\\kd noaction {fwd};\\ku noaction {back}"),
                format!("d noaction {fwd};u noaction {back}"),
                format!("^D noaction {fwd};^U noaction {back}"),
                format!("\\r noaction {fwd};\\n noaction {fwd}"),
                format!("J {end};K no-scroll"),
            ]);
        } else {
            keys.push("< no-scroll;> end-scroll".into());
        }
        lesskey = Some(get_env("ZUP_LESSKEY").unwrap_or_else(|| keys.join(";")));
    } else if !lateral && !no_page && get_env("ZUP_LESSKEY").is_none() && less.is_some() {
        lesskey = Some(PAGE_KEYS.to_string());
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
        image_pane: (row.is_some() || o.page) && !single && !o.parallel,
        lesskey,
        ac_args,
        pager,
        debug,
    })
}
