---
id: gnusto-21cf
title: Python frotz requires depends on string hashing; fix its iteration order
status: shorn
type: bug
priority: 3
created: '2026-12-05T04:58:10Z'
parent: gnusto-78c1
tags:
- rust
- tooling
---

Found by `static-1` porting `requires` ([gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md), Decision 4): Python's `frotz requires` output depends on `PYTHONHASHSEED`. `requires --victory games/lurkinghorror` gives a different result per seed. Two places iterate over sets:

- `_extract_go_preconditions` iterates a set of doors
- `_filter_modifiers_by_target` returns a set that `_expand_node` iterates

The Rust port fixes the order (behaviors in effect-analysis order, doors as the rooms name them). `scripts/frotz_analysis_fixtures.py` monkeypatches Python into the same order.

Fix on `main`: iterate in that same deterministic order in `src/frotz/backward.py`, then delete the monkeypatch from the fixture script (on `rust-port` after merging `main`), keeping the 595 goals identical.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `fixes-1`: Python on `main` first, then the `rust-port` follow-up after merging `main`. Judge: coordinator.

#### 2026-12-05T05:06:53Z

*fixes-1*

Start: Sat Dec  5 05:06:53 AM UTC 2026; toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/447dxkbr1k4h/gnusto; branch main @ 21bf66a

#### 2026-12-05T05:12:34Z

*fixes-1*

main 3a672d3: Python now iterates in the Rust order natively. EffectAnalysis.modifies (and PathEffectAnalysis.modifies) hold lists in discovery order (was set); doors come from effects.doors_in_exit_order (rooms in definition order, exits as written, deduped) in both _collect_navigation_dependencies and _extract_go_preconditions; _filter_modifiers_by_target returns a list in input order. Evidence: `frotz requires --victory games/lurkinghorror` md5 identical under PYTHONHASHSEED 0,1,2,3 (3667b19e...); before the change seeds 0 and 1 differed. tests/frotz/test_requires_order.py pins it. pytest 1470 passed/6 skipped, grue-test 720 passed, frotz lint clean.

Decision: the monkeypatch also replaced effects.py internals (modifies as an OrderedSet, door walk in collect_navigation_dependencies), so the native fix touches effects.py as well as backward.py; modifies is a plain list with a membership check rather than a new OrderedSet class.

#### 2026-12-05T05:17:52Z

*fixes-1*

rust-port 09b4729 (merge main) + c0420e7: install_deterministic_order, OrderedSet and _doors_in_room_order are gone from scripts/frotz_analysis_fixtures.py (plus two now-unused imports). Regenerated fixtures: `requires: 14 cases, 4 games, 595 goals`, and `diff -r` against fixtures made by the old script on the old Python (8e0cc9f) reports IDENTICAL. scripts/check exit 0.

#### 2026-12-05T05:17:53Z

*fixes-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJ4FyZIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T05:17:53Z

*fixes-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T05:23:13Z

*rust-port-planner*

Landed (coordinator): `main` fast-forwarded to commit:3a672d3 (17dd commit:66dd0b1, 21cf commit:3a672d3); `rust-port` fast-forwarded to commit:c0420e7 (via merge 09b4729). Re-verified on `main`: pytest 1470 passed / 6 skipped, grue-test 720, lint clean on 4 games, `requires --victory` on LH identical under PYTHONHASHSEED 0/1/2. On c0420e7: `scripts/check` exit 0, requires 595 goals identical, traces byte-identical (edge now 664 steps).
