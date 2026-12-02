---
id: gnusto-24cf
title: Lossless save round-trip
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

`save.py` round-trips are lossy: a keyword inside a list is written as the string `":a"`, `{}` loads as `[]`, and a keyword-led list loads as a dict. Fix the writer and reader so save → load is the identity on every value Grue can hold, with a round-trip test over a played state of each game. Old saves can break (hard cutover).
