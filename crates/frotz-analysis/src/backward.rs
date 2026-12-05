//! Backward constraint propagation: a port of `src/frotz/backward.py`.
//!
//! Starting from a terminal condition (a victory or defeat requirement, or a
//! goal given to `frotz requires`) the analyzer works backwards:
//!
//! 1. find the behaviors that can set the constraint's state to the wanted value
//!    (the [`EffectAnalysis`] says which modify it and to what);
//! 2. extract each one's preconditions from its body: the negation of the
//!    conditions leading to `(blocked ...)`, and the conditions on the paths to
//!    an effect on that state;
//! 3. expand each precondition the same way, until a constraint holds in the
//!    initial state, nothing can change it, or the depth limit is reached.
//!
//! The result is a [`ConstraintTree`], really a DAG: a constraint reached along
//! two paths is one node. Preconditions are decomposed conservatively (see
//! [`BackwardAnalyzer::decompose`]), which over-constrains negated conjunctions.
//!
//! # Order
//!
//! Python iterates `set`s of behaviors and doors, whose order depends on string
//! hashing and so changes from run to run (and with it which branch of the tree
//! is cut by a cycle or the depth limit). This port fixes the order: behaviors
//! in the order the effect analysis found them, doors in the order the rooms
//! name them. `scripts/frotz_analysis_fixtures.py` runs Python with the same
//! order.
//!
//! # Not Python's crashes
//!
//! Where Python raises (`>=` against a non-number, an unresolvable swap of
//! `(= (f) (g))`), this port treats the constraint as unsatisfied or
//! unparseable instead.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use grue::{GrueWorld, MutationKind};
use grue_syntax::{Expr, ExprKind};
use indexmap::{IndexMap, IndexSet};

use crate::effects::{
    BehaviorRef, EffectAnalysis, EngineAction, StateRef, Val, expr_truthy, property_truthy,
};
use crate::pystr::py_str;

// --- constraints ------------------------------------------------------------

/// A comparison operator of a [`Constraint`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    /// `=`
    Eq,
    /// `!=`
    Ne,
    /// `>=`
    Ge,
    /// `>`
    Gt,
    /// `<=`
    Le,
    /// `<`
    Lt,
}

impl Op {
    /// The operator as written: `=`, `!=`, `>=`, `>`, `<=` or `<`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "=",
            Self::Ne => "!=",
            Self::Ge => ">=",
            Self::Gt => ">",
            Self::Le => "<=",
            Self::Lt => "<",
        }
    }

    /// The operator written `text`, if there is one.
    #[must_use]
    pub fn from_name(text: &str) -> Option<Op> {
        [Self::Eq, Self::Ne, Self::Ge, Self::Gt, Self::Le, Self::Lt]
            .into_iter()
            .find(|op| op.as_str() == text)
    }

    /// The operator with its operands swapped: `a >= b` is `b <= a`.
    #[must_use]
    pub fn swapped(self) -> Op {
        match self {
            Self::Eq => Self::Eq,
            Self::Ne => Self::Ne,
            Self::Ge => Self::Le,
            Self::Gt => Self::Lt,
            Self::Le => Self::Ge,
            Self::Lt => Self::Gt,
        }
    }

    /// The operator under `(not ...)`: only equality flips (`>=` stays, as in
    /// Python's constraint parser).
    #[must_use]
    pub fn negated(self) -> Op {
        match self {
            Self::Eq => Self::Ne,
            Self::Ne => Self::Eq,
            Self::Ge | Self::Gt | Self::Le | Self::Lt => self,
        }
    }
}

/// The values of every tracked state, keyed by `str(ref)` (`@key:location`).
pub type StateValues = HashMap<String, Val>;

/// A constraint that must be satisfied: `state op value`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Constraint {
    /// The state constrained.
    pub state: StateRef,
    /// The comparison.
    pub op: Op,
    /// The value compared with.
    pub value: Val,
}

impl Constraint {
    /// `state op value`.
    #[must_use]
    pub fn new(state: StateRef, op: Op, value: Val) -> Self {
        Self { state, op, value }
    }

    /// Whether `current` satisfies the constraint.
    ///
    /// Equality treats `nil`, `"nil"` and `false` as one falsy value, as Grue
    /// does for `(:prop @obj)` tests. The orderings hold only for numbers (a
    /// boolean is the number 0 or 1).
    #[must_use]
    pub fn is_satisfied(&self, current: &Val) -> bool {
        match self.op {
            Op::Eq => values_equal(current, &self.value),
            Op::Ne => !values_equal(current, &self.value),
            Op::Ge | Op::Gt | Op::Le | Op::Lt => {
                let (Some(a), Some(b)) = (number(current), number(&self.value)) else {
                    return false;
                };
                match self.op {
                    Op::Ge => a >= b,
                    Op::Gt => a > b,
                    Op::Le => a <= b,
                    Op::Lt => a < b,
                    Op::Eq | Op::Ne => unreachable!("handled above"),
                }
            }
        }
    }
}

/// `state op value`, with Python's `str(value)`.
impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.state, self.op.as_str(), self.value)
    }
}

fn number(v: &Val) -> Option<i64> {
    match v {
        Val::Bool(b) => Some(i64::from(*b)),
        Val::Int(n) => Some(*n),
        Val::Nil | Val::Str(_) | Val::Other => None,
    }
}

fn falsy_like(v: &Val) -> bool {
    v.py_eq(&Val::Nil) || v.py_eq(&Val::str("nil")) || v.py_eq(&Val::Bool(false))
}

fn values_equal(a: &Val, b: &Val) -> bool {
    a.py_eq(b) || (falsy_like(a) && falsy_like(b))
}

/// A way to achieve a constraint: a behavior and what must hold first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Achiever {
    /// The behavior that sets the state.
    pub behavior: BehaviorRef,
    /// What must hold before it runs.
    pub preconditions: Vec<Constraint>,
}

impl fmt::Display for Achiever {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let preconds: Vec<String> = self.preconditions.iter().map(ToString::to_string).collect();
        write!(f, "{} requires [{}]", self.behavior, preconds.join(", "))
    }
}

/// A node of a [`ConstraintTree`]: a constraint, and the ways to achieve it.
#[derive(Clone, Debug)]
pub struct ConstraintNode {
    /// The constraint that must be satisfied.
    pub constraint: Constraint,
    /// The alternative ways to achieve it.
    pub achievers: Vec<Achiever>,
    /// Satisfied in the initial state.
    pub is_initial: bool,
    /// Cannot be changed (and is not satisfied initially).
    pub is_constant: bool,
    children: IndexMap<Constraint, NodeId>,
}

impl ConstraintNode {
    /// The preconditions of its achievers that the node links to, in the order
    /// they were first linked: the constraint of each child (a child may be
    /// shared with other nodes, or the node itself).
    pub fn children(&self) -> impl Iterator<Item = &Constraint> {
        self.children.keys()
    }
}

/// A node's index in its [`ConstraintTree`].
pub type NodeId = usize;

/// A tree (a DAG: equal constraints are one node) of constraints rooted at a
/// terminal condition.
#[derive(Clone, Debug)]
pub struct ConstraintTree {
    nodes: Vec<ConstraintNode>,
    root: NodeId,
    all_nodes: IndexMap<Constraint, NodeId>,
}

impl ConstraintTree {
    fn new(constraint: Constraint) -> Self {
        let mut all_nodes = IndexMap::new();
        all_nodes.insert(constraint.clone(), 0);
        Self {
            nodes: vec![ConstraintNode {
                constraint,
                achievers: Vec::new(),
                is_initial: false,
                is_constant: false,
                children: IndexMap::new(),
            }],
            root: 0,
            all_nodes,
        }
    }

    /// The root node: the terminal condition.
    #[must_use]
    pub fn root(&self) -> &ConstraintNode {
        &self.nodes[self.root]
    }

    /// The node for `constraint`, if the tree has one.
    #[must_use]
    pub fn get(&self, constraint: &Constraint) -> Option<&ConstraintNode> {
        self.all_nodes.get(constraint).map(|&id| &self.nodes[id])
    }

    /// The node an achiever's `precondition` leads to from `node`: its child
    /// for it, or failing that the tree's node for it.
    #[must_use]
    pub fn child_of(
        &self,
        node: &ConstraintNode,
        precondition: &Constraint,
    ) -> Option<&ConstraintNode> {
        node.children
            .get(precondition)
            .map(|&id| &self.nodes[id])
            .or_else(|| self.get(precondition))
    }

    /// Every constraint in the tree, in the order the nodes were created.
    pub fn constraints(&self) -> impl Iterator<Item = &Constraint> {
        self.all_nodes.keys()
    }

    /// Every node with its constraint, in the order the nodes were created.
    pub fn nodes(&self) -> impl Iterator<Item = (&Constraint, &ConstraintNode)> {
        self.all_nodes.iter().map(|(c, &id)| (c, &self.nodes[id]))
    }

    /// The state every constraint in the tree mentions.
    #[must_use]
    pub fn get_all_state_refs(&self) -> IndexSet<StateRef> {
        self.constraints().map(|c| c.state.clone()).collect()
    }

    /// The leaf constraints not satisfied by `state`: the subgoals to work
    /// toward now.
    #[must_use]
    pub fn get_unsatisfied_leaves(&self, state: &StateValues) -> Vec<Constraint> {
        let mut unsatisfied = Vec::new();
        let mut visited = HashSet::new();
        self.collect_unsatisfied(self.root, state, &mut unsatisfied, &mut visited);
        unsatisfied
    }

    fn collect_unsatisfied(
        &self,
        id: NodeId,
        state: &StateValues,
        result: &mut Vec<Constraint>,
        visited: &mut HashSet<Constraint>,
    ) {
        let node = &self.nodes[id];
        if !visited.insert(node.constraint.clone()) {
            return;
        }
        if node
            .constraint
            .is_satisfied(&current(state, &node.constraint))
        {
            return;
        }
        if node.is_initial || node.is_constant || node.achievers.is_empty() {
            result.push(node.constraint.clone());
            return;
        }
        for &child in node.children.values() {
            self.collect_unsatisfied(child, state, result, visited);
        }
    }

    /// Whether the tree can still be satisfied from `state`: false if a
    /// required constraint can never hold (a constant that does not match).
    /// A cycle is assumed satisfiable.
    #[must_use]
    pub fn is_satisfiable(&self, state: &StateValues) -> bool {
        let mut visited = HashSet::new();
        self.check_satisfiable(self.root, state, &mut visited)
    }

    fn check_satisfiable(
        &self,
        id: NodeId,
        state: &StateValues,
        visited: &mut HashSet<Constraint>,
    ) -> bool {
        let node = &self.nodes[id];
        if !visited.insert(node.constraint.clone()) {
            return true;
        }
        let satisfied_now = node
            .constraint
            .is_satisfied(&current(state, &node.constraint));
        if satisfied_now {
            return true;
        }
        if node.is_constant {
            return false;
        }
        if node.achievers.is_empty() {
            return satisfied_now;
        }
        // At least one achiever whose preconditions are all satisfiable.
        node.achievers.iter().any(|achiever| {
            achiever.preconditions.iter().all(|precond| {
                node.children
                    .get(precond)
                    .is_none_or(|&child| self.check_satisfiable(child, state, visited))
            })
        })
    }
}

fn current(state: &StateValues, constraint: &Constraint) -> Val {
    state
        .get(&constraint.state.to_string())
        .cloned()
        .unwrap_or(Val::Nil)
}

/// The abstract predicate a constraint's state stands for: a location compared
/// with `@player` becomes [`StateRef::Held`] (one boolean instead of one value
/// per room). The player's own location is never abstracted: navigation needs
/// the room.
#[must_use]
pub fn abstract_constraint_ref(constraint: &Constraint) -> StateRef {
    if let StateRef::Location { object } = &constraint.state
        && object != "@player"
        && matches!(constraint.op, Op::Eq | Op::Ne)
        && constraint.value == Val::str("@player")
    {
        return StateRef::held(object);
    }
    constraint.state.clone()
}

/// The state mentioned by `trees`, optionally abstracting held objects (see
/// [`abstract_constraint_ref`]): what exploration must track to detect progress
/// toward them.
#[must_use]
pub fn collect_constraint_refs(
    trees: &[ConstraintTree],
    abstract_held: bool,
) -> IndexSet<StateRef> {
    trees
        .iter()
        .flat_map(ConstraintTree::constraints)
        .map(|c| {
            if abstract_held {
                abstract_constraint_ref(c)
            } else {
                c.state.clone()
            }
        })
        .collect()
}

/// The state that navigation barriers (`:via` doors' `:through` behaviors)
/// read, which `runtime:go` reads in the effect analysis. Constraint
/// propagation does not find these: nothing "achieves" a barrier's condition.
#[must_use]
pub fn collect_navigation_refs(effects: &EffectAnalysis) -> IndexSet<StateRef> {
    let go = EngineAction::Go.behavior();
    effects
        .reads
        .iter()
        .filter(|(_, behaviors)| behaviors.contains(&go))
        .map(|(state, _)| state.clone())
        .collect()
}

// --- the analyzer -----------------------------------------------------------

/// A condition and whether it is negated: `(cond, true)` means `(not cond)`.
type Cond<'w> = (&'w Expr, bool);

/// What a call in a body does for effect-path analysis.
enum Written {
    /// Not an effect the path analysis follows; the call is walked as an
    /// ordinary form.
    NotTracked,
    /// An effect, on this state if it resolves to one.
    Effect(Option<StateRef>),
}

/// Builds constraint trees by backward propagation from terminal conditions.
pub struct BackwardAnalyzer<'w> {
    world: &'w GrueWorld,
    effects: &'w EffectAnalysis,
    initial_state: StateValues,
    /// What `?self` resolves to, while a behavior's body is analyzed.
    current_self: Option<String>,
}

impl<'w> BackwardAnalyzer<'w> {
    /// An analyzer over `world` and its effect analysis.
    #[must_use]
    pub fn new(world: &'w GrueWorld, effects: &'w EffectAnalysis) -> Self {
        let mut initial_state = StateValues::new();
        for (name, obj) in &world.objects {
            let location = obj.location.as_deref().map_or(Val::Nil, Val::str);
            initial_state.insert(StateRef::location(name).to_string(), location);
            for (prop, value) in &obj.properties {
                initial_state.insert(
                    StateRef::property(name, prop).to_string(),
                    property_value(value, world),
                );
            }
        }
        for (name, room) in &world.rooms {
            for (prop, value) in &room.properties {
                initial_state.insert(
                    StateRef::property(name, prop).to_string(),
                    property_value(value, world),
                );
            }
        }
        Self {
            world,
            effects,
            initial_state,
            current_self: None,
        }
    }

    /// The initial value of every property and location, keyed by `str(ref)`.
    #[must_use]
    pub fn initial_state(&self) -> &StateValues {
        &self.initial_state
    }

    /// The constraint tree rooted at `constraint`, expanded `max_depth` deep.
    pub fn build_tree(&mut self, constraint: Constraint, max_depth: usize) -> ConstraintTree {
        let mut tree = ConstraintTree::new(constraint);
        self.expand_node(&mut tree, 0, 0, max_depth);
        tree
    }

    fn expand_node(
        &mut self,
        tree: &mut ConstraintTree,
        id: NodeId,
        depth: usize,
        max_depth: usize,
    ) {
        if depth >= max_depth {
            return;
        }
        let constraint = tree.nodes[id].constraint.clone();
        let state = &constraint.state;

        let initial = self
            .initial_state
            .get(&state.to_string())
            .cloned()
            .unwrap_or(Val::Nil);
        if constraint.is_satisfied(&initial) {
            tree.nodes[id].is_initial = true;
            return;
        }
        if self.effects.constants.contains(state) {
            tree.nodes[id].is_constant = true;
            return;
        }
        let effects = self.effects;
        let Some(all_modifiers) = effects.modifies.get(state).filter(|m| !m.is_empty()) else {
            // Nothing can modify it: a constant.
            tree.nodes[id].is_constant = true;
            return;
        };
        let modifiers = self.filter_modifiers_by_target(state, &constraint, all_modifiers);
        if modifiers.is_empty() {
            // No behavior sets this value: unachievable.
            tree.nodes[id].is_constant = true;
            return;
        }

        for behavior in modifiers {
            let paths = self.extract_preconditions(&behavior, Some(state));
            if paths.is_empty() {
                tree.nodes[id].achievers.push(Achiever {
                    behavior,
                    preconditions: Vec::new(),
                });
                continue;
            }
            for path in paths {
                // A precondition equal to the goal is circular (`runtime:drop`
                // needs the object held to leave it in a room, but we may be
                // asking for it held): drop it, and with it an achiever left
                // with nothing but it.
                let filtered: Vec<Constraint> =
                    path.iter().filter(|p| **p != constraint).cloned().collect();
                if path.is_empty() || !filtered.is_empty() {
                    tree.nodes[id].achievers.push(Achiever {
                        behavior: behavior.clone(),
                        preconditions: filtered,
                    });
                }
                // Expand every precondition (the unfiltered path, even for a
                // skipped achiever, as Python does), sharing a node when the
                // constraint is already known.
                for precond in path {
                    if let Some(&existing) = tree.all_nodes.get(&precond) {
                        tree.nodes[id].children.insert(precond, existing);
                    } else {
                        let child = tree.nodes.len();
                        tree.nodes.push(ConstraintNode {
                            constraint: precond.clone(),
                            achievers: Vec::new(),
                            is_initial: false,
                            is_constant: false,
                            children: IndexMap::new(),
                        });
                        tree.all_nodes.insert(precond.clone(), child);
                        tree.nodes[id].children.insert(precond, child);
                        self.expand_node(tree, child, depth + 1, max_depth);
                    }
                }
            }
        }
    }

    /// The modifiers of `state` that can set the constraint's value, in the
    /// order of `modifiers`.
    ///
    /// For `=` a behavior whose target is unknown is skipped (the goal needs a
    /// behavior that demonstrably sets the value); for the other operators it is
    /// kept, conservatively. A queue state wanted `true` is set by any `queue`,
    /// whatever its countdown.
    fn filter_modifiers_by_target(
        &self,
        state: &StateRef,
        constraint: &Constraint,
        modifiers: &IndexSet<BehaviorRef>,
    ) -> Vec<BehaviorRef> {
        let Some(targets) = self.effects.modifies_to.get(state) else {
            return modifiers.iter().cloned().collect();
        };
        let is_equality = constraint.op == Op::Eq;
        let is_queue_to_true =
            matches!(state, StateRef::Queue { .. }) && constraint.value == Val::Bool(true);
        modifiers
            .iter()
            .filter(|behavior| {
                let Some(values) = targets.get(*behavior) else {
                    // No information: include conservatively.
                    return true;
                };
                if values.has_unknown() {
                    return is_queue_to_true || !is_equality;
                }
                values.iter().any(|v| values_match(v, &constraint.value))
            })
            .cloned()
            .collect()
    }

    /// The preconditions of `behavior`: alternative paths (an OR of ANDs), each a
    /// list of constraints that must hold together. `target` is the state being
    /// achieved, which narrows the effect paths to ones that write it.
    ///
    /// Engine actions have fixed preconditions ([`Self::engine_preconditions`])
    /// and an event's is that it is queued; anything else comes from the body:
    ///
    /// 1. the negation of the conditions that lead to `(blocked ...)`, which
    ///    apply to every path, plus that the player can see the object;
    /// 2. the conditions on each path to an effect on `target`, each an
    ///    alternative.
    fn extract_preconditions(
        &mut self,
        behavior: &BehaviorRef,
        target: Option<&StateRef>,
    ) -> Vec<Vec<Constraint>> {
        if behavior.object == "runtime"
            && let Some(action) = EngineAction::from_name(&behavior.verb)
        {
            return self.engine_preconditions(action, target);
        }
        // An event fires only while queued.
        if let Some(event) = behavior.object.strip_prefix("event:") {
            return vec![vec![Constraint::new(
                StateRef::queue(event),
                Op::Eq,
                Val::Bool(true),
            )]];
        }
        let object = &behavior.object;
        if object.starts_with('@') {
            self.current_self = Some(object.clone());
        }
        let result = self.body_preconditions(behavior, target);
        self.current_self = None;
        result
    }

    fn body_preconditions(
        &mut self,
        behavior: &BehaviorRef,
        target: Option<&StateRef>,
    ) -> Vec<Vec<Constraint>> {
        let Some(body) = self.behavior_body(behavior) else {
            return Vec::new();
        };
        let object = behavior.object.as_str();

        let mut blocking: Vec<Constraint> = Vec::new();
        for (condition, was_negated) in self.extract_blocking_conditions(body) {
            blocking.extend(self.condition_to_constraint(condition, was_negated));
        }
        // The player must be able to see the object to act on it.
        if object.starts_with('@')
            && let Some(visible) = self.visibility_constraint(object)
        {
            let key = visible.to_string();
            if !blocking.iter().any(|c| c.to_string() == key) {
                blocking.push(visible);
            }
        }

        let effect_paths = self.extract_success_conditions(body, target);
        if !effect_paths.is_empty() {
            // Each effect path is an alternative, with the blocking
            // preconditions added to all, de-duplicated by text.
            effect_paths
                .into_iter()
                .map(|path| {
                    let mut seen = HashSet::new();
                    blocking
                        .iter()
                        .cloned()
                        .chain(path)
                        .filter(|c| seen.insert(c.to_string()))
                        .collect()
                })
                .collect()
        } else if !blocking.is_empty() {
            vec![blocking]
        } else {
            Vec::new()
        }
    }

    /// The preconditions of the engine's own `action` on `target`. Every
    /// [`EngineAction`] is matched; there is no `_` arm.
    fn engine_preconditions(
        &self,
        action: EngineAction,
        target: Option<&StateRef>,
    ) -> Vec<Vec<Constraint>> {
        let location_target = match target {
            Some(StateRef::Location { object }) => Some(object.as_str()),
            _ => None,
        };
        match action {
            // Movement is gated by every door's `:through` behavior.
            EngineAction::Go => {
                let preconds = self.go_preconditions();
                if preconds.is_empty() {
                    Vec::new()
                } else {
                    vec![preconds]
                }
            }
            // The object must be takeable, and the player where it starts.
            EngineAction::Take => {
                let Some(object) = location_target else {
                    return Vec::new();
                };
                let mut preconds = vec![Constraint::new(
                    StateRef::property(object, "takeable"),
                    Op::Eq,
                    Val::Bool(true),
                )];
                if let Some(obj) = self.world.objects.get(object)
                    && obj.location.as_deref().is_some_and(|l| !l.is_empty())
                    && let Some(room) = self.object_room(object)
                    && self.world.rooms.contains_key(&room)
                {
                    preconds.push(Constraint::new(
                        StateRef::location("@player"),
                        Op::Eq,
                        Val::Str(room),
                    ));
                }
                vec![preconds]
            }
            // Dropping and putting both need the object held first; which
            // destination, and whether a container is open, is not modeled.
            EngineAction::Drop | EngineAction::Put => location_target
                .map(|object| {
                    vec![vec![Constraint::new(
                        StateRef::location(object),
                        Op::Eq,
                        Val::str("@player"),
                    )]]
                })
                .unwrap_or_default(),
        }
    }

    /// The preconditions of moving, from every `:through` behavior of the doors
    /// named by exits' `:via`, in the order the rooms name them.
    fn go_preconditions(&self) -> Vec<Constraint> {
        let mut doors: IndexSet<&str> = IndexSet::new();
        for room in self.world.rooms.values() {
            for exit in &room.exits {
                if let Some(via) = exit.via.as_deref().filter(|v| !v.is_empty()) {
                    doors.insert(via);
                }
            }
        }
        let mut preconditions = Vec::new();
        for door in doors {
            let Some(door) = self.world.objects.get(door) else {
                continue;
            };
            for b in door.behaviors.iter().filter(|b| b.verb == "through") {
                for (condition, was_negated) in self.extract_blocking_conditions(&b.body) {
                    preconditions.extend(self.condition_to_constraint(condition, was_negated));
                }
            }
        }
        preconditions
    }

    /// The body of `behavior`: an event's `:on-turn`, or the first behavior with
    /// its verb on its room or object.
    fn behavior_body(&self, behavior: &BehaviorRef) -> Option<&'w Expr> {
        let world = self.world;
        if let Some(event) = behavior.object.strip_prefix("event:") {
            return world.events.get(event).map(|e| &e.body);
        }
        let behaviors = if let Some(room) = world.rooms.get(&behavior.object) {
            &room.behaviors
        } else {
            &world.objects.get(&behavior.object)?.behaviors
        };
        behaviors
            .iter()
            .find(|b| b.verb == behavior.verb)
            .map(|b| &b.body)
    }

    // --- walking bodies ------------------------------------------------------

    fn extract_blocking_conditions(&self, body: &'w Expr) -> Vec<Cond<'w>> {
        let mut results = Vec::new();
        self.walk_for_blockers(body, &mut results, &[], &mut HashSet::new());
        results
    }

    /// The conditions on paths to a `(blocked ...)`: for each, the stack of
    /// conditions in force at that point.
    fn walk_for_blockers(
        &self,
        expr: &'w Expr,
        results: &mut Vec<Cond<'w>>,
        stack: &[Cond<'w>],
        inlining: &mut HashSet<&'w str>,
    ) {
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || {
            self.walk_for_blockers_inner(expr, results, stack, inlining);
        });
    }

    fn walk_for_blockers_inner(
        &self,
        expr: &'w Expr,
        results: &mut Vec<Cond<'w>>,
        stack: &[Cond<'w>],
        inlining: &mut HashSet<&'w str>,
    ) {
        if let ExprKind::Map(pairs) = &expr.kind {
            for (k, v) in pairs {
                self.walk_for_blockers(k, results, stack, inlining);
                self.walk_for_blockers(v, results, stack, inlining);
            }
            return;
        }
        let ExprKind::List(items) = &expr.kind else {
            return;
        };
        let Some(head) = items.first() else {
            return;
        };
        let Some(name) = self.symbol(head) else {
            // A keyword-as-function or other head: walk the children.
            for item in items {
                self.walk_for_blockers(item, results, stack, inlining);
            }
            return;
        };

        match name {
            // Every condition in force must be false for success.
            "blocked" => {
                results.extend_from_slice(stack);
                return;
            }
            "cond" => {
                for clause in &items[1..] {
                    let ExprKind::List(parts) = &clause.kind else {
                        continue;
                    };
                    if parts.len() < 2 {
                        continue;
                    }
                    let test = &parts[0];
                    if self.is_else_clause(test) {
                        for b in &parts[1..] {
                            self.walk_for_blockers(b, results, stack, inlining);
                        }
                    } else {
                        let (inner, negated) = self.split_negation(test);
                        let mut new_stack = stack.to_vec();
                        new_stack.extend(self.decompose(inner, negated));
                        for b in &parts[1..] {
                            self.walk_for_blockers(b, results, &new_stack, inlining);
                        }
                    }
                }
                return;
            }
            "if" if items.len() >= 3 => {
                let (inner, negated) = self.split_negation(&items[1]);
                let mut then_stack = stack.to_vec();
                then_stack.push((inner, negated));
                self.walk_for_blockers(&items[2], results, &then_stack, inlining);
                if let Some(else_branch) = items.get(3).filter(|e| expr_truthy(e)) {
                    let mut else_stack = stack.to_vec();
                    else_stack.push((inner, !negated));
                    self.walk_for_blockers(else_branch, results, &else_stack, inlining);
                }
                return;
            }
            _ => {}
        }
        if let Some((key, function)) = self.world.functions.get_key_value(name) {
            if inlining.insert(key.as_str()) {
                self.walk_for_blockers(&function.body, results, stack, inlining);
                inlining.remove(key.as_str());
            }
            return;
        }
        for item in items {
            self.walk_for_blockers(item, results, stack, inlining);
        }
    }

    /// The conditions on paths to an effect on `target` (any effect when
    /// `None`), as alternative lists of constraints.
    fn extract_success_conditions(
        &self,
        body: &'w Expr,
        target: Option<&StateRef>,
    ) -> Vec<Vec<Constraint>> {
        let mut paths = Vec::new();
        self.walk_for_effects(body, &[], &mut paths, target, &mut HashSet::new());
        let mut result = Vec::new();
        for path in paths {
            // On a success path each condition must hold as written.
            let constraints: Vec<Constraint> = path
                .into_iter()
                .filter_map(|(condition, negated)| {
                    self.condition_to_constraint(condition, !negated)
                })
                .collect();
            if constraints.is_empty() {
                continue;
            }
            let filtered = Self::filter_contradictory(constraints, target);
            if !filtered.is_empty() {
                result.push(filtered);
            }
        }
        result
    }

    /// With a target, puts non-location constraints before location ones, and
    /// when the target is itself a location drops `object != X` for the target's
    /// own object: the usual artifact of De Morgan on
    /// `(and (= (loc obj) X) (not (:prop obj)))`, where the property is what
    /// must change.
    fn filter_contradictory(
        constraints: Vec<Constraint>,
        target: Option<&StateRef>,
    ) -> Vec<Constraint> {
        let Some(target) = target else {
            return constraints;
        };
        if constraints.len() <= 1 {
            return constraints;
        }
        let (mut locations, others): (Vec<_>, Vec<_>) = constraints
            .into_iter()
            .partition(|c| matches!(c.state, StateRef::Location { .. }));
        if let StateRef::Location {
            object: target_object,
        } = target
            && !others.is_empty()
            && !locations.is_empty()
        {
            locations.retain(|c| {
                !(c.op == Op::Ne
                    && matches!(&c.state, StateRef::Location { object } if object == target_object))
            });
        }
        others.into_iter().chain(locations).collect()
    }

    /// Whether the call `(name items...)` is an effect the path analysis
    /// follows, and on what state.
    ///
    /// Only `set`, `move`, `queue` and `dequeue` are tracked; the other mutation
    /// kinds are listed so that a new head must be classified here. Every
    /// [`MutationKind`] is matched; there is no `_` arm.
    fn written(&self, kind: MutationKind, items: &[Expr]) -> Written {
        match kind {
            MutationKind::Set => {
                if items.len() < 4 {
                    return Written::NotTracked;
                }
                let state = match (self.resolve_object(&items[1]), &items[2].kind) {
                    (Some(object), ExprKind::Keyword(prop)) => {
                        Some(StateRef::property(&object, self.world.names.resolve(*prop)))
                    }
                    _ => None,
                };
                Written::Effect(state)
            }
            MutationKind::Move => {
                if items.len() < 3 {
                    return Written::NotTracked;
                }
                Written::Effect(
                    self.resolve_object(&items[1])
                        .map(|object| StateRef::location(&object)),
                )
            }
            MutationKind::Queue | MutationKind::Dequeue => {
                if items.len() < 2 {
                    return Written::NotTracked;
                }
                let event = py_str(&items[1], &self.world.names);
                let event = event.strip_prefix('@').unwrap_or(&event);
                Written::Effect(Some(StateRef::queue(event)))
            }
            // Effects the path analysis does not follow (as in Python): their
            // calls are walked like any other form.
            MutationKind::Take
            | MutationKind::SetIn
            | MutationKind::Inc
            | MutationKind::Dec
            | MutationKind::Expose => Written::NotTracked,
        }
    }

    /// Walks `expr` with the conditions in force, recording the stack at every
    /// effect on `target`.
    fn walk_for_effects(
        &self,
        expr: &'w Expr,
        stack: &[Cond<'w>],
        paths: &mut Vec<Vec<Cond<'w>>>,
        target: Option<&StateRef>,
        inlining: &mut HashSet<&'w str>,
    ) {
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || {
            self.walk_for_effects_inner(expr, stack, paths, target, inlining);
        });
    }

    fn walk_for_effects_inner(
        &self,
        expr: &'w Expr,
        stack: &[Cond<'w>],
        paths: &mut Vec<Vec<Cond<'w>>>,
        target: Option<&StateRef>,
        inlining: &mut HashSet<&'w str>,
    ) {
        if let ExprKind::Map(pairs) = &expr.kind {
            for (k, v) in pairs {
                self.walk_for_effects(k, stack, paths, target, inlining);
                self.walk_for_effects(v, stack, paths, target, inlining);
            }
            return;
        }
        let ExprKind::List(items) = &expr.kind else {
            return;
        };
        let Some(head) = items.first() else {
            return;
        };
        let Some(name) = self.symbol(head) else {
            for item in items {
                self.walk_for_effects(item, stack, paths, target, inlining);
            }
            return;
        };

        if let Some(kind) = MutationKind::from_name(name)
            && let Written::Effect(state) = self.written(kind, items)
        {
            if let Some(state) = state
                && target.is_none_or(|t| *t == state)
            {
                paths.push(stack.to_vec());
            }
            return;
        }

        match name {
            // (when test body...) is (if test (do body...)).
            "when" if items.len() >= 3 => {
                let (inner, negated) = self.split_negation(&items[1]);
                let mut then_stack = stack.to_vec();
                then_stack.extend(self.decompose(inner, negated));
                for b in &items[2..] {
                    self.walk_for_effects(b, &then_stack, paths, target, inlining);
                }
                return;
            }
            // (cond (test result...) ...): to reach a clause every earlier test
            // must have been false and its own true.
            "cond" => {
                let mut skip: Vec<Cond<'w>> = Vec::new();
                for clause in &items[1..] {
                    let ExprKind::List(parts) = &clause.kind else {
                        continue;
                    };
                    if parts.len() < 2 {
                        continue;
                    }
                    let test = &parts[0];
                    let mut new_stack = stack.to_vec();
                    new_stack.extend(skip.iter().copied());
                    if self.is_else_clause(test) {
                        for b in &parts[1..] {
                            self.walk_for_effects(b, &new_stack, paths, target, inlining);
                        }
                    } else {
                        let (inner, negated) = self.split_negation(test);
                        new_stack.extend(self.decompose(inner, negated));
                        for b in &parts[1..] {
                            self.walk_for_effects(b, &new_stack, paths, target, inlining);
                        }
                        // To skip this clause its test must be false.
                        skip.extend(self.decompose(inner, !negated));
                    }
                }
                return;
            }
            "if" if items.len() >= 3 => {
                let (inner, negated) = self.split_negation(&items[1]);
                let decomposed = self.decompose(inner, negated);
                let mut then_stack = stack.to_vec();
                then_stack.extend(decomposed.iter().copied());
                self.walk_for_effects(&items[2], &then_stack, paths, target, inlining);
                if let Some(else_branch) = items.get(3).filter(|e| expr_truthy(e)) {
                    let mut else_stack = stack.to_vec();
                    else_stack.extend(decomposed.iter().map(|&(c, n)| (c, !n)));
                    self.walk_for_effects(else_branch, &else_stack, paths, target, inlining);
                }
                return;
            }
            _ => {}
        }
        if let Some((key, function)) = self.world.functions.get_key_value(name) {
            if inlining.insert(key.as_str()) {
                self.walk_for_effects(&function.body, stack, paths, target, inlining);
                inlining.remove(key.as_str());
            }
            return;
        }
        for item in items {
            self.walk_for_effects(item, stack, paths, target, inlining);
        }
    }

    // --- conditions ----------------------------------------------------------

    fn symbol(&self, expr: &Expr) -> Option<&'w str> {
        match expr.kind {
            ExprKind::Symbol(n) => Some(self.world.names.resolve(n)),
            _ => None,
        }
    }

    /// A `cond` clause test that is the literal `true`.
    fn is_else_clause(&self, test: &Expr) -> bool {
        matches!(test.kind, ExprKind::Bool(true)) || self.symbol(test) == Some("true")
    }

    fn is_negated(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::List(items)
            if items.first().and_then(|h| self.symbol(h)) == Some("not"))
    }

    /// `(not X)` as `(X, true)`, anything else as `(expr, false)`. (A bare
    /// `(not)` is its own operand.)
    fn split_negation(&self, expr: &'w Expr) -> Cond<'w> {
        if self.is_negated(expr) {
            if let ExprKind::List(items) = &expr.kind
                && items.len() >= 2
            {
                return (&items[1], true);
            }
            return (expr, true);
        }
        (expr, false)
    }

    /// `test` as atomic parts: `(and A B ...)` splits into its parts, each with
    /// its own negation combined with `negated`; anything else is one part.
    ///
    /// A negated `and` returns every part negated, "all must be false" where
    /// De Morgan says "at least one": conservative, it over-constrains.
    fn decompose(&self, test: &'w Expr, negated: bool) -> Vec<Cond<'w>> {
        if let ExprKind::List(items) = &test.kind
            && items.first().and_then(|h| self.symbol(h)) == Some("and")
        {
            let mut parts = Vec::new();
            for part in &items[1..] {
                let (inner, part_negated) = self.split_negation(part);
                parts.extend(self.decompose(inner, negated != part_negated));
            }
            return parts;
        }
        vec![(test, negated)]
    }

    /// `@object` as written, or `?self` as the entity whose behavior this is.
    fn resolve_object(&self, expr: &Expr) -> Option<String> {
        let name = self.symbol(expr)?;
        if name.starts_with('@') {
            return Some(name.to_owned());
        }
        if name == "?self" {
            return self.current_self.clone().filter(|s| !s.is_empty());
        }
        None
    }

    /// The constraint a condition stands for, if it is one the analysis
    /// understands: a property test, `held?`, `queued?`, `(= ... ...)` against
    /// a location or a required argument, or `not` of those.
    /// `must_be_true` says whether it must hold or fail.
    fn condition_to_constraint(&self, condition: &Expr, must_be_true: bool) -> Option<Constraint> {
        let ExprKind::List(items) = &condition.kind else {
            return None;
        };
        let head = items.first()?;

        // (:prop @obj): the property must be truthy, or falsy.
        if let ExprKind::Keyword(prop) = head.kind
            && items.len() >= 2
            && let Some(object) = self.resolve_object(&items[1])
        {
            return Some(Constraint::new(
                StateRef::property(&object, self.world.names.resolve(prop)),
                Op::Eq,
                Val::Bool(must_be_true),
            ));
        }
        let name = self.symbol(head)?;

        // (held? @obj): the player holds it, or not.
        if name == "held?"
            && items.len() >= 2
            && let Some(object) = self.resolve_object(&items[1])
        {
            let op = if must_be_true { Op::Eq } else { Op::Ne };
            return Some(Constraint::new(
                StateRef::location(&object),
                op,
                Val::str("@player"),
            ));
        }
        // (queued? event): the event is in the queue, or not.
        if name == "queued?" && items.len() >= 2 {
            let event = py_str(&items[1], &self.world.names);
            let event = event.strip_prefix('@').unwrap_or(&event);
            return Some(Constraint::new(
                StateRef::queue(event),
                Op::Eq,
                Val::Bool(must_be_true),
            ));
        }
        if name == "=" && items.len() == 3 {
            let (left, right) = (&items[1], &items[2]);
            let is_var = |e: &Expr| self.symbol(e).is_some_and(|n| n.starts_with('?'));
            // (= ?param @object) or (= @object ?param): the object must be
            // the argument, which for a takeable object means held. For scenery
            // the comparison only validates the argument, so it is skipped.
            for (var, other) in [(left, right), (right, left)] {
                if is_var(var)
                    && must_be_true
                    && let Some(object) = self.resolve_object(other)
                    && self.world.objects.get(&object).is_some_and(|o| {
                        property_truthy(&o.properties, "takeable", &self.world.names)
                    })
                {
                    return Some(Constraint::new(
                        StateRef::location(&object),
                        Op::Eq,
                        Val::str("@player"),
                    ));
                }
            }
            // (= (loc @obj) X): a location comparison.
            if let ExprKind::List(loc) = &left.kind
                && loc.len() >= 2
                && self.symbol(&loc[0]) == Some("loc")
                && let Some(object) = self.resolve_object(&loc[1])
            {
                let value = self
                    .resolve_object(right)
                    .or_else(|| self.symbol(right).map(str::to_owned));
                if let Some(value) = value {
                    let op = if must_be_true { Op::Eq } else { Op::Ne };
                    return Some(Constraint::new(
                        StateRef::location(&object),
                        op,
                        Val::Str(value),
                    ));
                }
            }
        }
        // (not X): the same with the sense flipped.
        if name == "not" && items.len() >= 2 {
            return self.condition_to_constraint(&items[1], !must_be_true);
        }
        None
    }

    // --- the static world ----------------------------------------------------

    /// The room an object is in, following containers.
    fn object_room(&self, object: &str) -> Option<String> {
        let mut loc = self.world.objects.get(object)?.location.clone();
        let mut visited = HashSet::new();
        while let Some(l) = loc.filter(|l| !l.is_empty() && !visited.contains(l)) {
            visited.insert(l.clone());
            if self.world.rooms.contains_key(&l) {
                return Some(l);
            }
            loc = self.world.objects.get(&l)?.location.clone();
        }
        None
    }

    /// The rooms where the player can see `object` from: those listing it as
    /// `:visible` scenery, and the room its location chain leads to. Empty if
    /// it is held (visible everywhere) or has no static location.
    fn visibility_rooms(&self, object: &str) -> BTreeSet<String> {
        let mut rooms = BTreeSet::new();
        for (name, room) in &self.world.rooms {
            if room.visible.iter().any(|v| v == object) {
                rooms.insert(name.clone());
            }
        }
        let start = self
            .world
            .objects
            .get(object)
            .and_then(|o| o.location.clone());
        let mut visited = HashSet::new();
        let mut loc = start.filter(|l| !l.is_empty());
        while let Some(l) = loc.filter(|l| !l.is_empty() && !visited.contains(l)) {
            visited.insert(l.clone());
            if self.world.rooms.contains_key(&l) {
                rooms.insert(l);
                break;
            }
            if l == "@player" {
                // Held: visible everywhere, so no constraint. (This also
                // discards rooms found through `:visible`, as in Python.)
                return BTreeSet::new();
            }
            loc = self.world.objects.get(&l).and_then(|o| o.location.clone());
        }
        rooms
    }

    /// "The player is in a room where `object` is visible": the alphabetically
    /// first such room. `None` if it is held or only revealed dynamically.
    fn visibility_constraint(&self, object: &str) -> Option<Constraint> {
        let room = self.visibility_rooms(object).into_iter().next()?;
        Some(Constraint::new(
            StateRef::location("@player"),
            Op::Eq,
            Val::Str(room),
        ))
    }
}

/// Whether the value a behavior sets (`actual`) is the one wanted: equal, or
/// both nil (the analysis records `nil` as `None`, a constraint may say `nil`).
fn values_match(actual: &Val, expected: &Val) -> bool {
    let nil = |v: &Val| v.py_eq(&Val::Nil) || v.py_eq(&Val::str("nil"));
    actual.py_eq(expected) || (nil(actual) && nil(expected))
}

/// An initial property value as Python's loader holds it: `nil` is `None`, an
/// entity or string a `str`, a number or boolean itself; any other (a list, map,
/// keyword, symbol) equals nothing a constraint can name.
fn property_value(expr: &Expr, world: &GrueWorld) -> Val {
    match &expr.kind {
        ExprKind::Bool(b) => Val::Bool(*b),
        ExprKind::Int(n) => Val::Int(*n),
        ExprKind::Str(s) => Val::Str(s.clone()),
        ExprKind::Symbol(n) => {
            let name = world.names.resolve(*n);
            if name.starts_with('@') {
                Val::str(name)
            } else if name.eq_ignore_ascii_case("nil") {
                Val::Nil
            } else {
                Val::Other
            }
        }
        ExprKind::Keyword(_) | ExprKind::List(_) | ExprKind::Map(_) => Val::Other,
    }
}

// --- terminal conditions ----------------------------------------------------

/// The constraint trees of the victory condition: one per constraint found in
/// `(victory :when ...)`, each expanded to the default depth of 10.
#[must_use]
pub fn build_victory_constraints(
    world: &GrueWorld,
    effects: &EffectAnalysis,
) -> Vec<ConstraintTree> {
    let Some(victory) = &world.victory else {
        return Vec::new();
    };
    let mut analyzer = BackwardAnalyzer::new(world, effects);
    extract_constraints(&victory.when, world)
        .into_iter()
        .map(|c| analyzer.build_tree(c, DEFAULT_MAX_DEPTH))
        .collect()
}

/// The constraint trees of every defeat condition.
#[must_use]
pub fn build_defeat_constraints(
    world: &GrueWorld,
    effects: &EffectAnalysis,
) -> Vec<ConstraintTree> {
    let mut analyzer = BackwardAnalyzer::new(world, effects);
    let mut trees = Vec::new();
    for defeat in world.defeat.values() {
        for constraint in extract_constraints(&defeat.when, world) {
            trees.push(analyzer.build_tree(constraint, DEFAULT_MAX_DEPTH));
        }
    }
    trees
}

/// How deep a tree built for a victory or defeat condition is expanded.
pub const DEFAULT_MAX_DEPTH: usize = 10;

/// The constraints a condition spells out: `(:flag @obj)`, comparisons of
/// `(loc @obj)` or `(:prop @obj)` with a value, `(held? @obj)`, all inside
/// `(and ...)`.
#[must_use]
pub fn extract_constraints(expr: &Expr, world: &GrueWorld) -> Vec<Constraint> {
    let mut constraints = Vec::new();
    extract_recursive(expr, world, &mut constraints);
    constraints
}

fn extract_recursive(expr: &Expr, world: &GrueWorld, out: &mut Vec<Constraint>) {
    let ExprKind::List(items) = &expr.kind else {
        return;
    };
    let Some(head) = items.first() else {
        return;
    };
    let entity = |e: &Expr| match e.kind {
        ExprKind::Symbol(n) if world.names.resolve(n).starts_with('@') => {
            Some(world.names.resolve(n).to_owned())
        }
        _ => None,
    };
    // (:flag @obj): a boolean property, implicitly true.
    if let ExprKind::Keyword(prop) = head.kind
        && items.len() == 2
    {
        if let Some(object) = entity(&items[1]) {
            out.push(Constraint::new(
                StateRef::property(&object, world.names.resolve(prop)),
                Op::Eq,
                Val::Bool(true),
            ));
        }
        return;
    }
    let ExprKind::Symbol(name) = head.kind else {
        return;
    };
    let name = world.names.resolve(name);
    if let Some(op) = Op::from_name(name).filter(|_| items.len() == 3) {
        out.extend(parse_comparison(&items[1], &items[2], op, world));
        return;
    }
    match name {
        "and" => {
            for item in &items[1..] {
                extract_recursive(item, world, out);
            }
        }
        // (held? @obj): the object is held.
        "held?" if items.len() >= 2 => {
            if let Some(object) = entity(&items[1]) {
                out.push(Constraint::new(
                    StateRef::location(&object),
                    Op::Eq,
                    Val::str("@player"),
                ));
            }
        }
        _ => {}
    }
}

/// `left op right` where one side is `(loc @obj)` or `(:prop @obj)`; the other
/// is tried (with the operator swapped) when the left is neither. Python
/// recurses forever when both sides are lists and neither is such a form; here
/// that is no constraint.
fn parse_comparison(left: &Expr, right: &Expr, op: Op, world: &GrueWorld) -> Option<Constraint> {
    comparison_of(left, right, op, world).or_else(|| {
        let is_list = matches!(&right.kind, ExprKind::List(items) if !items.is_empty());
        if is_list {
            comparison_of(right, left, op.swapped(), world)
        } else {
            None
        }
    })
}

fn comparison_of(left: &Expr, right: &Expr, op: Op, world: &GrueWorld) -> Option<Constraint> {
    let ExprKind::List(items) = &left.kind else {
        return None;
    };
    let head = items.first()?;
    if items.len() < 2 {
        return None;
    }
    let ExprKind::Symbol(object) = items[1].kind else {
        return None;
    };
    let object = world.names.resolve(object);
    if !object.starts_with('@') {
        return None;
    }
    let state = match head.kind {
        ExprKind::Symbol(n) if world.names.resolve(n) == "loc" => StateRef::location(object),
        ExprKind::Keyword(n) => StateRef::property(object, world.names.resolve(n)),
        _ => return None,
    };
    Some(Constraint::new(state, op, extract_value(right, world)))
}

/// The value an expression names: a literal, a symbol as its text (`nil`,
/// `true` and `false` as themselves), anything else unknown (`nil`).
fn extract_value(expr: &Expr, world: &GrueWorld) -> Val {
    match &expr.kind {
        ExprKind::Symbol(n) => match world.names.resolve(*n) {
            "nil" => Val::Nil,
            "true" => Val::Bool(true),
            "false" => Val::Bool(false),
            other => Val::str(other),
        },
        ExprKind::Bool(b) => Val::Bool(*b),
        ExprKind::Int(n) => Val::Int(*n),
        ExprKind::Str(s) => Val::Str(s.clone()),
        ExprKind::Keyword(_) | ExprKind::List(_) | ExprKind::Map(_) => Val::Nil,
    }
}
