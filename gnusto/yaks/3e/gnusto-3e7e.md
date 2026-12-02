---
id: gnusto-3e7e
title: Undeclared property reads are errors unless a default is given
status: shorn
type: task
priority: 2
created: '2026-12-02T04:54:28Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Per [docs/grue-semantics.md](code:docs/grue-semantics.md) §5 (decided on [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md)):

- `(:p @obj)` on an undeclared property raises `undeclared-property`.
- `(:p @obj default)` returns the default.

Today the keyword path (`ExprEvaluator._eval_keyword_lookup`) returns `nil` silently, while bare `score`/`moves` raise.

To do: run every game's tests, fix each game read that now raises (declare the property or add a default), and drop the pending marker in the spec.

#### 2026-12-02T05:28:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:40Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:40Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a (works after the earlier yaks in the arc: 8e81 -> 5026 -> 024c -> 3e7e)

#### 2026-12-02T07:33:15Z

*values-1*

Decision: `(:p @entity)` on an undeclared property raises `UndeclaredPropertyError` (an `EvalError` and `ValueError`, so the runtime's existing "Undeclared property" catches and the table driver map it to `undeclared-property`); `(:p @entity default)` returns the default ONLY when `:p` is undeclared. A declared property holding nil/false is returned as is (the default never masks a value). The runtime's own `_check_property_declared` now raises the same class, so reads/writes/`(prop ...)` share one error type.
Decision: rather than declare ~15 properties on hundreds of entities, probes over entities that may not declare the property take a default (`false`, matching the old silent nil's falsiness), e.g. `(:invisible ?x false)`, `(:outside ?from false)`, `(:open ?door false)`. Real "this entity should have it" gaps were declared instead: testgame `@guard :alerted false` (the event read and wrote it, and `frotz lint` already errored on that write at base). Rejected a global "undeclared reads default to nil" escape hatch: that is the bug.
Decision: new lint `lint_property_reads` (in `lint_world`, so `frotz lint` runs it): flags `(:p X)` without a default where X is a literal `@entity`, or `?self` inside that entity's own behaviors, and the entity does not declare `:p`. Certain errors only; reads through other variables are left to the runtime (they depend on the argument).
Done (commit follows). Method: (1) static census of all 1014 no-default keyword reads in the games (99 distinct props) with /tmp/tools/{undecl,sites2}.py; (2) a dynamic census (/tmp/tools/dyncensus.py: run grue-test with undeclared reads returning nil and record each) found 10 distinct undeclared reads exercised by the 720 tests; (3) the static pass found the cold-path ones the tests miss. Fixed 33 sites (29 in the first codemod pass plus 4 found by iterating, all by `(:p X ... false)`), declared 1 property, plus 1 real bug the audit exposed: kitchen.grue used the bare `self` (`(:open self)`, relying on the old dual `?x`/`x` binding from gnusto-8e81's removal); now `?self`. The builtins.grue defaults/`inventory`/`light-source?`-style probes got defaults too. After the fixes the dynamic census reports 0 undeclared reads across all 720 tests, and the static audit reports 0 remaining non-defaulted risky reads.
Evidence, final tree:
- `uv run pytest -q`: 1165 passed, 6 skipped. `uv run grue-test . -q`: All 720 tests passed. `frotz lint` lurkinghorror, zork1, testgame: no lint issues (testgame's pre-existing :alerted error is now fixed).
- Table: the `edge/keyword-lookup-undeclared-is-nil` quirk case flipped to an `undeclared-property` error and +12 `prop/` cases; pred/, quant/, defn/ cases that probed undeclared properties now pass a default (the Python test_expr mock too); the driver maps UndeclaredPropertyError to the `undeclared-property` kind.
- Trace diff vs baseline (full state): no new differences from this yak; the remaining diff is exactly the earlier three yaks' (last-pointed-room nil, `True`->`true` in death/victory context, readable `effects_applied`). Defaults return false/nil exactly where the old runtime returned the silent nil, so outcomes, output and state are unchanged.
- Lint tests: 3 new tests in tests/grue/test_lint.py. A scratch copy of testgame with `:alerted` undeclared gets both the write and the read error.
Spec: dropped the last `(pending: gnusto-3e7e)` marker. docs/grue.md (keyword lookup, `:key @obj default`, a paragraph on defaults), AGENTS.md "Declare every property you touch", and the translate-zil skill now say reads take a default.

#### 2026-12-02T07:33:16Z

*values-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI21mpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T07:33:16Z

*values-1 · kind: change · section: none*

No user-facing change.
