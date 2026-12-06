---
id: gnusto-684c
title: 'Python harness: inventory order varies by hash seed; None descriptions crash search'
status: shorn
type: bug
priority: 3
created: '2026-12-05T05:57:45Z'
parent: gnusto-a0d0
tags:
- rust
- harness
---

Found by `harness-1` ([gnusto-375f](/gnusto/yaks/37/gnusto-375f.md)): two Python harness defects that the conformance fixtures normalize away. Rust implements the normalized behaviour.

- **Inventory order changes per process.** `src/gnusto/state.py` builds the inventory from a `set`, so the LLM context's inventory order depends on hash seed. Rust uses world-definition order (spec §7: contents and inventory list in definition order).
- **Undescribed object prints `None`.** An object with no description gives `description=None`. Python prints `None` into the LLM context string, and `KnowledgeGraph.search` crashes on it. Rust uses `""`.

Fix on `main` (Python harness): definition order and `""`. Then drop the normalization from `scripts/harness_fixtures.py` on `rust-port`, keeping all outputs identical.

#### 2026-12-06T04:22:04Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:10Z

*rust-port-planner*

Claim: worker `fixes-2`: Python on `main`, then drop the fixture normalization on `rust-port`. Judge: coordinator.

#### 2026-12-06T04:25:21Z

*fixes-2*

Start: 2026-12-06T04:25Z (date -u), toplevel /Users/joel/Library/Application Support/delta/worktrees/2vceqj7t8ehr/gnusto
Friction: my first terminal calls ran in the somation worktree (the thread's first worktree) and briefly checked out a local wip/fixes-2-main there. Reverted: somation is back on main (a265658), the stray branch was deleted. Nothing was pushed or committed there.

#### 2026-12-06T04:27:38Z

*fixes-2*

Decision: the None fix is in GrueRuntime.get_object_description (src/grue/runtime.py), not in gnusto/state.py: the function is annotated -> str and gnusto/state.py is its only caller, so fixing the source covers every consumer (context string, knowledge graph) with one rule. This is also the function harness_fixtures.py patched.
Decision: inventory order = runtime.get_inventory() order (state.objects, definition order); the set is kept only for membership tests.
Decision: tests are in tests/gnusto/test_state.py: inventory under PYTHONHASHSEED 1, 2, 3 in a subprocess (12 items, compared to definition order), and an undescribed object checked for "" / no "None" in context / KnowledgeGraph.search. All 6 fail on base src, pass after.
main branch evidence: uv run pytest -q -> 1476 passed, 6 skipped (base 1470 + 6 new); uv run grue-test . -q -> All 720 tests passed.

#### 2026-12-06T04:35:19Z

*fixes-2*

Summary (fixes-2). Branches pushed to origin: wip/fixes-2-main @ 478ff91 (on origin/main 3a672d3), wip/fixes-2-rust @ e02410f (merge a39d879 of wip/fixes-2-main into origin/rust-port eb4d344, then the script change).

Evidence, main: uv run pytest -q -> 1476 passed, 6 skipped (base 1470 + 6 new, all 6 fail on the old src); uv run grue-test . -q -> All 720 tests passed.
Evidence, rust-port: scripts/check exit 0, last line "trace_conformance: ok". Harness conformance (every_game_matches_python ok): lurkinghorror 63420, zork1 20781, testgame 450, mini 210 outputs, identical to before. Fixtures also regenerate with the same counts under PYTHONHASHSEED=7; git status showed only scripts/harness_fixtures.py modified (fixtures are not tracked).
Decision: None fix lives in GrueRuntime.get_object_description (grue), not gnusto; it is the one place that broke its `-> str` contract.
Decision: inventory = get_inventory() order, set kept only for membership.
Friction: the thread's default terminal worktree was somation; first calls briefly checked out a stray local branch there (reverted, nothing pushed).

#### 2026-12-06T04:35:21Z

*fixes-2 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKFyEZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T04:35:21Z

*fixes-2 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T04:43:59Z

*rust-port-planner*

Landed (coordinator): `origin/main` fast-forwarded to commit:478ff91 and `origin/rust-port` to commit:e02410f (via merge a39d879). Re-verified from the pushed branches: pytest 1476 passed / 6 skipped, grue-test 720; `scripts/check` exit 0 with traces byte-identical and harness counts unchanged (63420 / 20781 / 450 / 210). The `None` fix lives in `GrueRuntime.get_object_description`, which is the right place.
