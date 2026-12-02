//! Errors from reading and loading ZIL.

use thiserror::Error;

/// Everything that can go wrong between a path and a [`crate::GameData`].
///
/// The messages are Python's, since `zilch` prints them (`Error loading
/// game: ...`).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ZilError {
    /// The tokenizer's `SyntaxError` (an unterminated string).
    #[error("{0}")]
    Syntax(String),
    /// The parser's `ParseError`, with ` at line L, column C` appended.
    #[error("{0}")]
    Parse(String),
    /// `FileNotFoundError("Path not found: ...")` from the loader.
    #[error("Path not found: {0}")]
    NotFound(String),
    /// A file could not be read.
    #[error("{0}")]
    Io(String),
}
