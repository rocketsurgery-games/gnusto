---
id: gnusto-684c
title: 'Python harness: inventory order varies by hash seed; None descriptions crash search'
status: shaving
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
