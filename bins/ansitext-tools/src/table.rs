//! `-t`: the lines of the files as a table (`table_out` of ansicolumn).

use crate::CliError;
use crate::column_opts::ColumnOpts;
use ansitext::{Ambiguous, Boundary, Linebreak};
use ansitext_column::table::{Align, TableOptions, format};
use std::io::Read;

fn err(message: impl Into<String>) -> CliError {
    CliError::new(message, 2)
}

/// The numbers of a spec of Getopt::EX::Numbers, `N`, `-N` (from the
/// end, `-0` the last), `A:B`, `A:`, `:B` and `A:B:STEP`, of 1 to max.
pub fn numbers(spec: &str, max: usize) -> Result<Vec<usize>, CliError> {
    let bad = || err(format!("{spec}: format error"));
    let num = |s: &str, default: usize| -> Result<usize, CliError> {
        if s.is_empty() {
            return Ok(default);
        }
        match s.strip_prefix('-') {
            Some(n) => Ok(max.saturating_sub(n.parse::<usize>().map_err(|_| bad())?)),
            None => s.parse().map_err(|_| bad()),
        }
    };
    let parts: Vec<&str> = spec.split(':').collect();
    let (start, end, step) = match parts[..] {
        [n] => {
            let n = num(n, 1)?;
            (n, n, 1)
        }
        [a, b] => (num(a, 1)?, num(b, max)?, 1),
        [a, b, s] => (num(a, 1)?, num(b, max)?, num(s, 1)?.max(1)),
        _ => return Err(bad()),
    };
    Ok((start..=end).step_by(step).collect())
}

/// The columns of a list of specs divided by commas, from 0.
fn columns(list: &str, max: usize) -> Result<Vec<usize>, CliError> {
    let mut out = Vec::new();
    for spec in list.split(',').filter(|s| !s.is_empty()) {
        out.extend(
            numbers(spec, max)?
                .into_iter()
                .filter(|&n| n > 0)
                .map(|n| n - 1),
        );
    }
    Ok(out)
}

/// Perl's `split` with a limit: at most `limit` fields when it is
/// positive; the empty fields at the end are kept.
fn split_limit<'a>(line: &'a str, seps: &[(usize, usize)], limit: i64) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut at = 0;
    for &(s, e) in seps {
        if limit > 0 && out.len() as i64 >= limit - 1 {
            break;
        }
        out.push(&line[at..s]);
        at = e;
    }
    out.push(&line[at..]);
    out
}

fn is_space(c: char) -> bool {
    c.is_whitespace() && c != '\u{2028}'
}

/// The cells of a line, by the separator of the options.
fn split_line(line: &str, o: &ColumnOpts, regex: Option<&fancy_regex::Regex>) -> Vec<String> {
    let mut seps = Vec::new();
    let mut text = line;
    if let Some(re) = regex {
        for m in re.find_iter(line).flatten() {
            if m.end() > m.start() {
                seps.push((m.start(), m.end()));
            }
        }
    } else if o.separator == " " {
        // as split ' ' does, without a LINE SEPARATOR as a space: the
        // spaces at the head are left out
        if o.ignore_space {
            text = line.trim_start_matches(is_space);
        }
        let ascii = !o.ignore_space;
        let space = |c: char| {
            if ascii {
                c.is_ascii_whitespace()
            } else {
                is_space(c)
            }
        };
        let mut start = None;
        for (i, c) in text.char_indices() {
            match (space(c), start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    seps.push((s, i));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            seps.push((s, text.len()));
        }
    } else {
        for (i, c) in line.char_indices() {
            if o.separator.contains(c) {
                seps.push((i, i + c.len_utf8()));
            }
        }
    }
    split_limit(text, &seps, o.table_columns_limit)
        .into_iter()
        .map(str::to_string)
        .collect()
}

fn table_options(o: &ColumnOpts, max: usize) -> Result<TableOptions, CliError> {
    let mut t = TableOptions::default();
    let mut align = vec![Align::Left; max];
    for c in columns(&o.table_right, max)? {
        if c < max {
            align[c] = Align::Right;
        }
    }
    for c in columns(&o.table_center, max)? {
        if c < max {
            align[c] = Align::Center;
        }
    }
    t.align = align;
    t.separator = o.output_separator.clone();
    t.padding = o.padding;
    t.width = o.width;
    t.cell_mark = o.table_cell_mark.clone();
    t.wrap_mark = o.table_wrap_mark.clone();
    t.head = o.table_head;
    t.item_format = o.item_format.clone();
    t.tight = o.table_tight;
    t.group = o.table_group;
    let f = &mut t.fold;
    f.boundary = match o.boundary.as_str() {
        "none" => Boundary::None,
        "space" => Boundary::Space,
        _ => Boundary::Word,
    };
    f.linebreak = match o.linebreak.as_str() {
        "" | "all" => Linebreak {
            runin: true,
            runout: true,
        },
        "runin" => Linebreak {
            runin: true,
            runout: false,
        },
        "runout" => Linebreak {
            runin: false,
            runout: true,
        },
        _ => Linebreak::default(),
    };
    f.runin = o.runin;
    f.runout = o.runout;
    f.ambiguous = if o.ambiguous == "wide" {
        Ambiguous::Wide
    } else {
        Ambiguous::Narrow
    };
    f.padchar = o.padchar.chars().next().unwrap_or(' ');
    f.discard.el = o.discard_el;
    Ok(t)
}

/// The table of the lines of the files, and the status.
pub fn table_output(
    prog: &str,
    o: &ColumnOpts,
    files: &[String],
) -> Result<(String, u8), CliError> {
    let stdin = ["-".to_string()];
    let names = if files.is_empty() { &stdin[..] } else { files };
    let mut status = 0;
    let mut lines = Vec::new();
    for name in names {
        let mut bytes = vec![];
        let read = if name == "-" {
            std::io::stdin().lock().read_to_end(&mut bytes)
        } else {
            std::fs::File::open(name).and_then(|mut f| f.read_to_end(&mut bytes))
        };
        if let Err(e) = read {
            eprintln!("{prog}: {name}: {e}");
            status = 1;
            continue;
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        lines.extend(text.lines().map(str::to_string));
    }
    let regex = match o.regex_sep {
        true => Some(
            fancy_regex::Regex::new(&o.separator)
                .map_err(|e| err(format!("{}: {e}", o.separator)))?,
        ),
        false => None,
    };
    let mut rows: Vec<Vec<String>> = lines
        .iter()
        .map(|l| split_line(ansitext_column::strip_line_osc(l), o, regex.as_ref()))
        .collect();
    let max = rows.iter().map(Vec::len).max().unwrap_or(0);
    if !o.table_remove.is_empty() {
        let discard = columns(&o.table_remove, max)?;
        for row in &mut rows {
            *row = std::mem::take(row)
                .into_iter()
                .enumerate()
                .filter(|(i, _)| !discard.contains(i))
                .map(|(_, c)| c)
                .collect();
        }
    }
    let max = rows.iter().map(Vec::len).max().unwrap_or(0);
    let opts = table_options(o, max)?;
    let out = format(&rows, &opts).map_err(|e| CliError::new(e.to_string(), 255))?;
    let mut text = out.join("\n");
    if !out.is_empty() {
        text.push('\n');
    }
    Ok((text, status))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_getopt_ex() {
        assert_eq!(numbers("1", 5).unwrap(), [1]);
        assert_eq!(numbers("-0", 5).unwrap(), [5]);
        assert_eq!(numbers("-1", 5).unwrap(), [4]);
        assert_eq!(numbers("1:3", 5).unwrap(), [1, 2, 3]);
        assert_eq!(numbers("2:", 5).unwrap(), [2, 3, 4, 5]);
        assert_eq!(numbers(":2", 5).unwrap(), [1, 2]);
        assert_eq!(numbers("1::2", 5).unwrap(), [1, 3, 5]);
        assert!(numbers("x", 5).is_err());
    }
}
