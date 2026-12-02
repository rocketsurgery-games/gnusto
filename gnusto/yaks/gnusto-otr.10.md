---
id: gnusto-otr.10
title: Implement whatif tool (design exploration)
status: hairy
type: task
priority: 3
created: '2026-01-25T12:05:16.133109-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.14
- gnusto-43a5
---

Hypothetical design exploration - what if we change something?

Usage:
```bash
frotz whatif --remove @axe --check victory
frotz whatif --lock @door-to-lair --check "(= (:location @player) @lair)"
```

Returns: Impact analysis - what becomes unreachable with the change.

Implementation notes:
- Temporarily modify the world model
- Re-run reachability analysis
- Compare before/after to show impact
- Useful for testing design changes without editing game files

#### 2026-12-02T03:49:36Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Re-rooted on the Rust kernel: depends on [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md) instead of the retired explorer fix (otr.15). Still depends on [gnusto-otr.14](/gnusto/yaks/gnusto-otr.14.md) for the region quotient.
