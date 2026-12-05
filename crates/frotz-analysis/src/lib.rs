//! frotz's static analyses over a loaded Grue world.
//!
//! Ports of `src/frotz/effects.py` (and the live part of `state.py`),
//! `backward.py`, and the `requires` command's logic from `cli.py`.
//!
//! - [`effects`]: which behaviors read and write which pieces of state, found
//!   by running `grue-analysis`'s partial evaluator over every behavior and
//!   walking the result.
//! - [`backward`]: constraint trees built backwards from a goal: which behaviors
//!   achieve it and what each needs, recursively.
//! - [`requires`]: `frotz requires`, the dependency tree for a goal as text.
//!
//! The effect vocabulary is closed (`grue::MutationKind`, plus the engine
//! actions [`EngineAction`]) and every `match` over it here has no `_` arm: a
//! new effect head is a compile error in this crate, which replaces
//! `tests/frotz/test_effects_completeness.py`.

mod backward;
mod effects;
mod pystr;
mod requires;

pub use backward::{
    Achiever, BackwardAnalyzer, Constraint, ConstraintNode, ConstraintTree, DEFAULT_MAX_DEPTH,
    NodeId, Op, StateValues, abstract_constraint_ref, build_defeat_constraints,
    build_victory_constraints, collect_constraint_refs, collect_navigation_refs,
    extract_constraints,
};
pub use effects::{
    BehaviorRef, EffectAnalysis, EngineAction, StateRef, Val, ValueSet, Write, analyze_effects,
    writes_of,
};
pub use requires::{RequiresOptions, RequiresOutput, parse_constraint_expr, requires};
