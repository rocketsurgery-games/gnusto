//! Grue errors (`docs/grue-semantics.md` section 8): a closed set of
//! [`ErrorKind`]s, a message the runtime owns, and a span where there is one.
//!
//! A port of `src/grue/errors.py`. Tests, the conformance table and traces
//! match on the kind; the message is free text and never part of the language.

use std::fmt;

use grue_syntax::{ParseError, Span};

/// The kind of a [`GrueError`]. The language's kinds are those of spec
/// section 8 plus [`ParseError`](ErrorKind::ParseError) from the reader;
/// [`Usage`](ErrorKind::Usage) is for front ends (the REPL, the test DSL) and
/// no Grue program can raise it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// An unresolved symbol, or a call of a function that does not exist.
    Unbound,
    /// An `@name` the world does not define.
    UnknownEntity,
    /// An operation applied to a value (or form) of the wrong type.
    TypeError,
    /// A function, special form or effect constructor given the wrong number
    /// of arguments.
    Arity,
    /// A property read (without a default) or write on an undeclared property.
    UndeclaredProperty,
    /// A malformed effect list or effect.
    BadEffect,
    /// `/` or `mod` by zero.
    DivByZero,
    /// Integer arithmetic left the signed 64-bit range.
    Overflow,
    /// More than [`MAX_CALL_DEPTH`] active calls (or a redirect chain that
    /// long).
    RecursionLimit,
    /// `nth` (or `list-set`) out of range without a default.
    Index,
    /// The reader rejected the text.
    ParseError,
    /// A front-end usage mistake. Not a language error.
    Usage,
}

/// The deepest chain of active function calls. A call made while this many
/// calls are already active raises [`ErrorKind::RecursionLimit`].
pub const MAX_CALL_DEPTH: usize = 1000;

impl ErrorKind {
    /// Every kind, in the order of spec section 8.
    pub const ALL: [ErrorKind; 12] = [
        Self::Unbound,
        Self::UnknownEntity,
        Self::TypeError,
        Self::Arity,
        Self::UndeclaredProperty,
        Self::BadEffect,
        Self::DivByZero,
        Self::Overflow,
        Self::RecursionLimit,
        Self::Index,
        Self::ParseError,
        Self::Usage,
    ];

    /// The kind's name as written in the spec, the conformance table and
    /// traces: `unbound`, `unknown-entity`, `type-error`, ...
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::UnknownEntity => "unknown-entity",
            Self::TypeError => "type-error",
            Self::Arity => "arity",
            Self::UndeclaredProperty => "undeclared-property",
            Self::BadEffect => "bad-effect",
            Self::DivByZero => "div-by-zero",
            Self::Overflow => "overflow",
            Self::RecursionLimit => "recursion-limit",
            Self::Index => "index",
            Self::ParseError => "parse-error",
            Self::Usage => "usage",
        }
    }

    /// The kind named `name`, if there is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == name)
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error raised by reading or evaluating Grue.
///
/// The evaluator attaches the span of the innermost form being evaluated when
/// the error left it, so a span points at the form that failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{kind}: {message}")]
pub struct GrueError {
    /// What kind of error this is.
    pub kind: ErrorKind,
    /// Free text for people; nothing may match on it.
    pub message: String,
    /// Where it happened, if known (byte offsets into the source it was read
    /// from).
    pub span: Option<Span>,
}

/// The result of evaluating Grue.
pub type Result<T> = std::result::Result<T, GrueError>;

impl GrueError {
    /// An error of `kind` with `message` and no span.
    #[must_use]
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            span: None,
        }
    }

    /// This error located at `span`, unless it already has a span (the
    /// innermost one wins).
    #[must_use]
    pub fn at(mut self, span: Span) -> Self {
        self.span.get_or_insert(span);
        self
    }

    /// An [`ErrorKind::Unbound`] error.
    #[must_use]
    pub fn unbound(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unbound, message)
    }

    /// An [`ErrorKind::TypeError`] error.
    #[must_use]
    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::TypeError, message)
    }

    /// An [`ErrorKind::Arity`] error.
    #[must_use]
    pub fn arity(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Arity, message)
    }

    /// An [`ErrorKind::BadEffect`] error.
    #[must_use]
    pub fn bad_effect(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::BadEffect, message)
    }

    /// An [`ErrorKind::Index`] error.
    #[must_use]
    pub fn index(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Index, message)
    }
}

impl From<ParseError> for GrueError {
    fn from(e: ParseError) -> Self {
        Self {
            kind: ErrorKind::ParseError,
            message: e.message,
            span: Some(e.span),
        }
    }
}
