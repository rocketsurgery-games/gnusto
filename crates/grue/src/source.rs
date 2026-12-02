//! Source files and diagnostics.
//!
//! Every [`Expr`](grue_syntax::Expr) in a loaded world carries a [`Span`] in a
//! single *global* offset space: the loader lays the files out one after the
//! other (with one separator byte between them, like Python's
//! `"\n".join(files)`), and [`SourceMap::locate`] turns a global offset back
//! into a file name, line and column.

use std::fmt;

use grue_syntax::{LineCol, Span, line_col};

/// One loaded source file.
#[derive(Clone, Debug)]
pub struct SourceFile {
    /// The name given to the loader: a path for [`load_dir`](crate::load_dir),
    /// or the caller's own label for [`load_sources`](crate::load_sources).
    pub name: String,
    /// The text, with line endings as the reader saw them.
    pub text: String,
    /// The global offset of the file's first byte.
    pub start: usize,
}

/// All files of a loaded world, in load order.
#[derive(Clone, Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

impl SourceMap {
    /// Adds a file and returns its global start offset.
    pub(crate) fn add(&mut self, name: &str, text: &str) -> usize {
        let start = self.files.last().map_or(0, |f| f.start + f.text.len() + 1);
        self.files.push(SourceFile {
            name: name.to_owned(),
            text: text.to_owned(),
            start,
        });
        start
    }

    /// The files, in load order.
    #[must_use]
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// The file containing global `offset`, and the offset's line and column
    /// within it.
    #[must_use]
    pub fn locate(&self, offset: usize) -> Option<(&SourceFile, LineCol)> {
        let idx = self.files.partition_point(|f| f.start <= offset);
        let file = self.files.get(idx.checked_sub(1)?)?;
        Some((file, line_col(&file.text, offset - file.start)))
    }

    /// The source text `span` covers.
    #[must_use]
    pub fn text(&self, span: Span) -> Option<&str> {
        let (file, _) = self.locate(span.start)?;
        file.text
            .get(span.start - file.start..span.end - file.start)
    }

    /// A [`Diagnostic`] for `message` at `span`.
    #[must_use]
    pub fn diagnostic(&self, span: Span, message: impl Into<String>) -> Diagnostic {
        let (file, pos) = self.locate(span.start).map_or_else(
            || (String::new(), LineCol { line: 1, col: 1 }),
            |(f, p)| (f.name.clone(), p),
        );
        Diagnostic {
            message: message.into(),
            file,
            pos,
            span,
        }
    }
}

/// A message about a place in the source: a load error or a warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// What is wrong, without position.
    pub message: String,
    /// The file's name.
    pub file: String,
    /// Line and column of the start of `span`, both 1-based.
    pub pos: LineCol,
    /// The offending range, in the world's global offset space.
    pub span: Span,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.pos.line, self.pos.col, self.message
        )
    }
}
