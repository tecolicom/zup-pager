//! The lines of the standard input or of a command shown as they come:
//! the pages are given to the pager as they are laid out.

use ansitext_color::Painter;
use ansitext_column::{ColumnError, Stream};
use ansitext_tools::CliError;
use std::io::{self, BufRead, BufReader, Read};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A line read, without its line end: of the standard output (or the
/// standard input), or of the standard error of a command
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Out(String),
    Err(String),
}

/// The lines held between the readers and the layout
pub const CAPACITY: usize = 1024;

/// The channel of the lines read: a reader waits while it is full, so
/// that the input is not read faster than the pager takes it (the
/// command waits as with a pipe to less)
pub fn lines() -> (SyncSender<Line>, Receiver<Line>) {
    std::sync::mpsc::sync_channel(CAPACITY)
}

/// Read the lines of `r` and send them, of the standard error with
/// `err`.  The bytes which are not UTF-8 are replaced, as
/// `from_utf8_lossy` does, and the last line is sent without its line
/// end too.
pub fn reader<R: Read + Send + 'static>(r: R, tx: SyncSender<Line>, err: bool) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut r = BufReader::new(r);
        let mut buf = vec![];
        loop {
            buf.clear();
            match r.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            let line = if err {
                Line::Err(text)
            } else {
                Line::Out(text)
            };
            if tx.send(line).is_err() {
                break;
            }
        }
    })
}

/// The lines read first, and the rest to come
pub struct Source {
    pub first: Vec<Line>,
    pub rx: Receiver<Line>,
    /// All the lines are read: none comes after `first`
    pub ended: bool,
    /// When the last line came (or the reading began)
    pub last: Instant,
}

impl From<Receiver<Line>> for Source {
    fn from(rx: Receiver<Line>) -> Source {
        Source {
            first: vec![],
            rx,
            ended: false,
            last: Instant::now(),
        }
    }
}

/// Read the lines for `wait` at most, or until they end: an input which
/// ends at once is then shown as a file
pub fn gather(rx: Receiver<Line>, wait: Duration) -> Source {
    let mut last = Instant::now();
    let end = last + wait;
    let mut first = vec![];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(l) => {
                first.push(l);
                last = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {
                return Source {
                    first,
                    rx,
                    ended: false,
                    last,
                };
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Source {
                    first,
                    rx,
                    ended: true,
                    last,
                };
            }
        }
    }
}

/// Where the lines drawn go: the pager, a file, the standard output
pub trait Sink {
    /// Write the lines, each with a newline: false when it is gone
    fn write(&mut self, lines: &[String]) -> io::Result<bool>;
    /// Whether it is gone (the pager has quit)
    fn gone(&mut self) -> bool;
}

/// How the lines are shown
pub struct Options {
    /// The time without a line after which the page not full is shown:
    /// none for the full pages only
    pub wait: Option<Duration>,
    /// The lines of the screen of the pager, and of a page drawn: the
    /// screen is filled up with empty pages after a page not full, for
    /// `less -F`, which shows nothing before a screen of lines (0 for
    /// none)
    pub screen_lines: usize,
    pub page_lines: usize,
    /// The color of the lines of the standard error
    pub stderr: Option<Painter>,
}

/// How often it is seen whether the sink is gone
const POLL: Duration = Duration::from_secs(1);

/// Lay out the lines sent, and write the pages to the sink as they are
/// made.  True when all the lines are read, false when the sink is gone
/// before.
pub fn run(
    source: Source,
    mut stream: Stream,
    sink: &mut dyn Sink,
    o: &Options,
) -> Result<bool, CliError> {
    let column = |e: ColumnError| CliError::new(e.to_string(), 255);
    let put = |sink: &mut dyn Sink, lines: Vec<String>| -> Result<bool, CliError> {
        if lines.is_empty() {
            return Ok(true);
        }
        sink.write(&lines)
            .map_err(|e| CliError::new(format!("zup: {e}"), 1))
    };
    let paint = |line: Line| match line {
        Line::Out(l) => l,
        Line::Err(l) => match &o.stderr {
            Some(p) => p.paint(&l),
            None => l,
        },
    };
    for line in source.first {
        if !put(sink, stream.push(&paint(line)).map_err(column)?)? {
            return Ok(false);
        }
    }
    let rx = source.rx;
    // the time without a line is that since the last line read before
    let mut last = source.last;
    let mut seen = Instant::now();
    loop {
        // the lines going on, which may not make a page to write
        if seen.elapsed() >= POLL {
            if sink.gone() {
                return Ok(false);
            }
            seen = Instant::now();
        }
        let timeout = o.wait.map_or(POLL, |w| w.saturating_sub(last.elapsed()));
        let line = match rx.recv_timeout(timeout) {
            Ok(line) => {
                last = Instant::now();
                paint(line)
            }
            Err(RecvTimeoutError::Timeout) => {
                last = Instant::now();
                if sink.gone() {
                    return Ok(false);
                }
                if o.wait.is_some() && stream.pending() {
                    let mut lines = stream.flush();
                    let mut n = lines.len();
                    while n > 0 && n < o.screen_lines && o.page_lines > 0 {
                        let page = stream.empty_page();
                        if page.is_empty() {
                            break;
                        }
                        n += page.len();
                        lines.extend(page);
                    }
                    if !put(sink, lines)? {
                        return Ok(false);
                    }
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if !put(sink, stream.push(&line).map_err(column)?)? {
            return Ok(false);
        }
    }
    let lines = stream.finish().map_err(column)?;
    put(sink, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ansitext_color::Config;
    use ansitext_column::{Border, Settings};
    use std::io::Cursor;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    /// The chunks written, and whether to say the pager is gone
    #[derive(Default)]
    struct Chunks {
        written: Vec<Vec<String>>,
        gone: bool,
    }

    impl Sink for Chunks {
        fn write(&mut self, lines: &[String]) -> std::io::Result<bool> {
            self.written.push(lines.to_vec());
            Ok(!self.gone)
        }
        fn gone(&mut self) -> bool {
            self.gone
        }
    }

    /// 3 panes of 10 lines with the border (8 inside)
    fn stream() -> ansitext_column::Stream {
        let s = Settings {
            width: 80,
            panes: Some(3),
            widen: true,
            height: 10,
            border: Some(Border::parse("box").unwrap()),
            ..Settings::default()
        };
        ansitext_column::Stream::new(&s, "-").unwrap()
    }

    fn options(wait: Option<u64>) -> Options {
        Options {
            wait: wait.map(Duration::from_millis),
            screen_lines: 10,
            page_lines: 10,
            stderr: None,
        }
    }

    fn has(chunk: &[String], text: &str) -> bool {
        chunk
            .iter()
            .any(|l| l.split_whitespace().any(|w| w.contains(text)))
    }

    #[test]
    fn run_flushes_when_stopped() {
        let (tx, rx) = channel();
        let t = std::thread::spawn(move || {
            for i in 1..=5 {
                tx.send(Line::Out(format!("line{i}"))).unwrap();
            }
            std::thread::sleep(Duration::from_millis(200));
            tx.send(Line::Out("line6".into())).unwrap();
        });
        let mut sink = Chunks::default();
        assert!(run(rx.into(), stream(), &mut sink, &options(Some(50))).unwrap());
        t.join().unwrap();
        let w = &sink.written;
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(has(&w[0], "line5") && !has(&w[0], "line6"));
        assert!(has(&w[1], "line6"));
    }

    #[test]
    fn run_waits_without_partial() {
        let (tx, rx) = channel();
        let t = std::thread::spawn(move || {
            for i in 1..=5 {
                tx.send(Line::Out(format!("line{i}"))).unwrap();
            }
            std::thread::sleep(Duration::from_millis(200));
            tx.send(Line::Out("line6".into())).unwrap();
        });
        let mut sink = Chunks::default();
        assert!(run(rx.into(), stream(), &mut sink, &options(None)).unwrap());
        t.join().unwrap();
        let w = &sink.written;
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(has(&w[0], "line1") && has(&w[0], "line6"));
    }

    #[test]
    fn run_no_flush_when_nothing() {
        let (tx, rx) = channel::<Line>();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(tx);
        });
        let mut sink = Chunks::default();
        assert!(run(rx.into(), stream(), &mut sink, &options(Some(50))).unwrap());
        t.join().unwrap();
        assert!(sink.written.iter().all(Vec::is_empty), "{:?}", sink.written);
    }

    #[test]
    fn run_fills_screen() {
        let (tx, rx) = channel();
        let t = std::thread::spawn(move || {
            tx.send(Line::Out("line1".into())).unwrap();
            std::thread::sleep(Duration::from_millis(200));
        });
        let mut sink = Chunks::default();
        let o = Options {
            screen_lines: 25,
            ..options(Some(50))
        };
        assert!(run(rx.into(), stream(), &mut sink, &o).unwrap());
        t.join().unwrap();
        // the page of 10 lines, and two empty pages to the screen of 25
        assert_eq!(sink.written[0].len(), 30, "{:?}", sink.written);
    }

    #[test]
    fn run_stops_when_sink_gone() {
        let (tx, rx) = channel();
        tx.send(Line::Out("line1".into())).unwrap();
        let mut sink = Chunks {
            gone: true,
            ..Chunks::default()
        };
        let start = Instant::now();
        // the sender is kept: the input goes on
        assert!(!run(rx.into(), stream(), &mut sink, &options(None)).unwrap());
        assert!(start.elapsed() < Duration::from_secs(3));
        drop(tx);
    }

    #[test]
    fn run_stops_when_sink_gone_lines_going_on() {
        let (tx, rx) = channel();
        let t = std::thread::spawn(move || {
            for i in 0..40 {
                if tx.send(Line::Out(format!("line{i}"))).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let mut sink = Chunks {
            gone: true,
            ..Chunks::default()
        };
        let start = Instant::now();
        assert!(!run(rx.into(), stream(), &mut sink, &options(Some(500))).unwrap());
        assert!(
            start.elapsed() < Duration::from_millis(2500),
            "{:?}",
            start.elapsed()
        );
        t.join().unwrap();
    }

    #[test]
    fn run_paints_stderr() {
        let (tx, rx) = channel();
        tx.send(Line::Out("plain".into())).unwrap();
        tx.send(Line::Err("error".into())).unwrap();
        drop(tx);
        let mut sink = Chunks::default();
        let o = Options {
            stderr: Some(ansitext_color::Painter::new("R", &Config::default()).unwrap()),
            ..options(None)
        };
        assert!(run(rx.into(), stream(), &mut sink, &o).unwrap());
        let lines: Vec<&String> = sink.written.iter().flatten().collect();
        let err = lines.iter().find(|l| l.contains("error")).unwrap();
        let plain = lines.iter().find(|l| l.contains("plain")).unwrap();
        assert!(err.contains("\x1b["), "{err:?}");
        assert!(!plain.contains("\x1b["), "{plain:?}");
    }

    /// Lines without end, which tell how many are read
    struct Endless(std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(2);
            buf[..n].copy_from_slice(&b"y\n"[..n]);
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(n)
        }
    }

    #[test]
    fn reader_waits_for_the_lines_taken() {
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (tx, rx) = lines();
        reader(Endless(count.clone()), tx, false);
        std::thread::sleep(Duration::from_millis(300));
        let read = count.load(std::sync::atomic::Ordering::Relaxed);
        // the lines not taken are not more than the channel holds
        assert!(read < 10 * CAPACITY, "{read}");
        drop(rx);
    }

    #[test]
    fn reader_last_line_without_newline() {
        let (tx, rx) = lines();
        reader(Cursor::new(b"a\r\nb\n\xffc".to_vec()), tx, false)
            .join()
            .unwrap();
        let got: Vec<String> = rx
            .iter()
            .map(|l| match l {
                Line::Out(s) => s,
                Line::Err(s) => format!("err {s}"),
            })
            .collect();
        assert_eq!(got, ["a", "b", "\u{fffd}c"]);
    }

    #[test]
    fn gather_ended() {
        let (tx, rx) = channel();
        tx.send(Line::Out("a".into())).unwrap();
        drop(tx);
        let start = Instant::now();
        let src = gather(rx, Duration::from_secs(5));
        assert!(src.ended && start.elapsed() < Duration::from_secs(1));
        assert_eq!(src.first, [Line::Out("a".into())]);
    }

    #[test]
    fn gather_going_on() {
        let (tx, rx) = channel();
        tx.send(Line::Out("a".into())).unwrap();
        let src = gather(rx, Duration::from_millis(100));
        assert!(!src.ended);
        assert_eq!(src.first.len(), 1);
        tx.send(Line::Out("b".into())).unwrap();
        assert_eq!(src.rx.recv().unwrap(), Line::Out("b".into()));
    }
}
