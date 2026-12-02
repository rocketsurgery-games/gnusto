---
id: gnusto-6600
title: 'grue: save and load'
status: shorn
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

#### 2026-12-02T16:58:43Z

*runtime-1*

Summary (6600 done). Evidence at commit time:
- `scripts/check` exit 0, including two new steps: `scripts/save_fixtures.py` (before cargo) and `scripts/save_fixtures.py --verify-rust` (after cargo test).
- Python -> Rust: `save: 720 Python saves loaded, equal, and re-saved byte-identical`. `save_fixtures.py` plays every test of every game under Python (a duck-typed tracer saves the runtime at `end_test`: 720 states, LH + Zork), writing the Python save text and the canonical state dump (docs/conformance.md). The Rust test `python_saves_load_and_resave_byte_identical` loads each, requires the loaded state's dump == Python's dump, then requires `render_save` == Python's bytes.
- Rust -> Python: `verified 720 Rust-written saves in Python`: the Rust test writes its save of each state to `tests/save-fixtures/rust/`; `--verify-rust` loads each with Python's real `load_game` (temp $HOME), requires no warnings, the same state dump, and that Python's `render_save` of it equals the Rust bytes.
- Format rules: 8 more tests in `crates/grue/tests/save.rs`: lossless values (both i64 ends, quotes/newlines/non-ASCII, empty map, keywords in lists, nil/symbols/entities), history+summaries round trip, functions/effects are `SaveError` before anything is written, 18 malformed/other-version files are rejected and leave the game untouched, unknown object/event/other game are warnings with the queue exactly as saved, slot sanitizing/listing/NotFound, and the writer accepts/rejects the same 29 tricky values as Python's `render_save` (probed against Python: spaces/colons in keywords, `true`/`nil`/`12`/`@x` symbols, bare entities, ...).
What landed: `crates/grue/src/save.rs` (version 2: `render_save`, `decode_save`, `load_text`, `save_game`/`load_game`/`list_saves`, `turn_map`, `SaveError`), `crates/grue/src/statedump.rs` (canonical JSON + the conformance `dump_state`/`encode_value`, shared with yak 3's trace), `scripts/save_fixtures.py`.
Decision: save file text and checks are a line-for-line port (sorted objects/properties, readable printer, `reads_back` via the real reader, same field/duplicate/version checks, parse-before-reset). Queue events are written as plain strings (`"tick"`), as Python keys its queue by plain names.
Decision: save functions take the saves root explicitly (`saves_root()` = `~/.gnusto/saves`): `std::env::set_var` is unsafe (forbidden) so tests cannot redirect HOME.
Decision: history travels as `Vec<Value>`/`Vec<Map>` so a load -> save of any front end's turn record is lossless; `turn_map` builds the TurnRecord shape.
Decision: fixtures live in `crates/grue/tests/save-fixtures/{python,rust}/` (gitignored, regenerated by the gate), not in `tests/fixtures/`, because `world_dump` counts that directory's entries.

#### 2026-12-02T16:58:44Z

*runtime-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2CpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T16:58:44Z

*runtime-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T17:36:29Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:e45c131 (carries f902c9b, 88ff135, e45c131). Re-ran `scripts/check` on that tree: exit 0, Rust grue-test reports 720 passed, and the Python-vs-Rust trace gate reports `trace_conformance: ok`.
