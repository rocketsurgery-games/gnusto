---
id: gnusto-5759
title: 'grue-analysis: mapgraph'
status: hairy
type: task
priority: 3
created: '2026-12-02T03:20:35Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/mapgraph.py` (frontier, dangling refs, DOT). Golden: `frotz map` text, `--rooms` and `--dot` per game; `tests/frotz/test_map.py`.
