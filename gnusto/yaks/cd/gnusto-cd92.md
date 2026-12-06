---
id: gnusto-cd92
title: Kernel keeps exploring past defeat (and victory) states
status: shaving
type: bug
priority: 2
created: '2026-12-05T05:35:47Z'
parent: gnusto-266.5
tags:
- rust
- tooling
---

Found by `cli-1` building `frotz analyze` ([gnusto-320f](/gnusto/yaks/32/gnusto-320f.md)): the kernel does not treat **defeat** states as terminal. On Zork, 48,544 of the 100,000 states searched are defeat states, so about half the cap is spent exploring a dead player's world.

That is both wasteful and potentially **unsound** for winnability: a "victory reachable" answer could pass through a defeat state, which a real player can never continue from. Victory states have the same question: does the game continue after a win?

Fix (Rust, `frotz-explore`): defeat and victory states are terminal, with no outgoing edges. Record it in `docs/design/state-graph-kernel.md` (the formal LTS). Re-check the corpus anchors and the differential harness, and measure Zork's state counts before and after. Python's kernel stays as it is (frozen), so the answer-key fixtures will legitimately diverge on games where it matters. Record which ones.

#### 2026-12-06T04:22:06Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:12Z

*rust-port-planner*

Claim: worker `kernel-2` on `rust-port` (`crates/frotz-explore`), arc 4755 → cd92. Judge: coordinator.

#### 2026-12-06T04:48:45Z

*kernel-2*

Started: Sun Dec  6 04:48:45 UTC 2026 · toplevel: /Users/joel/Library/Application Support/delta/worktrees/yn63q1841dmr/gnusto · branch wip/kernel-2 at 56cc53b (gnusto-4755 landed on the branch first) · kernel-2
Plan: Kernel::terminal() classifies the runtime's current state: Defeat if rt.check_defeat() or player :dead truthy, else Victory if rt.check_victory() or player :won truthy; explore_to records victory_ids / defeat_ids for every state found and does not expand terminal states (no outgoing edges, not queued on the frontier). Measure Zork before/after with a temporary unpruned switch (not committed).
