//! Levels 0 and 1: the source, and the source colored

use ansi_markdown::{Document, Level, Mode, NoHighlight, ParseOptions, Settings, render};
use ansi_text::strip_sequences;

fn draw(text: &str, settings: &Settings, level: Level) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    render(&doc, settings, level, &NoHighlight)
}

fn level1(text: &str) -> String {
    draw(text, &Settings::default(), Level::Color)
}

const SAMPLES: &[&str] = &[
    "",
    "a",
    "# T\n\ntext **b** _i_ `c`\n",
    "- a\n  - b\n\n> q\n\n|a|b|\n|-|-|\n|1|2|\n",
    "```perl\nprint 1;\n```\n",
    "---\nx: 1\n---\n日本語の**文**\n",
];

#[test]
fn level0_is_source() {
    for s in SAMPLES {
        assert_eq!(
            draw(s, &Settings::mdee_default(Mode::Light), Level::Source),
            *s
        );
    }
}

#[test]
fn level1_text_is_source() {
    for s in SAMPLES {
        assert_eq!(strip_sequences(&level1(s)), *s, "{s:?}");
    }
}

#[test]
fn level1_keeps_marks() {
    let out = level1("a **b** c\n");
    assert_eq!(strip_sequences(&out), "a **b** c\n");
    // bold is D, the marks are L18
    let bold = "\x1b[1m";
    let at = out.find(bold).expect("bold");
    assert!(out[at..].contains("**"));
    assert!(out.starts_with("a "));
    assert!(out.contains("b"));
}

#[test]
fn level1_keeps_hidden_marks() {
    let out = draw(
        "a **b** `c`\n",
        &Settings::mdee_default(Mode::Light),
        Level::Color,
    );
    assert_eq!(strip_sequences(&out), "a **b** `c`\n");
}

#[test]
fn hashed_heading() {
    let out = draw(
        "### T\n",
        &Settings::mdee_default(Mode::Light),
        Level::Color,
    );
    assert_eq!(strip_sequences(&out), "### T ###\n");
    let out = draw("# T\n", &Settings::mdee_default(Mode::Light), Level::Color);
    assert_eq!(strip_sequences(&out), "# T\n");
}

#[test]
fn osc8_link() {
    let out = level1("[t](http://x)\n");
    assert!(out.contains("\x1b]8;;http://x\x1b\\"), "{out:?}");
    assert!(out.contains("\x1b]8;;\x1b\\"));
    let s = Settings {
        osc8: false,
        ..Default::default()
    };
    assert!(!draw("[t](http://x)\n", &s, Level::Color).contains("\x1b]8"));
}

#[test]
fn empty_and_no_final_newline() {
    assert_eq!(level1(""), "");
    let out = level1("a");
    assert_eq!(strip_sequences(&out), "a");
}

#[test]
fn unclosed_fence_and_emphasis() {
    let out = level1("```\ncode\n");
    assert_eq!(strip_sequences(&out), "```\ncode\n");
    let out = level1("a **b\n# H\n");
    assert_eq!(strip_sequences(&out), "a **b\n# H\n");
    let spec = Settings::default().colormap.get("h1").unwrap().to_string();
    let h1 = ansi_color::ansi_color(&spec, "# H", &Default::default()).unwrap();
    assert_eq!(out.split('\n').nth(1).unwrap(), h1);
}
