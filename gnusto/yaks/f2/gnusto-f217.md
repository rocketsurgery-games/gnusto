---
id: gnusto-f217
title: 'grue: values, environments, special forms'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-4ef2
- gnusto-7718
- gnusto-8e81
- gnusto-ab9e
- gnusto-3ec3
- gnusto-70f5
- gnusto-024c
- gnusto-3e7e
- gnusto-5026
tags:
- rust
---

Port the evaluator core of `src/grue/expr.py` to the `grue` crate, implementing [docs/grue-semantics.md](code:docs/grue-semantics.md) exactly (§1–§5, §8). The spec is normative; Python on `main` is the reference implementation of it.

- **`Value` enum:** nil, bool, `i64`, string, keyword, symbol, entity, list, map (insertion-ordered), function (closure or builtin), effect and outcome values. Immutable, cheap to clone (`Rc`), and interned names.
- **Equality and printing:** type-strict `=`, and the display and readable printers (§4).
- **Environments:** lexical chain, then entity scope, then action bindings (the nine `?` names, which read `nil` when unset), then globals. `?x` ≠ `x`.
- **Constants:** evaluated once at load, in order.
- **Special forms:** `fn`/`defn`, `if`, `when`, `cond`, `let`, `match`, `condp`, `and`/`or` (returning the deciding operand), `not`, `do`, `->`/`->>`/`cond->`/`cond->>`, `quote`/`quasiquote`, `for`/`doseq`.
- **Errors:** the closed set of kinds (§8) and a call-depth cap of 1000, with no Rust stack overflow.

Acceptance: every `:op eval` / `:op read` case in `tests/conformance/eval.grue` that doesn't need builtins or a world passes under a Rust driver for the table.

#### 2026-12-02T11:18:40Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:41Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.

#### 2026-12-02T11:20:47Z

*core-1*

Start 2026-12-02T11:20:47Z; toplevel /Users/joel/Library/Application Support/delta/worktrees/mwkp8p0245db/gnusto; branch rust-port @ bcd7b2a (fetched from sibling worktree q73zmx8qy6r6/gnusto)
