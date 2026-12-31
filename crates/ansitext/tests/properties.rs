//! What holds for any input.

use ansitext::*;
use proptest::prelude::*;
use std::time::Instant;

/// Text likely to be hard: characters of all kinds, sequences, and pieces
/// of sequences.
fn text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(vec![
            "a",
            "bc",
            "0",
            " ",
            "  ",
            "あ",
            "漢",
            "ー",
            "、",
            "。",
            "「",
            "」",
            "(",
            ")",
            "é",
            "e\u{301}",
            "か\u{309a}",
            "가",
            "α",
            "\u{2764}\u{fe0f}",
            "\u{1f468}\u{200d}\u{1f469}",
            "\u{1f44d}\u{1f3fd}",
            "\u{1f1ef}\u{1f1f5}",
            "\u{8}",
            "_\u{8}_",
            "漢\u{8}\u{8}漢",
        ]),
        prop::sample::select(vec![
            "\x1b[31m",
            "\x1b[1;38;5;9m",
            "\x1b[m",
            "\x1b[0m",
            "\x1b[39m",
            "\x1b[K",
            "\x1b[2C",
            "\x1b]8;;http://x\x1b\\",
            "\x1b]8;;\x1b\\",
            "\x1b]0;t\x07",
            "\x1bPq\x1b\\",
            "\x1b",
            "\x1b[",
            "\x1b[3",
            "\x1b]",
            "\x1b[?1m",
            "\u{9b}",
            "\u{9d}",
            "\u{9c}",
        ]),
        prop::sample::select(vec![
            "\t", "\n", "\r", "\r\n", "\x0c", "\x0b", "\0", "\u{2028}", "\u{2029}",
        ]),
    ];
    prop_oneof![
        3 => prop::collection::vec(piece, 0..40).prop_map(|v| v.concat()),
        1 => any::<String>(),
    ]
}

prop_compose! {
    fn settings()(
        columns in 1usize..20, unlimited in prop::bool::weighted(0.05),
        margin in 0usize..3,
        flags in any::<[bool; 6]>(),
        boundary in prop::sample::select(vec![Boundary::None, Boundary::Word, Boundary::Space]),
        (runin, runout) in (0usize..5, 0usize..5),
        (tabstop, prefix) in (1usize..9, prop::sample::select(vec!["", "", ">", "> ", "    ", "漢", "\x1b[1m>\x1b[m", "\x1b[38;5;9m|", "\t", "0"])),
        wide in any::<bool>(), discard in any::<[bool; 3]>(),
        linebreak in any::<[bool; 2]>(),
    ) -> FoldOptions {
        let mut o = FoldOptions::new(if unlimited { Width::Unlimited } else { Width::Columns(columns + margin) });
        o.margin = margin;
        [o.padding, o.trim, o.expand, o.splitwide, _, _] = flags;
        o.boundary = boundary;
        (o.runin, o.runout, o.tabstop) = (runin, runout, tabstop);
        o.prefix = prefix.into();
        o.ambiguous = if wide { Ambiguous::Wide } else { Ambiguous::Narrow };
        o.linebreak = Linebreak { runin: linebreak[0], runout: linebreak[1] };
        o.discard = Discard { el: discard[0], osc: discard[1], control: discard[2] };
        o
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..Default::default() })]

    #[test]
    fn always_ends(text in text(), options in settings()) {
        // a tab makes no more lines than its columns
        let limit = text.len() * options.tabstop.max(2) + 20;
        let folder = Folder::new(options).unwrap();
        let lines: Vec<_> = folder.chops(&text).take(limit + 1).collect();
        prop_assert!(lines.len() <= limit);
        // An error only if the prefix leaves no room.  The Perl version
        // dies, too, when the prefix is changed in the line: a tab in it is
        // expanded, and a reset at the end is put after a form feed.
        let o = folder.options();
        let prefix = display_width(&o.prefix, o.ambiguous, Some(o.tabstop));
        let has_room = match o.width {
            // a wide character needs two columns
            Width::Columns(width) => width - o.margin > prefix + 2,
            Width::Unlimited => true,
        };
        let odd = o.prefix.contains('\t') || o.prefix.ends_with("\x1b[m") && text.contains('\x0c');
        if has_room && !odd {
            prop_assert!(lines.iter().all(Result::is_ok), "{:?}", lines.last());
        }
        folder.fold(&text);
        display_width(&text, o.ambiguous, Some(o.tabstop));
    }

    #[test]
    fn joined_lines_are_the_text(text in text(), options in settings()) {
        let options = FoldOptions {
            padding: false, trim: false, prefix: String::new(), expand: false, splitwide: false,
            discard: Discard::default(), ..options
        };
        let folder = Folder::new(options).unwrap();
        let joined: String = folder.chops(&text).map(|l| l.unwrap().text).collect();
        // a reset is put after the sequences which follow it
        let restored = tokens(&text).any(|t| {
            matches!(t, Token::Seq(SeqKind::Reset | SeqKind::Color | SeqKind::Erase | SeqKind::Osc, _))
        });
        // Broken sequences, and SGR such as ESC[?1m, are folded as text.
        // The reset put in the middle of one cannot be told from it.
        // So are C1 controls, unless they are at the head when they are
        // read.  A sequence after a backspace is taken as struck over.
        let broken = strip_sequences(&text).contains('\x1b')
            || text.contains(|c| ('\u{80}'..='\u{9f}').contains(&c))
            || text.contains("\x08\x1b")
            || tokens(&text).any(|t| matches!(t, Token::Seq(SeqKind::OtherCsi, s) if s.ends_with('m')));
        if !restored {
            prop_assert_eq!(&joined, &text);
        } else if !broken {
            prop_assert_eq!(strip_sequences(&joined), strip_sequences(&text));
        }
    }

    #[test]
    fn ascii_is_within_the_width(text in "[ -~]{0,80}", options in settings()) {
        let options = FoldOptions {
            linebreak: Linebreak::default(), prefix: String::new(), ..options
        };
        let Width::Columns(width) = options.width else { return Ok(()) };
        let folder = Folder::new(options).unwrap();
        for line in folder.chops(&text) {
            let line = line.unwrap();
            prop_assert!(line.width <= width);
            prop_assert_eq!(line.width.max(line.text.len()), line.text.len());
        }
    }
}

/// cargo test --release -- --ignored
#[test]
#[ignore = "takes time, and is for the release build"]
fn long_line_is_linear() {
    let sentence =
        "The quick brown fox jumps over the lazy dog. 吾輩は猫である。「名前」はまだ無い。";
    let folder = |boundary, prefix: &str| {
        Folder::new(FoldOptions {
            boundary,
            linebreak: Linebreak {
                runin: true,
                runout: true,
            },
            trim: true,
            padding: true,
            prefix: prefix.into(),
            ..FoldOptions::new(Width::Columns(72))
        })
        .unwrap()
    };
    let (word, space) = (
        folder(Boundary::Word, ""),
        folder(Boundary::Space, "\x1b[31m>\x1b[m "),
    );
    let mut failed = vec![];
    // the last one is put once, at the end
    for (unit, last) in [
        (sentence, ""),
        ("a", ""),
        ("é", ""),
        ("漢", ""),
        ("a\x08a", ""),
        ("e\u{301}", ""),
        ("\u{301}", "a"),
        ("\u{1f468}\u{200d}", ""),
        ("a.", ""),
        ("1,", "a"),
        ("\u{a0}a", ""),
        ("。\u{a0}", "a"),
        ("\u{2060}", "a"),
        ("\u{e31}", "\u{a0}"),
        (".\u{e31}", "a"),
        ("\x1b", "a"),
        ("\x1b", ""),
        ("\x1b[", "a"),
        ("\x1b]", "a"),
        ("\x1b]a", ""),
        ("\u{9d}", "a"),
        ("\x1b[K", "a"),
        ("\x1b[K\x1b[m", "a"),
        ("\x1b[2C", "a"),
        ("\x0c\x1b[1m", ""),
        ("\x0c", "a"),
        ("\ra", ""),
        ("\t", ""),
        ("(", ""),
        ("。", ""),
        (" ", "a"),
    ] {
        for (name, folder) in [("word", &word), ("space", &space)] {
            let time = |bytes: usize| {
                let text = unit.repeat(bytes / unit.len()) + last;
                let run = || {
                    let start = Instant::now();
                    folder.chops(&text).for_each(|l| drop(l.unwrap()));
                    start.elapsed()
                };
                (0..3).map(|_| run()).min().unwrap()
            };
            let (small, large) = (time(20_000), time(160_000));
            // 8 times the size: 64 times if it were quadratic
            if large > small * 24 && large.as_millis() > 5 {
                failed.push(format!("{unit:?} {name}: {small:?} {large:?}"));
            }
            if unit == sentence {
                eprintln!("{name}: 1MB {:?}", time(1_000_000));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

// Perl's \h: the spaces and the tab, not the ends of lines
#[test]
fn horizontal_space() {
    for c in [' ', '\t', '\u{a0}', '\u{2003}', '\u{3000}'] {
        assert!(ansitext::is_hspace(c), "{c:?}");
    }
    for c in [
        '\n', '\x0b', '\x0c', '\r', '\u{85}', '\u{2028}', '\u{2029}', 'x', '\u{200b}',
    ] {
        assert!(!ansitext::is_hspace(c), "{c:?}");
    }
}
