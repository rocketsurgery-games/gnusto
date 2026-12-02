---
id: gnusto-otr.2
title: Implement requires tool (precondition analysis)
status: hairy
type: task
priority: 2
created: '2026-01-25T12:04:25.300867-05:00'
parent: gnusto-otr
depends_on:
- gnusto-otr.13
- gnusto-a7ee
---

Backward constraint tree showing what must be true to achieve a goal state.

Usage:
```bash
frotz requires "(= (:location @axe) @player)"
frotz requires "(not (= (:location @maintenance-man) @floor-waxer))"
```

Returns: Backward constraint tree showing dependencies and alternative paths.

Implementation notes:
- Build on existing backward.py constraint analysis
- Format output as readable tree or DOT graph
- Show bottlenecks (single required states)

#### 2026-12-02T03:49:41Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. `frotz requires` already exists in Python, so this is partly done. What's left (a readable tree or DOT, bottleneck highlighting) gets built on the Rust backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md). Check what remains before picking it up.
