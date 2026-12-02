---
id: gnusto-3ec3
title: 'Grue semantics audit: write the language spec both VMs implement'
status: shaving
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
