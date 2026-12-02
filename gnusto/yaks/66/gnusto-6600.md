---
id: gnusto-6600
title: 'grue: save and load'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:32Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
- gnusto-24cf
tags:
- rust
---

Port `save.py` in its fixed, lossless form (the prep yak). Same text format and directory (`~/.gnusto/saves/<game>/<slot>.save.grue`), including the agent-history payload the harness stores.
