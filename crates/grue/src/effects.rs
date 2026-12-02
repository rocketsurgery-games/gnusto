//! Effect and outcome values (`docs/grue-semantics.md` section 6).
//!
//! Grue code is pure. An effect or outcome is a *value*, built by an ordinary
//! call with evaluated arguments:
//!
//! ```scheme
//! (effects
//!   (move ?self ?actor)
//!   (narrate "Taken.")
//!   (success))
//! ```
//!
//! This module is a port of `src/grue/effects.py`: the typed values, the
//! constructors that check their arguments, and `(effects ...)` with its
//! splicing, nil-dropping and exactly-one-outcome validation. Nothing here
//! touches game state: *applying* a [`Mutation`] and interpreting an
//! [`Outcome`] belong to the runtime.
//!
//! The vocabulary is closed:
//!
//! * **mutations** ([`Mutation`], named by [`MutationKind`]): `move`, `take`,
//!   `set`, `set-in`, `inc`, `dec`, `queue`, `dequeue`, `expose`
//! * **output** ([`Output`]): `narrate`, `say`, `focus`, `reveal`,
//!   `emphasize`, `splash`, `sfx`
//! * **outcomes** ([`Outcome`]): `success`, `blocked`, `redirect`, `default`,
//!   `victory`
//!
//! [`Mutation`] is the one list of state changes. Whatever interprets it (the
//! runtime, `frotz`'s effect analysis) matches it without a `_` arm, so a new
//! head is a compile error there.

use std::mem;
use std::rc::Rc;

use grue_syntax::{Interner, Name};

use crate::error::{GrueError, Result};
use crate::value::{List, Map, Value};

// --- the vocabulary ----------------------------------------------------------

/// The heads of the closed set of state changes an effect list can make:
/// `MutationKind` in `effects.py`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutationKind {
    /// `(move OBJ DEST)`
    Move,
    /// `(take OBJ)`
    Take,
    /// `(set OBJ :prop VALUE)`
    Set,
    /// `(set-in OBJ '(:prop key ...) VALUE)`
    SetIn,
    /// `(inc OBJ :prop [AMOUNT])`
    Inc,
    /// `(dec OBJ :prop [AMOUNT])`
    Dec,
    /// `(queue EVENT [COUNTDOWN])`
    Queue,
    /// `(dequeue EVENT)`
    Dequeue,
    /// `(expose OBJ)`
    Expose,
}

impl MutationKind {
    /// Every kind, in the order of `MutationKind` in `effects.py`.
    pub const ALL: [MutationKind; 9] = [
        Self::Move,
        Self::Take,
        Self::Set,
        Self::SetIn,
        Self::Inc,
        Self::Dec,
        Self::Queue,
        Self::Dequeue,
        Self::Expose,
    ];

    /// The head as written in source: `move`, `set-in`, ...
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Take => "take",
            Self::Set => "set",
            Self::SetIn => "set-in",
            Self::Inc => "inc",
            Self::Dec => "dec",
            Self::Queue => "queue",
            Self::Dequeue => "dequeue",
            Self::Expose => "expose",
        }
    }

    /// The kind with head `name`, if there is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == name)
    }
}

/// A state change. Each variant holds its arguments, already evaluated and
/// type-checked, so applying one never evaluates anything.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mutation {
    /// `(move OBJ DEST)`; a `nil` destination removes the object from the
    /// world.
    Move {
        /// The object moved.
        obj: Name,
        /// Where it goes.
        dest: Option<Name>,
    },
    /// `(take OBJ)`: move OBJ to the player.
    Take {
        /// The object taken.
        obj: Name,
    },
    /// `(set OBJ :prop VALUE)`
    Set {
        /// The entity written.
        obj: Name,
        /// The property (a keyword's name).
        prop: Name,
        /// The new value.
        value: Value,
    },
    /// `(set-in OBJ '(:prop key ...) VALUE)`: sets a nested value inside a
    /// property, creating maps as needed (like `assoc-in`).
    SetIn {
        /// The entity written.
        obj: Name,
        /// The path: a non-empty list whose first element is the property (a
        /// keyword) and the rest index into its value.
        path: Rc<[Value]>,
        /// The new value.
        value: Value,
    },
    /// `(inc OBJ :prop [AMOUNT])`
    Inc {
        /// The entity written.
        obj: Name,
        /// The integer property.
        prop: Name,
        /// The amount, `None` (meaning 1) if not given.
        amount: Option<i64>,
    },
    /// `(dec OBJ :prop [AMOUNT])`
    Dec {
        /// The entity written.
        obj: Name,
        /// The integer property.
        prop: Name,
        /// The amount, `None` (meaning 1) if not given.
        amount: Option<i64>,
    },
    /// `(queue EVENT [COUNTDOWN])`
    Queue {
        /// The event.
        event: Name,
        /// Turns until it fires; `None` is indefinite.
        countdown: Option<i64>,
    },
    /// `(dequeue EVENT)`
    Dequeue {
        /// The event.
        event: Name,
    },
    /// `(expose OBJ)`: sets the object's `:known` property.
    Expose {
        /// The object exposed.
        obj: Name,
    },
}

impl Mutation {
    /// The kind of this mutation.
    #[must_use]
    pub fn kind(&self) -> MutationKind {
        match self {
            Self::Move { .. } => MutationKind::Move,
            Self::Take { .. } => MutationKind::Take,
            Self::Set { .. } => MutationKind::Set,
            Self::SetIn { .. } => MutationKind::SetIn,
            Self::Inc { .. } => MutationKind::Inc,
            Self::Dec { .. } => MutationKind::Dec,
            Self::Queue { .. } => MutationKind::Queue,
            Self::Dequeue { .. } => MutationKind::Dequeue,
            Self::Expose { .. } => MutationKind::Expose,
        }
    }

    /// The constructor arguments in call order: how the value prints and
    /// compares.
    #[must_use]
    pub fn args(&self) -> Vec<Value> {
        let int = |n: Option<i64>| n.map(Value::Int);
        match self {
            Self::Move { obj, dest } => {
                vec![Value::Entity(*obj), dest.map_or(Value::Nil, Value::Entity)]
            }
            Self::Take { obj } | Self::Expose { obj } => vec![Value::Entity(*obj)],
            Self::Set { obj, prop, value } => {
                vec![Value::Entity(*obj), Value::Keyword(*prop), value.clone()]
            }
            Self::SetIn { obj, path, value } => vec![
                Value::Entity(*obj),
                Value::List(List::new(path.to_vec())),
                value.clone(),
            ],
            Self::Inc { obj, prop, amount } | Self::Dec { obj, prop, amount } => {
                let mut args = vec![Value::Entity(*obj), Value::Keyword(*prop)];
                args.extend(int(*amount));
                args
            }
            Self::Queue { event, countdown } => {
                let mut args = vec![Value::Entity(*event)];
                args.extend(int(*countdown));
                args
            }
            Self::Dequeue { event } => vec![Value::Entity(*event)],
        }
    }

    fn defer_children(&mut self, stack: &mut Vec<Value>) {
        match self {
            Self::Set { value, .. } => defer(value, stack),
            Self::SetIn { value, path, .. } => {
                defer(value, stack);
                if let Some(path) = Rc::get_mut(path) {
                    for element in path {
                        defer(element, stack);
                    }
                }
            }
            Self::Move { .. }
            | Self::Take { .. }
            | Self::Inc { .. }
            | Self::Dec { .. }
            | Self::Queue { .. }
            | Self::Dequeue { .. }
            | Self::Expose { .. } => {}
        }
    }
}

/// Player-facing output. The game picks the category, the renderer the look.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Output {
    /// `(narrate TEXT)`
    Narrate {
        /// The text.
        text: Rc<str>,
    },
    /// `(emphasize TEXT)`
    Emphasize {
        /// The text.
        text: Rc<str>,
    },
    /// `(sfx TEXT)`
    Sfx {
        /// The text.
        text: Rc<str>,
    },
    /// `(say SPEAKER TEXT)`
    Say {
        /// Who speaks.
        speaker: Name,
        /// What is said.
        text: Rc<str>,
    },
    /// `(focus ENTITY TEXT)`
    Focus {
        /// The entity the text is about.
        entity: Name,
        /// The text.
        text: Rc<str>,
    },
    /// `(reveal ENTITY TEXT)`
    Reveal {
        /// The entity revealed.
        entity: Name,
        /// The text.
        text: Rc<str>,
    },
    /// `(splash [ENTITY] TEXT)`
    Splash {
        /// The entity, if the splash is about one.
        entity: Option<Name>,
        /// The text.
        text: Rc<str>,
    },
}

impl Output {
    /// The constructor's name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Narrate { .. } => "narrate",
            Self::Emphasize { .. } => "emphasize",
            Self::Sfx { .. } => "sfx",
            Self::Say { .. } => "say",
            Self::Focus { .. } => "focus",
            Self::Reveal { .. } => "reveal",
            Self::Splash { .. } => "splash",
        }
    }

    /// The constructor arguments in call order.
    #[must_use]
    pub fn args(&self) -> Vec<Value> {
        let text = |t: &Rc<str>| Value::Str(Rc::clone(t));
        match self {
            Self::Narrate { text: t } | Self::Emphasize { text: t } | Self::Sfx { text: t } => {
                vec![text(t)]
            }
            Self::Say {
                speaker: e,
                text: t,
            }
            | Self::Focus { entity: e, text: t }
            | Self::Reveal { entity: e, text: t } => vec![Value::Entity(*e), text(t)],
            Self::Splash { entity, text: t } => {
                let mut args: Vec<Value> = entity.iter().map(|e| Value::Entity(*e)).collect();
                args.push(text(t));
                args
            }
        }
    }
}

/// How an action or event ends. An effect list has exactly one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// `(success [MESSAGE] [:context {...}])`
    Success {
        /// The message, which becomes the context entry `:message`.
        message: Option<Rc<str>>,
        /// The `:context` map; its keys are keywords.
        context: Map,
    },
    /// `(blocked [MESSAGE] [:context {...}])`
    Blocked {
        /// The message, which becomes the context entry `:message`.
        message: Option<Rc<str>>,
        /// The `:context` map; its keys are keywords.
        context: Map,
    },
    /// `(victory [MESSAGE] [:context {...}])`: a success that also records the
    /// win (context `:victory true`).
    Victory {
        /// The message, which becomes the context entry `:message`.
        message: Option<Rc<str>>,
        /// The `:context` map; its keys are keywords.
        context: Map,
    },
    /// `(default [:context {...}])`: decline, so the next behavior or the
    /// engine's default action runs.
    Default {
        /// The `:context` map; its keys are keywords.
        context: Map,
    },
    /// `(redirect TARGET :verb ARG ...)`: do `(do TARGET :verb ARG ...)`
    /// instead.
    Redirect {
        /// The entity acted on.
        target: Name,
        /// The verb (a keyword's name).
        verb: Name,
        /// The action's remaining arguments.
        args: Vec<Value>,
    },
    /// `(redirect :to ROOM)`: reroute a movement through a barrier to another
    /// room.
    RedirectTo {
        /// The room the movement goes to instead.
        room: Name,
    },
}

impl Outcome {
    /// The constructor's name (`redirect` for both redirects).
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Success { .. } => "success",
            Self::Blocked { .. } => "blocked",
            Self::Victory { .. } => "victory",
            Self::Default { .. } => "default",
            Self::Redirect { .. } | Self::RedirectTo { .. } => "redirect",
        }
    }

    /// The constructor arguments in call order: the message, then
    /// `:context {...}` if the context is not empty.
    #[must_use]
    pub fn args(&self, names: &Interner) -> Vec<Value> {
        let message_and_context = |message: &Option<Rc<str>>, context: &Map| {
            let mut args: Vec<Value> = message.iter().map(|m| Value::Str(Rc::clone(m))).collect();
            if !context.is_empty() {
                let key = names.get("context").expect("`context` is interned at load");
                args.push(Value::Keyword(key));
                args.push(Value::Map(context.clone()));
            }
            args
        };
        match self {
            Self::Success { message, context }
            | Self::Blocked { message, context }
            | Self::Victory { message, context } => message_and_context(message, context),
            Self::Default { context } => message_and_context(&None, context),
            Self::Redirect { target, verb, args } => {
                let mut all = vec![Value::Entity(*target), Value::Keyword(*verb)];
                all.extend(args.iter().cloned());
                all
            }
            Self::RedirectTo { room } => {
                let to = names.get("to").expect("`to` is interned at load");
                vec![Value::Keyword(to), Value::Entity(*room)]
            }
        }
    }

    fn defer_children(&mut self, stack: &mut Vec<Value>) {
        match self {
            Self::Redirect { args, .. } => {
                for a in args {
                    defer(a, stack);
                }
            }
            Self::Success { .. }
            | Self::Blocked { .. }
            | Self::Victory { .. }
            | Self::Default { .. }
            | Self::RedirectTo { .. } => {}
        }
    }
}

/// One effect or outcome: what a constructor call builds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    /// A state change.
    Mutation(Mutation),
    /// Player-facing output.
    Output(Output),
    /// How the action ends.
    Outcome(Outcome),
}

impl Effect {
    /// The constructor's name: `move`, `narrate`, `success`, ...
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Mutation(m) => m.kind().as_str(),
            Self::Output(o) => o.name(),
            Self::Outcome(o) => o.name(),
        }
    }

    /// The constructor arguments in call order: how the value prints and
    /// compares. `names` is the interner of the evaluator that built it.
    #[must_use]
    pub fn args(&self, names: &Interner) -> Vec<Value> {
        match self {
            Self::Mutation(m) => m.args(),
            Self::Output(o) => o.args(),
            Self::Outcome(o) => o.args(names),
        }
    }

    /// The effect's type as `type_name` reports it: `outcome` or `effect`.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Outcome(_) => "outcome",
            Self::Mutation(_) | Self::Output(_) => "effect",
        }
    }

    pub(crate) fn defer_children(&mut self, stack: &mut Vec<Value>) {
        match self {
            Self::Mutation(m) => m.defer_children(stack),
            Self::Outcome(o) => o.defer_children(stack),
            Self::Output(_) => {}
        }
    }
}

impl Drop for Effect {
    /// Releases a deeply nested effect iteratively (an effect holds values,
    /// and a value can hold effects).
    fn drop(&mut self) {
        let mut stack = Vec::new();
        self.defer_children(&mut stack);
        crate::value::dismantle(stack);
    }
}

/// Moves `value` onto `stack` if it can hold more values, leaving `nil`.
fn defer(value: &mut Value, stack: &mut Vec<Value>) {
    if value.is_collection() {
        stack.push(mem::replace(value, Value::Nil));
    }
}

/// A built effect list: effects and outcomes in order, with **exactly one**
/// outcome. The only way to build one is [`build_effects`] (or
/// [`EffectList::validate`]), so every `EffectList` satisfies this.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EffectList {
    items: Vec<Effect>,
    /// The index of the one outcome in `items`.
    outcome: usize,
}

impl EffectList {
    /// An effect list of `items`.
    ///
    /// # Errors
    /// `bad-effect` unless `items` holds exactly one outcome.
    pub fn validate(items: Vec<Effect>) -> Result<EffectList> {
        let mut outcomes = items
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Effect::Outcome(_)))
            .map(|(i, _)| i);
        let (Some(outcome), None) = (outcomes.next(), outcomes.next()) else {
            let n = items
                .iter()
                .filter(|e| matches!(e, Effect::Outcome(_)))
                .count();
            return Err(GrueError::bad_effect(format!(
                "an effect list needs exactly one outcome \
                 (success, blocked, redirect, default or victory), got {n}"
            )));
        };
        Ok(EffectList { items, outcome })
    }

    /// The effects and outcome in list order.
    #[must_use]
    pub fn items(&self) -> &[Effect] {
        &self.items
    }

    /// The list's one outcome.
    #[must_use]
    pub fn outcome(&self) -> &Outcome {
        match &self.items[self.outcome] {
            Effect::Outcome(o) => o,
            Effect::Mutation(_) | Effect::Output(_) => {
                unreachable!("`outcome` indexes the outcome by construction")
            }
        }
    }

    /// The mutations, in list order.
    pub fn mutations(&self) -> impl Iterator<Item = &Mutation> {
        self.items.iter().filter_map(|e| match e {
            Effect::Mutation(m) => Some(m),
            Effect::Output(_) | Effect::Outcome(_) => None,
        })
    }

    /// The output effects, in list order.
    pub fn outputs(&self) -> impl Iterator<Item = &Output> {
        self.items.iter().filter_map(|e| match e {
            Effect::Output(o) => Some(o),
            Effect::Mutation(_) | Effect::Outcome(_) => None,
        })
    }

    /// The list as the values it prints and compares as: its items.
    #[must_use]
    pub fn args(&self) -> Vec<Value> {
        self.items.iter().map(|e| Value::from(e.clone())).collect()
    }

    pub(crate) fn defer_children(&mut self, stack: &mut Vec<Value>) {
        for item in &mut self.items {
            item.defer_children(stack);
        }
    }
}

impl Drop for EffectList {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        self.defer_children(&mut stack);
        crate::value::dismantle(stack);
    }
}

impl From<Effect> for Value {
    fn from(e: Effect) -> Value {
        Value::Effect(Rc::new(e))
    }
}

impl From<EffectList> for Value {
    fn from(l: EffectList) -> Value {
        Value::EffectList(Rc::new(l))
    }
}

// --- (effects ...) -----------------------------------------------------------

/// The effects and outcomes inside `v`: an effect, an effect list, `nil`, or
/// a list of those, spliced in order with `nil` dropped.
///
/// # Errors
/// `bad-effect` for anything else.
pub fn flatten_effects(v: &Value) -> Result<Vec<Effect>> {
    let mut out = Vec::new();
    flatten_into(v, &mut out)?;
    Ok(out)
}

fn flatten_into(v: &Value, out: &mut Vec<Effect>) -> Result<()> {
    match v {
        Value::Nil => Ok(()),
        Value::Effect(e) => {
            out.push((**e).clone());
            Ok(())
        }
        Value::EffectList(l) => {
            out.extend(l.items().iter().cloned());
            Ok(())
        }
        Value::List(items) => {
            crate::value::guarded(|| items.iter().try_for_each(|item| flatten_into(item, out)))
        }
        other => Err(GrueError::bad_effect(format!(
            "'effects' takes effects, outcomes and lists of them, got {}",
            other.type_name()
        ))),
    }
}

/// `(effects E ...)`: splices nested effect lists and plain lists of effects,
/// drops `nil`, and requires exactly one outcome.
///
/// # Errors
/// `bad-effect` for an argument that is not an effect, outcome, effect list,
/// list of those or `nil`, or if the result does not hold exactly one outcome.
pub fn build_effects(args: &[Value]) -> Result<EffectList> {
    let mut items = Vec::new();
    for a in args {
        flatten_into(a, &mut items)?;
    }
    EffectList::validate(items)
}

/// A behavior or event body's value as an effect list: an effect list, or a
/// single outcome (the list holding only it). `None` if it is neither.
#[must_use]
pub fn as_effect_list(v: &Value) -> Option<EffectList> {
    match v {
        Value::EffectList(l) => Some((**l).clone()),
        Value::Effect(e) => match &**e {
            Effect::Outcome(_) => {
                Some(EffectList::validate(vec![(**e).clone()]).expect("one outcome"))
            }
            Effect::Mutation(_) | Effect::Output(_) => None,
        },
        _ => None,
    }
}

// --- argument checking and constructors --------------------------------------

fn want_arity(name: &str, args: &[Value], lo: usize, hi: usize) -> Result<()> {
    if (lo..=hi).contains(&args.len()) {
        return Ok(());
    }
    let want = if lo == hi {
        lo.to_string()
    } else {
        format!("{lo}-{hi}")
    };
    Err(GrueError::arity(format!(
        "'{name}' expects {want} arguments, got {}",
        args.len()
    )))
}

fn wrong_type(name: &str, what: &str, v: &Value) -> GrueError {
    GrueError::type_error(format!("'{name}' expects {what}, got {}", v.type_name()))
}

fn entity(name: &str, v: &Value) -> Result<Name> {
    match v {
        Value::Entity(n) => Ok(*n),
        other => Err(wrong_type(name, "an entity", other)),
    }
}

fn entity_or_nil(name: &str, v: &Value) -> Result<Option<Name>> {
    match v {
        Value::Entity(n) => Ok(Some(*n)),
        Value::Nil => Ok(None),
        other => Err(wrong_type(name, "an entity or nil", other)),
    }
}

fn text(name: &str, v: &Value) -> Result<Rc<str>> {
    match v {
        Value::Str(s) => Ok(Rc::clone(s)),
        other => Err(wrong_type(name, "a string", other)),
    }
}

fn prop(name: &str, v: &Value) -> Result<Name> {
    match v {
        Value::Keyword(n) => Ok(*n),
        other => Err(wrong_type(name, "a keyword property", other)),
    }
}

fn int(name: &str, what: &str, v: &Value) -> Result<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        other => Err(wrong_type(name, what, other)),
    }
}

fn is_keyword(v: &Value, names: &Interner, text: &str) -> bool {
    matches!(v, Value::Keyword(n) if names.resolve(*n) == text)
}

/// The map after `:context`: a map whose keys are keywords.
fn context(name: &str, v: &Value) -> Result<Map> {
    let Value::Map(m) = v else {
        return Err(wrong_type(name, "a map after :context", v));
    };
    if let Some(bad) = m.keys().find(|k| !matches!(k, Value::Keyword(_))) {
        return Err(GrueError::type_error(format!(
            "':context' keys must be keywords, got {}",
            bad.type_name()
        )));
    }
    Ok(m.clone())
}

/// `[:context MAP]`, as taken by every outcome that takes options.
fn options(name: &str, args: &[Value], names: &Interner) -> Result<Map> {
    match args {
        [] => Ok(Map::new()),
        [key, value] if is_keyword(key, names, "context") => context(name, value),
        _ => Err(GrueError::arity(format!(
            "'{name}' takes [message] [:context {{...}}], got {} extra arguments",
            args.len()
        ))),
    }
}

/// `[MESSAGE] [:context MAP]`, as taken by `success`, `blocked` and `victory`.
fn message_and_context(
    name: &str,
    args: &[Value],
    names: &Interner,
) -> Result<(Option<Rc<str>>, Map)> {
    match args.split_first() {
        Some((first, rest)) if !matches!(first, Value::Keyword(_)) => {
            Ok((Some(text(name, first)?), options(name, rest, names)?))
        }
        _ => Ok((None, options(name, args, names)?)),
    }
}

/// Builds the effect or outcome that the constructor `name` makes from
/// evaluated `args`, or `None` if `name` is not a constructor.
///
/// # Errors
/// `arity` for the wrong number of arguments and `type-error` for a wrong
/// type, both raised where the constructor is called (spec section 6).
pub fn construct(name: &str, args: &[Value], names: &Interner) -> Option<Result<Effect>> {
    Some(match name {
        "move" => c_move(args),
        "take" => c_take(args),
        "set" => c_set(args),
        "set-in" => c_set_in(args),
        "inc" => c_inc_dec("inc", args),
        "dec" => c_inc_dec("dec", args),
        "queue" => c_queue(args),
        "dequeue" => c_dequeue(args),
        "expose" => c_expose(args),
        "narrate" | "emphasize" | "sfx" => c_text_only(name, args),
        "say" | "focus" | "reveal" => c_entity_text(name, args),
        "splash" => c_splash(args),
        "success" | "blocked" | "victory" => c_message_outcome(name, args, names),
        "default" => options("default", args, names)
            .map(|context| Effect::Outcome(Outcome::Default { context })),
        "redirect" => c_redirect(args, names),
        _ => return None,
    })
}

/// The names of every constructor: the mutations, the output effects and the
/// outcomes.
pub const CONSTRUCTORS: [&str; 21] = [
    "move",
    "take",
    "set",
    "set-in",
    "inc",
    "dec",
    "queue",
    "dequeue",
    "expose",
    "narrate",
    "emphasize",
    "sfx",
    "say",
    "focus",
    "reveal",
    "splash",
    "success",
    "blocked",
    "victory",
    "default",
    "redirect",
];

fn mutation(m: Mutation) -> Result<Effect> {
    Ok(Effect::Mutation(m))
}

fn c_move(args: &[Value]) -> Result<Effect> {
    want_arity("move", args, 2, 2)?;
    mutation(Mutation::Move {
        obj: entity("move", &args[0])?,
        dest: entity_or_nil("move", &args[1])?,
    })
}

fn c_take(args: &[Value]) -> Result<Effect> {
    want_arity("take", args, 1, 1)?;
    mutation(Mutation::Take {
        obj: entity("take", &args[0])?,
    })
}

fn c_set(args: &[Value]) -> Result<Effect> {
    want_arity("set", args, 3, 3)?;
    mutation(Mutation::Set {
        obj: entity("set", &args[0])?,
        prop: prop("set", &args[1])?,
        value: args[2].clone(),
    })
}

fn c_set_in(args: &[Value]) -> Result<Effect> {
    want_arity("set-in", args, 3, 3)?;
    let path = match &args[1] {
        Value::List(items) if !items.is_empty() => items,
        other => return Err(wrong_type("set-in", "a non-empty list path", other)),
    };
    // The first path element names the property, and a property is a keyword.
    prop("set-in", &path[0])?;
    mutation(Mutation::SetIn {
        obj: entity("set-in", &args[0])?,
        path: path.iter().cloned().collect(),
        value: args[2].clone(),
    })
}

fn c_inc_dec(name: &str, args: &[Value]) -> Result<Effect> {
    want_arity(name, args, 2, 3)?;
    let obj = entity(name, &args[0])?;
    let prop = prop(name, &args[1])?;
    let amount = args
        .get(2)
        .map(|a| int(name, "an integer amount", a))
        .transpose()?;
    mutation(if name == "inc" {
        Mutation::Inc { obj, prop, amount }
    } else {
        Mutation::Dec { obj, prop, amount }
    })
}

fn c_queue(args: &[Value]) -> Result<Effect> {
    want_arity("queue", args, 1, 2)?;
    let countdown = match args.get(1) {
        None | Some(Value::Nil) => None,
        Some(n) => Some(int("queue", "an integer countdown or nil", n)?),
    };
    mutation(Mutation::Queue {
        event: entity("queue", &args[0])?,
        countdown,
    })
}

fn c_dequeue(args: &[Value]) -> Result<Effect> {
    want_arity("dequeue", args, 1, 1)?;
    mutation(Mutation::Dequeue {
        event: entity("dequeue", &args[0])?,
    })
}

fn c_expose(args: &[Value]) -> Result<Effect> {
    want_arity("expose", args, 1, 1)?;
    mutation(Mutation::Expose {
        obj: entity("expose", &args[0])?,
    })
}

fn c_text_only(name: &str, args: &[Value]) -> Result<Effect> {
    want_arity(name, args, 1, 1)?;
    let text = text(name, &args[0])?;
    Ok(Effect::Output(match name {
        "narrate" => Output::Narrate { text },
        "emphasize" => Output::Emphasize { text },
        _ => Output::Sfx { text },
    }))
}

fn c_entity_text(name: &str, args: &[Value]) -> Result<Effect> {
    want_arity(name, args, 2, 2)?;
    let who = entity(name, &args[0])?;
    let text = text(name, &args[1])?;
    Ok(Effect::Output(match name {
        "say" => Output::Say { speaker: who, text },
        "focus" => Output::Focus { entity: who, text },
        _ => Output::Reveal { entity: who, text },
    }))
}

fn c_splash(args: &[Value]) -> Result<Effect> {
    want_arity("splash", args, 1, 2)?;
    let (entity, text) = match args {
        [only] => (None, text("splash", only)?),
        [who, t] => (Some(entity("splash", who)?), text("splash", t)?),
        _ => unreachable!("arity is checked above"),
    };
    Ok(Effect::Output(Output::Splash { entity, text }))
}

fn c_message_outcome(name: &str, args: &[Value], names: &Interner) -> Result<Effect> {
    let (message, context) = message_and_context(name, args, names)?;
    Ok(Effect::Outcome(match name {
        "success" => Outcome::Success { message, context },
        "blocked" => Outcome::Blocked { message, context },
        _ => Outcome::Victory { message, context },
    }))
}

fn c_redirect(args: &[Value], names: &Interner) -> Result<Effect> {
    let Some(first) = args.first() else {
        return Err(GrueError::arity(
            "'redirect' expects a target and a verb, or :to ROOM",
        ));
    };
    if is_keyword(first, names, "to") {
        want_arity("redirect", args, 2, 2)?;
        return Ok(Effect::Outcome(Outcome::RedirectTo {
            room: entity("redirect", &args[1])?,
        }));
    }
    if args.len() < 2 {
        return Err(GrueError::arity(
            "'redirect' expects at least 2 arguments (target :verb ...)",
        ));
    }
    let verb = match &args[1] {
        Value::Keyword(n) => *n,
        other => return Err(wrong_type("redirect", "a keyword verb", other)),
    };
    Ok(Effect::Outcome(Outcome::Redirect {
        target: entity("redirect", first)?,
        verb,
        args: args[2..].to_vec(),
    }))
}
