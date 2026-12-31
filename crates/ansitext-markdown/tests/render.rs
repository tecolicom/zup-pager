//! Levels 0 and 1: the source, and the source colored

use ansitext::strip_sequences;
use ansitext_markdown::{Document, Level, Mode, NoHighlight, ParseOptions, Settings, render};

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
    let h1 = ansitext_color::ansitext_color(&spec, "# H", &Default::default()).unwrap();
    assert_eq!(out.split('\n').nth(1).unwrap(), h1);
}

#[test]
fn carriage_returns() {
    // a CR alone ends a line, as comrak takes it; the source stays
    let s = Settings::mdee_default(Mode::Light);
    for text in ["```\rabc\r```", "**abc**\r**日**", "a\r\rb\r", "- a\r  b\r"] {
        assert_eq!(draw(text, &s, Level::Source), text);
        draw(text, &s, Level::Color);
        draw(text, &s, Level::Format);
    }
    let out = draw("**abc**\r**日**", &s, Level::Format);
    // the lines are joined, as with LF
    assert_eq!(strip_sequences(&out), "abc 日");
}

#[test]
fn long_documents_are_linear() {
    // four times the lines take about four times as long, not sixteen
    let s = Settings::mdee_default(Mode::Light);
    let time = |text: String| {
        let doc = Document::parse(&text, &ParseOptions::default());
        let t = std::time::Instant::now();
        render(&doc, &s, Level::Format, &NoHighlight);
        t.elapsed().as_secs_f64()
    };
    for unit in ["**x**\n", "> - a  \n>   b\n", "|a|b<br>c|\n"] {
        let small = |n| match unit {
            u if u.starts_with('|') => format!("|h|h|\n|-|-|\n{}", u.repeat(n)),
            u => u.repeat(n),
        };
        // once may be slow by the other work of the machine, not each time
        let mut times = vec![];
        let linear = (0..3).any(|_| {
            let (a, b) = (time(small(1500)), time(small(6000)));
            times.push((a, b));
            b < a * 10.0 + 0.05
        });
        assert!(linear, "{unit:?}: seconds {times:?}");
    }
}

#[test]
fn show_hides_color() {
    // a label not shown is not colored, and its marks stay (md.pm skips
    // the step); "all" sets all the labels, "header" the headings
    let mut s = Settings::mdee_default(Mode::Light);
    s.show.insert("bold".into(), false);
    let out = draw("a **b** _i_\n", &s, Level::Format);
    assert_eq!(strip_sequences(&out), "a **b** i\n");
    assert!(!out.contains("\x1b[1m"), "{out:?}");
    let mut s = Settings::mdee_default(Mode::Light);
    s.show.insert("all".into(), false);
    s.show.insert("h1".into(), true);
    let out = draw("# T\n\n## U\n\n**b**\n", &s, Level::Format);
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].contains('\x1b'), "{out:?}");
    assert_eq!(lines[2], "## U");
    assert_eq!(lines[4], "**b**");
    let mut s = Settings::mdee_default(Mode::Light);
    s.show.insert("header".into(), false);
    assert_eq!(draw("# T\n", &s, Level::Format), "# T\n");
}

#[test]
fn render_lines_tell_the_source() {
    // the lines drawn, each with the line of the source it comes from
    let text = "# Title\n\nsome text\nmore text\n\n- an item\n\n|a|b|\n|-|-|\n|1|2|\n";
    let doc = Document::parse(text, &ParseOptions::default());
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold_width = 6;
    for level in [Level::Source, Level::Color, Level::Format] {
        let lines = ansitext_markdown::render_lines(&doc, &s, level, &NoHighlight);
        let joined: Vec<&str> = lines.iter().map(|l| l.0.as_str()).collect();
        assert_eq!(
            joined.join("\n") + "\n",
            render(&doc, &s, level, &NoHighlight),
            "{level:?}"
        );
        let from = |t: &str| {
            lines
                .iter()
                .find(|l| strip_sequences(&l.0).contains(t))
                .unwrap_or_else(|| panic!("{t} in {level:?}: {lines:?}"))
                .1
                .clone()
                .map(|r| r.start)
        };
        assert_eq!(from("Title"), Some(0), "{level:?}");
        assert_eq!(from("some"), Some(2), "{level:?}");
        assert_eq!(from("item"), Some(5), "{level:?}");
    }
    // the folded lines of a paragraph are of it
    let lines = ansitext_markdown::render_lines(&doc, &s, Level::Format, &NoHighlight);
    assert!(
        lines
            .iter()
            .any(|l| strip_sequences(&l.0).trim() == "more" && l.1 == Some(2..4)),
        "{lines:?}"
    );
    // the lines of a table come from all of it
    assert!(
        lines
            .iter()
            .any(|l| strip_sequences(&l.0).contains('1') && l.1 == Some(7..10)),
        "{lines:?}"
    );
}

// the markup in a heading is as it is written, but with heading_markup
// (md.pm), as the links are
#[test]
fn heading_markup() {
    let text = "# H **b** `c` [l](http://x)\n\n**b**\n";
    let mut s = Settings::mdee_default(Mode::Light);
    let out = draw(text, &s, Level::Format);
    let plain = strip_sequences(&out);
    assert!(plain.starts_with("# H **b** `c` l"), "{plain:?}");
    assert!(out.contains("\x1b]8;;http://x\x1b\\"), "{out:?}");
    // out of the heading, as before
    assert!(!plain.contains("\n**b**"), "{plain:?}");
    s.heading_markup = true;
    let out = draw(text, &s, Level::Format);
    let plain = strip_sequences(&out);
    assert!(plain.starts_with("# H b c l"), "{plain:?}");
}
