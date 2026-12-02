//! Higher-order functions over sequences. The function argument is any
//! function value, a closure or a builtin (`(map first xs)`).

use crate::error::{GrueError, Result};
use crate::eval::Interp;
use crate::value::{Builtin, Value};

use super::seq;

pub(super) const TABLE: &[Builtin] = &[
    Builtin::new("map", 2, Some(2), map),
    Builtin::new("filter", 2, Some(2), filter),
    Builtin::new("remove", 2, Some(2), remove),
    Builtin::new("keep", 2, Some(2), keep),
    Builtin::new("reduce", 3, Some(3), reduce),
    Builtin::new("some", 2, Some(2), some),
    Builtin::new("every?", 2, Some(2), every),
];

fn function<'a>(op: &str, v: &'a Value) -> Result<&'a Value> {
    match v {
        Value::Fn(_) => Ok(v),
        other => Err(GrueError::type_error(format!(
            "'{op}' first argument must be a function, got {}",
            other.type_name()
        ))),
    }
}

fn map(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let f = function("map", &args[0])?;
    let items = seq(&args[1], "'map' second argument")?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(interp.call(f, vec![item.clone()])?);
    }
    Ok(Value::list(out))
}

/// Keeps the elements for which `(f x)` is truthy (or falsy, if `keep_truthy`
/// is false).
fn select(interp: &mut Interp<'_>, op: &str, args: &[Value], keep_truthy: bool) -> Result<Value> {
    let f = function(op, &args[0])?;
    let items = seq(&args[1], &format!("'{op}' second argument"))?;
    let mut out = Vec::new();
    for item in items {
        if interp.call(f, vec![item.clone()])?.is_truthy() == keep_truthy {
            out.push(item.clone());
        }
    }
    Ok(Value::list(out))
}

fn filter(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    select(interp, "filter", args, true)
}

fn remove(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    select(interp, "remove", args, false)
}

/// `(keep F COLL)`: like `map`, dropping the `nil` results.
fn keep(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let f = function("keep", &args[0])?;
    let items = seq(&args[1], "'keep' second argument")?;
    let mut out = Vec::new();
    for item in items {
        let value = interp.call(f, vec![item.clone()])?;
        if !matches!(value, Value::Nil) {
            out.push(value);
        }
    }
    Ok(Value::list(out))
}

/// `(reduce F INIT COLL)`: folds with `(F acc item)`.
fn reduce(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let f = function("reduce", &args[0])?;
    let items = seq(&args[2], "'reduce' third argument")?;
    let mut acc = args[1].clone();
    for item in items {
        acc = interp.call(f, vec![acc, item.clone()])?;
    }
    Ok(acc)
}

/// `(some F COLL)`: the first truthy `(F x)`, or `nil`.
fn some(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let f = function("some", &args[0])?;
    let items = seq(&args[1], "'some' second argument")?;
    for item in items {
        let result = interp.call(f, vec![item.clone()])?;
        if result.is_truthy() {
            return Ok(result);
        }
    }
    Ok(Value::Nil)
}

/// `(every? F COLL)`: is `(F x)` truthy for every element?
fn every(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let f = function("every?", &args[0])?;
    let items = seq(&args[1], "'every?' second argument")?;
    for item in items {
        if !interp.call(f, vec![item.clone()])?.is_truthy() {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
