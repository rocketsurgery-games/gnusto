//! Byte spans and line/column positions.

use std::ops::Range;

/// A half-open byte range `start..end` into the source text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    /// Byte offset of the first byte.
    pub start: usize,
    /// Byte offset one past the last byte.
    pub end: usize,
}

/// A 1-based line and column, as Python's reader reports them.
///
/// The column counts characters (not bytes) since the last `\n`, starting at 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineCol {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column, in characters.
    pub col: usize,
}

impl Span {
    /// A span covering `start..end`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// The span as a `Range`, for slicing the source.
    #[must_use]
    pub fn range(self) -> Range<usize> {
        self.start..self.end
    }

    /// The source text this span covers.
    ///
    /// # Panics
    /// Panics if the span is out of range for `source` or not on character
    /// boundaries, which cannot happen for spans produced from the same source.
    #[must_use]
    pub fn text(self, source: &str) -> &str {
        &source[self.range()]
    }

    /// The smallest span covering both `self` and `other`.
    #[must_use]
    pub fn cover(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    /// Line and column of the span's start.
    #[must_use]
    pub fn start_line_col(self, source: &str) -> LineCol {
        line_col(source, self.start)
    }

    /// Line and column of the span's end (the position just past its last character).
    #[must_use]
    pub fn end_line_col(self, source: &str) -> LineCol {
        line_col(source, self.end)
    }
}

/// Line and column of a byte `offset` in `source` (clamped to the end of `source`).
#[must_use]
pub fn line_col(source: &str, offset: usize) -> LineCol {
    let mut line = 1;
    let mut col = 1;
    for (i, ch) in source.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    LineCol { line, col }
}
