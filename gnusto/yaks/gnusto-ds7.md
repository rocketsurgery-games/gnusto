---
id: gnusto-ds7
title: Benchmark OmniGen2 inference optimizations
status: shorn
type: task
priority: 1
created: '2026-01-07T23:46:13.935162296-05:00'
---

Systematically benchmark available OmniGen2 speedup options to find the best quality/speed tradeoff for FrotzLM. Options to test: TaylorSeer (~2x), TeaCache (~30%), DPMSolver++ scheduler, reduced cfg_range, flash_attn, and resolution scaling.
