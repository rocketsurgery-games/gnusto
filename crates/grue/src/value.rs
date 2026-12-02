//! Grue runtime values (`docs/grue-semantics.md` section 1).
//!
//! Every value has exactly one type. Values are immutable and cheap to clone:
//! strings, lists, maps and functions are reference counted, and keywords,
//! symbols and entities are interned [`Name`]s. A port of `src/grue/values.py`
//! and `src/grue/gmap.py`.
//!
//! Python's `==` on values is not the language's; here there is only one
//! equality, [`PartialEq`] on [`Value`], and it is Grue's `=`: same type and
//! structurally equal, with functions equal only to themselves. [`Value`] is
//! also [`Hash`] and [`Eq`] consistently with it, so any value can be a map key.

use std::hash::{Hash, Hasher};
use std::mem;
use std::ops::Deref;
use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Interner, Name};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHasher};

use crate::effects::{Effect, EffectList};
use crate::env::Env;
use crate::error::Result;
use crate::eval::Interp;

/// Runs `f` with at least a guard's worth of native stack, growing the stack
/// on the heap when it runs low. Everything that recurses over a value's
/// structure goes through this, so a deeply nested value cannot overflow the
/// native stack.
pub(crate) fn guarded<R>(f: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(64 * 1024, 1024 * 1024, f)
}

/// A Grue value.
#[derive(Clone, Debug)]
pub enum Value {
    /// `nil`, the absence of a value.
    Nil,
    /// `true` or `false`.
    Bool(bool),
    /// A signed 64-bit integer.
    Int(i64),
    /// An immutable string.
    Str(Rc<str>),
    /// `:name` (the name excludes the colon).
    Keyword(Name),
    /// A symbol, as data (quoted). The name is as written.
    Symbol(Name),
    /// `@name`: a reference to a room, object or event. The name includes the
    /// `@`.
    Entity(Name),
    /// An immutable sequence.
    List(List),
    /// An immutable, insertion-ordered map.
    Map(Map),
    /// A closure or builtin.
    Fn(Rc<Function>),
    /// One effect or outcome, as built by a constructor call such as
    /// `(move @key @player)` or `(success)`. See [`crate::effects`].
    Effect(Rc<Effect>),
    /// A built `(effects ...)` list. See [`crate::effects`].
    EffectList(Rc<EffectList>),
}

impl Value {
    /// A string value.
    #[must_use]
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }

    /// A list value.
    #[must_use]
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(List::new(items))
    }

    /// The type's name, as used in error messages: `nil`, `boolean`,
    /// `integer`, `string`, `keyword`, `symbol`, `entity`, `list`, `map`,
    /// `function`.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) => "integer",
            Value::Str(_) => "string",
            Value::Keyword(_) => "keyword",
            Value::Symbol(_) => "symbol",
            Value::Entity(_) => "entity",
            Value::List(_) => "list",
            Value::Map(_) => "map",
            Value::Fn(_) => "function",
            Value::Effect(e) => e.type_name(),
            Value::EffectList(_) => "effect-list",
        }
    }

    /// Grue truthiness: only `nil` and `false` are falsy.
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    /// Python's truthiness, which is what the runtime's own flag reads
    /// (`:invisible`, `:surface`, `:open`, ...) use: `nil`, `false`, `0`, the
    /// empty string and the empty list are false. A map is always true, as it
    /// is in `gmap.py`. Grue code never sees this; it uses
    /// [`is_truthy`](Self::is_truthy).
    #[must_use]
    pub fn is_flag_set(&self) -> bool {
        match self {
            Value::Nil | Value::Bool(false) | Value::Int(0) => false,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            _ => true,
        }
    }

    /// Whether the value can hold other values, so that dropping it must not
    /// recurse (see [`dismantle`]).
    pub(crate) fn is_collection(&self) -> bool {
        matches!(
            self,
            Value::List(_) | Value::Map(_) | Value::Effect(_) | Value::EffectList(_)
        )
    }

    /// Lowers a quoted syntax tree to a value: `@name` is an entity, `nil`
    /// (in any case) is nil, any other symbol is a symbol, lists and maps
    /// lower elementwise. This is `quote`, and how `:properties` values and
    /// constants quoted in source become data.
    #[must_use]
    pub fn from_datum(expr: &Expr, names: &Interner) -> Value {
        match &expr.kind {
            ExprKind::Symbol(n) => {
                let text = names.resolve(*n);
                if text.starts_with('@') {
                    Value::Entity(*n)
                } else if text.eq_ignore_ascii_case("nil") {
                    Value::Nil
                } else {
                    Value::Symbol(*n)
                }
            }
            ExprKind::Keyword(n) => Value::Keyword(*n),
            ExprKind::Str(s) => Value::str(s),
            ExprKind::Int(i) => Value::Int(*i),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::List(items) => {
                guarded(|| Value::list(items.iter().map(|e| Value::from_datum(e, names)).collect()))
            }
            ExprKind::Map(pairs) => guarded(|| {
                Value::Map(Map::from_pairs(pairs.iter().map(|(k, v)| {
                    (Value::from_datum(k, names), Value::from_datum(v, names))
                })))
            }),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Keyword(a), Value::Keyword(b))
            | (Value::Symbol(a), Value::Symbol(b))
            | (Value::Entity(a), Value::Entity(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                Rc::ptr_eq(&a.0, &b.0)
                    || (a.len() == b.len()
                        && guarded(|| a.iter().zip(b.iter()).all(|(x, y)| x == y)))
            }
            (Value::Map(a), Value::Map(b)) => a == b,
            (Value::Effect(a), Value::Effect(b)) => Rc::ptr_eq(a, b) || guarded(|| a == b),
            (Value::EffectList(a), Value::EffectList(b)) => Rc::ptr_eq(a, b) || guarded(|| a == b),
            (Value::Fn(a), Value::Fn(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        mem::discriminant(self).hash(state);
        match self {
            Value::Nil => {}
            Value::Bool(b) => b.hash(state),
            Value::Int(i) => i.hash(state),
            Value::Str(s) => s.hash(state),
            Value::Keyword(n) | Value::Symbol(n) | Value::Entity(n) => n.hash(state),
            Value::List(items) => guarded(|| {
                items.len().hash(state);
                for item in items.iter() {
                    item.hash(state);
                }
            }),
            Value::Map(map) => map.hash(state),
            Value::Fn(f) => Rc::as_ptr(f).addr().hash(state),
            Value::Effect(e) => guarded(|| e.hash(state)),
            Value::EffectList(l) => guarded(|| l.hash(state)),
        }
    }
}

/// Moves the collections out of `children` onto `stack`, leaving `nil`s, so
/// that dropping a deeply nested value is a loop, not a recursion.
fn defer_collections(children: &mut [Value], stack: &mut Vec<Value>) {
    for child in children {
        if child.is_collection() {
            stack.push(mem::replace(child, Value::Nil));
        }
    }
}

pub(crate) fn dismantle(mut stack: Vec<Value>) {
    while let Some(value) = stack.pop() {
        match value {
            Value::List(mut list) => {
                if let Some(items) = Rc::get_mut(&mut list.0) {
                    defer_collections(items, &mut stack);
                }
            }
            Value::Map(mut map) => map.dismantle_into(&mut stack),
            Value::Effect(mut effect) => {
                if let Some(effect) = Rc::get_mut(&mut effect) {
                    effect.defer_children(&mut stack);
                }
            }
            Value::EffectList(mut list) => {
                if let Some(list) = Rc::get_mut(&mut list) {
                    list.defer_children(&mut stack);
                }
            }
            _ => {}
        }
    }
}

/// An immutable sequence of values.
#[derive(Clone)]
pub struct List(Rc<[Value]>);

impl List {
    /// A list of `items`.
    #[must_use]
    pub fn new(items: Vec<Value>) -> List {
        List(Rc::from(items))
    }

    /// The elements.
    #[must_use]
    pub fn as_slice(&self) -> &[Value] {
        &self.0
    }
}

impl Deref for List {
    type Target = [Value];

    fn deref(&self) -> &[Value] {
        &self.0
    }
}

impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl Drop for List {
    fn drop(&mut self) {
        if let Some(items) = Rc::get_mut(&mut self.0)
            && items.iter().any(Value::is_collection)
        {
            let mut stack = Vec::new();
            defer_collections(items, &mut stack);
            dismantle(stack);
        }
    }
}

/// An immutable, insertion-ordered map from any value to any value.
///
/// Keys are compared with Grue's `=`: `1` and `true` are different keys, and a
/// string key never matches a keyword key. Re-associating an existing key
/// keeps its position, and equality ignores order. Every update returns a new
/// map.
#[derive(Clone, Default)]
pub struct Map(Rc<IndexMap<Value, Value, FxBuildHasher>>);

impl Map {
    /// The empty map.
    #[must_use]
    pub fn new() -> Map {
        Map::default()
    }

    /// A map of `pairs`; a repeated key keeps its first position and its last
    /// value.
    pub fn from_pairs(pairs: impl IntoIterator<Item = (Value, Value)>) -> Map {
        Map(Rc::new(pairs.into_iter().collect()))
    }

    /// The number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the map has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The value for `key`, if present (a present `nil` is `Some(Nil)`).
    #[must_use]
    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.0.get(key)
    }

    /// Whether `key` is present.
    #[must_use]
    pub fn contains(&self, key: &Value) -> bool {
        self.0.contains_key(key)
    }

    /// The entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.0.iter()
    }

    /// The keys in insertion order.
    pub fn keys(&self) -> impl Iterator<Item = &Value> {
        self.0.keys()
    }

    /// The values in insertion order.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.values()
    }

    /// A new map with `key` set to `value`; an existing key keeps its place.
    #[must_use]
    pub fn assoc(&self, key: Value, value: Value) -> Map {
        let mut entries = (*self.0).clone();
        entries.insert(key, value);
        Map(Rc::new(entries))
    }

    /// A new map without `key`; the other entries keep their order.
    #[must_use]
    pub fn dissoc(&self, key: &Value) -> Map {
        let mut entries = (*self.0).clone();
        entries.shift_remove(key);
        Map(Rc::new(entries))
    }

    fn dismantle_into(&mut self, stack: &mut Vec<Value>) {
        if let Some(entries) = Rc::get_mut(&mut self.0) {
            for (k, v) in mem::take(entries) {
                for value in [k, v] {
                    if value.is_collection() {
                        stack.push(value);
                    }
                }
            }
        }
    }
}

impl PartialEq for Map {
    /// Same keys with equal values; order does not matter.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
            || (self.len() == other.len()
                && guarded(|| {
                    self.iter()
                        .all(|(k, v)| other.get(k).is_some_and(|found| found == v))
                }))
    }
}

impl Eq for Map {}

impl Hash for Map {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Equality ignores order, so the hash must too: sum the hashes of the
        // entries.
        guarded(|| {
            let mut sum = 0u64;
            for (k, v) in self.iter() {
                let mut entry = FxHasher::default();
                k.hash(&mut entry);
                v.hash(&mut entry);
                sum = sum.wrapping_add(entry.finish());
            }
            self.len().hash(state);
            sum.hash(state);
        });
    }
}

impl std::fmt::Debug for Map {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        self.dismantle_into(&mut stack);
        dismantle(stack);
    }
}

/// A function value: a closure over its defining environment, or a builtin.
#[derive(Debug)]
pub enum Function {
    /// `(fn (?x) ...)`, or a top-level `defn` (which captures nothing).
    Closure(Closure),
    /// A function implemented in Rust.
    Builtin(Builtin),
}

impl Function {
    /// The number of parameters of a closure; `None` for a builtin.
    #[must_use]
    pub fn param_count(&self) -> Option<usize> {
        match self {
            Function::Closure(c) => Some(c.params.len()),
            Function::Builtin(_) => None,
        }
    }
}

/// A user-defined function.
pub struct Closure {
    /// The parameter names, exactly as written (`?x` and `x` are different).
    pub params: Vec<Name>,
    /// The body expression.
    pub body: Rc<Expr>,
    /// The lexical environment at the point of definition.
    pub env: Env,
}

impl std::fmt::Debug for Closure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Closure/{}", self.params.len())
    }
}

/// The Rust signature of a builtin: the evaluated arguments in, a value out.
pub type BuiltinFn = fn(&mut Interp, &[Value]) -> Result<Value>;

/// A function implemented in Rust.
#[derive(Clone, Copy)]
pub struct Builtin {
    /// The name it is called by.
    pub name: &'static str,
    /// The fewest arguments it accepts.
    pub min_args: usize,
    /// The most arguments it accepts, if limited.
    pub max_args: Option<usize>,
    /// The implementation.
    pub func: BuiltinFn,
}

impl std::fmt::Debug for Builtin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Builtin({})", self.name)
    }
}

impl Builtin {
    /// A builtin accepting `min..=max` arguments (any number above `min` when
    /// `max` is `None`).
    #[must_use]
    pub const fn new(
        name: &'static str,
        min_args: usize,
        max_args: Option<usize>,
        func: BuiltinFn,
    ) -> Builtin {
        Builtin {
            name,
            min_args,
            max_args,
            func,
        }
    }

    /// Whether `n` arguments are acceptable.
    #[must_use]
    pub fn accepts(&self, n: usize) -> bool {
        n >= self.min_args && self.max_args.is_none_or(|max| n <= max)
    }
}
