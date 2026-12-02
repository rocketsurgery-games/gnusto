---
id: gnusto-5759
title: 'grue-analysis: mapgraph'
status: shaving
type: task
priority: 3
created: '2026-12-02T03:20:35Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/mapgraph.py` (frontier, dangling refs, DOT). Golden: `frotz map` text, `--rooms` and `--dot` per game; `tests/frotz/test_map.py`.

#### 2026-12-02T13:06:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:40Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.
