---
id: gnusto-01b9
title: zilch (ZIL to Grue converter) in Rust
status: hairy
type: task
priority: 4
created: '2026-12-02T03:20:42Z'
parent: gnusto-6d07
depends_on:
- gnusto-91f3
tags:
- rust
---

Port `src/zil/*` and `src/grue/converter.py` (independent of the evaluator); `tests/zil` (86) and `test_grue_converter.py` become golden pairs. Whether to port it at all is an open question (see its ask).
