//! Printer: a port of `to_string` in `src/grue/sexpr.py`.

use std::fmt::Write;

use crate::ast::{Expr, ExprKind, Interner};

/// Print `expr` as source text, exactly as Python's `to_string` does.
///
/// Lists are space-separated with no other whitespace. A two-element list
/// headed by the symbol `quote`, `quasiquote`, `unquote` or `unquote-splicing`
/// prints with its reader macro (`'x`, `` `x ``, `,x`, `,@x`). In strings only
/// `\`, `"` and newline are escaped, so a tab prints as a raw tab. Spans do
/// not affect the output.
#[must_use]
pub fn to_string(expr: &Expr, interner: &Interner) -> String {
    let mut out = String::new();
    write_expr(&mut out, expr, interner);
    out
}

fn write_expr(out: &mut String, expr: &Expr, interner: &Interner) {
    match &expr.kind {
        ExprKind::Symbol(name) => out.push_str(interner.resolve(*name)),
        ExprKind::Keyword(name) => {
            out.push(':');
            out.push_str(interner.resolve(*name));
        }
        ExprKind::Str(s) => {
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        ExprKind::Int(n) => {
            write!(out, "{n}").expect("writing to a String cannot fail");
        }
        ExprKind::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        ExprKind::List(items) => {
            if let [head, quoted] = items.as_slice()
                && let ExprKind::Symbol(name) = &head.kind
                && let Some(prefix) = macro_prefix(interner.resolve(*name))
            {
                out.push_str(prefix);
                write_expr(out, quoted, interner);
                return;
            }
            out.push('(');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_expr(out, item, interner);
            }
            out.push(')');
        }
        ExprKind::Map(entries) => {
            out.push('{');
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_expr(out, key, interner);
                out.push(' ');
                write_expr(out, value, interner);
            }
            out.push('}');
        }
    }
}

fn macro_prefix(head: &str) -> Option<&'static str> {
    match head {
        "quote" => Some("'"),
        "quasiquote" => Some("`"),
        "unquote" => Some(","),
        "unquote-splicing" => Some(",@"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn print(source: &str) -> String {
        let mut interner = Interner::new();
        to_string(&parse(source, &mut interner).unwrap(), &interner)
    }

    #[test]
    fn normalises_whitespace_and_comments() {
        assert_eq!(print("(  a\n  b ; c\n  (d) )"), "(a b (d))");
    }

    #[test]
    fn booleans_print_lowercase() {
        assert_eq!(print("(TRUE False :true)"), "(true false true)");
    }

    #[test]
    fn string_escapes() {
        // Newline, backslash and quote are escaped; tab is not (as in Python).
        assert_eq!(print(r#""a\nb\\c\"d\te""#), "\"a\\nb\\\\c\\\"d\te\"");
    }

    #[test]
    fn quote_forms_print_as_macros() {
        assert_eq!(print("(quote x)"), "'x");
        assert_eq!(print("'(a 'b)"), "'(a 'b)");
        assert_eq!(print("(unquote-splicing x)"), ",@x");
        // Only two-element lists headed by a symbol.
        assert_eq!(print("(quote x y)"), "(quote x y)");
        assert_eq!(print("(quote)"), "(quote)");
        assert_eq!(print("(\"quote\" x)"), "(\"quote\" x)");
        assert_eq!(print("(:quote x)"), "(:quote x)");
    }

    #[test]
    fn maps_print_as_braces() {
        assert_eq!(print("{ :a  1\n :b (x) }"), "{:a 1 :b (x)}");
        assert_eq!(print("{}"), "{}");
    }

    #[test]
    fn integers() {
        assert_eq!(print("(007 -0 1_000)"), "(7 0 1000)");
    }
}
