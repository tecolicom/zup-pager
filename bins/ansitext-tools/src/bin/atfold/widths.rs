//! The list of widths: numbers, ranges, RPN, and those of colrm and cut.

use ansitext::Width;

const DEFAULT_WIDTH: i64 = 72;
/// More fields than this must be a mistake.
const MAX_FIELDS: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Widths {
    /// Used for all lines.
    Single(Width),
    /// One for each, and the text left is thrown away.
    List {
        widths: Vec<Width>,
        /// Which of the fields are printed; all when it is empty.
        shown: Vec<usize>,
    },
}

fn to_width(n: i64) -> Width {
    usize::try_from(n).map_or(Width::Unlimited, Width::Columns)
}

fn number(s: &str) -> Result<i64, String> {
    // columns are added up later
    s.parse()
        .ok()
        .filter(|n: &i64| n.abs() < 1 << 40)
        .ok_or_else(|| format!("{s}: too large"))
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_widths(
    specs: &[String],
    terminal: impl Fn() -> (usize, usize),
) -> Result<Widths, String> {
    let mut list = vec![];
    for spec in specs.iter().filter(|s| !s.is_empty()) {
        for item in spec.split(',') {
            let error = || format!("{item}: width format error");
            if item.is_empty() {
                list.push(0);
            } else if is_digits(item.strip_prefix('-').unwrap_or(item)) {
                list.push(number(item)?);
            } else if let Some(expression) = item.strip_prefix('=') {
                list.push(calculate(terminal(), expression).ok_or_else(error)?);
            } else {
                let (range, times) = match item.strip_suffix('}').and_then(|s| s.split_once('{')) {
                    Some((range, n)) if is_digits(n) => (range, number(n)? as usize),
                    Some(_) => return Err(error()),
                    None => (item, 1),
                };
                let values = sequence(range).ok_or_else(error)?;
                if values.len().saturating_mul(times) > MAX_FIELDS {
                    return Err(format!("{item}: too many fields"));
                }
                list.extend(values.repeat(times));
            }
        }
    }
    match list[..] {
        [] => Ok(Widths::Single(to_width(DEFAULT_WIDTH))),
        [n] => Ok(Widths::Single(to_width(n))),
        [ref fields @ .., last] => {
            // Negative fields are thrown away, but the last one takes all.
            let mut widths: Vec<_> = fields.iter().map(|n| to_width(n.abs())).collect();
            let mut shown: Vec<_> = (0..fields.len()).filter(|&i| fields[i] >= 0).collect();
            if last != 0 {
                shown.push(widths.len());
            }
            widths.push(to_width(last));
            Ok(Widths::List { widths, shown })
        }
    }
}

/// `start:end:step:length` of Getopt::EX::Numbers
fn sequence(s: &str) -> Option<Vec<i64>> {
    let part: Vec<&str> = s.split(':').collect();
    if part.len() > 4 || !part.iter().all(|p| p.is_empty() || is_digits(p)) {
        return None;
    }
    let get = |i: usize| {
        part.get(i)
            .filter(|p| !p.is_empty())
            .map(|p| number(p))
            .transpose()
            .ok()
    };
    let start = get(0)?.unwrap_or(0);
    let end = get(1)?.unwrap_or(start);
    let length = get(3)?.filter(|&n| n != 0).unwrap_or(1);
    let step = get(2)?.filter(|&n| n != 0).unwrap_or(length);
    let length = if step == 1 { 1 } else { length };
    let mut list = vec![];
    let mut from = start;
    while from <= end {
        for n in from..from + length {
            if list.len() > MAX_FIELDS {
                return None;
            }
            list.push(n);
        }
        from += step;
    }
    Some(list)
}

/// The expression of Getopt::EX::RPN, with the width of the terminal at
/// first, made an integer as App::ansifold does
fn calculate((width, height): (usize, usize), expression: &str) -> Option<i64> {
    let (w, h) = (width as f64, height as f64);
    getopt_ex::rpn::rpn_calc(w, expression, w, h)
        .filter(|n| *n < 1e12)
        .map(|n| n as i64)
}

/// The widths to remove the columns as colrm(1) does.
pub fn colrm(args: &[usize]) -> Result<String, String> {
    let mut width = vec![];
    let mut pos = 0;
    for pair in args.chunks(2) {
        let start = pair[0] as i64;
        if pos >= start {
            return Err(format!("{start}: invalid arg"));
        }
        width.push((start - 1 - pos).to_string());
        match pair.get(1) {
            Some(&end) => {
                pos = end as i64;
                width.push((start - 1 - pos).to_string());
            }
            None => width.push(String::new()),
        }
    }
    if width.last().is_none_or(|s| !s.is_empty()) {
        width.push("-1".into());
    }
    Ok(width.join(","))
}

/// The widths to take the columns as cut(1) does.
pub fn cut(list: &str) -> Result<String, String> {
    let error = || format!("{list}: format error");
    let mut width = vec![];
    let mut pos = 1;
    for item in list
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
    {
        let digits = |s: &str| {
            if is_digits(s) {
                number(s)
            } else {
                Err(error())
            }
        };
        let (start, end) = match item.split_once('-') {
            None => (digits(item)?, Some(digits(item)?)),
            Some(("", end)) => (pos, Some(digits(end)?)),
            Some((start, "")) => (digits(start)?, None),
            Some((start, end)) => (digits(start)?, Some(digits(end)?)),
        };
        if start < pos {
            return Err(format!("{start}: invalid arg"));
        }
        if start > pos {
            width.push(pos - start);
        }
        let Some(end) = end else {
            width.push(-1);
            break;
        };
        width.push(end - start + 1);
        pos = end + 1;
    }
    if width.last() != Some(&-1) {
        width.push(0);
    }
    Ok(width
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        let p = |s: &str| parse_widths(&[s.to_string()], || (100, 30));
        let col = |v: &[usize]| v.iter().map(|&n| Width::Columns(n)).collect::<Vec<_>>();
        let list = |v: &[usize], shown: &[usize]| {
            Ok(Widths::List {
                widths: col(v),
                shown: shown.to_vec(),
            })
        };
        assert_eq!(
            parse_widths(&[], || (100, 30)),
            Ok(Widths::Single(Width::Columns(72)))
        );
        assert_eq!(p("-1"), Ok(Widths::Single(Width::Unlimited)));
        assert_eq!(p("="), Ok(Widths::Single(Width::Columns(100))));
        assert_eq!(p("=2/"), Ok(Widths::Single(Width::Columns(50))));
        assert_eq!(p("=3/1-"), Ok(Widths::Single(Width::Columns(32))));
        assert_eq!(p("80,"), list(&[80, 0], &[0]));
        assert_eq!(p("3,-1,2"), list(&[3, 1, 2], &[0, 2]));
        assert_eq!(p("2:6:2"), list(&[2, 4, 6], &[0, 1, 2]));
        assert_eq!(
            p("1:9:4:2"),
            list(&[1, 2, 5, 6, 9, 10], &[0, 1, 2, 3, 4, 5])
        );
        assert_eq!(p("2,3{2}"), list(&[2, 3, 3], &[0, 1, 2]));
        for bad in [
            "x",
            "=2^",
            "=-",
            "=0/",
            "=200-",
            "3:+4",
            "1:99999999999",
            "99999999999999999999",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }

    // the expressions of Getopt::EX::RPN: its operators by their names,
    // WIDTH and HEIGHT of the terminal, and anything else between them
    #[test]
    fn rpn_as_getopt_ex() {
        let p = |s: &str| parse_widths(&[s.to_string()], || (100, 30));
        let one = |n| Ok(Widths::Single(Width::Columns(n)));
        assert_eq!(p("=2:DIV"), one(50));
        assert_eq!(p("=2 div"), one(50));
        assert_eq!(p("=2:POW"), one(10000));
        assert_eq!(p("=POP:HEIGHT"), one(30));
        assert_eq!(p("=POP:WIDTH:3:/"), one(33));
        assert_eq!(p("=x"), one(100));
        assert!(p("=WIDTH:2:/").is_err());
    }

    #[test]
    fn colrm_and_cut() {
        assert_eq!(colrm(&[4, 7]).unwrap(), "3,-4,-1");
        assert_eq!(colrm(&[4]).unwrap(), "3,");
        assert_eq!(colrm(&[]).unwrap(), "-1");
        assert!(colrm(&[4, 7, 5]).is_err());
        assert_eq!(cut("3-5,8-").unwrap(), "-2,3,-2,-1");
        assert_eq!(cut("3-5").unwrap(), "-2,3,0");
        assert_eq!(cut("-4 7").unwrap(), "4,-2,1,0");
        assert!(cut("5,3").is_err() && cut("a").is_err());
    }
}
