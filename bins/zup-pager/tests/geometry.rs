//! The width inside a pane, as nup --geometry tells it

use ansitext_color::Config;
use ansitext_column::geometry;
use ansitext_tools::column_opts::{Action, parse_column_opts};

/// The panes and the span for the options nup gives ansicolumn
fn geo(width: usize, pane: Option<usize>, bs: &str) -> (usize, usize) {
    let cols = pane.unwrap_or((width / 85).max(1));
    let args: Vec<String> = [
        format!("--bs={bs}"),
        "--cm=BORDER=L13".into(),
        "-DBP".into(),
        format!("-w{width}"),
        format!("-C{cols}"),
    ]
    .into();
    let (Action::Run(o), _) = parse_column_opts(args, (width, 24)).unwrap() else {
        panic!()
    };
    let s = o.settings(1, &Config::default()).unwrap();
    let g = geometry(&s, 0).unwrap();
    (g.panes, g.span)
}

#[test]
fn spans_of_nup() {
    // (width, --pane, --bs, panes, span) from nup --geometry
    #[rustfmt::skip]
    let cases = [
        (80, None, "heavy-box", 1, 76), (80, None, "frame:cb", 1, 78),
        (80, Some(3), "heavy-box", 3, 22), (80, Some(3), "frame:cb", 3, 24),
        (85, None, "heavy-box", 1, 81), (85, None, "frame:cb", 1, 83),
        (85, Some(3), "heavy-box", 3, 24), (85, Some(3), "frame:cb", 3, 25),
        (120, None, "heavy-box", 1, 116), (120, None, "frame:cb", 1, 118),
        (120, Some(3), "heavy-box", 3, 36), (120, Some(3), "frame:cb", 3, 37),
        (170, None, "heavy-box", 2, 81), (170, None, "frame:cb", 2, 82),
        (170, Some(1), "heavy-box", 1, 166), (170, Some(1), "frame:cb", 1, 168),
        (170, Some(3), "heavy-box", 3, 52), (170, Some(3), "frame:cb", 3, 54),
        (200, None, "heavy-box", 2, 96), (200, None, "frame:cb", 2, 97),
        (200, Some(1), "heavy-box", 1, 196), (200, Some(1), "frame:cb", 1, 198),
        (200, Some(3), "heavy-box", 3, 62), (200, Some(3), "frame:cb", 3, 64),
        (256, None, "heavy-box", 3, 81), (256, None, "frame:cb", 3, 82),
        (256, Some(1), "heavy-box", 1, 252), (256, Some(1), "frame:cb", 1, 254),
    ];
    for (w, p, bs, panes, span) in cases {
        assert_eq!(geo(w, p, bs), (panes, span), "-w{w} --pane={p:?} --bs={bs}");
    }
}
