---
id: gnusto-94d6
title: 'grue-analysis: partial evaluator (reduce)'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:34Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/reduce.py`. frotz's effect analyzer runs it first, so its output shape matters; `test_reduce.py` (54) becomes golden input/output pairs.

#### 2026-12-02T13:06:35Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:39Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.

#### 2026-12-02T13:14:09Z

*analysis-1*

Start: Wed Dec  2 13:14:09 UTC 2026 in /Users/joel/Library/Application Support/delta/worktrees/19ryhw35t2x8/gnusto, branch rust-port at 49284fa.
Plan: crates/grue-analysis, src/reduce.rs; Reducer owns a clone of the world interner (outputs resolve through Reducer::names). Golden: scripts/analysis_fixtures.py dumps the test_reduce cases (input defs/expr/max_depth -> to_string + stats) plus every behavior/event/function body reduced for every game.

#### 2026-12-02T14:10:18Z

*analysis-1*

Decision: Reducer stays on the grue crate's GrueWorld/Expr with a private clone of world.names (new symbols like `nil`/`if` interned there); callers print via Reducer::names()/to_string or Reduction::text. No change to crates/grue.
Decision: Python quirks are kept bit for bit because frotz's analysis depends on the output: params bound under their written name (a real game's `(defn f (?x))` binds `?x`, refs look up `x`, so game calls inline with free params); inlined body sees caller bindings; `(if c a 0)`/`""`/`()`/false-else = no else (Python truthiness); static `=` uses Python == (1 equals true); `fn` and cond clauses keep only first body form; recursion is cut after 2 nested inlines. Each is pinned by a `quirk:` golden case and documented in the module doc.
Evidence: scripts/analysis_fixtures.py (wired into scripts/check, gitignored fixtures) -> 74 hand-written golden cases (every test_reduce.py case + 20 quirks) and 1032 real bodies (behaviors, events, defaults, defns, victory, defeat) across 4 games (lurkinghorror, mini, testgame, zork1), reduced by one shared Reducer in order with cumulative stats: all identical. scripts/check green.

#### 2026-12-02T14:10:19Z

*analysis-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2cJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T14:10:19Z

*analysis-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T14:44:08Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:fc3caac, which carries 80c22a7, 06039c5, 167cdfb and fc3caac. Re-ran `scripts/check` on that tree: exit 0, 23 test-result lines with no failures.
