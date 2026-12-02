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
