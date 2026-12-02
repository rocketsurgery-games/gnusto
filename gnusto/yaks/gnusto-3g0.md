---
id: gnusto-3g0
title: Improve decomposer static analysis for action arguments
status: hairy
type: task
priority: 4
created: '2026-01-24T17:21:43.975164-05:00'
depends_on:
- gnusto-a7ee
---

The decomposer misses preconditions when behaviors check action arguments like (= ?tool @axe). Need to:
1. Filter achievers more precisely - don't match None values when we have specific targets
2. Track action argument constraints - when (= ?arg @foo) appears, infer held? @foo
3. Deeper conditional analysis - extract actual required values from cond branches

#### 2026-12-02T03:49:48Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported backward analyzer [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md).
