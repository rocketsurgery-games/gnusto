//! Numbers, equality and printing (spec sections 1, 3 and 4).

use crate::error::{ErrorKind, GrueError, Result};
use crate::eval::Interp;
use crate::print;
use crate::value::{Builtin, Value};

use super::require_int;

pub(super) const TABLE: &[Builtin] = &[
    Builtin::new("+", 0, None, add),
    Builtin::new("-", 1, None, sub),
    Builtin::new("*", 0, None, mul),
    Builtin::new("/", 2, None, div),
    Builtin::new("mod", 2, Some(2), modulo),
    Builtin::new("=", 1, None, eq),
    Builtin::new("not=", 1, None, not_eq),
    Builtin::new("<", 1, None, lt),
    Builtin::new(">", 1, None, gt),
    Builtin::new("<=", 1, None, lte),
    Builtin::new(">=", 1, None, gte),
    Builtin::new("nil?", 1, Some(1), is_nil),
    Builtin::new("not", 1, Some(1), not),
    Builtin::new("list", 0, None, list),
    Builtin::new("str", 0, None, str_),
    Builtin::new("pr-str", 0, None, pr_str),
];

fn overflow(op: &str) -> GrueError {
    GrueError::new(ErrorKind::Overflow, format!("integer overflow in '{op}'"))
}

fn add(_: &mut Interp, args: &[Value]) -> Result<Value> {
    // Check every operand before adding, as `(+ 1 "a")` is a type error even
    // after an overflow would have happened.
    let ints = args
        .iter()
        .map(|a| require_int(a, "+"))
        .collect::<Result<Vec<_>>>()?;
    let mut sum = 0i64;
    for i in ints {
        sum = sum.checked_add(i).ok_or_else(|| overflow("+"))?;
    }
    Ok(Value::Int(sum))
}

fn sub(_: &mut Interp, args: &[Value]) -> Result<Value> {
    let ints = args
        .iter()
        .map(|a| require_int(a, "-"))
        .collect::<Result<Vec<_>>>()?;
    if let [only] = ints.as_slice() {
        return only
            .checked_neg()
            .map(Value::Int)
            .ok_or_else(|| overflow("-"));
    }
    let mut result = ints[0];
    for i in &ints[1..] {
        result = result.checked_sub(*i).ok_or_else(|| overflow("-"))?;
    }
    Ok(Value::Int(result))
}

fn mul(_: &mut Interp, args: &[Value]) -> Result<Value> {
    let ints = args
        .iter()
        .map(|a| require_int(a, "*"))
        .collect::<Result<Vec<_>>>()?;
    let mut product = 1i64;
    for i in ints {
        product = product.checked_mul(i).ok_or_else(|| overflow("*"))?;
    }
    Ok(Value::Int(product))
}

/// Floor division: the quotient rounded toward negative infinity.
fn floor_div(a: i64, b: i64) -> Option<i64> {
    let q = a.checked_div(b)?;
    Some(if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    })
}

fn div(_: &mut Interp, args: &[Value]) -> Result<Value> {
    let ints = args
        .iter()
        .map(|a| require_int(a, "/"))
        .collect::<Result<Vec<_>>>()?;
    let mut result = ints[0];
    for divisor in &ints[1..] {
        if *divisor == 0 {
            return Err(GrueError::new(ErrorKind::DivByZero, "Division by zero"));
        }
        result = floor_div(result, *divisor).ok_or_else(|| overflow("/"))?;
    }
    Ok(Value::Int(result))
}

/// Floor modulo: the result takes the sign of the divisor.
fn modulo(_: &mut Interp, args: &[Value]) -> Result<Value> {
    let x = require_int(&args[0], "mod")?;
    let y = require_int(&args[1], "mod")?;
    if y == 0 {
        return Err(GrueError::new(ErrorKind::DivByZero, "Modulo by zero"));
    }
    // `i64::MIN % -1` overflows in Rust; the mathematical result is 0.
    let r = x.checked_rem(y).unwrap_or(0);
    Ok(Value::Int(if r != 0 && ((r < 0) != (y < 0)) {
        r + y
    } else {
        r
    }))
}

fn all_equal(args: &[Value]) -> bool {
    args[1..].iter().all(|v| *v == args[0])
}

fn eq(_: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(all_equal(args)))
}

fn not_eq(_: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(!all_equal(args)))
}

/// Variadic integer ordering: every adjacent pair must satisfy `ok`.
fn compare(op: &str, args: &[Value], ok: fn(i64, i64) -> bool) -> Result<Value> {
    let ints = args
        .iter()
        .map(|a| require_int(a, op))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Bool(ints.windows(2).all(|w| ok(w[0], w[1]))))
}

fn lt(_: &mut Interp, args: &[Value]) -> Result<Value> {
    compare("<", args, |a, b| a < b)
}

fn gt(_: &mut Interp, args: &[Value]) -> Result<Value> {
    compare(">", args, |a, b| a > b)
}

fn lte(_: &mut Interp, args: &[Value]) -> Result<Value> {
    compare("<=", args, |a, b| a <= b)
}

fn gte(_: &mut Interp, args: &[Value]) -> Result<Value> {
    compare(">=", args, |a, b| a >= b)
}

fn is_nil(_: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(matches!(args[0], Value::Nil)))
}

fn not(_: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(!args[0].is_truthy()))
}

fn list(_: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::list(args.to_vec()))
}

/// `(str x ...)`: the display forms, concatenated.
fn str_(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let mut out = String::new();
    for a in args {
        print::write_display(&mut out, a, interp.names());
    }
    Ok(Value::str(&out))
}

/// `(pr-str x ...)`: the readable forms, joined by a space.
fn pr_str(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let parts: Vec<String> = args
        .iter()
        .map(|a| print::readable(a, interp.names()))
        .collect();
    Ok(Value::str(&parts.join(" ")))
}
