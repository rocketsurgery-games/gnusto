//! Static analyses over a loaded Grue world.
//!
//! Ports of `src/grue/reduce.py`, `lint.py`, `mapgraph.py` and `render.py`,
//! built on [`grue`]'s world model. Each module is independent; frotz and
//! filfre pick the ones they need.
//!
//! - [`reduce`]: a partial evaluator that inlines functions and folds known
//!   conditionals.
//! - [`lint`]: static checks for game logic (dropped event chains, undeclared
//!   properties, unknown entities).
//! - [`mapgraph`]: the room graph and its dangling references, as text or DOT.

mod lint;
mod mapgraph;
mod reduce;

pub use lint::{
    LintFinding, Severity, lint_entity_refs, lint_events, lint_property_reads,
    lint_property_writes, lint_report, lint_world,
};
pub use mapgraph::{DanglingKind, DanglingRef, MapReport, build_map, format_text, to_dot};
pub use reduce::{DEFAULT_MAX_INLINE_DEPTH, Reducer, Reduction, ReductionStats, reduce_expr};
