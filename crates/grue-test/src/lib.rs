//! The Grue test runner: a port of `src/grue/test/` (`dsl.py`, `trace.py`,
//! `cli.py`).
//!
//! * [`cli`]: discovery of `*.test.grue` files and the `grue-test` command.
//! * [`Runner`]: the test DSL (`test`, `test-group`, `:setup`, `do`, `go`,
//!   `wait`, `advance`, `until`, `run`, `def`, `defn`, inline setup forms and
//!   `assert` with every predicate).
//! * [`TraceWriter`]: the golden per-step JSONL trace of
//!   `docs/conformance.md`, byte-for-byte what Python writes, so that
//!   `diff -r` of the two trace directories is the conformance check.

pub mod cli;
mod dsl;
mod trace;

pub use dsl::{Runner, TestResult, TestSuiteResult, run_tests};
pub use trace::{TraceWriter, encode_result};
