---
id: gnusto-24cf
title: Lossless save round-trip
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

`save.py` round-trips are lossy: a keyword inside a list is written as the string `":a"`, `{}` loads as `[]`, and a keyword-led list loads as a dict. Fix the writer and reader so save → load is the identity on every value Grue can hold, with a round-trip test over a played state of each game. Old saves can break (hard cutover).

#### 2026-12-02T09:38:07Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T09:38:09Z

*rust-port-planner*

Claim: worker `save-1` on `main`. Evidence: a round-trip property test (save → load → save is byte-identical, and the state after load equals the state before, by Grue `=`) over a played state of every game plus a value-zoo fixture. Suites green. Judge: coordinator.
