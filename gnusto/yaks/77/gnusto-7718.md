---
id: gnusto-7718
title: Extract eval-level pytest cases into a shared golden table
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- testing
---

`tests/grue/test_expr.py` (139), `test_grue_language.py` (53) and `test_sexpr.py` (52) are mostly "evaluate this string, expect this value or error". Move those cases into a data file (e.g. `tests/conformance/eval.grue` or `.jsonl`: input, expected printed value, or error kind) driven by a thin pytest, so the Rust test suite can run the very same table.

Also convert `tests/test_walkthrough.py` (27 LH walkthrough steps through the Python API) into a `.test.grue` so it runs under both implementations.

Leave the tests that assert Python object shapes as they are; they get rewritten as Rust unit tests.

#### 2026-12-02T04:33:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
