//! The `frotz` command: design tools for Grue games.
//!
//! * `map`, `lint`, `render` and `requires` print exactly what Python's
//!   `frotz` prints (logic in `grue-analysis` and `frotz-analysis`; this
//!   crate parses arguments, loads the game and sets the exit status).
//! * `reach` and `analyze` are rebuilt on the exact state-graph kernel of
//!   `frotz-explore` (not a port of the old, unsound `explorer.py`): a
//!   breadth-first search to the goal, a shortest witness path, and an honest
//!   "unknown" when the search hits its state cap.
//! * `kernel` and `differential` print the kernel's answer key and compare a
//!   production analysis ([`goal::ReachAnalysis`], `reach` over every static
//!   atom) against it.
//!
//! [`goal`] and [`reach`] are the library half of `reach`, used by the CLI and
//! by the tests that check `reach` against the kernel's answer keys.

pub mod analyze;
pub mod cli;
pub mod dot;
pub mod explore_cmds;
pub mod goal;
pub mod load;
pub mod reach;
