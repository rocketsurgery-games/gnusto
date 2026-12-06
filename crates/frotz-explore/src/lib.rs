//! frotz's exact state-graph kernel, its differential harness and test
//! corpus, and the gated room-graph reachability core.
//!
//! * [`kernel`]: a concrete breadth-first search over a game's exact state
//!   graph, on [`grue::Runtime`]'s O(1) snapshots (`src/frotz/kernel.py`).
//! * [`differential`]: the harness that compares an analysis against the
//!   kernel over a probe set of goal atoms, and the kernel's *answer key*
//!   (`src/frotz/differential.py`).
//! * [`corpus`]: tiny games with hand-verified anchor facts, for
//!   differential-testing a layer the moment it exists (the eight of
//!   `tests/frotz/corpus.py`, and Rust-only games added since).
//! * [`reachability`]: the gated room graph (reachable rooms, required
//!   barriers, strongly connected regions) on `petgraph`
//!   (`src/frotz/reachability.py`); unwired.
//!
//! The design is in `docs/design/state-graph-kernel.md`; the kernel is the
//! oracle every abstraction layer must agree with.

pub mod corpus;
pub mod differential;
pub mod kernel;
pub mod reachability;

pub use differential::{
    Analysis, Answer, Atom, DEFAULT_MAX_STATES, DiffResult, Disagreement, GameReport,
    KernelAnalysis, differential, kernel_answers, kernel_report, render_answer_key, static_atoms,
};
pub use kernel::{
    Action, ActionId, Arg, BOOKKEEPING_PROPS, Edge, Fingerprint, Form, FormId, Kernel, QueueId,
    QueueItem, StateGraph, StateId, StateTable, Terminal, explore, explore_to,
};
