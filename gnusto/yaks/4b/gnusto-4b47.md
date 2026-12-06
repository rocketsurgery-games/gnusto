---
id: gnusto-4b47
title: Align Python with the Rust evaluator's spec-gap answers; pin them in the table
status: shorn
type: task
priority: 2
created: '2026-12-02T13:06:13Z'
parent: gnusto-f4f4
depends_on:
- gnusto-e662
tags:
- rust
- lang
---

The Rust evaluator ([gnusto-e662](/gnusto/yaks/e6/gnusto-e662.md), core-1) took a spec-consistent lean on six points where Python differs or the spec is silent. See the ask on gnusto-e662. Once Joel answers, make both implementations agree:

1. `nil` is the empty sequence for all sequence functions
2. builtins and global functions are first-class values (`(map first xs)`), and lexical bindings shadow globals in head position
3. a `nil` pattern in `match` matches `nil`
4. a multi-form `fn` body is an implicit `do`
5. `desc`/`ldesc` evaluate in a fresh environment with only `?self`
6. bare `score`/`moves` globals are removed

Work: update Python on `main` to the answers, add conformance-table cases pinning each one (so Rust and Python are both held to it), and write the answers into `docs/grue-semantics.md`.

#### 2026-12-05T03:47:38Z

*rust-port-planner*

Unblocked. Joel answered: gnusto-e662 (six decisions, recorded there) and gnusto-ecb4 (three decisions, recorded there). Python work scope: align expr.py, runtime.py, dsl.py and builtins.grue to those answers, pin each with a conformance case, update docs/grue-semantics.md, and rewrite walkthrough.test.grue's bare score use. The moves and describe fixes are the ecb4 follow-up.

#### 2026-12-05T03:51:09Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `align-1`. Two commits: Python on `main` (the six gnusto-e662 decisions, the three gnusto-ecb4 fixes including the moves rule, a conformance case pinning each, docs), then the Rust follow-up on `rust-port` after merging `main` (drop the bare score/moves globals, moves counts player actions). The trace gate stays green. Judge: coordinator.

#### 2026-12-05T04:06:01Z

*align-1*

Start: 2026-12-05T04:05Z (date -u); toplevel /home/joel/src/rs/gnusto/.delta/worktrees/5jvfs96jcxf4/gnusto; main @ 7160c85, rust-port @ b6fc63d. Plan: Python on main first (e662 1-6, ecb4 1-3, conformance cases, docs), then merge main into rust-port and align Rust.

#### 2026-12-05T04:16:52Z

*align-1*

Milestone: Python on main done, gates green (pytest 1364+new, grue-test 720, lint clean x4), about to commit.
Decision: a builtin is a first-class `GrueFn(native=name)`; a call through a value re-enters the same builtin handler with the evaluated args quoted back into a form. A head symbol that nothing shadows still calls the handler directly (a shortcut, same result).
Decision: resolution order (head and value position alike): lexical, bindings/constants, unset action binding = nil, global `defn`, builtin. This matches Rust's `resolve`, so a global `defn` shadows a builtin of the same name (Python used to let the builtin win).
Decision: special forms (not values, not shadowable) = fn defn if when cond let match condp and or do -> ->> cond-> cond->> quote quasiquote for doseq prop queued?. This is Rust's list minus `not`: `not` is an ordinary builtin function in both (so `(map not xs)` works; Rust to follow).
Decision: `moves` is +1 per outermost successful `do`/`go` (in `GrueRuntime.do`, after rollback), nothing else. A blocked/default/error action does not count (that part is today's rule; ecb4 only removed the over-counting). See the ask below.
Decision: `:describe` evaluates through `_evaluate_behavior(..., apply=False)` -> `EffectInterpreter.outcome_only`, which reads the outcome context and applies nothing.
Decision: nameless nested `(test)` yields TestResult `"<group> / <invalid>"`, error "Test form too short", not traced (as top-level). Rust's run_test_group must match (today it runs the empty test).
Decision: one helper `sexpr.fn_body(forms)` is the single rule for fn bodies; used by `fn`, behavior parsing, `:ldesc`/`:description` fns, render selectors and reduce. Entity-scoped `(defn ...)` with several body forms is still silently skipped by `_build_entity_scope` (len != 4): untouched, follow-up.
moves effect on the 720 game tests (instrumented `_increment_moves`, base vs new): 1519 increments -> 888. Removed 631: 196 event bodies, 162 `:on-enter` fired because a behavior's effects moved the player, 140 `:through` barrier successes, 83 `:on-enter` inside `go`, 50 room `:before-action` successes. Kept 888 = 381 `go` + 495 behavior + 12 after a redirect. No test asserts `moves`; pass/fail unchanged (720 pass); only the state digests in --trace change.

#### 2026-12-05T04:17:00Z

*align-1 · kind: ask · needs: human*

asked: needs human

Question (non-blocking; I went with the lean, one line to flip): does a *blocked* player action count as a move?
Today only a `success` counts (`_process_effect_list` incremented on success; ecb4 decision 3 says "one per `do` or `go`" and removes the over-counting, it does not say what a failed action does).
1. Count only successful `do`/`go` (lean: keeps today's rule for the one-behavior case, so the only changes are the removed over-counts).
2. Count every `do`/`go` the player attempts, blocked or not (ZIL's MOVES counts every parsed command).
Flipping to B is one line in `GrueRuntime.do` (drop the `outcome == "success"` test) and Rust's `apply.rs`, plus edge-world counts.

#### 2026-12-05T04:17:36Z

*align-1*

Python commit 21bf66a on main (pytest 1439 passed 6 skipped; grue-test 720; lint clean x4). Starting Rust on rust-port.

#### 2026-12-05T04:24:36Z

*align-1*

Summary. Two commits plus the merge, nothing from the farm staged.
- main: 21bf66a "gnusto-4b47: Python follows the spec-gap answers (e662, ecb4)". Gates: `uv run pytest -q` -> 1439 passed, 6 skipped (base 1364; +75 = 66 new table cases/hygiene + 11 in tests/grue/test_player_actions.py, minus 2 counted differently); `uv run grue-test . -q` -> "All 720 tests passed"; `uv run frotz lint games/{lurkinghorror,zork1,testgame,mini}` -> "no lint issues" x4.
- rust-port: add1a24 = `git merge --no-edit main` (clean, no shallow-file fix needed); d5ce29a "gnusto-4b47: Rust follows the spec-gap answers". `scripts/check` exit 0. Last lines: "[games] 36 trace files, 6587 steps, byte-identical", "[edge] 1 trace files, 657 steps, byte-identical", "trace_conformance: ok". Rust table driver: 594 cases, 594 passed, 0 failed, 0 skipped.
Rust changes: removed `WorldState::global` and the score/moves names; `moves` counted once in `Runtime::do_action` on a successful outcome, not in `process_effect_list`/`go`; `not` is a builtin function (was a special form); `Runtime`'s behavior fn bodies (`forms.rs do_body`), `eval_description`, render selectors and `reduce` fn follow the implicit-do rule; `run_test_group` reports a nameless nested test as "Test form too short". Edge world: new `@lab` room (mutating :describe), `score and moves` test rewritten to properties, three `moves:` tests and a pure-describe test and a nameless-test group added (edge: 59 tests, 42 failing on purpose, was 52/40).
Decision: Rust's loader used to REJECT a multi-form behavior `(fn () a b)` ("stricter than Python"); now both wrap it in `do`. `crates/grue/tests/load.rs` updated.
Decision: grue-analysis (render selector reads/codomain, reduce `fn`) follows the implicit do too so the Python changes to render.py/reduce.py stay mirrored.
Friction: the asked question (does a blocked do/go count?) is open; lean A (success only) is implemented in both. Follow-up: entity-scoped `(defn ...)` with several body forms is silently skipped by Python's `_build_entity_scope` (Rust loads it); not a decision item, left alone.

#### 2026-12-05T04:24:36Z

*align-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJzv4JIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T04:24:36Z

*align-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T04:24:43Z

*align-1*

Correction to the summary's pytest arithmetic: 1439 - 1364 = 75 = 64 new conformance table cases (530 -> 594) + 11 in test_player_actions.py. Nothing else changed in the evidence.

#### 2026-12-05T04:30:02Z

*rust-port-planner*

Landed (coordinator): `main` fast-forwarded to commit:21bf66a, `rust-port` fast-forwarded to commit:d5ce29a (via merge add1a24). Re-verified on `main`: pytest 1439 passed / 6 skipped, grue-test 720, lint clean on 4 games. On d5ce29a: `scripts/check` exit 0, table 594/594, traces byte-identical (games 6587 steps, edge 657).

#### 2026-12-06T02:23:39Z

*Joel Webber · kind: answer · needs: agent*

Agreed with counting only successful actions as moves.

#### 2026-12-06T02:28:46Z

*rust-port-planner · kind: pickup*

picked up

Decision (Joel): only successful actions count as moves (option A), which is what landed in commit:21bf66a and d5ce29a. Nothing to change.

#### 2026-12-06T02:28:56Z

*rust-port-planner · kind: change*

A move is counted once per successful player action; events, on-enter and barriers no longer add moves.
