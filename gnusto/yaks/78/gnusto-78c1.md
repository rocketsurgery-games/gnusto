---
id: gnusto-78c1
title: frotz in Rust (live parts only)
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:36Z'
parent: gnusto-6d07
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port the live frotz tooling onto the Rust core. Not ported: `deferred/`, `explorer.py`, `domains.py` (replaced by the kernel plus the abstraction layers, per `docs/design/state-graph-kernel.md`).

The expected win is large: Python spends ~20 ms per state in the interpreter and `deepcopy` (Zork hits the 2,000-state cap in ~42 s); a native interpreter with O(1) snapshots and `rayon` over BFS frontiers should be orders of magnitude faster.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-43a5 · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T18:55:14Z

*rust-port-planner*

Ported and merged to main (88acf24) in the cutover. Open children are post-port follow-ups.

#### 2026-12-06T18:55:14Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn
