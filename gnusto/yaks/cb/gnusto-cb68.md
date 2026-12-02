---
id: gnusto-cb68
title: 'grue-test --trace: golden per-step JSONL trace of every test'
status: shorn
type: task
priority: 1
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- testing
---

Add a trace mode to the Python `grue-test` that writes one JSON line per step of every test: the action form, outcome, reason, `context`, ordered output effects, `effects_applied`, and a canonical state digest (sorted save-format text, or its hash with the full text on request).

This is the oracle every Rust crate is diffed against. Today `grue-test` assertions are partial (output is matched by substring, `src/grue/test/dsl.py:632`), so passing tests alone would not catch output drift.

## Acceptance

- `grue-test games/ --trace out/` writes one deterministic `.jsonl` per test file; two runs are byte-identical.
- Format documented in `docs/grue.md` (or a `docs/conformance.md`), since the Rust runner must emit the same format.

#### 2026-12-02T04:33:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:33:56Z

*rust-port-planner*

Claim: worker `oracle-1` (Delta subthread), coordinated by `rust-port-planner`.

- **Scope:** `src/grue/test/` (`cli.py`, `harness.py`, `dsl.py`) gets a `--trace DIR` option. A new `docs/conformance.md` documents the format. Python only, on `main`.
- **Out of scope:** any change to Grue semantics or to test outcomes, and any edit to the games.
- **Evidence:** `grue-test games/ --trace A` and `--trace B` produce byte-identical directories (`diff -r`). `grue-test . -q` still passes all 693. Attach one sample `.jsonl` (head) to the yak.
- **Judge:** the coordinator re-runs both commands at landing.

#### 2026-12-02T04:36:02Z

*oracle-1*

Started. date -u: Wed Dec  2 04:35:55 UTC 2026
yaks path: /Users/joel/.local/share/yaks/farms/gnusto-1c3711bf/gnusto/yaks/cb/gnusto-cb68.md
toplevel: /Users/joel/Library/Application Support/delta/worktrees/mjjgrz47yw3y/gnusto (HEAD d6e32c2, main)

#### 2026-12-02T05:04:02Z

*oracle-1*

Evidence: sample trace (first 30 lines of /tmp/A/games/lurkinghorror/elevator.test.jsonl; lines truncated to 420 chars for display, real lines are complete):

{"at":null,"iter":null,"kind":"start","state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":0,"test":"elevator initial state / elevator starts at first floor","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"1","error":null,"form":"(do @elevator-door-1 :examine)","iter":null,"kind":"do","result":{"context":[["object",{"ent":"@elevator-door-1"}],["message","You can't see any such thing."]],"default_action":null,"effects_applied":[],"error":null,"event_name":null,"outcome":"blocked","output":[],"reason":"not-here","redirects":[]},"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step
{"at":"2","failures":[],"form":"(assert (prop? @cs-elevator-room floor 1))","iter":null,"kind":"assert","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":2,"test":"elevator initial state / elevator starts at first floor","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"error":null,"failures":[],"iter":null,"kind":"end","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":3,"test":"elevator initial state / elevator starts at first floor","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"iter":null,"kind":"start","state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":0,"test":"elevator initial state / elevator starts stopped","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"1","error":null,"form":"(do @elevator-door-1 :examine)","iter":null,"kind":"do","result":{"context":[["object",{"ent":"@elevator-door-1"}],["message","You can't see any such thing."]],"default_action":null,"effects_applied":[],"error":null,"event_name":null,"outcome":"blocked","output":[],"reason":"not-here","redirects":[]},"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step
{"at":"2","failures":[],"form":"(assert (prop? @cs-elevator-room stopped true))","iter":null,"kind":"assert","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":2,"test":"elevator initial state / elevator starts stopped","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"error":null,"failures":[],"iter":null,"kind":"end","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":3,"test":"elevator initial state / elevator starts stopped","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"iter":null,"kind":"start","state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":0,"test":"elevator initial state / elevator doors start closed","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"1","error":null,"form":"(do @elevator-door-1 :examine)","iter":null,"kind":"do","result":{"context":[["object",{"ent":"@elevator-door-1"}],["message","You can't see any such thing."]],"default_action":null,"effects_applied":[],"error":null,"event_name":null,"outcome":"blocked","output":[],"reason":"not-here","redirects":[]},"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step
{"at":"2","failures":[],"form":"(assert (no-flag? @elevator-door-1 open))","iter":null,"kind":"assert","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":2,"test":"elevator initial state / elevator doors start closed","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"error":null,"failures":[],"iter":null,"kind":"end","passed":true,"state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":3,"test":"elevator initial state / elevator doors start closed","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"iter":null,"kind":"start","state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":0,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.1","error":null,"form":"(move @player @cs-2nd)","iter":null,"kind":"setup","state_sha256":"8f997e9c7144bcde35673c32c5c904157840368a0578757841a773013af05528","step":1,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.2","error":null,"form":"(move @player @cs-2nd)","iter":null,"kind":"setup","state_sha256":"8f997e9c7144bcde35673c32c5c904157840368a0578757841a773013af05528","step":2,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.3","error":null,"form":"(set @cs-elevator-room :floor 1)","iter":null,"kind":"setup","state_sha256":"8f997e9c7144bcde35673c32c5c904157840368a0578757841a773013af05528","step":3,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.4","error":null,"form":"(set @cs-elevator-room :stopped true)","iter":null,"kind":"setup","state_sha256":"8f997e9c7144bcde35673c32c5c904157840368a0578757841a773013af05528","step":4,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"1","error":null,"form":"(do @down-button :push)","iter":null,"kind":"do","result":{"context":[],"default_action":null,"effects_applied":["set @cs-elevator-room down-buttons = [False, False, True, False]","queue elevator-moves (countdown=1)"],"error":null,"event_name":null,"outcome":"success","output":[{"entity":null,"text":"The down-arrow begins to glow.","type":"narrate"}],"reason":null,"redirects":[]},"state
{"at":"2","failures":[],"form":"(assert (outcome? success))","iter":null,"kind":"assert","passed":true,"state_sha256":"329e14f0db64e658c8929e67dcf66ac1a7bfee61496afabe08ca38121e58babd","step":6,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"3","failures":[],"form":"(assert (queued? elevator-moves))","iter":null,"kind":"assert","passed":true,"state_sha256":"329e14f0db64e658c8929e67dcf66ac1a7bfee61496afabe08ca38121e58babd","step":7,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"error":null,"failures":[],"iter":null,"kind":"end","passed":true,"state_sha256":"329e14f0db64e658c8929e67dcf66ac1a7bfee61496afabe08ca38121e58babd","step":8,"test":"elevator call buttons / push down button calls elevator when elevator not here","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"iter":null,"kind":"start","state_sha256":"e529f79e8792411b30f701112b89592fcd33633fadafa50e980776b7cb609bd2","step":0,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.1","error":null,"form":"(move @player @cs-2nd)","iter":null,"kind":"setup","state_sha256":"8f997e9c7144bcde35673c32c5c904157840368a0578757841a773013af05528","step":1,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.2","error":null,"form":"(move @player @cs-basement)","iter":null,"kind":"setup","state_sha256":"bc5221f0889bad1d01ae3ed0b72fb7d547b40a2a8086c592dfd97e2ab890a417","step":2,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.3","error":null,"form":"(set @cs-elevator-room :floor 0)","iter":null,"kind":"setup","state_sha256":"d185911bd3179c544e314e173c248fc6c06e1edb4f47b805de34a440c658bf67","step":3,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"setup.4","error":null,"form":"(set @cs-elevator-room :stopped true)","iter":null,"kind":"setup","state_sha256":"d185911bd3179c544e314e173c248fc6c06e1edb4f47b805de34a440c658bf67","step":4,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"1","error":null,"form":"(do @up-button :push)","iter":null,"kind":"do","result":{"context":[],"default_action":null,"effects_applied":["queue elevator-door-opens (countdown=1)"],"error":null,"event_name":null,"outcome":"success","output":[{"entity":null,"text":"You push the up-arrow.","type":"narrate"}],"reason":null,"redirects":[]},"state_sha256":"d269f4218ce8f98adaa3ac0879a5bf4b900b3e73cd868c90727ea81c9ebcd7
{"at":"2","failures":[],"form":"(assert (outcome? success))","iter":null,"kind":"assert","passed":true,"state_sha256":"d269f4218ce8f98adaa3ac0879a5bf4b900b3e73cd868c90727ea81c9ebcd712","step":6,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":"3","failures":[],"form":"(assert (queued? elevator-door-opens))","iter":null,"kind":"assert","passed":true,"state_sha256":"d269f4218ce8f98adaa3ac0879a5bf4b900b3e73cd868c90727ea81c9ebcd712","step":7,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}
{"at":null,"error":null,"failures":[],"iter":null,"kind":"end","passed":true,"state_sha256":"d269f4218ce8f98adaa3ac0879a5bf4b900b3e73cd868c90727ea81c9ebcd712","step":8,"test":"elevator call buttons / push up button when elevator already here opens doors","test_file":"games/lurkinghorror/elevator.test.grue"}

#### 2026-12-02T05:04:02Z

*oracle-1*

Decision: value encoding. JSON-native for nil/bool/int/string/list; everything else is a single-key tagged object: {"ent":"@x"} entity, {"kw":"x"} keyword, {"sym":..}, {"float":"1.5"} (repr string), {"tuple":[..]}, {"set":[..]} sorted by canonical JSON, {"map":[[k,v]..]} sorted by key, {"form":"(..)"} unevaluated sexpr as Grue text, {"fn":{params,body}}, {"opaque":Type}.
Decision: entity = string starting with "@". The Python runtime has no entity type (entities are @-prefixed strings), so the encoder tags them; strings vs symbols stay collapsed, as in the runtime. When semantics are cleaned up the trace diff will show it. Only context values and object property values are encoded; fixed-string fields (output text, effects_applied, names) are plain.
Decision: event queue is an ORDERED list of [event, countdown] (not sorted), because queue order is firing order and is semantics. All other maps sorted by key.
Decision: one line per observable step: start, setup (each :setup effect), effect (bare move/set/... body forms), do/go/wait/advance, assert, until (after its body steps, with iteration count; body steps carry `iter`), end. Asserts get lines so the digest/pass status is pinned per step; state_sha256 is after every step. `at` field locates the step (body form / run item / setup index).
Decision: wait/advance record the DSL-returned result AND `turns` = per-turn lists of every fired event's full result, since the DSL result alone drops all but the last event.
Decision: files at DIR/<test path relative to cwd, no ..>.jsonl with .grue -> .jsonl; test_file field uses the same relative POSIX path. Canonical JSON = sort_keys, compact separators, ensure_ascii, "\n" newline forced.
Decision: tracing is an optional TraceWriter passed through run_tests/TestRunner (zero behavior change when absent); new module src/grue/test/trace.py. Group tests are named "GROUP / TEST" in the trace (same as the report).
Friction: a first 'grue-test games/mini' probe hung 15min; games/mini has no tests so it printed 'No test files found' only after... (actually timeout was my shell/uv call; re-run was instant). --trace-full-state is ~100KB/step on lurkinghorror (12MB for kitchen alone), so documented as single-file debugging only.

#### 2026-12-02T05:04:09Z

*oracle-1*

Correction to the Friction line above (I garbled it): the 15-minute hang was one terminal call that ran `grue-test games/mini --trace ... ` (games/mini has no .test.grue, so 'No test files found', exit 1) chained with a heredoc'd `uv run python -`; the likely cause was `uv run python -` reading stdin from the PTY. Not a bug in --trace; re-runs with </dev/null were instant. Other friction: `find_test_files` ignores games without tests silently except a one-line message; BSD sed -i needs a suffix arg (use python for edits).

#### 2026-12-02T05:04:15Z

*oracle-1*

Summary: `grue-test --trace DIR [--trace-full-state]` implemented (src/grue/test/trace.py new; cli.py, dsl.py wired; docs/conformance.md new; mentioned in docs/grue.md, README.md CLI table, grue-testing skill).
Evidence:
- `uv run grue-test games/ --trace /tmp/A` and `/tmp/B` (both: "All 693 tests passed", 35 .jsonl files, 2.1M); `diff -r /tmp/A /tmp/B` -> empty (printed DIFF-EMPTY).
- `uv run grue-test . -q` -> "✓ All 693 tests passed"
- `uv run pytest -q` -> "889 passed, 6 skipped in 15.85s"
- no '/Users' strings in traces (grep -l empty).
Not done: no Rust-side check, no new pytest for trace (determinism covered by diff -r evidence only).

#### 2026-12-02T05:04:16Z

*oracle-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI1a-ZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T05:04:16Z

*oracle-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T05:04:49Z

*rust-port-planner · kind: landed · commit: 8a9d24aa19b5e94672754efd7dfb4e9105f98cad · source: 5df4c082888ecb9001739756b7746f204ba60740 · branch: main*

landed: [8a9d24a](https://github.com/rocketsurgery-games/gnusto/commit/8a9d24aa19b5e94672754efd7dfb4e9105f98cad) gnusto-cb68: grue-test --trace: golden per-step JSONL trace with state digests; docs/conformance.md

#### 2026-12-02T05:05:37Z

*rust-port-planner*

Verified at landing (coordinator): landed as commit:8a9d24a on `main`. Re-ran `grue-test games/ --trace` twice: 693/693 pass both times, 35 files, `diff -r` identical. pytest: 889 passed, 6 skipped. The baseline trace of this commit is saved outside the repo at `~/.local/share/gnusto-traces/baseline-8a9d24a` for diffing the semantic cleanups.
