---
id: gnusto-24cf
title: Lossless save round-trip
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

`save.py` round-trips are lossy: a keyword inside a list is written as the string `":a"`, `{}` loads as `[]`, and a keyword-led list loads as a dict. Fix the writer and reader so save → load is the identity on every value Grue can hold, with a round-trip test over a played state of each game. Old saves can break (hard cutover).

#### 2026-12-02T09:38:07Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T09:38:09Z

*rust-port-planner*

Claim: worker `save-1` on `main`. Evidence: a round-trip property test (save → load → save is byte-identical, and the state after load equals the state before, by Grue `=`) over a played state of every game plus a value-zoo fixture. Suites green. Judge: coordinator.

#### 2026-12-02T10:16:43Z

*save-1*

Start: worker save-1. date -u: Wed Dec 2 09:40:38 UTC 2026. toplevel: /Users/joel/Library/Application Support/delta/worktrees/n2m35bs7r370/gnusto (branch main).

Audit of save.py at base: values were round-tripped through `_parse_value`, which turns keyword-led lists into dicts and (via `_parse_keyword_list_from_python`) keywords into ":a" strings; floats/functions/unreadable symbols were silently str()'d; queue order was sorted (but process_events iterates dict order, so order is semantic); history `room` written as a bare symbol (breaks on non-symbol text); `:saved` timestamp made the file non-deterministic; files read/written in the locale encoding with newline translation.

Plan: file = `(save :version 2 :game ... :objects (...) :queues (...) [:history ...] [:summaries ...])`, every value written with values.readable and read back with sexpr.parse + expr.quote_to_data (the real reader), no second parser. Atoms are verified to read back to themselves at save time; unstorable values (functions, effects, floats, out-of-i64 ints, symbols like 'nil) raise SaveError rather than being stringified.

#### 2026-12-02T10:35:06Z

*save-1*

Decision: SAVE_VERSION 2, hard cutover. Version 1 files are rejected with a clear "Unsupported save version" error; the version is checked before any other field.
Decision: writer is values.readable, reader is sexpr.parse_all + expr.quote_to_data (the real reader). No second parser. Properties are written as a keyword map `{:k v}`, so keyword-led lists, empty maps and keywords in lists are no longer ambiguous. Writer rejects (SaveError, nothing written) floats, out-of-i64 ints, functions, effects and symbols/keywords/entities the reader would not read back as themselves (e.g. 'nil), instead of str()-ing them.
Decision: the `:saved` timestamp is dropped so save → load → save is byte-identical; list_saves reports file mtime instead. SaveData.saved field removed (nothing outside save.py used it).
Decision: queue order is now written in dict (firing) order, not sorted; docs §7 says queue order is semantic. Loading replaces property dicts' values and clears queues, as before.
Decision: SaveError subclasses EvalError (+ValueError) so the REPL `(load)` reports a bad file as an error. No edit needed in repl.py. No changes outside save.py, tests and docs.
Decision: files are read/written as UTF-8 bytes (write_bytes), so \r\n and non-ASCII in strings survive on any locale.
Decision: load reads and validates the whole file before runtime.reset(), so a bad file leaves the running game untouched.
Milestone: save.py rewritten; tests/grue/test_save.py (value zoo, queue order, score/moves, history/summaries, rejects, per-game played-state round trips for mini/testgame/zork1/lurkinghorror) and tests/gnusto/test_save_harness.py (/save /load /saves slash commands, web socket save/load/list-saves) added; docs/grue-semantics.md §9 (pending marker dropped) and docs/gnusto.md updated. docs/grue.md does not describe the format; left alone.
Friction: I ran `git stash; git stash apply` once by mistake; verified the worktree equalled the stash, only my files were modified, then dropped the stash. No harm to engine-1 (it had no uncommitted edits at that point).

#### 2026-12-02T10:35:29Z

*save-1*

Summary: save → load is now the identity on game state (Grue `=`, and byte-identical re-save). Evidence: `uv run pytest -q` 1272 passed, 6 skipped (base 1226); `uv run grue-test . -q` 720 passed. New tests: tests/grue/test_save.py::{test_value_zoo_round_trips_exactly, test_value_zoo_types_survive_not_just_equality, test_save_load_save_is_byte_identical_for_the_zoo, test_queue_order_and_countdowns_round_trip, test_agent_history_and_summaries_round_trip, test_played_state_round_trips_byte_identically[mini|testgame|zork1|lurkinghorror], ...}; tests/gnusto/test_save_harness.py. Not done: no real-LLM gnusto session was run; the harness paths were exercised via handle_command and the web socket.

#### 2026-12-02T10:35:30Z

*save-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI7XGJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T10:35:30Z

*save-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T10:36:22Z

*rust-port-planner*

Landed (coordinator): fast-forwarded `main` to commit:88ab31d. Re-verified: pytest 1272 passed / 6 skipped, grue-test 720, save tests and harness save tests green.
