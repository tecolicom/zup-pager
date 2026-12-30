//! Options as Getopt::Long reads them, the options which the user
//! defines in the rc files of Getopt::EX, and its RPN.

#![forbid(unsafe_code)]

pub mod getopt;
pub mod rc;
pub mod rpn;

use std::fmt;

/// An error in the arguments or in the definitions of the options
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
