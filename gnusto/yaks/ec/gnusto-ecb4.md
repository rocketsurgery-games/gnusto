---
id: gnusto-ecb4
title: grue-test runner and Python-vs-Rust conformance diff
status: shaving
type: task
priority: 1
created: '2026-12-02T03:20:32Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
- gnusto-cb68
tags:
- rust
---

Port the `grue-test` DSL, harness and CLI (`src/grue/test/`, ~1.8k lines) to a `grue-test` binary that emits the same `--trace` JSONL as Python, plus a script that runs both on every game and diffs the traces (the gate for every later merge of `main` into `rust-port`).

## Acceptance

All 693 tests pass under Rust and the traces are identical to Python's. Runtime is measured against Python's 5.2 s.

#### 2026-12-02T13:06:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:38Z

*rust-port-planner*

Claim: worker `runtime-1` on `rust-port`, arc 190e → 6600 → ecb4. The gate: the Rust `grue-test` passes all 720 tests, and its `--trace` output is byte-identical to Python's for every test file (`diff -r`), wired into `scripts/check`. Judge: coordinator.

#### 2026-12-02T13:09:08Z

*runtime-1*

Start: 2026-12-02T13:09:08Z; toplevel: /Users/joel/Library/Application Support/delta/worktrees/89qbd6tjsbz2/gnusto; branch rust-port @ 49284fa (fetched from sibling worktree q73zmx8qy6r6).
