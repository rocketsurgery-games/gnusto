//! The reader's error type.

use crate::span::{Span, line_col};

/// A reader error: what went wrong and where.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ParseError {
    /// What went wrong, without position (e.g. `Unclosed list - expected ')'`).
    pub message: String,
    /// The offending source range.
    pub span: Span,
}

impl ParseError {
    pub(crate) fn new(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
        }
    }

    /// The message followed by the span's start position, in Python's format:
    /// `Unclosed list - expected ')' at line 3, col 1`.
    #[must_use]
    pub fn with_position(&self, source: &str) -> String {
        let pos = line_col(source, self.span.start);
        format!("{} at line {}, col {}", self.message, pos.line, pos.col)
    }
}
