---
id: gnusto-21cf
title: Python frotz requires depends on string hashing; fix its iteration order
status: shaving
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
