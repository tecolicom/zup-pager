//! Tests of the RPN, with the values of Getopt::EX::RPN.

use getopt_ex::rpn::rpn_calc;

#[test]
fn values() {
    let r = rpn_calc(160.0, "85/,DUP,1,GE,EXCH,1,IF", 80.0, 24.0).unwrap();
    assert!((r - 160.0 / 85.0).abs() < 1e-12);
    assert_eq!(
        rpn_calc(60.0, "85/,DUP,1,GE,EXCH,1,IF", 80.0, 24.0),
        Some(1.0)
    );
    assert_eq!(rpn_calc(100.0, "2/", 80.0, 24.0), Some(50.0));
    assert_eq!(rpn_calc(0.0, "POP,WIDTH,2,/", 80.0, 24.0), Some(40.0));
    assert_eq!(rpn_calc(0.0, "pop height 1 -", 80.0, 24.0), Some(23.0));
    assert_eq!(rpn_calc(24.0, "dup2%-2/", 80.0, 24.0), Some(12.0));
    assert_eq!(rpn_calc(7.0, "3,MOD", 80.0, 24.0), Some(1.0));
    assert_eq!(rpn_calc(2.0, "3,POW,SQRT,INT", 80.0, 24.0), Some(2.0));
    assert_eq!(rpn_calc(5.0, "3,MIN,4,MAX", 80.0, 24.0), Some(4.0));
    // GE is >= and GT is >, but > is >= and >= is >, as in Math::RPN
    assert_eq!(rpn_calc(1.0, "1,GE", 80.0, 24.0), Some(1.0));
    assert_eq!(rpn_calc(1.0, "1,GT", 80.0, 24.0), Some(0.0));
    assert_eq!(rpn_calc(1.0, "1,>", 80.0, 24.0), Some(1.0));
    assert_eq!(rpn_calc(1.0, "1,>=", 80.0, 24.0), Some(0.0));
}

#[test]
fn invalid() {
    assert_eq!(rpn_calc(1.0, "+", 80.0, 24.0), None);
    assert_eq!(rpn_calc(1.0, "2", 80.0, 24.0), None);
    assert_eq!(rpn_calc(1.0, "2,-", 80.0, 24.0), None);
    assert_eq!(rpn_calc(1.0, "0,/", 80.0, 24.0), None);
    assert_eq!(rpn_calc(1.0, "SIN", 80.0, 24.0), None);
    // i64::MIN % -1, without a panic
    assert_eq!(
        rpn_calc(0.0, "POP,0,99999999999999999999,-,0,1,-,%", 80.0, 24.0),
        Some(0.0)
    );
}
