//! Static analyses over a loaded Grue world.
//!
//! Ports of `src/grue/reduce.py`, `lint.py`, `mapgraph.py` and `render.py`,
//! built on [`grue`]'s world model. Each module is independent; frotz and
//! filfre pick the ones they need.
//!
//! - [`reduce`]: a partial evaluator that inlines functions and folds known
//!   conditionals.

mod reduce;

pub use reduce::{DEFAULT_MAX_INLINE_DEPTH, Reducer, Reduction, ReductionStats, reduce_expr};
