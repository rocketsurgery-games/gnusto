//! Python's `str()` and `repr()` of the values the REPL interpolates into f-strings.
//!
//! The Python REPL prints a result's context as `f"{k}={v}"` and a malformed command's
//! form as `f"... got {form}"`: Python's own `str`, not Grue's printer. Output must match
//! byte for byte, so these reproduce the Python text for every value that can occur.

use grue::{Interner, Value, readable};
use grue_syntax::{Expr, ExprKind};

/// Python's `repr` of a `str`: single quotes unless the text has a `'` and no `"`.
fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `repr` of a Grue value (an element of a Python list).
fn repr_value(v: &Value, names: &Interner) -> String {
    match v {
        Value::Str(s) => repr_str(s),
        Value::Entity(n) => format!("Entity({})", repr_str(names.resolve(*n))),
        Value::Symbol(n) => format!("Symbol({})", names.resolve(*n)),
        other => str_value(other, names),
    }
}

/// Python's `str(value)`.
#[must_use]
pub fn str_value(v: &Value, names: &Interner) -> String {
    match v {
        Value::Nil => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Str(s) => s.to_string(),
        Value::Entity(n) | Value::Symbol(n) => names.resolve(*n).to_owned(),
        Value::Keyword(n) => format!(":{}", names.resolve(*n)),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(|x| repr_value(x, names)).collect();
            format!("[{}]", parts.join(", "))
        }
        other => readable(other, names),
    }
}

/// Python's `repr` of a parsed form (an `SExpr`).
fn repr_expr(e: &Expr, names: &Interner) -> String {
    match &e.kind {
        ExprKind::Symbol(n) => format!("Symbol({})", names.resolve(*n)),
        ExprKind::Keyword(n) => format!(":{}", names.resolve(*n)),
        ExprKind::Str(s) => repr_str(s),
        ExprKind::Int(i) => i.to_string(),
        ExprKind::Bool(true) => "True".to_owned(),
        ExprKind::Bool(false) => "False".to_owned(),
        ExprKind::List(items) => {
            let parts: Vec<String> = items.iter().map(|x| repr_expr(x, names)).collect();
            format!("({})", parts.join(" "))
        }
        ExprKind::Map(_) => grue_syntax::to_string(e, names),
    }
}

/// Python's `str(form)`: a symbol is its name and a string its text; a list is its `repr`.
#[must_use]
pub fn str_expr(e: &Expr, names: &Interner) -> String {
    match &e.kind {
        ExprKind::Symbol(n) => names.resolve(*n).to_owned(),
        ExprKind::Str(s) => s.clone(),
        _ => repr_expr(e, names),
    }
}

/// Python truthiness of a value (`x or 0`).
#[must_use]
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Nil | Value::Bool(false) | Value::Int(0) => false,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Map(m) => !m.is_empty(),
        _ => true,
    }
}
