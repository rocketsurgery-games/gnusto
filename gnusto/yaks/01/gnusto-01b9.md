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
needs: human
---

Port `src/zil/*` and `src/grue/converter.py` (independent of the evaluator); `tests/zil` (86) and `test_grue_converter.py` become golden pairs. Whether to port it at all is an open question (see its ask).

#### 2026-12-02T03:21:40Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Should zilch be ported at all? It's an authoring tool used once per game conversion, independent of the evaluator, and conversions are now mostly done by agents following the `translate-zil` skill. Options:

- A. Port it, as filed.
- B. Leave it in Python as a standalone script after cutover.
- C. Delete it at cutover.

Lean: **C**, unless you still run it on new games. If you do, B.
