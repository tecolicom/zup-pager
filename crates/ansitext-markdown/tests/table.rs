//! Tables at level 2, and the marks hidden.  The expected texts are those
//! of the Perl mdee 2.00 (`mdee --style=filter --no-fold`), without the
//! colors.

use ansitext::strip_sequences;
use ansitext_markdown::{
    Document, Level, Mode, NoHighlight, ParseOptions, Settings, TableStyle, render,
};

fn settings() -> Settings {
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold = false;
    s.refill = Default::default();
    s
}

fn level2(text: &str, s: &Settings) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    strip_sequences(&render(&doc, s, Level::Format, &NoHighlight)).into_owned()
}

const TABLE: &str = "|a|b|\n|-|-:|\n|1|22|\n";

#[test]
fn lattice() {
    assert_eq!(level2(TABLE, &settings()), " a │  b \n───┼────\n 1 │ 22 \n");
}

#[test]
fn three_line() {
    let s = Settings {
        table_style: TableStyle::ThreeLine,
        ..settings()
    };
    assert_eq!(
        level2(TABLE, &s),
        "──────\n a   b\n── ───\n 1  22\n──────\n"
    );
}

#[test]
fn simple() {
    let s = Settings {
        table_style: TableStyle::Simple,
        ..settings()
    };
    assert_eq!(level2(TABLE, &s), " a   b\n── ───\n 1  22\n── ───\n");
}

#[test]
fn no_rule() {
    let s = Settings {
        rule: false,
        ..settings()
    };
    assert_eq!(level2(TABLE, &s), " a |  b \n---|----\n 1 | 22 \n");
}

#[test]
fn br_in_cell() {
    let text = "|a<br>b|c|\n|-|-|\n|1|2|\n";
    assert_eq!(
        level2(text, &settings()),
        " a │ c \n b │   \n───┼───\n‣1 │ 2 \n"
    );
}

#[test]
fn wrapped_cells() {
    let s = Settings {
        table_width: 14,
        ..settings()
    };
    let text = "|a|b|\n|-|-|\n|abcdefgh ijkl mnop|c|\n";
    assert_eq!(
        level2(text, &s),
        " a        │ b\n──────────┼──\n‣abcdefgh │ c\n ijkl mnop│  \n"
    );
}

#[test]
fn table_in_text() {
    let text = "x\n\n|a|b|\n|-|-|\n|1|2|\n\ny\n";
    assert_eq!(
        level2(text, &settings()),
        "x\n\n a │ b \n───┼───\n 1 │ 2 \n\ny\n"
    );
}

#[test]
fn table_off() {
    let s = Settings {
        table: false,
        ..settings()
    };
    assert_eq!(level2(TABLE, &s), TABLE);
}

#[test]
fn hide_marks_at_level2() {
    assert_eq!(level2("a **b** `c`\n", &settings()), "a b c\n");
    assert_eq!(
        level2("a **b** `c` [l](http://x) \\* e\n", &settings()),
        "a b c l * e\n"
    );
}

#[test]
fn ticks_at_level2() {
    let mut s = settings();
    s.colormap.set("code_tick", "L15/L23").unwrap();
    assert_eq!(level2("a `c`\n", &s), "a `c\u{b4}\n");
}

#[test]
fn images_at_level2() {
    // as md.pm shows them: the ! and the text, the URL by OSC 8
    assert_eq!(level2("![alt](p.png) x\n", &settings()), "!alt x\n");
    assert_eq!(level2("[![alt](p.png)](http://x)\n", &settings()), "!alt\n");
}

#[test]
fn code_span_spaces() {
    // a space at each end goes with the ticks (CommonMark)
    assert_eq!(level2("a `` ` `` b\n", &settings()), "a ` b\n");
    assert_eq!(level2("a ` ` b\n", &settings()), "a   b\n");
}

#[test]
fn escaped_pipe() {
    // \| in a cell is a pipe, in code too (GFM)
    assert_eq!(
        level2("|a|b|\n|-|-|\n|x \\| y|`c\\|d`|\n", &settings()),
        " a     │ b   \n───────┼─────\n x | y │ c|d \n"
    );
}
