//! The builtins implemented in Rust: a port of the dispatch table in
//! `src/grue/expr.py`. The ones written in Grue are in `builtins.grue`, which
//! the loader reads as source.
//!
//! A builtin is an ordinary function value ([`Builtin`]): its arguments are
//! evaluated before it is called, it checks them, and it raises one of the
//! error kinds of spec section 8 for a bad one.

mod core;

use grue_syntax::{Interner, Name};
use rustc_hash::FxHashMap;
use std::rc::Rc;

use crate::error::{GrueError, Result};
use crate::value::{Function, Value};

/// Every native builtin, by name.
pub(crate) fn natives(names: &mut Interner) -> FxHashMap<Name, Value> {
    let mut table = FxHashMap::default();
    for b in core::TABLE {
        table.insert(
            names.intern(b.name),
            Value::Fn(Rc::new(Function::Builtin(*b))),
        );
    }
    table
}

/// `v` as an integer, or a `type-error` naming the operation.
pub(crate) fn require_int(v: &Value, op: &str) -> Result<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        other => Err(GrueError::type_error(format!(
            "'{op}' expects integers, got {}",
            other.type_name()
        ))),
    }
}
