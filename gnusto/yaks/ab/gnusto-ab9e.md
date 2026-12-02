---
id: gnusto-ab9e
title: Stable error kinds and an explicit recursion limit
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:27Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

Engine errors are a mix of `EvalError`, `ValueError` and arbitrary Python exceptions whose text ends up in results; deep recursion surfaces as a caught `RecursionError` (`src/grue/runtime.py:1070`). Give errors a small closed set of kinds (undeclared property, type error, arity, unbound symbol, recursion limit, ...) with messages the runtime owns, and an explicit call-depth limit. The Rust port matches the kinds rather than CPython's exception text, and the golden table records kinds.

#### 2026-12-02T04:55:06Z

*rust-port-planner*

Also owns evaluate-once constants (spec §2): top-level `def` evaluated once at load, in order, instead of on every read (80 reads in the test run). Error kinds are listed in spec §8.

#### 2026-12-02T09:38:06Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T09:38:08Z

*rust-port-planner*

Claim: worker `engine-1` on `main`, landing 2fe7 then ab9e, one commit each. Evidence: suites green, frotz lint clean, trace diff against `~/.local/share/gnusto-traces/baseline-cdb3e2f` explained, and the spec's pending markers for this yak removed. Judge: coordinator.

#### 2026-12-02T09:40:29Z

*engine-1*

Start (queued behind 2fe7): Wed Dec  2 09:40:29 UTC 2026; toplevel: /Users/joel/Library/Application Support/delta/worktrees/1xh776pqs384/gnusto; base cdb3e2f

#### 2026-12-02T09:58:18Z

*engine-1*

Milestone 0: yak 1 landed as 4e32cab. Starting 2: audit of raise sites/EvalError usages done; design = GrueError root with ClassVar kind, one subclass per spec kind, ActionResult.error_kind, trace error field = kind, depth counter in call_fn + high python recursion limit, constants evaluated in GrueRuntime.__init__ in definition order, @name checked against world (unknown-entity).

#### 2026-12-02T10:40:25Z

*engine-1*

Design (survey done, before coding):
- Decision: keep the root class name `EvalError` (tests/grue/test_save.py, owned by save-1, imports it) but make it kind-bearing: `EvalError.kind` is a ClassVar, one subclass per spec kind, and `EvalError` itself can no longer be raised bare. The 126 `raise EvalError("...")` sites become specific classes.
- Decision: special-form shape errors fold into the closed set: wrong count = `arity`, wrong piece type = `type-error`; calling a non-function / evaluating `()` = `type-error`; `Unknown function` = `unbound`. The table kinds `syntax-error` and `eval-error` go away; `div-zero` is renamed `div-by-zero` (spec).
- Decision: a redirect loop / too many redirects is `recursion-limit`; a malformed redirect action, a body that is not an effect list, or a missing body is `bad-effect`.
- Decision: REPL usage errors (`ReplError(EvalError)`, kind `repl-error`) are front-end only, outside spec section 8, because the save test needs `EvalError`.
- `@name` unknown -> `unknown-entity` via `WorldState.has_entity` (rooms, objects, events, and the engine pseudo-entity `@movement`). Game code that referenced undefined entities (`@key-1..4`, `@maint-descend`) is fixed.

#### 2026-12-02T11:07:17Z

*engine-1*

Milestone 1 (errors + unknown-entity + constants + depth cap implemented, suites green except still to do: lint unknown-entity, new pytest file, docs, trace diff). Decision: three game fixes forced by the unknown-entity rule: (1) alchemy.grue `:unlock` had a dead branch `(= ?tool @key-1..4)` for objects that do not exist (only the ZIL source has them); removed it - behaviour unchanged (such a tool already fell through to "You'll need a key."); (2) maintenance-man.grue queued `@maint-descend`, a ZIL routine name, not an event; the real MAINT-DESCENDS also queues I-MAINT-ATTACK but the Grue branch already ends with the narration only and `maint-attack` is queued elsewhere, so I dropped the dangling `(queue @maint-descend)` (it was `queue_event` of a name with no handler, i.e. a no-op that fired nothing); (3) urchins.test gave `@flashlight` (undefined) to the urchin; now gives `@carton`, an existing takeable object, same assertion. Two tests files declare entities they referenced (test_grue_runtime.py x4).

#### 2026-12-02T11:16:17Z

*engine-1*

Summary: closed set of error kinds, explicit recursion cap, constants evaluated once.
- errors.py: one hierarchy, `EvalError` abstract (raising it bare is a TypeError), `kind` ClassVar on one subclass per spec kind (unbound, unknown-entity, type-error, arity, undeclared-property, bad-effect, div-by-zero, overflow, recursion-limit, index; `SExprError.kind = parse-error`; `UsageError` kind `usage` for REPL/test-DSL usage mistakes, outside the language). All 126 `raise EvalError` in expr.py, effects.py, repl.py, dsl.py are typed. `ActionResult.error_kind`; runtime builds error outcomes only through `error_result`, and catches `EvalError`/`RecursionError` only (no `except Exception` left in runtime.py). Trace `error` fields carry the kind (+ `usage`, `internal`); docs/conformance.md and trace.py updated.
- Host exceptions: a differential fuzz of every builtin x 22 atoms (76,890 calls) and of special forms x malformed shapes (106,018) found 37 raw `TypeError/ValueError` sites (unhashable list/fn into world lookups, `range` step 0, bool as index). Fixed with `_entity_arg` (entity-or-nil, else type-error), `is_int` for indexes/range, property-name check in `prop`. Both fuzzes now report 0 (scripts are throwaway, /tmp).
- unknown-entity: `@name` checked against `WorldState.has_entity` (rooms, objects, events, engine `@movement`). The 3 `:self-evaluating-names` quirks are flipped and the tag retired (13 `entity/*` cases). `frotz lint` has `lint_entity_refs` (error when evaluated, warning in quoted data); it caught the old bugs when I reintroduced them. 
- Depth: `MAX_CALL_DEPTH = 1000` counted in `ExprEvaluator.call_fn` (the 1001st active call raises); `sys.setrecursionlimit(200_000)` so Python never trips first; a `RecursionError` that still happens (deeply nested expression) becomes recursion-limit. Checked via map/reduce/some/for/threading/let recursion (all hit our cap, not Python's) and a 20,000-deep nested expression (fine). `functools.partial` removed from the constructor dispatch (C frames).
- Constants: `GrueRuntime._init_constants` evaluates each top-level `def` once at load in `world.definitions` order against only earlier defs/defns (forward ref = unbound at load); `get_global` returns the stored value; `reset` re-runs it once.
- Conformance: driver maps by `kind` only (class/regex table deleted); kinds renamed (div-zero -> div-by-zero; syntax-error -> arity for shape counts / type-error for piece types; eval-error -> type-error/index). New cases: entity/ x13, errors/ x19, recursion/ x8, const/ x7 + fixtures effects-world, world-consts, world-deep. Table now 531 cases.
Evidence: pytest 1318 passed, 6 skipped (base 1226 at cdb3e2f; 1235 after yak 1). grue-test . 720. frotz lint clean on lurkinghorror, zork1, testgame, mini. test_effects_completeness 3 passed. Trace diff vs baseline-cdb3e2f (includes yak 1): 6587 steps, 58 differ: 53 `form` text (49 are yak 1's `(queue x)` -> `(queue @x)`; 4 are the alchemy/urchins test edits below), 5 digest/result in those 2 tests. No outcome/output/error/state difference in any other step.
Decision: keep `EvalError` as the root name (save-1's test imports it) but abstract; the front-end `UsageError` kind `usage` is outside spec section 8.
Decision: special-form shape errors fold into the closed set (count -> arity, piece type / call a non-function / `()` -> type-error); `Unknown function` -> `unbound`.
Decision: redirect loop / too-many-redirects -> recursion-limit; malformed redirect action / missing body / non-effect-list body -> bad-effect.
Decision: `@movement` is an engine entity (values.ENGINE_ENTITIES), the target of `(redirect @movement :go ...)`; nothing else is implicit.
Decision: game fixes forced by the new rule: alchemy.grue dropped a dead `(= ?tool @key-1..4)` branch (objects exist only in the ZIL; such a tool already fell through to "You'll need a key."); maintenance-man.grue dropped `(queue @maint-descend)` (a ZIL routine name; queued a name with no handler = no-op); alchemy.test now unlocks with `@keyring`, urchins.test gives `@carton` (both were moving/using the undefined `@key-1`/`@flashlight`, i.e. silently no-op setup). Four tests in test_grue_runtime.py now define the entities they reference.
Decision: lint covers quoted entity lists as warnings (data), evaluated refs as errors; object `:properties` values are data, not scanned.
Friction: terminal-wrapped long lines made the codemod-style edits fragile; resolved by script + exact-match asserts.

#### 2026-12-02T11:16:18Z

*engine-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI7Wt5IBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T11:16:18Z

*engine-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T11:16:53Z

*rust-port-planner · kind: landed · commit: 9141631ddedef34af7c098e8a00c3f9fe69b15f5 · source: 876727e99a794ba78becb990ecd89abd001a153f · branch: main*

landed: [9141631](https://github.com/rocketsurgery-games/gnusto/commit/9141631ddedef34af7c098e8a00c3f9fe69b15f5) gnusto-ab9e: stable error kinds, call-depth cap of 1000, constants evaluated once at load, unknown-entity

#### 2026-12-02T11:17:55Z

*rust-port-planner*

Landed (coordinator) as commit:9141631. Re-verified on main: pytest 1364 passed / 6 skipped, grue-test 720, frotz lint clean on all 4 games. Merged into rust-port (bcd7b2a), gate green. New baseline: `~/.local/share/gnusto-traces/baseline-9141631`.
