//! Tests of the interface with values checked with Perl.

use ansitext_color::*;

fn code(spec: &str) -> Result<String, SpecError> {
    ansi_code(spec, &Config::default())
}

#[test]
fn basic() {
    assert_eq!(code("R/W").unwrap(), "\x1b[31;47m");
    assert_eq!(code("_R").unwrap(), "\x1b[58:5:1m");
    assert_eq!(code("~D").unwrap(), "\x1b[21m");
    assert_eq!(code("{CUP(1,2)}").unwrap(), "\x1b[1;2H");
    assert_eq!(code("").unwrap(), "");
    assert!(code("L26").is_err());
}

#[test]
fn default_config() {
    let c = Config::default();
    assert!(c.cumulative);
    assert!(!c.rgb24 && !c.no_color && !c.split_ansi);
}

#[test]
fn from_env() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.to_string())
    };
    assert!(Config::from_env(env(&[("COLORTERM", "truecolor")])).rgb24);
    assert!(Config::from_env(env(&[("COLORTERM", "24bit")])).rgb24);
    assert!(!Config::from_env(env(&[("COLORTERM", "truecolor"), ("ANSICOLOR_RGB24", "0")])).rgb24);
    assert!(Config::from_env(env(&[("NO_COLOR", "")])).no_color);
    assert!(!Config::from_env(env(&[("NO_COLOR", ""), ("ANSICOLOR_NO_NO_COLOR", "1")])).no_color);
    assert!(!Config::from_env(env(&[("ANSICOLOR_NO_CUMULATIVE", "1")])).cumulative);
    assert!(Config::from_env(env(&[("ANSICOLOR_NO_CUMULATIVE", "0")])).cumulative);
    assert_eq!(Config::from_env(env(&[])), Config::default());
}

#[test]
fn csi() {
    assert_eq!(csi_code("CUP", &["1", "2"]).unwrap(), "\x1b[1;2H");
    assert_eq!(csi_code("SGR", &["0"]).unwrap(), "\x1b[m");
    assert_eq!(csi_code("RIS", &[]).unwrap(), "\x1bc");
    assert!(csi_code("FOO", &[]).is_err());
}

fn code24(spec: &str) -> Result<String, SpecError> {
    ansi_code(
        spec,
        &Config {
            rgb24: true,
            ..Config::default()
        },
    )
}

#[test]
fn full_colors() {
    assert_eq!(code("<gray>").unwrap(), "\x1b[38;5;250m");
    assert_eq!(
        code("<DarkSlateGray>").unwrap(),
        code("<dark_slategray>").unwrap()
    );
    assert_eq!(code("<DarkSlateGray>").unwrap(), "\x1b[38;5;23m");
    assert_eq!(code("ff0000").unwrap(), "\x1b[38;5;196m");
    assert_eq!(code24("ff0000").unwrap(), "\x1b[38;2;255;0;0m");
    assert_eq!(code24("#abc").unwrap(), "\x1b[38;2;170;187;204m");
    assert_eq!(code24("<ff0000>").unwrap(), "\x1b[38;2;255;0;0m");
    assert!(code("(256,0,0)").is_err());
    assert!(code("(1.5,2,3)").is_err());
    assert!(code("<nosuch>").is_err());
    assert!(code("#12345").is_err());
}

#[test]
fn numbers_of_256() {
    let gray = Config {
        linear_gray: true,
        ..Config::default()
    };
    assert_eq!(rgb24_number(Rgb(128, 128, 128), &Config::default()), 244);
    assert_eq!(rgb24_number(Rgb(128, 128, 128), &gray), 243);
    assert_eq!(map_256_to_6(255, false), 5);
    assert_eq!(map_256_to_6(74, false), 0);
    assert_eq!(map_256_to_6(75, false), 1);
    assert_eq!(map_256_to_6(51, true), 1);
    assert_eq!(color_name("Gray"), Some(Rgb(190, 190, 190)));
    assert_eq!(color_name("nosuch"), None);
}

#[test]
fn out_of_range() {
    for spec in [
        "hsl(720,200,-5)",
        "<red>=y150",
        "<red>*l1000",
        "<red>%h99999",
        "<red>-y1000",
        "lab(100,500,-500)",
    ] {
        let c = color_object(spec).unwrap_or_else(|e| panic!("{spec}: {e}"));
        let _ = c; // every component of Rgb is in 0..=255 by its type
        assert!(code(spec).is_ok(), "{spec}");
    }
    assert!(color_object("R").is_err());
    assert!(color_object("<red>+x10").is_err());
}

#[test]
fn color_spaces() {
    // a negative hue is taken as it is (Perl drops the minus)
    assert_eq!(code24("hsl(-30,50,50)").unwrap(), "\x1b[38;2;191;64;128m");
    assert_eq!(code24("hsl(330,50,50)").unwrap(), "\x1b[38;2;191;64;128m");
    assert!(code("hsl(1.5,50,50)").is_err());
    // the hue of the gray from out of the gamut, as Graphics::ColorObject
    assert_eq!(color_object("<yellow>+r87+G").unwrap(), Rgb(31, 31, 31));
    assert_eq!(color_object("<red>=y30").unwrap(), Rgb(145, 9, 1));
}

#[test]
fn background() {
    assert!(has_background("\x1b[31;47m"));
    assert!(has_background("\x1b[48:5:224m"));
    assert!(has_background("\x1b[101m"));
    assert!(!has_background("\x1b[31;49m"));
    assert!(!has_background("\x1b[38;2;255;0;0m"));
    assert!(!has_background("\x1b[38;5;48m"));
    assert!(has_background("\x1b[38;5;1;41m"));
}

#[test]
fn painting() {
    let cfg = Config::default();
    let p = Painter::new("R", &cfg).unwrap();
    assert_eq!(p.paint("1\n2\n"), "\x1b[31m1\x1b[m\n\x1b[31m2\x1b[m\n");
    assert_eq!(p.paint(""), "");
    assert_eq!(
        ansitext_color("R/W", "a", &cfg).unwrap(),
        "\x1b[31;47ma\x1b[m\x1b[K"
    );
    let off = Config {
        no_color: true,
        ..Config::default()
    };
    assert_eq!(ansitext_color("R", "a\n", &off).unwrap(), "a\n");
    assert!(Painter::new("L26", &cfg).is_err());
}

#[test]
fn painting_is_linear() {
    let text = "abc\x1b[mdef\n".repeat(1 << 20 >> 4);
    for cumulative in [true, false] {
        let cfg = Config {
            cumulative,
            ..Config::default()
        };
        for spec in ["R", "R/W", "DE"] {
            let p = Painter::new(spec, &cfg).unwrap();
            let t = std::time::Instant::now();
            let out = p.paint(&text);
            assert!(out.len() > text.len());
            assert!(
                t.elapsed().as_secs_f64() < 1.0,
                "{spec} {cumulative}: {:?}",
                t.elapsed()
            );
        }
    }
}

/// The SGR parameters of the sequences, in a set.
#[cfg(feature = "anstyle")]
fn sgr_set(s: &str) -> std::collections::BTreeSet<String> {
    let mut set = std::collections::BTreeSet::new();
    for seq in s.split("\x1b[").filter(|x| !x.is_empty()) {
        let body = seq.strip_suffix('m').expect("SGR");
        let p: Vec<&str> = body.split(';').collect();
        let mut i = 0;
        while i < p.len() {
            let n = match (p[i], p.get(i + 1)) {
                ("38" | "48", Some(&"5")) => 3,
                ("38" | "48", Some(&"2")) => 5,
                _ => 1,
            };
            set.insert(p[i..i + n].join(";"));
            i += n;
        }
    }
    set
}

#[cfg(feature = "anstyle")]
#[test]
fn anstyle() {
    let cfg = Config::default();
    let cfg24 = Config {
        rgb24: true,
        ..Config::default()
    };
    for (spec, cfg) in [
        ("R/W", &cfg),
        ("DUIb/544", &cfg),
        ("<red>/L10", &cfg),
        ("<red>/(1,2,3)", &cfg24),
        ("SHXFP", &cfg),
    ] {
        let style = to_anstyle(spec, cfg)
            .unwrap()
            .unwrap_or_else(|| panic!("{spec}"));
        assert_eq!(
            sgr_set(&style.render().to_string()),
            sgr_set(&ansi_code(spec, cfg).unwrap()),
            "{spec}"
        );
    }
    let ul = to_anstyle("_R", &cfg).unwrap().unwrap();
    assert_eq!(
        ul.get_underline_color(),
        Some(anstyle::Ansi256Color(1).into())
    );
    for spec in ["DE", "{CUP(1,2)}", "V:5:1", "~D", "Z", "R/T", "U:3", "Q"] {
        assert_eq!(to_anstyle(spec, &cfg).unwrap(), None, "{spec}");
    }
    assert!(to_anstyle("L26", &cfg).is_err());
}

#[test]
fn types_are_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Config>();
    check::<SpecError>();
    check::<Rgb>();
    check::<Pair>();
    check::<Painter>();
}

#[test]
fn review_fixes() {
    // names are ASCII word characters only
    assert!(code("<red²>").is_err());
    assert!(code("<re\u{301}d>").is_err());
    // the saturation and the lightness of hsl() are in 0..=100
    assert_eq!(
        code24("hsl(0,-50,50)").unwrap(),
        code24("hsl(0,0,50)").unwrap()
    );
    assert_eq!(code24("hsl(0,100,-50)").unwrap(), "\x1b[38;2;0;0;0m");
    // large amounts are reduced by the modulus, as Perl does
    assert_eq!(code24("<red>+h1000000020").unwrap(), "\x1b[38;2;250;0;250m");
    assert_eq!(code24("<red>+r1000000020").unwrap(), "\x1b[38;2;248;0;194m");
    assert_eq!(code24("<red>%l1000000020").unwrap(), "\x1b[38;2;255;97;97m");
    assert_eq!(
        code24("hsl(1000000020,50,50)").unwrap(),
        "\x1b[38;2;191;64;191m"
    );
    // numbers too large for i64 are out of range
    let e = code("lab(50,99999999999999999999,0)").unwrap_err();
    assert!(e.reason.contains("out of range"), "{e}");
}

#[test]
fn luminance_of_lab() {
    // the values of the luminance of Term::ANSIColor::Concise
    for (spec, l) in [
        ("#000000", 0.0),
        ("#ffffff", 100.0),
        ("#1e4d2b", 28.0),
        ("#808080", 53.0),
        ("#777777", 50.0),
        ("#767676", 49.0),
    ] {
        assert_eq!(luminance(color_object(spec).unwrap()), l, "{spec}");
    }
}

// the reason of an unknown CSI name is said once
#[test]
fn unknown_csi_name() {
    let e = code("{FOO}").unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"color spec error: unknown ANSI name: "FOO": "{FOO}""#
    );
}
