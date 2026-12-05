//! Effect analysis: a port of `src/frotz/effects.py`.
//!
//! Scans a world's behaviors, events and the engine's default actions to build
//! the "def" side of def-use analysis:
//!
//! - [`EffectAnalysis::modifies`]: state -> the behaviors that can change it;
//! - [`EffectAnalysis::modifies_to`]: state -> behavior -> the values it can set
//!   ([`Val::Nil`] standing for "unknown or nil", as `None` does in Python);
//! - [`EffectAnalysis::reads`]: state -> the behaviors that depend on it;
//! - [`EffectAnalysis::constants`]: state nothing modifies.
//!
//! Every behavior body is first run through `grue-analysis`'s partial
//! evaluator, which inlines `defn` calls and folds known conditionals, then
//! walked for effect constructor calls. Functions still called in the result
//! (recursive ones, or calls the evaluator left in place) are walked once
//! each, never recursively into themselves.
//!
//! # The effect model is closed, and matched without a `_`
//!
//! The walker classifies a call by `grue::MutationKind::from_name` and then
//! matches the kind with no `_` arm ([`Walker::mutation`]); the engine's own
//! default actions are the [`EngineAction`] enum, matched the same way
//! ([`EffectAnalyzer::model_engine_action`]); and [`writes_of`] states what an
//! already-built `grue::Mutation` writes, again matching every variant. A new
//! effect head is therefore a compile error here until the analysis models it,
//! which is what `tests/frotz/test_effects_completeness.py` checked in Python.
//! The `effects` test also requires the walker and [`writes_of`] to agree.
//!
//! # What is not ported
//!
//! `state.py`'s `StatePath` is [`StateRef::path`] (the typed enum is the
//! unified reference), and its `BuiltinRegistry` was never used by any
//! analyzer. `PathEffectAnalysis` and `get_one_way_flags` serve only the
//! explorer and `domains.py`, which are replaced by the state-graph kernel.

use std::collections::HashSet;
use std::fmt;

use grue::{GrueObject, GrueWorld, Interner, Mutation, MutationKind, Name, Properties, Value};
use grue_analysis::Reducer;
use grue_syntax::{Expr, ExprKind};
use indexmap::{IndexMap, IndexSet};

use crate::pystr::{py_bool, py_str};

// --- references -------------------------------------------------------------

/// A piece of game state the analysis tracks (`StateRef` in Python).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StateRef {
    /// An object's or room's property: `@cell-door:locked`.
    Property {
        /// The entity, such as `@cell-door`.
        object: String,
        /// The property, without the colon.
        property: String,
    },
    /// An object's location: `@key:location`.
    Location {
        /// The object, such as `@key`.
        object: String,
    },
    /// An event's queue state: `queue:hacker-helps`.
    Queue {
        /// The event, without the `@`.
        event: String,
    },
    /// The abstract predicate "is the object held by the player": a coarser
    /// [`StateRef::Location`] for constraints that only ask `= @player`.
    Held {
        /// The object.
        object: String,
    },
}

impl StateRef {
    /// The property `property` of `object`.
    #[must_use]
    pub fn property(object: &str, property: &str) -> Self {
        Self::Property {
            object: object.to_owned(),
            property: property.to_owned(),
        }
    }

    /// The location of `object`.
    #[must_use]
    pub fn location(object: &str) -> Self {
        Self::Location {
            object: object.to_owned(),
        }
    }

    /// The queue state of `event`.
    #[must_use]
    pub fn queue(event: &str) -> Self {
        Self::Queue {
            event: event.to_owned(),
        }
    }

    /// "`object` is held".
    #[must_use]
    pub fn held(object: &str) -> Self {
        Self::Held {
            object: object.to_owned(),
        }
    }

    /// The reference as `state.py`'s `StatePath`: `loc(@key)`,
    /// `prop(@door,locked)`, `queue(hacker-helps)` or `held(@key)`.
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Self::Property { object, property } => format!("prop({object},{property})"),
            Self::Location { object } => format!("loc({object})"),
            Self::Queue { event } => format!("queue({event})"),
            Self::Held { object } => format!("held({object})"),
        }
    }
}

/// Python's `str(ref)`: `@door:locked`, `@key:location`, `queue:event`,
/// `@key:held`. Not injective (a property named `location` prints like the
/// location), which `frotz`'s initial-state table inherits.
impl fmt::Display for StateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Property { object, property } => write!(f, "{object}:{property}"),
            Self::Location { object } => write!(f, "{object}:location"),
            Self::Queue { event } => write!(f, "queue:{event}"),
            Self::Held { object } => write!(f, "{object}:held"),
        }
    }
}

/// A behavior of an entity, or an engine or event behavior: `@cell-door:unlock`,
/// `runtime:take`, `event:hacker-helps:on_turn`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BehaviorRef {
    /// The entity (`@cell-door`), `runtime` for an engine action, or
    /// `event:<name>` for an event.
    pub object: String,
    /// The verb, such as `unlock`, `take` or `on_turn`.
    pub verb: String,
}

impl BehaviorRef {
    /// The behavior `verb` of `object`.
    #[must_use]
    pub fn new(object: &str, verb: &str) -> Self {
        Self {
            object: object.to_owned(),
            verb: verb.to_owned(),
        }
    }
}

impl fmt::Display for BehaviorRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.object, self.verb)
    }
}

// --- values -----------------------------------------------------------------

/// A value the analysis can name: what Python holds as `None`, a `bool`, an
/// `int` or a `str` (an entity name is a string, as is a keyword's name).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Val {
    /// `None`: `nil`, or a value the analysis cannot determine.
    Nil,
    /// `True` or `False`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A string, entity name (`@room`) or keyword name.
    Str(String),
    /// Any other value of an initial property (a list, map, keyword or
    /// symbol): equal to no other value.
    Other,
}

impl Val {
    /// Python's `==`, in which `True == 1` and `False == 0`. [`Val::Other`]
    /// equals nothing.
    #[must_use]
    pub fn py_eq(&self, other: &Val) -> bool {
        match (self, other) {
            (Val::Nil, Val::Nil) => true,
            (Val::Str(a), Val::Str(b)) => a == b,
            (Val::Int(a), Val::Int(b)) => a == b,
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Bool(b), Val::Int(n)) | (Val::Int(n), Val::Bool(b)) => i64::from(*b) == *n,
            _ => false,
        }
    }

    /// A string value.
    #[must_use]
    pub fn str(text: &str) -> Val {
        Val::Str(text.to_owned())
    }
}

/// Python's `str(value)`: `None`, `True`, `5`, or the text itself.
impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Val::Nil => f.write_str("None"),
            Val::Bool(b) => f.write_str(py_bool(*b)),
            Val::Int(n) => write!(f, "{n}"),
            Val::Str(s) => f.write_str(s),
            Val::Other => f.write_str("<value>"),
        }
    }
}

/// A Python `set` of values: a value equal (by [`Val::py_eq`]) to one already
/// in the set is not added, so `{1, True}` holds whichever came first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValueSet(Vec<Val>);

impl ValueSet {
    /// Adds `value` unless an equal one is present.
    pub fn insert(&mut self, value: Val) {
        if !self.0.iter().any(|v| v.py_eq(&value)) {
            self.0.push(value);
        }
    }

    /// Adds every value.
    pub fn extend(&mut self, values: impl IntoIterator<Item = Val>) {
        for v in values {
            self.insert(v);
        }
    }

    /// Whether `value` is in the set (Python's `in`).
    #[must_use]
    pub fn contains(&self, value: &Val) -> bool {
        self.0.iter().any(|v| v.py_eq(value))
    }

    /// Whether `None` is in the set: the value is unknown (or nil).
    #[must_use]
    pub fn has_unknown(&self) -> bool {
        self.contains(&Val::Nil)
    }

    /// The values, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = &Val> {
        self.0.iter()
    }

    /// How many values.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl IntoIterator for ValueSet {
    type Item = Val;
    type IntoIter = std::vec::IntoIter<Val>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

// --- the engine's default actions ------------------------------------------

/// The actions the engine applies by itself, without an effect-list head:
/// default `take`, `drop` and `put` of takeable objects, and the player's `go`.
/// They are the `runtime:` behaviors of the analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineAction {
    /// Move the player through an exit.
    Go,
    /// Move a takeable object to the player.
    Take,
    /// Move a held object to the current room.
    Drop,
    /// Move a held object into a container or surface.
    Put,
}

impl EngineAction {
    /// Every action, in the order the analysis models them (`Go` first: its
    /// `:through` walk adds modifiers before the takeable objects' defaults).
    pub const ALL: [EngineAction; 4] = [Self::Go, Self::Take, Self::Drop, Self::Put];

    /// The action with verb `name`, if there is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == name)
    }

    /// The verb: `take`, `drop`, `put` or `go`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Take => "take",
            Self::Drop => "drop",
            Self::Put => "put",
            Self::Go => "go",
        }
    }

    /// The analysis's behavior for the action: `runtime:take`, ...
    #[must_use]
    pub fn behavior(self) -> BehaviorRef {
        BehaviorRef::new("runtime", self.as_str())
    }
}

// --- the analysis -----------------------------------------------------------

/// The results of effect analysis on a world (`EffectAnalysis` in Python).
///
/// Maps and sets keep insertion order, which is the order the analyzer found
/// things in: objects, rooms, events, each body front to back.
#[derive(Clone, Debug, Default)]
pub struct EffectAnalysis {
    /// What can modify each piece of state.
    pub modifies: IndexMap<StateRef, IndexSet<BehaviorRef>>,
    /// The target values each behavior sets for each state. [`Val::Nil`] in a
    /// set means unknown or variable.
    pub modifies_to: IndexMap<StateRef, IndexMap<BehaviorRef, ValueSet>>,
    /// What reads each piece of state.
    pub reads: IndexMap<StateRef, IndexSet<BehaviorRef>>,
    /// State that nothing modifies.
    pub constants: IndexSet<StateRef>,
    /// Every state reference found.
    pub all_state: IndexSet<StateRef>,
    /// Objects a behavior must be given as arguments: a behavior with
    /// `(= ?tool @axe)` requires `@axe`.
    pub required_args: IndexMap<BehaviorRef, IndexSet<String>>,
}

impl EffectAnalysis {
    /// Records that `behavior` can set `state` to `target` ([`Val::Nil`]:
    /// unknown).
    pub fn add_modify(&mut self, state: StateRef, behavior: BehaviorRef, target: Val) {
        self.add_modify_values(state, behavior, [target]);
    }

    /// Records that `behavior` can set `state` to any of `targets`.
    pub fn add_modify_values(
        &mut self,
        state: StateRef,
        behavior: BehaviorRef,
        targets: impl IntoIterator<Item = Val>,
    ) {
        self.all_state.insert(state.clone());
        self.modifies
            .entry(state.clone())
            .or_default()
            .insert(behavior.clone());
        self.modifies_to
            .entry(state)
            .or_default()
            .entry(behavior)
            .or_default()
            .extend(targets);
    }

    /// Records that `behavior` reads `state`.
    pub fn add_read(&mut self, state: StateRef, behavior: BehaviorRef) {
        self.all_state.insert(state.clone());
        self.reads.entry(state).or_default().insert(behavior);
    }

    /// Records that `behavior` requires `object` as an argument.
    pub fn add_required_arg(&mut self, behavior: BehaviorRef, object: &str) {
        self.required_args
            .entry(behavior)
            .or_default()
            .insert(object.to_owned());
    }

    /// Sets [`EffectAnalysis::constants`] to the state nothing modifies.
    pub fn compute_constants(&mut self) {
        self.constants = self
            .all_state
            .iter()
            .filter(|s| !self.modifies.contains_key(*s))
            .cloned()
            .collect();
    }

    /// A human-readable summary (what `frotz analyze -v` prints).
    #[must_use]
    pub fn summary(&self) -> String {
        let mut lines: Vec<String> = vec![
            format!("Total state references: {}", self.all_state.len()),
            format!("Modifiable: {}", self.modifies.len()),
            format!("Constants: {}", self.constants.len()),
            String::new(),
        ];
        if !self.modifies.is_empty() {
            lines.push("Modifiable state:".to_owned());
            let mut states: Vec<(String, &IndexSet<BehaviorRef>)> = self
                .modifies
                .iter()
                .map(|(s, b)| (s.to_string(), b))
                .collect();
            states.sort_by(|a, b| a.0.cmp(&b.0));
            for (state, behaviors) in states {
                let mut names: Vec<String> = behaviors.iter().map(ToString::to_string).collect();
                names.sort();
                lines.push(format!("  {state} <- {}", names.join(", ")));
            }
            lines.push(String::new());
        }
        if !self.constants.is_empty() {
            lines.push("Constants:".to_owned());
            let mut constants: Vec<String> =
                self.constants.iter().map(ToString::to_string).collect();
            constants.sort();
            lines.extend(constants.into_iter().map(|c| format!("  {c}")));
        }
        lines.join("\n")
    }
}

/// What an applied [`Mutation`] does to the analysis's model of state: the one
/// piece of state it writes, the values it can leave there, and whether it also
/// reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    /// The state written.
    pub state: StateRef,
    /// The values it can be left with; `[Val::Nil]` when the value is unknown.
    pub targets: Vec<Val>,
    /// Whether the mutation reads the state first (`inc`, `dec`).
    pub reads: bool,
}

/// The effect of the evaluated mutation `m`, as the analysis models the same
/// constructor call written in source. `names` is the interner of the
/// evaluator that built `m`.
///
/// This is the analysis's statement of the effect vocabulary in terms of
/// [`Mutation`] itself: it matches every variant and has no `_` arm, so a new
/// `Mutation` is a compile error here, and the `effects` test checks the
/// source-level walker against it for every [`MutationKind`].
#[must_use]
pub fn writes_of(m: &Mutation, names: &Interner) -> Write {
    let entity = |n: &Name| names.resolve(*n).to_owned();
    match m {
        Mutation::Move { obj, dest } => Write {
            state: StateRef::Location {
                object: entity(obj),
            },
            targets: vec![dest.as_ref().map_or(Val::Nil, |d| Val::Str(entity(d)))],
            reads: false,
        },
        Mutation::Take { obj } => Write {
            state: StateRef::Location {
                object: entity(obj),
            },
            targets: vec![Val::str("@player")],
            reads: false,
        },
        Mutation::Set { obj, prop, value } => Write {
            state: StateRef::Property {
                object: entity(obj),
                property: entity(prop),
            },
            targets: vec![value_target(value, names)],
            reads: false,
        },
        Mutation::SetIn { obj, path, .. } => Write {
            state: StateRef::Property {
                object: entity(obj),
                // The path's first element is the property, a keyword.
                property: match path.first() {
                    Some(Value::Keyword(n)) => entity(n),
                    _ => String::new(),
                },
            },
            targets: vec![Val::Nil],
            reads: false,
        },
        Mutation::Inc { obj, prop, .. } | Mutation::Dec { obj, prop, .. } => Write {
            state: StateRef::Property {
                object: entity(obj),
                property: entity(prop),
            },
            targets: vec![Val::Nil],
            reads: true,
        },
        Mutation::Queue { event, .. } | Mutation::Dequeue { event } => Write {
            state: StateRef::Queue {
                event: strip_at(names.resolve(*event)).to_owned(),
            },
            targets: vec![Val::Nil],
            reads: false,
        },
        Mutation::Expose { obj } => Write {
            state: StateRef::Property {
                object: entity(obj),
                property: "known".to_owned(),
            },
            targets: vec![Val::Bool(true)],
            reads: false,
        },
    }
}

/// The [`Val`] an evaluated value stands for: what the analysis would read off
/// the same literal in source (an entity or keyword is its name as text).
fn value_target(value: &Value, names: &Interner) -> Val {
    match value {
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(n) => Val::Int(*n),
        Value::Str(s) => Val::Str(s.to_string()),
        Value::Entity(n) | Value::Keyword(n) => Val::Str(names.resolve(*n).to_owned()),
        Value::Nil
        | Value::Symbol(_)
        | Value::List(_)
        | Value::Map(_)
        | Value::Fn(_)
        | Value::Effect(_)
        | Value::EffectList(_) => Val::Nil,
    }
}

fn strip_at(name: &str) -> &str {
    name.strip_prefix('@').unwrap_or(name)
}

/// Runs the analysis over `world`.
#[must_use]
pub fn analyze_effects(world: &GrueWorld) -> EffectAnalysis {
    EffectAnalyzer::new(world).analyze()
}

/// Python truthiness of a parsed form: `false`, `0`, `""` and `()` are falsy;
/// every symbol (`nil` too), keyword and map is truthy.
pub(crate) fn expr_truthy(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Bool(b) => *b,
        ExprKind::Int(n) => *n != 0,
        ExprKind::Str(s) => !s.is_empty(),
        ExprKind::List(items) => !items.is_empty(),
        ExprKind::Symbol(_) | ExprKind::Keyword(_) | ExprKind::Map(_) => true,
    }
}

/// Python truthiness of a property value as the Python loader holds it: like
/// [`expr_truthy`], except that `nil` is `None`, which is falsy.
pub(crate) fn property_truthy(props: &Properties, key: &str, names: &Interner) -> bool {
    props.get(key).is_some_and(|e| match e.kind {
        ExprKind::Symbol(n) if names.resolve(n).eq_ignore_ascii_case("nil") => false,
        _ => expr_truthy(e),
    })
}

struct EffectAnalyzer<'w> {
    world: &'w GrueWorld,
    analysis: EffectAnalysis,
    reducer: Reducer<'w>,
    /// Functions being walked, so a recursive call is walked once.
    inlining: HashSet<&'w str>,
}

impl<'w> EffectAnalyzer<'w> {
    fn new(world: &'w GrueWorld) -> Self {
        Self {
            world,
            analysis: EffectAnalysis::default(),
            reducer: Reducer::new(world),
            inlining: HashSet::new(),
        }
    }

    fn analyze(mut self) -> EffectAnalysis {
        self.collect_initial_state();
        let world = self.world;
        for (name, obj) in &world.objects {
            for b in &obj.behaviors {
                self.analyze_body(&b.body, BehaviorRef::new(name, &b.verb), Some(name), true);
            }
        }
        for (name, room) in &world.rooms {
            for b in &room.behaviors {
                self.analyze_body(&b.body, BehaviorRef::new(name, &b.verb), Some(name), true);
            }
        }
        for (name, event) in &world.events {
            // Python skips a falsy body (an empty `()`).
            if expr_truthy(&event.body) {
                let behavior = BehaviorRef::new(&format!("event:{name}"), "on_turn");
                self.analyze_body(&event.body, behavior, None, true);
            }
        }
        self.analysis.compute_constants();
        self.analysis
    }

    /// Walks `body` for `behavior`, reduced first when `reduce`, with `?self`
    /// meaning `self_name`.
    fn analyze_body(
        &mut self,
        body: &Expr,
        behavior: BehaviorRef,
        self_name: Option<&str>,
        reduce: bool,
    ) {
        let reduced;
        let body = if reduce {
            reduced = self.reducer.reduce(body);
            &reduced
        } else {
            body
        };
        let mut walker = Walker {
            world: self.world,
            names: self.reducer.names(),
            analysis: &mut self.analysis,
            inlining: &mut self.inlining,
            behavior,
            self_name,
        };
        walker.walk(body);
    }

    /// Every state reference of the initial definitions, and the engine's
    /// default actions.
    fn collect_initial_state(&mut self) {
        let world = self.world;
        for (name, obj) in &world.objects {
            self.analysis.all_state.insert(StateRef::location(name));
            for prop in obj.properties.keys() {
                self.analysis
                    .all_state
                    .insert(StateRef::property(name, prop));
            }
        }
        for (name, room) in &world.rooms {
            for prop in room.properties.keys() {
                self.analysis
                    .all_state
                    .insert(StateRef::property(name, prop));
            }
        }
        for name in world.events.keys() {
            self.analysis.all_state.insert(StateRef::queue(name));
        }
        if !world.player.is_empty() {
            self.analysis
                .all_state
                .insert(StateRef::location(&world.player));
        }
        for action in EngineAction::ALL {
            self.model_engine_action(action);
        }
    }

    /// What the engine's own `action` does to state, as implicit behaviors of
    /// the entity `runtime`.
    fn model_engine_action(&mut self, action: EngineAction) {
        let world = self.world;
        let names = &world.names;
        match action {
            // The player's movement. Navigation through a door (`:via`) runs the
            // door's `:through` behavior, so `runtime:go` reads whatever that
            // reads.
            EngineAction::Go => {
                if world.player.is_empty() {
                    return;
                }
                self.analysis.add_modify(
                    StateRef::location(&world.player),
                    action.behavior(),
                    Val::Nil,
                );
                self.collect_navigation_dependencies();
            }
            // Takeable objects are taken (moved to the player) unless they have
            // a `:take` behavior of their own.
            EngineAction::Take => {
                let player = player_or_default(world);
                for (name, obj) in takeable(world) {
                    let custom = obj.behaviors.iter().any(|b| b.verb == "take");
                    if !custom {
                        self.analysis.add_modify(
                            StateRef::location(name),
                            action.behavior(),
                            Val::str(player),
                        );
                    }
                }
            }
            // Dropping always moves to the current room: an unknown destination.
            EngineAction::Drop => {
                for (name, _) in takeable(world) {
                    self.analysis
                        .add_modify(StateRef::location(name), action.behavior(), Val::Nil);
                }
            }
            // A takeable object can be put into any container or surface but
            // itself. (Without `put` a deposit goal had no achiever and the
            // backward analyzer called it constant: defect A.)
            EngineAction::Put => {
                let destinations: Vec<&String> = world
                    .objects
                    .iter()
                    .filter(|(_, o)| {
                        property_truthy(&o.properties, "container", names)
                            || property_truthy(&o.properties, "surface", names)
                    })
                    .map(|(name, _)| name)
                    .collect();
                if destinations.is_empty() {
                    return;
                }
                for (name, _) in takeable(world) {
                    let targets = destinations
                        .iter()
                        .filter(|d| **d != name)
                        .map(|d| Val::str(d));
                    self.analysis.add_modify_values(
                        StateRef::location(name),
                        action.behavior(),
                        targets,
                    );
                }
            }
        }
    }

    /// `runtime:go` reads whatever the `:through` behavior of every door used
    /// in an exit's `:via` reads (and writes: those behaviors are walked as
    /// `runtime:go`, unreduced, with `?self` the door).
    fn collect_navigation_dependencies(&mut self) {
        let world = self.world;
        let mut doors: IndexSet<&str> = IndexSet::new();
        for room in world.rooms.values() {
            for exit in &room.exits {
                if let Some(via) = exit.via.as_deref().filter(|v| !v.is_empty()) {
                    doors.insert(via);
                }
            }
        }
        for door_name in doors {
            let Some(door) = world.objects.get(door_name) else {
                continue;
            };
            for b in door.behaviors.iter().filter(|b| b.verb == "through") {
                self.analyze_body(&b.body, EngineAction::Go.behavior(), Some(door_name), false);
            }
        }
    }
}

fn player_or_default(world: &GrueWorld) -> &str {
    if world.player.is_empty() {
        "@player"
    } else {
        &world.player
    }
}

/// The objects with a truthy `:takeable`.
fn takeable(world: &GrueWorld) -> impl Iterator<Item = (&String, &GrueObject)> {
    world
        .objects
        .iter()
        .filter(|(_, o)| property_truthy(&o.properties, "takeable", &world.names))
}

// --- the walker -------------------------------------------------------------

/// Walks one expression for effects and reads, for one behavior.
struct Walker<'a, 'w> {
    world: &'w GrueWorld,
    /// Resolves the names of reduced expressions (the reducer's interner is a
    /// superset of the world's, so world bodies resolve in it too).
    names: &'a Interner,
    analysis: &'a mut EffectAnalysis,
    inlining: &'a mut HashSet<&'w str>,
    behavior: BehaviorRef,
    /// What `?self` resolves to.
    self_name: Option<&'a str>,
}

impl<'w> Walker<'_, 'w> {
    fn symbol(&self, expr: &Expr) -> Option<&str> {
        match expr.kind {
            ExprKind::Symbol(n) => Some(self.names.resolve(n)),
            _ => None,
        }
    }

    /// `@object` as written, or `?self` as the behavior's own entity; `None`
    /// for anything else.
    fn resolve_object(&self, expr: &Expr) -> Option<String> {
        let name = self.symbol(expr)?;
        if name.starts_with('@') {
            return Some(name.to_owned());
        }
        if name == "?self" {
            return self.self_name.filter(|s| !s.is_empty()).map(str::to_owned);
        }
        None
    }

    fn walk(&mut self, expr: &Expr) {
        // Bodies can nest deeply; grow the stack rather than overflow it.
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || self.walk_inner(expr));
    }

    fn walk_inner(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Symbol(_)
            | ExprKind::Str(_)
            | ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::Keyword(_) => {}
            // `{k v ...}`: keys and values are ordinary expressions.
            ExprKind::Map(pairs) => {
                for (k, v) in pairs {
                    self.walk(k);
                    self.walk(v);
                }
            }
            ExprKind::List(items) => self.list(items),
        }
    }

    fn walk_all(&mut self, items: &[Expr]) {
        for item in items {
            self.walk(item);
        }
    }

    fn list(&mut self, items: &[Expr]) {
        let Some(head) = items.first() else {
            return;
        };
        match head.kind {
            ExprKind::Symbol(h) => {
                if self.symbol_call(self.names.resolve(h), items) {
                    return;
                }
            }
            // `(:prop @obj)` reads a property.
            ExprKind::Keyword(prop) if items.len() >= 2 => {
                if let Some(object) = self.resolve_object(&items[1]) {
                    let prop = self.names.resolve(prop);
                    self.analysis
                        .add_read(StateRef::property(&object, prop), self.behavior.clone());
                }
                self.walk_all(&items[2..]);
                return;
            }
            _ => {}
        }
        self.walk_all(items);
    }

    /// A call `(name args...)`: whether it was recognized and fully handled. An
    /// unrecognized call, or one with too few arguments, is walked as plain
    /// children by the caller.
    fn symbol_call(&mut self, name: &str, items: &[Expr]) -> bool {
        // A call to a world function is walked into, once, as well as its
        // arguments.
        if let Some((key, function)) = self.world.functions.get_key_value(name) {
            if self.inlining.insert(key.as_str()) {
                self.walk(&function.body);
                self.inlining.remove(key.as_str());
            }
            self.walk_all(&items[1..]);
            return true;
        }
        if name == "=" && items.len() == 3 {
            self.argument_constraint(items);
            return true;
        }
        if let Some(kind) = MutationKind::from_name(name) {
            return self.mutation(kind, items);
        }
        match name {
            // Reads of location and queue state.
            "loc" | "held?" | "in-room?" if items.len() >= 2 => {
                if let Some(object) = self.resolve_object(&items[1]) {
                    self.analysis
                        .add_read(StateRef::location(&object), self.behavior.clone());
                }
                true
            }
            "queued?" if items.len() >= 2 => {
                let event = self.event_name(&items[1]);
                self.analysis
                    .add_read(StateRef::queue(&event), self.behavior.clone());
                true
            }
            _ => false,
        }
    }

    /// `(= ?arg @obj)` (either order) says the behavior requires `@obj` as an
    /// argument. The operands are walked as usual.
    fn argument_constraint(&mut self, items: &[Expr]) {
        let is_var = |e: &Expr| self.symbol(e).is_some_and(|n| n.starts_with('?'));
        let object = if is_var(&items[1]) {
            self.resolve_object(&items[2])
        } else if is_var(&items[2]) {
            self.resolve_object(&items[1])
        } else {
            None
        };
        if let Some(object) = object {
            self.analysis
                .add_required_arg(self.behavior.clone(), &object);
        }
        self.walk_all(&items[1..]);
    }

    /// An event named by a `queue`, `dequeue` or `queued?` argument: `@name` is
    /// `name`; a non-symbol is its Python `str()`.
    fn event_name(&self, expr: &Expr) -> String {
        strip_at(&py_str(expr, self.names)).to_owned()
    }

    /// The mutation `(kind args...)`: records its effect and returns `true`, or
    /// returns `false` when there are too few arguments for the analysis to
    /// model it (the call is then walked as plain children).
    ///
    /// Every [`MutationKind`] is matched here; there is no `_` arm.
    fn mutation(&mut self, kind: MutationKind, items: &[Expr]) -> bool {
        let behavior = self.behavior.clone();
        match kind {
            // (set @obj :prop value): the value's possible literals.
            MutationKind::Set => {
                if items.len() < 4 {
                    return false;
                }
                if let (Some(object), ExprKind::Keyword(prop)) =
                    (self.resolve_object(&items[1]), &items[2].kind)
                {
                    let state = StateRef::property(&object, self.names.resolve(*prop));
                    let targets = self.possible_values(&items[3]);
                    self.analysis.add_modify_values(state, behavior, targets);
                }
                self.walk_all(&items[3..]);
            }
            // (move @obj dest): the destination's possible literals.
            MutationKind::Move => {
                if items.len() < 3 {
                    return false;
                }
                if let Some(object) = self.resolve_object(&items[1]) {
                    let targets = self.possible_values(&items[2]);
                    self.analysis
                        .add_modify_values(StateRef::location(&object), behavior, targets);
                }
                self.walk(&items[2]);
            }
            // (take @obj): moves the object to the player.
            MutationKind::Take => {
                if items.len() < 2 {
                    return false;
                }
                if let Some(object) = self.resolve_object(&items[1]) {
                    self.analysis.add_modify(
                        StateRef::location(&object),
                        behavior,
                        Val::str("@player"),
                    );
                }
            }
            // (queue @event [n]) and (dequeue @event): the queue state.
            MutationKind::Queue | MutationKind::Dequeue => {
                if items.len() < 2 {
                    return false;
                }
                let event = self.event_name(&items[1]);
                self.analysis
                    .add_modify(StateRef::queue(&event), behavior, Val::Nil);
            }
            // (inc @obj :prop [n]) and (dec ...): read the number, write a
            // data-dependent one.
            MutationKind::Inc | MutationKind::Dec => {
                if items.len() < 3 {
                    return false;
                }
                let prop = match items[2].kind {
                    ExprKind::Symbol(n) | ExprKind::Keyword(n) => Some(self.names.resolve(n)),
                    _ => None,
                };
                if let (Some(object), Some(prop)) = (self.resolve_object(&items[1]), prop) {
                    let state = StateRef::property(&object, prop);
                    self.analysis.add_read(state.clone(), behavior.clone());
                    self.analysis.add_modify(state, behavior, Val::Nil);
                }
                self.walk_all(&items[3..]);
            }
            // (set-in @obj '(:prop key ...) value): at this granularity, a
            // write of the property the path starts with.
            MutationKind::SetIn => {
                if items.len() < 4 {
                    return false;
                }
                let keys = self.path_keys(&items[2]);
                if let (Some(object), Some(first)) = (self.resolve_object(&items[1]), keys.first())
                {
                    self.analysis.add_modify(
                        StateRef::property(&object, first),
                        behavior,
                        Val::Nil,
                    );
                }
                self.walk(&items[3]);
            }
            // (expose @obj): sets `:known` to true.
            MutationKind::Expose => {
                if items.len() < 2 {
                    return false;
                }
                if let Some(object) = self.resolve_object(&items[1]) {
                    self.analysis.add_modify_values(
                        StateRef::property(&object, "known"),
                        behavior,
                        [Val::Bool(true)],
                    );
                }
            }
        }
        true
    }

    /// The key names of a `set-in` path: `'(:a :b)` or a bare `(:a :b)` of
    /// keywords and symbols. Empty if the path is not statically a list of
    /// them.
    fn path_keys(&self, expr: &Expr) -> Vec<String> {
        let ExprKind::List(items) = &expr.kind else {
            return Vec::new();
        };
        let mut items: &[Expr] = items;
        if items.first().and_then(|h| self.symbol(h)) == Some("quote") {
            match items.get(1).map(|e| &e.kind) {
                Some(ExprKind::List(inner)) => items = inner,
                _ => return Vec::new(),
            }
        }
        let mut keys = Vec::new();
        for item in items {
            match item.kind {
                ExprKind::Keyword(n) | ExprKind::Symbol(n) => {
                    keys.push(self.names.resolve(n).to_owned());
                }
                _ => return Vec::new(),
            }
        }
        keys
    }

    /// The literal an expression is, if it is one; `None` for anything else,
    /// and for `nil`, as in Python.
    fn literal(&self, expr: &Expr) -> Option<Val> {
        match &expr.kind {
            ExprKind::Bool(b) => Some(Val::Bool(*b)),
            ExprKind::Int(n) => Some(Val::Int(*n)),
            ExprKind::Str(s) => Some(Val::Str(s.clone())),
            ExprKind::Keyword(n) => Some(Val::str(self.names.resolve(*n))),
            ExprKind::Symbol(n) => {
                let name = self.names.resolve(*n);
                if name.starts_with('@') {
                    Some(Val::str(name))
                } else if name == "true" {
                    Some(Val::Bool(true))
                } else if name == "false" {
                    Some(Val::Bool(false))
                } else if name == "nil" {
                    None
                } else if self.world.rooms.contains_key(name)
                    || self.world.objects.contains_key(name)
                {
                    Some(Val::str(name))
                } else {
                    None
                }
            }
            ExprKind::List(_) | ExprKind::Map(_) => None,
        }
    }

    /// Every literal an expression can evaluate to, following `cond` and `if`
    /// results; `{Nil}` where it is unknown.
    fn possible_values(&self, expr: &Expr) -> ValueSet {
        let mut values = ValueSet::default();
        if let Some(literal) = self.literal(expr) {
            values.insert(literal);
            return values;
        }
        let unknown = |mut v: ValueSet| {
            if v.is_empty() {
                v.insert(Val::Nil);
            }
            v
        };
        let ExprKind::List(items) = &expr.kind else {
            return unknown(values);
        };
        let Some(name) = items.first().and_then(|h| self.symbol(h)) else {
            return unknown(values);
        };
        match name {
            // (cond (test result) ...): each clause's first result.
            "cond" => {
                for clause in &items[1..] {
                    if let ExprKind::List(parts) = &clause.kind
                        && parts.len() >= 2
                    {
                        values.extend(self.possible_values(&parts[1]));
                    }
                }
                unknown(values)
            }
            // (if test then [else]).
            "if" => {
                if items.len() >= 3 {
                    values.extend(self.possible_values(&items[2]));
                }
                if items.len() >= 4 {
                    values.extend(self.possible_values(&items[3]));
                }
                unknown(values)
            }
            _ => unknown(values),
        }
    }
}
