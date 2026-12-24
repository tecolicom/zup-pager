//! Reverse Polish notation, as Getopt::EX::RPN and Math::RPN calculate.

/// The operators, the longest first, as Getopt::EX::RPN matches them
const OPERATORS: &[&str] = &[
    "HEIGHT", "WIDTH", "LRAND", "DECR", "EXCH", "INCR", "SQRT", "TIME", "RAND", "ADD", "SUB",
    "MUL", "DIV", "MOD", "POW", "SIN", "COS", "TAN", "LOG", "EXP", "ABS", "INT", "AND", "NOT",
    "XOR", "DUP", "POP", "MIN", "MAX", "++", "--", "OR", "LT", "LE", "==", "EQ", "GT", "GE", "!=",
    "NE", "<=", ">=", "IF", "{", "}", "+", "-", "*", "/", "%", "&", "|", "!", "~", "<", "=", ">",
];

/// The terms: numbers and operators; anything else is a delimiter
fn terms(expr: &str) -> Vec<String> {
    let mut out = vec![];
    let b = expr.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // a number: (?:\d*\.)?\d+
        let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let d1 = digits(i);
        let mut n = 0;
        if b.get(i + d1) == Some(&b'.') && digits(i + d1 + 1) > 0 {
            n = d1 + 1 + digits(i + d1 + 1);
        } else if d1 > 0 {
            n = d1;
        }
        if n > 0 {
            out.push(expr[i..i + n].to_string());
            i += n;
            continue;
        }
        let rest = &expr[i..];
        if let Some(op) = OPERATORS.iter().find(|op| {
            rest.len() >= op.len()
                && rest.is_char_boundary(op.len())
                && rest[..op.len()].eq_ignore_ascii_case(op)
        }) {
            out.push(op.to_string());
            i += op.len();
            continue;
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    out
}

/// Perl's `%` of integers: the sign of the right operand
fn modulo(a: f64, b: f64) -> Option<f64> {
    let (a, b) = (a.trunc() as i64, b.trunc() as i64);
    if b == 0 {
        return None;
    }
    // i64::MIN % -1 is 0, not an overflow
    let r = a.wrapping_rem(b);
    Some(if r != 0 && (r < 0) != (b < 0) {
        r + b
    } else {
        r
    } as f64)
}

/// Calculate the expression with `init` on the stack: `width` and
/// `height` are the values of `WIDTH` and `HEIGHT`.  The result is the
/// one value left, if it is not negative; none for an error.
pub fn rpn_calc(init: f64, expr: &str, width: f64, height: f64) -> Option<f64> {
    let mut stack = vec![init];
    let b2 = |v: bool| if v { 1.0 } else { 0.0 };
    for t in terms(expr) {
        let t = t.to_ascii_uppercase();
        if let Ok(n) = t.parse::<f64>() {
            stack.push(n);
            continue;
        }
        let mut pop = || stack.pop();
        let v = match t.as_str() {
            "WIDTH" => width,
            "HEIGHT" => height,
            "++" | "INCR" => pop()? + 1.0,
            "--" | "DECR" => pop()? - 1.0,
            "SQRT" => pop()?.sqrt(),
            "ABS" => pop()?.abs(),
            "INT" => pop()?.trunc(),
            "!" | "NOT" => b2(pop()?.trunc() == 0.0),
            "POP" => {
                pop()?;
                continue;
            }
            "DUP" => {
                let v = pop()?;
                stack.push(v);
                v
            }
            "IF" => {
                let (el, th, co) = (pop()?, pop()?, pop()?);
                if co != 0.0 { th } else { el }
            }
            op => {
                let (b, a) = (pop()?, pop()?);
                match op {
                    "+" | "ADD" => a + b,
                    "-" | "SUB" => a - b,
                    "*" | "MUL" => a * b,
                    "/" | "DIV" if b == 0.0 => return None,
                    "/" | "DIV" => a / b,
                    "%" | "MOD" => modulo(a, b)?,
                    "POW" => a.powf(b),
                    "&" | "AND" => ((a.trunc() as i64) & (b.trunc() as i64)) as f64,
                    "|" | "OR" => ((a.trunc() as i64) | (b.trunc() as i64)) as f64,
                    "XOR" => b2((a.trunc() != 0.0) != (b.trunc() != 0.0)),
                    "<" | "LT" => b2(a < b),
                    "<=" | "LE" => b2(a <= b),
                    "=" | "==" | "EQ" => b2(a == b),
                    // as Math::RPN has them
                    ">=" | "GT" => b2(a > b),
                    ">" | "GE" => b2(a >= b),
                    "!=" | "NE" => b2(a != b),
                    "EXCH" => {
                        stack.push(b);
                        a
                    }
                    "MIN" => a.min(b),
                    "MAX" => a.max(b),
                    _ => return None,
                }
            }
        };
        stack.push(v);
    }
    match stack[..] {
        // what Perl writes without an exponent and a sign
        [v] if v.is_finite() && v >= 0.0 && (v == 0.0 || (1e-4..1e15).contains(&v)) => Some(v),
        _ => None,
    }
}
