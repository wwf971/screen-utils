//! The error every layer answers to say why something is refused (doc/scap_impl.md#answers): an api
//! answers `{ code, message, data }`, code 0 a success, a negative code what kind of refusal.

//! The codes are those of rust-common's error (`common-error`), which the shared crates answer with:
//! theirs becomes this one as it is (`From`). The app keeps an error of its own so that what the
//! libraries it takes refuse (react-doc's Rust core) becomes one too.

use std::fmt;

pub use common_error::{CODE_CONFLICT, CODE_EXTERNAL, CODE_INVALID, CODE_NOT_FOUND, CODE_OK, CODE_REFUSED};

#[derive(Debug, Clone)]
pub struct Error {
    pub code: i32,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Error { code, message: message.into() }
    }
}

pub fn invalid(message: impl Into<String>) -> Error {
    Error::new(CODE_INVALID, message)
}

pub fn not_found(message: impl Into<String>) -> Error {
    Error::new(CODE_NOT_FOUND, message)
}

pub fn conflict(message: impl Into<String>) -> Error {
    Error::new(CODE_CONFLICT, message)
}

pub fn refused(message: impl Into<String>) -> Error {
    Error::new(CODE_REFUSED, message)
}

pub fn external(message: impl Into<String>) -> Error {
    Error::new(CODE_EXTERNAL, message)
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        external(format!("the disk refused: {error}"))
    }
}

impl From<common_error::Error> for Error {
    fn from(error: common_error::Error) -> Self {
        Error::new(error.code, error.message)
    }
}
