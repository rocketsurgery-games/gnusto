//! The builtins implemented in Rust: a port of the dispatch table in
//! `src/grue/expr.py`. The ones written in Grue are in `builtins.grue`, which
//! the loader reads as source.
//!
//! A builtin is an ordinary function value ([`Builtin`]): its arguments are
//! evaluated before it is called, it checks them, and it raises one of the
//! error kinds of spec section 8 for a bad one. Only `prop` and `queued?`,
//! which take an unevaluated name, are special forms.
//!
//! Sequence functions accept a list, and `nil` as the empty sequence (spec
//! section 5).

mod collections;
mod core;
mod effects;
mod hof;
mod world;

use std::rc::Rc;

use grue_syntax::{Interner, Name};
use rustc_hash::FxHashMap;

use crate::error::{GrueError, Result};
use crate::value::{Builtin, Function, Value};

pub(crate) use collections::assoc_path;
pub(crate) use world::{eval_description, sf_prop, sf_queued};

/// Every native builtin, by name.
pub(crate) fn natives(names: &mut Interner) -> FxHashMap<Name, Value> {
    let tables: [&[Builtin]; 5] = [
        core::TABLE,
        collections::TABLE,
        hof::TABLE,
        world::TABLE,
        effects::TABLE,
    ];
    let mut table = FxHashMap::default();
    for b in tables.into_iter().flatten() {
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

/// `v` as a sequence: a list's elements, or nothing for `nil`.
pub(crate) fn seq<'a>(v: &'a Value, what: &str) -> Result<&'a [Value]> {
    match v {
        Value::List(items) => Ok(items.as_slice()),
        Value::Nil => Ok(&[]),
        other => Err(GrueError::type_error(format!(
            "{what} must be a sequence, got {}",
            other.type_name()
        ))),
    }
}
