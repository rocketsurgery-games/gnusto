---
id: gnusto-8e81
title: 'Distinct value types: bool vs int, symbol vs string vs entity'
status: shaving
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
