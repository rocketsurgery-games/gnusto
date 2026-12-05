//! A goal for the kernel: a conjunction of constraints on a game's state,
//! and the reachability query that asks the kernel whether it can hold.
//!
//! A goal comes from a state spec (`@key@player`, `@door:locked=false`,
//! `(= (:location @axe) @player)`; see [`parse_constraint_expr`]) or from one
//! of the kernel's probe [`Atom`]s. A state satisfies a constraint by
//! [`Constraint::is_satisfied`], the same rule `frotz requires` uses (so
//! `nil`, `"nil"` and `false` are one falsy value).
//!
//! [`reach`] is then one breadth-first search on the kernel that stops at the
//! first state satisfying the goal. Its answer is exact when it says
//! reachable (the witness is a real shortest path) or unreachable (the search
//! ran to a fixpoint); a search that hit its state cap says
//! [`Verdict::Unknown`] and never "unreachable".

use std::cell::Cell;
use std::rc::Rc;

use frotz_analysis::{Constraint, Op, StateRef, Val, parse_constraint_expr};
use frotz_explore::{Analysis, Answer, Atom, BOOKKEEPING_PROPS, Kernel, StateGraph, StateId};
use grue::{Game, GameState, GrueError, Interner, Name, Runtime, Value};

/// What one constraint reads from a state.
#[derive(Clone, Debug)]
enum Target {
    /// The location of the entity at this index.
    Location(usize),
    /// A property of the entity at this index.
    Property(usize, Name),
    /// Whether an event is queued.
    Queue(Name),
}

/// A conjunction of constraints, compiled against one game.
#[derive(Clone, Debug)]
pub struct Goal {
    checks: Vec<(Target, Constraint)>,
    /// The engine bookkeeping properties (`moves`, `score`) the goal reads:
    /// the kernel projects those out of its states unless they are named.
    bookkeeping: Vec<&'static str>,
}

/// The [`Val`] a state value stands for (an entity or keyword is its name as
/// text; a value of any other kind equals nothing).
fn val_of(value: &Value, names: &Interner) -> Val {
    match value {
        Value::Nil => Val::Nil,
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(n) => Val::Int(*n),
        Value::Str(s) => Val::Str(s.to_string()),
        Value::Entity(n) | Value::Keyword(n) | Value::Symbol(n) => {
            Val::Str(names.resolve(*n).to_owned())
        }
        Value::List(_) | Value::Map(_) | Value::Fn(_) | Value::Effect(_) | Value::EffectList(_) => {
            Val::Other
        }
    }
}

impl Goal {
    /// Compiles a state spec for `game`.
    ///
    /// # Errors
    /// The reason the spec cannot be parsed, or names an entity, property or
    /// event the game does not have (a typo would otherwise read as an
    /// unreachable goal).
    pub fn from_spec(game: &Game, spec: &str) -> Result<Goal, String> {
        let constraints = parse_constraint_expr(spec)?;
        Goal::from_constraints(game, constraints)
    }

    /// Compiles constraints for `game`.
    ///
    /// # Errors
    /// A reference to something the game does not have.
    pub fn from_constraints(game: &Game, constraints: Vec<Constraint>) -> Result<Goal, String> {
        let names = game.names();
        let entity = |text: &str| -> Result<(usize, Name), String> {
            let name = if text.starts_with('@') {
                names.get(text)
            } else {
                names.get(&format!("@{text}"))
            };
            name.and_then(|n| game.index_of(n).map(|i| (i, n)))
                .ok_or_else(|| format!("the game has no entity {text}"))
        };
        let mut checks = Vec::new();
        let mut bookkeeping = Vec::new();
        for constraint in constraints {
            let target = match &constraint.state {
                StateRef::Location { object } => {
                    if let Val::Str(at) = &constraint.value
                        && at.starts_with('@')
                    {
                        entity(at)?;
                    }
                    Target::Location(entity(object)?.0)
                }
                StateRef::Property { object, property } => {
                    let (index, _) = entity(object)?;
                    let slot = names.get(property).filter(|slot| {
                        game.entities()[index]
                            .properties
                            .iter()
                            .any(|(name, _)| name == slot)
                    });
                    let Some(slot) = slot else {
                        return Err(format!("{object} declares no property :{property}"));
                    };
                    if let Some(book) = BOOKKEEPING_PROPS.iter().find(|p| **p == property) {
                        bookkeeping.push(*book);
                    }
                    Target::Property(index, slot)
                }
                StateRef::Queue { event } => {
                    let name = [event.clone(), format!("@{event}")]
                        .iter()
                        .filter_map(|text| names.get(text))
                        .find(|n| game.event(*n).is_some())
                        .ok_or_else(|| format!("the game has no event {event}"))?;
                    Target::Queue(name)
                }
                StateRef::Held { .. } => {
                    return Err("a `held` constraint is not a state spec".to_owned());
                }
            };
            checks.push((target, constraint));
        }
        Ok(Goal {
            checks,
            bookkeeping,
        })
    }

    /// The goal "this atom of the kernel's probe set holds".
    ///
    /// # Errors
    /// If the atom's entity or property is not the game's (it always is for
    /// [`frotz_explore::static_atoms`]).
    pub fn from_atom(game: &Game, atom: &Atom) -> Result<Goal, String> {
        let names = game.names();
        let text = |n: Name| names.resolve(n).to_owned();
        let constraint = match atom {
            Atom::Loc { obj, at } => Constraint::new(
                StateRef::Location { object: text(*obj) },
                Op::Eq,
                at.map_or(Val::Nil, |a| Val::Str(text(a))),
            ),
            Atom::Prop { obj, slot, value } => Constraint::new(
                StateRef::Property {
                    object: text(*obj),
                    property: text(*slot),
                },
                Op::Eq,
                val_of(value, names),
            ),
        };
        Goal::from_constraints(game, vec![constraint])
    }

    /// How many constraints the goal has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.checks.len()
    }

    /// Whether the goal has no constraints (it then holds everywhere).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }

    /// Whether `state` satisfies every constraint.
    #[must_use]
    pub fn holds(&self, game: &Game, state: &GameState) -> bool {
        let names = game.names();
        self.checks.iter().all(|(target, constraint)| {
            let current = match target {
                Target::Location(index) => state
                    .entity(*index)
                    .location
                    .map_or(Val::Nil, |n| Val::Str(names.resolve(n).to_owned())),
                Target::Property(index, slot) => state
                    .entity(*index)
                    .properties
                    .get(slot)
                    .map_or(Val::Nil, |v| val_of(v, names)),
                Target::Queue(event) => Val::Bool(state.countdown(*event).is_some()),
            };
            constraint.is_satisfied(&current)
        })
    }

    /// A kernel whose fingerprints keep everything this goal reads: the
    /// engine's bookkeeping properties are projected out unless the goal names
    /// one (a goal on `moves` then searches an infinite space, and ends at the
    /// cap).
    ///
    /// # Errors
    /// See [`Kernel::new`].
    pub fn kernel(&self, game: &Rc<Game>) -> Result<Kernel, GrueError> {
        let ignored: Vec<&str> = BOOKKEEPING_PROPS
            .iter()
            .copied()
            .filter(|p| !self.bookkeeping.contains(p))
            .collect();
        Kernel::with_ignored_props(Rc::clone(game), &ignored)
    }
}

/// What a reachability query found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Some reachable state satisfies the goal.
    Reachable,
    /// The whole state space was searched and no state satisfies it.
    Unreachable,
    /// The search hit its state cap first: the goal is not among the states
    /// found, and nothing more is known.
    Unknown,
}

/// The result of [`reach`].
#[derive(Debug)]
pub struct Reach {
    /// The answer.
    pub verdict: Verdict,
    /// The part of the state graph the search covered.
    pub graph: StateGraph,
    /// The first state found that satisfies the goal (the last state found),
    /// when [`Verdict::Reachable`].
    pub goal_state: Option<StateId>,
    /// How many of the states found were defeats, when asked for (see
    /// [`reach_with`]).
    pub defeats: usize,
}

/// Whether `goal` can be reached from the initial state of `game`, searching
/// at most `max_states` states, ending at the first state that satisfies it.
///
/// # Errors
/// Whatever stops the kernel running the game.
pub fn reach(game: &Rc<Game>, goal: &Goal, max_states: usize) -> Result<Reach, GrueError> {
    reach_with(game, goal, max_states, true, false)
}

/// [`reach`] with the search options: `stop_at_goal` ends the search at the
/// first goal state (otherwise it covers every state up to the cap, for the
/// totals `analyze` reports), and `count_defeats` counts the states the
/// world's `(defeat ...)` conditions hold in.
///
/// # Errors
/// Whatever stops the kernel running the game.
pub fn reach_with(
    game: &Rc<Game>,
    goal: &Goal,
    max_states: usize,
    stop_at_goal: bool,
    count_defeats: bool,
) -> Result<Reach, GrueError> {
    let mut holds = |rt: &mut Runtime| goal.holds(game, &rt.snapshot());
    run_on(
        goal.kernel(game)?,
        max_states,
        stop_at_goal,
        count_defeats,
        &mut holds,
    )
}

/// The search behind [`reach_with`] and `analyze`: the goal is a predicate on
/// the runtime of each newly found state.
///
/// # Errors
/// Whatever stops the kernel running the game.
pub(crate) fn run_on(
    kernel: Kernel,
    max_states: usize,
    stop_at_goal: bool,
    count_defeats: bool,
    predicate: &mut dyn FnMut(&mut Runtime) -> bool,
) -> Result<Reach, GrueError> {
    let defeats = Cell::new(0usize);
    let mut goal = |rt: &mut Runtime| {
        if count_defeats && rt.check_defeat().is_some() {
            defeats.set(defeats.get() + 1);
        }
        predicate(rt)
    };
    let graph = kernel.explore_to(Some(&mut goal), max_states, stop_at_goal)?;
    let goal_state = graph.goal_ids.first().copied();
    let verdict = if goal_state.is_some() {
        Verdict::Reachable
    } else if graph.hit_limit {
        Verdict::Unknown
    } else {
        Verdict::Unreachable
    };
    Ok(Reach {
        verdict,
        graph,
        goal_state,
        defeats: defeats.get(),
    })
}

/// `reach` on every probe atom, as an [`Analysis`] for the differential
/// harness: one search per atom, each stopping at its first witness.
#[derive(Clone, Debug)]
pub struct ReachAnalysis {
    /// The state cap of each search.
    pub max_states: usize,
}

impl Analysis for ReachAnalysis {
    fn name(&self) -> &str {
        "reach"
    }

    fn reachable(&self, game: &Rc<Game>, atoms: &[Atom]) -> Result<Answer, GrueError> {
        let mut answer = Answer::default();
        for atom in atoms {
            let goal = Goal::from_atom(game, atom).map_err(|e| {
                GrueError::new(
                    grue::ErrorKind::UnknownEntity,
                    format!("{}: {e}", atom.render(game)),
                )
            })?;
            let found = reach(game, &goal, self.max_states)?;
            let verdict = match found.verdict {
                Verdict::Reachable => Some(true),
                Verdict::Unreachable => Some(false),
                Verdict::Unknown => None,
            };
            answer.insert(atom.clone(), verdict);
        }
        Ok(answer)
    }
}
