//! Produce ANSI terminal sequences from the concise color notation of
//! Term::ANSIColor::Concise.

#![forbid(unsafe_code)]

mod config;
mod numbers;
mod rgb;
mod spec;

pub use config::{Config, SpecError};
pub use numbers::{ansi_code, csi_code};
