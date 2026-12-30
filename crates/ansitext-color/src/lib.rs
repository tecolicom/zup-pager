//! Produce ANSI terminal sequences from the concise color notation of
//! Term::ANSIColor::Concise.

#![forbid(unsafe_code)]

#[cfg(feature = "anstyle")]
mod anstyle;
mod config;
mod names;
mod numbers;
mod paint;
mod rgb;
mod space;
mod spec;

#[cfg(feature = "anstyle")]
pub use anstyle::to_anstyle;
pub use config::{Config, SpecError};
pub use numbers::{ansi_code, csi_code};
pub use paint::{Painter, Pair, ansi_pair, ansitext_color, has_background};
pub use rgb::{Rgb, color_name, map_256_to_6, rgb24_number};
pub use space::{color_object, luminance};
