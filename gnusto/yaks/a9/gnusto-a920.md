---
id: gnusto-a920
title: 'grue-analysis: render manifest and briefs'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:35Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/render.py` (`build_render_manifest`, `assemble_brief`, `assemble_style`, `resolve_asset_key`, `lint_render`). Golden: `frotz render` output per game; `test_render.py` (64).

#### 2026-12-02T13:06:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:40Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.
