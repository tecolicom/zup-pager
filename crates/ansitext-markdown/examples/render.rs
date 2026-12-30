//! Draw Markdown from stdin: `render [LEVEL] [dark]`
use ansitext_markdown::{Document, Level, Mode, NoHighlight, ParseOptions, Settings, render};
use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level = match args.get(1).map(String::as_str) {
        Some("0") => Level::Source,
        Some("1") => Level::Color,
        _ => Level::Format,
    };
    let mode = if args.iter().any(|a| a == "dark") {
        Mode::Dark
    } else {
        Mode::Light
    };
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let doc = Document::parse(&text, &ParseOptions::default());
    let mut s = Settings::mdee_default(mode);
    if let Some(w) = std::env::var("WIDTH").ok().and_then(|w| w.parse().ok()) {
        s.fold_width = w;
        s.table_width = w;
    }
    if std::env::var_os("KEEP").is_some() {
        s.keep.heading_with = 1;
        s.keep.item_with = 1;
        s.intact = "table".into();
    }
    print!("{}", render(&doc, &s, level, &NoHighlight));
}
