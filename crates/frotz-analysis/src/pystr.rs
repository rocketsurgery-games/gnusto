//! Python's `str()` and `repr()` of the reader's forms, for text that must match
//! Python byte for byte: `queue`'s event names (`str(node)` of a non-symbol)
//! and the error messages of `frotz requires`, which interpolate parsed forms.
//!
//! The Python forms print as: a symbol `Symbol(name)` (`name` under `str()`), a
//! keyword `:name`, a list `(a b)` of the items' `repr()`, a map `{k v}` likewise,
//! a string with Python's quoting, an integer in decimal and a boolean as
//! `True` or `False`.

use std::fmt::Write;

use grue_syntax::{Expr, ExprKind, Interner};

/// `str(form)`.
pub(crate) fn py_str(expr: &Expr, names: &Interner) -> String {
    match &expr.kind {
        ExprKind::Symbol(n) => names.resolve(*n).to_owned(),
        ExprKind::Str(s) => s.clone(),
        _ => py_repr(expr, names),
    }
}

/// `repr(form)`.
pub(crate) fn py_repr(expr: &Expr, names: &Interner) -> String {
    match &expr.kind {
        ExprKind::Symbol(n) => format!("Symbol({})", names.resolve(*n)),
        ExprKind::Keyword(n) => format!(":{}", names.resolve(*n)),
        ExprKind::Str(s) => py_repr_str(s),
        ExprKind::Int(n) => n.to_string(),
        ExprKind::Bool(b) => py_bool(*b).to_owned(),
        ExprKind::List(items) => {
            let parts: Vec<String> = items.iter().map(|i| py_repr(i, names)).collect();
            format!("({})", parts.join(" "))
        }
        ExprKind::Map(pairs) => {
            let parts: Vec<String> = pairs
                .iter()
                .flat_map(|(k, v)| [py_repr(k, names), py_repr(v, names)])
                .collect();
            format!("{{{}}}", parts.join(" "))
        }
    }
}

/// `str(True)` or `str(False)`.
pub(crate) fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}

/// `repr(text)`: single quotes unless the text holds a `'` and no `"`.
/// Control characters are escaped; other characters print as they are.
pub(crate) fn py_repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}
