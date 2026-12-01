---
id: gnusto-d6f
title: Benchmark TeaCache (~30% speedup)
status: shorn
type: task
priority: 1
created: '2026-01-07T23:46:30.871951784-05:00'
depends_on:
- gnusto-luk
---

Test TeaCache optimization which claims ~30% speedup with minor detail loss. Test different teacache_rel_l1_thresh values (0.05 default, 0.1, 0.15) to find optimal quality/speed tradeoff.
