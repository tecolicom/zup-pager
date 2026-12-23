//! Produce ANSI terminal sequences from the concise color notation of
//! Term::ANSIColor::Concise.

#![forbid(unsafe_code)]

mod config;
mod names;
mod numbers;
mod rgb;
mod space;
mod spec;

pub use config::{Config, SpecError};
pub use numbers::{ansi_code, csi_code};
pub use rgb::{Rgb, color_name, map_256_to_6, rgb24_number};
pub use space::color_object;
