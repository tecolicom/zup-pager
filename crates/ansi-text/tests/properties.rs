//! What holds for any input.

use ansi_text::*;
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
        (tabstop, prefix) in (1usize..9, prop::sample::select(vec!["", "", ">", "> ", "    ", "漢", "\x1b[1m>\x1b[m"])),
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
        let limit = text.len() * options.tabstop.max(2) + 1;
        let folder = Folder::new(options).unwrap();
        prop_assert!(folder.chops(&text).take(limit + 1).count() <= limit);
        folder.fold(&text);
        let o = folder.options();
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
        let broken = strip_sequences(&text).contains(|c| c == '\x1b' || ('\u{80}'..='\u{9f}').contains(&c))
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
    let options = FoldOptions {
        boundary: Boundary::Word,
        linebreak: Linebreak {
            runin: true,
            runout: true,
        },
        trim: true,
        ..FoldOptions::new(Width::Columns(72))
    };
    let folder = Folder::new(options).unwrap();
    let time = |bytes: usize| {
        let text = sentence.repeat(bytes / sentence.len());
        (0..5)
            .map(|_| {
                let start = Instant::now();
                assert!(folder.chops(&text).count() > bytes / 200);
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (small, large) = (time(250_000), time(1_000_000));
    eprintln!("250KB {small:?}, 1MB {large:?}");
    assert!(large < small * 8);
}
