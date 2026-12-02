---
id: gnusto-94d6
title: 'grue-analysis: partial evaluator (reduce)'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:34Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/reduce.py`. frotz's effect analyzer runs it first, so its output shape matters; `test_reduce.py` (54) becomes golden input/output pairs.

#### 2026-12-02T13:06:35Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:39Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.

#### 2026-12-02T13:14:09Z

*analysis-1*

Start: Wed Dec  2 13:14:09 UTC 2026 in /Users/joel/Library/Application Support/delta/worktrees/19ryhw35t2x8/gnusto, branch rust-port at 49284fa.
Plan: crates/grue-analysis, src/reduce.rs; Reducer owns a clone of the world interner (outputs resolve through Reducer::names). Golden: scripts/analysis_fixtures.py dumps the test_reduce cases (input defs/expr/max_depth -> to_string + stats) plus every behavior/event/function body reduced for every game.
