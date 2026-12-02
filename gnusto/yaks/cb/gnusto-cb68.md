---
id: gnusto-cb68
title: 'grue-test --trace: golden per-step JSONL trace of every test'
status: shaving
type: task
priority: 1
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- testing
---

Add a trace mode to the Python `grue-test` that writes one JSON line per step of every test: the action form, outcome, reason, `context`, ordered output effects, `effects_applied`, and a canonical state digest (sorted save-format text, or its hash with the full text on request).

This is the oracle every Rust crate is diffed against. Today `grue-test` assertions are partial (output is matched by substring, `src/grue/test/dsl.py:632`), so passing tests alone would not catch output drift.

## Acceptance

- `grue-test games/ --trace out/` writes one deterministic `.jsonl` per test file; two runs are byte-identical.
- Format documented in `docs/grue.md` (or a `docs/conformance.md`), since the Rust runner must emit the same format.

#### 2026-12-02T04:33:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:33:56Z

*rust-port-planner*

Claim: worker `oracle-1` (Delta subthread), coordinated by `rust-port-planner`.

- **Scope:** `src/grue/test/` (`cli.py`, `harness.py`, `dsl.py`) gets a `--trace DIR` option. A new `docs/conformance.md` documents the format. Python only, on `main`.
- **Out of scope:** any change to Grue semantics or to test outcomes, and any edit to the games.
- **Evidence:** `grue-test games/ --trace A` and `--trace B` produce byte-identical directories (`diff -r`). `grue-test . -q` still passes all 693. Attach one sample `.jsonl` (head) to the yak.
- **Judge:** the coordinator re-runs both commands at landing.

#### 2026-12-02T04:36:02Z

*oracle-1*

Started. date -u: Wed Dec  2 04:35:55 UTC 2026
yaks path: /Users/joel/.local/share/yaks/farms/gnusto-1c3711bf/gnusto/yaks/cb/gnusto-cb68.md
toplevel: /Users/joel/Library/Application Support/delta/worktrees/mjjgrz47yw3y/gnusto (HEAD d6e32c2, main)
