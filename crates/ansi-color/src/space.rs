//! Color spaces and modifiers.

use crate::config::SpecError;
use crate::rgb::Rgb;
use crate::spec::Full;

/// The color of `hsl()`, `lch()` or `lab()`.
pub(crate) fn space_rgb(spec: &str, _full: &Full<'_>) -> Result<Rgb, SpecError> {
    Err(SpecError::new(spec, "not supported yet"))
}

/// The color with the modifiers applied.
pub(crate) fn transform(spec: &str, _mods: &str, _rgb: Rgb) -> Result<Rgb, SpecError> {
    Err(SpecError::new(spec, "not supported yet"))
}
