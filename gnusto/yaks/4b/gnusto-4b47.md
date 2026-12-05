---
id: gnusto-4b47
title: Align Python with the Rust evaluator's spec-gap answers; pin them in the table
status: shaving
type: task
priority: 2
created: '2026-12-02T13:06:13Z'
parent: gnusto-f4f4
depends_on:
- gnusto-e662
tags:
- rust
- lang
---

The Rust evaluator ([gnusto-e662](/gnusto/yaks/e6/gnusto-e662.md), core-1) took a spec-consistent lean on six points where Python differs or the spec is silent. See the ask on gnusto-e662. Once Joel answers, make both implementations agree:

1. `nil` is the empty sequence for all sequence functions
2. builtins and global functions are first-class values (`(map first xs)`), and lexical bindings shadow globals in head position
3. a `nil` pattern in `match` matches `nil`
4. a multi-form `fn` body is an implicit `do`
5. `desc`/`ldesc` evaluate in a fresh environment with only `?self`
6. bare `score`/`moves` globals are removed

Work: update Python on `main` to the answers, add conformance-table cases pinning each one (so Rust and Python are both held to it), and write the answers into `docs/grue-semantics.md`.

#### 2026-12-05T03:47:38Z

*rust-port-planner*

Unblocked. Joel answered: gnusto-e662 (six decisions, recorded there) and gnusto-ecb4 (three decisions, recorded there). Python work scope: align expr.py, runtime.py, dsl.py and builtins.grue to those answers, pin each with a conformance case, update docs/grue-semantics.md, and rewrite walkthrough.test.grue's bare score use. The moves and describe fixes are the ecb4 follow-up.

#### 2026-12-05T03:51:09Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `align-1`. Two commits: Python on `main` (the six gnusto-e662 decisions, the three gnusto-ecb4 fixes including the moves rule, a conformance case pinning each, docs), then the Rust follow-up on `rust-port` after merging `main` (drop the bare score/moves globals, moves counts player actions). The trace gate stays green. Judge: coordinator.
