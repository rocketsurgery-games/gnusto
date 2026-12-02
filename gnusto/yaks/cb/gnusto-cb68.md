---
id: gnusto-cb68
title: 'grue-test --trace: golden per-step JSONL trace of every test'
status: shaving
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
