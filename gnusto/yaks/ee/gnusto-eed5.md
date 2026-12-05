---
id: gnusto-eed5
title: 'frotz: effects analyzer with an exhaustive Mutation match'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:36Z'
parent: gnusto-78c1
depends_on:
- gnusto-94d6
tags:
- rust
---

Port `effects.py` on the `Mutation`/`EngineAction` enums, matched with no `_` arm, so a new effect head is a compile error in the analyzer. This replaces `tests/frotz/test_effects_completeness.py` and the `HANDLED_EFFECT_MUTATIONS` constant; update the "keep frotz in sync" rule in AGENTS.md accordingly.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `static-1` on `rust-port`, in a new library crate `crates/frotz-analysis` (effects analyzer with an exhaustive Mutation match, then the backward analyzer). Evidence: effect analysis and `frotz requires` output identical to Python on every game; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:06:44Z

*static-1*

static-1 start: Sat Dec  5 04:06:44 AM UTC 2026 toplevel /home/joel/src/rs/gnusto/.delta/worktrees/zqrfz5m5rcab/gnusto branch rust-port HEAD b6fc63d

#### 2026-12-05T04:17:23Z

*static-1*

Milestone: crates/frotz-analysis effects.rs ported; Rust output identical to Python on 16 cases + 4 games (lurkinghorror, mini, testgame, zork1; the other game dirs hold no .grue) under scripts/frotz_analysis_fixtures.py; fixtures verified stable across PYTHONHASHSEED 1/7/default. scripts/check running.

Decision: the walker's exhaustive match is on `grue::MutationKind` (the head enum, `Mutation::kind()` is exhaustive over `Mutation`, so a new Mutation variant forces a new kind), because the analyzer is syntactic (walks unevaluated source calls) while `Mutation` holds evaluated values. To also match `Mutation` itself, `writes_of(&Mutation)` states each variant's effect (no `_` arm), and the `every_mutation_agrees` test requires walker and writes_of to agree for every MutationKind (evaluating samples with a real Runtime).
Decision: engine default actions are `EngineAction {Take, Drop, Put, Go}` in frotz-analysis (grue has no such enum); `model_engine_action` matches it with no `_`. They run as 4 world-wide passes (Go, Take, Drop, Put) rather than Python's per-object interleave; per-ref insertion order is identical (take<drop<put) and nothing else observes the difference.
Decision: not ported from state.py/effects.py: `BuiltinRegistry`/`BuiltinSpec`/`BuiltinFunc` (never used by any analyzer; only state.py's own tests), `DomainConstraint`, `PathEffectAnalysis`, `get_one_way_flags`, `to_paths` (used only by explorer.py / domains.py, which are not being ported). `StatePath` is `StateRef::path()` (typed enum is the unified reference).
Decision: fixture JSON sorts every set/map so it is independent of Python's hash order; Python's `{1, True}` set collapse is reproduced (`ValueSet`, `Val::py_eq`).

#### 2026-12-05T04:26:34Z

*static-1*

Summary: crates/frotz-analysis (library) with effects.rs: StateRef (property/location/queue/held), BehaviorRef, EffectAnalysis (modifies, modifies_to, reads, constants, required_args, summary), reducer-first walker with function inlining, exhaustive `match` on grue::MutationKind / EngineAction / Mutation (writes_of), no `_` arms. Evidence: scripts/check green (last run after final edits); effects conformance: 16 synthetic worlds + 4 games (lurkinghorror, mini, testgame, zork1) compared, identical to Python canonical JSON (incl. summary text); `every_mutation_agrees`: 17 mutation calls over all 9 MutationKinds, walker == writes_of(evaluated Mutation). Replaces test_effects_completeness.py for Rust; AGENTS.md (crates list, Effects bullet) and docs/frotz.md updated. Python unchanged.

#### 2026-12-05T04:26:34Z

*static-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJzzCZIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T04:26:34Z

*static-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T04:58:10Z

*rust-port-planner*

Landed (coordinator): merged commit:11c64c6 (with commit:7325015) into `rust-port` as 8e0cc9f, on top of explore-1's and align-1's work. Resolved keep-both conflicts in `.gitignore`, `AGENTS.md`, `scripts/check` and `Cargo.lock`. Re-ran `scripts/check`: exit 0. Effects: 16 cases, 18 mutation calls, 4 games. Requires: 595 goals byte-identical. Traces byte-identical.
