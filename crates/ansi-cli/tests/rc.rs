//! Tests of the rc files and the expansion of the options.

use ansi_cli::default_rc;
use ansi_cli::rc::Rc;

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

const USER: &str = "\
option default --runin=4 --filename
# a comment
option default --runin=4 --runout=4 --filename --fillup-str=~ --bs=frame:cb
option --cv -DP -C 85/,DUP,1,GE,EXCH,1,IF
define X Y
";

#[test]
fn last_default_wins() {
    let rc = Rc::parse(USER);
    assert_eq!(
        rc.expand(v(&["-D", "f"])).unwrap(),
        v(&[
            "--runin=4",
            "--runout=4",
            "--filename",
            "--fillup-str=~",
            "--bs=frame:cb",
            "-D",
            "f"
        ])
    );
    assert_eq!(rc.ignored(), ["define X Y"]);
}

#[test]
fn option_names() {
    let rc = Rc::parse(USER);
    assert_eq!(
        rc.expand(v(&["--cv", "f"])).unwrap()[5..],
        v(&["-DP", "-C", "85/,DUP,1,GE,EXCH,1,IF", "f"])
    );
    // not after --
    let out = rc.expand(v(&["--", "--cv"])).unwrap();
    assert_eq!(out[5..], v(&["--", "--cv"]));
}

#[test]
fn builtin_boards() {
    let rc = Rc::parse("").with(Rc::parse(default_rc::ANSICOLUMN));
    assert_eq!(
        rc.expand(v(&["--white-board", "f"])).unwrap(),
        v(&["--bs=inner-box", "--cm=BORDER=ZL24,TEXT=000/L24", "f"])
    );
    assert_eq!(
        rc.expand(v(&["--green-board"])).unwrap(),
        v(&[
            "--bs=inner-box",
            "--cm=BORDER=Z(30,77,43),TEXT=555/(30,77,43)"
        ])
    );
    // the user's definition comes first
    let rc = Rc::parse("option --white-board -B").with(Rc::parse(default_rc::ANSICOLUMN));
    assert_eq!(rc.expand(v(&["--white-board"])).unwrap(), v(&["-B"]));
}

#[test]
fn name_and_value() {
    let rc = Rc::parse("option --x --y=$<1>z\n");
    // --x=a is taken as --x a
    assert_eq!(
        rc.expand(v(&["--x=a", "b"])).unwrap(),
        v(&["--y=az", "a", "b"])
    );
    let rc = Rc::parse("option --two $<shift>,$<shift>\n");
    assert_eq!(
        rc.expand(v(&["--two", "a", "b", "c"])).unwrap(),
        v(&["a,b", "c"])
    );
    let rc = Rc::parse("option --q 'a b' \"c d\" e\\ f\n");
    assert_eq!(rc.expand(v(&["--q"])).unwrap(), v(&["a b", "c d", "e f"]));
}

#[test]
fn errors() {
    let rc = Rc::parse("option --loop --loop\n");
    assert!(rc.expand(v(&["--loop"])).is_err());
    let rc = Rc::parse("option --m $<move>\n");
    assert!(rc.expand(v(&["--m"])).is_err());
    let rc = Rc::parse("option --m -Mfoo\n");
    assert!(rc.expand(v(&["--m"])).is_err());
}

#[test]
fn rc_file_places() {
    let dir = std::env::temp_dir().join(format!("ansi-cli-rc-{}", std::process::id()));
    let xdg = dir.join("xdg");
    std::fs::create_dir_all(xdg.join("ansicolumn")).unwrap();
    std::fs::write(dir.join(".ansicolumnrc"), "option default --home\n").unwrap();
    let env = |pairs: Vec<(&'static str, String)>| {
        move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.clone())
    };
    let home = dir.to_str().unwrap().to_string();
    let x = xdg.to_str().unwrap().to_string();
    let load =
        |e: Vec<(&'static str, String)>| Rc::load("ansicolumn", env(e)).expand(vec![]).unwrap();
    assert_eq!(load(vec![("HOME", home.clone())]), ["--home"]);
    std::fs::write(xdg.join("ansicolumnrc"), "option default --xdg-top\n").unwrap();
    assert_eq!(
        load(vec![("HOME", home.clone()), ("XDG_CONFIG_HOME", x.clone())]),
        ["--xdg-top"]
    );
    std::fs::write(
        xdg.join("ansicolumn/ansicolumnrc"),
        "option default --xdg\n",
    )
    .unwrap();
    assert_eq!(
        load(vec![("HOME", home.clone()), ("XDG_CONFIG_HOME", x.clone())]),
        ["--xdg"]
    );
    for no in ["1", "*", "nup ansicolumn", "nup,ansicolumn"] {
        let e = vec![
            ("HOME", home.clone()),
            ("XDG_CONFIG_HOME", x.clone()),
            ("GETOPTEX_NO_USER_SETTINGS", no.to_string()),
        ];
        assert!(load(e).is_empty(), "{no}");
    }
    let e = vec![
        ("HOME", home.clone()),
        ("XDG_CONFIG_HOME", x.clone()),
        ("GETOPTEX_NO_USER_SETTINGS", "nup".into()),
    ];
    assert_eq!(load(e), ["--xdg"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
