//! Lists, maps, strings and ranges (spec sections 4 and 5).

use crate::error::{ErrorKind, GrueError, Result};
use crate::eval::Interp;
use crate::print;
use crate::value::{Builtin, List, Map, Value};

use super::seq;

pub(super) const TABLE: &[Builtin] = &[
    Builtin::new("nth", 2, Some(3), nth),
    Builtin::new("list-set", 3, Some(3), list_set),
    Builtin::new("concat", 0, None, concat),
    Builtin::new("rest", 1, Some(1), rest),
    Builtin::new("count", 1, Some(1), count),
    Builtin::new("cons", 2, Some(2), cons),
    Builtin::new("get-in", 2, Some(3), get_in),
    Builtin::new("hash-map", 0, None, hash_map),
    Builtin::new("get", 2, Some(3), get),
    Builtin::new("assoc", 3, None, assoc),
    Builtin::new("assoc-in", 3, Some(3), assoc_in),
    Builtin::new("dissoc", 1, None, dissoc),
    Builtin::new("keys", 1, Some(1), keys),
    Builtin::new("vals", 1, Some(1), vals),
    Builtin::new("contains?", 2, Some(2), contains),
    Builtin::new("range", 1, Some(3), range),
    Builtin::new("join", 2, Some(2), join),
    Builtin::new("print", 0, None, print_),
];

fn index_error(index: i64, what: &str, len: usize) -> GrueError {
    GrueError::index(format!(
        "Index {index} out of bounds for {what} of size {len}"
    ))
}

/// `(nth COLL INDEX [NOT-FOUND])`: the element at INDEX of a list, or the
/// character of a string. Out of range is an `index` error unless NOT-FOUND is
/// given. `nil` is the empty list.
fn nth(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let Value::Int(index) = &args[1] else {
        return Err(GrueError::type_error(format!(
            "'nth' index must be int, got {}",
            args[1].type_name()
        )));
    };
    let found = |len: usize| usize::try_from(*index).ok().filter(|i| *i < len);
    let element = match &args[0] {
        Value::List(items) => found(items.len())
            .map(|i| items[i].clone())
            .ok_or(items.len()),
        Value::Nil => Err(0),
        Value::Str(s) => {
            let len = s.chars().count();
            found(len)
                .and_then(|i| s.chars().nth(i))
                .map(|c| Value::str(&c.to_string()))
                .ok_or(len)
        }
        other => {
            return Err(GrueError::type_error(format!(
                "'nth' expects sequence, got {}",
                other.type_name()
            )));
        }
    };
    match (element, args.get(2)) {
        (Ok(v), _) => Ok(v),
        (Err(_), Some(not_found)) => Ok(not_found.clone()),
        (Err(len), None) => Err(index_error(*index, "collection", len)),
    }
}

/// `(list-set LIST INDEX VALUE)`: a new list with the element at INDEX replaced.
fn list_set(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let Value::Int(index) = &args[1] else {
        return Err(GrueError::type_error(format!(
            "'list-set' index must be int, got {}",
            args[1].type_name()
        )));
    };
    let items = seq(&args[0], "'list-set' collection")?;
    let Some(at) = usize::try_from(*index).ok().filter(|i| *i < items.len()) else {
        return Err(index_error(*index, "list", items.len()));
    };
    let mut items = items.to_vec();
    items[at] = args[2].clone();
    Ok(Value::list(items))
}

fn concat(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let mut out = Vec::new();
    for a in args {
        out.extend_from_slice(seq(a, "'concat' argument")?);
    }
    Ok(Value::list(out))
}

/// `(rest COLL)`: all but the first element. A string's rest is a list of its
/// remaining characters.
fn rest(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    match &args[0] {
        Value::Str(s) => Ok(Value::list(
            s.chars()
                .skip(1)
                .map(|c| Value::str(&c.to_string()))
                .collect(),
        )),
        other => {
            let items = seq(other, "'rest' argument")?;
            Ok(Value::list(items.iter().skip(1).cloned().collect()))
        }
    }
}

fn count(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let n = match &args[0] {
        Value::Nil => 0,
        Value::List(items) => items.len(),
        Value::Str(s) => s.chars().count(),
        Value::Map(m) => m.len(),
        other => {
            return Err(GrueError::type_error(format!(
                "'count' expects sequence, got {}",
                other.type_name()
            )));
        }
    };
    Ok(Value::Int(i64::try_from(n).expect("a length fits in i64")))
}

fn cons(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let items = seq(&args[1], "'cons' second argument")?;
    let mut out = Vec::with_capacity(items.len() + 1);
    out.push(args[0].clone());
    out.extend_from_slice(items);
    Ok(Value::list(out))
}

/// One step of `get-in`: `Some(value)` if the key is found.
fn lookup_step(interp: &Interp<'_>, target: &Value, key: &Value) -> Result<Option<Value>> {
    match target {
        Value::Map(m) => Ok(m.get(key).cloned()),
        Value::Entity(entity) => match key {
            Value::Keyword(prop) if interp.world.has_property(*entity, *prop) => {
                interp.world.property(*entity, *prop).map(Some)
            }
            _ => Ok(None),
        },
        Value::List(items) => Ok(match key {
            Value::Int(i) => usize::try_from(*i).ok().and_then(|i| items.get(i)).cloned(),
            _ => None,
        }),
        other => Err(GrueError::type_error(format!(
            "'get-in' cannot look inside a {}",
            other.type_name()
        ))),
    }
}

/// `(get-in TARGET KEYS [DEFAULT])`: traverses nested maps, lists (by index)
/// and entities (by property). A key missing at any step gives DEFAULT, as
/// does a final `nil`.
fn get_in(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let keys = seq(&args[1], "'get-in' keys")?;
    let default = args.get(2).cloned().unwrap_or(Value::Nil);
    let mut current = args[0].clone();
    for key in keys {
        if matches!(current, Value::Nil) {
            return Ok(default);
        }
        match lookup_step(interp, &current, key)? {
            Some(next) => current = next,
            None => return Ok(default),
        }
    }
    Ok(if matches!(current, Value::Nil) {
        default
    } else {
        current
    })
}

fn hash_map(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    if args.len() % 2 != 0 {
        return Err(GrueError::arity(format!(
            "'hash-map' expects 2 arguments per entry (key value), got {}",
            args.len()
        )));
    }
    Ok(Value::Map(Map::from_pairs(
        args.chunks_exact(2)
            .map(|kv| (kv[0].clone(), kv[1].clone())),
    )))
}

/// `(get COLL KEY [DEFAULT])`: a map's value, or a list's element by index.
/// `nil` is the empty collection.
fn get(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let default = args.get(2).cloned().unwrap_or(Value::Nil);
    match &args[0] {
        Value::Nil => Ok(default),
        Value::Map(m) => Ok(m.get(&args[1]).cloned().unwrap_or(default)),
        Value::List(items) => Ok(match &args[1] {
            Value::Int(i) => usize::try_from(*i)
                .ok()
                .and_then(|i| items.get(i))
                .cloned()
                .unwrap_or(default),
            _ => default,
        }),
        other => Err(GrueError::type_error(format!(
            "'get' expects a map or list, got {}",
            other.type_name()
        ))),
    }
}

/// `v` as a map; `nil` is the empty map.
fn as_map(v: &Value, op: &str) -> Result<Map> {
    match v {
        Value::Map(m) => Ok(m.clone()),
        Value::Nil => Ok(Map::new()),
        other => Err(GrueError::type_error(format!(
            "'{op}' expects a map, got {}",
            other.type_name()
        ))),
    }
}

fn assoc(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    if args.len() % 2 == 0 {
        return Err(GrueError::arity(format!(
            "'assoc' expects a map and key/value pairs, got {} arguments",
            args.len()
        )));
    }
    let mut map = as_map(&args[0], "assoc")?;
    for kv in args[1..].chunks_exact(2) {
        map = map.assoc(kv[0].clone(), kv[1].clone());
    }
    Ok(Value::Map(map))
}

fn dissoc(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let mut map = as_map(&args[0], "dissoc")?;
    for key in &args[1..] {
        map = map.dissoc(key);
    }
    Ok(Value::Map(map))
}

fn keys(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::list(
        as_map(&args[0], "keys")?.keys().cloned().collect(),
    ))
}

fn vals(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::list(
        as_map(&args[0], "vals")?.values().cloned().collect(),
    ))
}

fn contains(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(
        as_map(&args[0], "contains?")?.contains(&args[1]),
    ))
}

/// `(assoc-in COLL KEYS VALUE)`: sets a value at a nested path, creating maps
/// for `nil` and missing levels; a list level is indexed by integer.
fn assoc_in(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let keys = seq(&args[1], "'assoc-in' keys")?;
    if keys.is_empty() {
        return Err(GrueError::type_error(
            "'assoc-in' keys must be a non-empty list",
        ));
    }
    assoc_path(&args[0], keys, &args[2])
}

fn assoc_path(coll: &Value, path: &[Value], value: &Value) -> Result<Value> {
    let Some((key, rest)) = path.split_first() else {
        return Ok(value.clone());
    };
    crate::value::guarded(|| match coll {
        Value::Nil => {
            let inner = assoc_path(&Value::Nil, rest, value)?;
            Ok(Value::Map(Map::new().assoc(key.clone(), inner)))
        }
        Value::Map(m) => {
            let inner = assoc_path(m.get(key).unwrap_or(&Value::Nil), rest, value)?;
            Ok(Value::Map(m.assoc(key.clone(), inner)))
        }
        Value::List(items) => {
            let index = match key {
                Value::Int(i) if *i >= 0 => usize::try_from(*i).ok(),
                _ => None,
            }
            .ok_or_else(|| {
                GrueError::type_error(format!(
                    "cannot index a list with {} {}",
                    key.type_name(),
                    print::readable(key, &grue_syntax::Interner::new())
                ))
            })?;
            let mut new = items.to_vec();
            if new.len() <= index {
                new.resize(index + 1, Value::Nil);
            }
            new[index] = assoc_path(&new[index], rest, value)?;
            Ok(Value::List(List::new(new)))
        }
        other => Err(GrueError::type_error(format!(
            "cannot associate into a {}",
            other.type_name()
        ))),
    })
}

/// `(range END)`, `(range START END)`, `(range START END STEP)`.
fn range(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let mut ints = Vec::with_capacity(args.len());
    for (i, a) in args.iter().enumerate() {
        match a {
            Value::Int(n) => ints.push(*n),
            other => {
                return Err(GrueError::type_error(format!(
                    "'range' argument {} must be int, got {}",
                    i + 1,
                    other.type_name()
                )));
            }
        }
    }
    let (start, end, step) = match ints.as_slice() {
        [end] => (0, *end, 1),
        [start, end] => (*start, *end, 1),
        [start, end, step] => (*start, *end, *step),
        _ => unreachable!("arity is checked by the builtin table"),
    };
    if step == 0 {
        return Err(GrueError::type_error("'range' step must not be zero"));
    }
    let mut out = Vec::new();
    let mut at = start;
    while if step > 0 { at < end } else { at > end } {
        out.push(Value::Int(at));
        match at.checked_add(step) {
            Some(next) => at = next,
            None => break,
        }
    }
    Ok(Value::list(out))
}

/// `(join SEPARATOR COLL)`: the display forms of the elements, separated.
fn join(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    let names = interp.names();
    let separator = print::display(&args[0], names);
    let parts = match &args[1] {
        Value::Nil => Vec::new(),
        Value::List(items) => items.iter().map(|v| print::display(v, names)).collect(),
        other => {
            return Err(GrueError::new(
                ErrorKind::TypeError,
                format!("'join' expects sequence, got {}", other.type_name()),
            ));
        }
    };
    Ok(Value::str(&parts.join(&separator)))
}

/// `(print X ...)`: records the readable form of each value, one per line (see
/// [`Interp::take_output`]); returns the last value, or `nil`.
fn print_(interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    for a in args {
        let line = print::readable(a, interp.names());
        interp.push_output(line);
    }
    Ok(args.last().cloned().unwrap_or(Value::Nil))
}
