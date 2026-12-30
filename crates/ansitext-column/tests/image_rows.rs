//! The rows of an image (ansitext-image): text as wide as its cells, which
//! is not folded, and kept in one pane with --intact

use ansitext::{Ambiguous, display_width};
use ansitext_column::*;
use ansitext_image::{apc, placeholders};

fn row(first: bool, cols: usize) -> String {
    let send = if first {
        apc("a=T,U=1,i=65537,f=100,q=2,c=10,r=5", &[7u8; 300])
    } else {
        String::new()
    };
    send + &placeholders(0x010001, 0, cols)
}

fn panes(text: &str, s: &Settings) -> Vec<Vec<String>> {
    let l = layout(vec![Document::new("-", text, true)], s).unwrap();
    let lines: Vec<String> = l.groups[0].columns[0].lines.to_vec();
    lines.chunks(s.height).map(<[String]>::to_vec).collect()
}

fn settings() -> Settings {
    Settings {
        width: 30,
        panes: Some(2),
        height: 10,
        linestyle: LineStyle::Wrap,
        ..Settings::default()
    }
}

#[test]
fn placeholder_row_width() {
    assert_eq!(display_width(&row(true, 10), Ambiguous::Narrow, None), 10);
    assert_eq!(display_width(&row(false, 10), Ambiguous::Narrow, None), 10);
    // U+10EEEE is of the ambiguous width: two with --ambiguous=wide, as
    // in Text::ANSI::Fold
    assert_eq!(display_width(&row(false, 10), Ambiguous::Wide, None), 20);
}

#[test]
fn row_not_folded() {
    let s = Settings {
        pane_width: Some(10),
        ..settings()
    };
    let text = format!("{}\n{}\n", row(true, 10), row(false, 10));
    let p = panes(&text, &s);
    assert_eq!(
        p[0].iter().filter(|l| l.contains('\u{10EEEE}')).count(),
        2,
        "{p:?}"
    );
    assert!(p[0][0].contains("\x1b_Ga=T"));
    assert_eq!(p[0][0].matches('\u{10EEEE}').count(), 10);
}

#[test]
fn image_group_kept() {
    let s = Settings {
        intact: true,
        ..settings()
    };
    let mut text: String = (1..=8).map(|i| format!("{i}\n")).collect();
    let rows: Vec<String> = (0..5).map(|r| row(r == 0, 6)).collect();
    text += &format!("img\x1d{}\nend\n", rows.join("\x1d"));
    let p = panes(&text, &s);
    assert!(p[0].iter().all(|l| !l.contains('\u{10EEEE}')), "{p:?}");
    assert!(p[1][0].starts_with("img"));
    assert_eq!(p[1].iter().filter(|l| l.contains('\u{10EEEE}')).count(), 5);
}

#[test]
fn intact_plain_unchanged() {
    let text: String = (1..=40)
        .map(|i| format!("line {i} {}\n", "word ".repeat(i % 9)))
        .collect();
    let plain = panes(&text, &settings());
    let intact = panes(
        &text,
        &Settings {
            intact: true,
            ..settings()
        },
    );
    assert_eq!(plain, intact);
}
