---
id: gnusto-383b
title: 'grue (Rust): follow main''s value cleanups in the loader and world dump'
status: shorn
type: task
priority: 1
created: '2026-12-02T07:35:07Z'
parent: gnusto-f4f4
tags:
- rust
---

After `main` gained the value cleanups (`gnusto-8e81`, `gnusto-024c`), merging into `rust-port` (31b4f64) breaks `world_dump_matches_python`:

- `:context` is now a map literal `{:k v}` (victory/defeat, exits). The Rust loader still expects the old `((k v))` list.
- Python's `GrueFn.params` now keep the `?` (`?obj`); the dump no longer strips it. Rust should drop its one-`?`-stripping special case.
- Property values may now be maps (`SMap`), entities (`Entity`), symbols and keywords. Check that `scripts/dump_world.py` lowers them the same way on both sides.

Fix the Rust loader and the dump so the test is green again, then `scripts/check`.

#### 2026-12-02T07:35:19Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T07:35:20Z

*rust-port-planner*

Claim: worker `world-2` on `rust-port`. Evidence: `scripts/check` green, with world dumps identical for 4/4 games. Judge: coordinator.

#### 2026-12-02T07:37:30Z

*world-2*

Start: 2026-12-02T07:37Z (date -u). toplevel: /Users/joel/Library/Application Support/delta/worktrees/fewawpna05p0/gnusto
Friction: branch `rust-port` did not exist in this checkout (only main/yaks). I fetched it from a sibling Delta worktree (q73zmx8qy6r6/gnusto, rust-port == 31b4f64) via `git fetch <path> rust-port:rust-port`, then checked out. HEAD now 31b4f64 as expected.

#### 2026-12-02T07:41:34Z

*world-2*

Decision: maps stay native as `ExprKind::Map` inside the unevaluated `Expr` property values (grue-syntax already parses `{...}`); no separate value type yet. Python lowers to GrueMap at load; the Rust model leaves values to the evaluator, as it already did for lists and symbols.
Decision: `Context` stays `Vec<(String, Expr)>` (keyword name without colon, source order). Loader now requires a map literal with keyword keys; the old `((k v))` list and non-keyword keys are errors, same as Python. The old multi-value `(key a b)` → list special case is gone (the map form has no equivalent).
Decision: dump JSON gives each Grue type its own shape, since Python no longer collapses them: nil=null, entity={"entity":"@x"}, other symbol={"sym":"x"}, keyword={"kw":..}, list=array, map={"map":[[k,v],..]}. Both sides updated (dump.rs, scripts/dump_world.py). `nil` symbol (any case) lowers to null as in sexpr_to_value.
Decision: map dump merges repeated keys (first position, last value) like GrueMap; keys compared by dumped JSON, which is Grue `=` for the literal forms that occur.
Decision: param names dumped as written (`?x`); the one-`?`-strip special case is removed in dump.rs. Loader already kept `?`.
Decision: kept the stricter-than-Python errors (stray items in :properties etc.); Python still accepts nothing new there. Python's `:properties` legacy `((k v))` form is still not accepted by Rust (as before).
Added 3 tests in crates/grue/tests/load.rs (context map errors, per-type value dump incl. repeated map key, `?` params).
Evidence: `scripts/check` exit 0 (fmt, clippy -D warnings, all tests); `world_dump_matches_python` ok, "4 game directories compared"; 80 sexpr fixtures, 0 errors.

#### 2026-12-02T07:41:34Z

*world-2 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI5WnJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T07:41:34Z

*world-2 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T07:42:25Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:706662f. I re-ran `scripts/check` on that tree: exit 0, world dumps identical for 4/4 games.
