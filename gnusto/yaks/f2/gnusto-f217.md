---
id: gnusto-f217
title: 'grue: values, environments, special forms'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-4ef2
- gnusto-7718
- gnusto-8e81
- gnusto-ab9e
- gnusto-3ec3
- gnusto-70f5
- gnusto-024c
- gnusto-3e7e
- gnusto-5026
tags:
- rust
---

Port the evaluator core of `src/grue/expr.py`: the `Value` enum, the environment chain (with the `x`/`?x` double binding, `expr.py:2196-2201`), lookup order (lexical → runtime globals → constants), `defn`/`fn` closures, special forms (`if`, `cond`, `let`, `and`/`or` returning the deciding operand, `->`/`->>`, quote/quasiquote), and the call-depth limit.

Driven by the golden eval table.
