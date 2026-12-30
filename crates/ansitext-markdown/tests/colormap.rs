//! The colors of the labels, as md.pm gives them

use ansitext_markdown::{Colormap, Mode};

#[test]
fn light_defaults() {
    let c = Colormap::new(Mode::Light, None);
    assert_eq!(c.get("h1"), Some("L25D/<RoyalBlue>=y25;E"));
}

#[test]
fn dark_defaults() {
    let c = Colormap::new(Mode::Dark, None);
    assert_eq!(c.get("h1"), Some("L00D/<RoyalBlue>=y80;E"));
    assert_eq!(c.get("code_block"), Some("/L03;E"));
}

#[test]
fn base_name() {
    let c = Colormap::new(Mode::Light, None);
    assert_eq!(c.get("code_info"), Some("<RoyalBlue>=y70"));
}

#[test]
fn bare_base_color() {
    let c = Colormap::new(Mode::Light, Some("Coral"));
    assert_eq!(c.get("h6"), Some("<Coral>=y25D"));
    let c = Colormap::new(Mode::Dark, Some("Coral"));
    assert_eq!(c.get("h6"), Some("<Coral>=y80D"));
    let c = Colormap::new(Mode::Light, Some("#123456"));
    assert_eq!(c.get("h6"), Some("#123456D"));
}

#[test]
fn append() {
    let mut c = Colormap::new(Mode::Light, None);
    c.set("h1", "+;U").unwrap();
    assert_eq!(c.get("h1"), Some("L25D/<RoyalBlue>=y25;E;U"));
    c.set("h2", "${base}R").unwrap();
    assert_eq!(c.get("h2"), Some("<RoyalBlue>=y25R"));
}

#[test]
fn mark_fallback() {
    let mut c = Colormap::new(Mode::Light, None);
    assert_eq!(c.mark("bold_mark"), Some("L18"));
    c.set("emphasis_mark", "R").unwrap();
    assert_eq!(c.mark("bold_mark"), Some("R"));
    c.set("bold_mark", "B").unwrap();
    assert_eq!(c.mark("bold_mark"), Some("B"));
}

#[test]
fn hide_and_errors() {
    let mut c = Colormap::new(Mode::Light, None);
    c.set("link_mark", "hide").unwrap();
    assert_eq!(c.get("link_mark"), Some("hide"));
    assert!(c.set("h1", "NoSuchColor!").is_err());
    assert!(c.set("no_such_label", "R").is_err());
}
