//! Reader, AST with source spans, and printer for the Grue language.
//!
//! A port of `src/grue/sexpr.py`. Text goes in through [`parse`] or
//! [`parse_all`], which return [`Expr`] nodes carrying a byte [`Span`]; names
//! are interned in an [`Interner`] that the caller owns and shares between
//! reads. [`to_string`] prints a tree back to canonical text.
//!
//! ```
//! use grue_syntax::{Interner, parse, to_string};
//!
//! let mut names = Interner::new();
//! let expr = parse("(set  obj :locked FALSE) ; comment", &mut names).unwrap();
//! assert_eq!(to_string(&expr, &names), "(set obj :locked false)");
//! ```
//!
//! The reader follows the Python tokenizer exactly. Every `?x` variable and
//! `@x` entity is an ordinary symbol, `nil` is a symbol, `true`/`false` match
//! in any letter case, numbers are decimal integers only, and `'`, `` ` ``,
//! `,` and `,@` read as `(quote x)`, `(quasiquote x)`, `(unquote x)` and
//! `(unquote-splicing x)`. There is no syntax for `[ ]` or floats. The one
//! extension over Python is the map literal `{:k v ...}` ([`ExprKind::Map`]);
//! Python's reader has no `{`, so maps appear in no game file.

mod ast;
mod error;
mod lexer;
mod parser;
mod printer;
mod span;

pub use ast::{Expr, ExprKind, Interner, Name};
pub use error::ParseError;
pub use parser::{parse, parse_all};
pub use printer::to_string;
pub use span::{LineCol, Span, line_col};
