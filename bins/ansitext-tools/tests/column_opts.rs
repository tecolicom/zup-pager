//! Tests of the options of ansicolumn.

use ansitext_column::{Fillup, LineStyle};
use ansitext_tools::column_opts::{Action, ColumnOpts, parse_column_opts};

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

fn opts(args: &[&str]) -> (ColumnOpts, Vec<String>) {
    match parse_column_opts(v(args), (80, 24)).unwrap() {
        (Action::Run(o), files) => (*o, files),
        _ => panic!("not run"),
    }
}

fn settings(args: &[&str]) -> ansitext_column::Settings {
    let (o, files) = opts(args);
    o.settings(files.len(), &Default::default()).unwrap()
}

#[test]
fn bundles() {
    let (o, files) = opts(&["-DBP", "f"]);
    assert!(o.document && o.border.is_some());
    assert_eq!(o.page, Some(0));
    assert_eq!(files, ["f"]);
    assert_eq!(opts(&["-P20"]).0.page, Some(20));
    assert_eq!(opts(&["-P", "20"]).0.page, Some(20));
    assert_eq!(opts(&["-P", "f"]).1, ["f"]);
    assert_eq!(opts(&["-DBP", "--no-page"]).0.page, None);
    assert_eq!(opts(&["-w=2/"]).0.width, Some(40));
    assert_eq!(opts(&["-w", "100"]).0.width, Some(100));
    assert_eq!(opts(&["-C", "85/,DUP,1,GE,EXCH,1,IF"]).0.pane, Some(1));
    assert_eq!(opts(&["f", "-w50", "g"]).1, ["f", "g"]);
    assert_eq!(opts(&["--", "-w50"]).1, ["-w50"]);
    assert_eq!(
        opts(&["--fillup-str=~", "--filename-format", "%s:"])
            .0
            .filename_format,
        "%s:"
    );
}

#[test]
fn errors() {
    let err = |a: &[&str]| parse_column_opts(v(a), (80, 24)).err().unwrap();
    let e = err(&["--table-align"]);
    assert_eq!(e.status, 2);
    assert!(e.message.contains("not supported"), "{}", e.message);
    assert_eq!(err(&["--pane-osc"]).status, 2);
    assert_eq!(err(&["--nosuch"]).status, 2);
    assert_eq!(err(&["--linestyle=bad"]).status, 2);
    assert!(err(&["-w", "x/y"]).message.contains("invalid width"));
    let (o, files) = opts(&["--bs=nosuch", "-B"]);
    let e = o.settings(files.len(), &Default::default()).unwrap_err();
    assert_eq!(e.message, "nosuch: Unknown style.");
    assert_eq!(e.status, 255);
    let (o, _) = opts(&["--inset=x", "-B"]);
    assert_eq!(
        o.settings(1, &Default::default()).unwrap_err().message,
        "x: Invalid inset."
    );
    // not more than a terminal can have
    let (o, _) = opts(&["--inset=0,0,18446744073709551615,0", "-B"]);
    assert_eq!(
        o.settings(1, &Default::default()).unwrap_err().message,
        "0,0,18446744073709551615,0: Invalid inset."
    );
}

#[test]
fn setup() {
    let s = settings(&["-DBP", "-w160", "-C2"]);
    assert_eq!(s.height, 23);
    assert_eq!(s.linestyle, LineStyle::Wrap);
    assert_eq!(s.fillup, Fillup::Pane);
    assert!(s.widen && !s.white_space && !s.isolation);
    let l = ansitext_column::layout(vec![ansitext_column::Document::new("a", "x\n", true)], &s)
        .unwrap();
    assert_eq!((l.span, l.panes), (76, 2));
    // two files are side by side, with the border
    let s = settings(&["a", "b"]);
    assert!(s.parallel && s.border.is_some() && s.widen);
    let s = settings(&["--linestyle=wordwrap"]);
    assert_eq!(s.fold.boundary, ansitext::Boundary::Word);
    let s = settings(&["-F", "--fillup-str=~"]);
    assert_eq!((s.fillup, s.fillup_str.as_str()), (Fillup::Pane, "~"));
    let s = settings(&["-D", "--white-space", "--runlen=0"]);
    assert!(s.white_space);
    assert_eq!((s.fold.runin, s.fold.runout), (0, 0));
    assert_eq!(settings(&[]).width, 80);
}

#[test]
fn colormap() {
    let s = settings(&["--cm=BORDER=R,TEXT=G", "--cm", "BORDER_LABEL=B"]);
    assert_eq!(s.colors.border.unwrap().paint("x"), "\x1b[31mx\x1b[m");
    assert_eq!(s.colors.text.unwrap().paint("x"), "\x1b[32mx\x1b[m");
    assert!(s.colors.border_label.is_some());
}
