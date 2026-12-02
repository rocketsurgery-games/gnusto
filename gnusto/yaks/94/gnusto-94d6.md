---
id: gnusto-94d6
title: 'grue-analysis: partial evaluator (reduce)'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:34Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/reduce.py`. frotz's effect analyzer runs it first, so its output shape matters; `test_reduce.py` (54) becomes golden input/output pairs.
