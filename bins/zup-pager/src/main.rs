//! zup: files in panes, paged, as nup shows them, and Markdown
//! formatted, as mdee does.

mod args;
mod geometry;
mod image;
mod markdown;
mod pager;
mod position;
mod stream;

use ansitext_color::Config;
use ansitext_column::Place;
use ansitext_highlight::Highlighter;
use ansitext_markdown::Level;
use ansitext_tools::CliError;
use ansitext_tools::column_opts::{Action as ColumnAction, ColumnOpts, parse_column_opts};
use ansitext_tools::output::{Input, column_text, read_inputs};
use ansitext_tools::{default_rc, term};
use args::{Action, Style, ZupOpts, parse_zup};
use getopt_ex::rc::Rc;
use std::io::{self, IsTerminal, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

const USAGE: &str = include_str!("usage.txt");

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok()
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => ExitCode::from(status),
        Err(e) => {
            eprintln!("zup: {}", e.message);
            ExitCode::from(e.status as u8)
        }
    }
}

fn print(s: &str) -> Result<u8, CliError> {
    let mut out = io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(0),
        // the reader does not want any more
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(0),
        Err(e) => Err(CliError::new(e.to_string(), 1)),
    }
}

/// Whether the command is in PATH
pub(crate) fn is_command(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.is_empty() {
        return false;
    }
    if name.contains('/') {
        return executable(Path::new(name));
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| executable(&d.join(name))))
}

/// The words quoted for the shell, as nup prints them
fn quote_args(args: &[String]) -> String {
    let safe = |a: &str| {
        !a.is_empty()
            && a.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./:=,+%@".contains(&b))
    };
    args.iter()
        .map(|a| {
            if safe(a) {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What `run` does after the options are read
enum Start {
    /// Done, with the status: the usage or the version is shown
    Done(u8),
    /// The options, and the arguments as they are expanded
    Run(Box<ZupOpts>, Vec<String>),
}

/// The options of zup: of ZUP_OPTS and the arguments, expanded by the
/// rc file, and the command of -e
fn options() -> Result<Start, CliError> {
    let mut args: Vec<String> = env("ZUP_OPTS")
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    args.extend(
        std::env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned()),
    );
    // the command of -e and its arguments are not read, nor expanded
    let (args, command) = args::split_exec(args);
    let args = Rc::load("zup", env).expand(args)?;
    let mut o = match parse_zup(args.clone(), env("TERM_BGCOLOR").as_deref())? {
        Action::Help => return Ok(Start::Done(print(USAGE)?)),
        Action::Version => {
            return Ok(Start::Done(print(concat!(
                "Version: ",
                env!("CARGO_PKG_VERSION"),
                "\n"
            ))?));
        }
        Action::Run(o) => o,
    };
    if o.exec {
        if !o.files.is_empty() {
            return Err(CliError::new("-e: the command comes after -e", 2));
        }
        o.files = command;
    }
    if o.exec && o.files.is_empty() {
        return Err(CliError::new("-e: a command expected", 2));
    }
    if o.files.is_empty() && !o.geometry && io::stdin().is_terminal() {
        return Ok(Start::Done(print(USAGE)?));
    }
    Ok(Start::Run(o, args))
}

/// The arguments, what is shown, and the highlighter, for -d
fn debug_head(o: &ZupOpts, args: &[String], skylighting: bool) {
    for a in args {
        eprintln!("args: '{a}'");
    }
    let why = match o.files.first() {
        None => "no argument: the standard input".to_string(),
        Some(c) if o.exec => format!("-e: the command {c}"),
        Some(f) => format!("a file: {f}"),
    };
    eprintln!("debug: mode=file view ({why})");
    match &o.highlight {
        Some(h) => eprintln!(
            "debug: highlight={} skylighting={}",
            if h.is_empty() { "irosashi" } else { h },
            if skylighting { "found" } else { "not found" }
        ),
        None => eprintln!("debug: highlight=off"),
    }
}

fn run() -> Result<u8, CliError> {
    let (o, args) = match options()? {
        Start::Done(status) => return Ok(status),
        Start::Run(o, args) => (*o, args),
    };
    let (size, source) = term::term_size_source(env);
    let skylighting = is_command("skylighting");
    if o.debug > 0 {
        debug_head(&o, &args, skylighting);
    }
    let names: Vec<String> = if o.exec {
        o.files[..1].to_vec()
    } else if o.files.is_empty() {
        vec!["-".into()]
    } else {
        o.files.clone()
    };
    // the colors are for the sheet, and not for the terminal around it
    let bg = match &o.sheet {
        Some(s) if o.style == Style::Nup => Some(s.background().to_string()),
        _ => env("TERM_BGCOLOR"),
    };
    let config = Config::from_env(env);
    // the options of Markdown are checked before anything is read or run
    markdown::settings(
        &o,
        80,
        o.style,
        ansitext_markdown::Mode::Light,
        config.clone(),
    )?;
    // and so is the name of the highlighter
    let highlighter: Option<Arc<dyn Highlighter>> = match &o.highlight {
        Some(h) => ansitext_highlight::choose(h, config.rgb24, bg.as_deref(), skylighting)?,
        None => None,
    }
    .map(Arc::from);
    // the styles but that of nup show the text without ansicolumn
    if o.style != Style::Nup && !o.geometry {
        let pager = show_pager(&o);
        if o.debug > 0 {
            eprintln!("debug: pager={}", pager.as_deref().unwrap_or("-"));
        }
        if o.dryrun {
            return print(&pager.map_or(String::new(), |p| p + "\n"));
        }
        return show(&o, &names, size, config, bg.as_deref(), highlighter);
    }
    Nup {
        o: &o,
        names,
        size,
        source,
        highlighter,
        config,
        bg,
        rc: Rc::parse(default_rc::ANSICOLUMN),
    }
    .run()
}

/// The files in panes, by ansicolumn, as nup shows them
struct Nup<'a> {
    o: &'a ZupOpts,
    /// The names of the files, `-` for the standard input, or the command
    /// of -e
    names: Vec<String>,
    /// The size of the terminal, and where it is from
    size: (usize, usize),
    source: term::Source,
    highlighter: Option<Arc<dyn Highlighter>>,
    config: Config,
    bg: Option<String>,
    /// The definitions built in ansicolumn; its rc file is not read: the
    /// settings of zup are in that of zup
    rc: Rc,
}

/// The options of ansicolumn for the files
struct Layouts {
    /// For the files as they are
    plain: ColumnOpts,
    /// With the images among the other files, which are laid out as they
    /// are unless they have the separators of --intact
    intact: Option<ColumnOpts>,
    /// The layout of mdee, for the files all of Markdown
    md: Option<ColumnOpts>,
}

impl Nup<'_> {
    /// The plan of the layout and the pager, for the input shown as it
    /// comes or not
    fn plan(&self, stream: bool) -> Result<geometry::Plan, CliError> {
        geometry::plan(
            self.o,
            self.size,
            self.source,
            &env,
            self.highlighter.is_some(),
            pager::less_features,
            stream,
        )
    }

    /// The size of the terminal, the panes and the border in a line, as
    /// nup --geometry tells it.  Nothing is read, nor run: less too.
    fn geometry(&self) -> Result<String, CliError> {
        let not_asked = |_: &str| (0, false, false);
        let plan = geometry::plan(
            self.o,
            self.size,
            self.source,
            &env,
            false,
            not_asked,
            false,
        )?;
        let s = self
            .column(&plan.ac_args, false, false)?
            .settings(1, &self.config)?;
        let g = ansitext_column::geometry(&s, 0).map_err(|e| CliError::new(e.to_string(), 255))?;
        let border = s.border.as_ref();
        let line = |p| border.map_or(0, |b| usize::from(b.has_line(p)));
        let width = |p| border.map_or(0, |b| b.line_width(p));
        let (left, right) = border.map_or((0, 0), |b| b.inset());
        // those of the options of --ac too; the row of -L is one of many
        // panes for ansicolumn
        let (total, panes) = if plan.lateral {
            (plan.width, plan.cols)
        } else {
            (s.width, g.panes)
        };
        let mut out = format!(
            "device=tty width={} lines={} panes={} top={} bottom={} left={} center={} right={} \
             inset={left},{right} span={}",
            total,
            self.size.1,
            panes,
            line(Place::Top),
            line(Place::Bottom),
            width(Place::Left),
            width(Place::Center),
            width(Place::Right),
            g.span,
        );
        if s.height > 0 {
            out += &format!(" height={}", s.height);
        }
        Ok(out + "\n")
    }

    /// The options of ansicolumn of the plan: for Markdown, or with the
    /// images kept intact
    fn column(
        &self,
        ac_args: &[String],
        markdown: bool,
        intact: bool,
    ) -> Result<ColumnOpts, CliError> {
        let mut ac = vec![];
        if markdown {
            // as mdee gives nup: the text is folded with the run-in width
            // free, and the tables are kept intact; the options of the
            // user come after
            ac.extend(["--runin=4", "--runout=4", "--boundary=word", "--intact"].map(String::from));
        } else if intact {
            // the images are kept in a pane, among the other files too
            ac.push("--intact".into());
        }
        ac.extend(ac_args.iter().cloned());
        ac.push("--".into());
        ac.extend(self.names.iter().cloned());
        match parse_column_opts(self.rc.expand(ac)?, self.size)? {
            (ColumnAction::Run(opts), _) => Ok(*opts),
            _ => Err(CliError::new("unexpected option of ansicolumn", 2)),
        }
    }

    /// The options of ansicolumn of the plan for the files: the layout of
    /// mdee is for the files all of Markdown, at level 1 or 2; that of nup
    /// for the others, and for level 0
    fn layouts(&self, plan: &geometry::Plan, images: bool) -> Result<Layouts, CliError> {
        let all_markdown = self
            .names
            .iter()
            .all(|n| markdown::is_markdown(n, self.o.markdown));
        Ok(Layouts {
            plain: self.column(&plan.ac_args, false, false)?,
            intact: if images && !all_markdown {
                Some(self.column(&plan.ac_args, false, true)?)
            } else {
                None
            },
            md: if all_markdown {
                Some(self.column(&plan.ac_args, true, true)?)
            } else {
                None
            },
        })
    }

    fn run(mut self) -> Result<u8, CliError> {
        let o = self.o;
        if o.geometry {
            let line = self.geometry()?;
            return if o.dryrun { Ok(0) } else { print(&line) };
        }
        let mut plan = self.plan(streams(o))?;
        // the options of ansicolumn may make a layout which needs all the
        // text: then the pager and the labels are those of all the text
        if plan.stream && !layout_streams(o, &plan, self.size)? {
            plan = self.plan(false)?;
        }
        if o.debug > 0 {
            for line in &plan.debug {
                eprintln!("debug: {line}");
            }
            for a in &plan.ac_args {
                eprintln!("ac_opts: '{a}'");
            }
        }
        if o.dryrun {
            let mut line = vec!["atcolumn".to_string()];
            line.extend(plan.ac_args.iter().cloned());
            line.extend(o.files.iter().cloned());
            let mut out = quote_args(&line) + "\n";
            if let Some(p) = &plan.pager {
                out += &format!("{p}\n");
            }
            return print(&out);
        }
        let any_markdown = self
            .names
            .iter()
            .any(|n| markdown::is_markdown(n, o.markdown));
        // the images, when the output and the pager show them
        let pager_kind = match &plan.pager {
            None => image::Pager::None,
            Some(_) if plan.less => image::Pager::Less(plan.less_version),
            Some(_) => image::Pager::Other,
        };
        let images = o.image.as_ref().and_then(|types| {
            image::images(
                types,
                o.image_inline,
                pager_kind,
                any_markdown,
                o.output.is_some(),
                &env,
            )
        });
        let mut layouts = self.layouts(&plan, images.is_some())?;
        // the pager (or the file of -o) keeps the colors to the end of a line
        if (plan.pager.is_some() || o.output.is_some()) && env("ANSICOLOR_NO_RESET_EL").is_none() {
            self.config.no_reset_el = true;
        }
        // the standard input or the output of -e is read for a while first,
        // all being checked: when it ends meanwhile, it is shown as a file
        // (less reads it all, and the labels tell the total)
        let mut source = None;
        if o.exec {
            stderr_painter(o, &self.config)?;
        }
        if plan.stream {
            let (child, src) = start(o)?;
            if !src.ended {
                return stream_input(
                    o,
                    &plan,
                    &layouts.plain,
                    &self.config,
                    self.size,
                    child,
                    src,
                );
            }
            plan = self.plan(false)?;
            layouts = self.layouts(&plan, images.is_some())?;
            if o.debug > 0 {
                eprintln!("debug: the input ended in the first second: stream=0");
            }
            source = Some((child, src));
        }
        let (inputs, status) = inputs(o, &self.config, source)?;
        let images = images.filter(|_| {
            layouts.md.is_some()
                || inputs
                    .iter()
                    .filter(|i| !markdown::is_markdown(&i.name, o.markdown))
                    .all(|i| !i.text.contains(ansitext_column::intact::ALL))
        });
        let opts = match (&images, layouts.intact) {
            (Some(_), Some(intact)) => intact,
            _ => layouts.plain,
        };
        let md = if any_markdown {
            Some(self.md_settings(&plan, &opts, layouts.md.is_some(), images.as_ref())?)
        } else {
            None
        };
        let shown = Shown {
            inputs,
            md,
            md_opts: layouts.md,
            opts,
            images,
        };
        self.pages(&plan, shown, any_markdown)?;
        Ok(status)
    }

    /// The settings of Markdown, of the width inside a pane, in which the
    /// text is folded, and the highlighter of its code
    fn md_settings(
        &self,
        plan: &geometry::Plan,
        opts: &ColumnOpts,
        mdee: bool,
        images: Option<&image::Images>,
    ) -> Result<(ansitext_markdown::Settings, Option<markdown::Code>), CliError> {
        let (o, n) = (self.o, self.names.len());
        let mut cs = opts.settings(n, &self.config)?;
        if cs.parallel && cs.panes.is_none() {
            cs.panes = Some(n);
        }
        let g = ansitext_column::geometry(&cs, 0).map_err(|e| CliError::new(e.to_string(), 255))?;
        let bg = self.bg.as_deref();
        let mode = markdown::mode(o, bg);
        let mut s = markdown::settings(o, g.span, Style::Nup, mode, self.config.clone())?;
        if !mdee {
            // nothing is kept intact in the layout of nup
            s.intact = String::new();
        }
        if let Some(im) = images {
            s.image = image::settings(im, self.size, &env);
            // not wider than a pane
            s.image.room.term.0 = s.image.room.term.0.min(g.span);
            // the height of a pane lower than the screen
            // the images leave two lines for the border; those of the
            // border and --inset over them are not of the room
            let over = (cs.blank.0 + cs.blank.1 + border_lines(&cs)).saturating_sub(2);
            s.image.room.term.1 = s.image.room.term.1.saturating_sub(over);
            s.image.pane_height = plan.image_pane.then(|| cs.height.saturating_sub(over));
            // the run-in width free at the right of the fold width
            if o.md.fold_width.is_none() && s.fold {
                s.image.room_right = s.fold_runin;
            }
            s.intact = if s.intact.is_empty() {
                "image".into()
            } else {
                format!("{}:image", s.intact)
            };
        }
        Ok((s, self.highlighter.clone().map(markdown::Code::new)))
    }

    /// Show the texts in the pager, again at another level of Markdown
    /// when its key is typed, or write them to the file of -o or the
    /// output
    fn pages(
        &self,
        plan: &geometry::Plan,
        shown: Shown,
        any_markdown: bool,
    ) -> Result<(), CliError> {
        let o = self.o;
        let Shown {
            inputs,
            md,
            md_opts,
            opts,
            mut images,
        } = shown;
        // the keys of the levels, for less: the lines are marked with
        // their source, to show the same place at another level
        // not with -L, whose place sideways is not known
        let levels = match (&plan.pager, any_markdown && plan.less && !plan.lateral) {
            (Some(_), true) => {
                Some(pager::LevelDir::new().map_err(|e| CliError::new(format!("zup: {e}"), 1))?)
            }
            _ => None,
        };
        let marker = levels.as_ref().map(|_| position::Marker::new());
        let lesskey = match (&levels, &plan.lesskey) {
            (None, k) => k.clone(),
            (Some(_), None) => Some(geometry::LEVEL_KEYS.to_string()),
            (Some(_), Some(k)) => Some(format!("{k};{}", geometry::LEVEL_KEYS)),
        };
        // the lines of the screen of less
        let screen = plan.screen(self.size.1);
        let mut level = level(o);
        let mut back: Option<position::Source> = None;
        loop {
            let mut drawn = inputs.clone();
            for (i, input) in drawn.iter_mut().enumerate() {
                let marks = marker.as_ref().map(|m| (m, i));
                match &md {
                    Some((s, code)) if markdown::is_markdown(&input.name, o.markdown) => {
                        let s = &with_dir(s, &input.name, o.exec);
                        input.text = markdown::format(&input.text, s, level, code.as_ref(), marks);
                        input.highlight = false;
                    }
                    // a text to highlight is not marked: the marks would go
                    // to the highlighter; one which it does not color is
                    _ => {
                        let code = md.as_ref().and_then(|(_, code)| code.as_ref());
                        let highlighted = input.highlight
                            && input.name != "-"
                            && code.is_some_and(|h| h.knows(&input.name, &input.text));
                        if let Some((m, i)) = marks
                            && !highlighted
                        {
                            input.text = markdown::mark_text(&input.text, m, i);
                        }
                    }
                }
            }
            let layout = match &md_opts {
                Some(m) if level != Level::Source => m,
                _ => &opts,
            };
            let highlighter = (layout.highlight.as_ref()).and(self.highlighter.as_deref());
            let text = column_text(layout, drawn, &self.config, highlighter)?;
            // those sent once, before they are shown
            if let (Some(im), Some((s, _))) = (&images, &md) {
                image::send_queued(im, &s.image.queue, &env);
            }
            image::check_signal(&mut images);
            if let Some(file) = &o.output {
                std::fs::write(file, &text)
                    .map_err(|e| CliError::new(format!("{file}: {e}"), 1))?;
                return Ok(());
            }
            let Some(p) = &plan.pager else {
                print(&text)?;
                return Ok(());
            };
            let (text, sources) = if let Some(m) = &marker {
                m.strip(&text)
            } else {
                (text, position::Sources::default())
            };
            // the place where it was, at the top of its page when the text
            // is in pages of a screen, or of its row of panes
            let command = match back.take() {
                Some(src) => {
                    let page = plan.height.unwrap_or(screen).max(1);
                    let page = (plan.paged && sources.len() % page == 0).then_some(page);
                    with_line(p, sources.line_for(src, page) + 1)
                }
                None => p.clone(),
            };
            let mut less_env = images
                .as_ref()
                .map(|im| image::less_env(&env, !im.way.once))
                .unwrap_or_default();
            less_env.extend(plan.less_env());
            let asked = pager::page(
                &command,
                &text,
                lesskey.as_deref(),
                levels.as_ref(),
                &less_env,
            )
            .map_err(|e| CliError::new(format!("{p}: {e}"), 1))?;
            image::check_signal(&mut images);
            let Some((new, bottom)) = asked else {
                return Ok(());
            };
            back = sources.at_screen(bottom.saturating_sub(screen), screen);
            level = match new {
                0 => Level::Source,
                1 => Level::Color,
                _ => Level::Format,
            };
        }
    }
}

/// What is shown by the layout of nup
struct Shown {
    inputs: Vec<Input>,
    /// The settings of Markdown and its highlighter, made once: the
    /// highlighter keeps the code it has colored, the images the PNGs
    md: Option<(ansitext_markdown::Settings, Option<markdown::Code>)>,
    /// The layout of mdee, and that of the others
    md_opts: Option<ColumnOpts>,
    opts: ColumnOpts,
    images: Option<image::Images>,
}

/// Whether the input may be shown as it comes, by what is known before
/// the layout (the plan knows the rest): the standard input or the
/// output of -e, not of Markdown, without a label of
/// the user which tells the total of the panes or the pages
fn streams(o: &ZupOpts) -> bool {
    let (input, name) = if o.exec {
        (true, o.files[0].as_str())
    } else {
        (o.files.is_empty() || o.files == ["-"], "-")
    };
    input
        && o.style == Style::Nup
        && !markdown::is_markdown(name, o.markdown)
        && !o
            .column_args
            .iter()
            .any(|a| a.contains("%N") || a.contains("%P"))
}

/// Whether the layout of ansicolumn by the plan can be made a few lines
/// at a time
fn layout_streams(
    o: &ZupOpts,
    plan: &geometry::Plan,
    size: (usize, usize),
) -> Result<bool, CliError> {
    let rc = Rc::parse(default_rc::ANSICOLUMN);
    let name = if o.exec {
        o.files[0].clone()
    } else {
        "-".into()
    };
    let mut ac = plan.ac_args.clone();
    ac.extend(["--".into(), name.clone()]);
    let opts = match parse_column_opts(rc.expand(ac)?, size)? {
        (ColumnAction::Run(opts), _) => opts,
        _ => return Ok(false),
    };
    if opts.pages {
        return Ok(false);
    }
    let s = opts.settings(1, &Config::from_env(env))?;
    Ok(ansitext_column::Stream::new(&s, &name).is_ok())
}

/// The lines written to a file or to the standard output
struct WriteSink<W: Write>(W);

impl<W: Write> stream::Sink for WriteSink<W> {
    fn write(&mut self, lines: &[String]) -> io::Result<bool> {
        let mut text = String::new();
        for l in lines {
            text.push_str(l);
            text.push('\n');
        }
        match self.0.write_all(text.as_bytes()) {
            Ok(()) => Ok(true),
            // the reader does not want any more
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn gone(&mut self) -> bool {
        false
    }
}

/// How long the standard input or the output of -e is read before it is
/// shown, to see whether it ends
const FIRST: Duration = Duration::from_secs(1);

/// The command of -e started, and the lines of the standard input or of
/// the command, read for `FIRST` at most
fn start(o: &ZupOpts) -> Result<(Option<Child>, stream::Source), CliError> {
    let (child, rx) = if o.exec {
        let (child, rx) = exec(o)?;
        (Some(child), rx)
    } else {
        let (tx, rx) = stream::lines();
        stream::reader(io::stdin(), tx, false);
        (None, rx)
    };
    Ok((child, stream::gather(rx, FIRST)))
}

/// Show the standard input or the output of -e as it comes, with the
/// status; the plan has made sure that its layout is made a few lines at
/// a time (`layout_streams`)
fn stream_input(
    o: &ZupOpts,
    plan: &geometry::Plan,
    opts: &ColumnOpts,
    config: &Config,
    size: (usize, usize),
    child: Option<Child>,
    src: stream::Source,
) -> Result<u8, CliError> {
    let s = opts.settings(1, config)?;
    let name = if o.exec { o.files[0].as_str() } else { "-" };
    let st =
        ansitext_column::Stream::new(&s, name).map_err(|e| CliError::new(e.to_string(), 255))?;
    let rx = src;
    let stderr = if o.exec {
        Some(stderr_painter(o, config)?)
    } else {
        None
    };
    let mut options = stream::Options {
        wait: None,
        // a screen to fill only for less -F
        screen_lines: plan
            .pager
            .as_deref()
            .filter(|p| pager::quits_if_one_screen(p, &env("LESS").unwrap_or_default()))
            .map_or(0, |_| plan.screen(size.1)),
        page_lines: s.height,
        stderr,
    };
    let write_err = |e: io::Error| CliError::new(format!("zup: {e}"), 1);
    let done = if let Some(file) = &o.output {
        let f =
            std::fs::File::create(file).map_err(|e| CliError::new(format!("{file}: {e}"), 1))?;
        let mut sink = WriteSink(io::BufWriter::new(f));
        let done = stream::run(rx, st, &mut sink, &options)?;
        sink.0.flush().map_err(write_err)?;
        done
    } else if let Some(p) = &plan.pager {
        // the page not full is shown only by the pager
        options.wait = o.partial.then_some(Duration::from_secs(1));
        let mut paging = pager::Paging::start(p, plan.lesskey.as_deref(), None, &plan.less_env())
            .map_err(|e| CliError::new(format!("{p}: {e}"), 1))?;
        let done = stream::run(rx, st, &mut paging, &options)?;
        if done {
            paging.finish().map_err(write_err)?;
        } else {
            let status = child.map_or(0, stop);
            paging.finish().map_err(write_err)?;
            return Ok(status);
        }
        done
    } else {
        let mut sink = WriteSink(io::stdout().lock());
        let done = stream::run(rx, st, &mut sink, &options)?;
        sink.0.flush().map_err(write_err)?;
        done
    };
    let status = match child {
        Some(c) if done => wait(c),
        Some(c) => stop(c),
        None => 0,
    };
    Ok(status)
}

/// The texts: of the files, or the output of the command of -e, with
/// the status (that of the command, or 1 when a file is not read); the
/// rest of the lines of `source` when they are read already
fn inputs(
    o: &ZupOpts,
    config: &Config,
    source: Option<(Option<Child>, stream::Source)>,
) -> Result<(Vec<Input>, u8), CliError> {
    let painter = if o.exec {
        Some(stderr_painter(o, config)?)
    } else {
        None
    };
    let Some((child, src)) = source else {
        if !o.exec {
            return Ok(read_inputs("zup", &o.files));
        }
        let (child, rx) = exec(o)?;
        return inputs(o, config, Some((Some(child), rx.into())));
    };
    let mut text = String::new();
    for line in src.first.into_iter().chain(src.rx) {
        let l = match line {
            stream::Line::Out(l) => l,
            stream::Line::Err(l) => match &painter {
                Some(p) => p.paint(&l),
                None => l,
            },
        };
        text.push_str(&l);
        text.push('\n');
    }
    let Some(child) = child else {
        let input = Input {
            name: "-".into(),
            text,
            highlight: true,
        };
        return Ok((vec![input], 0));
    };
    let input = Input {
        name: o.files[0].clone(),
        text,
        highlight: false,
    };
    Ok((vec![input], wait(child)))
}

/// The color of the lines of the standard error of -e
fn stderr_painter(o: &ZupOpts, config: &Config) -> Result<ansitext_color::Painter, CliError> {
    ansitext_color::Painter::new(&o.stderr_color, config)
        .map_err(|e| CliError::new(format!("{}: {e}", o.stderr_color), 2))
}

/// Run the command of -e, with the lines of its standard output and of
/// its standard error read as they come, in the order they come
fn exec(o: &ZupOpts) -> Result<(Child, Receiver<stream::Line>), CliError> {
    let (cmd, args) = o.files.split_first().expect("a command");
    let mut child = std::process::Command::new(cmd)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CliError::new(format!("{cmd}: {e}"), 1))?;
    let (tx, rx) = stream::lines();
    stream::reader(child.stdout.take().expect("piped"), tx.clone(), false);
    stream::reader(child.stderr.take().expect("piped"), tx, true);
    Ok((child, rx))
}

/// The status of the command: by a signal, as a shell tells it
fn wait(mut child: Child) -> u8 {
    match child.wait() {
        Ok(status) => match (status.code(), status.signal()) {
            (Some(c), _) => c.clamp(0, 255) as u8,
            (None, Some(sig)) => (128 + sig).clamp(0, 255) as u8,
            (None, None) => 1,
        },
        Err(_) => 1,
    }
}

/// How long a command has to end after SIGTERM, before SIGKILL
const GRACE: std::time::Duration = std::time::Duration::from_secs(1);

/// Stop the command, when the pager has quit before its end, and give
/// its status: SIGTERM, and SIGKILL if it has not ended after GRACE
fn stop(mut child: Child) -> u8 {
    if let Ok(pid) = libc::pid_t::try_from(child.id()) {
        // SAFETY: kill() with the pid of a child which is not waited for
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    let start = std::time::Instant::now();
    while start.elapsed() < GRACE {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => return wait(child),
        }
    }
    let _ = child.kill();
    wait(child)
}

/// The pager going to the line (from 1): in place of +Gg, after G (so
/// that all the text is read), or at the end
fn with_line(pager: &str, line: usize) -> String {
    let words: Vec<&str> = pager.split(' ').collect();
    if words.contains(&"+Gg") {
        let to = format!("+G{line}g");
        words
            .iter()
            .map(|w| if *w == "+Gg" { to.as_str() } else { w })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        format!("{pager} +{line}g")
    }
}

/// The settings of Markdown for a file: the paths of its images start
/// at its directory; the standard input and the output of -e have none
fn with_dir(
    s: &ansitext_markdown::Settings,
    name: &str,
    exec: bool,
) -> ansitext_markdown::Settings {
    let mut s = s.clone();
    s.image.dir = (!exec && name != "-").then(|| {
        Path::new(name)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf()
    });
    s
}

/// The stage of formatting of Markdown
fn level(o: &ZupOpts) -> Level {
    o.level.unwrap_or(Level::Format)
}

/// The styles but nup: the files one after another, to the pager of
/// `--style=pager`, the file of -o or the output
/// The pager of the styles but that of nup: only for that of pager
fn show_pager(o: &ZupOpts) -> Option<String> {
    (o.style == Style::Pager && !o.no_pager && o.output.is_none())
        .then(|| {
            o.pager
                .clone()
                .or_else(|| env("ZUP_PAGER").filter(|p| !p.is_empty()))
                .or_else(|| Some("less".into()))
        })
        .flatten()
        // an empty --pager is no pager
        .filter(|p| !p.is_empty())
}

fn show(
    o: &ZupOpts,
    names: &[String],
    term: (usize, usize),
    config: Config,
    bg: Option<&str>,
    highlighter: Option<Arc<dyn Highlighter>>,
) -> Result<u8, CliError> {
    let width = o.width.unwrap_or(term.0);
    let pager = show_pager(o);
    // the images, when the output and the pager show them
    let pager_kind = match pager.as_deref() {
        None => image::Pager::None,
        Some(p) => {
            let cmd = p.split_whitespace().next().unwrap_or_default();
            if cmd == "less" || cmd.ends_with("/less") {
                image::Pager::Less(pager::less_features(cmd).0)
            } else {
                image::Pager::Other
            }
        }
    };
    let any_markdown = names.iter().any(|n| markdown::is_markdown(n, o.markdown));
    let mut images = o.image.as_ref().and_then(|types| {
        image::images(
            types,
            o.image_inline,
            pager_kind,
            any_markdown,
            o.output.is_some(),
            &env,
        )
    });
    let (inputs, status) = inputs(o, &config, None)?;
    let mut text = String::new();
    let mut queue = None;
    if any_markdown {
        let mode = markdown::mode(o, bg);
        let mut s = markdown::settings(o, width, o.style, mode, config.clone())?;
        if let Some(im) = &images {
            s.image = image::settings(im, term, &env);
            queue = Some(s.image.queue.clone());
        }
        let code = highlighter.map(markdown::Code::new);
        for input in &inputs {
            if markdown::is_markdown(&input.name, o.markdown) {
                let s = with_dir(&s, &input.name, o.exec);
                text += &markdown::format(&input.text, &s, level(o), code.as_ref(), None);
            } else {
                text += &input.text;
            }
        }
    } else {
        for input in &inputs {
            text += &input.text;
        }
    }
    // those sent once, before they are shown
    if let (Some(im), Some(q)) = (&images, &queue) {
        image::send_queued(im, q, &env);
    }
    image::check_signal(&mut images);
    if let Some(file) = &o.output {
        std::fs::write(file, &text).map_err(|e| CliError::new(format!("{file}: {e}"), 1))?;
    } else if let Some(p) = pager {
        let less_env = images
            .as_ref()
            .map(|im| image::less_env(&env, !im.way.once))
            .unwrap_or_default();
        pager::page(&p, &text, None, None, &less_env)
            .map_err(|e| CliError::new(format!("{p}: {e}"), 1))?;
        image::check_signal(&mut images);
    } else {
        print(&text)?;
    }
    Ok(status)
}

/// The lines of the border at the top and the bottom
fn border_lines(s: &ansitext_column::Settings) -> usize {
    let has = |p| s.border.as_ref().is_some_and(|b| b.has_line(p));
    usize::from(has(Place::Top)) + usize::from(has(Place::Bottom))
}

#[cfg(test)]
mod tests {
    use super::with_line;

    #[test]
    fn pager_with_line() {
        assert_eq!(with_line("less -F +Gg -R", 40), "less -F +G40g -R");
        assert_eq!(with_line("less", 1), "less +1g");
    }
}
