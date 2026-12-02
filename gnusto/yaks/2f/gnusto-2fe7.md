---
id: gnusto-2fe7
title: 'One mutation path: remove inline event mutations and EffectExecutor'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:27Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

Events evaluate with `allow_mutations=True`, so inline `move`/`set`/`inc` work there (`src/grue/runtime.py:696`, `src/grue/expr.py:3250-3337`), and a legacy `EffectExecutor` (`expr.py:3412`) still exists beside `EffectInterpreter`. Route every mutation through the effect list, delete the other paths, and convert any game code that used inline mutation. This keeps the purity rule true and means the Rust port has one effect engine (and frotz one effect model).

Also fix `inc`/`dec` reading a stored `0`/`false` through Python truthiness (`get(...) or 0`, `expr.py:570`).
