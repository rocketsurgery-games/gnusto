---
id: gnusto-8e81
title: 'Distinct value types: bool vs int, symbol vs string vs entity'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:26Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Python's type model leaks into Grue equality and arithmetic:

- `bool` is an `int`: `(= 1 true)` is true, `(+ true 1)` is 2 (`src/grue/expr.py:1382-1412`). Mixed-type `<` raises a raw `TypeError`.
- Quoted symbols, strings and entity refs are all `str`: `(= 'foo "foo")` is true, an entity is any string starting with `@`, and unknown `@x` or ALL-CAPS symbols evaluate to themselves (`expr.py:65-85`, `1166-1169`).

Decide the intended semantics (lean: Clojure-like, `true` ≠ `1`, arithmetic on bools is an error, entity is its own value type, symbol ≠ string, unknown bare symbols are an error except `@entity`), make the Python runtime follow them, and fix the games. Needs a design discussion before implementing.
