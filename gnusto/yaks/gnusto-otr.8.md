---
id: gnusto-otr.8
title: Implement complexity tool (puzzle metrics)
status: hairy
type: task
priority: 3
created: '2026-01-25T12:05:02.468976-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.13
- gnusto-a7ee
---

Compute metrics to quantify puzzle complexity for design comparison.

Usage:
```bash
frotz complexity --goal "(= (:rmung @emergency-cabinet) true)"
```

Metrics:
- Depth: minimum steps required
- Breadth: number of alternative paths
- Dependencies: prerequisite count
- Branching factor: average choices per step

Use to compare complexity across puzzles in a game.

#### 2026-12-02T03:49:40Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md).
