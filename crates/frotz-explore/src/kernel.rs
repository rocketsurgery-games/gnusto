//! The reference kernel: a concrete, fully unabstracted breadth-first
//! enumeration of a game's reachable state graph.
//!
//! A port of `src/frotz/kernel.py` (see `docs/design/state-graph-kernel.md`).
//! This is the ground truth every later abstraction (cone-of-influence
//! projection, value-domain abstraction, the reversibility quotient) is
//! differential-tested against: an abstraction is sound iff, on every game
//! small enough to enumerate, it agrees with the kernel on the property in
//! question. It is deliberately tiny and does not scale; scaling is the job of
//! the layers built on top.
//!
//! A game is a deterministic labeled transition system `(S, A, →, s₀, φ)`:
//!
//! * `S`: concrete states, a total assignment to every state variable (each
//!   entity's location and properties, and the event queue). Finite, because
//!   every variable has a finite domain once engine bookkeeping is projected
//!   out ([`BOOKKEEPING_PROPS`]).
//! * `A`: [`Action`]s, as [`Kernel::enumerate_actions`] produces them.
//! * `→`: [`Kernel::step`], the runtime's own `do` followed by one turn of
//!   events.
//! * `T ⊆ S`: the terminal states, where the game has ended ([`Terminal`]:
//!   the player has won or lost). No action is taken from one: `→` has no
//!   edges out of `T`.
//! * `s₀`: the runtime's initial state.
//! * `φ`: the goal predicate (the world's victory condition, or a supplied
//!   one).
//!
//! The search never replays a path: [`Runtime`]'s state is persistent, so a
//! [`GameState`] snapshot is O(1) and every queued state carries its own.
//!
//! ```
//! use frotz_explore::explore;
//!
//! let world = grue::load_sources(&[(
//!     "mini.grue",
//!     "(world :name \"Mini\" :player @player)
//!      (victory :when (held? @gem))
//!      (room @cell :description \"Cell\" :properties (:lit true))
//!      (object @player :location @cell)
//!      (object @gem :location @cell :properties (:takeable true))",
//! )])
//! .unwrap();
//! let game = std::rc::Rc::new(grue::Game::new(world).unwrap());
//! let graph = explore(&game, None, 1000).unwrap();
//! assert!(!graph.hit_limit);
//! assert!(graph.goal_reachable());
//! ```

use std::collections::VecDeque;
use std::rc::Rc;

use grue::{EntityDef, Game, GameState, GrueError, Name, OutcomeKind, ParamType, Runtime, Value};
use grue_syntax::{Expr, ExprKind, Interner};
use rustc_hash::{FxHashMap, FxHashSet};

/// Engine bookkeeping properties excluded from the fingerprint.
///
/// The runtime writes them on every successful action (the move counter,
/// score); they are pure output: no behavior guard branches on them and no
/// goal we analyze reads them. Including them would make the "fully concrete"
/// state space infinite (the move counter grows without bound), so even the
/// reference kernel must apply this one, obviously sound projection to be
/// finite at all. It is the degenerate case of cone-of-influence reduction.
pub const BOOKKEEPING_PROPS: [&str; 2] = ["moves", "score"];

/// Verbs that never denote a player-invokable action (engine-internal).
const INTERNAL_VERBS: [&str; 5] = ["through", "describe", "fdesc", "on-enter", "on-exit"];

/// The index of a state in a [`StateGraph`]; the initial state is `0`.
pub type StateId = u32;
/// The index of an action in [`StateGraph::actions`].
pub type ActionId = u32;
/// The index of an entity form in a [`StateTable`].
pub type FormId = u32;
/// The index of a queue form in a [`StateTable`].
pub type QueueId = u32;

// === Terminal states =========================================================

/// How a game ends. A state in which the game has ended is *terminal*: the
/// kernel records it (and tests the goal in it) but takes no action from it,
/// so it has no outgoing edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    /// The player has won: the world's victory condition holds, or an action
    /// or event reported `(victory true)` (the player's `:won`).
    Victory,
    /// The player has lost: some defeat condition holds, or an action or
    /// event reported `(death true)` (the player's `:dead`). A state that is
    /// both is a defeat: a dead player has won nothing.
    Defeat,
}

// === Actions ==================================================================

/// An argument of an [`Action`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Arg {
    /// An in-scope entity.
    Entity(Name),
    /// Text: a direction, or a string literal from a behavior's source.
    Str(Rc<str>),
    /// An integer literal from a behavior's source.
    Int(i64),
    /// A boolean literal from a behavior's source.
    Bool(bool),
}

impl Arg {
    /// The argument as the value the runtime's `do` takes.
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Arg::Entity(n) => Value::Entity(*n),
            Arg::Str(s) => Value::Str(Rc::clone(s)),
            Arg::Int(i) => Value::Int(*i),
            Arg::Bool(b) => Value::Bool(*b),
        }
    }

    /// The argument as text (`@gem`, `4271`, `true`).
    #[must_use]
    pub fn render(&self, names: &Interner) -> String {
        match self {
            Arg::Entity(n) => names.resolve(*n).to_owned(),
            Arg::Str(s) => s.to_string(),
            Arg::Int(i) => i.to_string(),
            Arg::Bool(b) => b.to_string(),
        }
    }
}

/// A player (or engine) action: `(do TARGET :verb ARG ...)`, or waiting a
/// turn.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// `(do target :verb args...)`. A movement is `target` = the destination
    /// room, `verb` = `go`, one argument: the direction.
    Do {
        /// The entity acted on.
        target: Name,
        /// The verb, without the colon.
        verb: Rc<str>,
        /// The remaining arguments.
        args: Vec<Arg>,
    },
    /// Let one turn of events pass.
    Wait,
}

impl Action {
    /// The action as text: `take @key`, `go @hall east`, `wait _wait`.
    #[must_use]
    pub fn render(&self, names: &Interner) -> String {
        match self {
            Action::Wait => "wait _wait".to_owned(),
            Action::Do { target, verb, args } => {
                let mut out = format!("{verb} {}", names.resolve(*target));
                for arg in args {
                    out.push(' ');
                    out.push_str(&arg.render(names));
                }
                out
            }
        }
    }
}

// === The action plan ==========================================================

/// What the kernel needs to know about one behavior, computed once per game.
struct BehaviorPlan {
    verb: Rc<str>,
    /// One entry per parameter: its declared type, if any.
    params: Vec<Option<ParamType>>,
    /// The source-derived pool of candidate *value* arguments.
    literals: Vec<Arg>,
}

/// What the kernel needs to know about one object, computed once per game.
struct ObjectPlan {
    behaviors: Vec<BehaviorPlan>,
    takeable: bool,
    /// A container or a surface: a legal `put` destination.
    holds: bool,
}

/// The string, number and boolean literals appearing in a behavior body, in
/// order of first appearance.
///
/// This is the source-derived pool of candidate *value* arguments (passwords,
/// combinations, boolean flags) for behaviors that consume a value rather than
/// an in-scope object: the PC login's `(do @pc :login xyzzy)`, a combination
/// lock, a dial. Value arguments are not drawn from object scope, so without
/// this the kernel could never generate the winning action and would report a
/// false NO.
///
/// Soundness note: this closes the common case where the accepted value is
/// compared against a literal in the guard (so it appears in the body). A
/// value that never appears literally in source (pure foreknowledge, such as a
/// doc-check copy-protection password) remains a residual incompleteness,
/// modelled properly by the hidden-knowledge approach in yak gnusto-266.5.4.
fn literal_args(body: &Expr) -> Vec<Arg> {
    fn walk(e: &Expr, seen: &mut FxHashSet<Arg>, out: &mut Vec<Arg>) {
        let arg = match &e.kind {
            ExprKind::List(items) => {
                for item in items {
                    walk(item, seen, out);
                }
                return;
            }
            ExprKind::Map(pairs) => {
                for (k, v) in pairs {
                    walk(k, seen, out);
                    walk(v, seen, out);
                }
                return;
            }
            ExprKind::Bool(b) => Arg::Bool(*b),
            ExprKind::Int(i) => Arg::Int(*i),
            ExprKind::Str(s) => Arg::Str(Rc::from(s.as_str())),
            // A symbol or keyword is not a value literal.
            ExprKind::Symbol(_) | ExprKind::Keyword(_) => return,
        };
        if seen.insert(arg.clone()) {
            out.push(arg);
        }
    }
    let mut out = Vec::new();
    walk(body, &mut FxHashSet::default(), &mut out);
    out
}

/// Whether the entity starts with a truthy (Python-truthy: not nil, false, 0,
/// or empty) value for `prop`, flags and implied properties included, as the
/// runtime's initial state holds it.
pub(crate) fn has_flag(names: &Interner, def: &EntityDef, prop: &str) -> bool {
    names
        .get(prop)
        .and_then(|p| def.properties.iter().find(|(k, _)| *k == p))
        .is_some_and(|(_, v)| v.is_flag_set())
}

fn plan_objects(game: &Game) -> FxHashMap<Name, ObjectPlan> {
    let names = game.names();
    let flag = |def: &EntityDef, prop: &str| has_flag(names, def, prop);
    let mut plans = FxHashMap::default();
    for def in game.entities().iter().filter(|d| !d.is_room) {
        let behaviors = def
            .behaviors
            .iter()
            .filter(|b| !INTERNAL_VERBS.contains(&b.verb.as_str()))
            .map(|b| BehaviorPlan {
                verb: Rc::from(b.verb.as_str()),
                params: b.types.clone(),
                literals: if b.params.is_empty() {
                    Vec::new()
                } else {
                    literal_args(&b.body)
                },
            })
            .collect();
        plans.insert(
            def.name,
            ObjectPlan {
                behaviors,
                takeable: flag(def, "takeable"),
                holds: flag(def, "container") || flag(def, "surface"),
            },
        );
    }
    plans
}

/// The cartesian product of `pools`, last pool varying fastest (Python's
/// `itertools.product` order).
fn product(pools: &[Vec<Arg>]) -> Vec<Vec<Arg>> {
    if pools.iter().any(Vec::is_empty) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut idx = vec![0usize; pools.len()];
    'next: loop {
        out.push(idx.iter().zip(pools).map(|(i, p)| p[*i].clone()).collect());
        for k in (0..idx.len()).rev() {
            idx[k] += 1;
            if idx[k] < pools[k].len() {
                continue 'next;
            }
            idx[k] = 0;
        }
        return out;
    }
}

// === Fingerprints =============================================================

/// One entity's slice of a state: where it is and what its (non-ignored)
/// properties hold, properties in a canonical order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Form {
    /// The entity, `@name`.
    pub entity: Name,
    /// Where it is; `None` for none (and for every room).
    pub location: Option<Name>,
    /// Its properties, sorted by a canonical (per-run) order of the names.
    pub props: Box<[(Name, Value)]>,
}

/// One queued event and its countdown (`None` is indefinite). A queue is a
/// sequence of these in firing order.
pub type QueueItem = (Name, Option<i64>);

/// The interned parts a [`Fingerprint`] refers to.
///
/// A state is a handful of entities that changed and hundreds that did not, so
/// each distinct entity form (and each distinct queue) is stored once and a
/// fingerprint is a short vector of ids. Interning is exact: two forms get one
/// id iff they are equal.
#[derive(Debug, Default)]
pub struct StateTable {
    forms: Vec<Rc<Form>>,
    form_ids: FxHashMap<Rc<Form>, FormId>,
    queues: Vec<Rc<[QueueItem]>>,
    queue_ids: FxHashMap<Rc<[QueueItem]>, QueueId>,
}

impl StateTable {
    fn intern_form(&mut self, form: Form) -> FormId {
        if let Some(id) = self.form_ids.get(&form) {
            return *id;
        }
        let id = FormId::try_from(self.forms.len()).expect("fewer than 2^32 forms");
        let form = Rc::new(form);
        self.forms.push(Rc::clone(&form));
        self.form_ids.insert(form, id);
        id
    }

    fn intern_queue(&mut self, queue: Vec<QueueItem>) -> QueueId {
        if let Some(id) = self.queue_ids.get(queue.as_slice()) {
            return *id;
        }
        let id = QueueId::try_from(self.queues.len()).expect("fewer than 2^32 queues");
        let queue: Rc<[QueueItem]> = queue.into();
        self.queues.push(Rc::clone(&queue));
        self.queue_ids.insert(queue, id);
        id
    }

    /// The entity form with this id.
    #[must_use]
    pub fn form(&self, id: FormId) -> &Form {
        &self.forms[id as usize]
    }

    /// Every distinct entity form seen, in the order first seen.
    pub fn forms(&self) -> impl Iterator<Item = &Form> {
        self.forms.iter().map(|f| &**f)
    }

    /// The queue with this id, in firing order (the order is part of a state).
    #[must_use]
    pub fn queue(&self, id: QueueId) -> &[QueueItem] {
        &self.queues[id as usize]
    }
}

/// The concrete state as a hashable value, minus engine bookkeeping: the exact
/// identity of a state, never a lossy projection. Two states have equal
/// fingerprints iff every tracked variable agrees.
///
/// A fingerprint refers into the [`StateTable`] of the [`Kernel`] (or
/// [`StateGraph`]) that made it and means nothing with another.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Fingerprint {
    entities: Rc<[FormId]>,
    queue: QueueId,
}

impl Fingerprint {
    /// The form of each entity, in the game's entity order (rooms first).
    #[must_use]
    pub fn forms(&self) -> &[FormId] {
        &self.entities
    }

    /// The event queue.
    #[must_use]
    pub fn queue(&self) -> QueueId {
        self.queue
    }
}

// === The kernel ===============================================================

/// A runtime together with everything the search needs around it: the action
/// plan, the fingerprint table, and the ignored (projected-out) properties.
pub struct Kernel {
    game: Rc<Game>,
    rt: Runtime,
    plan: FxHashMap<Name, ObjectPlan>,
    table: StateTable,
    ignored: FxHashSet<Name>,
    /// A canonical order over names, assigned as they are met.
    rank: FxHashMap<Name, u32>,
    go: Rc<str>,
    take: Rc<str>,
    drop: Rc<str>,
    put: Rc<str>,
    /// The `:dead` and `:won` properties the runtime records on the player.
    dead: Option<Name>,
    won: Option<Name>,
}

impl Kernel {
    /// A kernel over `game`, in its initial state, ignoring
    /// [`BOOKKEEPING_PROPS`].
    ///
    /// # Errors
    /// The error of the first top-level constant that fails to evaluate.
    pub fn new(game: Rc<Game>) -> Result<Kernel, GrueError> {
        Kernel::with_ignored_props(game, &BOOKKEEPING_PROPS)
    }

    /// A kernel whose fingerprints leave out the properties named in
    /// `ignored` (on every entity): the hook for projections that drop
    /// variables nothing reads.
    ///
    /// # Errors
    /// The error of the first top-level constant that fails to evaluate.
    pub fn with_ignored_props(game: Rc<Game>, ignored: &[&str]) -> Result<Kernel, GrueError> {
        let rt = Runtime::new(Rc::clone(&game))?;
        let plan = plan_objects(&game);
        let ignored = ignored.iter().filter_map(|p| game.names().get(p)).collect();
        let (dead, won) = (game.names().get("dead"), game.names().get("won"));
        Ok(Kernel {
            game,
            rt,
            plan,
            table: StateTable::default(),
            ignored,
            rank: FxHashMap::default(),
            go: Rc::from("go"),
            take: Rc::from("take"),
            drop: Rc::from("drop"),
            put: Rc::from("put"),
            dead,
            won,
        })
    }

    /// The game.
    #[must_use]
    pub fn game(&self) -> &Rc<Game> {
        &self.game
    }

    /// The runtime, in whatever state the kernel left it.
    pub fn runtime(&mut self) -> &mut Runtime {
        &mut self.rt
    }

    /// What the [`Fingerprint`]s made so far refer into.
    #[must_use]
    pub fn table(&self) -> &StateTable {
        &self.table
    }

    /// The fingerprint of the runtime's current state.
    pub fn fingerprint(&mut self) -> Fingerprint {
        let state = self.rt.snapshot();
        self.fingerprint_of(&state)
    }

    /// The fingerprint of `state`.
    pub fn fingerprint_of(&mut self, state: &GameState) -> Fingerprint {
        let entities: Vec<FormId> = self
            .game
            .entities()
            .iter()
            .enumerate()
            .map(|(i, def)| {
                let entity = state.entity(i);
                let mut props: Vec<(Name, Value)> = entity
                    .properties
                    .iter()
                    .filter(|(k, _)| !self.ignored.contains(*k))
                    .map(|(k, v)| (*k, v.clone()))
                    .collect();
                let rank = &mut self.rank;
                props.sort_by_cached_key(|(k, _)| rank_of(rank, *k));
                self.table.intern_form(Form {
                    entity: def.name,
                    location: entity.location,
                    props: props.into(),
                })
            })
            .collect();
        // In firing order: the queue is a sequence, not a set (`docs/grue-semantics.md`
        // section 7), because two queues with the same members in another order
        // fire in another order.
        let queue: Vec<QueueItem> = state.queue().map(|q| (q.event, q.countdown)).collect();
        Fingerprint {
            entities: entities.into(),
            queue: self.table.intern_queue(queue),
        }
    }

    /// Whether the game has ended in the runtime's current state.
    ///
    /// Defeat is the runtime's `check_defeat` (any `(defeat ...)` condition)
    /// or the player's `:dead`; victory is `check_victory` or the player's
    /// `:won`. The flags are what an action's or event's `(death true)` /
    /// `(victory true)` context leaves on the player, so a game that ends
    /// that way without declaring a condition still ends.
    pub fn terminal(&mut self) -> Option<Terminal> {
        let player = self.game.player();
        let flag = |rt: &Runtime, prop: Option<Name>| {
            prop.and_then(|p| rt.raw_property(player, p))
                .is_some_and(|v| v.is_truthy())
        };
        if self.rt.check_defeat().is_some() || flag(&self.rt, self.dead) {
            Some(Terminal::Defeat)
        } else if self.rt.check_victory() || flag(&self.rt, self.won) {
            Some(Terminal::Victory)
        } else {
            None
        }
    }

    /// A sound *superset* of the actions available in the runtime's current
    /// state, in a deterministic order.
    ///
    /// Completeness obligation: this must include every action that could
    /// succeed, so the search misses no reachable state. Over-approximating is
    /// safe: a spurious action simply comes back blocked and adds no edge. So
    /// we enumerate generously, in this order:
    ///
    /// 1. every real exit of the player's room (`go`);
    /// 2. every declared behavior verb on every in-scope object, in scope
    ///    order (scope is the visible objects and the inventory, sorted by
    ///    name). A behavior's arguments are the cartesian product of each
    ///    parameter's candidate pool: in-scope entities for an `:entity`
    ///    parameter, source-derived literals ([`literal_args`]) for a
    ///    `:string`, `:number` or `:symbol` parameter, the union when it is
    ///    untyped. This makes multi-argument and value-argument behaviors (the
    ///    PC login flow) enumerable; the one remaining gap, values known only
    ///    by foreknowledge, is tracked by gnusto-266.5.4;
    /// 3. the runtime defaults on takeable objects: `take`, `drop`, and `put`
    ///    into each container or surface in scope. (`put` targets only genuine
    ///    containers and surfaces, matching the effect model's footprint:
    ///    allowing it into arbitrary objects manufactures a combinatorial
    ///    blowup of bogus nesting states that no real action produces);
    /// 4. [`Action::Wait`].
    ///
    /// # Errors
    /// Whatever evaluating the room's lighting raises.
    pub fn enumerate_actions(&mut self) -> Result<Vec<Action>, GrueError> {
        let game = Rc::clone(&self.game);
        let names = game.names();
        let mut actions = Vec::new();

        for (direction, to) in self.rt.exits() {
            actions.push(Action::Do {
                target: to,
                verb: Rc::clone(&self.go),
                args: vec![Arg::Str(Rc::from(direction.as_str()))],
            });
        }

        let mut scope = self.rt.visible_objects(false)?;
        scope.extend(self.rt.inventory());
        scope.sort_by(|a, b| names.resolve(*a).cmp(names.resolve(*b)));
        scope.dedup();
        let scope_args: Vec<Arg> = scope.iter().map(|n| Arg::Entity(*n)).collect();

        for name in &scope {
            let Some(object) = self.plan.get(name) else {
                continue;
            };
            for beh in &object.behaviors {
                if beh.params.is_empty() {
                    actions.push(Action::Do {
                        target: *name,
                        verb: Rc::clone(&beh.verb),
                        args: Vec::new(),
                    });
                    continue;
                }
                let pools: Vec<Vec<Arg>> = beh
                    .params
                    .iter()
                    .map(|ty| match ty {
                        Some(ParamType::Entity) => scope_args.clone(),
                        Some(ParamType::String | ParamType::Number | ParamType::Symbol) => {
                            beh.literals.clone()
                        }
                        None => scope_args.iter().chain(&beh.literals).cloned().collect(),
                    })
                    .collect();
                for args in product(&pools) {
                    actions.push(Action::Do {
                        target: *name,
                        verb: Rc::clone(&beh.verb),
                        args,
                    });
                }
            }
        }

        let containers: Vec<Name> = scope
            .iter()
            .copied()
            .filter(|n| self.plan.get(n).is_some_and(|o| o.holds))
            .collect();
        for name in &scope {
            if !self.plan.get(name).is_some_and(|o| o.takeable) {
                continue;
            }
            for verb in [&self.take, &self.drop] {
                actions.push(Action::Do {
                    target: *name,
                    verb: Rc::clone(verb),
                    args: Vec::new(),
                });
            }
            for dest in containers.iter().filter(|d| *d != name) {
                actions.push(Action::Do {
                    target: *name,
                    verb: Rc::clone(&self.put),
                    args: vec![Arg::Entity(*dest)],
                });
            }
        }

        actions.push(Action::Wait);
        Ok(actions)
    }

    /// Applies `action` to `snapshot` and returns the successor state, or
    /// `None` if the action did not succeed (blocked, defaulted, redirected or
    /// errored). Afterwards the runtime is in the successor state. `snapshot`
    /// is a value: it is not changed.
    pub fn step(&mut self, snapshot: &GameState, action: &Action) -> Option<GameState> {
        self.rt.restore(snapshot.clone());
        match action {
            Action::Wait => {
                self.rt.process_events();
            }
            Action::Do { target, verb, args } => {
                let game = Rc::clone(&self.game);
                let args = args.iter().map(Arg::to_value).collect();
                let result = self.rt.do_action(game.names().resolve(*target), verb, args);
                if result.outcome != OutcomeKind::Success {
                    return None;
                }
                self.rt.process_events();
            }
        }
        Some(self.rt.snapshot())
    }

    /// Enumerates the concrete reachable state graph by breadth-first search.
    /// Victory and defeat states ([`terminal`](Self::terminal)) are recorded,
    /// and the goal is tested in them, but the search goes no further from
    /// them.
    ///
    /// `goal` defaults to the world's victory condition and is evaluated in
    /// each newly reached state. The search is sound and complete for the
    /// concrete semantics up to `max_states` (past which
    /// [`StateGraph::hit_limit`] is set: the honest signal that this game is
    /// beyond the concrete kernel and needs the abstraction layers). Reaching
    /// the cap stops the search the moment the state that reached it is
    /// recorded.
    ///
    /// # Errors
    /// Whatever evaluating a room's lighting raises.
    pub fn explore(
        self,
        goal: Option<&mut dyn FnMut(&mut Runtime) -> bool>,
        max_states: usize,
    ) -> Result<StateGraph, GrueError> {
        self.explore_to(goal, max_states, false)
    }

    /// Like [`explore`](Self::explore), but with `stop_at_goal` the search
    /// ends the moment a state satisfying the goal is recorded (the goal
    /// state is then the last one, and the graph is only the part of the
    /// state space breadth-first search had covered: [`StateGraph::path_to`]
    /// that state is a shortest path, and `hit_limit` stays unset). This is
    /// what a reachability query wants; an answer key wants the whole graph.
    ///
    /// # Errors
    /// Whatever evaluating a room's lighting raises.
    pub fn explore_to(
        mut self,
        goal: Option<&mut dyn FnMut(&mut Runtime) -> bool>,
        max_states: usize,
        stop_at_goal: bool,
    ) -> Result<StateGraph, GrueError> {
        let mut goal = goal;
        let mut is_goal = |rt: &mut Runtime| match goal.as_mut() {
            Some(g) => g(rt),
            None => rt.check_victory(),
        };

        let mut ids: FxHashMap<Fingerprint, StateId> = FxHashMap::default();
        let mut states: Vec<Fingerprint> = Vec::new();
        let mut parent: Vec<Option<u32>> = Vec::new();
        let mut action_ids: FxHashMap<Action, ActionId> = FxHashMap::default();
        let mut actions: Vec<Action> = Vec::new();
        let mut edges: Vec<Edge> = Vec::new();
        let mut goal_ids: Vec<StateId> = Vec::new();
        let mut victory_ids: Vec<StateId> = Vec::new();
        let mut defeat_ids: Vec<StateId> = Vec::new();
        let mut hit_limit = false;

        let fp0 = self.fingerprint();
        ids.insert(fp0.clone(), 0);
        states.push(fp0);
        parent.push(None);
        let mut found = false;
        if is_goal(&mut self.rt) {
            goal_ids.push(0);
            found = stop_at_goal;
        }

        let mut frontier: VecDeque<(StateId, GameState)> = VecDeque::new();
        if self.note_terminal(0, &mut victory_ids, &mut defeat_ids) {
            frontier.push_back((0, self.rt.snapshot()));
        }
        'bfs: while let Some((sid, snap)) = frontier.pop_front().filter(|_| !found) {
            self.rt.restore(snap.clone());
            for action in self.enumerate_actions()? {
                let Some(succ) = self.step(&snap, &action) else {
                    continue;
                };
                let fp = self.fingerprint_of(&succ);
                let action_id = *action_ids.entry(action).or_insert_with_key(|a| {
                    actions.push(a.clone());
                    ActionId::try_from(actions.len() - 1).expect("fewer than 2^32 actions")
                });
                if let Some(&to) = ids.get(&fp) {
                    edges.push(Edge {
                        from: sid,
                        action: action_id,
                        to,
                    });
                    continue;
                }
                let nid = StateId::try_from(states.len()).expect("fewer than 2^32 states");
                ids.insert(fp.clone(), nid);
                states.push(fp);
                parent.push(Some(
                    u32::try_from(edges.len()).expect("fewer than 2^32 edges"),
                ));
                edges.push(Edge {
                    from: sid,
                    action: action_id,
                    to: nid,
                });
                // The runtime is in `succ` (see `step`).
                let live = self.note_terminal(nid, &mut victory_ids, &mut defeat_ids);
                if is_goal(&mut self.rt) {
                    goal_ids.push(nid);
                    if stop_at_goal {
                        break 'bfs;
                    }
                }
                if states.len() >= max_states {
                    hit_limit = true;
                    break 'bfs;
                }
                if live {
                    frontier.push_back((nid, succ));
                }
            }
        }
        Ok(StateGraph {
            table: self.table,
            states,
            actions,
            edges,
            goal_ids,
            victory_ids,
            defeat_ids,
            hit_limit,
            parent,
        })
    }
}

impl Kernel {
    /// Records state `id` (the runtime is in it) as terminal if it is, and
    /// returns whether the search goes on from it.
    fn note_terminal(
        &mut self,
        id: StateId,
        victory_ids: &mut Vec<StateId>,
        defeat_ids: &mut Vec<StateId>,
    ) -> bool {
        match self.terminal() {
            Some(Terminal::Victory) => victory_ids.push(id),
            Some(Terminal::Defeat) => defeat_ids.push(id),
            None => return true,
        }
        false
    }
}

fn rank_of(rank: &mut FxHashMap<Name, u32>, name: Name) -> u32 {
    let next = u32::try_from(rank.len()).expect("fewer than 2^32 names");
    *rank.entry(name).or_insert(next)
}

// === The graph ================================================================

/// A transition of the state graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The state the action was taken in.
    pub from: StateId,
    /// The action, an index into [`StateGraph::actions`].
    pub action: ActionId,
    /// The state it led to (possibly `from`).
    pub to: StateId,
}

/// The reachable state graph [`Kernel::explore`] found.
#[derive(Debug)]
pub struct StateGraph {
    /// What the states' fingerprints refer into.
    pub table: StateTable,
    /// The fingerprint of each state, by [`StateId`]; the initial state is
    /// `0`, the rest in the order the search reached them.
    pub states: Vec<Fingerprint>,
    /// Every distinct action that succeeded somewhere, in the order first
    /// seen.
    pub actions: Vec<Action>,
    /// Every successful transition, in the order the search took them
    /// (including those into states already known).
    pub edges: Vec<Edge>,
    /// The states satisfying the goal, in ascending order.
    pub goal_ids: Vec<StateId>,
    /// The terminal states in which the player has won, in ascending order
    /// (see [`Terminal`]). They have no outgoing edges.
    pub victory_ids: Vec<StateId>,
    /// The terminal states in which the player has lost, in ascending order.
    /// They have no outgoing edges.
    pub defeat_ids: Vec<StateId>,
    /// The search stopped at `max_states` before reaching a fixpoint.
    pub hit_limit: bool,
    /// For each state but the first, the edge that discovered it.
    parent: Vec<Option<u32>>,
}

impl StateGraph {
    /// The number of distinct states found.
    #[must_use]
    pub fn num_states(&self) -> usize {
        self.states.len()
    }

    /// The initial state.
    #[must_use]
    pub fn initial_id(&self) -> StateId {
        0
    }

    /// Whether some found state satisfies the goal.
    #[must_use]
    pub fn goal_reachable(&self) -> bool {
        !self.goal_ids.is_empty()
    }

    /// A shortest sequence of actions from the initial state to `state` (the
    /// breadth-first tree path).
    #[must_use]
    pub fn path_to(&self, state: StateId) -> Vec<&Action> {
        let mut path = Vec::new();
        let mut at = state;
        while let Some(edge) = self.parent[at as usize] {
            let edge = self.edges[edge as usize];
            path.push(&self.actions[edge.action as usize]);
            at = edge.from;
        }
        path.reverse();
        path
    }
}

/// Enumerates the concrete reachable state graph of `game` by breadth-first
/// search (see [`Kernel::explore`]); `goal` defaults to the world's victory
/// condition.
///
/// # Errors
/// The error of a top-level constant that fails to evaluate, or of a room's
/// lighting.
pub fn explore(
    game: &Rc<Game>,
    goal: Option<&mut dyn FnMut(&mut Runtime) -> bool>,
    max_states: usize,
) -> Result<StateGraph, GrueError> {
    Kernel::new(Rc::clone(game))?.explore(goal, max_states)
}

/// [`explore`] that, with `stop_at_goal`, ends at the first state satisfying
/// the goal (see [`Kernel::explore_to`]).
///
/// # Errors
/// The error of a top-level constant that fails to evaluate, or of a room's
/// lighting.
pub fn explore_to(
    game: &Rc<Game>,
    goal: Option<&mut dyn FnMut(&mut Runtime) -> bool>,
    max_states: usize,
    stop_at_goal: bool,
) -> Result<StateGraph, GrueError> {
    Kernel::new(Rc::clone(game))?.explore_to(goal, max_states, stop_at_goal)
}
