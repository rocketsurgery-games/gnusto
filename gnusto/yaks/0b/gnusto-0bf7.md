---
id: gnusto-0bf7
title: Gnusto harness / feedback-loop polish
status: hairy
type: task
priority: 2
created: '2026-07-11T14:36:52Z'
tags:
- harness
- runtime
---

Herd for improvements to the play harness: the parse -> action -> engine-feedback loop, debug observability, and per-turn output hygiene. Distinct from game-content bugs. Surfaced while manually testing Lurking Horror in the TUI.

#### 2026-12-02T03:49:55Z

*rust-port-planner*

Port note: the harness gets rebuilt in Rust ([gnusto-a0d0](/gnusto/yaks/a0/gnusto-a0d0.md)). The open children get settled while porting the agent loop ([gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md)), not fixed in Python first.
