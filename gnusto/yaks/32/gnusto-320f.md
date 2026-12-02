---
id: gnusto-320f
title: 'frotz CLI: reach and analyze on the kernel, plus map/lint/render/requires'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:38Z'
parent: gnusto-78c1
depends_on:
- gnusto-43a5
- gnusto-a7ee
- gnusto-d020
- gnusto-5759
- gnusto-a920
tags:
- rust
---

A `clap` CLI with the current subcommands. `map`, `lint`, `render` and `requires` keep their output (golden-tested). `reach` and `analyze` are rebuilt on the kernel instead of porting the old explorer, so their output changes; they are checked against the kernel answer keys rather than the old Python output. Add `frotz kernel` / `frotz differential` (the answer-key CLI).
