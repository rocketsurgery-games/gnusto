---
id: gnusto-8e81
title: 'Distinct value types: bool vs int, symbol vs string vs entity'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:26Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Python's type model leaks into Grue equality and arithmetic:

- `bool` is an `int`: `(= 1 true)` is true, `(+ true 1)` is 2 (`src/grue/expr.py:1382-1412`). Mixed-type `<` raises a raw `TypeError`.
- Quoted symbols, strings and entity refs are all `str`: `(= 'foo "foo")` is true, an entity is any string starting with `@`, and unknown `@x` or ALL-CAPS symbols evaluate to themselves (`expr.py:65-85`, `1166-1169`).

Decide the intended semantics (lean: Clojure-like, `true` ≠ `1`, arithmetic on bools is an error, entity is its own value type, symbol ≠ string, unknown bare symbols are an error except `@entity`), make the Python runtime follow them, and fix the games. Needs a design discussion before implementing.

#### 2026-12-02T03:21:40Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Which value semantics should Grue have? Today they're CPython's:

- `(= 1 true)` is true and `(+ true 1)` is 2.
- `(= 'foo "foo")` is true.
- An entity is any string starting with `@`.
- An unknown bare `FOO` or `@foo` symbol evaluates to itself.

Lean (Clojure-like):

- `true` ≠ `1`, and arithmetic on bools is an error.
- An entity is its own value type, equal only to the same entity.
- A symbol ≠ a string.
- An unknown bare symbol is an unbound-symbol error. `@entity` literals stay self-evaluating.

Before changing anything I'd grep the games for code that relies on the current behaviour, ALL-CAPS self-evaluation in converted ZIL especially. Which of these do you want, and is the self-evaluating ALL-CAPS fallback something converted games still need?

#### 2026-12-02T03:43:32Z

*Joel Webber · kind: answer · needs: agent*

Oh yes, please. That was one of the things driving me nuts about the python code. It's far too easy to let one VM rely implicitly on another's quirks. Let's use this opportunity to shore up the language and runtime semantics into something more sound and coherent.

#### 2026-12-02T03:46:49Z

*rust-port-planner · kind: pickup*

picked up

Decision: Clojure-like value semantics, and more broadly, take the port as the chance to make the language sound on its own terms, not shaped by either VM.

- `true` ≠ `1`, and arithmetic on bools is an error.
- An entity is its own value type, equal only to the same entity.
- A symbol ≠ a string.
- An unknown bare symbol is an unbound-symbol error. `@entity` literals stay self-evaluating.

First step when picked up: grep the games for code that relies on the old behaviour (ALL-CAPS self-evaluation in converted ZIL especially), and fix it in the same change. The wider audit is [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md).

#### 2026-12-02T04:55:04Z

*rust-port-planner*

Scope, per [docs/grue-semantics.md](code:docs/grue-semantics.md) §1-§3: distinct types in `=`; integer-only arithmetic and ordering; variadic `=`/`<`/...; `not=`; no ALL-CAPS self-evaluation (0 game hits); `?x` distinct from `x`, with only the action bindings defaulting to `nil`; `i64` overflow as an error. Two expected game touch-points: `(= ?level 'warm)` in `lurkinghorror/kitchen.grue` (the `:symbol` param must arrive as a symbol), and `(= ?verb "go")` in LH (check what type `?verb` carries). Drop the pending markers in the spec as each lands.

#### 2026-12-02T05:28:18Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:38Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:40Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a

#### 2026-12-02T06:14:41Z

*values-1*

Decision: entity = `grue.values.Entity`, a `str` subclass (`__slots__=()`), created wherever an `@name` is read (reader literal, `expect_symbol` in forms.py, quote_to_data, save loader). Rejected a standalone frozen class: every name-keyed table (world dicts, GameState, saves, frotz domains, JSON) uses plain names and would need wrapping at ~190 sites; with a str subclass they keep working and Python `==` stays name equality internally. The *language* `=` is `values_equal` (type-strict), so `(= @door "@door")` is false.
Decision: quoted symbols become `sexpr.Symbol` (already an AST type, equal only to Symbols). `'@x` and `@x` are Entities; `'nil` is nil.
Decision: `?` is part of the name. params/let/for/match bindings keyed by exact spelling; `GrueFn.params`/`GrueBehavior.params`/`param_types` keep the `?`. Action bindings (?self ?actor ?with ?on ?in ?to ?topic ?direction ?value) read nil when unset; any other unbound name is `unbound`.
Decision: typed behavior params are coerced at the action boundary (`GrueRuntime.do`): `:symbol` -> Symbol, `:string` -> str (so `(do @pc :login xyzzy)` still works), `@names` -> Entity. One place where the text/LLM interface (strings) meets the typed language.
Decision: type errors / overflow are small EvalError subclasses (GrueTypeError, GrueOverflowError); the table driver maps by class. gnusto-ab9e generalizes error kinds.

#### 2026-12-02T06:52:19Z

*values-1*

Done (commit follows). Evidence, on the final tree:
- `uv run pytest -q`: 1043 passed, 6 skipped (base 970/6; +73 = the new eval-table cases and tests/grue/test_values.py).
- `uv run grue-test . -q`: All 720 tests passed.
- `uv run frotz lint games/lurkinghorror` and `games/zork1`: no lint issues (identical to base). `frotz reach` / `analyze` smoke runs give the same result as base.
- Golden trace diff vs baseline-585a54a (6587 steps; compared against a full-state trace of HEAD so state is diffed field by field, not just by digest). Every difference, explained:
  1. `state/objects/@mummified-hand/properties/last-pointed-room`: `"nil"` (string) -> `null`. 4481 steps (+ the state digest of those steps). LH's `:last-pointed-room nil` property list used to turn the symbol `nil` into the *string* "nil" (the `:symbols-are-strings` quirk); it is now a real nil. The only reader, lair.grue:920 `(not (= (loc @player) (:last-pointed-room ...)))`, is true either way (a room is never equal to nil or to "nil"). Behaviour unchanged.
  2. `context` value `(death true)` / `(victory true)`: `"True"` (string) -> `true` (bool). 7 steps. Context values used to be stringified through `str(val)` for non-expression literals; they are now evaluated, so `true` is a boolean. The runtime's death/victory detection and the harness's `(death? ...)` accept exactly `true` now (the `"True"`/`"true"` string shims are gone).
  No outcome, output text, effects, redirects or event firing changed on any step. Entities need no trace change: the encoder now tags real `Entity` values instead of `@`-strings, producing identical JSON.
- Game edits (same commit): 6 comparisons that matched an entity against a string, `(= ?target "@menu-box")` etc. in lurkinghorror/terminal-room.grue and alchemy.grue, now compare with the entity `@menu-box`. Nothing else in the games changed: no ALL-CAPS self-evaluation, no bool=int, no mixed ordering (0 hits, as the audit said). `?verb`/direction `?target` stay strings (the runtime passes verbs and directions as text) so `(= ?verb "go")` is unchanged. kitchen.grue `(= ?level 'warm)` works because `:symbol` params arrive as symbols (`do` coerces at the action boundary); `(do @pc :login xyzzy)` still gives `:string` params a string.
- Conformance table: flipped every `:bool-is-int`, `:symbols-are-strings`, `:python-type-error`, `:bigint` case and dropped those tags; added cases for variadic `=`/`not=`/ordering, type errors, `i64` overflow (add/sub/mul/negate/div, read-time literal range), `?x` vs `x`, unset action bindings. Kept `:str-uses-python` (gnusto-5026) and `:self-evaluating-names` for the `@unknown` cases only (gnusto-ab9e: unknown-entity).
Spec: dropped the five `(pending: gnusto-8e81)` markers in docs/grue-semantics.md. Docs: docs/grue.md, docs/conformance.md, tests/conformance/README.md and the translate-zil skill (new "Value types" section).
Follow-ups (not done, other yaks): `@unknown` entities still evaluate to themselves (gnusto-ab9e); EffectInterpreter still does the in-quote `?var` substitution/evaluation (gnusto-70f5), adapted to Symbol/Entity but not removed; `str`/`join` still use Python formatting (gnusto-5026, next).

#### 2026-12-02T06:52:20Z

*values-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI21mpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T06:52:20Z

*values-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T07:35:21Z

*rust-port-planner*

Landed (coordinator): fast-forwarded `main` to commit:55d398b (8e81 commit:15ddefe, 5026 commit:e751718, 024c commit:61b867a, 3e7e commit:55d398b). Re-verified: pytest 1165 passed / 6 skipped, grue-test 720, frotz lint clean on LH, Zork and testgame. New trace baseline: `~/.local/share/gnusto-traces/baseline-55d398b`.
