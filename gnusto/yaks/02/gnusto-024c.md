---
id: gnusto-024c
title: Real map literal {:k v}; keyword lists stop acting as maps
status: shaving
type: task
priority: 2
created: '2026-12-02T04:54:15Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Per [docs/grue-semantics.md](code:docs/grue-semantics.md) §5 (decided on [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md)):

- the Python reader parses `{:k v ...}` into a map (odd form count is a reader error), and the printer prints it back
- maps are insertion-ordered; `hash-map`, `get`, `get-in`, `assoc`, `assoc-in`, `dissoc`, `keys`, `vals`, `contains?` as in Clojure
- `(:k m [default])` works on maps and entities only; on a list it is a `type-error` (the instrumented run found zero game uses of keyword lists as maps)
- `set-in` and terminator `:context` take maps; convert the 47 `:context ((k v) ...)` sites in the games to `{:k v}`
- frotz/lint/reduce/render walkers handle the map node

Update `docs/grue.md` and drop the `(pending: ...)` markers in the spec.

#### 2026-12-02T05:28:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:40Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:39Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a (works after the earlier yaks in the arc: 8e81 -> 5026 -> 024c -> 3e7e)
