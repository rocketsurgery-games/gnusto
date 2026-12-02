---
id: gnusto-a7ee
title: 'frotz: backward analyzer and requires'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:37Z'
parent: gnusto-78c1
depends_on:
- gnusto-eed5
tags:
- rust
---

Port `backward.py` (1.5k lines of condition decomposition) and `frotz requires`. Highest risk of semantic drift: golden-test `requires` output on every game.
