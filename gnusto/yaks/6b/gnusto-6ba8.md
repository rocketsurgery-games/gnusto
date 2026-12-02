---
id: gnusto-6ba8
title: Player knowledge graph
status: hairy
type: feature
priority: 3
created: '2026-03-01T18:00:59Z'
depends_on:
- gnusto-375f
commit: 1ae7fff
---

A graph-based model of accumulated player knowledge. Foundation for history/journal ([gnusto-dae1](/gnusto/yaks/da/gnusto-dae1.md)), auto-mapping ([gnusto-8c77](/gnusto/yaks/8c/gnusto-8c77.md)), entity recall, and agent context tools.

Three core structures: KNode (entities encountered), KEdge (observed relationships), KEvent (chronological event log). Query interface exposed as agent tools: recall, map, history, search. Populated via observe_turn() hook in process_input(). Represents player knowledge not ground truth — staleness is a feature. Serializes with save/load.

#### 2026-12-02T03:49:59Z

*rust-port-planner*

Port note: the core landed in Python (1ae7fff, KNode/KEdge/KEvent + agent tools). It gets ported in [gnusto-375f](/gnusto/yaks/37/gnusto-375f.md). Anything still missing is built in Rust.
