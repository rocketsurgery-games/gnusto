---
id: gnusto-190e
title: 'grue: runtime (state, visibility, do, events, rollback)'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:31Z'
parent: gnusto-f4f4
depends_on:
- gnusto-e662
- gnusto-0183
tags:
- rust
---

Port `runtime.py`: `GameState` on persistent maps, visibility and meta-location, exits and `go`, `do` with redirects and default actions (take/drop/put/go), undeclared-property checks, the CLOCKER-faithful event queue, atomic rollback by snapshot, victory/defeat, and the query API the harness uses (`get_player_room`, `get_visible_objects`, `get_inventory`, descriptions, ...).

#### 2026-12-02T13:06:33Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:37Z

*rust-port-planner*

Claim: worker `runtime-1` on `rust-port`, arc 190e → 6600 → ecb4. The gate: the Rust `grue-test` passes all 720 tests, and its `--trace` output is byte-identical to Python's for every test file (`diff -r`), wired into `scripts/check`. Judge: coordinator.

#### 2026-12-02T13:09:07Z

*runtime-1*

Start: 2026-12-02T13:09:06Z; toplevel: /Users/joel/Library/Application Support/delta/worktrees/89qbd6tjsbz2/gnusto; branch rust-port @ 49284fa (fetched from sibling worktree q73zmx8qy6r6).

#### 2026-12-02T15:02:22Z

*runtime-1*

Plan and Decisions (written before coding).
Decision: persistent state = `imbl` (maintained fork of `im`; `Vector` for the entity table indexed by definition order + event queue, `HashMap` per entity for properties). Snapshot = `GameState::clone()` (O(1), structural sharing); rollback = assigning the snapshot back. Entities never appear or vanish, so contents/inventory order is the fixed definition order (rooms, then objects) and the queue is a `Vector<(event, countdown)>` (re-queue keeps position, dequeue+queue moves to the end).
Decision: `Interp` owns its world as `Rc<dyn WorldState>` instead of `&'w dyn WorldState`, so the runtime (which implements `WorldState` over a `RefCell<GameState>`) can mutate state between pure evaluations without a self-borrow. `MemoryWorld` is deleted: `Runtime` is the one real world-state (conformance driver and tests move to it). Queries that need evaluation (`visible_objects`, `room_description`: darkness via `(lit? ..)`, `:describe` behaviors) take the calling `&mut Interp`, so the nested evaluation reuses it (Python made a fresh ExprEvaluator).
Decision: runtime bindings (`?self`, scope values) and entity-scope functions are an `Interp` frame, swapped in and out around each behavior/event, like Python's `self.bindings`.
Decision: `score`/`moves` bare globals are provided by the world (`WorldState::global`), because games' tests use `(= score 100)` (walkthrough.test.grue); core-1 ask #6 said no game used them.
Decision: `Mutation` is applied with a `match` without `_` arm in `runtime/apply.rs`.

#### 2026-12-02T16:42:31Z

*runtime-1*

Summary (190e done). Evidence at commit time:
- `scripts/check` exit 0 (fmt, clippy -D warnings, all tests).
- Conformance driver: `conformance: 530 cases: 530 passed, 0 failed, 0 skipped`, now run against `Runtime` (MemoryWorld deleted: the runtime is the one real WorldState).
- New: `crates/grue/tests/runtime.rs` (17 tests: default take/drop, not-here, redirects + loop cap, default fall-through, atomic rollback of action and of an event, movement/on-enter/moves, barrier block, darkness, definition-order contents, event order, CLOCKER countdowns, requeue-keeps-position / dequeue+queue-moves-to-end, snapshot/restore, score/moves globals, setup rejects outcomes).
What landed: `game.rs` (`Game`: the immutable compiled world, entities in definition order, behaviors/scopes lowered once), `gamestate.rs` (`GameState` on `imbl` vectors/hashmaps: clone = O(1) snapshot, assignment = rollback), `runtime/{mod,view,apply,action,events,world}.rs` (`Runtime`: `do_action`, `process_events`, `apply_setup`, `apply_mutation` = `match Mutation` with no `_` arm, queries `player_room/player_location/inventory/contents/is_visible/exits/room_description/object_fdesc/visible_objects/room_level_objects/check_victory/check_defeat/...`).
Decision: persistent state = `imbl` (`GenericVector`/`GenericHashMap` with `RcK`, single-threaded). State is a fixed-size vector indexed by definition order (entities never appear/vanish), so contents/inventory order is the vector order; the queue is a vector of (event, countdown).
Decision: `Interp` owns `Rc<dyn WorldState>` (no lifetime); the runtime implements `WorldState` over a `RefCell<GameState>` borrowed only for one query/mutation, never across an evaluation. `visible_objects` and `room_description` take the caller's `&mut Interp` (darkness = `(lit? room)` evaluated by the same interpreter; Python made a fresh one).
Decision: action bindings/entity scope are an `Interp` frame swapped around each behavior/event (`replace_bindings`), like Python's `self.bindings`.
Decision: `score`/`moves` bare names are provided by the world (`WorldState::global`) because `walkthrough.test.grue` asserts `(= score 100)`; core-1's ask 6 said no game used them.
Decision: the engine's own flag reads (`:invisible`, `:surface`, `:open`, `:vehicle`, `:furniture`, capability flags) use Python truthiness (`Value::is_flag_set`: 0 and "" and () are unset), because that is what runtime.py does with `properties.get(...)`. Grue code still uses `is_truthy`. Recorded so the divergence is visible if the spec ever pins it.
Decision: a `:describe` behavior (room or object description) is evaluated purely: its effect list's `:description` context is read, its mutations are NOT applied (Python applied them through `_evaluate_behavior`, a latent bug: a query that mutates). Flagged for the conformance diff; no game's :describe mutates today.
Decision: `Runtime::apply_setup` returns `bad-effect` for outcomes and output in setup, per spec section 6.

#### 2026-12-02T16:42:31Z

*runtime-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2CpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T16:42:31Z

*runtime-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T17:36:28Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:e45c131 (carries f902c9b, 88ff135, e45c131). Re-ran `scripts/check` on that tree: exit 0, Rust grue-test reports 720 passed, and the Python-vs-Rust trace gate reports `trace_conformance: ok`.
