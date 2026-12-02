---
id: gnusto-otr.7
title: Implement solutions tool (alternative path finding)
status: hairy
type: task
priority: 3
created: '2026-01-25T12:04:56.594422-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.14
- gnusto-43a5
---

Find multiple winning/goal paths to show design alternatives.

Usage:
```bash
frotz solutions --goal victory --max 5
```

Returns: Multiple distinct paths to the goal, showing how they differ.

Implementation notes:
- Use k-shortest-paths or path enumeration
- Deduplicate paths that differ only in irrelevant actions
- Highlight where paths diverge (choice points)

#### 2026-12-02T03:49:32Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Re-rooted on the Rust kernel: depends on [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md) instead of the retired explorer fix (otr.15). Still depends on [gnusto-otr.14](/gnusto/yaks/gnusto-otr.14.md) for the region quotient.
