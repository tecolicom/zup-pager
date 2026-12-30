//! Cutting text by the columns on the screen.

use crate::fold::{Folder, display_width};
use crate::options::{FoldError, FoldOptions, Width};

/// The part before the range, the range, and after it.
fn divide(
    text: &str,
    offset: isize,
    length: Option<usize>,
    options: &FoldOptions,
) -> Result<Option<(String, String, String)>, FoldError> {
    let offset = usize::try_from(offset).unwrap_or_else(|_| {
        let expand = options.expand.then_some(options.tabstop);
        display_width(text, options.ambiguous, expand).saturating_sub(offset.unsigned_abs())
    });
    let folder = Folder::new(FoldOptions {
        width: Width::Unlimited,
        ..options.clone()
    })?;
    let mut chops = folder.chops(text);
    let Some(before) = chops.next_with(Width::Columns(offset)).transpose()? else {
        return Ok(None);
    };
    let width = length.map_or(Width::Unlimited, Width::Columns);
    let Some(part) = chops.next_with(width).transpose()? else {
        return Ok(None);
    };
    let after = chops
        .next_with(Width::Unlimited)
        .transpose()?
        .map_or(String::new(), |l| l.text);
    Ok(Some((before.text, part.text, after)))
}

/// The part of the text from the column `offset`, `length` columns wide.
///
/// A negative offset counts from the end.  With no length, all of the
/// rest is taken.  The result is None if there is no text in the range.
/// `options.width` is not used.
pub fn substr(
    text: &str,
    offset: isize,
    length: Option<usize>,
    options: &FoldOptions,
) -> Result<Option<String>, FoldError> {
    Ok(divide(text, offset, length, options)?.map(|(_, part, _)| part))
}

/// The whole text with the part replaced.
pub fn replace_substr(
    text: &str,
    offset: isize,
    length: Option<usize>,
    replacement: &str,
    options: &FoldOptions,
) -> Result<Option<String>, FoldError> {
    Ok(divide(text, offset, length, options)?
        .map(|(before, _, after)| [&before, replacement, &after].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Width;

    #[test]
    fn matches_perl() {
        let o = FoldOptions::new(Width::Unlimited);
        let sub = |s, at, len| substr(s, at, len, &o).unwrap();
        assert_eq!(
            sub("\x1b[31mabcdef\x1b[m", 2, Some(3)).as_deref(),
            Some("\x1b[31mcde\x1b[m")
        );
        assert_eq!(sub("abcdef", -2, Some(1)).as_deref(), Some("e"));
        assert_eq!(sub("abcdef", -9, None).as_deref(), Some("abcdef"));
        assert_eq!(sub("abc", 5, Some(1)), None);
        assert_eq!(sub("abc", 1, Some(0)).as_deref(), Some(""));
        let replace = |s, at, len| replace_substr(s, at, len, "XY", &o).unwrap();
        assert_eq!(replace("abcdef", 1, Some(2)).as_deref(), Some("aXYdef"));
        assert_eq!(replace("abcdef", 4, None).as_deref(), Some("abcdXY"));
        assert_eq!(replace("abc", 5, Some(1)), None);
    }
}
