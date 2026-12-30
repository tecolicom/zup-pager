//! The options of ansicolumn and nup, their rc files, and highlighting,
//! for ac2 and zup.  This crate reads the environment and the terminal;
//! ansitext-column does not.

#![forbid(unsafe_code)]

pub mod column_opts;
pub mod default_rc;
pub mod getopt;
pub mod highlight;
pub mod output;
pub mod rc;
pub mod rpn;
pub mod table;
pub mod term;

use std::fmt;

/// An error with the exit status: 2 for the arguments
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError {
    pub message: String,
    pub status: i32,
}

impl CliError {
    pub fn new(message: impl Into<String>, status: i32) -> CliError {
        CliError {
            message: message.into(),
            status,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}
