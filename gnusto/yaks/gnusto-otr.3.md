---
id: gnusto-otr.3
title: Implement blockers tool (progress blocker detection)
status: hairy
type: task
priority: 2
created: '2026-01-25T12:04:31.556131-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.13
- gnusto-a7ee
---

Identify what's preventing progress from a given state.

Usage:
```bash
frotz blockers --goal "(>= (:count @frob) 2)"
frotz blockers --from state.json --goal victory
```

Returns: Unsatisfied preconditions, missing items, locked paths.

Implementation notes:
- Start from a state (current or loaded from file)
- Find goal state via backward analysis
- Identify which preconditions are not met
- Suggest actions to unblock

#### 2026-12-02T03:49:37Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md).
