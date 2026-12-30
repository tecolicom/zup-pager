//! Tests of the definitions which ansicolumn has.

use ansitext_tools::default_rc;
use getopt_ex::rc::Rc;

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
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
