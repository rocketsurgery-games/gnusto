//! The two printed forms of a value (`docs/grue-semantics.md` section 4).
//!
//! * **display** (`str`, `join`, output text): strings appear raw and `nil`
//!   appears as nothing.
//! * **readable** (`pr-str`, the REPL, traces, error messages): the form the
//!   reader would read back; strings are quoted and escaped.
//!
//! Collections print their elements readable in both modes, as Clojure does.

use std::fmt::Write;

use grue_syntax::Interner;

use crate::value::{Value, guarded};

/// The display form of `value`.
#[must_use]
pub fn display(value: &Value, names: &Interner) -> String {
    let mut out = String::new();
    write_display(&mut out, value, names);
    out
}

/// The readable form of `value`.
#[must_use]
pub fn readable(value: &Value, names: &Interner) -> String {
    let mut out = String::new();
    write_readable(&mut out, value, names);
    out
}

/// Appends the display form of `value` to `out`.
pub fn write_display(out: &mut String, value: &Value, names: &Interner) {
    match value {
        Value::Nil => {}
        Value::Str(s) => out.push_str(s),
        other => write_readable(out, other, names),
    }
}

/// Appends the readable form of `value` to `out`.
pub fn write_readable(out: &mut String, value: &Value, names: &Interner) {
    match value {
        Value::Nil => out.push_str("nil"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => {
            write!(out, "{i}").expect("writing to a String cannot fail");
        }
        Value::Str(s) => write_quoted(out, s),
        Value::Keyword(n) => {
            out.push(':');
            out.push_str(names.resolve(*n));
        }
        Value::Symbol(n) | Value::Entity(n) => out.push_str(names.resolve(*n)),
        Value::List(items) => guarded(|| {
            out.push('(');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_readable(out, item, names);
            }
            out.push(')');
        }),
        Value::Map(map) => guarded(|| {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_readable(out, k, names);
                out.push(' ');
                write_readable(out, v, names);
            }
            out.push('}');
        }),
        Value::Fn(_) => out.push_str("#<fn>"),
        // An effect prints as the constructor call that builds it, with its
        // arguments readable.
        Value::Effect(effect) => {
            guarded(|| write_call(out, effect.name(), &effect.args(names), names));
        }
        Value::EffectList(list) => {
            guarded(|| write_call(out, "effects", &list.args(), names));
        }
    }
}

fn write_call(out: &mut String, name: &str, args: &[Value], names: &Interner) {
    out.push('(');
    out.push_str(name);
    for arg in args {
        out.push(' ');
        write_readable(out, arg, names);
    }
    out.push(')');
}

/// Appends `s` in readable form: double quotes, with `\\`, `\"`, `\n` and
/// `\t` escaped.
pub fn write_quoted(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `s` in readable form.
#[must_use]
pub fn quote_string(s: &str) -> String {
    let mut out = String::new();
    write_quoted(&mut out, s);
    out
}
