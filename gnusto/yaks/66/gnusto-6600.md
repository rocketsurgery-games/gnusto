---
id: gnusto-6600
title: 'grue: save and load'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:32Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
- gnusto-24cf
tags:
- rust
---

Port `save.py` in its fixed, lossless form (the prep yak). Same text format and directory (`~/.gnusto/saves/<game>/<slot>.save.grue`), including the agent-history payload the harness stores.

#### 2026-12-02T13:06:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:37Z

*rust-port-planner*

Claim: worker `runtime-1` on `rust-port`, arc 190e → 6600 → ecb4. The gate: the Rust `grue-test` passes all 720 tests, and its `--trace` output is byte-identical to Python's for every test file (`diff -r`), wired into `scripts/check`. Judge: coordinator.

#### 2026-12-02T13:09:07Z

*runtime-1*

Start: 2026-12-02T13:09:07Z; toplevel: /Users/joel/Library/Application Support/delta/worktrees/89qbd6tjsbz2/gnusto; branch rust-port @ 49284fa (fetched from sibling worktree q73zmx8qy6r6).

#### 2026-12-02T16:47:00Z

*runtime-1*

Plan and Decisions (before coding).
Decision: `crates/grue/src/save.rs` ports save.py v2 exactly: same writer (sorted objects/properties, queue order, `readable` printer, `_check`: a keyword/symbol/entity must read back as itself via the real reader, functions/effects are a `SaveError` before anything is written), same decoder (the real `grue-syntax` reader + `Value::from_datum` = `quote_to_data`, same field/duplicate/version checks), same `load_game` order (parse first, then reset, objects, queues cleared and set in saved order, warnings for unknown object/event/game name). Queue events are saved as the plain strings Python keys its queue by (`"tick"`, not `@tick`).
Decision: history is carried as `Vec<Value>` (maps) so a load -> save round trip is lossless whatever a front end puts in a turn; `turn_map(...)` builds the Python `_turn_map` shape.
Decision: no `std::env::set_var` (unsafe is forbidden), so `save_game`/`load_game`/`list_saves` take the saves root; `saves_root()` is `~/.gnusto/saves`.
Decision (tests): a Python fixture script `scripts/save_fixtures.py` plays EVERY test of every `.test.grue` (720) with a duck-typed tracer that saves the runtime at `end_test`, writing the Python save text plus a compact readable state dump per test. The Rust test loads each Python save, compares the loaded state to Python's dump, re-saves and requires byte-identical text, and writes that Rust-written save out; `scripts/save_fixtures.py --verify-rust` (run by `scripts/check` after `cargo test`) loads each Rust-written save in Python and compares the state again. That is Python->Rust, Rust->Python and byte-identical save->load->save on played states of every game.
