---
id: gnusto-43a5
title: 'frotz: kernel, differential harness and corpus'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:36Z'
parent: gnusto-78c1
depends_on:
- gnusto-190e
tags:
- rust
---

Port `kernel.py` and `differential.py` with `tests/frotz/corpus.py` (8 tiny games, hand-verified anchors). States are fingerprinted over interned slots (`FxHashMap`), snapshots are `im` clones, action enumeration order is deterministic.

## Acceptance

The answer key (`render_answer_key`) matches Python's on all corpus games and on Mini.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `explore-1` on `rust-port`, in a new library crate `crates/frotz-explore` (kernel, differential and corpus, then the reachability core). Evidence: kernel answer keys identical to Python's for every corpus game and Mini; `scripts/check` green. Judge: coordinator.
