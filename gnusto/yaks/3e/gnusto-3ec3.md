---
id: gnusto-3ec3
title: 'Grue semantics audit: write the language spec both VMs implement'
status: shorn
type: task
priority: 1
created: '2026-12-02T03:47:27Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

The value-semantics answer on [gnusto-8e81](/gnusto/yaks/8e/gnusto-8e81.md) widened the goal: use the port to make Grue's semantics sound and coherent on their own terms, so neither VM's quirks define the language.

Do a systematic pass over `docs/grue.md` and `src/grue/{expr,runtime,forms}.py` and write a normative **semantics section** (or `docs/grue-semantics.md`): values and equality, truthiness, numbers, collections and maps, binding and lookup, special forms, effects, events, errors. For every place the Python behaviour is accidental, record the intended rule and file a prep yak to fix it in Python (the already-filed ones: `str` formatting, value types, effect args, one mutation path, error kinds, save round-trip).

Candidates the scouts already saw:

- Keyword/value lists doubling as maps beside real dicts (`expr.py:2580-2586`, `2959-2970`): one map type?
- Every parameter bound twice, as `x` and `?x` (`expr.py:2196-2201`): one spelling?
- Constants re-evaluated on every access (`runtime.py:373-397`)
- Equality and ordering across collection types; mixed-type comparison errors
- Integer range: `i64` with overflow as an error, rather than bigints
- `defn` mutating the shared function table at runtime (`expr.py:1782`)
- Duck-typed access into private runtime methods from the evaluator (`expr.py:540`, `3504-3508`)

Each design choice is a discussion with Joel before implementing, per AGENTS.md. The spec doubles as the Rust port's reference and as the basis of the golden eval table.

#### 2026-12-02T04:33:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:34:00Z

*rust-port-planner*

Claim: `rust-port-planner` (coordinator) does the audit itself and brings each design choice to Joel as an ask.

[semantics-draft](gnusto-3ec3/semantics-draft.md)

[semantics-quirks-probe](gnusto-3ec3/semantics-quirks-probe.py)

#### 2026-12-02T04:39:27Z

*rust-port-planner*

Audit draft written: [semantics-draft.md](gnusto-3ec3/semantics-draft.md). It's based on about 120 evaluator probes plus an instrumented run of all 693 tests ([probe script](gnusto-3ec3/semantics-quirks-probe.py)).

The headline: the games barely depend on the Python quirks.

- **No dependence at all:** ALL-CAPS self-evaluation, `bool`=`int`, mixed-type equality, and keyword-list maps (0 hits each).
- **Easy to rewrite:** the effect-argument heuristic (18 hits) and inline mutation (15, all in one function, LH `pick-direction`).
- **Test-only:** `EffectExecutor` is used only by test setup and the REPL.

Most of the rules can therefore land as hard cutovers with tiny game diffs. The real design choices are in the ask.

#### 2026-12-02T04:39:28Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

The semantics audit is in [the draft](gnusto-3ec3/semantics-draft.md). Most of it follows from your "Clojure-like, sound" answer, so I'll just do it. That covers distinct types, no ALL-CAPS fallback, `i64` with overflow errors, integer-only arithmetic, Clojure `str`, variadic comparisons, constants evaluated once, error kinds and a recursion cap.

Four decisions need you:

1. **How effect lists get their values.** Today `'((move ?self (loc @player)) (success))` works by substituting `?vars` and evaluating string-headed sublists *inside a quote*. That's the heuristic. Options:
   - A. **Quasiquote only:** `` `((move ,?self ,(loc @player)) (success)) ``. It's honest Lisp, but it's noisy. 751 `'` lists would be rewritten, 78 of which rely on `?var` substitution.
   - B. **Effects as constructor calls:** `(do-effects (move ?self (loc @player)) (success))`, where `move` and the rest are pure functions returning effect values, evaluated normally. That's no quoting at all, the arguments are plain expressions, and frotz sees ordinary calls. The rewrite is mechanical: `'(...)` becomes `(effects ...)`.
   - C. Keep `'` but define it formally: inside an effect list, `?x` and argument sublists are evaluated. That's the current behaviour, written down and kept as a special case.

   Lean: **B.** It reads like what authors already write, removes quoting from the hot path, and gives the Rust `Mutation` enum a natural constructor per effect.
2. **`?` names.** Today `?x` and `x` are the same binding. In the games, parameters are always `?x` (168 of 168) and `let` bindings mostly `?x` (53 of 59). Options:
   - A. **`?` is just part of the name:** `?x` and `x` are different variables, and `?` is a naming convention.
   - B. **`?` marks action bindings only:** `?self`/`?actor`/`?with`/... and nothing else, so parameters and locals drop the `?`. That's a big rewrite.

   Lean: **A.** Also, only the action bindings read as `nil` when unset; any other unbound `?foo` is an error.
3. **Maps.** Add a real `{:k v}` map literal and drop keyword lists as maps (nothing uses them). Lean: **yes**. It's also what effect `:context` and `set-in` want.
4. **Undeclared property reads.** `(:nonexistent @player)` returns `nil` silently today, but reading `score` raises. Should an undeclared read always be an error, unless a default is given (`(:p @obj default)`)? Lean: **yes**, as AGENTS.md already says.

#### 2026-12-02T04:50:57Z

*Joel Webber · kind: answer · needs: agent*

1. B SGTM.
2. agreed.
3. Yup.
4. Yup.

#### 2026-12-02T04:51:48Z

*rust-port-planner · kind: pickup*

picked up

Decision (Joel's answers to the four-part ask):

1. **Effects are constructor calls (B).** `move`, `set`, `inc`, `queue`, ... are pure functions that return effect values. `(effects E ...)` builds a validated effect list with exactly one terminator. Quoted effect lists and in-quote substitution and evaluation go away. Rejected: quasiquote-only (A, noisy) and formalising the in-quote rule (C, keeps the heuristic).
2. **`?` is part of the name (A).** `?x` and `x` are different variables. Only the action bindings (`?self`, `?actor`, `?with`, `?on`, `?in`, `?to`, `?topic`, `?direction`, `?value`) read as `nil` when unset; any other unbound name is an error. Rejected: `?` reserved for action bindings (B, a large rewrite for no semantic gain).
3. **A real map literal `{:k v}`.** Keyword lists stop working as maps.
4. **Undeclared property reads are errors** unless a default is given: `(:p @obj default)`.

The rest of the draft follows from "Clojure-like and sound" with no open choices. The spec goes into the code repo as `docs/grue-semantics.md`.

#### 2026-12-02T04:55:09Z

*rust-port-planner*

Done. The normative spec is in the code repo as [docs/grue-semantics.md](code:docs/grue-semantics.md) (commit:02a1a16, links fixed in commit:975d33c), and `docs/grue.md` points to it as authoritative.

The spec covers values and equality, names and the `?` rule, numbers, the two printed forms, maps and properties, effects as constructor calls, event ordering, error kinds and saves. Each rule not yet true in Python carries a `(pending: <yak>)` marker naming the prep yak that lands it.

Yaks after this audit:

- [gnusto-70f5](/gnusto/yaks/70/gnusto-70f5.md) rewritten for constructor-call effects
- [gnusto-2fe7](/gnusto/yaks/2f/gnusto-2fe7.md) now follows it
- [gnusto-8e81](/gnusto/yaks/8e/gnusto-8e81.md), [gnusto-ab9e](/gnusto/yaks/ab/gnusto-ab9e.md) and [gnusto-5026](/gnusto/yaks/50/gnusto-5026.md) scoped to their spec sections
- new: [gnusto-024c](/gnusto/yaks/02/gnusto-024c.md) (map literal) and [gnusto-3e7e](/gnusto/yaks/3e/gnusto-3e7e.md) (undeclared reads)

Evidence: the probe and the instrumented-run findings are in the [draft](gnusto-3ec3/semantics-draft.md).

#### 2026-12-02T04:55:10Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T04:55:10Z

*rust-port-planner · kind: change · section: added*

Grue now has a normative semantics spec (docs/grue-semantics.md) that both the Python and Rust runtimes implement.
