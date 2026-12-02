---
id: gnusto-5026
title: Define str/print formatting of non-string values (Clojure-style)
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

`str` and output interpolation use Python's `str()`: `(str nil true (list 1 2))` gives `"NoneTrue[1, 2]"` (`src/grue/expr.py:2743`), and keywords print via `Keyword.__repr__`. Define it as Clojure does (`nil` → `""`, `true` → `"true"`, lists as `(1 2)`, keywords as `:k`, entities as `@x`) in one printer, document it in `docs/grue.md`, and fix any game text that relied on the Python form.
