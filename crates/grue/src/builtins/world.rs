//! Queries about the world: entities, locations, exits, descriptions and the
//! event queue. Each one asks the evaluator's [`WorldState`](crate::WorldState).
//!
//! An entity argument is an entity or `nil` (an unset action binding names
//! nothing); anything else is a `type-error`, so a list or function can never
//! reach the world.

use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Name};

use crate::env::{self, Env};
use crate::error::{ErrorKind, GrueError, Result};
use crate::eval::Interp;
use crate::print;
use crate::value::{Builtin, Value};

pub(super) const TABLE: &[Builtin] = &[
    Builtin::new("player", 0, Some(0), player),
    Builtin::new("loc", 1, Some(1), loc),
    Builtin::new("desc", 1, Some(1), desc),
    Builtin::new("ldesc", 1, Some(1), ldesc),
    Builtin::new("visible?", 1, Some(1), is_visible),
    Builtin::new("inside?", 2, Some(2), inside),
    Builtin::new("room?", 1, Some(1), is_room),
    Builtin::new("in-room?", 2, None, in_room),
    Builtin::new("contents", 1, Some(1), contents),
    Builtin::new("visible", 0, Some(0), visible),
    Builtin::new("exits", 0, Some(0), exits),
    Builtin::new("room-description", 0, Some(1), room_description),
    Builtin::new("exit?", 2, Some(2), exit_exists),
    Builtin::new("exit-to", 2, Some(2), exit_to),
    Builtin::new("exit-via", 2, Some(2), exit_via),
];

/// An entity argument: `Some(entity)`, or `None` for `nil`.
fn entity_arg(op: &str, v: &Value) -> Result<Option<Name>> {
    match v {
        Value::Entity(n) => Ok(Some(*n)),
        Value::Nil => Ok(None),
        other => Err(GrueError::type_error(format!(
            "'{op}' expects an entity, got {}",
            other.type_name()
        ))),
    }
}

fn entity_or_nil(n: Option<Name>) -> Value {
    n.map_or(Value::Nil, Value::Entity)
}

fn player(interp: &mut Interp, _: &[Value]) -> Result<Value> {
    interp
        .world
        .player()
        .map(Value::Entity)
        .ok_or_else(|| GrueError::unbound("The world has no player"))
}

fn loc(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let entity = entity_arg("loc", &args[0])?;
    Ok(entity_or_nil(entity.and_then(|e| interp.world.location(e))))
}

fn is_visible(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let entity = entity_arg("visible?", &args[0])?;
    Ok(Value::Bool(
        entity.is_some_and(|e| interp.world.is_visible(e)),
    ))
}

fn is_room(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let entity = entity_arg("room?", &args[0])?;
    Ok(Value::Bool(entity.is_some_and(|e| interp.world.is_room(e))))
}

/// `(inside? OBJ CONTAINER)`: is OBJ in CONTAINER, directly or through
/// containers (up to ten levels, and not through a room)?
fn inside(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    const MAX_DEPTH: usize = 10;
    let obj = entity_arg("inside?", &args[0])?;
    let container = entity_arg("inside?", &args[1])?;
    let mut current = obj;
    for _ in 0..MAX_DEPTH {
        let Some(location) = current.and_then(|c| interp.world.location(c)) else {
            return Ok(Value::Bool(false));
        };
        if Some(location) == container {
            return Ok(Value::Bool(true));
        }
        if interp.world.is_room(location) {
            return Ok(Value::Bool(false));
        }
        current = Some(location);
    }
    Ok(Value::Bool(false))
}

/// `(in-room? OBJ ROOM ...)`: is OBJ's location one of the rooms?
fn in_room(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let obj = entity_arg("in-room?", &args[0])?;
    let Some(location) = obj.and_then(|o| interp.world.location(o)) else {
        return Ok(Value::Bool(false));
    };
    Ok(Value::Bool(
        args[1..]
            .iter()
            .any(|room| *room == Value::Entity(location)),
    ))
}

fn contents(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let items = match entity_arg("contents", &args[0])? {
        Some(container) => interp
            .world
            .contents(container)
            .into_iter()
            .map(Value::Entity)
            .collect(),
        None => Vec::new(),
    };
    Ok(Value::list(items))
}

fn visible(interp: &mut Interp, _: &[Value]) -> Result<Value> {
    let world = Rc::clone(&interp.world);
    Ok(Value::list(
        world
            .visible_objects(interp)?
            .into_iter()
            .map(Value::Entity)
            .collect(),
    ))
}

/// `(exits)`: a map from direction (a string) to destination (an entity).
fn exits(interp: &mut Interp, _: &[Value]) -> Result<Value> {
    Ok(Value::Map(crate::value::Map::from_pairs(
        interp
            .world
            .exits()
            .into_iter()
            .map(|(direction, to)| (Value::str(&direction), Value::Entity(to))),
    )))
}

fn room_description(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let room = match args.first() {
        Some(v) => entity_arg("room-description", v)?,
        None => None,
    };
    let world = Rc::clone(&interp.world);
    Ok(Value::str(&world.room_description(interp, room)?))
}

/// The exit of `actor`'s room in `direction`. A direction that is not a string
/// names no exit.
fn find_exit(interp: &Interp, op: &str, args: &[Value]) -> Result<Option<crate::state::Exit>> {
    let actor = entity_arg(op, &args[0])?;
    Ok(match (actor, &args[1]) {
        (Some(actor), Value::Str(direction)) => interp.world.exit(actor, direction),
        _ => None,
    })
}

fn exit_exists(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    Ok(Value::Bool(find_exit(interp, "exit?", args)?.is_some()))
}

fn exit_to(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let found = find_exit(interp, "exit-to", args)?;
    Ok(entity_or_nil(found.and_then(|e| e.destination)))
}

fn exit_via(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let found = find_exit(interp, "exit-via", args)?;
    Ok(entity_or_nil(found.and_then(|e| e.via)))
}

// --- descriptions ------------------------------------------------------------

fn desc(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    describe(interp, "desc", &args[0], |w, e| w.description(e))
}

fn ldesc(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    describe(interp, "ldesc", &args[0], |w, e| w.ldesc(e))
}

/// An entity's description: a string is itself; `(fn () body)` evaluates the
/// body with `?self` bound to the entity; any other expression is evaluated
/// with `?self` bound and displayed. No description is the empty string.
///
/// The expression is evaluated in a fresh environment: it sees `?self`, the
/// action bindings and the globals, not the lexical variables of the caller.
fn describe(
    interp: &mut Interp,
    op: &str,
    arg: &Value,
    get: fn(&dyn crate::WorldState, Name) -> Option<Rc<Expr>>,
) -> Result<Value> {
    let Some(entity) = entity_arg(op, arg)? else {
        return Ok(Value::str(""));
    };
    let Some(expr) = get(&*interp.world, entity) else {
        return Ok(Value::str(""));
    };
    eval_description(interp, entity, &expr)
}

/// Evaluates a description expression of `entity`: a string is itself, and
/// anything else is evaluated with `?self` bound to the entity.
pub(crate) fn eval_description(interp: &mut Interp, entity: Name, expr: &Expr) -> Result<Value> {
    if let ExprKind::Str(s) = &expr.kind {
        return Ok(Value::str(s));
    }
    let self_name = interp.names.intern("?self");
    let env: Env = env::extend(&None, self_name, Value::Entity(entity));
    let fn_name = interp.names.intern("fn");
    if let ExprKind::List(parts) = &expr.kind
        && matches!(parts.first().map(|p| &p.kind), Some(ExprKind::Symbol(n)) if *n == fn_name)
    {
        if parts.len() < 3 {
            return Err(GrueError::arity(format!(
                "'fn' requires params and body, got {}",
                grue_syntax::to_string(expr, &interp.names)
            )));
        }
        let body = interp.body_expr(&parts[2..]);
        return interp.eval(&body, &env);
    }
    let value = interp.eval(expr, &env)?;
    Ok(Value::str(&print::display(&value, &interp.names)))
}

// --- special forms -----------------------------------------------------------

/// `(prop OBJ PROP)`: a property by name. A bare symbol or keyword PROP is
/// the name itself; any other form is evaluated and must give a keyword or a
/// string.
pub(crate) fn sf_prop(interp: &mut Interp, items: &[Expr], env: &Env) -> Result<Value> {
    if items.len() != 3 {
        return Err(GrueError::arity(format!(
            "'prop' expects 2 arguments, got {}",
            items.len() - 1
        )));
    }
    let object = interp.eval(&items[1], env)?;
    let entity = entity_arg("prop", &object)?;
    let prop = match &items[2].kind {
        ExprKind::Symbol(n) | ExprKind::Keyword(n) => *n,
        _ => match interp.eval(&items[2], env)? {
            Value::Keyword(n) => n,
            Value::Str(s) => interp.names.intern(&s),
            other => {
                return Err(GrueError::type_error(format!(
                    "'prop' expects a property name, got {}",
                    other.type_name()
                )));
            }
        },
    };
    match entity {
        Some(entity) => interp.world.property(entity, prop).map_err(|e| {
            if e.kind == ErrorKind::UndeclaredProperty {
                GrueError::new(
                    ErrorKind::UndeclaredProperty,
                    format!(
                        "Undeclared property read: (prop {} {})",
                        interp.names.resolve(entity),
                        interp.names.resolve(prop)
                    ),
                )
            } else {
                e
            }
        }),
        None => Ok(Value::Nil),
    }
}

/// `(queued? EVENT)`: is the event queued? A bare symbol `name` is the event's
/// name; any other form is evaluated to an entity.
pub(crate) fn sf_queued(interp: &mut Interp, items: &[Expr], env: &Env) -> Result<Value> {
    if items.len() != 2 {
        return Err(GrueError::arity(format!(
            "'queued?' expects 1 argument, got {}",
            items.len() - 1
        )));
    }
    let event = match &items[1].kind {
        ExprKind::Symbol(n) if !is_variable_or_entity(interp.names.resolve(*n)) => {
            let name = interp.names.resolve(*n).to_owned();
            interp.event_entity(&name)
        }
        _ => match interp.eval(&items[1], env)? {
            Value::Entity(n) => n,
            Value::Str(s) => interp.event_entity(&s),
            Value::Nil => return Ok(Value::Bool(false)),
            other => {
                return Err(GrueError::type_error(format!(
                    "'queued?' expects an event, got {}",
                    other.type_name()
                )));
            }
        },
    };
    Ok(Value::Bool(interp.world.is_queued(event)))
}

fn is_variable_or_entity(name: &str) -> bool {
    name.starts_with(['@', '?'])
}
