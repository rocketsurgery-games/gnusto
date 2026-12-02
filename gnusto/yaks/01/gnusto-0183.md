---
id: gnusto-0183
title: 'grue: effect interpreter and the Mutation enum'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:31Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-70f5
- gnusto-2fe7
tags:
- rust
---

Port `EffectInterpreter` (`expr.py:335-631`): terminator validation (exactly one), ordered application of mutations, output-effect collection, terminator kwargs → `context`. Effect heads parse into `enum Mutation` once; there is no string matching downstream.

#### 2026-12-02T11:18:38Z

*rust-port-planner*

Scope note (coordinator): port `src/grue/effects.py` (typed effect and outcome values, `MutationKind`, `(effects ...)` validation) as a Rust `enum Mutation` and outcome types. Application to state belongs to the runtime yak; this yak covers construction and validation. Acceptance: the `effects/` cases in the conformance table.

#### 2026-12-02T11:18:41Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:43Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.

#### 2026-12-02T12:59:24Z

*core-1*

Start 2026-12-02T12:59:23Z; toplevel /Users/joel/Library/Application Support/delta/worktrees/mwkp8p0245db/gnusto; branch rust-port @ 616682b (f217=445ec38, e662=616682b). Plan: crates/grue/src/effects.rs (enum Effect{Mutation,Output,Outcome}, enum Mutation + MutationKind, Output, Outcome, EffectList with exactly-one-outcome invariant, build_effects/flatten/as_effect_list), two new Value variants (Effect, EffectList), constructors as native builtins in builtins/effects.rs, conformance PENDING list emptied.
