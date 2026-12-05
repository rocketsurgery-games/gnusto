---
id: gnusto-6602
title: 'frotz: reachability core (room graph, gated BFS, SCCs)'
status: shaving
type: task
priority: 3
created: '2026-12-02T03:20:37Z'
parent: gnusto-78c1
depends_on:
- gnusto-190e
tags:
- rust
---

Port `reachability.py` on `petgraph`. Currently unwired in Python; port it with its tests and leave the wiring to the design yaks that own it.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `explore-1` on `rust-port`, in a new library crate `crates/frotz-explore` (kernel, differential and corpus, then the reachability core). Evidence: kernel answer keys identical to Python's for every corpus game and Mini; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:28:18Z

*explore-1*

explore-1 starting gnusto-6602 after landing gnusto-43a5 (commit 631899b). date -u: Sat Dec  5 04:28:18 AM UTC 2026. toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/e8fqvrpfr5ym/gnusto. Branch rust-port.
Plan: crates/frotz-explore/src/reachability.rs on petgraph 0.8 (DiGraph + EdgeFiltered/Bfs + tarjan_scc), ported tests, Python fixtures for every game dir (scripts/frotz_fixtures.py gains reach/<game>.json) compared in tests/reachability_fixtures.rs. Unwired, as in Python.
