---
id: gnusto-01b9
title: zilch (ZIL to Grue converter) in Rust
status: shaving
type: task
priority: 4
created: '2026-12-02T03:20:42Z'
parent: gnusto-6d07
depends_on:
- gnusto-91f3
tags:
- rust
---

Port `src/zil/*` and `src/grue/converter.py` (independent of the evaluator); `tests/zil` (86) and `test_grue_converter.py` become golden pairs. Whether to port it at all is an open question (see its ask).

#### 2026-12-02T03:21:40Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Should zilch be ported at all? It's an authoring tool used once per game conversion, independent of the evaluator, and conversions are now mostly done by agents following the `translate-zil` skill. Options:

- A. Port it, as filed.
- B. Leave it in Python as a standalone script after cutover.
- C. Delete it at cutover.

Lean: **C**, unless you still run it on new games. If you do, B.

#### 2026-12-02T03:31:25Z

*Joel Webber · kind: answer · needs: agent*

I'd actually like to port it. It may be quite some time before we've done all the ports we want to. And a future version might want to rely on Rust constructs from the VM or parser.

#### 2026-12-02T03:46:50Z

*rust-port-planner · kind: pickup*

picked up

Decision: port zilch. Ports will carry on long after cutover, and a future zilch may reuse the Rust reader and VM. It stays in Python until this yak lands, and cutover now depends on it.

#### 2026-12-02T11:18:39Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:43Z

*rust-port-planner*

Claim: worker `zilch-1` on `rust-port`, in a new `crates/zilch` crate only. Evidence: `scripts/check` green; Rust zilch output byte-identical to Python `zilch --stdout` on every ZIL source tree available (tests/zil fixtures plus any game `source/` dirs); `tests/zil` cases ported. Judge: coordinator.

#### 2026-12-02T11:20:57Z

*zilch-1*

Start: 2026-12-02T11:20Z (date -u: Wed Dec 2 11:20:41 UTC 2026). Toplevel: /Users/joel/Library/Application Support/delta/worktrees/4tjga7cj3apb/gnusto. Branch rust-port fetched from sibling worktree mwkp8p0245db, HEAD bcd7b2a.

#### 2026-12-02T12:48:03Z

*zilch-1*

Milestone (2026-12-02 ~12:55Z): crates/zilch builds and passes clippy -D warnings. Tokenizer, parser, extractor, loader, converter and the clap CLI are ported. scripts/zilch_fixtures.py writes 72 gitignored fixtures: 4 game trees (amfv, enchanter, lurkinghorror, zork1), their 57 single .zil files, and 11 hand-written trees in crates/zilch/tests/trees/. The conformance test is byte-identical on all of them, with `-d` also compared on 15 trees. I checked it can fail by corrupting one fixture.

Decision: exit order. Python's `DIRECTION_PROPERTIES` is a `set`, so the order of a room's exits changes with PYTHONHASHSEED (two runs on amfv differed). Rust emits the literal's order (north south east west ne nw se sw up down in out). scripts/zilch_fixtures.py pins Python to the same order by replacing the set with a list at runtime, without touching src/.
Decision: current syntax. Python's barrier objects emit `:through (cond (true (success)))`, which no longer loads (`Expected 'fn' or symbol after :through`). Rust emits `:through (fn () (success))`. This is the only old Grue syntax in converter.py. It emits no quoted effect lists, `:reason` or `((k v))` contexts. The conformance test rewrites that line in Python's expected output, and I loaded the converted Lurking Horror in Python's load_grue to check it parses.
Decision: Python hangs forever on stray `>` or `)` and on an unterminated `;<...` comment. Rust returns a parse error. Python's own behaviour is unchanged.
