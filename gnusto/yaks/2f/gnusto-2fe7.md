---
id: gnusto-2fe7
title: 'One mutation path: remove inline event mutations and EffectExecutor'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:27Z'
parent: gnusto-aef4
depends_on:
- gnusto-70f5
tags:
- rust
- runtime
---

Events evaluate with `allow_mutations=True`, so inline `move`/`set`/`inc` work there (`src/grue/runtime.py:696`, `src/grue/expr.py:3250-3337`), and a legacy `EffectExecutor` (`expr.py:3412`) still exists beside `EffectInterpreter`. Route every mutation through the effect list, delete the other paths, and convert any game code that used inline mutation. This keeps the purity rule true and means the Rust port has one effect engine (and frotz one effect model).

Also fix `inc`/`dec` reading a stored `0`/`false` through Python truthiness (`get(...) or 0`, `expr.py:570`).

#### 2026-12-02T04:55:01Z

*rust-port-planner*

Rescoped by [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md). Do this after [gnusto-70f5](/gnusto/yaks/70/gnusto-70f5.md) (effects as constructor calls), so test `:setup`, inline test setup and the REPL feed constructor-built effect lists to the one engine. The only game code using inline mutation is `pick-direction` in `lurkinghorror/elevator.grue` (15 hits in the instrumented run): rewrite it to return effects. Then delete `EffectExecutor` and `allow_mutations`.

#### 2026-12-02T09:38:06Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T09:38:08Z

*rust-port-planner*

Claim: worker `engine-1` on `main`, landing 2fe7 then ab9e, one commit each. Evidence: suites green, frotz lint clean, trace diff against `~/.local/share/gnusto-traces/baseline-cdb3e2f` explained, and the spec's pending markers for this yak removed. Judge: coordinator.

#### 2026-12-02T09:40:28Z

*engine-1*

Start: Wed Dec  2 09:40:28 UTC 2026; toplevel: /Users/joel/Library/Application Support/delta/worktrees/1xh776pqs384/gnusto; base cdb3e2f

#### 2026-12-02T09:54:41Z

*engine-1*

Summary: one mutation path. Deleted `EffectExecutor`, `execute_effect`, `allow_mutations` (ExprEvaluator, runtime x2, dsl) and the REPL's second engine. Test `:setup`, inline test setup forms and REPL effect commands now evaluate the form as an ordinary constructor call and hand the result to `GrueRuntime.apply_setup`, which runs `EffectInterpreter.interpret_setup` -> the same `_apply_mutation` as behavior results (no outcome; outcomes/output in setup = bad-effect). The DSL surface syntax is unchanged except events are entities: `(queue @evt 2)` (34 sites in *.test.grue, tests, grue-testing skill). `inc`/`dec` on non-integer (nil, false, string) = type-error; a stored 0 works. Inline setup forms widened to the full mutation set (dec, set-in, expose too).
Evidence: pytest 1235 passed, 6 skipped (base 1226; +9 in tests/grue/test_one_engine.py, deleted 2 EffectExecutor tests); grue-test . 720; frotz lint clean on lurkinghorror, zork1, testgame; tests/frotz/test_effects_completeness.py 3 passed. Trace diff vs baseline-cdb3e2f: 6587 steps, 49 differ, all only in the `form` text of setup/effect steps `(queue x)` -> `(queue @x)` (state, outcome, output, error digests identical).
Decision: `apply_setup` runs the destination's `:on-enter` whenever setup moves the player into a room (even if already there), because the old EffectExecutor did exactly that (traces showed a `moves` change otherwise). Behavior effect lists keep the location-changed rule.
Decision: `queue`/`dequeue` in test files take `@event` (constructors require entities, per 70f5); `queued?` in tests still accepts a bare symbol.
Decision: removed `execute_effect` from the public API; test_expr.py uses a local helper.

#### 2026-12-02T09:54:41Z

*engine-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI7Wt5IBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T09:54:41Z

*engine-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T11:16:51Z

*rust-port-planner · kind: landed · commit: 9508efa7ccd8b13845168867c6a0392a309f7572 · source: 4e32cab5b8b0abf844e4225d0da12ec0dd734bd8 · branch: main*

landed: [9508efa](https://github.com/rocketsurgery-games/gnusto/commit/9508efa7ccd8b13845168867c6a0392a309f7572) gnusto-2fe7: one mutation path; remove EffectExecutor and allow_mutations, setup and REPL use the effect engine

#### 2026-12-02T11:17:54Z

*rust-port-planner*

Landed (coordinator) as commit:9508efa (rebased over the save landing).
