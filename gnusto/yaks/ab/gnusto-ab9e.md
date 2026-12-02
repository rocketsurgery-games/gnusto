---
id: gnusto-ab9e
title: Stable error kinds and an explicit recursion limit
status: shaving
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
