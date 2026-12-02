---
id: gnusto-e662
title: 'grue: standard library builtins'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-5026
tags:
- rust
---

Port the ~100 builtins (`expr.py` dispatch tables at `1018-1114`): arithmetic, comparison, collections (`list-set`, `cons`, `assoc-in`, `get-in`, keyword-list-as-map lookups), strings, `map`/`filter`/`reduce`, predicates. Every case in the golden eval table passes.

#### 2026-12-02T11:18:38Z

*rust-port-planner*

Scope note (coordinator): the builtins are the `expr.py` dispatch table (78 entries) plus `src/grue/builtins.grue` (255 lines, Grue-defined, loaded as source). Acceptance: every case in `tests/conformance/eval.grue` with `:setup nil` passes under the Rust table driver.

#### 2026-12-02T11:18:40Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:42Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.
