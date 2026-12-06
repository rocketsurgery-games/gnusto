---
id: gnusto-266
title: Abstract interpretation framework for winnability analysis
status: hairy
type: task
priority: 1
created: '2026-01-23T17:55:22.253816-05:00'
---

Replace ad-hoc StateRef special cases with principled abstract interpretation framework. See docs/design/abstract-interpretation.md for full design.

Core principles:
1. No special-case analyses - all emerges from unified dataflow
2. Partial evaluation first - inline pure functions before analysis
3. Runtime params/funcs as constrained symbols with domain specs
4. Deterministic semantics
5. Precise value tracking with inferred minimal domains

Phases:
1. Partial evaluator for Grue expressions
2. Unified state model (StatePath + builtin specs)
3. Value domain inference from reduced expressions
4. Exploration with inferred domains

#### 2026-12-01T21:53:44Z

*Joel Webber · kind: move · from: shaving · to: hairy*

moved: shaving -> hairy

#### 2026-12-02T03:49:47Z

*rust-port-planner*

Port note: all remaining work in this family gets built in Rust, on the ported kernel and analyzers. See [gnusto-266.5](/gnusto/yaks/gnusto-266.5.md).

#### 2026-12-06T04:22:05Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-4755 · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T17:03:46Z

*Joel Webber · kind: move · from: shaving · to: hairy*

moved: shaving -> hairy
