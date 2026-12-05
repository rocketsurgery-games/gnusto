//! frotz's static analyses over a loaded Grue world.
//!
//! Ports of `src/frotz/effects.py` (and the live part of `state.py`) and, in a
//! later change, `backward.py`.
//!
//! - [`effects`]: which behaviors read and write which pieces of state, found
//!   by running `grue-analysis`'s partial evaluator over every behavior and
//!   walking the result.
//!
//! The effect vocabulary is closed (`grue::MutationKind`, plus the engine
//! actions [`EngineAction`]) and every `match` over it here has no `_` arm: a
//! new effect head is a compile error in this crate, which replaces
//! `tests/frotz/test_effects_completeness.py`.

mod effects;
mod pystr;

pub use effects::{
    BehaviorRef, EffectAnalysis, EngineAction, StateRef, Val, ValueSet, Write, analyze_effects,
    writes_of,
};
