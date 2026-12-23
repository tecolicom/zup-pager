//! Tests of the interface with values checked with Perl.

use ansi_color::*;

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
