---
id: gnusto-70f5
title: 'Effect arguments: replace the string-headed-list heuristic'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:26Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

`EffectInterpreter._resolve_arg` treats any argument list whose first element is a string as an expression, rebuilds an `SList` and evaluates it (`src/grue/expr.py:388-403`). A data list such as `'("a" "b")` therefore gets evaluated. Give effect arguments an unambiguous rule (already-evaluated data, or explicit unquote in the quasiquoted effect list) and document it.
