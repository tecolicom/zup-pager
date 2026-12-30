//! What is kept in one pane: the OSC of need=N before a heading and an
//! item, and the lines of a table joined by US and GS.  The expected
//! texts are those of md.pm of mdee 2.00, by greple -Mmd at the fold
//! width of 20 and the table width of 24, with need=N shown as <need=N>.

use ansitext_markdown::{
    Document, KeepTable, Level, Mode, NoHighlight, ParseOptions, Settings, TableStyle, render,
};

fn settings() -> Settings {
    let mut s = Settings::mdee_default(Mode::Light);
    s.fold_width = 20;
    s.table_width = 24;
    s
}

/// The text without the colors and the links, the marks shown
fn level2(text: &str, s: &Settings) -> String {
    let doc = Document::parse(text, &ParseOptions::default());
    let out = render(&doc, s, Level::Format, &NoHighlight);
    let re = fancy_regex::Regex::new(r"\x1b\[[\d;:]*[mK]|\x1b\]8;;[^\x1b]*\x1b\\").unwrap();
    let out = re.replace_all(&out, "");
    let need = fancy_regex::Regex::new(r"\x1b\]2674;([^\x1b]*)\x1b\\").unwrap();
    need.replace_all(&out, "<$1>")
        .replace('\x1f', "<US>")
        .replace('\x1d', "<GS>")
}

const KEEP: &str = "# Head\n\none two three four five six seven\neight nine\n\nPara\n\n- item\n\n  description here\n\nTerm\n\n: def\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n";

const TABLE: &str = "# H\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nafter\n";

#[test]
fn heading_with() {
    let mut s = settings();
    s.keep.heading_with = 1;
    s.keep.item_with = 1;
    s.intact = "table".into();
    assert_eq!(
        level2(KEEP, &s),
        "<need=3># Head\n\none two three four\nfive six seven eight\nnine\n\nPara\n\n<need=3>- item\n\n  description here\n\n<need=3>Term\n\n: def\n\n a │ b <GS>───┼───<GS> 1 │ 2 <US> 3 │ 4 \n"
    );
}

#[test]
fn heading_after_heading() {
    // a heading after a heading needs its lines, and an item which is
    // folded is not kept
    let mut s = settings();
    s.keep.heading_with = 2;
    s.keep.item_with = 1;
    assert_eq!(
        level2(
            "# One\n## Two\n\nline one\nline two\n\n- a long item which is folded\n\n  desc\n\n```\ncode\n```\n\n<p>\n\ntext\n",
            &s
        ),
        "<need=4># One\n<need=3>## Two\n\nline one line two\n\n- a long item which\n  is folded\n\n  desc\n\n```\ncode\n```\n\n<p>\n\ntext\n"
    );
}

#[test]
fn heading_with_table() {
    // the lines of a table joined by GS are as many as are in it
    let mut s = settings();
    s.keep.heading_with = 2;
    s.intact = "table".into();
    assert_eq!(
        level2(TABLE, &s),
        "<need=5># H\n\n a │ b <GS>───┼───<GS> 1 │ 2 <US> 3 │ 4 \n\nafter\n"
    );
}

#[test]
fn table_head() {
    let mut s = settings();
    s.intact = "table".into();
    assert_eq!(s.keep.table, KeepTable::Head);
    s.keep.table = KeepTable::All;
    assert_eq!(
        level2(TABLE, &s),
        "# H\n\n a │ b <GS>───┼───<GS> 1 │ 2 <GS> 3 │ 4 \n\nafter\n"
    );
    s.keep.table = KeepTable::None;
    assert_eq!(
        level2(TABLE, &s),
        "# H\n\n a │ b <US>───┼───<US> 1 │ 2 <US> 3 │ 4 \n\nafter\n"
    );
    s.keep.table = KeepTable::Head;
    s.table_style = TableStyle::ThreeLine;
    assert_eq!(
        level2(TABLE, &s),
        "# H\n\n─────<GS> a  b<GS>── ──<GS> 1  2<US> 3  4<GS>─────\n\nafter\n"
    );
}

#[test]
fn table_rows() {
    let t = "| a | b |\n|---|---|\n| 1 | long words in a cell which wrap |\n| 3 | 4 |\n";
    let mut s = settings();
    // as md.pm without table_cell_mark
    s.table_cell_mark = String::new();
    s.intact = "table".into();
    s.keep.table = KeepTable::Row;
    assert_eq!(
        level2(t, &s),
        " a│ b                   <US>──┼─────────────────────<US> 1│ long words in a cell<GS>  │ which wrap          <US> 3│ 4                   \n"
    );
    s.keep.table = KeepTable::Head;
    assert_eq!(
        level2(t, &s),
        " a│ b                   <GS>──┼─────────────────────<GS> 1│ long words in a cell<GS>  │ which wrap          <US> 3│ 4                   \n"
    );
}

#[test]
fn not_kept() {
    // the defaults keep nothing
    let s = settings();
    assert!(!level2(KEEP, &s).contains('<'));
}
