---
id: gnusto-otr.4
title: Implement deadends tool (unwinnable state detection)
status: hairy
type: task
priority: 2
created: '2026-01-25T12:04:37.48706-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.14
- gnusto-43a5
---

Detect whether a state is unwinnable (soft-lock detection).

Usage:
```bash
frotz deadends --check "(= (:location @axe) @abyss)"
frotz deadends --from state.json
```

Returns: Yes/No + which victory conditions become unreachable.

Implementation notes:
- Given a state, check if any victory path exists
- If no path, identify which required state transitions are no longer possible
- Important for soft-lock prevention during game design

#### 2026-12-02T03:49:31Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Re-rooted on the Rust kernel: depends on [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md) instead of the retired explorer fix (otr.15). Still depends on [gnusto-otr.14](/gnusto/yaks/gnusto-otr.14.md) for the region quotient.
