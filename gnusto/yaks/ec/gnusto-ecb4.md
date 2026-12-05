---
id: gnusto-ecb4
title: grue-test runner and Python-vs-Rust conformance diff
status: shorn
type: task
priority: 1
created: '2026-12-02T03:20:32Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
- gnusto-cb68
tags:
- rust
---

Port the `grue-test` DSL, harness and CLI (`src/grue/test/`, ~1.8k lines) to a `grue-test` binary that emits the same `--trace` JSONL as Python, plus a script that runs both on every game and diffs the traces (the gate for every later merge of `main` into `rust-port`).

## Acceptance

All 693 tests pass under Rust and the traces are identical to Python's. Runtime is measured against Python's 5.2 s.

#### 2026-12-02T13:06:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:38Z

*rust-port-planner*

Claim: worker `runtime-1` on `rust-port`, arc 190e → 6600 → ecb4. The gate: the Rust `grue-test` passes all 720 tests, and its `--trace` output is byte-identical to Python's for every test file (`diff -r`), wired into `scripts/check`. Judge: coordinator.

#### 2026-12-02T13:09:08Z

*runtime-1*

Start: 2026-12-02T13:09:08Z; toplevel: /Users/joel/Library/Application Support/delta/worktrees/89qbd6tjsbz2/gnusto; branch rust-port @ 49284fa (fetched from sibling worktree q73zmx8qy6r6).

#### 2026-12-02T17:02:14Z

*runtime-1*

Plan and Decisions (before coding).
Decision: new crate `crates/grue-test` (lib `grue_test` + bin `grue-test`), as AGENTS.md's crate list already says. Not in `grue`: it depends on clap and sha2, which the embeddable language crate should not. `grue` already exports what it needs (`Runtime`, `dump_state`, `canonical_json`, `encode_value` live in `grue` because the save cross-check shares them).
Decision: the runner is a line-by-line port of dsl.py: same form dispatch, the same quirks that reach a trace (e.g. `not-queued?` does not strip the `@`, so `(not-queued? @x)` is vacuously true; `death?`/`victory?` with no such context key is `None != false`, a failure; `context?`/`prop?` compare with Python's loose `==`: an entity equals the string of its name, `0 == false`, `nil` in `prop?` is the string "nil"). Test-file `defn`s are replayed into each fresh runtime's interpreter (Python shares one function dict across tests).
Decision: world cache: Python reloads the world per test file; Rust loads each world directory once per run and gives each test a fresh `Runtime` over the shared `Game`.
Decision: directory discovery is sorted (Python's glob order is the filesystem's) and skips `target/`, `.git/`, `.venv/`, `node_modules/`; trace output is per file so order never shows in `diff -r`.
Decision: failure message text for malformed tests is kept where it is a plain string, but Python reprs of odd forms are not reproduced; every one of the 720 real tests passes, so failure lists are empty in the traces.
Gate: `scripts/trace_conformance.sh` (Python `uv run grue-test games/ --trace A` vs Rust `grue-test games/ --trace B`, `diff -r A B`), wired into `scripts/check` after `cargo test`.

#### 2026-12-02T17:32:11Z

*runtime-1*

Summary (ecb4 done). Evidence at commit time:
- `scripts/check` exit 0; its last step is the new `scripts/trace_conformance.sh`.
- Rust `grue-test . -q`: `✓ All 720 tests passed` (`grue-test games/ -q` too). Python gives the same.
- Trace diff: `uv run grue-test games/ --trace A` vs `grue-test games/ --trace B`, `diff -r A B`: empty. 36 trace files, 6,587 steps, 2,354,875 bytes, byte-identical (also checked by a checksum over every file).
- Edge-case world (`crates/grue-test/tests/fixtures/edge/`, 52 tests, 40 fail on purpose; 621 trace steps): byte-identical traces and identical printed output and exit status. It covers failing assertions of every predicate, usage errors, setup errors, rollback of actions and events, redirects and loops, vehicles, darkness, CLOCKER countdowns, requeue ordering, unicode, odd `test`/`test-group`/`run`/`until`/`wait` shapes. The gate runs it as a second group.
- Timing (Apple arm64, `grue-test games/ -q`, warm, 720 tests): Python 5.9 s (3 runs: 5.95/5.88/5.94) vs Rust 0.07-0.08 s (release; 0.21 s the first run): about 75x. With `--trace`: Python 7.9 s vs Rust 1.06 s (state dump + SHA-256 after every step). Rust debug builds are slower; the gate builds `--release`.
What landed: `crates/grue-test` (lib `grue_test` + bin `grue-test`): `dsl.rs` (port of dsl.py: `Runner`, every body form and predicate, groups, `defn`/`def`), `trace.rs` (port of trace.py), `cli.rs` (port of cli.py; clap CLI with the same options), 3 CLI tests, `scripts/trace_conformance.sh`.
Decision: new crate `crates/grue-test` rather than a bin in `grue` (clap and sha2 stay out of the embeddable crate); `Runtime::with_names` lets each test's runtime read the test file's interner.
Decision: discovery is sorted and skips `target`, `.git`, `.venv`, `node_modules`, `__pycache__` and `fixtures` directories (the grue-syntax fixtures dir holds copies of every game's tests and made Python's `grue-test .` report 1,440; a directory named `fixtures` is skipped, name it explicitly to run it).
Decision: the conformance script compares the printed output as a set of per-suite blocks, because Python walks the directory in filesystem order and Rust in sorted order (traces are per file and are compared as bytes, `diff -r`). Nothing is filtered in the trace diff.
Decision: the edge world's tests avoid two Python behaviours recorded below (so the diff can run), and `prop?`/`context?` with a list or map form compare as never-equal (Python compares an unevaluated SList to a value).
Decision: message text of malformed-test failures that embeds Python reprs (`Symbol(quote)`, `[Symbol(a), ...]`) is not reproduced; those messages only appear in failure lists of tests that fail, and every real test passes. Messages that embed text the runtime owns were matched anyway (declared-property list, setup message).
Python bugs found while diffing (asks on this yak): (1) a bare `(test)` nested in a `test-group` crashes the whole file with a host `IndexError` (`dsl.py:1023`), Rust reports the nested test as an error and continues; (2) a `:describe` behavior is evaluated through `_evaluate_behavior`, which applies its effect list: `get_room_description` on a room with `:describe` increments the player's `moves` (a query that mutates; Rust evaluates it purely); (3) `:on-enter` success counts a move in `_process_effect_list` and again in `_do_go`: one `go` into a room with a succeeding `:on-enter` adds 4 moves in Python (go 1, on-enter 1, plus two more through the room's `:describe`/effects path above: measured 4); Rust matches the first two (2 moves) and not the `:describe` one.

#### 2026-12-02T17:32:12Z

*runtime-1 · kind: ask · needs: human*

asked: needs human

Python bugs the Rust port deliberately does NOT copy, found while writing the edge-case diff (nothing in the 720 real tests hits them, so the traces are identical anyway). Lean on each, one line to flip:
1. `(test)` with no name nested in a `(test-group ...)` crashes the whole test file in Python with a host `IndexError` (dsl.py:1023 `test_form[1]`; the rule is "no host exception is a Grue error"). Lean: fix Python to report it as a test error like a top-level `(test)` ("Test form too short"), as Rust does.
2. `get_room_description` / `get_object_fdesc` evaluate a `:describe` behavior through `_evaluate_behavior`, which APPLIES its effect list (a query that mutates the world: a `:describe` that increments `moves` would change state every time a room is described; a bare `(room-description)` assert in a test would change the state digest). Lean: describing is pure; Python should evaluate the behavior without applying (Rust does). No game's :describe has mutations today, so this is latent.
3. `moves` is counted twice for one `go` into a room whose `:on-enter` succeeds (`_do_go` increments, then the on-enter result goes through `_process_effect_list`, which increments again on success). Rust matches Python here (the edge world pins it: 2 moves), so this is a language-rule question: lean that a movement counts one move, and `:on-enter` is not a separate action. If you agree, fix Python first and Rust follows with a one-line change in `apply.rs`.

#### 2026-12-02T17:32:12Z

*runtime-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2CpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T17:32:12Z

*runtime-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T17:32:36Z

*runtime-1*

Correction to item 3 of the ask above (I had measured it sloppily). `moves` is incremented by EVERY behavior effect list that ends in `success` (`_process_effect_list`), not just the movement: one `go north` in the edge world counts 3 moves in Python (the hall's succeeding `:before-action`, the move itself in `_do_go`, and the attic's succeeding `:on-enter`), and one `go south` through a `:through` barrier also counts 3 (`:before-action`, the barrier's success, the move). Rust gives the same numbers (the edge traces are byte-identical and pin them; checked: `(= moves 3)` passes in both for both). So this is not a Python-vs-Rust difference, it is a language-rule question: lean that `moves` counts player actions (one per `do`), not behavior successes; flipping it means changing `_process_effect_list`/`_do_go` in Python first. Item 2's `moves` increment through `room-description` is the same mechanism (1 move per `:describe` evaluation).

#### 2026-12-02T17:36:29Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:e45c131 (carries f902c9b, 88ff135, e45c131). Re-ran `scripts/check` on that tree: exit 0, Rust grue-test reports 720 passed, and the Python-vs-Rust trace gate reports `trace_conformance: ok`.

#### 2026-12-05T03:40:03Z

*Joel Webber · kind: answer · needs: agent*

All sounds reasonable to me. Those seem like straightforward bugs.

#### 2026-12-05T03:46:30Z

*delta:Plan porting gnusto engine to Rust · kind: pickup*

picked up

Decision (Joel's answers): (1) fix Python: a bare (test) in a test-group reports a test error, not a host IndexError. (2) fix Python: :describe is pure (evaluated without applying effects), as Rust does. (3) moves counts PLAYER ACTIONS (one per do/go), not behavior successes; :on-enter and behavior-level successes do not count. Order: Python first on main (dsl.py, _process_effect_list/_do_go), then Rust follows in apply.rs and the edge world's pinned move counts are updated in the same change.

#### 2026-12-05T03:47:38Z

*rust-port-planner*

Decisions (Joel, 2026-12-05: "All sounds reasonable to me. Those seem like straightforward bugs."):

1. **Fix Python.** A nameless `(test)` inside a `test-group` reports a test error ("Test form too short"), not a host `IndexError`.
2. **Fix Python.** `:describe` is pure. It is evaluated without applying its effect list. This matches Rust.
3. **`moves` counts player actions**, one per `do` or `go`. `:on-enter`, `:before-action` and behaviour-level successes do not count. Python changes first, in `_process_effect_list` and `_do_go`. Rust follows in `apply.rs`, and the edge world's pinned move counts change in the same change.

Python changes land in [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md) and its follow-up. Rust follows on `rust-port`.
