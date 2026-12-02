//! The syntax tree and the symbol interner.

use lasso::{Rodeo, Spur};

use crate::span::Span;

/// An interned symbol or keyword name. Cheap to copy and compare; resolve it
/// to text with [`Interner::resolve`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Name(Spur);

/// Interns symbol and keyword names so equal names are equal [`Name`]s.
///
/// One interner is shared by everything read for a program, so names from
/// different files compare equal.
///
/// Cloning an interner keeps every [`Name`] valid in the copy, which is how an
/// evaluator gets its own interner for the names it adds at run time.
#[derive(Clone, Debug, Default)]
pub struct Interner(Rodeo);

impl Interner {
    /// An empty interner.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The [`Name`] for `text`, adding it if new.
    pub fn intern(&mut self, text: &str) -> Name {
        Name(self.0.get_or_intern(text))
    }

    /// The [`Name`] for `text` if it has been interned.
    #[must_use]
    pub fn get(&self, text: &str) -> Option<Name> {
        self.0.get(text).map(Name)
    }

    /// The text of `name`.
    ///
    /// # Panics
    /// Panics if `name` came from a different interner.
    #[must_use]
    pub fn resolve(&self, name: Name) -> &str {
        self.0.resolve(&name.0)
    }
}

/// A node of the syntax tree with the source range it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    /// What kind of node this is.
    pub kind: ExprKind,
    /// The source range of the node.
    ///
    /// For a reader-macro form such as `'x`, the list node covers the macro
    /// character through the end of `x`, and its synthetic `quote` symbol
    /// covers just the macro character.
    pub span: Span,
}

/// The kinds of node the reader produces.
///
/// As in the Python reader, `?x` variables and `@x` entities are ordinary
/// [`Symbol`](ExprKind::Symbol)s (their prefix is part of the name), `nil` is
/// an ordinary symbol, and `'x`, `` `x ``, `,x` and `,@x` are read as the lists
/// `(quote x)`, `(quasiquote x)`, `(unquote x)` and `(unquote-splicing x)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    /// An identifier such as `has-flag`, `?x` or `@lamp`.
    Symbol(Name),
    /// A keyword such as `:locked`; the name excludes the colon.
    Keyword(Name),
    /// A string literal, with escapes and whitespace collapsing already applied.
    Str(String),
    /// An integer literal.
    Int(i64),
    /// `true` or `false`, in any letter case.
    Bool(bool),
    /// A parenthesised list.
    List(Vec<Expr>),
    /// A map literal `{:k v ...}` as (key, value) pairs in source order. Keys
    /// are usually keywords but may be any form. This is an extension over the
    /// Python reader, which has no `{` syntax.
    Map(Vec<(Expr, Expr)>),
}
