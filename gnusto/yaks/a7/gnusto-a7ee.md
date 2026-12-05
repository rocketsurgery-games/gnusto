---
id: gnusto-a7ee
title: 'frotz: backward analyzer and requires'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:37Z'
parent: gnusto-78c1
depends_on:
- gnusto-eed5
tags:
- rust
---

Port `backward.py` (1.5k lines of condition decomposition) and `frotz requires`. Highest risk of semantic drift: golden-test `requires` output on every game.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `static-1` on `rust-port`, in a new library crate `crates/frotz-analysis` (effects analyzer with an exhaustive Mutation match, then the backward analyzer). Evidence: effect analysis and `frotz requires` output identical to Python on every game; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:06:44Z

*static-1*

static-1 start (yak 2 queued behind eed5): Sat Dec  5 04:06:44 AM UTC 2026 toplevel /home/joel/src/rs/gnusto/.delta/worktrees/zqrfz5m5rcab/gnusto

#### 2026-12-05T04:32:39Z

*static-1*

Milestone: backward.rs (constraint trees, achievers, preconditions, victory/defeat extraction, collect_*) and requires.rs (goal parser + `requires` text + error text) ported into crates/frotz-analysis. Rust output identical to Python on 14 synthetic worlds and 4 games: 595 `frotz requires` runs (stdout, stderr, status byte-identical) plus the victory/defeat trees node by node. A mutation of Rust's achiever order fails the tests (sensitivity checked). scripts/check running.

Decision: FINDING: Python's `frotz requires` is not deterministic. `_extract_go_preconditions` iterates a `set[str]` of doors and `_filter_modifiers_by_target` returns a `set[BehaviorRef]` that `_expand_node` iterates; both depend on PYTHONHASHSEED, so the achiever order and (through cycle/depth cuts and the shared-visited `is_satisfiable`) the tree itself change between runs (`frotz requires --victory games/lurkinghorror` gives a different md5 per seed). Byte-identical output is therefore only defined for a fixed order. The Rust port fixes it: behaviors in the order the effect analysis found them (IndexSet), doors in the order the rooms name them. scripts/frotz_analysis_fixtures.py runs Python in that same order via `install_deterministic_order` (monkeypatches OrderedSet into EffectAnalysis.add_modify*, an ordered `_filter_modifiers_by_target` wrapper, and ordered-door copies of `_collect_navigation_dependencies` / `_extract_go_preconditions`); src/ is untouched. Recommend a Python fix on main (sort/insert-order those two sets) so the patch can go.
Decision: goals include every victory (`--victory`, +`-q`), the docs/frotz.md goals, `@obj@player`/deposit/room goals, property/queue/`>=`/`<=` goals taken from the effect analysis, s-expression forms, depth limits and malformed goals (their error text is golden too); game_goals in the fixture script is the record.
Decision: `parse_constraint_expr` and `requires()` live in this crate (library text, no CLI); parse-error text is translated from the Rust reader's wording to Python's for the messages a goal can reach (RPAREN token enum, `Unexpected '}'`, unterminated string position, integer range, map arity) in requires.rs `parse_error_text`, rather than changing grue-syntax's messages.
Decision: Python crashes are not reproduced: `(= (f) (g))` victory comparison (RecursionError) yields no constraint; `>=` against a non-number is false instead of TypeError. The fixture goals avoid both.
Decision: `ConstraintNode::children`/`ConstraintTree::nodes` added so the test can dump trees in creation order; engine-action preconditions are matched exhaustively on `EngineAction` and effect heads on `MutationKind` (take/set-in/inc/dec/expose listed as "not tracked", as in Python).

#### 2026-12-05T04:52:41Z

*static-1*

Summary: crates/frotz-analysis gains backward.rs (Constraint/Op, ConstraintTree as an arena DAG, BackwardAnalyzer, build_victory/defeat_constraints, collect_constraint_refs/collect_navigation_refs) and requires.rs (`requires()` -> exact stdout/stderr/status, `parse_constraint_expr`). Evidence: scripts/check green; 14 synthetic worlds (114 goals) + 4 games (481 goals) = 595 `frotz requires` runs byte-identical to Python (stdout, stderr, status), plus victory/defeat trees node by node, tree satisfiability/unsatisfied leaves/state refs, collect_* refs and initial state identical. Python's hash-order nondeterminism is fixed to insertion order on both sides (see Decision above); Python unchanged.

#### 2026-12-05T04:52:41Z

*static-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJzzCZIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T04:52:41Z

*static-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T04:58:10Z

*rust-port-planner*

Landed (coordinator): merged commit:11c64c6 (with commit:7325015) into `rust-port` as 8e0cc9f, on top of explore-1's and align-1's work. Resolved keep-both conflicts in `.gitignore`, `AGENTS.md`, `scripts/check` and `Cargo.lock`. Re-ran `scripts/check`: exit 0. Effects: 16 cases, 18 mutation calls, 4 games. Requires: 595 goals byte-identical. Traces byte-identical.
