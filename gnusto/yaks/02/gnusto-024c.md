---
id: gnusto-024c
title: Real map literal {:k v}; keyword lists stop acting as maps
status: shorn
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

#### 2026-12-02T07:23:14Z

*values-1*

Decision: a map is a new value type `grue.gmap.GrueMap` (immutable, insertion-ordered, keys compared with Grue `=` via a type-tagged key id, hashable, deepcopy-shares) and a new reader node `sexpr.SMap` (`{k v ...}`; odd count, unclosed `{` and stray `}` are `SExprError`). Rejected reusing Python `dict`: it can't carry non-string keys with Grue equality (1 vs true), has no stable hash for the state fingerprints, and would keep `dict` doubling as a Grue value; a raw `dict` is now `type_name` "dict", never a Grue value.
Decision: `:context` takes a map with keyword keys (anything else is a `type-error`; the old `((k v) ...)` is gone, not shimmed). Values are ordinary evaluated expressions (they used to be `str()`-ed for non-expression literals; see the trace note: `true` stays boolean). `victory`/`defeat` `:context` is parsed statically as literal data.
Decision: `(exits)` returns a map (direction string -> entity); REPL/gnusto convert it with `dict(m.items())` where they need a Python dict.
Decision: `nil` counts as the empty map for `assoc`/`dissoc`/`keys`/`vals`/`get`/`contains?`/`assoc-in` (Clojure behaviour); `get-in`/`assoc-in` also index lists by integer; `set-in` is `assoc-in` on a property value (shared `_assoc_in`, the old keyword-list branch is deleted).
Done (commit follows). Evidence, final tree:
- `uv run pytest -q`: 1151 passed, 6 skipped. `uv run grue-test . -q`: All 720 tests passed. `frotz lint` lurkinghorror / zork1: no lint issues; testgame has the same 1 pre-existing error as base (`@guard :alerted`), unchanged. `frotz reach --to "@key@player" games/testgame` still finds `take key`.
- Conversion: 84 `:context ((k v) ...)` sites in the games (the yak's 47 plus multi-line ones: parser-driven codemod, original value text preserved, checked with an AST scan: 84/84 are now SMap), in 24 game files; plus every doc/skill/docstring/test example. Frozen codemod lives at /tmp/tools/ctx_codemod.py (not committed).
- Trace diff vs baseline (full state): NO new differences from this yak. Everything is what the earlier two yaks produced (last-pointed-room nil, `True`->`true` in death/victory context, readable `effects_applied`). Context contents, outcomes, output text and state are byte-identical, which is the point: the 84 conversions are pure syntax.
- Walkers taught the SMap node: lint `_walk`, reduce (`_reduce` and quasiquote), render selector walkers (x2), frotz effects `_walk_expr`, kernel `_literal_args`, backward `_walk_for_effects` / `_walk_for_blockers`; trace encoder emits `{"map": [[k,v],...]}` in insertion order (the old order-sorted `map` tag became `dict` for raw Python dicts, which never occur as Grue values); save writes/reads `{...}` and keywords (a map or keyword property now round-trips; the full lossless-save yak gnusto-24cf is still open).
- Conformance table: 93 new `map/` cases (literal, empty, order, equality, type-strict keys, lookup/get/assoc/dissoc/keys/vals/contains?/get-in/assoc-in, list-as-map type errors, read errors, roundtrip, printing). The two keyword-list-as-map spec lines are no longer pending in docs/grue-semantics.md; docs/grue.md has a Maps section and the `:context {...}` syntax throughout.

#### 2026-12-02T07:23:14Z

*values-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI21mpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T07:23:14Z

*values-1 · kind: change · section: none*

No user-facing change.
