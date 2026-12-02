---
id: gnusto-3e7e
title: Undeclared property reads are errors unless a default is given
status: shaving
type: task
priority: 2
created: '2026-12-02T04:54:28Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Per [docs/grue-semantics.md](code:docs/grue-semantics.md) §5 (decided on [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md)):

- `(:p @obj)` on an undeclared property raises `undeclared-property`.
- `(:p @obj default)` returns the default.

Today the keyword path (`ExprEvaluator._eval_keyword_lookup`) returns `nil` silently, while bare `score`/`moves` raise.

To do: run every game's tests, fix each game read that now raises (declare the property or add a default), and drop the pending marker in the spec.

#### 2026-12-02T05:28:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:40Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:40Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a (works after the earlier yaks in the arc: 8e81 -> 5026 -> 024c -> 3e7e)
