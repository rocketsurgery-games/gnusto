---
id: gnusto-otr.5
title: Implement critical tool (required object detection)
status: hairy
type: task
priority: 2
created: '2026-01-25T12:04:43.728778-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.13
- gnusto-a7ee
---

Identify which objects/states are required (no alternatives) to reach a goal.

Usage:
```bash
frotz critical --goal victory
frotz critical --goal "(= (:location @player) @lair)"
```

Returns: List of required objects/states with no alternative paths.

Implementation notes:
- Analyze all paths to goal
- Find objects/states that appear in ALL paths (chokepoints)
- Distinguish required items from optional helpers

#### 2026-12-02T03:49:38Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md).
