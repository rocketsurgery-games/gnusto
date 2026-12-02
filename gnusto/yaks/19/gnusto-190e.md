---
id: gnusto-190e
title: 'grue: runtime (state, visibility, do, events, rollback)'
status: shaving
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
