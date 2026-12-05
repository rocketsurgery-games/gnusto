---
id: gnusto-17dd
title: Python skips multi-form entity-scoped defn silently; use the fn_body rule
status: shaving
type: bug
priority: 2
created: '2026-12-05T04:30:02Z'
parent: gnusto-f4f4
tags:
- rust
- lang
---

Found by `align-1` ([gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md)): an entity-scoped `(defn name (params) a b)` with several body forms is silently skipped by `GrueRuntime._build_entity_scope` in Python. The function just isn't defined. Rust's loader accepts it and wraps the body in `do` (the one `fn_body` rule).

Joel's rule (gnusto-e662, item 4): silently dropping forms is the worst option; multi-form bodies are an implicit `do`.

Fix: Python's entity-scope builder uses the same `fn_body` rule. Add a conformance case (an entity-scoped multi-form `defn`) so both implementations are pinned, and make malformed scoped forms a load error rather than a silent skip.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `fixes-1`: Python on `main` first, then the `rust-port` follow-up after merging `main`. Judge: coordinator.

#### 2026-12-05T05:06:53Z

*fixes-1*

Start: Sat Dec  5 05:06:53 AM UTC 2026; toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/447dxkbr1k4h/gnusto; branch main @ 21bf66a
