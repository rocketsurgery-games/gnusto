---
id: gnusto-e662
title: 'grue: standard library builtins'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-5026
tags:
- rust
---

Port the ~100 builtins (`expr.py` dispatch tables at `1018-1114`): arithmetic, comparison, collections (`list-set`, `cons`, `assoc-in`, `get-in`, keyword-list-as-map lookups), strings, `map`/`filter`/`reduce`, predicates. Every case in the golden eval table passes.
