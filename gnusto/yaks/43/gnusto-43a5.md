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

#### 2026-12-05T04:16:29Z

*explore-1*

explore-1 starting. date -u: Sat Dec  5 04:16:29 AM UTC 2026. toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/e8fqvrpfr5ym/gnusto. Branch rust-port @ b6fc63d.
Plan: crate crates/frotz-explore (kernel, differential, corpus); scripts/frotz_fixtures.py writes gitignored crates/frotz-explore/tests/fixtures; Rust conformance test diffs answer keys; wired into scripts/check.
Python timing probe (cap 300): zork1 8.5s, testgame 0.5s, lurkinghorror 206s (20k atoms; 14.8s at cap 25); amfv/bureaucracy/enchanter have no :player so neither kernel can load them. testgame does NOT finish (hits 3000 states).
