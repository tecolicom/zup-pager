//! Colors by their values.

use crate::config::{Config, SpecError};
use crate::spec::Full;

/// The type (2 for 24-bit, 5 for 256 colors) and the values of a color
/// by its value with the modifiers.
pub(crate) fn rgb_seq(
    full: &Full<'_>,
    _mods: &str,
    _cfg: &Config,
) -> Result<(u32, Vec<String>), SpecError> {
    Err(SpecError::new(&format!("{full:?}"), "not supported yet"))
}
