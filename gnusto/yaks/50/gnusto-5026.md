---
id: gnusto-5026
title: Define str/print formatting of non-string values (Clojure-style)
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

`str` and output interpolation use Python's `str()`: `(str nil true (list 1 2))` gives `"NoneTrue[1, 2]"` (`src/grue/expr.py:2743`), and keywords print via `Keyword.__repr__`. Define it as Clojure does (`nil` → `""`, `true` → `"true"`, lists as `(1 2)`, keywords as `:k`, entities as `@x`) in one printer, document it in `docs/grue.md`, and fix any game text that relied on the Python form.

#### 2026-12-02T04:55:07Z

*rust-port-planner*

Spec §4 defines the two printed forms (display and readable) with a table. Implement one printer with both modes, used by `str`/`join`/output effects (display), and by the REPL, traces and error messages (readable). The 40 `str` calls in the games are all on integers, so nothing changes for them.

#### 2026-12-02T05:28:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:39Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:38Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a (works after the earlier yaks in the arc: 8e81 -> 5026 -> 024c -> 3e7e)
