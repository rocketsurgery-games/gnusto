---
id: gnusto-ab9e
title: Stable error kinds and an explicit recursion limit
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:27Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

Engine errors are a mix of `EvalError`, `ValueError` and arbitrary Python exceptions whose text ends up in results; deep recursion surfaces as a caught `RecursionError` (`src/grue/runtime.py:1070`). Give errors a small closed set of kinds (undeclared property, type error, arity, unbound symbol, recursion limit, ...) with messages the runtime owns, and an explicit call-depth limit. The Rust port matches the kinds rather than CPython's exception text, and the golden table records kinds.
