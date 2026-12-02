---
id: gnusto-otr.6
title: Implement depgraph tool (dependency visualization)
status: hairy
type: task
priority: 3
created: '2026-01-25T12:04:50.16293-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.13
- gnusto-a7ee
---

Visualize constraint/dependency relationships for game design insight.

Usage:
```bash
frotz depgraph --goal "(>= (:count @frob) 2)" -o deps.dot
frotz depgraph --object @axe
```

Output: DOT file showing dependency graph.

Features:
- Show critical path in different color
- Highlight parallel opportunities (independent subgraphs)
- Object-centric view: what does this object enable/require?

#### 2026-12-02T03:49:39Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md).
