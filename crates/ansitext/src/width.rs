//! The width of characters, as `Text::VisualWidth::PP` counts it.

use crate::tables::{self, Ranges};

/// How wide the characters of ambiguous width are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ambiguous {
    #[default]
    Narrow,
    Wide,
}

pub(crate) fn contains(table: Ranges, c: char) -> bool {
    let c = c as u32;
    let i = table.partition_point(|&(_, end)| end < c);
    table.get(i).is_some_and(|&(start, _)| start <= c)
}

pub(crate) fn is_printable_ascii(s: &str) -> bool {
    s.bytes().all(|b| (0x20..0x7f).contains(&b))
}

/// The width without regard to sequences: ESC and the others count too.
///
/// Each character counts by its class, except one after ZERO WIDTH JOINER,
/// which adds no width.
pub(crate) fn vwidth(s: &str, ambiguous: Ambiguous) -> usize {
    if is_printable_ascii(s) {
        return s.len();
    }
    let (full, half) = match ambiguous {
        Ambiguous::Narrow => (tables::VW_FULL, tables::VW_HALF),
        Ambiguous::Wide => (tables::VW_FULL_AMBIGUOUS, tables::VW_HALF_AMBIGUOUS),
    };
    let mut width = 0;
    let mut prev = None;
    for c in s.chars() {
        width += if contains(tables::EMOJI_MODIFIER, c)
            && !prev.is_some_and(|p| contains(tables::EMOJI_BASE, p))
        {
            2
        } else if prev == Some('\u{200d}') {
            0
        } else if contains(full, c) {
            2
        } else if contains(half, c) {
            1
        } else {
            0
        };
        prev = Some(c);
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vwidth_matches_perl() {
        let n = Ambiguous::Narrow;
        for (s, w) in [
            ("abc", 3),
            ("漢字", 4),
            ("\u{2764}\u{fe0f}", 1),
            ("1\u{fe0f}\u{20e3}", 1),
            ("\u{1100}\u{1161}\u{11a8}", 4),
            ("\u{1f468}\u{200d}\u{1f469}", 2),
            ("α", 1),
        ] {
            assert_eq!(vwidth(s, n), w, "{s:?}");
        }
        assert_eq!(vwidth("α", Ambiguous::Wide), 2);
    }

    #[test]
    fn emoji_modifier() {
        // it colors the emoji before it, and is an emoji by itself
        assert_eq!(vwidth("\u{1f44d}\u{1f3fd}", Ambiguous::Narrow), 2);
        assert_eq!(vwidth("a\u{1f3fd}", Ambiguous::Narrow), 3);
    }

    #[test]
    fn unicode_version() {
        assert_eq!(crate::tables::UNICODE_VERSION, "17.0.0");
    }
}
