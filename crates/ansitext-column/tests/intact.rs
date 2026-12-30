//! need=N, --intact and --pages, as App-ansicolumn 2.01 lays them out
//! (the expected panes are those of ansicolumn -C2 -w20 --height 5)

use ansitext_column::*;

fn panes(text: &str, s: &Settings) -> Vec<Vec<String>> {
    let l = layout(vec![Document::new("-", text, true)], s).unwrap();
    let lines: Vec<String> = l.groups[0].columns[0]
        .lines
        .iter()
        .map(|l| l.trim_end().to_string())
        .collect();
    lines.chunks(s.height).map(<[String]>::to_vec).collect()
}

fn settings() -> Settings {
    Settings {
        width: 20,
        panes: Some(2),
        height: 5,
        ..Settings::default()
    }
}

#[test]
fn need_moves_to_next_pane() {
    let p = panes("1\n2\n3\n\x1b]2674;need=3\x1b\\4\n5\n6\n", &settings());
    assert_eq!(p, [vec!["1", "2", "3", "", ""], vec!["4", "5", "6"]]);
}

#[test]
fn need_which_fits_stays() {
    let p = panes("1\n\x1b]2674;need=3\x1b\\2\n3\n4\n5\n6\n", &settings());
    assert_eq!(p, [vec!["1", "2", "3", "4", "5"], vec!["6"]]);
}

#[test]
fn need_of_folded_lines() {
    // a line folded into two needs one more (ansicolumn --pane-width 9
    // --linestyle=wrap)
    let s = Settings {
        linestyle: LineStyle::Wrap,
        pane_width: Some(9),
        ..settings()
    };
    let p = panes("1\n2\n3\n4\n\x1b]2674;need=1\x1b\\aaaaaaaaaaaaaa\n", &s);
    assert_eq!(
        p,
        [vec!["1", "2", "3", "4", ""], vec!["aaaaaaaaa", "aaaaa"]]
    );
    let p = panes("1\n2\n3\n4\naaaaaaaaaaaaaa\n", &s);
    assert_eq!(p, [vec!["1", "2", "3", "4", "aaaaaaaaa"], vec!["aaaaa"]]);
}

#[test]
fn intact_group() {
    let s = Settings {
        intact: true,
        ..settings()
    };
    let p = panes("1\n2\n3\na\x1db\x1dc\n4\n", &s);
    assert_eq!(p, [vec!["1", "2", "3", "", ""], vec!["a", "b", "c", "4"]]);
}

#[test]
fn intact_lines_are_not_a_group() {
    let s = Settings {
        intact: true,
        ..settings()
    };
    let p = panes("1\n2\n3\na\x1fb\x1fc\n4\n", &s);
    assert_eq!(p, [vec!["1", "2", "3", "a", "b"], vec!["c", "4"]]);
}

#[test]
fn not_intact() {
    // the separators stay in the lines
    let p = panes("a\x1db\n", &settings());
    assert_eq!(p, [vec!["a\x1db"]]);
}

#[test]
fn need_too_large() {
    // a need larger than a pane does not move the line, and does not
    // overflow
    let s = Settings {
        linestyle: LineStyle::Wrap,
        pane_width: Some(9),
        ..settings()
    };
    for n in ["18446744073709551615", "99999999999999999999999"] {
        let text = format!("x\n\x1b]2674;need={n}\x1b\\aaaaaaaaaaaaaa\nz\n");
        let p = panes(&text, &s);
        assert_eq!(p, [vec!["x", "aaaaaaaaa", "aaaaa", "z"]], "{n}");
    }
}
