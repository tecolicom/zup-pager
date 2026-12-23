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
